//! Two photos of each vehicle the dealer sells, taken in the game itself: three quarters of its
//! front, then of its back, in a white room ([`room`]).
//!
//! An administrator starts it from their panel, where the line is only while a photo is missing. The
//! server puts them alone where the interiors are drawn; the room is 60 m under them, shown by
//! [`Scene`] as an interior is, so whatever ends it leaves nothing of it. The one vehicle there is, or
//! is on its way, is taken away by [`Cars::sweep`], which goes on after the end. What is kept is
//! never taken again: it can be stopped and goes on where it was.
//!
//! The photos are shared as the furniture's are ([`super::share`]), but every player has them, a few
//! at a time: those the phone's page shows.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use larp_ui::views::Painter;
use serde_json::{Value, json};
use seventh_house::dealer::Model;
use seventh_house::page::Picture;
use seventh_house::vehicles::{self, photo_key, photo_of};
use seventh_house::Plan;
use seventh_proto::condition::Condition;

use super::album::{self, Album, Errand, Kind, Shown, Word};
use super::room::{self, Sight};
use super::set::Bounds;
use super::share::{List, Share};
use super::{AT, BLANKS, FIRST_MS, LEAST_LIGHT, PICTURE_MS, SET_MS, SHOOTING, STILL_FRAMES, UNKNOWN_MS, WIDEST};
use crate::condition::{self, Change};
use crate::engine::PedTask;
use crate::homes::calls::{Calls, For, Got};
use crate::house::scene::{Scene, State, View};
use crate::look;
use crate::natives::{Entity, Game};

/// A model is waited for this long, then the vehicle itself.
const LOAD_MS: u64 = 12_000;
const MAKE_MS: u64 = 12_000;
/// As in `garage.rs`: its paint, and anything else, only then.
const PAINT_MS: u64 = 1_500;
const NEW_MS: u64 = 1_800;
/// It comes down on its wheels.
const SETTLE_MS: u64 = 900;
const DROP_M: f32 = 0.02;
/// Farther than this from where it should stand (metres), or leaning more (radians), it fell.
const OFF_M: f32 = 0.35;
const LEANS: f32 = 0.12;
/// Then its textures come and the picture settles; less once the camera only goes around it.
const STILL_MS: u64 = 900;
const TURN_MS: u64 = 600;
/// The last pictures are developed by then.
const CUT_MS: u64 = 20_000;
/// Vehicles the game has, none of which comes, one after the other, before it stops.
const MISSES: u32 = 6;
/// The server is not heard of for that long after the panel's line was chosen.
const ASKED_MS: u64 = 60_000;
/// Which there are on the server is asked again after this, when the page shows some that are missing.
const LIST_MS: u64 = 60_000;
/// In the world for so long before the photos nobody waits for begin to come.
const FETCH_AFTER_MS: u64 = 15_000;
/// Models looked for in the game's own list, a frame.
const LOOKS: usize = 4;
/// What is taken away: asked again this often, and so many times.
const GONE_AGAIN_MS: u64 = 500;
const GONE_TRIES: u32 = 60;
/// One nobody told the size of.
const USUAL: Bounds = ([-1.0, -2.4, -0.6], [1.0, 2.4, 0.9]);
const MOST_ASKED: usize = 1_000;

/// What the page asks for, on the phone's thread.
static ASKED: Mutex<Vec<(u64, bool)>> = Mutex::new(Vec::new());
/// It has the player: their keys do nothing but stop it.
static RUNS: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// Vehicles whose photos are there, and all of them; 0: it is not known.
static DONE: AtomicU32 = AtomicU32::new(0);
static OF: AtomicU32 = AtomicU32::new(0);

/// The page shows these vehicles, from the front or from the back.
pub(crate) fn ask(ids: impl Iterator<Item = u64>, back: bool) {
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    asked.extend(ids.map(|id| (id, back)));
    asked.truncate(MOST_ASKED);
}

/// How many vehicles have their photos and how many there are, while one has not.
pub(crate) fn left() -> Option<(usize, usize)> {
    let (done, of) = (DONE.load(Ordering::Relaxed) as usize, OF.load(Ordering::Relaxed) as usize);
    (done < of).then_some((done, of))
}

/// The keys held: whether they are the studio's.
pub(crate) fn keys(down: &[u8]) -> bool {
    let runs = RUNS.load(Ordering::Relaxed);
    if runs && down.contains(&super::ESCAPE) {
        STOP.store(true, Ordering::Relaxed);
    }
    runs
}

/// Under what is photographed: how far it is, and how it is stopped.
pub(crate) fn paint(p: &mut Painter) {
    let Some((done, of)) = left().filter(|_| RUNS.load(Ordering::Relaxed)) else { return };
    p.set_screen_origin();
    p.set_opacity(1.0);
    let (w, h) = (p.full_w(), p.full_h());
    look::outlined_center(p, &format!("Photos des véhicules : {done} sur {of}"), w * 0.5, h * 0.92, look::TEXT, look::PAPER);
    look::outlined_center(p, "Échap pour arrêter", w * 0.5, h * 0.92 + 24.0, look::SMALL, look::BLUE);
}

fn all() -> impl Iterator<Item = &'static Model> {
    vehicles::sold().iter().flat_map(|c| &c.cars)
}

/// A vehicle, and the photos it still needs.
#[derive(Debug, Default)]
struct Job {
    model: u64,
    /// From the back or not, the next one last.
    sides: Vec<bool>,
}

#[derive(Debug)]
enum Step {
    Room { until: u64 },
    Next,
    Loading { since: u64 },
    Making { since: u64 },
    /// Only just made: left alone, then painted.
    New { since: u64, painted: bool },
    Settling { until: u64 },
    Still { until: u64, frames: u32 },
    Taking { path: PathBuf, asked: bool, until: u64 },
}

struct Run {
    step: Step,
    left: VecDeque<Job>,
    job: Job,
    /// On its way, or there.
    ticket: Option<u32>,
    car: Option<Entity>,
    bounds: Bounds,
    sight: Sight,
    /// Photos to be taken once more at the end.
    again: Vec<u64>,
    last_round: bool,
    missing: Vec<u64>,
    /// Models the game has that did not come, since the last that did.
    misses: u32,
    came: usize,
    taken: u32,
    since: u64,
    /// Of the usual light.
    light: f32,
    /// What the lamps were last asked to be.
    lit: Option<(bool, f32)>,
    blanks: u8,
    /// The last pictures are being developed; not for ever.
    cutting: Option<u64>,
    /// It cannot go on, and why.
    trouble: Option<String>,
}

impl Run {
    fn new(left: VecDeque<Job>, now: u64, aspect: f32) -> Run {
        let standing = ([USUAL.0[0], USUAL.0[1], 0.0], [USUAL.1[0], USUAL.1[1], USUAL.1[2] - USUAL.0[2]]);
        Run {
            step: Step::Room { until: now + SET_MS },
            left,
            job: Job::default(),
            ticket: None,
            car: None,
            bounds: USUAL,
            sight: room::sight(0, &standing, false, aspect),
            again: Vec::new(),
            last_round: false,
            missing: Vec::new(),
            misses: 0,
            came: 0,
            taken: 0,
            since: now,
            light: 1.0,
            lit: None,
            blanks: 0,
            cutting: None,
            trouble: None,
        }
    }

    /// How high its middle is when its wheels are on the floor.
    fn stands_at(&self) -> f32 {
        -self.bounds.0[2]
    }

    /// The vehicle there is, or is on its way, to be taken away.
    fn let_go(&mut self) -> Option<Going> {
        let (ticket, car) = (self.ticket.take(), self.car.take());
        (ticket.is_some() || car.is_some()).then_some(Going { ticket, car, next: 0, tries: 0 })
    }

    /// Tried once more at the end; then the game does not have it.
    fn did_not_come(&mut self, g: &mut impl Game) -> Step {
        let job = std::mem::take(&mut self.job);
        g.free_model(job.model);
        if g.model_valid(job.model) {
            self.misses += 1;
        }
        if self.last_round {
            self.missing.push(job.model);
        } else {
            self.again.extend(job.sides.iter().map(|b| photo_key(job.model, *b)));
        }
        Step::Next
    }
}

/// As the dealer shows it: in its first colours, clean and whole, shut, and all of it off.
fn paint_car(g: &mut impl Game, car: Entity) {
    g.apply_preset(car, 0);
    if let Some(have) = g.condition(car, 0, None) {
        condition::changes(&have, &Condition::default(), None).into_iter().for_each(|c| g.change(car, c));
    }
    g.change(car, Change::Lights(false));
    g.change(car, Change::Engine(false));
}

fn photo(id: u64, back: bool, url: Option<String>) -> Value {
    json!({ "push": "car.photo", "id": format!("{id:016x}"), "back": back, "url": url })
}

/// A vehicle to be taken away, made or not yet.
struct Going {
    ticket: Option<u32>,
    car: Option<Entity>,
    next: u64,
    tries: u32,
}

#[derive(Default)]
pub(in crate::homes) struct Cars {
    dir: Option<PathBuf>,
    album: Option<Album>,
    /// By [`photo_key`], as everything here.
    have: HashSet<u64>,
    none: HashSet<u64>,
    listed: bool,
    share: Share,
    /// When the server was last asked which it has.
    list_at: u64,
    /// When all of the server's begin to come here, and whether it was asked which there are.
    fetch_at: Option<u64>,
    fetches: bool,
    /// Shown by the page and not there yet; and what the album is reading for it, in order.
    wanted: HashSet<u64>,
    reading: VecDeque<Vec<u64>>,
    /// For the page.
    says: Vec<Value>,
    /// How many models were looked for in the game's own list, and those it does not have.
    looked: usize,
    lacks: Vec<u64>,
    /// An administrator wants to take them, since then.
    on: Option<u64>,
    /// It is to end at the next frame, which has the game.
    pub over: bool,
    /// Because the connection went: the server then puts the player back by itself.
    pub cut: bool,
    run: Option<Run>,
    out: usize,
    going: Vec<Going>,
}

impl Cars {
    /// With its photos there, all but those of these vehicles already in it.
    #[cfg(test)]
    pub fn pretend(dir: PathBuf, but: &[u64]) -> Cars {
        let have = all().filter(|m| !but.contains(&m.id)).flat_map(|m| [false, true].map(|b| photo_key(m.id, b))).collect();
        let share = Share { kind: Kind::Cars, settled: true, list: List::Known, ..Share::default() };
        Cars { album: Album::of(dir.clone(), Kind::Cars), dir: Some(dir), have, listed: true, share, ..Cars::default() }
    }

    /// The photos of this machine are looked at, once.
    fn open(&mut self) {
        self.share.kind = Kind::Cars;
        if self.dir.is_none() {
            self.dir = album::folder(Kind::Cars);
        }
        if self.album.is_none() {
            self.album = self.dir.clone().and_then(|dir| Album::of(dir, Kind::Cars));
            if let Some(a) = &self.album {
                a.ask(Errand::List);
            }
        }
    }

    /// Not to be taken: it is there, or on the server, or not in the game.
    fn done(&self, key: u64) -> bool {
        self.have.contains(&key) || self.none.contains(&key) || self.share.there.contains(&key)
    }

    /// The photos a vehicle still needs.
    fn sides(&self, model: u64) -> Vec<bool> {
        [true, false].into_iter().filter(|b| !self.done(photo_key(model, *b))).collect()
    }

    fn count(&self, admin: bool) {
        let known = admin && self.listed && self.share.settled;
        let done = if known { all().filter(|m| self.sides(m.id).is_empty()).count() } else { 0 };
        DONE.store(done as u32, Ordering::Relaxed);
        OF.store(if known { all().count() as u32 } else { 0 }, Ordering::Relaxed);
    }

    // ---- the photos, for everyone --------------------------------------------------------------

    /// Every frame, wherever the player is: what the page shows and what the album says. What the
    /// page is to be told comes with it.
    pub fn hear(&mut self, g: &mut impl Game, now: u64) -> Vec<Value> {
        self.sweep(g, now);
        let asked = std::mem::take(&mut *ASKED.lock().unwrap_or_else(|e| e.into_inner()));
        if !asked.is_empty() {
            self.open();
        }
        for (id, back) in asked {
            if vehicles::find(id).is_some() && self.album.is_some() {
                self.wanted.insert(photo_key(id, back));
            } else {
                self.says.push(photo(id, back, None));
            }
        }
        while let Some(word) = self.album.as_ref().and_then(Album::word) {
            self.heard(word);
        }
        self.settle(now);
        std::mem::take(&mut self.says)
    }

    fn say(&mut self, key: u64, url: Option<String>) {
        if let Some((id, back)) = photo_of(key) {
            self.says.push(photo(id, back, url));
        }
    }

    fn heard(&mut self, word: Word) {
        match word {
            Word::Listed { have, none } => (self.have, self.none, self.listed) = (have, none, true),
            Word::Read(pictures) => {
                let mut asked = self.reading.pop_front().unwrap_or_default();
                for Picture { key, picture } in pictures {
                    asked.retain(|k| *k != key);
                    self.say(key, picture);
                }
                // Their files are no good, or gone: the server may still have them.
                for key in asked {
                    self.have.remove(&key);
                    self.wanted.insert(key);
                }
            }
            Word::Shown { .. } => {}
            Word::Bytes { key, jpeg } => self.share.read(key, jpeg),
            Word::Came(p) => {
                self.have.insert(p.key);
                self.none.remove(&p.key);
            }
            Word::Blank { keys, why } => {
                self.out = self.out.saturating_sub(1);
                let Some(run) = &mut self.run else { return };
                run.blanks += 1;
                if !run.last_round {
                    run.again.extend(keys);
                }
                if run.blanks >= BLANKS {
                    run.trouble = Some(why.into());
                }
            }
            Word::Kept { new, unseen, burnt } => {
                self.out = self.out.saturating_sub(1);
                for p in &new {
                    let (to, from) = if p.picture.is_some() { (&mut self.have, &mut self.none) } else { (&mut self.none, &mut self.have) };
                    to.insert(p.key);
                    from.remove(&p.key);
                }
                if let Some(run) = &mut self.run {
                    run.blanks = 0;
                    if !burnt.is_empty() {
                        run.light = (run.light * 0.6).max(LEAST_LIGHT);
                    }
                    if !run.last_round {
                        run.again.extend(unseen.into_iter().chain(burnt));
                    }
                }
            }
            Word::Failed(why) => {
                self.out = self.out.saturating_sub(1);
                if let Some(run) = &mut self.run {
                    run.trouble = Some(why);
                }
            }
        }
    }

    /// What the page waits for and is known: it is there, or nowhere.
    fn settle(&mut self, now: u64) {
        if !self.listed || self.wanted.is_empty() {
            return;
        }
        let here: Vec<u64> = self.wanted.intersection(&self.have).copied().collect();
        self.wanted.retain(|k| !self.have.contains(k));
        // One each: the page has them as they come.
        for key in here {
            if let Some(a) = &self.album {
                a.ask(Errand::Read(vec![key]));
                self.reading.push_back(vec![key]);
            }
        }
        let s = &self.share;
        let nowhere = |k: &u64| {
            let there = s.there.contains(k) && !(s.gave_up(*k) && !s.coming.contains(k));
            self.none.contains(k) || s.refused(now) || s.list == List::Known && !there
        };
        let gone: Vec<u64> = self.wanted.iter().copied().filter(nowhere).collect();
        for key in gone {
            self.wanted.remove(&key);
            self.say(key, None);
        }
    }

    /// Every frame in the world: the photos the page shows come from the server, and those an
    /// administrator took go there.
    pub fn share(&mut self, now: u64, calls: &mut Calls, admin: bool) {
        // Everyone has them before they open the dealer's page, once the world is there.
        if admin || now >= *self.fetch_at.get_or_insert(now + FETCH_AFTER_MS) {
            self.open();
        }
        if !self.listed {
            return;
        }
        let waits = self.wanted.iter().any(|k| !self.share.there.contains(k)) || !std::mem::replace(&mut self.fetches, true);
        if waits && (self.list_at == 0 || now >= self.list_at + LIST_MS) {
            self.list_at = now;
            self.share.look_again();
        }
        if let Some(a) = &self.album {
            self.share.step(now, &self.have, &self.wanted, admin, a, calls);
        }
        self.count(admin);
    }

    pub fn got(&mut self, now: u64, then: &For, got: &Result<Got, String>) -> bool {
        if !self.share.got(now, then, got, self.album.as_ref()) {
            return false;
        }
        if let (For::Picture { key }, Ok(Got::File { data, .. })) = (then, got)
            && data.starts_with(&[0xFF, 0xD8])
        {
            // The album is writing it.
            self.have.insert(*key);
            if self.wanted.remove(key) {
                self.say(*key, Some(crate::homes::url(data)));
            }
        }
        true
    }

    /// The models the game's own list does not have, once all were looked for.
    pub fn look(&mut self, g: &mut impl Game) -> Option<Vec<String>> {
        let of = all().count();
        if self.looked >= of {
            return None;
        }
        for m in all().skip(self.looked).take(LOOKS) {
            if !g.model_valid(m.id) {
                self.lacks.push(m.id);
            }
        }
        self.looked += LOOKS;
        // Of a list that has almost nothing, nothing is known.
        let known = self.looked >= of && !self.lacks.is_empty() && self.lacks.len() * 2 < of;
        known.then(|| self.lacks.iter().map(|id| format!("{id:016x}")).collect())
    }

    pub fn lost(&mut self) {
        self.share.lost();
        (self.over, self.cut) = (self.on.is_some(), self.on.is_some());
        self.count(false);
    }

    // ---- taking them ---------------------------------------------------------------------------

    pub fn is_on(&self) -> bool {
        self.on.is_some()
    }

    /// An administrator wants them taken: whether there is any to take.
    pub fn want(&mut self, now: u64) -> bool {
        let some = self.listed && self.share.settled && self.album.is_some() && all().any(|m| !self.sides(m.id).is_empty());
        if some && self.on.is_none() {
            (self.on, self.over, self.cut) = (Some(now), false, false);
        }
        some
    }

    /// The server did not take them there in time.
    pub fn is_late(&self, now: u64) -> bool {
        self.on.is_some_and(|since| now >= since + ASKED_MS)
    }

    /// The room, lit for a side.
    pub fn show(&self, scene: &mut Scene, back: bool, light: f32) {
        let plan = Plan { items: Vec::new(), lights: room::lamps(back, light), ..Plan::default() };
        scene.show_as(&plan, AT, &View { hall: true, ..View::default() });
    }

    /// Nothing of it goes on: the vehicle leaves, the rest goes with the scene and the interior.
    pub fn off(&mut self, g: &mut impl Game, now: u64) {
        (self.on, self.over, self.cut) = (None, false, false);
        if RUNS.swap(false, Ordering::Relaxed) {
            SHOOTING.store(false, Ordering::Relaxed);
        }
        STOP.store(false, Ordering::Relaxed);
        let Some(mut run) = self.run.take() else { return };
        if let Step::Taking { path, .. } = &run.step {
            let _ = std::fs::remove_file(path);
        }
        if run.job.model != 0 {
            g.free_model(run.job.model);
        }
        self.going.extend(run.let_go());
        self.sweep(g, now);
    }

    /// The world went with all that was in it.
    pub fn world_gone(&mut self, g: &mut impl Game) {
        self.off(g, 0);
        self.going.clear();
    }

    /// The vehicles on their way out: one may still be being made.
    fn sweep(&mut self, g: &mut impl Game, now: u64) {
        self.going.retain_mut(|c| {
            if let Some(t) = c.ticket {
                match g.poll_ped(t) {
                    PedTask::Waiting => return true,
                    PedTask::Refused => return false,
                    PedTask::Done(car) => (c.ticket, c.car) = (None, Some(car)),
                }
            }
            let Some(car) = c.car.filter(|car| g.entity_exists(*car)) else { return false };
            if now >= c.next {
                if c.tries >= GONE_TRIES {
                    tracing::warn!("online: homes: a vehicle of the studio does not leave");
                    return false;
                }
                (c.next, c.tries) = (now + GONE_AGAIN_MS, c.tries + 1);
                g.hide_vehicle(car, true);
                g.delete_vehicle(car);
            }
            true
        });
    }

    /// One frame of it, the player being there, unseen. `Some`: it is over, and what they are told.
    pub fn frame(&mut self, g: &mut impl Game, now: u64, aspect: f32, scene: &mut Scene) -> Option<String> {
        if self.run.is_none() {
            let left: VecDeque<Job> = all().map(|m| Job { model: m.id, sides: self.sides(m.id) }).filter(|j| !j.sides.is_empty()).collect();
            tracing::info!("online: homes: {} vehicles to photograph", left.len());
            STOP.store(false, Ordering::Relaxed);
            RUNS.store(true, Ordering::Relaxed);
            self.run = Some(Run::new(left, now, aspect));
        }
        // Another photo may have ended meanwhile.
        SHOOTING.store(true, Ordering::Relaxed);
        let run = self.run.as_mut()?;
        g.film(Some(run.sight.shot(AT)));
        let why = if STOP.swap(false, Ordering::Relaxed) {
            None
        } else if let Some(why) = run.trouble.take() {
            Some(why)
        } else {
            match self.go(g, now, aspect, scene) {
                Ok(false) => return None,
                Ok(true) => {
                    let run = self.run.as_ref()?;
                    tracing::info!("online: homes: the vehicles are photographed: {} pictures in {} s", run.taken, now.saturating_sub(run.since) / 1_000);
                    return Some("Les véhicules sont photographiés.".into());
                }
                Err(why) => Some(why),
            }
        };
        let done = all().filter(|m| self.sides(m.id).is_empty()).count();
        let so_far = format!("{done} sur {}. Relance-les depuis F6 pour continuer", all().count());
        Some(match why {
            None => format!("Photos des véhicules arrêtées : {so_far}."),
            Some(why) => {
                tracing::warn!("online: homes: no photos of the vehicles: {why}");
                format!("Les photos des véhicules sont arrêtées, {why} : {so_far}.")
            }
        })
    }

    /// Whether all is done.
    fn go(&mut self, g: &mut impl Game, now: u64, aspect: f32, scene: &mut Scene) -> Result<bool, String> {
        let Some(mut run) = self.run.take() else { return Ok(false) };
        let done = self.step(&mut run, g, now, aspect, scene);
        self.run = Some(run);
        done
    }

    fn step(&mut self, run: &mut Run, g: &mut impl Game, now: u64, aspect: f32, scene: &mut Scene) -> Result<bool, String> {
        if let State::Failed(why) = scene.state() {
            return Err(format!("le décor n'a pas pu être fait ({why})"));
        }
        let back = run.job.sides.last().copied().unwrap_or(false);
        if run.lit != Some((back, run.light)) {
            run.lit = Some((back, run.light));
            self.show(scene, back, run.light);
        }
        run.step = match std::mem::replace(&mut run.step, Step::Next) {
            Step::Room { until } if scene.stands_as_asked() => {
                tracing::debug!("online: homes: the room stands, {} ms before its time", until.saturating_sub(now));
                Step::Next
            }
            Step::Room { until } if now >= until => return Err("le décor n'arrive pas".into()),
            Step::Room { until } => Step::Room { until },
            Step::Next => match self.next(run, g, now) {
                Some(step) => step,
                None => return Ok(true),
            },
            Step::Loading { since } => {
                let (model, waited) = (run.job.model, now.saturating_sub(since));
                if g.request_model(model) {
                    run.bounds = g.model_size(model).unwrap_or(USUAL);
                    Step::Making { since: now }
                } else if waited >= LOAD_MS || waited >= UNKNOWN_MS && !g.model_valid(model) {
                    run.did_not_come(g)
                } else {
                    Step::Loading { since }
                }
            }
            Step::Making { since } => {
                if run.ticket.is_none() {
                    let at = [AT[0], AT[1], AT[2] + run.stands_at() + DROP_M];
                    run.ticket = g.start_vehicle(run.job.model, at, 0.0);
                }
                match run.ticket.map(|t| g.poll_ped(t)) {
                    Some(PedTask::Done(car)) => {
                        // Nothing hurts it, and nobody sees it yet.
                        g.keep_vehicle(car, true);
                        g.hide_vehicle(car, true);
                        (run.ticket, run.car) = (None, Some(car));
                        Step::New { since: now, painted: false }
                    }
                    Some(PedTask::Refused) => {
                        run.ticket = None;
                        run.did_not_come(g)
                    }
                    _ if now.saturating_sub(since) >= MAKE_MS => {
                        self.going.extend(run.let_go());
                        run.did_not_come(g)
                    }
                    _ => Step::Making { since },
                }
            }
            step => {
                // The game may take it away by itself.
                let Some(car) = run.car.filter(|car| g.entity_exists(*car)) else {
                    run.car = None;
                    if let Step::Taking { path, .. } = &step {
                        let _ = std::fs::remove_file(path);
                    }
                    run.step = run.did_not_come(g);
                    return Ok(false);
                };
                self.with(run, car, step, g, now, aspect, scene)?
            }
        };
        Ok(false)
    }

    /// The vehicle is there.
    #[allow(clippy::too_many_arguments)]
    fn with(&mut self, run: &mut Run, car: Entity, step: Step, g: &mut impl Game, now: u64, aspect: f32, scene: &Scene) -> Result<Step, String> {
        let high = run.stands_at();
        Ok(match step {
            Step::New { since, painted } if now >= since + NEW_MS => {
                if !painted {
                    paint_car(g, car);
                }
                g.set_coords_no_offset(car, [AT[0], AT[1], AT[2] + high + DROP_M]);
                g.set_rotation(car, [0.0; 3]);
                g.hide_vehicle(car, false);
                Step::Settling { until: now + SETTLE_MS }
            }
            Step::New { since, painted } => {
                let due = now >= since + PAINT_MS;
                if due && !painted {
                    paint_car(g, car);
                }
                Step::New { since, painted: painted || due }
            }
            Step::Settling { until } if now < until => Step::Settling { until },
            Step::Settling { .. } => {
                let at = g.coords(car).unwrap_or([f32::MAX; 3]);
                let leans = g.rotation(car).is_none_or(|r| r[0].abs().max(r[1].abs()) > LEANS);
                let off = (at[0] - AT[0]).hypot(at[1] - AT[1]).max((at[2] - AT[2] - high).abs());
                g.freeze(car, true);
                let z = if off > OFF_M || leans {
                    tracing::debug!("online: homes: vehicle {:016x} fell or leans: put back", run.job.model);
                    g.set_coords_no_offset(car, [AT[0], AT[1], AT[2] + high]);
                    g.set_rotation(car, [0.0; 3]);
                    high
                } else {
                    at[2] - AT[2]
                };
                let b = &mut run.bounds;
                (b.0[2], b.1[2]) = (b.0[2] + z, b.1[2] + z);
                (run.came, run.misses) = (run.came + 1, 0);
                self.aim(run, g, now, aspect, STILL_MS)
            }
            // The lamps of this side stand with the room, a frame or two after they were asked for.
            Step::Still { until, frames } if now < until || frames < STILL_FRAMES || !scene.stands_as_asked() => {
                if now >= until + SET_MS {
                    return Err("le décor n'arrive pas".into());
                }
                Step::Still { until, frames: frames + 1 }
            }
            Step::Still { .. } => {
                run.taken += 1;
                // Never the name of one before: that one may still come, late.
                static PICTURES: AtomicU32 = AtomicU32::new(0);
                let n = PICTURES.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!("7th-cars-{}-{n}.rgb", std::process::id()));
                Step::Taking { path, asked: false, until: now + PICTURE_MS }
            }
            Step::Taking { path, asked, until } => {
                if asked && path.is_file() {
                    if let Some(a) = &self.album {
                        a.ask(Errand::Develop { picture: path, frame: room::frame(aspect), shown: Shown::One(run.sight), strict: !run.last_round });
                        self.out += 1;
                    }
                    run.job.sides.pop();
                    if run.job.sides.is_empty() {
                        g.free_model(run.job.model);
                        self.going.extend(run.let_go());
                        run.job = Job::default();
                        Step::Next
                    } else {
                        self.aim(run, g, now, aspect, TURN_MS)
                    }
                } else if now >= until {
                    let _ = std::fs::remove_file(path);
                    return Err("le jeu n'a pas laissé d'image".into());
                } else {
                    let asked = asked || crate::photo::take_as(&path, room::frame(aspect), WIDEST);
                    Step::Taking { path, asked, until }
                }
            }
            step => step,
        })
    }

    /// The camera goes to the next side.
    fn aim(&self, run: &mut Run, g: &mut impl Game, now: u64, aspect: f32, still: u64) -> Step {
        let back = run.job.sides.last().copied().unwrap_or(false);
        run.sight = room::sight(photo_key(run.job.model, back), &run.bounds, back, aspect);
        g.film(Some(run.sight.shot(AT)));
        // The next one is on its way meanwhile.
        if let Some(next) = run.left.front() {
            let _ = g.request_model(next.model);
        }
        Step::Still { until: now + if run.taken == 0 { FIRST_MS } else { still }, frames: 0 }
    }

    /// The next vehicle, or the end of it (`None`).
    fn next(&mut self, run: &mut Run, g: &mut impl Game, now: u64) -> Option<Step> {
        if run.misses >= MISSES {
            run.trouble = Some("aucun véhicule n'arrive".into());
            return Some(Step::Next);
        }
        while let Some(mut job) = run.left.pop_front() {
            // Another administrator may have taken it since.
            job.sides.retain(|b| !self.done(photo_key(job.model, *b)));
            if !job.sides.is_empty() {
                let _ = g.request_model(job.model);
                run.job = job;
                return Some(Step::Loading { since: now });
            }
        }
        if self.out > 0 {
            if now >= *run.cutting.get_or_insert(now + CUT_MS) {
                run.trouble = Some("les photos ne se développent pas".into());
            }
            return Some(Step::Next);
        }
        run.cutting = None;
        if !run.last_round {
            run.last_round = true;
            let mut sides: HashMap<u64, Vec<bool>> = HashMap::new();
            for (model, back) in std::mem::take(&mut run.again).into_iter().filter_map(photo_of) {
                sides.entry(model).or_default().push(back);
            }
            run.left = all().filter_map(|m| Some(Job { model: m.id, sides: sides.remove(&m.id)? })).collect();
            return Some(Step::Next);
        }
        let missing = std::mem::take(&mut run.missing);
        if missing.is_empty() {
            return None;
        }
        // When most of what was tried did not come, it is not that the game does not have it.
        if run.came + self.have.len() / 2 <= missing.len() {
            run.trouble = Some("le jeu ne montre presque aucun véhicule".into());
        } else if let Some(a) = &self.album {
            tracing::info!("online: homes: the game does not show {} vehicles of the dealer's", missing.len());
            a.ask(Errand::Missing(missing.iter().flat_map(|m| [photo_key(*m, false), photo_key(*m, true)]).collect()));
            self.out += 1;
        }
        Some(Step::Next)
    }
}

#[cfg(test)]
mod tests;
