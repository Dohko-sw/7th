//! The survey of the map's own interiors: an administrator's game goes to each of them alone,
//! writes down its rooms and the doors around it, and takes photos. What it finds is a folder of
//! this machine, from which the houses and flats to rent are chosen; nothing is sent, and nothing
//! of the world is changed. Stopped, it goes on later where it was.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use larp_ui::views::Painter;
use serde_json::{Value, json};

use super::{BODY_M, PHOTO, SHOOTING};
use crate::atlas_places::PLACES;
use crate::house::{Inside, Interior};
use crate::natives::{Entity, Game, Shot};
use crate::look;

/// The list alone is written this long after the player arrived.
const LIST_AFTER_MS: u64 = 20_000;
const LOOK_EVERY_MS: u64 = 250;
/// One that does not load is left after this long.
const LOAD_MS: u64 = 12_000;
/// Once it is loaded: what is in it comes. Then between two of its rooms.
const FIRST_MS: u64 = 2_000;
const NEXT_MS: u64 = 800;
/// Of a model that was photographed already: its doors come.
const DOORS_MS: u64 = 1_200;
const PHOTO_MS: u64 = 6_000;
const MOST_SHOTS: usize = 3;
const WIDE: usize = 640;
const FOV: f32 = 70.0;
const DOORS_M: f32 = 60.0;
/// A shop or a service of ours this near: no photos.
const SHOP_M: f32 = 15.0;
/// Where the pool only has what is around the player, the map is gone over by steps of this.
const STEP_M: f32 = 600.0;
const MAP: ([f32; 2], [f32; 2]) = ([-8_400.0, -7_200.0], [2_400.0, 7_800.0]);
/// New ones this far from where the first list was made say so.
const FAR_M: f32 = 1_500.0;

static RUNS: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
static DONE: AtomicU32 = AtomicU32::new(0);
static OF: AtomicU32 = AtomicU32::new(0);

/// The keys held: whether they are the survey's.
pub(crate) fn keys(down: &[u8]) -> bool {
    let runs = RUNS.load(Ordering::Relaxed);
    if runs && down.contains(&crate::menu::vk::ESCAPE) {
        STOP.store(true, Ordering::Relaxed);
    }
    runs
}

pub(crate) fn paint(p: &mut Painter) {
    if !RUNS.load(Ordering::Relaxed) {
        return;
    }
    p.set_screen_origin();
    p.set_opacity(1.0);
    let (w, h) = (p.full_w(), p.full_h());
    let text = format!("Intérieurs visités : {} sur {}", DONE.load(Ordering::Relaxed), OF.load(Ordering::Relaxed));
    look::outlined_center(p, &text, w * 0.5, h * 0.92, look::TEXT, look::PAPER);
    look::outlined_center(p, "Échap pour arrêter, ça reprendra où tu en étais", w * 0.5, h * 0.92 + 24.0, look::SMALL, look::BLUE);
}

/// The same place at each start: the pool's own numbers are not.
type Key = (u64, [i32; 3]);

fn key(i: &Interior) -> Key {
    (i.model, i.at.map(|v| (v * 10.0).round() as i32))
}

fn name(k: &Key) -> String {
    format!("{:016x}_{}_{}_{}", k.0, k.1[0], k.1[1], k.1[2])
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn is_shop(at: [f32; 3]) -> bool {
    PLACES.iter().flat_map(|p| p.1).any(|q| far(*q, at) < SHOP_M)
}

#[derive(Debug)]
enum Step {
    Next,
    /// The body is there; it loads.
    Loading { of: Interior, since: u64 },
    /// Its rooms are known: `left` are the shots to take, the next one last.
    Still { of: Interior, inside: Inside, left: Vec<Shot>, taken: u32, until: u64 },
    Taking { of: Interior, inside: Inside, left: Vec<Shot>, taken: u32, path: PathBuf, asked: bool, until: u64 },
    /// Nothing is known here: what is around comes into the pool.
    Around { until: u64 },
}

#[derive(Debug)]
struct Run {
    step: Step,
    /// Where the administrator was.
    from: [f32; 4],
    at: [f32; 3],
    look_at: u64,
    shot: Option<Shot>,
    /// The steps over the map, when the pool does not have all of it.
    steps: Option<Vec<[f32; 2]>>,
    first: usize,
    since: u64,
}

#[derive(Debug, Default)]
pub(super) struct Census {
    dir: Option<PathBuf>,
    /// Since when the player is in the world, and whether the list was written.
    here: u64,
    wrote: bool,
    known: Vec<Interior>,
    keys: HashSet<Key>,
    done: HashSet<Key>,
    /// The models whose photos are there.
    seen: HashSet<u64>,
    run: Option<Run>,
}

impl Census {
    pub fn is_on(&self) -> bool {
        self.run.is_some()
    }

    #[cfg(test)]
    pub fn pretend(dir: PathBuf) -> Census {
        Census { dir: Some(dir), ..Census::default() }
    }

    fn open(&mut self) -> Option<PathBuf> {
        if self.dir.is_none() {
            self.dir = super::studio::data().map(|d| d.join("interiors"));
        }
        let dir = self.dir.clone()?;
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!("online: interiors: no folder for them: {e}");
            return None;
        }
        Some(dir)
    }

    /// The connection is gone: it ends at the next frame, which has the game.
    pub fn lost(&mut self) {
        self.here = 0;
        STOP.store(self.is_on(), Ordering::Relaxed);
    }

    /// What was visited before.
    fn remember(&mut self, dir: &Path) {
        let text = std::fs::read_to_string(dir.join("visited.jsonl")).unwrap_or_default();
        for v in text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
            let Some(model) = v["model"].as_str().and_then(|m| u64::from_str_radix(m, 16).ok()) else { continue };
            let Ok(at) = serde_json::from_value::<[f32; 3]>(v["at"].clone()) else { continue };
            self.done.insert(key(&Interior { slot: 0, model, at, ready: true }));
            if v["photos"].as_u64().unwrap_or(0) > 0 {
                self.seen.insert(model);
            }
        }
    }

    /// Those the pool has now that were not known; written down.
    fn look(&mut self, g: &mut impl Game, dir: &Path) -> Vec<Interior> {
        let mut new = g.interiors().unwrap_or_default();
        new.retain(|i| self.keys.insert(key(i)));
        let lines = new.iter().map(|i| json!({ "model": format!("{:016x}", i.model), "at": i.at, "slot": i.slot, "ready": i.ready }));
        append(&dir.join("list.jsonl"), lines);
        self.known.extend(&new);
        new
    }

    /// In the world, an administrator: the list alone, once, without being asked.
    pub fn quiet(&mut self, g: &mut impl Game, now: u64) {
        if self.wrote {
            return;
        }
        if self.here == 0 {
            self.here = now;
        }
        if now < self.here + LIST_AFTER_MS {
            return;
        }
        self.wrote = true;
        let Some(dir) = self.open() else { return };
        let _ = std::fs::remove_file(dir.join("list.jsonl"));
        self.look(g, &dir);
        self.tell_list();
    }

    fn tell_list(&self) {
        let models: HashSet<u64> = self.known.iter().map(|i| i.model).collect();
        let side = |k: usize| self.known.iter().map(|i| i.at[k]).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        tracing::info!("online: interiors: {} in the pool, of {} models, x {:.0?}, y {:.0?}", self.known.len(), models.len(), side(0), side(1));
    }

    /// `from`: where the player stands. Or why not.
    pub fn start(&mut self, g: &mut impl Game, now: u64, from: [f32; 4]) -> Result<(), String> {
        let dir = self.open().ok_or("le dossier des intérieurs ne s'ouvre pas")?;
        (self.known, self.keys, self.done, self.seen) = Default::default();
        let _ = std::fs::remove_file(dir.join("list.jsonl"));
        self.remember(&dir);
        if self.look(g, &dir).is_empty() {
            return Err("le jeu ne donne pas la liste de ses intérieurs".into());
        }
        self.wrote = true;
        self.tell_list();
        let at = [from[0], from[1], from[2]];
        self.run = Some(Run { step: Step::Next, from, at, look_at: 0, shot: None, steps: None, first: self.known.len(), since: now });
        STOP.store(false, Ordering::Relaxed);
        RUNS.store(true, Ordering::Relaxed);
        SHOOTING.store(true, Ordering::Relaxed);
        self.count();
        Ok(())
    }

    fn count(&self) {
        let done = self.known.iter().filter(|i| self.done.contains(&key(i))).count();
        DONE.store(done as u32, Ordering::Relaxed);
        OF.store(self.known.len() as u32, Ordering::Relaxed);
    }

    /// It is over, or whatever had to end it: where the player was.
    pub fn off(&mut self, g: &mut impl Game) -> Option<[f32; 4]> {
        let run = self.run.take()?;
        RUNS.store(false, Ordering::Relaxed);
        SHOOTING.store(false, Ordering::Relaxed);
        g.film(None);
        Some(run.from)
    }

    /// One frame, the body held and unseen. Some: it is over, and what to say.
    pub fn frame(&mut self, g: &mut impl Game, now: u64, ped: Entity) -> Option<String> {
        let (Some(dir), Some(mut run)) = (self.dir.clone(), self.run.take()) else { return None };
        let said = match STOP.swap(false, Ordering::Relaxed) {
            true => Some("Recensement arrêté. Relance-le quand tu veux, il reprendra où il en était.".to_string()),
            false => {
                run.step = match std::mem::replace(&mut run.step, Step::Next) {
                    Step::Next => match self.next(g, now, ped, &mut run, &dir) {
                        Some(step) => step,
                        None => {
                            tracing::info!("online: interiors: all {} are visited in {} s", self.known.len(), now.saturating_sub(run.since) / 1_000);
                            self.run = Some(run);
                            return Some(format!("Recensement terminé : {} intérieurs visités.", self.known.len()));
                        }
                    },
                    step => self.go(g, now, ped, &mut run, step, &dir),
                };
                None
            }
        };
        g.film(run.shot);
        self.run = Some(run);
        said
    }

    fn next(&mut self, g: &mut impl Game, now: u64, ped: Entity, run: &mut Run, dir: &Path) -> Option<Step> {
        let new = self.look(g, dir);
        if run.steps.is_none() && new.iter().any(|i| far(i.at, run.at) < FAR_M && far(i.at, [run.from[0], run.from[1], 0.0]) > FAR_M) {
            tracing::info!("online: interiors: the pool only has those around the player ({} at first): the map is gone over", run.first);
            run.steps = Some(steps());
        }
        self.count();
        let left = self.known.iter().filter(|i| !self.done.contains(&key(i)));
        let of = left.min_by(|a, b| far(a.at, run.at).total_cmp(&far(b.at, run.at))).copied();
        if let Some(of) = of {
            self.stand(g, ped, run, [of.at[0], of.at[1], of.at[2] + BODY_M]);
            run.shot = Some(Shot { pos: [of.at[0], of.at[1], of.at[2] + 1.6], pitch: 0.0, yaw: 0.0, fov: Some(FOV) });
            return Some(Step::Loading { of, since: now });
        }
        let steps = run.steps.as_mut()?;
        let n = (0..steps.len()).min_by(|a, b| {
            let d = |i: &usize| (steps[*i][0] - run.at[0]).hypot(steps[*i][1] - run.at[1]);
            d(a).total_cmp(&d(b))
        })?;
        let [x, y] = steps.swap_remove(n);
        let z = g.far_height(x, y).unwrap_or(0.0).max(0.0) + 30.0;
        self.stand(g, ped, run, [x, y, z]);
        run.shot = Some(Shot { pos: [x, y, z], pitch: -20.0, yaw: 0.0, fov: Some(FOV) });
        Some(Step::Around { until: now + FIRST_MS })
    }

    fn stand(&self, g: &mut impl Game, ped: Entity, run: &mut Run, at: [f32; 3]) {
        run.at = at;
        g.set_coords_no_offset(ped, at);
    }

    fn go(&mut self, g: &mut impl Game, now: u64, ped: Entity, run: &mut Run, step: Step, dir: &Path) -> Step {
        match step {
            Step::Next => Step::Next,
            Step::Around { until } if now < until => Step::Around { until },
            Step::Around { .. } => Step::Next,
            Step::Loading { of, since } => {
                if now < run.look_at {
                    return Step::Loading { of, since };
                }
                run.look_at = now + LOOK_EVERY_MS;
                let Some(inside) = g.interior(&of) else {
                    if now < since + LOAD_MS {
                        return Step::Loading { of, since };
                    }
                    self.write(g, &of, None, 0, dir);
                    return Step::Next;
                };
                let left = if is_shop(of.at) || self.seen.contains(&of.model) { Vec::new() } else { shots(&of, &inside) };
                let wait = if left.is_empty() { DOORS_MS } else { FIRST_MS };
                if let Some(s) = left.last() {
                    self.stand(g, ped, run, [s.pos[0], s.pos[1], s.pos[2] - 0.6]);
                    run.shot = Some(*s);
                }
                Step::Still { of, inside, left, taken: 0, until: now + wait }
            }
            Step::Still { of, inside, left, taken, until } if now < until => Step::Still { of, inside, left, taken, until },
            Step::Still { of, inside, mut left, taken, .. } => {
                if left.pop().is_none() {
                    if taken > 0 {
                        self.seen.insert(of.model);
                    }
                    self.write(g, &of, Some(&inside), taken, dir);
                    return Step::Next;
                }
                let path = std::env::temp_dir().join(format!("7th-interior-{}.rgb", std::process::id()));
                let _ = std::fs::remove_file(&path);
                Step::Taking { of, inside, left, taken, path, asked: false, until: now + PHOTO_MS }
            }
            Step::Taking { of, inside, left, mut taken, path, mut asked, until } => {
                asked = asked || crate::photo::take_as(&path, PHOTO, WIDE);
                let raw = asked.then(|| std::fs::read(&path).ok()).flatten();
                if raw.is_none() && now < until {
                    return Step::Taking { of, inside, left, taken, path, asked, until };
                }
                if let Some(raw) = raw {
                    let _ = std::fs::remove_file(&path);
                    let to = dir.join(format!("{}_{taken}.jpg", name(&key(&of))));
                    std::thread::spawn(move || super::developed(&raw).map(|jpeg| std::fs::write(to, jpeg)));
                    taken += 1;
                }
                if let Some(s) = left.last() {
                    self.stand(g, ped, run, [s.pos[0], s.pos[1], s.pos[2] - 0.6]);
                    run.shot = Some(*s);
                }
                Step::Still { of, inside, left, taken, until: now + NEXT_MS }
            }
        }
    }

    fn write(&mut self, g: &mut impl Game, of: &Interior, inside: Option<&Inside>, photos: u32, dir: &Path) {
        let doors = g.map_doors(of.at, DOORS_M).unwrap_or_default();
        let doors: Vec<Value> = doors.iter().map(|d| json!({ "id": format!("{:016x}", d.id), "at": d.at, "flags": d.flags })).collect();
        let ground = g.ground([of.at[0], of.at[1], of.at[2] + 1.0]);
        let mut line = json!({
            "model": format!("{:016x}", of.model), "at": of.at, "ready": inside.is_some(),
            "photos": photos, "shop": is_shop(of.at), "doors": doors, "ground": ground,
        });
        if let Some(i) = inside {
            line["rooms"] = i.rooms.iter().map(|r| json!({ "name": format!("{:08x}", r.name), "flags": r.flags, "min": r.min, "max": r.max })).collect();
            line["portals"] = i.portals.iter().map(|p| Value::from(hex(p))).collect();
            line["axes"] = json!(i.axes);
            line["cell"] = hex(&i.cell).into();
        }
        append(&dir.join("visited.jsonl"), std::iter::once(line));
        self.done.insert(key(of));
        self.count();
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn append(to: &Path, lines: impl Iterator<Item = Value>) {
    let text: String = lines.map(|l| format!("{l}\n")).collect();
    let file = std::fs::OpenOptions::new().create(true).append(true).open(to);
    if let Err(e) = file.and_then(|mut f| f.write_all(text.as_bytes())) {
        tracing::warn!("online: interiors: what was found is not written: {e}");
    }
}

fn steps() -> Vec<[f32; 2]> {
    let along = |k: usize| (0..).map(move |n| MAP.0[k] + n as f32 * STEP_M).take_while(move |v| *v <= MAP.1[k]);
    along(0).flat_map(|x| along(1).map(move |y| [x, y])).collect()
}

/// Each of its largest rooms, from one corner to the other; the largest one last.
fn shots(of: &Interior, inside: &Inside) -> Vec<Shot> {
    let size = |r: &crate::house::rooms::Room| (r.max[0] - r.min[0]) * (r.max[1] - r.min[1]);
    let mut rooms: Vec<_> = inside.rooms.iter().skip(1).filter(|r| (3.0..2_000.0).contains(&size(r)) && r.max[2] - r.min[2] > 1.8).collect();
    rooms.sort_by(|a, b| size(a).total_cmp(&size(b)));
    let first = rooms.len().saturating_sub(MOST_SHOTS);
    let shot = |r: &&crate::house::rooms::Room| {
        let aside = |k: usize| ((r.max[k] - r.min[k]) * 0.2).min(0.6);
        let eye = inside.world(of.at, [r.min[0] + aside(0), r.min[1] + aside(1), r.min[2] + 1.7]);
        let to = inside.world(of.at, [r.max[0] - aside(0), r.max[1] - aside(1), r.min[2] + 0.9]);
        let d: [f32; 3] = std::array::from_fn(|k| to[k] - eye[k]);
        Shot { pos: eye, pitch: d[2].atan2(d[0].hypot(d[1])).to_degrees(), yaw: (-d[0]).atan2(d[1]).to_degrees(), fov: Some(FOV) }
    };
    rooms[first..].iter().map(shot).collect()
}
