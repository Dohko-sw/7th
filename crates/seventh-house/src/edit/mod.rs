//! The interior editor: what each tool does with the pointer, the keys and the page's words. No
//! game and no network: the client gives it what the player does and shows what it says.
//!
//! Each frame, in this order:
//! 1. [`Editor::command`] for each word of the page;
//! 2. [`Editor::key`] for each key just pressed and [`Editor::step`] with those held, unless a
//!    field of the page has the keyboard;
//! 3. the camera at [`Camera::pose`];
//! 4. [`Editor::pointer`] with what is under the pointer ([`Camera::ray`]), `None` over the page;
//! 5. [`Editor::overlay`] on the screen, [`Editor::in_hand`] and [`Editor::down`] in the scene,
//!    [`Editor::view`] to the page when it is another one, and the shapes made again when
//!    [`Editor::rev`] is another one.
//!
//! The camera, its rays and the overlay are where the storey one is on is ([`Editor::storey`]);
//! [`Editor::down`] and [`Editor::in_hand`] are of that storey, from its floor; [`Editor::plan`] and
//! [`Editor::draft`] are the whole house. In here all is as on a ground floor: rays come down by the
//! storey's height, the overlay goes up by it.
//!
//! The way of working is that of the life simulations' build mode. Its logic leans on two
//! MIT projects named in CREDITS.md.

mod arena;
pub(crate) mod body;
mod camera;
mod change;
pub(crate) mod closed;
pub(crate) mod geo;
mod graph;
mod hand;
mod hollows;
mod mezzanine;
mod overlay;
mod pick;
pub(crate) mod place;
mod ray;
mod reach;
mod say;
pub(crate) mod stairs;
mod storeys;
mod swing;
#[cfg(test)]
mod tests;
mod walls;
mod drops;
mod things;
mod track;
mod yard;

use std::collections::VecDeque;

pub use body::Size;
use body::Sizes;
pub use camera::{Camera, FOV, Pose};
use closed::{Closed, closed};
use geo::{P, p};
pub(crate) use geo::round_turn;
use hand::Hold;
pub use overlay::{Fill, Label, Line, Overlay, Tint};
use pick::Scene;
pub use ray::Ray;
pub use arena::View as ArenaView;
pub use drops::View as DropsView;
pub use things::View as ThingsView;
pub use track::View as TrackView;
pub use yard::{Do as YardDo, Step as YardStep, View as YardView, Yard, GARAGE_RING_M};

use crate::page::{Do, Face, Set, Tool, Walls};
use crate::ready::Model;
use crate::plan::{FLIGHTS, HEIGHTS, Item, Light, Opening, Plan, Stair, Stash};
use crate::hollow::{Hollow, Layer};
use crate::uses::Use;
use walls::Mark;

/// How many steps back there are.
pub const STEPS: usize = 200;
/// A press that goes no further, in heights of the picture, is a click.
const STILL: f32 = 0.006;
/// How much faster the camera goes with Shift.
const FAST: f32 = 2.5;

/// Something of the plan, by its place in its list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Thing {
    /// A side of a wall.
    Wall { wall: usize, left: bool },
    Room(usize),
    Opening(usize),
    Item(usize),
    Light(usize),
    Entry,
    Stair(usize),
    Stash(usize),
    /// Cut in the floor, or in the ceiling.
    Hollow { layer: Layer, index: usize },
}

/// What the player does with the pointer, this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pointer {
    /// What it goes through; `None` when it is over the page or out of the window.
    pub ray: Option<Ray>,
    /// Where it is, in heights of the picture from the top left, over the page too.
    pub at: [f32; 2],
    pub left: bool,
    pub right: bool,
    pub middle: bool,
    /// Notches, away from the player above 0.
    pub wheel: i32,
    pub mods: Mods,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What follows the pointer without being in the plan: the client shows the object itself there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InHand {
    pub what: Held,
    /// It can be put there.
    pub good: bool,
}

/// `index`: the one of the storey one is on being moved, not to be shown where it was; `None`: a new
/// one. Heights are from the floor of that storey.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Held {
    Item { index: Option<usize>, item: Item },
    Light { index: Option<usize>, light: Light },
    Opening { index: Option<usize>, opening: Opening },
    /// Shown by the overlay alone.
    Stair { index: Option<usize>, stair: Stair },
    /// So is this.
    Stash { index: Option<usize>, stash: Stash },
}

/// A turn the plan can hold.
fn whole_turn(turn: i32) -> i32 {
    geo::round_turn(f64::from(turn)).round() as i32
}

/// Virtual keys.
mod vk {
    pub const ESCAPE: u8 = 0x1B;
    pub const DELETE: u8 = 0x2E;
    pub const BACK: u8 = 0x08;
    pub const PAGE_UP: u8 = 0x21;
    pub const PAGE_DOWN: u8 = 0x22;
    pub const END: u8 = 0x23;
    pub const HOME: u8 = 0x24;
    pub const LEFT: u8 = 0x25;
    pub const UP: u8 = 0x26;
    pub const RIGHT: u8 = 0x27;
    pub const DOWN: u8 = 0x28;
}

/// A step back or forth: the house as it is there, and the storey what changed is on.
#[derive(Debug, Clone)]
struct Step {
    house: Plan,
    at: usize,
}

/// What would be, were what is held let go now: the storey one is on, and the whole.
#[derive(Debug, Clone)]
struct Draft {
    floor: Plan,
    house: Plan,
}

/// A button that turns the camera since it was pressed there, once the pointer moved.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Looks {
    from: [f32; 2],
    went: bool,
    /// The floor that goes with the pointer instead.
    pan: Option<P>,
}

#[derive(Debug, Clone)]
pub struct Editor {
    pub camera: Camera,
    /// All of it, as it is kept.
    house: Plan,
    /// The storey one is on, and that storey alone.
    at: usize,
    plan: Plan,
    rev: u32,
    /// The house as it was last saved.
    saved: Plan,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    closed: Vec<Closed>,
    sizes: Sizes,
    tool: Tool,
    chosen: Option<Thing>,
    grid: i32,
    walls: Walls,
    down: Vec<bool>,
    hold: Hold,
    /// Always one that can be kept, and another one than what is kept.
    draft: Option<Draft>,
    ghost: Option<InHand>,
    /// What is under the pointer.
    hover: Option<Thing>,
    /// The point a wall or a room would start from.
    start: Option<P>,
    refused: Option<String>,
    measure: Option<String>,
    /// Of what is in hand: its turn, whether the player turned it, and how much it is raised.
    turn: i32,
    by_hand: bool,
    lift: i32,
    /// The finish of the stairs in hand.
    steps: u8,
    /// What was painted last, and with what: the pot is taken up again as it was.
    pot: (Face, u8, i32),
    /// How the next door stands open.
    swing: Option<u8>,
    /// And whether it is closed when one comes in.
    shut: bool,
    /// The editor's own light is on.
    lit: bool,
    /// Its rays as on the ground floor.
    last: Pointer,
    looks: Option<Looks>,
    /// The object clicked was already the one chosen: let go without moving, the next one there is.
    again: bool,
    /// The one chosen so, by going through those under the pointer.
    through: Option<usize>,
    /// The corner picked, of the walls of what is selected.
    corner: Option<[i32; 2]>,
    /// The same of what is cut out that is selected, by its place.
    knob: Option<usize>,
    /// What is cut out as it was last drawn or pulled, whether it can be so or not.
    tried: Option<Hollow>,
    /// The ceiling is looked at, from under it.
    under: bool,
    /// The corners of the walls being drawn one after the other; the next goes from the last.
    chain: Vec<P>,
    /// Where the wall under the pointer would be cut.
    mark: Option<Mark>,
    /// The object turned last, and the middle it was turned about: whole centimetres would take it
    /// a little further each time.
    pivot: Option<(Item, P)>,
    /// Of the house as it is kept: why it cannot be saved, why there is no storey more, and how
    /// large the rooms of the other storeys are.
    unfinished: Option<String>,
    no_storey: Option<&'static str>,
    elsewhere: f64,
    ready: Option<Ready>,
}

/// A ready-made interior ([`crate::ready`]) while its furniture finds its place: how large it is
/// comes from the game bit by bit.
#[derive(Debug, Clone, Copy)]
struct Ready {
    model: &'static Model,
    /// Some size came since it was last laid out.
    news: bool,
    /// Seconds since then, and since it was begun.
    waited: f32,
    age: f32,
}

/// It is laid out again no more often than this while sizes come, and no more after so long:
/// a model the game never says anything of keeps the size it was guessed.
const LAID_EVERY: f32 = 1.5;
const LAID_FOR: f32 = 20.0;

/// The rooms of each storey as its walls make them.
fn tidy(mut house: Plan) -> Plan {
    for n in 0..house.storeys() {
        let Some(before) = house.storey(n) else { break };
        let mut floor = before.clone();
        graph::settle(&before, &mut floor);
        floor.rooms.truncate(crate::plan::MOST_ROOMS);
        house.put(n, floor);
    }
    house
}

impl Editor {
    /// On a ready-made interior, not saved yet.
    pub fn ready(model: &'static Model) -> Editor {
        let mut e = Editor::new(model.plan(body::Size::guess_of));
        e.saved = Plan::default();
        e.ready = Some(Ready { model, news: false, waited: 0.0, age: 0.0 });
        e
    }

    /// Lays it out with the sizes that are known by now, until all are, or until
    /// the player changes something: from then on it is theirs.
    fn lay(&mut self, seconds: f32) {
        let Some(r) = &mut self.ready else { return };
        (r.waited, r.age) = (r.waited + seconds, r.age + seconds);
        let r = *r;
        if !self.undo.is_empty() || !self.redo.is_empty() {
            self.ready = None;
            return;
        }
        let over = self.unknown().is_empty() || r.age > LAID_FOR;
        if r.news && (over || r.waited > LAID_EVERY) && self.hold == Hold::No {
            let house = tidy(r.model.plan(|m| self.sizes.of(m)));
            if house != self.house {
                self.house = house;
                self.changed();
            }
            self.ready = Some(Ready { news: false, waited: 0.0, ..r });
        } else if over && !r.news {
            self.ready = None;
        }
    }

    /// On a plan that was read ([`Plan::read`]), or a new one.
    pub fn new(house: Plan) -> Editor {
        let house = tidy(house);
        let mut e = Editor {
            camera: Camera::default(),
            rev: 1,
            saved: house.clone(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            down: Vec::new(),
            chosen: None,
            closed: Vec::new(),
            at: 0,
            plan: Plan::default(),
            house,
            sizes: Sizes::default(),
            tool: Tool::Select,
            grid: 25,
            walls: Walls::Cut,
            hold: Hold::No,
            draft: None,
            ghost: None,
            hover: None,
            start: None,
            refused: None,
            measure: None,
            turn: 0,
            by_hand: false,
            lift: 0,
            steps: graph::BARE_FLOOR,
            pot: (Face::Wall, 2, 0),
            swing: Some(0),
            shut: false,
            lit: true,
            last: Pointer::default(),
            looks: None,
            again: false,
            through: None,
            corner: None,
            knob: None,
            tried: None,
            under: false,
            chain: Vec::new(),
            mark: None,
            pivot: None,
            unfinished: None,
            no_storey: None,
            elsewhere: 0.0,
            ready: None,
        };
        e.load();
        e.chosen = (e.closed.len() == 1).then_some(Thing::Room(0));
        e.centre();
        e.camera.arrive();
        e.lower();
        e
    }

    /// After an error of ours in this one: the house as it was kept, seen from the same place, on
    /// the same storey, with nothing in hand and nothing chosen.
    pub fn mended(&self) -> Editor {
        let mut e = Editor::new(self.house.clone());
        (e.saved, e.undo, e.redo) = (self.saved.clone(), self.undo.clone(), self.redo.clone());
        (e.sizes, e.camera, e.last) = (self.sizes.clone(), self.camera.clone(), self.last);
        (e.grid, e.walls, e.lit, e.at, e.chosen) = (self.grid, self.walls, self.lit, self.at, None);
        e.rev = self.rev.wrapping_add(1);
        e.load();
        e.lower();
        e
    }

    /// The whole house as it is kept. While something is dragged it stays as it was: the overlay
    /// shows what would be.
    pub fn plan(&self) -> &Plan {
        &self.house
    }

    /// While something is drawn, dragged or slid, the whole house as it would be if it were let go
    /// now, always one that can be kept: what the client shows meanwhile. `None`: nothing would
    /// change.
    pub fn draft(&self) -> Option<&Plan> {
        self.draft.as_ref().map(|d| &d.house)
    }

    /// Goes up each time [`Editor::plan`] is another one: at the end of a drag or of a slide, not
    /// on the way.
    pub fn rev(&self) -> u32 {
        self.rev
    }

    /// The object, light or opening being placed or moved now.
    pub fn in_hand(&self) -> Option<InHand> {
        self.ghost
    }

    /// For each wall of the storey one is on, whether it is down so that the inside is
    /// seen. Ceilings are never to be shown while one draws.
    pub fn down(&self) -> &[bool] {
        &self.down
    }

    /// The models whose true size the client is still to say.
    pub fn unknown(&self) -> Vec<u64> {
        let held = if let Tool::Item { model } = self.tool { Some(model) } else { None };
        let items = self.house.items.iter().chain(self.house.above.iter().flat_map(|s| &s.items));
        let mut all: Vec<u64> = items.map(|i| i.model).chain(held).filter(|m| !self.sizes.knows(*m)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The box of a model as the game has it, in centimetres from its own point.
    pub fn learn(&mut self, model: u64, size: Size) {
        self.sizes.learn(model, size);
        if let Some(r) = &mut self.ready {
            r.news = true;
        }
    }

    /// The server has this plan: the one that was sent, for the player went on meanwhile.
    pub fn kept(&mut self, plan: Plan) {
        self.saved = plan;
    }

    pub fn is_dirty(&self) -> bool {
        self.house != self.saved
    }

    /// Why it cannot be kept yet.
    pub fn unfinished(&self) -> Option<String> {
        self.unfinished.clone().or_else(|| self.ready.map(|_| "les meubles se mettent en place, quelques secondes".into()))
    }

    /// The house with this for the storey one is on.
    fn with(&self, floor: Plan) -> Plan {
        let mut house = self.house.clone();
        house.put(self.at, floor);
        house
    }

    /// Whether the storey one is on can be kept so; the house it makes. What came untidy from
    /// elsewhere is not held to more than it was.
    fn allowed(&self, new: &Plan) -> Result<Plan, String> {
        let house = self.with(new.clone());
        house.check()?;
        if graph::neat(&self.plan).is_ok() {
            graph::neat(new)?;
        }
        if stairs::fit(&self.house).is_ok() {
            stairs::fit(&house)?;
        }
        if hollows::fit(&self.house, &self.sizes).is_ok() {
            hollows::fit(&house, &self.sizes)?;
        }
        Ok(house)
    }

    /// Shows what would be; nothing when it is what there is.
    fn sketch(&mut self, floor: Plan, house: Plan) {
        self.draft = (house != self.house).then_some(Draft { floor, house });
    }

    /// A step: `new` is the storey one is on from now on.
    fn keep(&mut self, new: Plan) {
        let house = self.with(new);
        self.keep_house(house, self.at, self.at);
    }

    /// A step that changes the storey `at`, and takes one to the storey `to`.
    fn keep_house(&mut self, house: Plan, at: usize, to: usize) {
        self.draft = None;
        if house == self.house {
            return;
        }
        if self.undo.len() == STEPS {
            self.undo.pop_front();
        }
        let was = std::mem::replace(&mut self.house, house);
        self.undo.push_back(Step { house: was, at });
        self.redo.clear();
        self.arrive_on(to);
        self.changed();
    }

    /// The storey one is on from now on; where another begins, nothing stays selected.
    fn arrive_on(&mut self, to: usize) {
        let to = to.min(self.house.storeys() - 1);
        if to != self.at {
            (self.at, self.chosen) = (to, None);
        }
    }

    /// Takes the storey one is on out of the house, with all that is known of it.
    fn load(&mut self) {
        self.at = self.at.min(self.house.storeys() - 1);
        self.plan = self.house.storey(self.at).unwrap_or_default();
        self.closed = closed(&self.plan.walls);
        self.closed.truncate(self.plan.rooms.len());
        (self.hover, self.ghost, self.corner, self.mark) = (None, None, None, None);
        (self.knob, self.tried) = (None, None);
        // The pointer is over another floor until it is looked at again.
        if self.camera.lift(self.base() + self.plane()) {
            self.last.ray = None;
        }
        self.judge();
    }

    fn judge(&mut self) {
        let house = &self.house;
        let walls = |n: usize| if n == 0 { &house.walls } else { &house.above[n - 1].walls };
        let all: Vec<Vec<Closed>> = (0..house.storeys()).map(|n| if n == self.at { self.closed.clone() } else { closed(walls(n)) }).collect();
        self.elsewhere = all.iter().enumerate().filter(|(n, _)| *n != self.at).flat_map(|(_, c)| c).map(|c| c.area).sum();
        self.no_storey = Self::no_storey(house);
        self.unfinished = if let Err(why) = house.check() {
            Some(why)
        } else if let Some(n) = all.iter().position(Vec::is_empty) {
            Some(if n == 0 { "aucune pièce n'est fermée".into() } else { format!("aucune pièce n'est fermée à l'étage {n}") })
        } else {
            (!all[0].iter().any(|c| c.has(p(house.entry)))).then(|| "l'arrivée est hors des pièces : déplace-la".into())
        };
    }

    fn changed(&mut self) {
        self.rev = self.rev.wrapping_add(1);
        self.load();
        let (p, rooms) = (&self.plan, self.closed.len());
        self.chosen = self.chosen.filter(|t| match *t {
            Thing::Wall { wall, .. } => wall < p.walls.len(),
            Thing::Room(i) => i < rooms,
            Thing::Opening(i) => i < p.openings.len(),
            Thing::Item(i) => i < p.items.len(),
            Thing::Light(i) => i < p.lights.len(),
            Thing::Entry => true,
            Thing::Stair(i) => i < p.stairs.len(),
            Thing::Stash(i) => i < p.stashes.len(),
            Thing::Hollow { layer, index } => index < p.hollows(layer).len(),
        });
        self.lower();
    }

    /// Lets go of what is held, as if it had not been taken.
    fn drop_hold(&mut self) {
        self.hold = Hold::No;
        (self.draft, self.ghost, self.measure, self.start) = (None, None, None, None);
        (self.corner, self.mark, self.knob, self.tried) = (None, None, None, None);
        self.chain.clear();
    }

    fn back(&mut self, redo: bool) {
        let mut chain = std::mem::take(&mut self.chain);
        self.drop_hold();
        self.refused = None;
        if !redo && chain.len() == 1 {
            // Of the walls being drawn there was only the first corner.
            return;
        }
        let to = if redo { self.redo.pop() } else { self.undo.pop_back() };
        let Some(Step { house, at }) = to else { return };
        let was = Step { house: std::mem::replace(&mut self.house, house), at };
        if redo { self.undo.push_back(was) } else { self.redo.push(was) }
        // Places in lists may be others' now.
        self.chosen = None;
        self.arrive_on(at);
        self.changed();
        if !redo && self.at == at {
            // The last wall drawn is gone: the next goes from the corner before.
            chain.pop();
            self.chain = chain;
        }
    }

    fn scene(&self) -> Scene<'_> {
        Scene { plan: &self.plan, closed: &self.closed, sizes: &self.sizes, down: &self.down, ground: self.at == 0, under: self.under }
    }

    /// The camera, as from the floor one is on.
    fn eye(&self) -> [f64; 3] {
        let [x, y, z] = self.camera.eye();
        [x, y, z - self.base()]
    }

    /// Which walls are down, from where the camera is.
    fn lower(&mut self) {
        self.down = match self.walls {
            Walls::Up => vec![false; self.plan.walls.len()],
            Walls::Down => vec![true; self.plan.walls.len()],
            Walls::Cut => {
                let [x, y, z] = self.eye();
                let z = if self.under { f64::from(self.plan.height) - z } else { z };
                pick::hiding(&self.plan, &self.closed, [x, y, z])
            }
        };
    }

    fn centre(&mut self) {
        let ends = || self.plan.walls.iter().flat_map(|w| [w.a, w.b]);
        let side = |i: usize| (ends().map(|e| e[i]).min().unwrap_or(0) as f64, ends().map(|e| e[i]).max().unwrap_or(0) as f64);
        let ((x0, x1), (y0, y1)) = (side(0), side(1));
        self.camera.show([(x0 + x1) * 0.5, (y0 + y1) * 0.5], (x1 - x0).max(y1 - y0));
    }

    /// Goes on by so much time, with those keys held.
    pub fn step(&mut self, seconds: f32, held: &[u8], mods: Mods) {
        let has = |keys: &[u8]| f32::from(u8::from(!mods.ctrl && held.iter().any(|k| keys.contains(k))));
        let right = has(&[vk::RIGHT, b'D']) - has(&[vk::LEFT, b'Q', b'A']);
        let ahead = has(&[vk::UP, b'Z', b'W']) - has(&[vk::DOWN, b'S']);
        if right != 0.0 || ahead != 0.0 {
            let fast = if mods.shift { FAST } else { 1.0 };
            self.camera.walk(right * fast, ahead * fast, seconds);
        }
        self.camera.step(seconds);
        self.lay(seconds);
        self.lower();
    }

    /// A key just pressed; whether it did something. Escape that lets go of nothing says `false`:
    /// the player wants out.
    pub fn key(&mut self, key: u8, mods: Mods) -> bool {
        let by = if mods.alt { 15 } else if self.turns_stairs() { 90 } else if self.turns_finish() { 45 } else { 15 };
        let by = if mods.shift { -by } else { by };
        match key {
            vk::ESCAPE => return self.cancel(),
            b'Z' if mods.ctrl && mods.shift => self.back(true),
            b'Z' if mods.ctrl => self.back(false),
            b'Y' if mods.ctrl => self.back(true),
            b'D' if mods.ctrl => self.command(Do::Duplicate),
            _ if mods.ctrl => return false,
            vk::DELETE | vk::BACK => self.command(Do::Delete),
            b'R' => self.command(Do::Turn { by }),
            b'H' => self.take(Tool::Select),
            b'B' => self.take(Tool::Wall),
            b'N' => self.take(Tool::Room { is: Use::Other }),
            b'P' => self.take(Tool::Paint { on: self.pot.0, finish: self.pot.1, turn: self.pot.2 }),
            b'L' => self.command(Do::Lit { on: !self.lit }),
            b'K' => self.take(Tool::Remove),
            b'X' => self.take(Tool::Cut),
            b'E' => self.take(Tool::Pick),
            b'G' => self.grid = [50, 25, 10, 0][(1 + [50, 25, 10].iter().position(|g| *g == self.grid).unwrap_or(3)) % 4],
            b'T' => self.command(Do::Top { on: !self.camera.is_top() }),
            b'C' => self.command(Do::Centre),
            vk::HOME => self.command(Do::Walls { walls: if self.walls == Walls::Down { Walls::Cut } else { Walls::Up } }),
            vk::END => self.command(Do::Walls { walls: if self.walls == Walls::Up { Walls::Cut } else { Walls::Down } }),
            vk::PAGE_UP | vk::PAGE_DOWN => {
                let up = key == vk::PAGE_UP;
                if !self.climb(up) {
                    self.raise(if mods.alt { 1 } else { 10 } * if up { 1 } else { -1 });
                }
            }
            _ => return false,
        }
        true
    }

    /// What the page asks.
    pub fn command(&mut self, what: Do) {
        if !matches!(what, Do::Set { .. }) {
            self.refused = None;
        }
        match what {
            Do::Tool { tool } => self.take(tool),
            Do::Undo => self.back(false),
            Do::Redo => self.back(true),
            Do::Delete => {
                if let Some(corner) = self.corner {
                    self.join(corner);
                } else if let (Some(Thing::Hollow { layer, index }), Some(knob)) = (self.chosen, self.knob) {
                    self.without_knob(layer, index, knob);
                } else if let Some(t) = self.chosen {
                    self.take_away(t);
                }
            }
            Do::Duplicate => self.duplicate(),
            Do::Turn { by } => self.turn_by(by),
            Do::Set { set, live } => {
                let slid = self.draft.take();
                let knob = self.knob;
                self.drop_hold();
                self.knob = knob;
                self.refused = None;
                let new = match (self.chosen, set) {
                    (Some(Thing::Item(i)), Set::Turn { to }) => Ok(self.turned(i, to, !live)),
                    (Some(Thing::Stair(i)), set) => self.stair_as(i, set),
                    (Some(Thing::Hollow { layer, index }), set) if !matches!(set, Set::Height { .. }) => self.hollow_as(layer, index, set),
                    _ => change::set(&self.plan, &self.closed, &self.sizes, self.chosen, set).map_err(String::from),
                };
                match new.and_then(|n| self.allowed(&n).map(|h| (n, h))) {
                    Ok((n, h)) if live => self.sketch(n, h),
                    Ok((n, _)) => self.keep(n),
                    Err(why) => {
                        self.refused = Some(why);
                        // A slide let go too far stays at the last place it could be.
                        match slid {
                            Some(d) if live => self.draft = Some(d),
                            Some(d) => self.keep(d.floor),
                            None => {}
                        }
                    }
                }
                self.knob = knob.filter(|_| matches!(self.chosen, Some(Thing::Hollow { .. })));
            }
            Do::Grid { step } => self.grid = if [50, 25, 10].contains(&step) { step } else { 0 },
            Do::Walls { walls } => {
                self.walls = walls;
                self.lower();
            }
            Do::Under { on } => {
                if self.tool_looks(self.tool).is_some_and(|under| under != on) {
                    self.take(Tool::Select);
                }
                self.look_under(on);
            }
            Do::Top { on } => {
                self.look_under(false);
                self.camera.from_top(on);
                if on {
                    self.centre();
                }
            }
            Do::Lit { on } => self.lit = on,
            Do::Room { room } => {
                if let Some(c) = self.closed.get(room) {
                    let side = |i: usize| {
                        let all = || c.outline.iter().map(|q| f64::from(q[i]));
                        (all().fold(f64::MAX, f64::min), all().fold(f64::MIN, f64::max))
                    };
                    let ((x0, x1), (y0, y1)) = (side(0), side(1));
                    self.take(Tool::Select);
                    self.chosen = Some(Thing::Room(room));
                    self.camera.show([(x0 + x1) * 0.5, (y0 + y1) * 0.5], (x1 - x0).max(y1 - y0).max(400.0));
                }
            }
            Do::Centre => self.centre(),
            Do::Storey { to } => self.go(to),
            Do::StoreyAdd => self.add_storey(),
            Do::Up { ladder, mezzanine } => self.add_with(ladder, mezzanine),
            Do::StoreyRemove => self.remove_storey(),
        }
    }

    fn take(&mut self, tool: Tool) {
        self.drop_hold();
        self.refused = None;
        let same = match (self.tool, tool) {
            (Tool::Item { model: a }, Tool::Item { model: b }) => a == b,
            (Tool::Stair { .. }, Tool::Stair { .. }) => true,
            _ => false,
        };
        let ladder = |t: Tool| matches!(t, Tool::Stair { ladder: true, .. });
        if !same {
            (self.turn, self.by_hand, self.lift) = (0, false, 0);
        }
        if !same || ladder(self.tool) != ladder(tool) {
            self.steps = if ladder(tool) { stairs::WOOD } else { graph::BARE_FLOOR };
        }
        if let Some(under) = self.tool_looks(tool) {
            self.look_under(under);
        }
        self.tool = match tool {
            // What the page says is not trusted further than what a plan can hold.
            Tool::Light { colour, power, reach } => Tool::Light { colour, power: power.clamp(1, 100), reach: reach.clamp(50, 3_000) },
            Tool::Opening { hole, style, wide, high, sill, leaf, frame } => {
                let high = high.clamp(40, *HEIGHTS.end());
                let known = |f: Option<u8>| f.filter(|f| *f < crate::plan::FINISHES);
                Tool::Opening { hole, style, wide: wide.clamp(40, 600), high, sill: sill.clamp(0, 500), leaf: known(leaf), frame: known(frame) }
            }
            Tool::Paint { on, finish, turn } => {
                self.pot = (on, finish.min(crate::plan::FINISHES - 1), whole_turn(turn));
                Tool::Paint { on, finish: self.pot.1, turn: self.pot.2 }
            }
            Tool::Stair { flight, wide, ladder } => Tool::Stair { flight, wide: wide.clamp(*FLIGHTS.start(), *FLIGHTS.end()), ladder },
            Tool::Hollow { layer: Layer::Void, .. } if self.at == 0 => {
                self.refused = Some("une mezzanine se fait à l'étage : ajoute un étage, puis trace le vide".into());
                Tool::Select
            }
            Tool::Hollow { layer, cut, up, finish, turn } => Tool::Hollow { layer, cut, up, finish: finish.filter(|f| *f < crate::plan::FINISHES), turn: whole_turn(turn) },
            Tool::Entry if self.at > 0 => {
                self.refused = Some("on arrive toujours au rez-de-chaussée".into());
                Tool::Select
            }
            other => other,
        };
        if self.tool != Tool::Select {
            self.chosen = None;
        }
        self.hover = None;
    }

    fn cancel(&mut self) -> bool {
        self.refused = None;
        if self.hold != Hold::No || !self.chain.is_empty() || self.corner.is_some() || self.knob.is_some() {
            self.drop_hold();
        } else if self.tool != Tool::Select {
            self.take(Tool::Select);
        } else if self.chosen.is_some() {
            self.chosen = None;
        } else {
            return false;
        }
        true
    }

    fn take_away(&mut self, what: Thing) {
        self.drop_hold();
        let new = change::take_away(&self.plan, &self.closed, what).map(|n| self.rehung(n)).map_err(String::from);
        // The storey above is reached by them.
        let last = new.as_ref().is_ok_and(|n| n.stairs.is_empty()) && !self.plan.stairs.is_empty() && self.at + 1 < self.house.storeys();
        let new = if last { Err("l'étage du dessus a besoin de cet escalier".into()) } else { new };
        match new.and_then(|n| self.allowed(&n).map(|_| n)) {
            Ok(n) => {
                self.chosen = None;
                self.keep(n);
            }
            Err(why) => self.refused = Some(why),
        }
    }

    /// Another one like it, in hand.
    fn duplicate(&mut self) {
        let p = &self.plan;
        match self.chosen {
            Some(Thing::Item(i)) => {
                let (item, low, turn) = (p.items[i], self.sizes.body(&p.items[i]).bottom(), self.own_turn(&p.items[i]));
                self.take(Tool::Item { model: item.model });
                (self.turn, self.by_hand) = (turn, true);
                let floor = crate::catalogue::find(item.model).is_none_or(|o| o.place == crate::catalogue::Place::Floor);
                self.lift = if floor { low.round() as i32 } else { 0 };
            }
            Some(Thing::Opening(i)) => {
                let o = p.openings[i];
                self.take(Tool::Opening { hole: o.kind, style: o.style, wide: o.wide, high: o.high, sill: o.sill, leaf: o.leaf, frame: o.frame });
                (self.swing, self.shut) = (o.swing, o.shut);
            }
            Some(Thing::Light(i)) => {
                let l = p.lights[i];
                self.take(Tool::Light { colour: l.colour, power: l.power, reach: l.reach });
            }
            Some(Thing::Stair(i)) => {
                let s = p.stairs[i];
                self.take(Tool::Stair { flight: s.flight, wide: s.wide, ladder: s.ladder });
                (self.turn, self.steps) = (s.turn, s.finish);
            }
            Some(Thing::Stash(_)) => self.take(Tool::Stash),
            Some(Thing::Hollow { layer, index }) => self.copy_hollow(layer, index),
            _ => self.refused = Some("choisis un meuble, une ouverture, une lumière ou un escalier".into()),
        }
    }
}
