//! Walls that follow the pointer. While one is pulled, each draft of the plan is drawn on a thread;
//! its parts that are not among those that stand go into models of ours loaded ahead with room to
//! spare ([`Room`]), whose corners are written again in place, without the streamer.
//!
//! The card may still draw what was last seen, so a model is written only once it has been out of
//! sight for [`QUIET`] frames: each finish has several, and they take turns. All of a picture changes
//! in one frame. Let go, the last picture stays until the plan really made stands whole.
//!
//! Where this cannot be, or not yet, the plan of the pointer is made the long way, over and over, the
//! newest each time ([`Scene::follows`] says so, for something else to be drawn meanwhile).

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, PoisonError};

use seventh_house::plan::Wall;

use super::super::shapes::{Made, Room, drawn_as};
use super::*;

/// Frames out of sight before a model is written again: the script runs a frame ahead of the
/// drawing, and the card some behind it.
const QUIET: u64 = 4;
/// Models for one part: with `n`, there is a new picture each `QUIET / (n - 1)` frames.
const TURNS: usize = 1 + QUIET as usize;
/// With one alone nothing could change without being seen half done.
const LEAST_TURNS: usize = 2;
/// Keys left to the plans besides two whole ones and what is kept unseen.
const KEYS_LEFT: usize = 8;
/// How far around a part its room goes, in metres: across, and up and down, where another storey is.
const AROUND: [f32; 3] = [12.0, 12.0, 8.0];

/// A finish, and which of its parts.
type Kind = (Skin, usize);

/// A model that takes the parts of a kind.
struct Slot {
    cell: usize,
    kind: Kind,
    room: Arc<Room>,
    /// The last frame it was seen in.
    last: u64,
}

struct Family {
    room: Arc<Room>,
    /// What its models are loaded with.
    first: Arc<Blocks>,
}

/// A draft to draw. Only the newest is.
struct Ask {
    serial: u64,
    show: Show,
    rooms: HashMap<Kind, Arc<Room>>,
    /// What stands already ([`drawn_as`]).
    there: HashSet<u64>,
    stock: Arc<[u8]>,
    skins: HashSet<Skin>,
}

enum Fill {
    There,
    Ready(Arc<Room>, Made),
    /// No room for it yet.
    Short(Arc<Blocks>),
}

struct Piece {
    geo: u64,
    kind: Kind,
    /// The one it comes and goes with.
    storey: usize,
    fill: Fill,
}

struct Drawn {
    serial: u64,
    pieces: Result<Vec<Piece>, String>,
    pictures: Vec<(Skin, Picture)>,
    ms: f32,
}

#[derive(Default)]
struct Mail {
    ask: Option<Ask>,
    drawn: Option<Drawn>,
    over: bool,
}

/// The thread that draws, for as long as the scene is.
struct Drawer {
    mail: Arc<(Mutex<Mail>, Condvar)>,
    thread: std::thread::JoinHandle<()>,
}

impl Drawer {
    fn start() -> std::io::Result<Drawer> {
        let mail = Arc::<(Mutex<Mail>, Condvar)>::default();
        let theirs = mail.clone();
        let thread = std::thread::Builder::new().name("home-live".into()).spawn(move || {
            let (mail, bell) = &*theirs;
            loop {
                let mut m = mail.lock().unwrap_or_else(PoisonError::into_inner);
                let ask = loop {
                    if m.over {
                        return;
                    }
                    match m.ask.take() {
                        Some(a) => break a,
                        None => m = bell.wait(m).unwrap_or_else(PoisonError::into_inner),
                    }
                };
                drop(m);
                let drawn = draw(&ask);
                mail.lock().unwrap_or_else(PoisonError::into_inner).drawn = Some(drawn);
            }
        })?;
        Ok(Drawer { mail, thread })
    }

    fn mail(&self) -> std::sync::MutexGuard<'_, Mail> {
        self.mail.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Drawer {
    fn drop(&mut self) {
        self.mail().over = true;
        self.mail.1.notify_one();
    }
}

fn draw(ask: &Ask) -> Drawn {
    let start = Instant::now();
    let shape::Shape { parts, storeys } = shape_of(&ask.show);
    let mut pictures: Vec<(Skin, Picture)> = Vec::new();
    for p in &parts {
        if !ask.skins.contains(&p.skin) && pictures.iter().all(|(s, _)| *s != p.skin) {
            pictures.push((p.skin, p.skin.picture()));
        }
    }
    let kinds = kinds(parts.iter().map(|p| p.skin));
    let piece = |((p, kind), storey): ((shape::Part, Kind), usize)| {
        let geo = drawn_as(&p);
        if ask.there.contains(&geo) {
            return Ok(Piece { geo, kind, storey, fill: Fill::There });
        }
        let b = Blocks::new(p)?;
        let fill = match ask.rooms.get(&kind).filter(|r| r.takes(&b)) {
            Some(room) => {
                let made = b.in_room(room).ok_or("a part left its room")?.over(&ask.stock)?;
                Fill::Ready(room.clone(), made)
            }
            None => Fill::Short(Arc::new(b)),
        };
        Ok(Piece { geo, kind, storey, fill })
    };
    let pieces = parts.into_iter().zip(kinds).zip(storeys).map(piece).collect();
    Drawn { serial: ask.serial, pieces, pictures, ms: start.elapsed().as_secs_f32() * 1000.0 }
}

fn kinds(skins: impl Iterator<Item = Skin>) -> Vec<Kind> {
    let mut n: HashMap<Skin, usize> = HashMap::new();
    let mut next = |s: Skin| {
        let n = n.entry(s).or_default();
        *n += 1;
        (s, *n - 1)
    };
    skins.map(&mut next).collect()
}

/// For the walls of a draft, whether each is down, from those of the plan it comes from: the one that
/// was in its place, for walls added, split or gone.
pub(crate) fn down_in(plan: &[Wall], down: &[bool], draft: &[Wall]) -> Vec<bool> {
    if down.len() != plan.len() || !down.contains(&true) {
        return Vec::new();
    }
    if draft.len() == plan.len() {
        return down.to_vec();
    }
    let on = |p: [i32; 2], w: &Wall| {
        let [d, q] = [w.b, p].map(|e| [0, 1].map(|k| f64::from(e[k] - w.a[k])));
        let l = d[0].hypot(d[1]).max(1.0);
        let (t, o) = ((q[0] * d[0] + q[1] * d[1]) / l, (q[0] * d[1] - q[1] * d[0]) / l);
        (-1.0..=l + 1.0).contains(&t) && o.abs() <= 2.0
    };
    let was = |w: &Wall| {
        let same = plan.iter().position(|p| (p.a, p.b) == (w.a, w.b));
        same.or_else(|| plan.iter().position(|p| on(w.a, p) && on(w.b, p))).is_some_and(|i| down[i])
    };
    draft.iter().map(was).collect()
}

fn walls_of(plan: &Plan, storey: usize) -> &[Wall] {
    match storey {
        0 => &plan.walls,
        n => plan.above.get(n - 1).map_or(&[], |s| &s.walls),
    }
}

/// For the log, over one drag.
#[derive(Default)]
struct Tally {
    since: Option<Instant>,
    pictures: u32,
    drawn: f32,
    written: f32,
    short: bool,
}

#[derive(Default)]
pub(super) struct Live {
    /// Why it is not used.
    off: Option<String>,
    told: bool,
    frame: u64,
    drawer: Option<Drawer>,
    slots: Vec<Slot>,
    families: HashMap<Kind, Family>,
    /// The kinds of the plan that stands, and those that the last drag changed.
    kinds: Vec<Kind>,
    need: Vec<Kind>,
    /// The plan whose parts were looked at for them.
    of: Option<Instant>,
    /// The slots are to be looked through again.
    stale: bool,
    held: bool,
    /// What is to be seen, and whether it was given to be drawn.
    show: Option<Show>,
    sent: bool,
    serial: u64,
    /// The first draft of this drag.
    from: u64,
    drawn: Option<Drawn>,
    /// The last one seen.
    #[cfg(test)]
    last_shown: u64,
    /// The parts seen in place of the plan that stands, by their marks.
    picture: Option<HashSet<u64>>,
    /// The parts of the plan before the drafts made the long way, to go back to at once.
    back: HashSet<u64>,
    /// The last draft could not be shown for want of models with room for it.
    short: bool,
    tally: Tally,
}

impl Live {
    /// Not used from here on; said once.
    pub(super) fn stop(&mut self, why: &str) {
        if self.off.is_none() {
            tracing::info!("online: home: live walls: off, the walls are made again as they are pulled: {why}");
        }
        self.off.get_or_insert_with(|| why.to_owned());
        (self.need, self.drawn) = (Vec::new(), None);
        self.stale = true;
    }

    pub(super) fn picture(&self) -> Option<&HashSet<u64>> {
        self.picture.as_ref()
    }

    /// What must stay in the world.
    pub(super) fn marks(&self) -> impl Iterator<Item = u64> + '_ {
        let slots = self.slots.iter().map(|s| slot_mark(s.cell));
        slots.chain(self.picture.iter().flatten().copied()).chain(self.back.iter().copied())
    }

    pub(super) fn clear(&mut self) {
        self.slots.clear();
        self.families.clear();
        self.kinds.clear();
        self.need.clear();
        self.back.clear();
        self.of = None;
        (self.show, self.drawn, self.picture, self.held, self.short) = (None, None, None, false, false);
    }

    fn ask(&mut self, show: &Show) {
        if !self.show.as_ref().is_some_and(|s| s.same_shape(show)) {
            (self.show, self.sent) = (Some(show.clone()), false);
        }
    }
}

/// A key has one live model at a time.
fn slot_mark(cell: usize) -> u64 {
    0x11FE_0000_0000_0000 | cell as u64
}

impl Scene {
    /// Each frame of an editor, after `show_as`: the whole house as it would be if what is held were
    /// let go now, `None` when nothing of the walls is held; `view` as for the plan itself.
    pub fn live(&mut self, draft: Option<&Plan>, at: [f32; 3], view: &View) {
        // An object or a lamp pulled is none of the walls' business.
        let moves = |d: &&Plan| self.real.as_ref().is_none_or(|r| !same_walls(&r.plan, d));
        let Some(draft) = draft.filter(moves) else {
            if std::mem::take(&mut self.live.held) {
                self.let_go();
            }
            return;
        };
        if !std::mem::replace(&mut self.live.held, true) {
            self.live.tally = Tally { since: Some(Instant::now()), ..Tally::default() };
            self.live.short = false;
            self.live.need.clear();
            (self.live.from, self.live.sent, self.live.drawn) = (self.live.serial + 1, false, None);
        }
        let storey = view.storey.map(|n| n.min(draft.storeys() - 1));
        let on = storey.unwrap_or(0);
        let walls = self.real.as_ref().map_or(&[][..], |r| walls_of(&r.plan, on));
        let down = down_in(walls, &view.down, walls_of(draft, on));
        self.live.ask(&Show { plan: draft.clone(), at, view: View { storey, down, ..view.clone() } });
    }

    /// While something is held: whether the walls of the picture follow it by themselves. If not,
    /// they do so late, and something is to be drawn over the picture.
    pub fn follows(&self) -> bool {
        self.live.off.is_none() && !self.live.short
    }

    /// Something else than the plan that stands is seen.
    #[cfg(test)]
    pub(crate) fn pulled(&self) -> bool {
        self.live.picture.is_some()
    }

    fn let_go(&mut self) {
        let t = std::mem::take(&mut self.live.tally);
        if let Some(since) = t.since.filter(|_| t.pictures > 0 || t.short) {
            let (n, s) = (t.pictures, since.elapsed().as_secs_f32());
            let short = if t.short { ", some of it without a model with room for it" } else { "" };
            tracing::info!(
                "online: home: live walls: {n} picture(s) in a drag of {s:.1} s, at most {:.1} ms to draw one (on its thread) and {:.2} ms to write it{short}",
                t.drawn, t.written
            );
        }
        // Nothing new was asked for since: back from the drafts made the long way.
        if let Some(real) = self.real.clone().filter(|_| self.chained) {
            self.unchain(&real);
            if !self.target.as_ref().is_some_and(|t| t.show == real) {
                self.want = Some(real);
            }
        }
    }

    /// Something really asked for comes after drafts made the long way: what is under way for them
    /// is left, but for the same.
    pub(super) fn unchain(&mut self, show: &Show) {
        if !std::mem::take(&mut self.chained) {
            return;
        }
        self.want = None;
        if self.job.as_ref().is_some_and(|j| j.0 != *show) {
            self.job = None;
        }
        if self.target.as_ref().is_some_and(|t| !t.whole && t.show != *show) {
            self.target = None;
        }
        (self.failed, self.fault) = (None, None);
    }

    fn coming(&self) -> bool {
        self.want.is_some() || self.job.is_some() || self.target.as_ref().is_some_and(|t| !t.whole)
    }

    /// Once a frame, after the walls of the plan and before what is of no use leaves.
    pub(super) fn live_step(&mut self, now: u64, g: &mut dyn Game) {
        self.live.frame += 1;
        self.ring(now, g);
        if self.crowded || !self.live.held && !self.coming() {
            self.live.back.clear();
        }
        if !self.live.held {
            // The walls really made stand, or nothing is to come: they are seen in this same frame.
            if !self.coming() || self.failed.is_some() {
                (self.live.show, self.live.drawn) = (None, None);
                return self.see(None, g);
            }
            if self.live.picture.is_none() {
                return;
            }
            // It may differ from the last draft.
            if let Some(real) = &self.real {
                self.live.ask(real);
            }
        }
        if self.live.off.is_none() {
            self.send();
            self.put(g);
        }
        if self.live.held && !self.follows() {
            self.chain(g);
        }
    }

    /// The draft made as any plan, for want of better.
    fn chain(&mut self, g: &mut dyn Game) {
        if self.coming() || self.failed.is_some() {
            return;
        }
        if self.chained {
            self.see(None, g);
        }
        let Some(draft) = &self.live.show else { return };
        if self.target.as_ref().is_some_and(|t| !t.show.same_shape(draft)) {
            if !std::mem::replace(&mut self.chained, true) {
                self.live.back = self.whole.clone();
            }
            self.want = Some(draft.clone());
        }
    }

    /// Shows this in place of the plan that stands, or that again.
    fn see(&mut self, picture: Option<HashSet<u64>>, g: &mut dyn Game) {
        if self.live.picture.is_none() && picture.is_none() {
            return;
        }
        self.live.picture = picture;
        let frame = self.live.frame;
        for s in self.live.slots.iter_mut().filter(|s| self.cells[s.cell].seen) {
            s.last = frame;
        }
        self.unveil(g);
    }

    // ---- the models that wait ------------------------------------------------------------------

    /// Keeps enough models ready, a few more each frame, while an editor's view stands.
    fn ring(&mut self, now: u64, g: &mut dyn Game) {
        if self.live.off.is_some() && self.live.slots.is_empty() {
            return;
        }
        let editor = self.lit.as_ref().is_some_and(|l| l.view.open && l.view.studio.is_none());
        let whole = self.target.as_ref().filter(|t| t.whole);
        if let Some(t) = whole.filter(|t| editor && !self.live.held && self.live.of != Some(t.since)) {
            self.live.of = Some(t.since);
            // The black around and the storeys below stay as they are, whatever is pulled.
            let still = |s: Skin| matches!(s, Skin::Black | Skin::Grey(_));
            let all = kinds(t.parts.iter().map(|p| p.skin));
            for (kind, p) in all.iter().zip(&t.parts).filter(|(k, _)| !still(k.0)) {
                // Room is made anew when what stands has grown out of most of it, not each time.
                if self.live.families.get(kind).is_none_or(|f| !f.room.easy(p)) {
                    self.live.stale = true;
                    match family(p) {
                        Some(f) => _ = self.live.families.insert(*kind, f),
                        None => _ = self.live.families.remove(kind),
                    }
                }
            }
            let kinds: Vec<Kind> = all.into_iter().filter(|k| !still(k.0)).collect();
            if self.live.kinds != kinds {
                (self.live.kinds, self.live.stale) = (kinds, true);
            }
        }
        if !editor && !self.live.slots.is_empty() && self.live.picture.is_none() {
            self.live.slots.clear();
        }
        for i in 0..self.live.slots.len() {
            let cell = self.live.slots[i].cell;
            let stood = matches!(self.cells[cell].phase, Phase::Standing(_));
            if let Err(why) = self.raise(cell, now, g) {
                self.live.stop(&why);
                break;
            }
            if !stood {
                self.live.slots[i].last = self.live.frame;
            }
        }
        if self.live.stale && editor {
            // The plan that comes has the streamer first, unless it only comes for want of these.
            let wait = self.coming() && !self.live.held;
            self.live.stale = wait || self.fill(now);
        }
    }

    /// Whether there is more to do.
    fn fill(&mut self, now: u64) -> bool {
        let parts = self.target.as_ref().map_or(self.whole.len(), |t| t.parts.len());
        let mut keys = if self.live.off.is_some() { 0 } else { CELLS.saturating_sub(2 * parts + SPARED + KEYS_LEFT) };
        let mut wish: HashMap<Kind, usize> = HashMap::new();
        let known = |k: &&Kind| self.live.families.contains_key(k);
        let others: Vec<Kind> = self.live.kinds.iter().filter(|k| !self.live.need.contains(k)).filter(known).copied().collect();
        let need: Vec<Kind> = self.live.need.iter().filter(known).copied().collect();
        for kinds in [need, others] {
            for _ in 0..TURNS {
                for k in &kinds {
                    if keys > 0 {
                        keys -= 1;
                        *wish.entry(*k).or_default() += 1;
                    }
                }
            }
        }
        // Those with the room of before, or too many, go once they are out of sight.
        let mut have: HashMap<Kind, usize> = HashMap::new();
        let mut more = false;
        let (families, cells) = (&self.live.families, &self.cells);
        self.live.slots.retain(|s| {
            let n = have.entry(s.kind).or_default();
            let good = families.get(&s.kind).is_some_and(|f| Arc::ptr_eq(&f.room, &s.room)) && *n < wish.get(&s.kind).copied().unwrap_or(0);
            *n += usize::from(good);
            more |= !good && cells[s.cell].seen;
            good || cells[s.cell].seen
        });
        let Some(at) = self.lit.as_ref().map(|l| l.at) else { return more };
        let order: Vec<Kind> = self.live.need.iter().chain(&self.live.kinds).copied().collect();
        let mut opened = 0;
        for kind in order {
            while have.get(&kind).copied().unwrap_or(0) < wish.get(&kind).copied().unwrap_or(0) {
                if opened == KEYS_A_FRAME {
                    return true;
                }
                opened += 1;
                let Some(f) = self.live.families.get(&kind) else { break };
                let (room, first) = (f.room.clone(), f.first.clone());
                let Some(i) = self.spare(false) else {
                    // The plans need them more: what they keep unseen is not to go for these.
                    self.crowded = false;
                    return true;
                };
                match self.works.open(i) {
                    Ok(true) => {}
                    Ok(false) => return true,
                    Err(why) => {
                        self.live.stop(&why);
                        return true;
                    }
                }
                self.works.give(i, first);
                let c = &mut self.cells[i];
                (c.phase, c.mark, c.at, c.since, c.tries) = (Phase::Loading, slot_mark(i), at, now, 0);
                (c.geo, c.live, c.seen, c.leaving, c.storey) = (0, true, false, false, 0);
                self.live.slots.push(Slot { cell: i, kind, room, last: self.live.frame });
                *have.entry(kind).or_default() += 1;
            }
        }
        more
    }

    // ---- the pictures --------------------------------------------------------------------------

    /// The newest draft to the thread, and what it drew back.
    fn send(&mut self) {
        let Some(show) = self.live.show.clone() else { return };
        if !self.lit.as_ref().is_some_and(|l| l.view.open && l.at == show.at) {
            self.live.short = true;
            return;
        }
        if self.live.drawer.as_ref().is_some_and(|d| d.thread.is_finished()) {
            return self.live.stop("drawing a draft panicked");
        }
        if !self.live.sent {
            // Known once the first model was loaded: what stands is of them.
            let Some(stock) = self.works.stock() else {
                self.live.short = true;
                return;
            };
            if self.live.drawer.is_none() {
                match Drawer::start() {
                    Ok(d) => self.live.drawer = Some(d),
                    Err(e) => return self.live.stop(&format!("no thread to draw the drafts: {e}")),
                }
            }
            let l = &mut self.live;
            (l.serial, l.sent) = (l.serial + 1, true);
            let there = self.cells.iter().filter(|c| stands(c, show.at) && !c.live).map(|c| c.geo).collect();
            let rooms = l.families.iter().map(|(k, f)| (*k, f.room.clone())).collect();
            let ask = Ask { serial: l.serial, show, rooms, there, stock, skins: self.skins.clone() };
            if let Some(d) = &l.drawer {
                d.mail().ask = Some(ask);
                d.mail.1.notify_one();
            }
        }
        let Some(mut new) = self.live.drawer.as_ref().and_then(|d| d.mail().drawn.take()) else { return };
        if new.serial < self.live.from {
            return;
        }
        for (skin, picture) in std::mem::take(&mut new.pictures) {
            if self.skins.insert(skin) {
                self.works.picture(skin, picture);
            }
        }
        self.live.tally.drawn = self.live.tally.drawn.max(new.ms);
        self.live.drawn = Some(new);
    }

    /// Shows the last draft drawn if there are models for all that changed; if they are only still
    /// too fresh out of sight, the picture before stays some frames more.
    fn put(&mut self, g: &mut dyn Game) {
        let (Some(drawn), Some(at)) = (self.live.drawn.take(), self.live.show.as_ref().map(|s| s.at)) else { return };
        let pieces = match &drawn.pieces {
            Ok(p) => p,
            // The same is said when the plan itself is made.
            Err(_) => return self.live.short = true,
        };
        let mut marks = HashSet::new();
        let mut taken: HashSet<usize> = HashSet::new();
        let mut left = Vec::new();
        for p in pieces {
            let has = |i: &usize| {
                let c = &self.cells[*i];
                c.geo == p.geo && stands(c, at) && !taken.contains(i) && self.works.dressed(*i)
            };
            match (0..self.cells.len()).find(has) {
                Some(i) => {
                    taken.insert(i);
                    marks.insert(self.cells[i].mark);
                }
                None => left.push(p),
            }
        }
        let (mut wait, mut short, mut again) = (false, false, false);
        let mut writes = Vec::new();
        for p in left {
            if !self.live.need.contains(&p.kind) {
                self.live.need.push(p.kind);
                self.live.stale = true;
            }
            match &p.fill {
                // It went since it was drawn.
                Fill::There => again = true,
                Fill::Short(b) => {
                    short = true;
                    // Models with room for it are loaded; a draft that comes meanwhile does not start
                    // that over, but for one that does not fit in it either.
                    if self.live.families.get(&p.kind).is_some_and(|f| f.room.takes(b)) {
                        again = true;
                    } else if let Some(f) = family(b) {
                        self.live.families.insert(p.kind, f);
                        (self.live.stale, again) = (true, true);
                    }
                }
                Fill::Ready(room, made) => {
                    let of: Vec<&Slot> = self.live.slots.iter().filter(|s| Arc::ptr_eq(&s.room, room) && stands(&self.cells[s.cell], at)).collect();
                    if of.len() < LEAST_TURNS {
                        short = true;
                        continue;
                    }
                    let quiet = |s: &&&Slot| self.live.frame >= s.last + QUIET && !self.cells[s.cell].seen && !taken.contains(&s.cell);
                    match of.iter().filter(quiet).min_by_key(|s| s.last).map(|s| s.cell).filter(|c| self.works.dressed(*c)) {
                        Some(c) => {
                            taken.insert(c);
                            writes.push((c, p, made));
                        }
                        None => wait = true,
                    }
                }
            }
        }
        self.live.short = short;
        self.live.tally.short |= short;
        if again {
            self.live.sent = false;
        }
        if again || short || wait {
            self.live.drawn = Some(drawn);
            return;
        }
        let start = Instant::now();
        for (cell, p, made) in writes {
            self.cells[cell].geo = 0;
            if let Err(why) = self.works.rewrite(cell, made) {
                return self.live.stop(&why);
            }
            (self.cells[cell].geo, self.cells[cell].storey) = (p.geo, p.storey);
            marks.insert(self.cells[cell].mark);
        }
        let took = start.elapsed().as_secs_f32() * 1000.0;
        if !std::mem::replace(&mut self.live.told, true) {
            tracing::info!(
                "online: home: live walls: on, corners written in place: {} model(s) with room for {} part(s), the first picture drawn in {:.1} ms and written in {took:.2} ms",
                self.live.slots.len(), self.live.kinds.len(), drawn.ms
            );
        }
        let t = &mut self.live.tally;
        (t.pictures, t.written) = (t.pictures + 1, t.written.max(took));
        #[cfg(test)]
        {
            self.live.last_shown = drawn.serial;
        }
        self.see(Some(marks), g);
    }
}

fn stands(c: &Cell, at: [f32; 3]) -> bool {
    matches!(c.phase, Phase::Standing(_)) && c.at == at
}

/// Models for parts like this one. `None`: it is too large for any to spare.
fn family(b: &Arc<Blocks>) -> Option<Family> {
    let (mut low, mut high) = (b.low, b.high);
    for a in 0..3 {
        low[a] -= AROUND[a];
        high[a] += AROUND[a];
    }
    let room = Room::around(b, low, high)?;
    let first = Arc::new(Blocks::clone(b).in_room(&room)?);
    Some(Family { room: Arc::new(room), first })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{AT, Run};
    use super::*;
    use seventh_house::plan::{Hole, Opening};

    /// A room with a wall across it, `n` from the middle, and a window in that wall.
    fn across(n: i32, window: Option<i32>) -> Plan {
        let mut p = Plan::default();
        p.walls.push(Wall { a: [-300, n], b: [300, n], thick: 10, left: 3, right: 2, ..Default::default() });
        p.openings.extend(window.map(|at| Opening { wall: 4, kind: Hole::Window, style: 1, at, wide: 120, sill: 90, high: 120, ..Opening::default() }));
        p
    }

    fn view() -> View {
        View { open: true, ..View::default() }
    }

    /// What is seen: the corners of each part in view.
    fn seen(r: &Run) -> Vec<Vec<u8>> {
        let f = r.works.0.lock().unwrap();
        let cells = r.s.cells.iter().enumerate().filter(|(_, c)| matches!(c.phase, Phase::Standing(e) if !r.g.unseen.contains(&e) && r.g.existing.contains(&e)));
        let mut all: Vec<Vec<u8>> = cells.map(|(i, _)| f.drawn[&i].clone()).collect();
        all.sort();
        all
    }

    /// Where the corners seen are, to the centimetre (halves all on one side), in any order: what a plan looks like, whatever
    /// models it is in. Those to spare are at a corner that is seen.
    fn places(corners: &[Vec<u8>]) -> std::collections::BTreeSet<[i32; 3]> {
        corners.iter().flat_map(|c| crate::house::shapes::places(c)).map(|p| p.map(|v| (v * 100.0 + 0.25).round() as i32)).collect()
    }

    fn of(plan: &Plan) -> std::collections::BTreeSet<[i32; 3]> {
        of_storey(plan, None)
    }

    fn of_storey(plan: &Plan, storey: Option<usize>) -> std::collections::BTreeSet<[i32; 3]> {
        let parts = shape::build_on(plan, storey, &[], true).parts;
        let made: Vec<Vec<u8>> = parts.into_iter().map(|p| Blocks::new(p).unwrap().over(&crate::house::shapes::stock()).unwrap().corners).collect();
        places(&made)
    }

    impl Run {
        /// An editor whose plan stands, with the models for a drag.
        fn editor(plan: &Plan) -> Run {
            let mut r = Run::new();
            r.g.making_takes = 2;
            r.s.show_as(plan, AT, &view());
            r.until(State::Ready, |_| {});
            r.frames(100);
            assert!(!r.s.live.stale && !r.s.live.slots.is_empty());
            r
        }

        /// A frame of the editor.
        fn frame(&mut self, draft: Option<&Plan>) {
            self.s.live(draft, AT, &view());
            self.frames(1);
            // The thread that draws has the time a frame takes.
            for _ in 0..500 {
                let busy = |d: &Drawer| d.mail().ask.is_some() || self.s.live.sent && self.s.live.drawn.is_none() && d.mail().drawn.is_none();
                if draft.is_none() || self.s.live.off.is_some() || !self.s.live.drawer.as_ref().is_some_and(busy) || self.s.live.shown() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }

        fn drag(&mut self, draft: &Plan, frames: usize) {
            for _ in 0..frames {
                self.frame(Some(draft));
            }
        }
    }

    impl Live {
        /// The newest draft is what is seen.
        fn shown(&self) -> bool {
            self.sent && self.drawn.is_none() && self.picture.is_some() && self.last_shown == self.serial
        }
    }

    #[test]
    fn walls_follow_each_move_and_no_picture_is_half_done() {
        let first = across(0, Some(300));
        let mut r = Run::editor(&first);
        let gives = r.works.0.lock().unwrap().gives;
        let mut plans = vec![of(&first)];
        let mut changes = 0;
        for n in 1..60 {
            let draft = across(n * 4, Some(300));
            plans.push(of(&draft));
            let before = seen(&r);
            let seen_before: Vec<usize> = r.s.cells.iter().enumerate().filter(|(_, c)| c.seen).map(|(i, _)| i).collect();
            let writes = r.works.0.lock().unwrap().writes.len();
            r.frame(Some(&draft));
            let f = r.works.0.lock().unwrap();
            assert!(f.writes[writes..].iter().all(|w| !seen_before.contains(w)), "written in plain sight");
            drop(f);
            let now = seen(&r);
            changes += usize::from(now != before);
            let looks = places(&now);
            let which = plans.iter().rposition(|p| *p == looks).expect("half of one draft and half of another");
            assert!(which + 3 >= plans.len(), "frame {n} shows the draft of frame {which}");
            assert!(r.s.follows());
        }
        assert!(changes >= 55, "{changes} pictures in 59 frames");
        assert_eq!(r.works.0.lock().unwrap().gives, gives, "nothing went through the streamer");
    }

    #[test]
    fn a_model_is_written_only_after_some_frames_out_of_sight() {
        let mut r = Run::editor(&across(0, None));
        let mut last: HashMap<usize, u64> = HashMap::new();
        for n in 1..80u64 {
            let had = r.works.0.lock().unwrap().writes.len();
            for (i, _) in r.s.cells.iter().enumerate().filter(|(_, c)| c.seen) {
                last.insert(i, n);
            }
            r.frame(Some(&across(n as i32 * 3, None)));
            for w in &r.works.0.lock().unwrap().writes[had..] {
                assert!(last.get(w).is_none_or(|l| n - l >= QUIET), "cell {w} seen in frame {:?}, written in {n}", last.get(w));
            }
        }
    }

    #[test]
    fn let_go_the_last_picture_stays_until_the_walls_really_made_stand() {
        let mut r = Run::editor(&across(0, Some(300)));
        r.drag(&across(80, Some(300)), 6);
        let end = across(90, Some(300));
        let (dragged, last) = (of(&across(80, Some(300))), of(&end));
        assert_eq!(places(&seen(&r)), dragged);
        r.s.show_as(&end, AT, &view());
        r.s.live(None, AT, &view());
        let mut frames = 0;
        r.until(State::Ready, |r| {
            frames += 1;
            let now = places(&seen(r));
            assert!(now == dragged || now == last, "neither the last draft nor the plan");
        });
        assert!(frames > 5 && r.s.live.picture.is_none());
        assert!(r.s.cells.iter().all(|c| !c.live || !c.seen), "a model that waits is still seen");
        assert_eq!(places(&seen(&r)), last);
        // And once more, at once.
        r.drag(&across(-50, Some(300)), 8);
        assert_eq!(places(&seen(&r)), of(&across(-50, Some(300))));
    }

    #[test]
    fn a_drag_taken_up_while_the_plan_before_is_still_made_goes_on_from_what_is_seen() {
        let mut r = Run::editor(&across(0, None));
        r.drag(&across(60, None), 6);
        r.s.show_as(&across(60, None), AT, &view());
        r.frame(None);
        let old = of(&across(0, None));
        for n in 0..80 {
            r.frame(Some(&across(60 + n, None)));
            assert_ne!(places(&seen(&r)), old, "back to the first plan for a frame");
        }
        assert_eq!(r.s.lit.as_ref().unwrap().plan, across(60, None));
    }

    #[test]
    fn a_drag_given_up_shows_the_plan_that_stands_in_the_same_frame() {
        let mut r = Run::editor(&across(0, Some(200)));
        let before = seen(&r);
        r.drag(&across(100, Some(200)), 10);
        assert_ne!(seen(&r), before);
        r.frame(None);
        assert_eq!(seen(&r), before);
        r.frames(60);
        assert_eq!((seen(&r), r.s.state()), (before, State::Ready));
    }

    #[test]
    fn an_object_that_is_pulled_changes_no_wall() {
        let first = across(0, None);
        let mut r = Run::editor(&first);
        let mut draft = first.clone();
        draft.items.push(Item { model: 0x77, at: [50, 0, 0], turn: 0 });
        r.drag(&draft, 5);
        assert!(!r.s.live.held && !r.s.pulled() && r.s.live.drawer.is_none());
        // A wall pulled back to where it was is let go.
        r.drag(&across(40, None), 8);
        assert!(r.s.pulled());
        r.frame(Some(&draft));
        assert!(!r.s.pulled() && places(&seen(&r)) == of(&first));
    }

    #[test]
    fn a_draft_with_an_opening_or_a_wall_more_follows_too() {
        let mut r = Run::editor(&across(0, None));
        let gives = r.works.0.lock().unwrap().gives;
        for (n, window) in [(0, Some(150)), (0, Some(250)), (0, None), (30, Some(300))] {
            let mut draft = across(n, window);
            r.drag(&draft, 8);
            assert!(places(&seen(&r)) == of(&draft), "{n} {window:?} {:?}", r.s.live.short);
            draft.walls.push(Wall { a: [0, n], b: [0, 380], thick: 12, left: 3, right: 3, ..Default::default() });
            r.drag(&draft, 8);
            assert!(places(&seen(&r)) == of(&draft), "{n} {window:?} {:?}", r.s.live.short);
        }
        assert_eq!(r.works.0.lock().unwrap().gives, gives);
    }

    #[test]
    fn a_wall_of_an_upper_storey_follows_too_and_the_one_below_is_not_touched() {
        use seventh_house::plan::{Flight, Stair, Storey};
        let house = |n: i32| {
            let up = across(n, Some(300));
            let mut p = Plan::default();
            p.stairs.push(Stair { at: [-200, 0], turn: 0, flight: Flight::Half, wide: 80, finish: 1, ladder: false });
            p.above.push(Storey::from(Plan { height: 260, lights: vec![], ..up }));
            p
        };
        let on = |down: &[bool]| View { storey: Some(1), down: down.to_vec(), open: true, ..View::default() };
        let mut r = Run::new();
        r.s.show_as(&house(250), AT, &on(&[]));
        r.until(State::Ready, |_| {});
        r.frames(150);
        let below: Vec<usize> = r.s.cells.iter().enumerate().filter(|(_, c)| c.seen && c.storey == 0).map(|(i, _)| i).collect();
        assert!(!below.is_empty() && r.s.live.kinds.iter().all(|k| !matches!(k.0, Skin::Grey(_) | Skin::Black)));
        let mut follows = 0;
        for n in 1..40 {
            r.s.live(Some(&house(250 + n)), AT, &on(&[]));
            // The first picture takes longer on a loaded computer; two seconds at most.
            for _ in 0..100 {
                r.frames(1);
                std::thread::sleep(std::time::Duration::from_millis(20));
                if r.s.follows() && r.s.live.picture.is_some() {
                    follows += 1;
                    break;
                }
            }
        }
        assert!(follows > 30, "{follows}");
        // The last one is drawn beside the game: a loaded computer takes longer.
        let last = of_storey(&house(289), Some(1));
        for _ in 0..250 {
            r.frames(8);
            if places(&seen(&r)) == last {
                break;
            }
        }
        assert_eq!(places(&seen(&r)), last);
        assert!(below.iter().all(|i| r.s.cells[*i].seen && !r.s.cells[*i].live), "the storey below was made again");
        assert!(r.s.cells.iter().filter(|c| c.live && c.seen).all(|c| c.storey == 1 && c.look == Look::PLACED));
        // One of its own walls is down, not the ground's.
        r.s.show_as(&house(250), AT, &on(&[true, false, false, false, false]));
        let mut more = house(280);
        more.above[0].walls.push(Wall { a: [0, 280], b: [0, 380], thick: 10, left: 1, right: 1, ..Default::default() });
        r.s.live(Some(&more), AT, &on(&[true, false, false, false, false]));
        assert_eq!(r.s.live.show.as_ref().unwrap().view.down, [true, false, false, false, false, false]);
    }

    #[test]
    fn leaving_a_storey_while_its_last_picture_is_held_leaves_none_of_the_models_that_wait_in_sight() {
        let mut r = Run::editor(&across(0, None));
        r.drag(&across(60, None), 8);
        r.s.show_as(&across(60, None), AT, &View { storey: Some(0), ..view() });
        r.s.live(None, AT, &view());
        r.until(State::Ready, |_| {});
        r.frames(60);
        assert!(r.s.cells.iter().all(|c| !c.live || !c.seen && !c.leaving));
    }

    #[test]
    fn a_draft_too_large_for_the_models_that_wait_gets_larger_ones_and_comes_the_long_way_meanwhile() {
        let mut r = Run::editor(&Plan::default());
        let mut big = Plan::default();
        for i in 0..60 {
            big.walls.push(Wall { a: [-350, -390 + i * 13], b: [350, -390 + i * 13], thick: 8, left: 0, right: 0, ..Default::default() });
        }
        r.frame(Some(&big));
        r.drag(&big, 3);
        assert!(!r.s.follows());
        for _ in 0..300 {
            r.frame(Some(&big));
        }
        assert_eq!(places(&seen(&r)), of(&big));
        assert!(r.s.follows(), "there is room by now");
        r.frame(None);
        r.until(State::Ready, |_| {});
        assert_eq!(places(&seen(&r)), of(&Plan::default()));
        assert!(!r.s.chained);
    }

    #[test]
    fn a_check_that_fails_goes_the_long_way_without_an_error() {
        let mut r = Run::editor(&across(0, None));
        let before = seen(&r);
        r.works.0.lock().unwrap().unwritable = Some("the title did not lock a buffer of ours".into());
        r.frame(Some(&across(50, None)));
        r.drag(&across(50, None), 3);
        assert!(!r.s.follows() && r.s.live.off.is_some());
        let mut looks = Vec::new();
        for n in 0..200 {
            r.frame(Some(&across(50 + n / 40 * 10, None)));
            std::thread::sleep(std::time::Duration::from_millis(1));
            let now = places(&seen(&r));
            if looks.last() != Some(&now) {
                looks.push(now);
            }
            assert!(!matches!(r.s.state(), State::Failed(_)));
        }
        // The last one may still be on its way.
        let last = of(&across(90, None));
        for _ in 0..2000 {
            if looks.last() == Some(&last) {
                break;
            }
            r.frame(Some(&across(90, None)));
            std::thread::sleep(std::time::Duration::from_millis(1));
            let now = places(&seen(&r));
            if looks.last() != Some(&now) {
                looks.push(now);
            }
            assert!(!matches!(r.s.state(), State::Failed(_)));
        }
        assert!(looks.len() >= 4 && looks.iter().all(|l| !l.is_empty()), "{} pictures", looks.len());
        assert_eq!(*looks.last().unwrap(), last);
        // Given up: the first plan again, whose models were kept.
        let gives = r.works.0.lock().unwrap().gives;
        r.frame(None);
        r.until(State::Ready, |_| {});
        assert_eq!((seen(&r), r.works.0.lock().unwrap().gives), (before, gives));
        assert!(r.s.live.slots.is_empty());
        // Let go on a plan, it is that one.
        r.s.live(Some(&across(20, None)), AT, &view());
        r.frames(2);
        r.s.show_as(&across(30, None), AT, &view());
        r.s.live(None, AT, &view());
        r.until(State::Ready, |_| {});
        assert_eq!(places(&seen(&r)), of(&across(30, None)));
    }

    #[test]
    fn a_plan_that_fails_after_a_drag_shows_the_one_that_stands() {
        let mut r = Run::editor(&across(0, None));
        let before = seen(&r);
        r.drag(&across(100, None), 8);
        r.works.0.lock().unwrap().refuses = true;
        r.s.show_as(&across(100, None), AT, &view());
        r.s.live(None, AT, &view());
        r.until(State::Failed("no".into()), |_| {});
        r.frames(1);
        assert_eq!(seen(&r), before);
    }

    #[test]
    fn a_model_streamed_out_and_in_again_is_written_again() {
        let mut r = Run::editor(&across(0, None));
        r.drag(&across(20, None), 8);
        r.drag(&across(40, None), 8);
        let i = r.s.live.slots.iter().map(|s| s.cell).find(|c| r.s.cells[*c].geo != 0 && !r.s.cells[*c].seen).unwrap();
        r.works.0.lock().unwrap().bare.insert(i);
        r.drag(&across(40, None), 40);
        assert_eq!(r.s.cells[i].geo, 0, "what it holds is not known any more");
        assert!(r.works.0.lock().unwrap().bare.is_empty());
    }

    #[test]
    fn nothing_waits_once_nobody_draws() {
        let mut r = Run::editor(&across(0, None));
        assert!(r.s.live.slots.len() >= 10);
        r.s.show(&across(0, None), AT);
        r.until(State::Ready, |_| {});
        r.frames(100);
        assert!(r.s.live.slots.is_empty() && r.s.cells.iter().all(|c| !c.live || c.phase == Phase::Out));
        r.s.clear();
        r.frames(100);
        assert_eq!(r.g.existing.len(), 1, "only the player");
    }

    #[test]
    fn walls_that_are_down_stay_down_in_a_draft_with_others() {
        let p = Plan::default();
        let down = [true, false, false, false];
        assert_eq!(down_in(&p.walls, &down, &p.walls), down);
        // The first one split in two, the second one gone.
        let mut d = p.walls.clone();
        let half = Wall { b: [0, -400], ..d[0] };
        d.splice(0..2, [half, Wall { a: [0, -400], ..d[0] }]);
        d.push(Wall { a: [0, 0], b: [100, 0], ..half });
        d.push(half);
        assert_eq!(down_in(&p.walls, &down, &d), [true, true, false, false, false, true]);
        assert!(down_in(&p.walls, &[false; 4], &d).is_empty() && down_in(&p.walls, &[true], &d).is_empty());
    }

    /// `cargo test --release -p larp-online --lib how_long -- --ignored --nocapture`
    #[test]
    #[ignore = "prints how long things take"]
    fn how_long_a_large_draft_takes() {
        let mut p = Plan { walls: Vec::new(), openings: Vec::new(), ..Plan::default() };
        for i in 0..=8 {
            for j in 0..8 {
                let (at, from) = (i * 400 - 1_600, j * 400 - 1_600);
                p.walls.push(Wall { a: [at, from], b: [at, from + 400], thick: 15, left: (i % 8) as u8, right: 5, ..Default::default() });
                p.walls.push(Wall { a: [from, at], b: [from + 400, at], thick: 15, left: 7, right: (j % 8) as u8, ..Default::default() });
            }
        }
        for i in 0..16 {
            let [x, y] = [i % 4, i / 4].map(|v| v * 800 - 1_600);
            p.walls.push(Wall { a: [x + 200, y], b: [x + 200, y + 250], thick: 10, left: 1, right: 1, ..Default::default() });
        }
        for i in 0..80 {
            let kind = [Hole::Door, Hole::Window, Hole::Arch][i % 3];
            p.openings.push(Opening { wall: i, kind, style: i as u8, at: 200, wide: 100, sill: if i % 3 == 1 { 90 } else { 0 }, high: 120, ..Opening::default() });
        }
        assert_eq!((p.walls.len(), p.openings.len()), (160, 80));
        for (what, plan) in [("a room", across(0, Some(300))), ("160 walls, 80 openings", p)] {
            let mut r = Run::editor(&plan);
            let (mut drawn, mut frame) = (Vec::new(), Vec::new());
            for n in 0..200 {
                let mut d = plan.clone();
                d.walls.last_mut().unwrap().b[0] += n % 60 + 1;
                let start = Instant::now();
                r.s.live(Some(&d), AT, &view());
                r.now += 16;
                r.s.tick(r.now, &mut r.g);
                frame.push(start.elapsed().as_secs_f32() * 1000.0);
                std::thread::sleep(std::time::Duration::from_millis(8));
                drawn.extend(r.s.live.drawer.as_ref().and_then(|d| d.mail().drawn.as_ref().map(|d| d.ms)));
            }
            let of = |v: &mut Vec<f32>| {
                v.sort_by(f32::total_cmp);
                (v[v.len() / 2], v[v.len() - 1])
            };
            let t = &r.s.live.tally;
            println!(
                "{what}: {} part(s), {} model(s) waiting, {} pictures in 200 frames; to draw one on the thread {:.2?} ms, the script's frame {:.2?} ms (half of them, the worst), writes at most {:.2} ms",
                r.s.live.kinds.len(), r.s.live.slots.len(), t.pictures, of(&mut drawn), of(&mut frame), t.written
            );
        }
    }
}
