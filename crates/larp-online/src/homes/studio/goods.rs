//! A photo of all that the shops sell, for the cards of their lists: the weapons and the articles
//! held up in the white room ([`room`]), and what one wears on someone who stands there.
//!
//! An administrator starts either from their panel, where each line is only while a photo is
//! missing. The rest is as for the dealer's vehicles ([`super::cars`]): alone in the room, stopped
//! and taken up again, shared through the server. Every player has the photos: those of the weapons
//! and the articles by themselves, those of the clothes when a list shows them.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use larp_ui::views::Painter;
use seventh_house::Plan;
use seventh_house::page::Picture;
use seventh_proto::Look;
use seventh_proto::goods::{self, ARTICLES, Good};
use seventh_proto::look::{
    BAG, BEARD, BOTTOM, DRESS, GLASSES, GLOVES, HAIR, HAIR_COLOUR, HAT, JACKET, MASK, SHIRT, SHOES, TOP, UNDERWEAR, WATCH, Worn,
};
use seventh_proto::wardrobe::{self, JASON, LUCIA};

use super::album::{self, Album, Errand, Kind, Shown, Word};
use super::room::{self, Sight};
use super::set::Bounds;
use super::share::Share;
use super::{AT, BLANKS, FIRST_MS, LEAST_LIGHT, PICTURE_MS, SET_MS, SHOOTING, WIDEST};
use crate::display::figure::Figure;
use crate::display::maker::Maker;
use crate::display::posed;
use crate::homes::calls::{Calls, For, Got};
use crate::house::scene::{Scene, State, View};
use crate::look;
use crate::natives::{Entity, Game};

/// How high in the room the things are, and the middle of who wears what is sold.
const HELD_M: f32 = 1.6;
const STANDS_M: f32 = 1.05;
/// The one who only holds the weapons, over the room's roof.
const ABOVE_M: f32 = 30.0;
/// Turned so far from flat before the camera, and tipped towards it.
const TURN: f32 = 0.3;
const TILT: f32 = 0.12;
/// It is waited for this long; the first person, longer.
const COMES_MS: u64 = 14_000;
const PERSON_MS: u64 = 40_000;
/// Then its textures come and the picture settles.
const STILL_MS: u64 = 900;
const WORN_MS: u64 = 350;
const FRAMES: u32 = 20;
const CUT_MS: u64 = 20_000;
/// None of which comes, one after the other, before it stops.
const MISSES: u32 = 8;
const ASKED_MS: u64 = 60_000;
const LIST_MS: u64 = 60_000;
const FETCH_AFTER_MS: u64 = 20_000;
const COUNT_MS: u64 = 1_000;
/// Those the game does not have are said to the album so many at a time.
const MISSING: usize = 40;

/// What the lists show and the menus have no photo of, on the overlay's thread.
static ASKED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static RUNS: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// Of each sort: how many photos there are and of how many; 0: it is not known.
static LEFT: [[AtomicU32; 2]; 2] = [const { [const { AtomicU32::new(0) }; 2] }; 2];
static NOW: AtomicU32 = AtomicU32::new(0);

/// The two sorts, each with its own line in the panel: one takes minutes, the other hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sort {
    Things = 0,
    Clothes = 1,
}

const SORTS: [Sort; 2] = [Sort::Things, Sort::Clothes];

impl Sort {
    fn all(self) -> &'static [Good] {
        static ALL: [OnceLock<Vec<Good>>; 2] = [const { OnceLock::new() }; 2];
        ALL[self as usize].get_or_init(|| match self {
            Sort::Things => crate::shops::arms().map(Good::Weapon).chain((0..ARTICLES.len() as u8).map(Good::Article)).collect(),
            Sort::Clothes => goods::pieces().collect(),
        })
    }

    fn name(self) -> &'static str {
        match self {
            Sort::Things => "articles",
            Sort::Clothes => "vêtements",
        }
    }
}

/// A list shows a card without its photo.
pub(crate) fn ask(key: u64) {
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.len() < 64 {
        asked.push(key);
    }
}

/// How many have their photo and how many there are, while one has not.
pub(crate) fn left(sort: Sort) -> Option<(usize, usize)> {
    let [done, of] = LEFT[sort as usize].each_ref().map(|n| n.load(Ordering::Relaxed) as usize);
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
    let sort = SORTS[NOW.load(Ordering::Relaxed) as usize % 2];
    let Some((done, of)) = left(sort).filter(|_| RUNS.load(Ordering::Relaxed)) else { return };
    p.set_screen_origin();
    p.set_opacity(1.0);
    let (w, h) = (p.full_w(), p.full_h());
    look::outlined_center(p, &format!("Photos des {} : {done} sur {of}", sort.name()), w * 0.5, h * 0.92, look::TEXT, look::PAPER);
    look::outlined_center(p, "Échap pour arrêter, tu reprendras où tu en es", w * 0.5, h * 0.92 + 24.0, look::SMALL, look::BLUE);
}

/// What a woman has on under or beside the piece that is photographed; the second when the first does
/// not go on. Nobody is photographed with nothing on.
const TANKS: [u32; 2] = [0x228A_D49D, 0x1546_D86B];

/// Who wears a piece for its photo: with nothing over it.
fn wearing(item: u32, other: bool) -> Option<(Look, u8)> {
    let p = wardrobe::piece(item)?;
    let mut look = Look::plain(if p.man == Some(false) { LUCIA } else { JASON });
    for over in [HAT, MASK, GLASSES, JACKET, BAG] {
        look.wear(over, Some(Worn::default()));
    }
    if p.man == Some(false) && p.slot != DRESS {
        look.wear(UNDERWEAR, wardrobe::plain(false, true).get(usize::from(other)).map(|&item| Worn { item, variant: 0 }));
        if !matches!(p.slot, TOP | SHIRT) {
            look.wear(TOP, Some(Worn { item: TANKS[usize::from(other)], variant: 0 }));
        }
    }
    look.wear(p.slot, Some(Worn { item, variant: 0 }));
    Some((look, p.slot))
}

/// Whether a woman's chest is covered whatever the piece is, when these would not go on.
fn is_covered(look: &Look, slot: u8, refuses: impl Fn(u8) -> bool) -> bool {
    look.man || slot == DRESS || !refuses(UNDERWEAR) || !matches!(slot, TOP | SHIRT) && !refuses(TOP)
}

/// Where on someone a slot is, from the middle of the body, for a photo of it.
fn on_body(slot: u8) -> Bounds {
    let (wide, low, high) = match slot {
        HAIR | HAIR_COLOUR | BEARD | HAT => (0.20, 0.44, 0.98),
        GLASSES => (0.16, 0.54, 0.86),
        TOP | SHIRT | JACKET => (0.42, -0.16, 0.66),
        GLOVES | WATCH => (0.50, -0.32, 0.20),
        BAG => (0.42, -0.30, 0.68),
        BOTTOM => (0.36, -1.02, 0.12),
        SHOES => (0.34, -1.04, -0.74),
        DRESS => (0.42, -0.90, 0.68),
        _ => (0.50, -1.04, 0.98),
    };
    ([-wide, -0.2, low], [wide, 0.2, high])
}

/// Someone: their head, their arms and all between them, their legs.
const BODY: [Bounds; 3] = [
    ([-0.2, -0.2, 0.4], [0.2, 0.2, 1.05]),
    ([-0.52, -0.2, -0.35], [0.52, 0.2, 0.52]),
    ([-0.3, -0.2, -1.05], [0.3, 0.2, -0.2]),
];

#[derive(Debug)]
enum Step {
    Room { until: u64 },
    Next,
    Coming { since: u64 },
    Still { until: u64, frames: u32 },
    Taking { path: PathBuf, asked: bool, until: u64 },
}

struct Run {
    sort: Sort,
    step: Step,
    left: VecDeque<Good>,
    good: Option<Good>,
    /// The thing that is seen.
    seen: Option<Entity>,
    sight: Option<Sight>,
    again: Vec<Good>,
    last_round: bool,
    missing: Vec<u64>,
    /// Those that did not come, since the last that did.
    misses: u32,
    came: usize,
    taken: u32,
    since: u64,
    /// Of the usual light, and what the lamps were last asked to be.
    light: f32,
    lit: Option<f32>,
    blanks: u8,
    cutting: Option<u64>,
    trouble: Option<String>,
}

#[derive(Default)]
pub(in crate::homes) struct Goods {
    dir: Option<PathBuf>,
    album: Option<Album>,
    have: HashSet<u64>,
    none: HashSet<u64>,
    listed: bool,
    share: Share,
    list_at: u64,
    fetch_at: Option<u64>,
    fetches: bool,
    count_at: u64,
    /// The cards shown just now that wait for their photo, and those being read for them.
    wanted: HashSet<u64>,
    showing: HashSet<u64>,
    /// Those the page shows, until it has them, and what there is to say to it.
    page: HashSet<u64>,
    read: Vec<Picture>,
    /// An administrator wants to take them, since then.
    on: Option<(u64, Sort)>,
    pub over: bool,
    /// The connection went: the server then puts the player back by itself.
    pub cut: bool,
    run: Option<Run>,
    out: usize,
    maker: Maker,
    figure: Figure,
    /// The first of what is under the pieces does not go on.
    other: bool,
}

impl Goods {
    /// With its photos there, all but those of these.
    #[cfg(test)]
    pub fn pretend(dir: PathBuf, but: &[Good]) -> Goods {
        let have = SORTS.iter().flat_map(|s| s.all()).filter(|g| !but.contains(g)).map(|g| g.key()).collect();
        let share = Share { kind: Kind::Goods, settled: true, list: super::share::List::Known, ..Share::default() };
        Goods { album: Album::of(dir.clone(), Kind::Goods), dir: Some(dir), have, listed: true, share, ..Goods::default() }
    }

    fn open(&mut self) {
        self.share.kind = Kind::Goods;
        if self.dir.is_none() {
            self.dir = album::folder(Kind::Goods);
        }
        if self.album.is_none() {
            self.album = self.dir.clone().and_then(|dir| Album::of(dir, Kind::Goods));
            if let Some(a) = &self.album {
                a.ask(Errand::List);
            }
        }
    }

    fn done(&self, good: Good) -> bool {
        let key = good.key();
        self.have.contains(&key) || self.none.contains(&key) || self.share.there.contains(&key)
    }

    fn how_far(&self, sort: Sort) -> (usize, usize) {
        (sort.all().iter().filter(|g| self.done(**g)).count(), sort.all().len())
    }

    fn count(&self, admin: bool) {
        let known = admin && self.listed && self.share.settled;
        for sort in SORTS {
            let (done, of) = if known { self.how_far(sort) } else { (0, 0) };
            LEFT[sort as usize][0].store(done as u32, Ordering::Relaxed);
            LEFT[sort as usize][1].store(of as u32, Ordering::Relaxed);
        }
    }

    // ---- the photos, for everyone --------------------------------------------------------------

    /// The page shows these.
    pub fn ask_for_page(&mut self, keys: Vec<u64>) {
        if !keys.is_empty() {
            self.open();
            self.page.extend(keys);
        }
    }

    /// Those that came for the page since the last time.
    pub fn read(&mut self) -> Vec<Picture> {
        std::mem::take(&mut self.read)
    }

    /// Every frame, wherever the player is.
    pub fn hear(&mut self, g: &mut impl Game) {
        self.maker.sweep(g);
        self.figure.sweep(g);
        let asked = std::mem::take(&mut *ASKED.lock().unwrap_or_else(|e| e.into_inner()));
        if !asked.is_empty() {
            self.open();
            // Those one went past are not waited for any more.
            self.wanted = asked.into_iter().filter(|k| !self.showing.contains(k) && Good::of(*k).is_some()).collect();
        }
        while let Some(word) = self.album.as_ref().and_then(Album::word) {
            self.heard(word);
        }
        if let Some(a) = &self.album {
            let here: Vec<u64> = self.wanted.intersection(&self.have).copied().collect();
            for key in here {
                self.wanted.remove(&key);
                self.showing.insert(key);
                a.ask(Errand::Show(key));
            }
            let here: Vec<u64> = self.page.intersection(&self.have).copied().collect();
            if !here.is_empty() {
                self.page.retain(|k| !self.have.contains(k));
                a.ask(Errand::Read(here));
            }
        }
    }

    fn heard(&mut self, word: Word) {
        match word {
            Word::Listed { have, none } => (self.have, self.none, self.listed) = (have, none, true),
            Word::Shown { key, there } => {
                self.showing.remove(&key);
                if !there {
                    // Its file is no good, or gone: the server may still have it.
                    self.have.remove(&key);
                }
            }
            // One that cannot be read is as if there were none: the page draws it.
            Word::Read(all) => self.read.extend(all),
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
                    run.again.extend(keys.into_iter().filter_map(Good::of));
                }
                if run.blanks >= BLANKS {
                    run.trouble = Some(why.into());
                }
            }
            Word::Kept { new, unseen, burnt } => {
                self.out = self.out.saturating_sub(1);
                for Picture { key, picture } in &new {
                    let (to, from) = if picture.is_some() { (&mut self.have, &mut self.none) } else { (&mut self.none, &mut self.have) };
                    to.insert(*key);
                    from.remove(key);
                }
                for good in unseen.iter().filter_map(|k| Good::of(*k)) {
                    self.maker.was_not_seen(good);
                }
                if let Some(run) = &mut self.run {
                    run.blanks = 0;
                    if !burnt.is_empty() {
                        run.light = (run.light * 0.6).max(LEAST_LIGHT);
                    }
                    if !run.last_round {
                        run.again.extend(unseen.into_iter().chain(burnt).filter_map(Good::of));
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

    /// Every frame in the world: the photos come from the server, and those an administrator took go
    /// there.
    pub fn share(&mut self, now: u64, calls: &mut Calls, admin: bool) {
        if admin || now >= *self.fetch_at.get_or_insert(now + FETCH_AFTER_MS) {
            self.open();
        }
        if !self.listed {
            return;
        }
        let waits = self.wanted.iter().chain(&self.page).any(|k| !self.share.there.contains(k)) || !std::mem::replace(&mut self.fetches, true);
        if waits && (self.list_at == 0 || now >= self.list_at + LIST_MS) {
            self.list_at = now;
            self.share.look_again();
        }
        if let Some(a) = &self.album {
            let wanted = self.wanted.union(&self.page).copied().collect();
            self.share.step(now, &self.have, &wanted, admin, a, calls);
        }
        if now >= self.count_at {
            self.count_at = now + COUNT_MS;
            self.count(admin);
        }
    }

    pub fn got(&mut self, now: u64, then: &For, got: &Result<Got, String>) -> bool {
        self.share.got(now, then, got, self.album.as_ref())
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
    pub fn want(&mut self, now: u64, sort: Sort) -> bool {
        let some = self.listed && self.share.settled && self.album.is_some() && sort.all().iter().any(|g| !self.done(*g));
        if some && self.on.is_none() {
            (self.on, self.over, self.cut) = (Some((now, sort)), false, false);
        }
        some
    }

    pub fn is_late(&self, now: u64) -> bool {
        self.on.is_some_and(|(since, _)| now >= since + ASKED_MS)
    }

    pub fn show(&self, scene: &mut Scene, light: f32) {
        let plan = Plan { items: Vec::new(), lights: room::lamps_for_goods(light), ..Plan::default() };
        scene.show_as(&plan, AT, &View { hall: true, ..View::default() });
    }

    /// Nothing of it goes on.
    pub fn off(&mut self, g: &mut impl Game) {
        (self.on, self.over, self.cut) = (None, false, false);
        if RUNS.swap(false, Ordering::Relaxed) {
            SHOOTING.store(false, Ordering::Relaxed);
        }
        STOP.store(false, Ordering::Relaxed);
        let Some(run) = self.run.take() else { return };
        if let Step::Taking { path, .. } = &run.step {
            let _ = std::fs::remove_file(path);
        }
        self.maker.off(g);
        self.figure.off(g);
    }

    pub fn world_gone(&mut self, g: &mut impl Game) {
        self.maker.world_gone();
        self.figure.world_gone();
        self.off(g);
    }

    /// One frame of it, the player being there, unseen. `Some`: it is over, and what they are told.
    pub fn frame(&mut self, g: &mut impl Game, now: u64, aspect: f32, scene: &mut Scene) -> Option<String> {
        let (_, sort) = self.on?;
        let mut run = match self.run.take() {
            Some(run) => run,
            None => {
                let left: VecDeque<Good> = sort.all().iter().copied().filter(|g| !self.done(*g)).collect();
                tracing::info!("online: homes: {} {sort:?} to photograph", left.len());
                STOP.store(false, Ordering::Relaxed);
                NOW.store(sort as u32, Ordering::Relaxed);
                RUNS.store(true, Ordering::Relaxed);
                Run {
                    sort,
                    step: Step::Room { until: now + SET_MS },
                    left,
                    good: None,
                    seen: None,
                    sight: None,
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
        };
        SHOOTING.store(true, Ordering::Relaxed);
        let done = if STOP.swap(false, Ordering::Relaxed) {
            Err(None)
        } else if let Some(why) = run.trouble.take() {
            Err(Some(why))
        } else {
            self.step(&mut run, g, now, aspect, scene).map_err(Some)
        };
        let (taken, secs) = (run.taken, now.saturating_sub(run.since) / 1_000);
        self.run = Some(run);
        let why = match done {
            Ok(false) => return None,
            Ok(true) => {
                tracing::info!("online: homes: the {sort:?} are photographed: {taken} pictures in {secs} s");
                return Some(format!("Les photos des {} sont prises.", sort.name()));
            }
            Err(why) => why,
        };
        let (done, of) = self.how_far(sort);
        tracing::info!("online: homes: the photos of the {sort:?} stop at {done} of {of}: {taken} pictures in {secs} s, {why:?}");
        let why = why.map_or(String::new(), |w| format!(", {w}"));
        Some(format!("Photos des {} arrêtées{why} : {done} sur {of}. Relance-les depuis F6 pour continuer.", sort.name()))
    }

    /// Whether all is done.
    fn step(&mut self, run: &mut Run, g: &mut impl Game, now: u64, aspect: f32, scene: &mut Scene) -> Result<bool, String> {
        if let State::Failed(why) = scene.state() {
            return Err(format!("le décor n'a pas pu être fait ({why})"));
        }
        if run.lit != Some(run.light) {
            run.lit = Some(run.light);
            self.show(scene, run.light);
        }
        if let Some(sight) = &run.sight {
            g.film(Some(sight.shot(self.at(run.sort))));
        }
        if !matches!(run.step, Step::Room { .. }) {
            self.make(run, g, now);
        }
        run.step = match std::mem::replace(&mut run.step, Step::Next) {
            Step::Room { .. } if scene.stands_as_asked() => Step::Next,
            Step::Room { until } if now >= until => return Err("le décor n'arrive pas".into()),
            Step::Room { until } => Step::Room { until },
            Step::Next => match self.next(run, g, now) {
                Some(step) => step,
                None => return Ok(true),
            },
            Step::Coming { since } => self.comes(run, g, now, since, aspect)?,
            Step::Still { until, frames } if now < until || frames < FRAMES || !scene.stands_as_asked() => {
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
                let path = std::env::temp_dir().join(format!("7th-goods-{}-{n}.rgb", std::process::id()));
                Step::Taking { path, asked: false, until: now + PICTURE_MS }
            }
            Step::Taking { path, asked, until } => {
                if asked && path.is_file() {
                    if let (Some(a), Some(sight)) = (&self.album, run.sight) {
                        a.ask(Errand::Develop { picture: path, frame: room::frame(aspect), shown: Shown::One(sight), strict: !run.last_round });
                        self.out += 1;
                    }
                    run.good = None;
                    // The next one is asked for at once.
                    self.next(run, g, now).unwrap_or(Step::Next)
                } else if now >= until {
                    let _ = std::fs::remove_file(path);
                    return Err("le jeu n'a pas laissé d'image".into());
                } else {
                    let asked = asked || crate::photo::take_as(&path, room::frame(aspect), WIDEST);
                    Step::Taking { path, asked, until }
                }
            }
        };
        Ok(false)
    }

    /// The middle of what is photographed.
    fn at(&self, sort: Sort) -> [f32; 3] {
        [AT[0], AT[1], AT[2] + if sort == Sort::Things { HELD_M } else { STANDS_M }]
    }

    /// The thing and the two after it are on their way, or someone puts the piece on.
    fn make(&mut self, run: &Run, g: &mut impl Game, now: u64) {
        match run.good {
            Some(Good::Piece(item)) => {
                let Some((look, slot)) = wearing(item, self.other) else { return };
                // What is carried on the back is seen from there.
                let heading = if slot == BAG { 0.0 } else { std::f32::consts::PI };
                self.figure.step(g, now, &look, self.at(Sort::Clothes), heading);
            }
            Some(good) => {
                let goods: Vec<Good> = std::iter::once(good).chain(run.left.iter().copied().take(2)).collect();
                let above = [AT[0], AT[1], AT[2] + ABOVE_M];
                self.maker.step(g, now, &Look::plain(JASON), above, self.at(Sort::Things), &goods);
            }
            None => {}
        }
    }

    fn comes(&mut self, run: &mut Run, g: &mut impl Game, now: u64, since: u64, aspect: f32) -> Result<Step, String> {
        let Some(good) = run.good else { return Ok(Step::Next) };
        let waited = now.saturating_sub(since);
        let first = run.taken == 0;
        let still = |ms: u64| Step::Still { until: now + if first { FIRST_MS } else { ms }, frames: 0 };
        if let Good::Piece(item) = good {
            let Some((look, slot)) = wearing(item, self.other) else { return Ok(self.did_not_come(run, good, true)) };
            if self.figure.failed(&look) {
                return Err("personne ne vient les porter".into());
            }
            if self.figure.wears(&look) {
                if !is_covered(&look, slot, |s| self.figure.refuses(s)) && !self.other {
                    self.other = true;
                    return Ok(Step::Coming { since: now });
                }
                if self.figure.refuses(slot) || !is_covered(&look, slot, |s| self.figure.refuses(s)) {
                    return Ok(self.did_not_come(run, good, true));
                }
                (run.came, run.misses) = (run.came + 1, 0);
                run.sight = Some(room::held_up(good.key(), &on_body(slot), &BODY, aspect));
                return Ok(still(WORN_MS));
            }
            let most = if self.figure.ped().is_none() { PERSON_MS } else { COMES_MS };
            return Ok(if waited >= most { self.did_not_come(run, good, false) } else { Step::Coming { since } });
        }
        if let Some(t) = self.maker.get(good, now) {
            let (pos, turn, bounds) = posed(&t, self.at(Sort::Things), TURN, TILT);
            g.pose_object(t.is, pos, turn);
            if let Some(old) = run.seen.replace(t.is).filter(|old| *old != t.is) {
                self.maker.put_away(g, old);
            }
            g.show_object(t.is, true);
            (run.came, run.misses) = (run.came + 1, 0);
            run.sight = Some(room::held_up(good.key(), &bounds, &[], aspect));
            return Ok(still(STILL_MS));
        }
        Ok(if self.maker.refused(good) || waited >= 2 * COMES_MS { self.did_not_come(run, good, false) } else { Step::Coming { since } })
    }

    /// Tried once more at the end; then the game does not have it. `sure`: it is known at once.
    fn did_not_come(&mut self, run: &mut Run, good: Good, sure: bool) -> Step {
        run.good = None;
        if !sure {
            run.misses += 1;
        }
        if sure || run.last_round {
            run.missing.push(good.key());
        } else {
            run.again.push(good);
        }
        Step::Next
    }

    /// The next one, or the end of it (`None`).
    fn next(&mut self, run: &mut Run, g: &mut impl Game, now: u64) -> Option<Step> {
        if run.misses >= MISSES {
            run.trouble = Some("rien n'arrive plus".into());
            return Some(Step::Next);
        }
        // When most of what was tried did not come, it is not that the game does not have it.
        let sure = run.came + self.have.len() / 2 > run.missing.len();
        if sure && run.missing.len() >= MISSING {
            self.lacks(run);
        }
        while let Some(good) = run.left.pop_front() {
            // Another administrator may have taken it since.
            if !self.done(good) {
                run.good = Some(good);
                return Some(Step::Coming { since: now });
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
            run.left = std::mem::take(&mut run.again).into();
            // What did not come is asked for afresh.
            run.seen = None;
            self.maker.off(g);
            return Some(Step::Next);
        }
        if run.missing.is_empty() {
            return None;
        }
        if sure {
            self.lacks(run);
        } else {
            run.trouble = Some("le jeu ne montre presque rien".into());
        }
        Some(Step::Next)
    }

    fn lacks(&mut self, run: &mut Run) {
        let keys = std::mem::take(&mut run.missing);
        tracing::info!("online: homes: the game does not show {} of the shops' goods: {:x?}", keys.len(), keys.iter().take(12).collect::<Vec<_>>());
        if let Some(a) = &self.album {
            a.ask(Errand::Missing(keys));
            self.out += 1;
        }
    }
}

#[cfg(test)]
mod tests;
