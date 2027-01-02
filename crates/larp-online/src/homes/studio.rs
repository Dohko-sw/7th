//! A photo of each object of the catalogue, taken in the game itself: an administrator sees a
//! piece before putting it down.
//!
//! While it runs the interior being drawn leaves the world and a plain set ([`set`]) takes its
//! place, 60 m under it: [`Scene`] shows it as it would a plan, some 27 objects at a time, so
//! whatever ends it (the player goes out, the world goes) leaves nothing behind either. Each
//! picture the engine leaves is cut and kept by a thread ([`album`]); what is kept is never taken
//! again, so it can be stopped and goes on where it was. The administrators share them through the
//! server ([`share`]): one of them takes a photo, all have it.

mod album;
mod cars;
mod goods;
pub(crate) mod room;
pub(crate) mod set;
mod share;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use seventh_house::Plan;
use seventh_house::catalogue;
use seventh_house::made;
use seventh_house::page::{Picture, Push as Tells};
use seventh_house::talk::VOID;

use super::SHOOTING;
use super::calls::{Calls, For, Got};
use super::page::Desk;
use crate::house::scene::{Scene, State, View};
use crate::natives::{Game, Shot};
use album::{Album, Errand, Kind, Shown, Word};
pub use album::keep_in;
pub(super) use album::data;
pub(crate) use cars::{ask as ask_cars, keys as cars_keys, left as cars_left, paint as paint_cars};
pub(super) use cars::Cars;
pub(super) use goods::Goods;
pub(crate) use goods::{Sort, ask as ask_good, keys as goods_keys, left as goods_left, paint as paint_goods};
use set::{Bounds, Cut};

/// Under the interiors, whose player stays above, unseen.
const AT: [f32; 3] = [VOID[0], VOID[1], VOID[2] - 60.0];
const SIZES_A_FRAME: usize = 40;
/// The models of a picture are waited for this long; those the game says it does not have, less.
const LOAD_MS: u64 = 7_000;
const UNKNOWN_MS: u64 = 1_200;
/// Then for the objects themselves, and for the set around them.
const STAND_MS: u64 = 8_000;
const SET_MS: u64 = 25_000;
/// Once they stand: their textures come and the picture settles. Longer when the set is a new one,
/// and longer still for the first, coming from somewhere else.
const STILL_MS: u64 = 900;
const NEW_SET_MS: u64 = 1_500;
const FIRST_MS: u64 = 3_000;
const STILL_FRAMES: u32 = 24;
/// The engine's picture comes within a frame or two.
const PICTURE_MS: u64 = 8_000;
const WIDEST: usize = 2_048;
/// The walls of the interior are waited for that long before it is shown again.
const BACK_MS: u64 = 8_000;
/// Photos said in one message to the page.
const SAID_AT_ONCE: usize = 24;
/// Pictures without anything in them, one after the other, before it stops.
const BLANKS: u8 = 3;
/// Of the usual light: at least, and what those that were too bright are taken again with.
const LEAST_LIGHT: f32 = 0.1;
const AGAIN_LIGHT: f32 = 0.4;
const ESCAPE: u8 = crate::menu::vk::ESCAPE;

/// Objects in front of the camera.
#[derive(Default)]
struct Sheet {
    class: usize,
    models: Vec<u64>,
    cuts: Vec<Cut>,
}

enum Step {
    /// The size of so many is known.
    Sizing(usize),
    Loading { sheet: Sheet, since: u64 },
    Standing { sheet: Sheet, since: u64 },
    Still { sheet: Sheet, until: u64, frames: u32 },
    Taking { sheet: Sheet, path: PathBuf, asked: bool, until: u64 },
    /// The last pictures are being cut.
    Cutting,
    /// The interior comes back behind the set.
    Back { until: u64 },
}

struct Run {
    step: Step,
    sizes: HashMap<u64, Bounds>,
    left: BTreeMap<usize, Vec<u64>>,
    /// Those that did not come: tried once more at the end.
    again: Vec<u64>,
    last_round: bool,
    missing: Vec<u64>,
    taken: u32,
    class: Option<usize>,
    since: u64,
    /// Of the usual light.
    light: f32,
    blanks: u8,
}

/// Who has the picture and the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Has {
    /// The drawing goes on as always.
    Nothing,
    /// The interior is to be shown again, but seen from here a little longer.
    Picture(Shot),
    /// All of it.
    All,
}

#[derive(Default)]
pub(super) struct Studio {
    /// Where the photos are; from [`keep_in`] once the editor opened.
    dir: Option<PathBuf>,
    album: Option<Album>,
    /// The objects photographed, and those the game does not have.
    have: HashSet<u64>,
    none: HashSet<u64>,
    listed: bool,
    /// Asked for by the page and not there yet.
    wanted: HashSet<u64>,
    run: Option<Run>,
    /// What was given to the album and not heard of, by this run or one that was stopped.
    out: usize,
    said: Option<(bool, usize, usize)>,
    share: share::Share,
    /// Where the pictures of our own furniture come from, and those on their way.
    drawing: (Option<(Sender<Picture>, Receiver<Picture>)>, HashSet<u64>),
}

impl Studio {
    /// With its photos there, and all but these objects already in it.
    #[cfg(test)]
    pub fn pretend(dir: PathBuf, but: &[u64]) -> Studio {
        let album = Album::open(dir.clone());
        let have = catalogue::games().iter().map(|o| o.key).filter(|k| !but.contains(k)).collect();
        let share = share::Share { settled: true, ..share::Share::default() };
        Studio { dir: Some(dir), album, have, listed: true, share, ..Studio::default() }
    }

    /// The editor opens: what there is, said to the page.
    pub fn open(&mut self, d: &mut Desk) {
        self.share.look_again();
        if self.dir.is_none() {
            self.dir = album::folder(Kind::Pieces);
        }
        if self.album.is_none() {
            self.album = self.dir.clone().and_then(Album::open);
            (self.listed, self.said) = (false, None);
            if let Some(a) = &self.album {
                a.ask(Errand::List);
            }
        }
        self.say_all(d);
    }

    /// The page is there, for the first time or again.
    pub fn say_all(&mut self, d: &mut Desk) {
        self.said = None;
        if self.listed {
            say_pictures(d, self.none.iter().map(|&key| Picture { key, picture: None }).collect());
            self.say(d);
        }
    }

    fn say(&mut self, d: &mut Desk) {
        let done = catalogue::games().iter().filter(|o| self.done(o.key)).count();
        let now = (self.is_on(), done, catalogue::games().len());
        if self.listed && self.share.settled && self.said != Some(now) {
            self.said = Some(now);
            d.push(&Tells::Studio { on: now.0, done: now.1, of: now.2 });
        }
    }

    /// Not to be taken: it is there, or on the server, or not in the game.
    fn done(&self, key: u64) -> bool {
        self.have.contains(&key) || self.none.contains(&key) || self.share.there.contains(&key)
    }

    /// Every frame of an administrator in the world: photos go to the others and come from them.
    pub fn share(&mut self, now: u64, calls: &mut Calls) {
        if let Some(a) = self.album.as_ref().filter(|_| self.listed) {
            self.share.step(now, &self.have, &self.wanted, true, a, calls);
        }
    }

    pub fn got(&mut self, now: u64, then: &For, got: &Result<Got, String>) -> bool {
        self.share.got(now, then, got, self.album.as_ref())
    }

    pub fn lost(&mut self) {
        self.share.lost();
    }

    /// The page shows these.
    pub fn ask(&mut self, keys: Vec<u64>, d: &mut Desk) {
        let (ours, games): (Vec<u64>, Vec<u64>) = keys.into_iter().filter(|k| catalogue::find(*k).is_some()).partition(|k| made::is_ours(*k));
        self.wanted.extend(games);
        self.draw(ours);
        self.serve(d);
    }

    /// Pictures of our own furniture, on a thread: what it is made of is known here.
    fn draw(&mut self, mut keys: Vec<u64>) {
        keys.retain(|k| self.drawing.1.insert(*k));
        if keys.is_empty() {
            return;
        }
        let to = self.drawing.0.get_or_insert_with(channel).0.clone();
        let started = std::thread::Builder::new().name("home-pictures".into()).spawn(move || {
            for key in keys {
                let side = set::SIDE;
                let jpeg = made::mesh(key).and_then(|m| super::jpeg::within(&made::draw::picture(m, side), side, side, seventh_house::talk::MOST_PICTURE));
                if to.send(Picture { key, picture: jpeg.map(|j| super::url(&j)) }).is_err() {
                    return;
                }
            }
        });
        if let Err(e) = started {
            tracing::warn!("online: home: no thread to draw the pictures of our furniture: {e}");
        }
    }

    /// What is wanted and there.
    fn serve(&mut self, d: &mut Desk) {
        let Some(a) = self.album.as_ref().filter(|_| self.listed) else { return };
        let none: Vec<u64> = self.wanted.intersection(&self.none).copied().collect();
        let have: Vec<u64> = self.wanted.intersection(&self.have).copied().collect();
        self.wanted.retain(|k| !self.none.contains(k) && !self.have.contains(k));
        say_pictures(d, none.into_iter().map(|key| Picture { key, picture: None }).collect());
        for some in have.chunks(SAID_AT_ONCE) {
            a.ask(Errand::Read(some.to_vec()));
        }
    }

    pub fn is_on(&self) -> bool {
        self.run.is_some()
    }

    /// Every frame: what the album says.
    pub fn hear(&mut self, d: &mut Desk) {
        let drawn: Vec<Picture> = self.drawing.0.iter().flat_map(|(_, from)| from.try_iter()).collect();
        for p in &drawn {
            // Asked for again, it is drawn again.
            self.drawing.1.remove(&p.key);
        }
        say_pictures(d, drawn);
        while let Some(word) = self.album.as_ref().and_then(Album::word) {
            match word {
                Word::Listed { have, none } => {
                    (self.have, self.none, self.listed) = (have, none, true);
                    self.say_all(d);
                    self.serve(d);
                }
                Word::Read(pictures) => say_pictures(d, pictures),
                Word::Shown { .. } => {}
                Word::Bytes { key, jpeg } => self.share.read(key, jpeg),
                Word::Came(p) => {
                    self.have.insert(p.key);
                    self.none.remove(&p.key);
                    if self.wanted.remove(&p.key) {
                        say_pictures(d, vec![p]);
                    }
                }
                Word::Blank { keys, why } => {
                    self.out = self.out.saturating_sub(1);
                    let Some(run) = self.run.as_mut().filter(|r| !matches!(r.step, Step::Sizing(0))) else { continue };
                    run.blanks += 1;
                    // Not theirs: they are not said to be missing for it.
                    if !run.last_round {
                        run.again.extend(keys);
                    }
                    if run.blanks >= BLANKS {
                        self.give_up(why, d);
                    }
                }
                Word::Kept { new, unseen, burnt } => {
                    for p in &new {
                        let (to, from) = if p.picture.is_some() { (&mut self.have, &mut self.none) } else { (&mut self.none, &mut self.have) };
                        to.insert(p.key);
                        from.remove(&p.key);
                    }
                    self.out = self.out.saturating_sub(1);
                    // Of a run before: its objects are still among those left.
                    if let Some(run) = self.run.as_mut().filter(|r| !matches!(r.step, Step::Sizing(0))) {
                        run.blanks = 0;
                        if burnt.len() * 2 > new.len() + unseen.len() + burnt.len() {
                            run.light = (run.light * 0.5).max(LEAST_LIGHT);
                        }
                        run.failed_to_come(unseen);
                        run.again.extend(burnt);
                    }
                    let wanted = new.into_iter().filter(|p| self.wanted.remove(&p.key) || p.picture.is_none()).collect();
                    say_pictures(d, wanted);
                }
                Word::Failed(why) => {
                    self.out = self.out.saturating_sub(1);
                    self.give_up(&why, d);
                }
            }
        }
        self.say(d);
    }

    /// Photographs what has no photo yet.
    pub fn start(&mut self, now: u64, scene: &mut Scene, d: &mut Desk) {
        if self.is_on() || !self.listed {
            return;
        }
        let left: Vec<u64> = catalogue::games().iter().map(|o| o.key).filter(|k| !self.done(*k)).collect();
        if left.is_empty() {
            return;
        }
        tracing::info!("online: homes: {} objects to photograph", left.len());
        SHOOTING.store(true, Ordering::Relaxed);
        d.overlay = None;
        scene.ghost(0, AT, 0.0);
        scene.ghost_light(None);
        // A wall that is being pulled is let go.
        scene.live(None, AT, &View::default());
        self.run = Some(Run {
            step: Step::Sizing(0),
            sizes: HashMap::new(),
            // Of one class until their sizes are known.
            left: BTreeMap::from([(0, left)]),
            again: Vec::new(),
            last_round: false,
            missing: Vec::new(),
            taken: 0,
            class: None,
            since: now,
            light: 1.0,
            blanks: 0,
        });
        self.say(d);
    }

    /// The player stops it: the interior comes back.
    pub fn stop(&mut self, g: &mut impl Game, now: u64) {
        if let Some(run) = self.run.as_mut().filter(|r| !matches!(r.step, Step::Back { .. })) {
            run.let_go(g);
            run.step = Step::Back { until: now + BACK_MS };
        }
    }

    /// The interior is left: whatever is in the world goes with the scene.
    pub fn off(&mut self, g: &mut impl Game) {
        let Some(mut run) = self.run.take() else { return };
        run.let_go(g);
        SHOOTING.store(false, Ordering::Relaxed);
    }

    /// Said once, and it is over. What was photographed stays.
    fn give_up(&mut self, why: &str, d: &mut Desk) {
        tracing::warn!("online: homes: no photos of the objects: {why}");
        let Some(run) = &mut self.run else { return };
        if !matches!(run.step, Step::Back { .. }) {
            // What it asked for goes at the next frame, which has the game.
            run.missing.clear();
            run.step = Step::Back { until: 0 };
            d.push(&Tells::Told { text: format!("Les photos des meubles sont arrêtées : {why}."), good: false });
        }
    }

    /// One frame of the editor, before anything of its own.
    pub fn frame(&mut self, g: &mut impl Game, now: u64, aspect: f32, scene: &mut Scene, d: &mut Desk) -> Has {
        let Some(run) = &mut self.run else { return Has::Nothing };
        if d.take_hands().keys.iter().any(|k| k.0 == ESCAPE) && !matches!(run.step, Step::Back { .. }) {
            run.let_go(g);
            run.step = Step::Back { until: now + BACK_MS };
        }
        let shot = set::shot(AT);
        if matches!(run.step, Step::Sizing(0)) {
            if self.out > 0 {
                g.film(Some(shot));
                return Has::All;
            }
            run.left.values_mut().for_each(|keys| keys.retain(|k| !self.have.contains(k) && !self.none.contains(k) && !self.share.there.contains(k)));
        }
        match run.go(g, now, aspect, scene, self.album.as_ref(), &mut self.out) {
            Ok(None) => {}
            Ok(Some(Done::Missing(keys))) => {
                // When most of what was tried did not come, it is not that the game does not have it.
                if self.have.len() + self.none.len() > keys.len() {
                    if let Some(a) = &self.album {
                        a.ask(Errand::Missing(keys));
                        self.out += 1;
                    }
                } else {
                    self.give_up("le jeu ne montre presque aucun meuble", d);
                }
            }
            Ok(Some(Done::All)) => {
                tracing::info!("online: homes: the objects are photographed: {} pictures in {} s", run.taken, now.saturating_sub(run.since) / 1_000);
                d.push(&Tells::Told { text: "Les meubles sont photographiés.".into(), good: true });
            }
            Err(why) => self.give_up(&why, d),
        }
        match self.run.as_mut().map(|r| &mut r.step) {
            Some(Step::Back { until }) => {
                if *until == 0 {
                    *until = now + BACK_MS;
                    if let Some(run) = &mut self.run {
                        run.let_go(g);
                    }
                } else if now >= *until || scene.stands_as_asked() && now + BACK_MS > *until + 100 {
                    self.off(g);
                    scene.spare_none();
                    self.say(d);
                    return Has::Nothing;
                }
                Has::Picture(shot)
            }
            Some(_) => {
                g.film(Some(shot));
                Has::All
            }
            None => Has::Nothing,
        }
    }
}

enum Done {
    /// These never came.
    Missing(Vec<u64>),
    All,
}

impl Run {
    /// The models asked for, and the picture that may just have come.
    fn let_go(&mut self, g: &mut impl Game) {
        match &self.step {
            Step::Loading { sheet, .. } | Step::Standing { sheet, .. } => sheet.models.iter().for_each(|m| g.free_model(*m)),
            Step::Taking { path, .. } => drop(std::fs::remove_file(path)),
            _ => {}
        }
    }

    fn failed_to_come(&mut self, keys: Vec<u64>) {
        if self.last_round { &mut self.missing } else { &mut self.again }.extend(keys);
    }

    /// The next objects, the largest first: furniture before trinkets.
    fn next(&mut self, now: u64, aspect: f32) -> Option<Step> {
        self.left.retain(|_, all| !all.is_empty());
        let mut last = self.left.last_entry()?;
        let class = *last.key();
        let n = set::holds(class, aspect).min(last.get().len());
        let models = last.get_mut().drain(..n).collect();
        Some(Step::Loading { sheet: Sheet { class, models, cuts: Vec::new() }, since: now })
    }

    fn sort(&mut self, keys: Vec<u64>) {
        for k in keys {
            let class = self.sizes.get(&k).map_or(0, set::class);
            self.left.entry(class).or_default().push(k);
        }
    }

    fn go(&mut self, g: &mut impl Game, now: u64, aspect: f32, scene: &mut Scene, album: Option<&Album>, out: &mut usize) -> Result<Option<Done>, String> {
        let step = std::mem::replace(&mut self.step, Step::Cutting);
        self.step = match step {
            Step::Sizing(n) => {
                let all = self.left.remove(&0).unwrap_or_default();
                for k in all.iter().skip(n).take(SIZES_A_FRAME) {
                    if let Some(b) = scene.item_size(g, *k).or_else(|| catalogue::find(*k).map(set::guess)) {
                        self.sizes.insert(*k, b);
                    }
                }
                if n + SIZES_A_FRAME < all.len() {
                    self.left.insert(0, all);
                    Step::Sizing(n + SIZES_A_FRAME)
                } else {
                    self.sort(all);
                    Step::Cutting
                }
            }
            Step::Loading { mut sheet, since } => {
                let waited = now.saturating_sub(since);
                let there: Vec<bool> = sheet.models.iter().map(|m| g.load_model(*m)).collect();
                let late = sheet.models.iter().zip(&there).filter(|(_, there)| !**there);
                let hopes = late.map(|(m, _)| *m).any(|m| waited < UNKNOWN_MS || scene.model_exists(g, m));
                if hopes && waited < LOAD_MS {
                    Step::Loading { sheet, since }
                } else {
                    let (mut plan, mut late) = (Plan { items: Vec::new(), lights: Vec::new(), ..Plan::default() }, Vec::new());
                    for (m, there) in std::mem::take(&mut sheet.models).into_iter().zip(there) {
                        if !there {
                            g.free_model(m);
                            late.push(m);
                            continue;
                        }
                        // Loaded, the game knows its size for sure.
                        if let Some(b) = scene.item_size(g, m) {
                            self.sizes.insert(m, b);
                        }
                        let Some(b) = self.sizes.get(&m) else { continue };
                        if set::class(b) != sheet.class {
                            g.free_model(m);
                            self.left.entry(set::class(b)).or_default().push(m);
                            continue;
                        }
                        let (item, cut) = set::stand(sheet.class, sheet.models.len(), m, b, aspect);
                        plan.items.push(item);
                        sheet.cuts.push(cut);
                        sheet.models.push(m);
                    }
                    self.failed_to_come(late);
                    if sheet.models.is_empty() {
                        Step::Cutting
                    } else {
                        plan.lights = set::lamps(sheet.class, sheet.models.len(), aspect, self.light);
                        let view = View { studio: Some(set::deep(sheet.class)), open: true, ..View::default() };
                        scene.show_as(&plan, AT, &view);
                        Step::Standing { sheet, since: now }
                    }
                }
            }
            Step::Standing { mut sheet, since } => {
                if let State::Failed(why) = scene.state() {
                    return Err(format!("le décor n'a pas pu être fait ({why})"));
                }
                let waited = now.saturating_sub(since);
                let set = scene.stands_as_asked();
                let came: Vec<Option<bool>> = sheet.models.iter().map(|m| scene.came(*m)).collect();
                if !set && waited >= SET_MS {
                    return Err("le décor n'arrive pas".into());
                } else if !set || came.contains(&None) && waited < STAND_MS {
                    Step::Standing { sheet, since }
                } else {
                    let mut stands = came.iter().map(|c| *c == Some(true));
                    sheet.cuts.retain(|_| stands.next() == Some(true));
                    let late: Vec<u64> = sheet.models.iter().zip(&came).filter(|(_, c)| **c != Some(true)).map(|(m, _)| *m).collect();
                    late.iter().for_each(|m| g.free_model(*m));
                    self.failed_to_come(late);
                    let new = self.class.replace(sheet.class) != Some(sheet.class);
                    let still = if self.taken == 0 { FIRST_MS } else if new { NEW_SET_MS } else { STILL_MS };
                    if sheet.cuts.is_empty() { Step::Cutting } else { Step::Still { sheet, until: now + still, frames: 0 } }
                }
            }
            Step::Still { sheet, until, frames } if now < until || frames < STILL_FRAMES => Step::Still { sheet, until, frames: frames + 1 },
            Step::Still { sheet, .. } => {
                self.taken += 1;
                // Never the name of one before: that one may still come, late.
                static PICTURES: AtomicU32 = AtomicU32::new(0);
                let n = PICTURES.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!("7th-pieces-{}-{n}.rgb", std::process::id()));
                Step::Taking { sheet, path, asked: false, until: now + PICTURE_MS }
            }
            Step::Taking { sheet, path, asked, until } => {
                if asked && path.is_file() {
                    if let Some(a) = album {
                        a.ask(Errand::Develop { picture: path, frame: set::frame(aspect), shown: Shown::Pieces(sheet.cuts), strict: !self.last_round });
                        *out += 1;
                    }
                    self.next(now, aspect).unwrap_or(Step::Cutting)
                } else if now >= until {
                    return Err("le jeu n'a pas laissé d'image".into());
                } else {
                    let asked = asked || crate::photo::take_as(&path, set::frame(aspect), WIDEST);
                    Step::Taking { sheet, path, asked, until }
                }
            }
            Step::Cutting => match self.next(now, aspect) {
                Some(next) => next,
                None if *out > 0 => Step::Cutting,
                None if !self.last_round => {
                    self.last_round = true;
                    self.light = (self.light * AGAIN_LIGHT).max(LEAST_LIGHT);
                    let again = std::mem::take(&mut self.again);
                    self.sort(again);
                    Step::Cutting
                }
                None if !self.missing.is_empty() => {
                    let missing = std::mem::take(&mut self.missing);
                    tracing::info!("online: homes: the game does not show {} objects of the catalogue", missing.len());
                    return Ok(Some(Done::Missing(missing)));
                }
                None => {
                    self.step = Step::Back { until: now + BACK_MS };
                    return Ok(Some(Done::All));
                }
            },
            Step::Back { until } => Step::Back { until },
        };
        Ok(None)
    }
}

pub(super) fn say_pictures(d: &mut Desk, mut pictures: Vec<Picture>) {
    while !pictures.is_empty() {
        let rest = pictures.split_off(pictures.len().min(SAID_AT_ONCE));
        d.push(&Tells::Pictures { pictures });
        pictures = rest;
    }
}

#[cfg(test)]
pub(crate) mod tests;
