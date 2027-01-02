//! An interior in the world: its walls ([`super::shapes`]), the game's own objects in it, and its
//! lights. A changed plan is built beside the old one, which goes once the new one stands: there
//! is always a floor. What did not change is not made again.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use seventh_house::Plan;
use seventh_house::edit::Size;
use seventh_house::finish::Picture;
use seventh_house::made;
use seventh_house::plan::{Item, Light};
use seventh_house::shape::{self, Skin};

use super::shapes::{Blocks, CELLS, TEMPLATE, Title, Works};
use super::storeys::{Look, Storeys};
use crate::engine::PedTask;
use crate::natives::{Entity, Game};

/// Walls that follow the pointer.
#[path = "live.rs"]
mod live;
pub(crate) use live::down_in;
/// What of ours moves by itself.
#[path = "movers.rs"]
mod movers;
/// Doors that move.
#[path = "hung.rs"]
mod hung;
use hung::Hung;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Empty,
    Building { done: usize, of: usize },
    Ready,
    /// Why, in a few words for the log. What stood before still does.
    Failed(String),
}

/// How a plan is seen: all of it, unless an editor looks from above.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// The storey one is on, 0 the ground's: those under it are grey, those over it not there.
    /// None: the whole home. Going from one to another is seen.
    pub storey: Option<usize>,
    /// One for each wall of that storey, the ground's when there is none: only its foot is drawn.
    /// Empty: none.
    pub down: Vec<bool>,
    /// No ceilings, and one does not bump into the objects.
    pub open: bool,
    /// That storey's ceiling, from under its floor: nothing below is there, nor what stands.
    pub under: bool,
    /// The place in that storey's items of the one that is not shown.
    pub hidden: Option<usize>,
    /// One of ours that is open: its storey, and its place among the items there. What opens of it
    /// is not drawn.
    pub ajar: Option<(usize, usize)>,
    /// Instead of the plan's walls, the set its objects are photographed in, so many centimetres
    /// deep ([`crate::homes::studio`]).
    pub studio: Option<u16>,
    /// Instead of them, the white room the vehicles are photographed in
    /// ([`crate::homes::studio::room`]).
    pub hall: bool,
    /// The doors inside are on their hinges ([`Scene::swing`]), not drawn open in the walls.
    pub hung: bool,
}

#[derive(Clone, PartialEq)]
struct Show {
    plan: Plan,
    at: [f32; 3],
    view: View,
}

impl Show {
    /// The other has the same floors and walls; its objects, lights and entry may differ.
    fn same_plan(&self, o: &Show) -> bool {
        self.at.map(f32::to_bits) == o.at.map(f32::to_bits) && same_walls(&self.plan, &o.plan)
    }

    fn same_shape(&self, o: &Show) -> bool {
        let of = |s: &Show| (s.view.open, s.view.under, s.view.storey, s.view.studio, s.view.hall, s.view.hung);
        self.same_plan(o) && of(self) == of(o) && self.view.down == o.view.down && self.ours().eq(o.ours())
    }

    /// The furniture of ours that is drawn among the walls, each with its storey.
    fn ours(&self) -> impl Iterator<Item = (usize, Item)> {
        let on = self.view.storey.unwrap_or(0);
        floors(&self.plan).flat_map(move |(n, _, items, _)| items.iter().enumerate().filter_map(move |(i, item)| {
            let gone = !made::is_ours(item.model) || n == on && self.view.hidden == Some(i);
            let open = self.view.ajar == Some((n, i));
            (!gone).then(|| (n, Item { model: if open { made::open(item.model) } else { item.model }, ..*item }))
        }))
    }

    /// The plan with that furniture alone.
    fn drawn(&self) -> Plan {
        let mut plan = self.plan.clone();
        plan.items.clear();
        plan.above.iter_mut().for_each(|s| s.items.clear());
        for (n, item) in self.ours() {
            match n.checked_sub(1) {
                None => plan.items.push(item),
                Some(n) => plan.above[n].items.push(item),
            }
        }
        plan
    }
}

fn same_walls(p: &Plan, q: &Plan) -> bool {
    (p.height, &p.walls, &p.openings, &p.rooms, &p.stairs, &p.ceilings, &p.zones) == (q.height, &q.walls, &q.openings, &q.rooms, &q.stairs, &q.ceilings, &q.zones)
        && p.above.len() == q.above.len()
        && p.above.iter().zip(&q.above).all(|(p, q)| {
            (p.height, &p.walls, &p.openings, &p.rooms, &p.stairs) == (q.height, &q.walls, &q.openings, &q.rooms, &q.stairs)
                && (&p.ceilings, &p.voids, &p.zones) == (&q.ceilings, &q.voids, &q.zones)
        })
}

/// Each storey's own objects and lights, with its place and how high its floor is.
fn floors(p: &Plan) -> impl Iterator<Item = (usize, i32, &[Item], &[Light])> {
    let above = p.above.iter().map(|s| (&s.items[..], &s.lights[..]));
    std::iter::once((&p.items[..], &p.lights[..])).chain(above).enumerate().map(|(n, (i, l))| (n, p.base(n), i, l))
}

/// A model or an object that does not come.
const LATE_MS: u64 = 20_000;
const TRIES: u32 = 3;
/// The same failure so many times in a row is not a matter of time.
const SAME: u32 = 3;
/// Keys made in one frame: each reads and checks the title's tables.
const KEYS_A_FRAME: usize = 3;
const ITEMS_AT_ONCE: usize = 4;
/// Of those photographed, whose models are loaded already.
const PHOTOGRAPHED_AT_ONCE: usize = 12;
const LOOK_EVERY_MS: u64 = 500;
/// Parts out of use that stay in the world unseen: a camera that turns, a step back in the editor,
/// ask for them again soon.
const SPARED: usize = 24;
/// Models the doors that move may have: all the ready-made interiors need two.
const DOOR_MODELS: usize = 24;
/// The game's own bounds for a light, and how many are drawn.
const LIGHT_REACH: (f32, f32) = (0.5, 50.0);
const LIGHT_MOST: f32 = 20.0;
const LIGHTS: usize = 32;
/// What is lower does not hang from a ceiling.
const CEILING_CM: i32 = 120;
/// An editor's own, a little over the walls, for these to have as much of it as the floor. Seen on
/// 2026-12-28 with 5 at 1.5 m over them: white plaster came as 45 of 255. This gives a wall about
/// ten times more. The plan's lamps are to be judged without ([`Scene::work_light`]).
const EVEN_CM: (i32, i32, i32) = (700, 3, 80);
const EVEN: (f32, f32) = (14.0, LIGHT_MOST);
const EVEN_EACH: usize = 4;
const EVEN_MOST: usize = 27;

struct Built {
    parts: Result<Vec<Arc<Blocks>>, String>,
    /// The storey each part goes with.
    storeys: Vec<usize>,
    pictures: Vec<(Skin, Picture)>,
    /// So many of the parts are the walls'; the others are the models of these leaves, and so many
    /// doors are drawn open.
    walls: usize,
    leaves: (Vec<shape::doors::Leaf>, usize),
    ms: f32,
}

/// A plan being shown, or shown.
struct Target {
    show: Show,
    parts: Vec<Arc<Blocks>>,
    storeys: Vec<usize>,
    /// How many of the parts are the walls': the others are models of doors, only seen by their own
    /// objects.
    walls: usize,
    since: Instant,
    /// Every wall of it stands.
    whole: bool,
    /// Only the view or the objects are others: nothing for the log.
    quiet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// The title does not know its key.
    New,
    Out,
    Loading,
    Making(u32),
    Standing(Entity),
    /// What is left of it to take away, and whether its model was found out once.
    Leaving { ticket: Option<u32>, entity: Option<Entity>, out: bool },
}

/// One key of ours and the part it holds.
struct Cell {
    phase: Phase,
    /// Its physics, once made, stays with a key: one that had boxes never holds a part without.
    solid: bool,
    mark: u64,
    /// What it draws ([`super::shapes::drawn_as`]); 0: not known.
    geo: u64,
    /// One of [`live`]'s: its corners change.
    live: bool,
    /// The model of a door ([`hung`]): its own object is never seen nor solid.
    hinge: bool,
    at: [f32; 3],
    since: u64,
    looked: u64,
    tries: u32,
    /// Its object is seen; when a plan last had it.
    seen: bool,
    used: u64,
    /// The storey it goes with; it is on its way out with it; where it was last put.
    storey: usize,
    leaving: bool,
    look: Look,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Coming {
    Waiting,
    Loading(u64),
    Making(u32),
    Standing(Entity),
    /// The game does not have it: left out.
    Bad,
}

struct Prop {
    /// Its height is from the ground's floor, whichever storey it is on.
    item: Item,
    storey: usize,
    coming: Coming,
    hidden: bool,
    solid: bool,
    /// What its object was last told.
    look: Look,
    seen: bool,
}

impl Prop {
    /// Its object in its place; [`Scene::pose`] has the rest.
    fn put(&mut self, at: [f32; 3], g: &mut dyn Game) {
        if let Coming::Standing(e) = self.coming {
            g.place_object(e, place(&self.item, at), self.item.turn as f32, self.solid);
            (self.look.lift, self.seen) = (0.0, true);
            if self.hidden {
                g.show_object(e, false);
                self.seen = false;
            }
        }
    }
}

/// What stands, raised over its place and faded as its storey is.
fn pose(g: &mut dyn Game, e: Entity, at: [f32; 3], turn: f32, solid: bool, is: &mut Look, want: Look) {
    if is.lift != want.lift {
        if want.lift == 0.0 {
            g.place_object(e, at, turn, solid);
        } else {
            g.move_object(e, [at[0], at[1], at[2] + want.lift]);
        }
    }
    if is.alpha != want.alpha {
        g.fade_object(e, want.alpha);
    }
    *is = want;
}

struct Ghost {
    model: u64,
    at: [f32; 3],
    turn: f32,
    coming: Coming,
    shown: ([f32; 3], f32),
}

pub struct Scene {
    works: Box<dyn Works + Send>,
    want: Option<Show>,
    job: Option<(Show, Instant, Receiver<Built>)>,
    target: Option<Target>,
    /// The last plan that stood whole, and its parts: they stay until the next one does.
    lit: Option<Show>,
    whole: HashSet<u64>,
    storeys: Storeys,
    cells: Vec<Cell>,
    props: Vec<Prop>,
    ghost: Option<Ghost>,
    ghost_light: Option<Light>,
    /// The editor is without its own light.
    dim: bool,
    /// Objects on their way out: some are still being made.
    doomed: Vec<(Option<u32>, Option<Entity>)>,
    skins: HashSet<Skin>,
    failed: Option<String>,
    /// The last failure, what was asked for then, and how many times it came in a row.
    fault: Option<(String, Show, u32)>,
    /// What is being made, or was last.
    asked: Option<Show>,
    template_since: Option<u64>,
    short_since: Option<u64>,
    /// No key is left: those kept unseen go too.
    crowded: bool,
    shown: u32,
    /// Since the plan coming was asked for: when its last model was loaded.
    loaded: Option<Instant>,
    /// The last plan asked for by [`Scene::show_as`]; and whether what is shown or comes is a draft
    /// made the long way instead.
    real: Option<Show>,
    chained: bool,
    live: live::Live,
    movers: Vec<movers::Mover>,
    /// The doors of the plan that stands, those of the one on its way, and what was moved.
    hung: Hung,
    coming: Option<Hung>,
    moved: BTreeMap<u16, bool>,
    /// The walls stand, not the doors, since then; and how often they never did.
    hung_since: Option<u64>,
    unhung: u32,
    no_hinges: bool,
}

impl Default for Scene {
    fn default() -> Self {
        Scene::new()
    }
}

impl Scene {
    pub fn new() -> Scene {
        let mut s = Scene::with(Box::<Title>::default());
        if std::env::var("LARP_HOME_LIVE").is_ok_and(|v| v.trim() == "0") {
            s.live.stop("LARP_HOME_LIVE=0");
        }
        if std::env::var("LARP_HOME_DOORS").is_ok_and(|v| v.trim() == "0") {
            (s.unhung, s.no_hinges) = (hung::FAILS, true);
        }
        s
    }

    fn with(works: Box<dyn Works + Send>) -> Scene {
        Scene {
            works,
            want: None,
            job: None,
            target: None,
            lit: None,
            whole: HashSet::new(),
            storeys: Storeys::default(),
            cells: Vec::new(),
            props: Vec::new(),
            ghost: None,
            ghost_light: None,
            dim: false,
            doomed: Vec::new(),
            skins: HashSet::new(),
            failed: None,
            fault: None,
            asked: None,
            template_since: None,
            short_since: None,
            crowded: false,
            shown: 0,
            loaded: None,
            real: None,
            chained: false,
            live: live::Live::default(),
            movers: Vec::new(),
            hung: Hung::default(),
            coming: None,
            moved: BTreeMap::new(),
            hung_since: None,
            unhung: 0,
            no_hinges: false,
        }
    }

    /// Whether this game can show our shapes; the first call checks it and puts the hooks in.
    pub fn supported(&mut self) -> Result<(), String> {
        self.works.supported()
    }

    /// Shows a plan with its middle there, in place of the one before.
    pub fn show(&mut self, plan: &Plan, at: [f32; 3]) {
        self.show_as(plan, at, &View::default());
    }

    /// The same, seen as an editor does. Only what differs from before is made: another object in
    /// hand or moved, or another light, touches no wall. After a failure it tries again, but for
    /// one that came [`SAME`] times: only `clear` makes it try that again.
    pub fn show_as(&mut self, plan: &Plan, at: [f32; 3], view: &View) {
        let mut view = view.clone();
        view.storey = view.storey.map(|n| n.min(plan.storeys() - 1));
        view.hung &= !self.no_hinges;
        let walls = match view.storey {
            None | Some(0) => plan.walls.len(),
            Some(n) => plan.above[n - 1].walls.len(),
        };
        if view.down.len() != walls || !view.down.contains(&true) {
            view.down.clear();
        }
        let show = Show { plan: plan.clone(), at, view };
        self.real = Some(show.clone());
        self.unchain(&show);
        let last = self.want.as_ref().or(self.job.as_ref().map(|j| &j.0)).or(self.target.as_ref().map(|t| &t.show));
        if last == Some(&show) && self.failed.is_none() {
            return;
        }
        // Asked for again each frame, it would fail for ever: the same plan, or any while none
        // ever stood.
        let given_up = |(_, was, n): &(String, Show, u32)| *n >= SAME && (*was == show || self.whole.is_empty());
        if self.failed.is_some() && self.fault.as_ref().is_some_and(given_up) {
            return;
        }
        self.failed = None;
        self.want = Some(show);
    }

    /// Takes everything away, over the next frames: `tick` must go on. Also when the world goes,
    /// with the game's own objects or not.
    pub fn clear(&mut self) {
        (self.want, self.job, self.target, self.failed, self.fault) = (None, None, None, None, None);
        self.whole.clear();
        self.cells.iter_mut().for_each(|c| c.leaving = false);
        (self.lit, self.ghost_light) = (None, None);
        (self.real, self.chained) = (None, false);
        self.live.clear();
        self.movers.clear();
        self.no_hinges = self.unhung >= hung::FAILS;
        (self.moved, self.hung_since) = (BTreeMap::new(), None);
        for h in std::iter::once(std::mem::take(&mut self.hung)).chain(self.coming.take()) {
            self.drop_hung(h);
        }
        for p in std::mem::take(&mut self.props) {
            self.doom(p.coming);
        }
        if let Some(g) = self.ghost.take() {
            self.doom(g.coming);
        }
    }

    #[cfg(test)]
    pub(crate) fn ajar(&self) -> Option<(usize, usize)> {
        self.real.as_ref().and_then(|s| s.view.ajar)
    }

    /// Some plan stands whole, be it not the last one asked for yet: there is a floor.
    pub fn stands(&self) -> bool {
        !self.whole.is_empty()
    }

    /// The walls of the last plan asked for stand.
    pub fn stands_as_asked(&self) -> bool {
        self.want.is_none() && self.job.is_none() && self.target.as_ref().is_some_and(|t| t.whole)
    }

    /// The walls kept unseen for later go too.
    pub fn spare_none(&mut self) {
        self.crowded = true;
    }

    /// Whether an object of the last plan asked for stands, or was left out; `None`: on its way.
    pub fn came(&self, model: u64) -> Option<bool> {
        let settled = self.want.is_none() && self.job.is_none();
        match self.props.iter().find(|p| settled && p.item.model == model)?.coming {
            Coming::Standing(_) => Some(true),
            Coming::Bad => Some(false),
            _ => None,
        }
    }

    /// For the last plan asked for. A view that changes says `Building` again for some frames.
    pub fn state(&self) -> State {
        if let Some(why) = &self.failed {
            return State::Failed(why.clone());
        }
        let settled = |c: &Coming| matches!(c, Coming::Standing(_) | Coming::Bad);
        let coming = self.want.is_some() || self.job.is_some();
        let Some(t) = &self.target else {
            return if coming { State::Building { done: 0, of: 1 } } else { State::Empty };
        };
        let stands = |mark: u64| self.cells.iter().any(|c| c.mark == mark && matches!(c.phase, Phase::Standing(_)));
        let done = t.parts.iter().filter(|p| stands(at_mark(p.mark, t.show.at))).count() + self.props.iter().filter(|p| settled(&p.coming)).count();
        let of = t.parts.len() + self.props.len();
        if coming || done < of || !t.whole { State::Building { done, of: of.max(done + 1) } } else { State::Ready }
    }

    /// The object that follows the pointer: seen, not solid. Model 0: none.
    pub fn ghost(&mut self, model: u64, at: [f32; 3], turn: f32) {
        let model = match made::mesh(model) {
            Some(mesh) => {
                self.mover(movers::HAND, model, || mesh.clone(), at, turn);
                0
            }
            None => {
                self.still(movers::HAND);
                model
            }
        };
        match &mut self.ghost {
            Some(g) if g.model == model => (g.at, g.turn) = (at, turn),
            _ => {
                if let Some(old) = self.ghost.take() {
                    self.doom(old.coming);
                }
                if model != 0 {
                    self.ghost = Some(Ghost { model, at, turn, coming: Coming::Waiting, shown: (at, turn) });
                }
            }
        }
    }

    /// A lamp in hand, from the floor of the storey one is on as those of the plan are.
    pub fn ghost_light(&mut self, light: Option<Light>) {
        self.ghost_light = light;
    }

    /// The editor's own light over the walls, for as long as it is one that looks.
    pub fn work_light(&mut self, on: bool) {
        self.dim = !on;
    }

    /// The lowest and highest corner of an object, from its own origin.
    pub fn item_size(&self, g: &mut dyn Game, model: u64) -> Option<([f32; 3], [f32; 3])> {
        if made::is_ours(model) {
            let s = Size::guess_of(model);
            return Some([s.min, s.max].map(|p| p.map(|v| v as f32 * 0.01)).into());
        }
        g.model_size(model)
    }

    pub fn model_exists(&self, g: &mut dyn Game, model: u64) -> bool {
        made::mesh(model).is_some() || g.model_valid(model)
    }

    /// Once a frame on a script thread, for as long as anything was ever shown.
    pub fn tick(&mut self, now: u64, g: &mut dyn Game) {
        self.begin(g);
        self.land(g);
        self.take_away(g);
        self.ghost_step(now, g);
        if self.cells.is_empty() && self.target.is_none() {
            return;
        }
        self.works.frame(now);
        let mut on_door = false;
        if let Err(why) = self.walls(now, g, &mut on_door) {
            if on_door { self.unhang(&why) } else { self.fail(why) }
        }
        self.hung_step(now, g);
        self.live_step(now, g);
        self.movers_step(now, g);
        self.items(now, g);
        self.pose(now, g);
        self.leave(now, g);
        self.lights(g);
    }

    fn fail(&mut self, why: String) {
        let again = self.fault.as_ref().filter(|(was, ..)| gist(was) == gist(&why)).map_or(0, |f| f.2);
        if again == 0 {
            tracing::warn!("online: home: not shown: {why}");
        } else if again + 1 == SAME {
            tracing::warn!("online: home: not shown {SAME} times for the same reason: given up");
        }
        self.fault = self.asked.clone().map(|show| (why.clone(), show, again + 1));
        self.failed = Some(why);
        // What stood whole before stays; the rest of the new one goes with the target.
        self.target = None;
        if let Some(h) = self.coming.take() {
            self.drop_hung(h);
        }
    }

    fn doom(&mut self, c: Coming) {
        match c {
            Coming::Making(t) => self.doomed.push((Some(t), None)),
            Coming::Standing(e) => self.doomed.push((None, Some(e))),
            _ => {}
        }
    }

    fn take_away(&mut self, g: &mut dyn Game) {
        self.doomed.retain_mut(|(ticket, entity)| gone(g, ticket, entity).is_some_and(|gone| !gone));
    }

    /// The next plan goes to a thread of its own once the one before stands: drawing it takes
    /// longer than a frame has.
    fn begin(&mut self, g: &mut dyn Game) {
        if self.job.is_some() || self.target.as_ref().is_some_and(|t| !t.whole) || self.failed.is_some() {
            return;
        }
        let Some(show) = self.want.take() else { return };
        self.asked = Some(show.clone());
        if let Err(why) = self.works.supported() {
            return self.fail(why);
        }
        if let Some(parts) = self.target.as_ref().filter(|t| t.show.same_shape(&show)).map(|t| (t.parts.clone(), t.storeys.clone(), t.walls)) {
            return self.aim(show, parts, Instant::now(), g);
        }
        let (tx, rx) = channel();
        let (theirs, skins) = (show.clone(), self.skins.clone());
        let started = std::thread::Builder::new().name("home-shapes".into()).spawn(move || {
            let _ = tx.send(draw(&theirs, &skins));
        });
        match started {
            Ok(_) => self.job = Some((show, Instant::now(), rx)),
            Err(e) => self.fail(format!("no thread to draw the plan: {e}")),
        }
    }

    fn land(&mut self, g: &mut dyn Game) {
        let Some((.., rx)) = &self.job else { return };
        let built = match rx.try_recv() {
            Ok(b) => b,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                return self.fail("drawing the plan panicked".into());
            }
        };
        let Some((show, since, _)) = self.job.take() else { return };
        for (skin, picture) in built.pictures {
            if self.skins.insert(skin) {
                self.works.picture(skin, picture);
            }
        }
        let parts = match built.parts {
            Ok(p) if p.len() <= CELLS / 2 => p,
            Ok(p) => return self.fail(format!("{} parts are more than the {} there are keys for", p.len(), CELLS / 2)),
            Err(why) => return self.fail(why),
        };
        let boxes: usize = parts.iter().map(|p| p.solids.len()).sum();
        if !self.chained && !self.target.as_ref().is_some_and(|t| t.show.same_plan(&show)) {
            let items: usize = floors(&show.plan).map(|f| f.2.len()).sum();
            let ours: Vec<u64> = show.ours().map(|(_, i)| i.model).collect();
            let unknown = ours.iter().filter(|m| made::mesh(**m).is_none()).count();
            let of_ours = if ours.is_empty() { String::new() } else { format!(", {} of our own ({unknown} that this version does not know)", ours.len()) };
            tracing::info!("online: home: plan drawn in {:.1} ms: {} part(s), {boxes} box(es), {items} item(s){of_ours}", built.ms, parts.len());
        }
        let marks: Vec<u64> = parts[built.walls..].iter().map(|p| at_mark(p.mark, show.at)).collect();
        // None as well, for those of the plan before to go.
        let hung = Hung::new(show.at, built.leaves.0, built.leaves.1, &marks);
        if let Some(h) = self.coming.replace(hung) {
            self.drop_hung(h);
        }
        self.hung_since = None;
        self.aim(show, (parts, built.storeys, built.walls), since, g);
    }

    /// From now on this is what is to stand.
    fn aim(&mut self, show: Show, (parts, storeys, walls): (Vec<Arc<Blocks>>, Vec<usize>, usize), since: Instant, g: &mut dyn Game) {
        self.furnish(g, &show);
        let quiet = self.chained || self.target.as_ref().is_some_and(|t| t.show.same_plan(&show));
        self.loaded = None;
        self.target = Some(Target { show, parts, storeys, walls, since, whole: false, quiet });
    }

    // ---- the walls -----------------------------------------------------------------------------

    /// `on_door`: what failed is the model of a door.
    fn walls(&mut self, now: u64, g: &mut dyn Game, on_door: &mut bool) -> Result<(), String> {
        let Some(t) = &self.target else { return Ok(()) };
        let at = t.show.at;
        let mut opened = 0;
        let (parts, walls) = (t.parts.clone(), t.walls);
        for (n, p) in parts.iter().enumerate() {
            *on_door = n >= walls;
            let mark = at_mark(p.mark, at);
            let live = |c: &Cell| c.mark == mark && !matches!(c.phase, Phase::New | Phase::Out | Phase::Leaving { .. });
            let i = match self.cells.iter().position(live) {
                Some(i) => i,
                None => {
                    if opened == KEYS_A_FRAME {
                        break;
                    }
                    opened += 1;
                    let Some(i) = self.spare(!p.solids.is_empty()) else {
                        // Some may be on their way back.
                        if now.saturating_sub(*self.short_since.get_or_insert(now)) >= LATE_MS {
                            self.short_since = None;
                            return Err("no key is free: the title keeps those of the plans before".into());
                        }
                        break;
                    };
                    self.short_since = None;
                    if !self.works.open(i)? {
                        self.ask_template(now, g)?;
                        break;
                    }
                    self.works.give(i, p.clone());
                    let c = &mut self.cells[i];
                    (c.phase, c.mark, c.at, c.since, c.tries, c.leaving) = (Phase::Loading, mark, at, now, 0, false);
                    (c.geo, c.live, c.hinge) = (p.geo, false, n >= walls);
                    i
                }
            };
            self.raise(i, now, g)?;
        }
        let stands = |mark: u64| self.cells.iter().any(|c| c.mark == mark && matches!(c.phase, Phase::Standing(_)));
        let all = |parts: &[Arc<Blocks>]| parts.iter().all(|p| stands(at_mark(p.mark, at)));
        let doors = self.coming.as_ref().is_none_or(Hung::stands);
        // Whole already, one that the game took away is made again, for as long as that takes.
        let comes = self.target.as_ref().is_some_and(|t| !t.whole);
        if comes && all(&parts[..walls]) && !(all(&parts[walls..]) && doors) {
            *on_door = true;
            if now.saturating_sub(*self.hung_since.get_or_insert(now)) >= hung::PATIENCE_MS {
                return Err(format!("their leaves are not there after {} s", hung::PATIENCE_MS / 1000));
            }
            return Ok(());
        }
        if all(&parts)
            && let Some(t) = self.target.as_mut().filter(|t| !t.whole)
        {
            t.whole = true;
            self.fault = None;
            let storeys: HashMap<u64, usize> = parts.iter().map(|p| at_mark(p.mark, at)).zip(t.storeys.iter().copied()).collect();
            let first = self.lit.as_ref().is_none_or(|l| l.at != at);
            self.storeys.aim(t.show.view.storey, first);
            for c in &mut self.cells {
                // A storey one leaves goes on being seen on its way out.
                c.leaving = !c.live && !storeys.contains_key(&c.mark) && c.seen && self.storeys.leaves(c.storey);
                c.storey = storeys.get(&c.mark).copied().unwrap_or(c.storey);
            }
            self.lit = Some(t.show.clone());
            self.whole = storeys.into_keys().collect();
            let quiet = t.quiet;
            let took = t.since.elapsed().as_millis();
            let loaded = self.loaded.map_or(0, |l| l.saturating_duration_since(t.since).as_millis());
            // All at once: the new ones were made unseen, and the others go in this same frame.
            self.unveil(g);
            if let Some(mut h) = self.coming.take() {
                h.reveal(g);
                let old = std::mem::replace(&mut self.hung, h);
                self.drop_hung(old);
            }
            if quiet {
                tracing::debug!("online: home: another view after {took} ms");
                return Ok(());
            }
            self.shown += 1;
            let keys = self.cells.iter().filter(|c| c.phase != Phase::New).count();
            tracing::info!(
                "online: home: the walls stand {took} ms after they were asked for, {loaded} of them to load (plan {} of the session, {keys} key(s) of {CELLS})",
                self.shown
            );
        }
        Ok(())
    }

    /// What stands is seen when it is of the plan that stands whole, or of what is shown in its place
    /// while a wall is pulled.
    fn unveil(&mut self, g: &mut dyn Game) {
        let moving = self.moving();
        let show = self.live.picture().unwrap_or(&self.whole);
        for c in self.cells.iter_mut().filter(|c| !moving.contains(&c.mark)) {
            let Phase::Standing(e) = c.phase else { continue };
            let seen = !c.hinge && (show.contains(&c.mark) || c.leaving);
            if c.seen != seen {
                g.show_object(e, seen);
                c.seen = seen;
            }
        }
    }

    /// Every storey as far as it is there: what stands is moved and faded, nothing is made.
    fn pose(&mut self, now: u64, g: &mut dyn Game) {
        self.storeys.step(now);
        let moving = self.moving();
        for c in self.cells.iter_mut().filter(|c| !moving.contains(&c.mark)) {
            let Phase::Standing(e) = c.phase else { continue };
            if c.leaving && self.storeys.gone(c.storey) {
                g.show_object(e, false);
                (c.leaving, c.seen) = (false, false);
            }
            if c.seen {
                pose(g, e, c.at, 0.0, c.solid, &mut c.look, self.storeys.walls(c.storey));
            }
        }
        let Some(at) = self.target.as_ref().map(|t| t.show.at) else { return };
        for p in &mut self.props {
            let Coming::Standing(e) = p.coming else { continue };
            let seen = !p.hidden && !self.storeys.gone(p.storey);
            if seen {
                pose(g, e, place(&p.item, at), p.item.turn as f32, p.solid, &mut p.look, self.storeys.object(p.storey));
            }
            if p.seen != seen {
                g.show_object(e, seen);
                p.seen = seen;
            }
        }
    }

    /// The game knows some models only once they are asked for.
    fn ask_template(&mut self, now: u64, g: &mut dyn Game) -> Result<(), String> {
        let since = *self.template_since.get_or_insert(now);
        let _ = g.load_model(TEMPLATE);
        if now.saturating_sub(since) >= LATE_MS {
            self.template_since = None;
            return Err("the game does not know the template model".into());
        }
        Ok(())
    }

    /// A key free to take a part.
    fn spare(&mut self, solid: bool) -> Option<usize> {
        let free = |c: &Cell| c.phase == Phase::Out && c.solid == solid || c.phase == Phase::New;
        if let Some(i) = self.cells.iter().position(free) {
            self.cells[i].solid = solid;
            return Some(i);
        }
        if self.cells.len() == CELLS {
            self.crowded = true;
            return None;
        }
        let new = Cell {
            phase: Phase::New,
            solid,
            mark: 0,
            geo: 0,
            live: false,
            hinge: false,
            at: [0.0; 3],
            since: 0,
            looked: 0,
            tries: 0,
            seen: false,
            used: 0,
            storey: 0,
            leaving: false,
            look: Look::PLACED,
        };
        self.cells.push(new);
        Some(self.cells.len() - 1)
    }

    /// One step of a part toward standing in the world, or a look at whether it still does.
    fn raise(&mut self, i: usize, now: u64, g: &mut dyn Game) -> Result<(), String> {
        let key = self.works.key(i);
        let c = &mut self.cells[i];
        let late = now.saturating_sub(c.since) >= LATE_MS;
        match c.phase {
            Phase::Loading => {
                if g.load_model(key) && self.works.dress(i)? {
                    if let Some(ticket) = g.start_object(key, c.at) {
                        (c.phase, c.since) = (Phase::Making(ticket), now);
                        if !c.live {
                            self.loaded = Some(Instant::now());
                        }
                        return Ok(());
                    }
                }
                if late {
                    let how = self.works.how_far(i);
                    return Err(format!("part {} is not there after {} s: {how}", i + 1, LATE_MS / 1000));
                }
            }
            Phase::Making(ticket) => match g.poll_ped(ticket) {
                PedTask::Waiting => {}
                PedTask::Done(e) => {
                    g.place_object(e, c.at, 0.0, c.solid && !c.hinge);
                    c.look = Look::PLACED;
                    c.seen = !c.hinge && (!c.live && self.whole.is_empty() || self.whole.contains(&c.mark));
                    if !c.seen {
                        g.show_object(e, false);
                    }
                    (c.phase, c.looked) = (Phase::Standing(e), now);
                }
                PedTask::Refused => {
                    c.tries += 1;
                    if c.tries >= TRIES {
                        return Err(format!("the game refused an object of part {}", i + 1));
                    }
                    (c.phase, c.since) = (Phase::Loading, now);
                }
            },
            Phase::Standing(e) if now.saturating_sub(c.looked) >= LOOK_EVERY_MS => {
                c.looked = now;
                if c.live && (!g.entity_exists(e) || !self.works.dressed(i)) {
                    // It may come back as it was first loaded.
                    c.geo = 0;
                }
                if !g.entity_exists(e) {
                    tracing::info!("online: home: part {} was taken away by the game: made again", i + 1);
                    (c.phase, c.since) = (Phase::Loading, now);
                } else if !self.works.dressed(i) {
                    // Streamed out and in again: it lost its picture and its boxes.
                    if g.load_model(key) && self.works.dress(i)? {
                        tracing::info!("online: home: part {} came back from the streamer: dressed again", i + 1);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// What neither the plan asked for nor the last one that stood needs any more.
    fn leave(&mut self, now: u64, g: &mut dyn Game) {
        let mut wanted: HashSet<u64> = self.target.iter().flat_map(|t| t.parts.iter().map(|p| at_mark(p.mark, t.show.at))).collect();
        wanted.extend(self.live.marks());
        wanted.extend(self.moving());
        // Kept unseen: those last used, that nobody bumps into.
        let most = if self.whole.is_empty() || std::mem::take(&mut self.crowded) { 0 } else { SPARED };
        let mut spared: Vec<usize> = Vec::new();
        for (i, c) in self.cells.iter_mut().enumerate() {
            if wanted.contains(&c.mark) || self.whole.contains(&c.mark) || c.leaving {
                c.used = now;
            } else if matches!(c.phase, Phase::Standing(_)) && !c.solid && !c.live {
                spared.push(i);
            }
        }
        spared.sort_by_key(|&i| std::cmp::Reverse(self.cells[i].used));
        spared.truncate(most);
        for i in 0..self.cells.len() {
            let key = self.works.key(i);
            let c = &mut self.cells[i];
            if spared.contains(&i) {
                if let (Phase::Standing(e), true) = (c.phase, std::mem::take(&mut c.seen)) {
                    g.show_object(e, false);
                }
                continue;
            }
            if !matches!(c.phase, Phase::New | Phase::Out | Phase::Leaving { .. }) && !wanted.contains(&c.mark) && !self.whole.contains(&c.mark) && !c.leaving {
                g.free_model(key);
                let (ticket, entity) = match c.phase {
                    Phase::Making(t) => (Some(t), None),
                    Phase::Standing(e) => (None, Some(e)),
                    _ => (None, None),
                };
                (c.phase, c.since, c.looked) = (Phase::Leaving { ticket, entity, out: false }, now, 0);
            }
            let Phase::Leaving { ticket, entity, out } = &mut c.phase else { continue };
            if !gone(g, ticket, entity).unwrap_or(true) || now.saturating_sub(c.looked) < LOOK_EVERY_MS / 2 {
                continue;
            }
            c.looked = now;
            match self.works.out(i) {
                // Twice: a load asked for before may still land.
                Ok(true) if *out => c.phase = Phase::Out,
                Ok(is_out) => *out = is_out,
                Err(why) => {
                    if now.saturating_sub(c.since) >= LATE_MS {
                        tracing::warn!("online: home: key {} does not come back: {why}", i + 1);
                        c.since = now;
                    }
                }
            }
        }
    }

    // ---- what is in it -------------------------------------------------------------------------

    /// The items of a new plan: those that stay are kept, one moved is moved.
    fn furnish(&mut self, g: &mut dyn Game, show: &Show) {
        let mut old = std::mem::take(&mut self.props);
        let same_place = self.target.as_ref().is_some_and(|t| t.show.at == show.at);
        let mut left = Vec::new();
        let on = show.view.storey.unwrap_or(0);
        let all = floors(&show.plan).flat_map(|(n, base, items, _)| items.iter().enumerate().map(move |(i, item)| {
            (n, i, Item { at: [item.at[0], item.at[1], item.at[2] + base], ..*item })
        }));
        for (storey, i, item) in all.filter(|(.., i)| !made::is_ours(i.model)) {
            let away = show.view.under && (storey != on || item.at[2] - show.plan.base(on) < CEILING_CM);
            let hidden = away || storey == on && show.view.hidden == Some(i);
            let solid = !show.view.open && !hidden;
            match old.iter().position(|p| same_place && p.item == item) {
                Some(i) => {
                    let mut p = old.swap_remove(i);
                    p.storey = storey;
                    if (p.hidden, p.solid) != (hidden, solid) {
                        (p.hidden, p.solid) = (hidden, solid);
                        p.put(show.at, g);
                    }
                    self.props.push(p);
                }
                None => left.push(Prop { item, storey, coming: Coming::Waiting, hidden, solid, look: Look::PLACED, seen: false }),
            }
        }
        for mut p in left {
            if let Some(i) = old.iter().position(|o| o.item.model == p.item.model && matches!(o.coming, Coming::Standing(_))) {
                let o = old.swap_remove(i);
                (p.coming, p.look) = (o.coming, o.look);
                p.put(show.at, g);
            }
            self.props.push(p);
        }
        for p in old {
            self.doom(p.coming);
        }
    }

    fn items(&mut self, now: u64, g: &mut dyn Game) {
        // A floor before what stands on it.
        let Some(t) = self.target.as_ref().filter(|t| t.whole) else { return };
        let at = t.show.at;
        let most = if t.show.view.studio.is_some() { PHOTOGRAPHED_AT_ONCE } else { ITEMS_AT_ONCE };
        let eye = eye(g, &t.show.plan, at);
        let mut busy = 0;
        for p in &mut self.props {
            let before = p.coming;
            step(&mut p.coming, p.item.model, place(&p.item, at), p.item.turn as f32, p.solid, now, g);
            if before != p.coming && matches!(p.coming, Coming::Standing(_)) {
                (p.look, p.seen) = (Look::PLACED, true);
            }
            busy += matches!(p.coming, Coming::Loading(_) | Coming::Making(_)) as usize;
        }
        for _ in busy..most {
            let far = |p: &&mut Prop| apart(place(&p.item, at), eye);
            let next = self.props.iter_mut().filter(|p| p.coming == Coming::Waiting).min_by(|a, b| far(a).total_cmp(&far(b)));
            let Some(p) = next else { break };
            p.coming = Coming::Loading(now);
        }
    }

    fn ghost_step(&mut self, now: u64, g: &mut dyn Game) {
        let Some(s) = &mut self.ghost else { return };
        if s.coming == Coming::Waiting {
            s.coming = Coming::Loading(now);
        }
        let before = s.coming;
        step(&mut s.coming, s.model, s.at, s.turn, false, now, g);
        if let (Coming::Standing(e), true) = (s.coming, before != s.coming || s.shown != (s.at, s.turn)) {
            g.place_object(e, s.at, s.turn, false);
            s.shown = (s.at, s.turn);
        }
    }

    fn lights(&mut self, g: &mut dyn Game) {
        let Some(Show { plan, at, view }) = &self.lit else { return };
        let on = view.storey.unwrap_or(0);
        let over = |l: &Light, base: i32| metres([l.at[0], l.at[1], l.at[2] + base], *at);
        let mut all: Vec<([f32; 3], &Light, f32)> = floors(plan)
            .map(|(n, base, _, lights)| (base, lights, self.storeys.light(n)))
            .filter(|f| f.2 > 0.0)
            .flat_map(|(base, lights, part)| lights.iter().map(move |l| (over(l, base), l, part)))
            .chain(self.ghost_light.iter().map(|l| (over(l, plan.base(on)), l, 1.0)))
            .collect();
        // Objects are photographed by their own lamps alone.
        let even = if view.open && view.studio.is_none() && !self.dim { even(plan, on, view.under) } else { Vec::new() };
        if all.is_empty() && even.is_empty() {
            return;
        }
        let eye = eye(g, plan, *at);
        all.sort_by(|a, b| apart(a.0, eye).total_cmp(&apart(b.0, eye)));
        for (at, l, part) in all.into_iter().take(LIGHTS) {
            let reach = (l.reach as f32 / 100.0).clamp(LIGHT_REACH.0, LIGHT_REACH.1);
            g.light(at, l.colour, reach, f32::from(l.power) / 100.0 * LIGHT_MOST * part);
        }
        // One is not enough, and the title may not take a stronger one: several in its place.
        let each = (EVEN_MOST / even.len().max(1)).clamp(1, EVEN_EACH);
        for cm in even.iter().flat_map(|cm| std::iter::repeat_n(*cm, each)) {
            g.light(metres(cm, *at), [255; 3], EVEN.0, EVEN.1);
        }
    }
}

/// Where an editor's own lights are, over a storey: a few rows of them, from wall to wall.
fn even(plan: &Plan, storey: usize, under: bool) -> Vec<[i32; 3]> {
    let (walls, height) = match storey.checked_sub(1).and_then(|n| plan.above.get(n)) {
        Some(s) => (&s.walls, s.height),
        None => (&plan.walls, plan.height),
    };
    let (apart, most, over) = EVEN_CM;
    let row = |k: usize| -> Vec<i32> {
        let all = || walls.iter().flat_map(|w| [w.a[k], w.b[k]]);
        let (low, high) = (all().min().unwrap_or(0), all().max().unwrap_or(0));
        let n = ((high - low + apart - 1) / apart).clamp(1, most);
        (0..n).map(|i| low + (high - low) * (2 * i + 1) / (2 * n)).collect()
    };
    let (xs, z) = (row(0), if under { plan.base(storey) - over } else { plan.base(storey) + height + over });
    row(1).into_iter().flat_map(|y| xs.iter().map(move |&x| [x, y, z])).collect()
}

/// One object of the game's toward its place, `solid` or not.
pub(crate) fn step(c: &mut Coming, model: u64, at: [f32; 3], turn: f32, solid: bool, now: u64, g: &mut dyn Game) {
    match *c {
        Coming::Loading(since) => {
            if !g.model_valid(model) || now.saturating_sub(since) >= LATE_MS {
                tracing::info!("online: home: object {model:016x} is left out: the game does not have it, or it did not load");
                *c = Coming::Bad;
            } else if g.load_model(model)
                && let Some(ticket) = g.start_object(model, at)
            {
                *c = Coming::Making(ticket);
            }
        }
        Coming::Making(ticket) => match g.poll_ped(ticket) {
            PedTask::Waiting => {}
            PedTask::Done(e) => {
                g.place_object(e, at, turn, solid);
                g.free_model(model);
                *c = Coming::Standing(e);
            }
            PedTask::Refused => *c = Coming::Bad,
        },
        _ => {}
    }
}

/// An object on its way out: whether it is gone. `None`: there was none.
pub(crate) fn gone(g: &mut dyn Game, ticket: &mut Option<u32>, entity: &mut Option<Entity>) -> Option<bool> {
    if let Some(t) = *ticket {
        match g.poll_ped(t) {
            PedTask::Waiting => return Some(false),
            PedTask::Done(e) => (*ticket, *entity) = (None, Some(e)),
            PedTask::Refused => *ticket = None,
        }
    }
    let e = (*entity)?;
    if g.entity_exists(e) {
        g.delete_object(e);
        return Some(false);
    }
    *entity = None;
    Some(true)
}

fn shape_of(show: &Show) -> shape::Shape {
    if show.view.hall {
        return shape::Shape { parts: vec![crate::homes::studio::room::around()], storeys: vec![0] };
    }
    match show.view.studio {
        Some(deep) => shape::Shape { parts: vec![crate::homes::studio::set::around(deep)], storeys: vec![0] },
        None if show.view.under => shape::build_under(&show.drawn(), show.view.storey.unwrap_or(0), &show.view.down),
        None => shape::build_on(&show.drawn(), show.view.storey, &show.view.down, show.view.open),
    }
}

/// The walls and the doors that move, as many as there are keys for.
fn hang(plan: &Plan) -> (shape::Shape, shape::doors::Hung) {
    let mut most = DOOR_MODELS;
    loop {
        let (walls, hung) = shape::doors::build_hung(plan, most);
        let over = (walls.parts.len() + hung.models.len()).saturating_sub(CELLS / 2);
        if over == 0 || hung.models.is_empty() {
            return (walls, hung);
        }
        most = hung.models.len().saturating_sub(over);
    }
}

/// What a plan is drawn as: its parts ready for the title, and the pictures it does not have yet.
fn draw(show: &Show, have: &HashSet<Skin>) -> Built {
    let start = Instant::now();
    let (shape::Shape { mut parts, mut storeys }, hung) = if show.view.hung { hang(&show.drawn()) } else { (shape_of(show), Default::default()) };
    let walls = parts.len();
    storeys.resize(walls + hung.models.len(), 0);
    parts.extend(hung.models);
    let mut skins: Vec<Skin> = Vec::new();
    for p in &parts {
        if !have.contains(&p.skin) && !skins.contains(&p.skin) {
            skins.push(p.skin);
        }
    }
    let pictures = skins.into_iter().map(|s| (s, s.picture())).collect();
    let parts: Vec<Result<Arc<Blocks>, String>> = parts.into_iter().map(|p| Blocks::new(p).map(Arc::new)).collect();
    if let Some(Err(why)) = parts[walls..].iter().find(|p| p.is_err()) {
        tracing::warn!("online: home: the doors do not move, they are drawn open: {why}");
        return draw(&Show { view: View { hung: false, ..show.view.clone() }, ..show.clone() }, have);
    }
    let parts = parts.into_iter().collect();
    Built { parts, storeys, pictures, walls, leaves: (hung.leaves, hung.drawn), ms: start.elapsed().as_secs_f32() * 1000.0 }
}

/// A reason without its numbers and addresses, which are others each time.
fn gist(why: &str) -> Vec<&str> {
    why.split_whitespace().filter(|w| !w.contains(|c: char| c.is_ascii_digit())).collect()
}

/// A part at a place.
fn at_mark(mark: u64, at: [f32; 3]) -> u64 {
    at.iter().fold(mark, |h, v| (h ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01B3))
}

fn metres(cm: [i32; 3], at: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|a| at[a] + cm[a] as f32 / 100.0)
}

fn place(i: &Item, at: [f32; 3]) -> [f32; 3] {
    metres(i.at, at)
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

/// Where the player is, or the entry while they are elsewhere.
fn eye(g: &mut dyn Game, plan: &Plan, at: [f32; 3]) -> [f32; 3] {
    let me = g.player_ped().and_then(|p| g.coords(p));
    me.filter(|&m| apart(m, at) < 100.0 * 100.0).unwrap_or(metres([plan.entry[0], plan.entry[1], 100], at))
}

/// Where someone comes in, on the ground floor: their feet on it, and the way they face, in radians.
pub fn entry(plan: &Plan, at: [f32; 3]) -> ([f32; 3], f32) {
    (metres([plan.entry[0], plan.entry[1], 0], at), (plan.facing as f32).to_radians())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::house::shapes::Made;
    use crate::remotes::fake::FakeGame;
    use seventh_house::plan::Wall;
    use std::sync::Mutex;

    pub(super) const AT: [f32; 3] = [1000.0, 0.0, 300.0];

    #[derive(Default)]
    pub(crate) struct Fake {
        /// What each key holds, `None` once out.
        holds: Vec<Option<u64>>,
        pub(super) gives: usize,
        outs: usize,
        pictures: HashSet<Skin>,
        off: Option<String>,
        pub(super) refuses: bool,
        pub(super) bare: HashSet<usize>,
        dresses: usize,
        /// Live writes: the cell each went to; what a write is to say, if it is to fail.
        pub(super) writes: Vec<usize>,
        pub(super) unwritable: Option<String>,
        /// What each cell draws.
        pub(super) drawn: std::collections::HashMap<usize, Vec<u8>>,
    }

    #[derive(Clone, Default)]
    pub(crate) struct Shared(pub(super) Arc<Mutex<Fake>>);

    impl Works for Shared {
        fn supported(&mut self) -> Result<(), String> {
            self.0.lock().unwrap().off.clone().map_or(Ok(()), Err)
        }
        fn key(&self, cell: usize) -> u64 {
            0x5A00 + cell as u64
        }
        fn open(&mut self, cell: usize) -> Result<bool, String> {
            let holds = &mut self.0.lock().unwrap().holds;
            holds.resize(holds.len().max(cell + 1), None);
            Ok(true)
        }
        fn give(&mut self, cell: usize, blocks: Arc<Blocks>) {
            let mut f = self.0.lock().unwrap();
            assert_eq!(f.holds[cell], None, "given a part while it still has one");
            f.holds[cell] = Some(blocks.mark);
            f.gives += 1;
            f.drawn.insert(cell, blocks.over(&crate::house::shapes::stock()).unwrap().corners);
        }
        fn picture(&mut self, skin: Skin, _: Picture) {
            assert!(self.0.lock().unwrap().pictures.insert(skin), "a picture drawn twice");
        }
        fn frame(&mut self, _: u64) {}
        fn dress(&mut self, cell: usize) -> Result<bool, String> {
            let mut f = self.0.lock().unwrap();
            f.bare.remove(&cell);
            f.dresses += 1;
            if f.refuses { Err("no".into()) } else { Ok(true) }
        }
        fn how_far(&self, _: usize) -> String {
            "as far as that".into()
        }
        fn dressed(&self, cell: usize) -> bool {
            !self.0.lock().unwrap().bare.contains(&cell)
        }
        fn out(&mut self, cell: usize) -> Result<bool, String> {
            let mut f = self.0.lock().unwrap();
            f.outs += 1;
            f.holds[cell] = None;
            Ok(true)
        }
        fn stock(&self) -> Option<Arc<[u8]>> {
            Some(crate::house::shapes::stock().into())
        }
        fn rewrite(&mut self, cell: usize, made: &Made) -> Result<(), String> {
            let mut f = self.0.lock().unwrap();
            if let Some(why) = &f.unwritable {
                return Err(why.clone());
            }
            assert_eq!(f.drawn[&cell].len(), made.corners.len(), "other counts than when it was loaded");
            f.writes.push(cell);
            f.drawn.insert(cell, made.corners.clone());
            Ok(())
        }
    }

    pub(crate) fn fake() -> (Scene, Shared) {
        let works = Shared::default();
        (Scene::with(Box::new(works.clone())), works)
    }

    pub(super) struct Run {
        pub(super) s: Scene,
        pub(super) works: Shared,
        pub(super) g: FakeGame,
        pub(super) now: u64,
    }

    impl Run {
        pub(super) fn new() -> Run {
            let (s, works) = fake();
            Run { s, works, g: FakeGame::in_world(), now: 1_000 }
        }

        /// Frames until it settles, `each` looked at after every one.
        pub(super) fn until(&mut self, want: State, mut each: impl FnMut(&mut Run)) {
            for _ in 0..20_000 {
                self.now += 16;
                self.s.tick(self.now, &mut self.g);
                each(self);
                if self.s.state() == want {
                    return;
                }
                if self.s.job.is_some() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
            panic!("still {:?}, not {want:?}", self.s.state());
        }

        pub(super) fn frames(&mut self, n: usize) {
            for _ in 0..n {
                self.now += 16;
                self.s.tick(self.now, &mut self.g);
            }
        }

        /// Objects of ours in the world, by key.
        fn walls(&self) -> usize {
            self.g.existing.iter().filter(|e| self.g.models.get(*e).is_some_and(|m| m >> 8 == 0x5A)).count()
        }
    }

    fn item(model: u64, x: i32) -> Item {
        Item { model, at: [x, 0, 0], turn: 90 }
    }

    fn changed(n: i32) -> Plan {
        let mut p = Plan::default();
        p.walls.push(Wall { a: [-300, n], b: [300, n], thick: 10, left: (n.unsigned_abs() % 7) as u8, right: 2, ..Default::default() });
        p
    }

    #[test]
    fn a_plan_comes_up_whole_with_its_objects_and_lights_then_goes_without_a_trace() {
        let mut r = Run::new();
        assert_eq!(r.s.state(), State::Empty);
        let mut p = Plan::default();
        p.items = (0..10).map(|i| item(0x77, i * 20)).collect();
        p.lights = vec![Light { at: [0, 0, 250], colour: [255; 3], power: 50, reach: 900 }];
        r.g.making_takes = 3;
        r.s.show(&p, AT);
        assert!(matches!(r.s.state(), State::Building { .. }));
        r.until(State::Ready, |r| {
            let coming = r.s.props.iter().filter(|p| matches!(p.coming, Coming::Loading(_) | Coming::Making(_))).count();
            assert!(coming <= ITEMS_AT_ONCE);
        });
        let parts = shape::build(&p).parts.len();
        assert_eq!(r.walls(), parts);
        assert_eq!(r.g.placed.len(), parts + 10);
        r.g.lights.clear();
        r.frames(1);
        assert_eq!(r.g.lights, [([1000.0, 0.0, 302.5], 9.0)]);
        r.s.clear();
        r.frames(100);
        assert_eq!((r.s.state(), r.g.existing.len()), (State::Empty, 1), "only the player");
        assert!(r.works.0.lock().unwrap().holds.iter().all(Option::is_none));
    }

    #[test]
    fn a_changed_plan_never_leaves_the_player_without_a_floor() {
        let mut r = Run::new();
        r.g.making_takes = 2;
        r.s.show(&Plan::default(), AT);
        r.until(State::Ready, |_| {});
        for n in 0..12 {
            let had: Vec<Entity> = r.g.existing.iter().copied().filter(|e| r.g.models.get(e).is_some_and(|m| m >> 8 == 0x5A)).collect();
            r.s.show(&changed(n * 20 - 100), AT);
            r.until(State::Ready, |r| {
                let new = r.s.target.as_ref().is_some_and(|t| t.whole && r.s.job.is_none() && r.s.want.is_none());
                assert!(new || had.iter().all(|e| r.g.existing.contains(e)), "an old part went before the new ones stood");
            });
            r.frames(80);
        }
    }

    #[test]
    fn hundreds_of_plans_use_the_same_few_keys() {
        let mut r = Run::new();
        for n in 0..300 {
            r.s.show(&changed(n % 60 * 10 - 300), AT);
            r.until(State::Ready, |_| {});
        }
        r.frames(80);
        assert!(r.s.cells.len() <= 40 + SPARED, "{} keys", r.s.cells.len());
        assert_eq!(seen_walls(&r).len(), r.s.target.as_ref().unwrap().parts.len());
    }

    #[test]
    fn only_the_last_of_many_plans_asked_for_at_once_is_built_and_the_same_one_twice_is_nothing() {
        let mut r = Run::new();
        for n in 0..20 {
            r.s.show(&changed(n * 10), AT);
        }
        r.until(State::Ready, |_| {});
        assert_eq!(r.s.shown, 1);
        assert_eq!(r.s.target.as_ref().unwrap().show.plan, changed(190));
        let gives = r.works.0.lock().unwrap().gives;
        r.s.show(&changed(190), AT);
        assert_eq!(r.s.state(), State::Ready);
        r.frames(100);
        assert_eq!(r.works.0.lock().unwrap().gives, gives);
    }

    #[test]
    fn a_shape_refused_fails_with_why_and_the_one_before_stays() {
        let mut r = Run::new();
        r.s.show(&Plan::default(), AT);
        r.until(State::Ready, |_| {});
        let stood = r.walls();
        r.works.0.lock().unwrap().refuses = true;
        r.s.show(&changed(50), AT);
        r.until(State::Failed("no".into()), |_| {});
        r.frames(200);
        assert_eq!(r.walls(), stood);
        r.works.0.lock().unwrap().refuses = false;
        r.s.show(&changed(50), AT);
        r.until(State::Ready, |_| {});
    }

    #[test]
    fn where_the_game_is_another_nothing_is_made() {
        let mut r = Run::new();
        r.works.0.lock().unwrap().off = Some("another build".into());
        r.s.show(&Plan::default(), AT);
        r.until(State::Failed("another build".into()), |_| {});
        r.frames(50);
        assert_eq!((r.g.existing.len(), r.works.0.lock().unwrap().gives), (1, 0));
    }

    #[test]
    fn an_object_the_game_does_not_have_is_left_out_and_one_that_did_not_change_stays() {
        let mut r = Run::new();
        r.g.unknown_models.insert(0xBAD);
        let mut p = Plan::default();
        p.items = vec![item(0x77, 0), item(0xBAD, 50), item(0x78, 100)];
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        let of = |r: &Run, m: u64| r.g.existing.iter().copied().find(|e| r.g.models.get(e) == Some(&m));
        let (kept, moved) = (of(&r, 0x77).unwrap(), of(&r, 0x78).unwrap());
        assert_eq!(of(&r, 0xBAD), None);
        p.items = vec![item(0x77, 0), item(0x78, 300)];
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        assert_eq!((of(&r, 0x77), of(&r, 0x78)), (Some(kept), Some(moved)), "none made again");
        assert_eq!(r.g.coords[&moved], [1003.0, 0.0, 300.0]);
    }

    #[test]
    fn a_part_the_game_takes_away_or_streams_again_is_put_right() {
        let mut r = Run::new();
        r.s.show(&Plan::default(), AT);
        r.until(State::Ready, |_| {});
        let walls = r.walls();
        let e = r.g.existing.iter().copied().find(|e| r.g.models.get(e).is_some_and(|m| m >> 8 == 0x5A)).unwrap();
        r.g.existing.remove(&e);
        r.frames(100);
        assert_eq!((r.walls(), r.s.state()), (walls, State::Ready));
        let dresses = r.works.0.lock().unwrap().dresses;
        r.works.0.lock().unwrap().bare.insert(0);
        r.frames(100);
        assert_eq!(r.works.0.lock().unwrap().dresses, dresses + 1);
    }

    #[test]
    fn the_ghost_follows_is_not_solid_and_goes() {
        let mut r = Run::new();
        r.g.making_takes = 4;
        r.s.ghost(0x99, AT, 0.0);
        r.frames(2);
        // Changed for another while it is still made: the first goes once it is there.
        r.s.ghost(0x98, AT, 0.0);
        r.frames(20);
        let ghosts: Vec<Entity> = r.g.existing.iter().copied().filter(|e| r.g.models.contains_key(e)).collect();
        assert_eq!(ghosts.len(), 1);
        r.s.ghost(0x98, [1.0, 2.0, 3.0], 45.0);
        r.frames(1);
        assert_eq!((r.g.coords[&ghosts[0]], r.g.placed[&ghosts[0]]), ([1.0, 2.0, 3.0], false));
        r.s.ghost(0, AT, 0.0);
        r.frames(3);
        assert_eq!(r.g.existing.len(), 1);
    }

    fn seen_walls(r: &Run) -> Vec<Entity> {
        let ours = |e: &Entity| r.g.models.get(e).is_some_and(|m| m >> 8 == 0x5A) && r.g.placed.contains_key(e) && !r.g.unseen.contains(e);
        r.g.existing.iter().copied().filter(ours).collect()
    }

    fn open(down: [bool; 4]) -> View {
        View { down: down.to_vec(), open: true, ..View::default() }
    }

    #[test]
    fn walls_that_flip_are_swapped_in_one_frame_and_flip_back_without_being_made() {
        let mut r = Run::new();
        // Without the models that wait: only the plans' own are counted.
        r.s.live.stop("a test");
        r.g.making_takes = 3;
        let p = Plan::default();
        let (a, b) = (open([true, false, false, false]), open([false, true, false, false]));
        r.s.show_as(&p, AT, &a);
        r.until(State::Ready, |_| {});
        let first = seen_walls(&r);
        r.s.show_as(&p, AT, &b);
        r.until(State::Ready, |r| {
            let now = seen_walls(r);
            assert!(now == first || r.s.state() == State::Ready, "half of one and half of the other");
        });
        let gives = r.works.0.lock().unwrap().gives;
        assert!(seen_walls(&r) != first && r.s.stands());
        r.frames(100);
        r.s.show_as(&p, AT, &a);
        r.until(State::Ready, |_| {});
        assert_eq!((seen_walls(&r), r.works.0.lock().unwrap().gives), (first, gives));
        // Many views: only so many stay, and none once it is over.
        for n in 0..40 {
            r.s.show_as(&changed(n * 10), AT, &View { open: true, ..View::default() });
            r.until(State::Ready, |_| {});
            r.frames(60);
            assert!(r.walls() <= seen_walls(&r).len() + SPARED);
        }
        r.s.clear();
        r.frames(100);
        assert_eq!(r.g.existing.len(), 1);
    }

    #[test]
    fn the_object_in_hand_is_unseen_and_the_others_are_not_touched() {
        let mut r = Run::new();
        let mut p = Plan::default();
        p.items = vec![item(0x77, 0), item(0x78, 100)];
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        let of = |r: &Run, m: u64| r.g.existing.iter().copied().find(|e| r.g.models.get(e) == Some(&m)).unwrap();
        let (a, b, gives) = (of(&r, 0x77), of(&r, 0x78), r.works.0.lock().unwrap().gives);
        assert!(r.g.placed[&a]);
        r.s.show_as(&p, AT, &View { hidden: Some(1), ..View::default() });
        r.until(State::Ready, |r| assert!(r.s.job.is_none(), "no plan is drawn for that"));
        assert!(r.g.unseen.contains(&b) && !r.g.unseen.contains(&a) && !r.g.placed[&b]);
        p.items[1].at[0] = 200;
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        assert_eq!((of(&r, 0x77), of(&r, 0x78)), (a, b));
        assert!(!r.g.unseen.contains(&b) && r.g.placed[&b] && r.g.coords[&b][0] == 1002.0);
        assert_eq!(r.works.0.lock().unwrap().gives, gives);
        r.s.show_as(&p, AT, &View { open: true, ..View::default() });
        r.until(State::Ready, |_| {});
        assert_eq!((of(&r, 0x77), r.g.placed[&a]), (a, false), "not solid from above");
    }

    #[test]
    fn a_lamp_in_hand_shines_with_those_of_the_plan() {
        let mut r = Run::new();
        r.s.show(&Plan::default(), AT);
        r.until(State::Ready, |_| {});
        r.s.ghost_light(Some(Light { at: [100, 0, 200], colour: [255; 3], power: 10, reach: 400 }));
        r.g.lights.clear();
        r.frames(1);
        assert_eq!(r.g.lights.len(), 2);
        assert!(r.g.lights.contains(&([1001.0, 0.0, 302.0], 4.0)));
        r.s.ghost_light(None);
        r.g.lights.clear();
        r.frames(1);
        assert_eq!(r.g.lights.len(), 1);
    }

    /// Two storeys with stairs, an object and a lamp on each.
    fn two() -> Plan {
        use seventh_house::plan::{Flight, Stair, Storey};
        let lamp = Light { at: [0, 0, 250], colour: [255; 3], power: 50, reach: 900 };
        let mut p = Plan { items: vec![item(0x77, 0)], lights: vec![lamp], ..Plan::default() };
        let mut above = Plan { items: vec![item(0x78, 100)], openings: Vec::new(), ..p.clone() };
        above.rooms[0].floor = 25;
        p.stairs = vec![Stair { at: [200, 0], turn: 0, flight: Flight::Half, wide: 90, finish: 16, ladder: false }];
        p.above = vec![Storey::from(above)];
        p.check().unwrap();
        p
    }

    fn on(storey: usize) -> View {
        View { storey: Some(storey), open: true, ..View::default() }
    }

    #[test]
    fn what_is_upstairs_stands_and_shines_over_its_own_floor() {
        let mut r = Run::new();
        r.s.show(&two(), AT);
        r.until(State::Ready, |_| {});
        let of = |r: &Run, m: u64| r.g.existing.iter().copied().find(|e| r.g.models.get(e) == Some(&m)).unwrap();
        let up = of(&r, 0x78);
        assert_eq!((r.g.coords[&up], r.g.placed[&up]), ([1001.0, 0.0, 303.05], true));
        r.g.lights.clear();
        r.frames(1);
        let mut heights: Vec<f32> = r.g.lights.iter().map(|l| l.0[2]).collect();
        heights.sort_by(f32::total_cmp);
        assert_eq!(heights, [302.5, 305.55]);
        assert!(r.g.alphas.is_empty(), "a visitor sees nothing come");
        assert_eq!(entry(&two(), AT).0[2], AT[2]);
    }

    #[test]
    fn from_a_storey_to_another_it_comes_down_little_by_little_and_goes_the_same_way() {
        let mut r = Run::new();
        // Without the models that wait: only the plans' own are counted.
        r.s.live.stop("a test");
        let p = two();
        r.s.show_as(&p, AT, &on(0));
        r.until(State::Ready, |_| {});
        let of = |r: &Run, m: u64| r.g.existing.iter().copied().find(|e| r.g.models.get(e) == Some(&m)).unwrap();
        r.frames(1);
        let (down, up) = (of(&r, 0x77), of(&r, 0x78));
        assert!(r.g.unseen.contains(&up) && !r.g.unseen.contains(&down));
        let ground = seen_walls(&r);

        r.s.show_as(&p, AT, &on(1));
        r.until(State::Ready, |r| assert!(!seen_walls(r).is_empty()));
        // Those of the storey that comes are over their place, hardly seen.
        let high = |r: &Run| -> Vec<Entity> { seen_walls(r).into_iter().filter(|e| r.g.coords[e][2] > AT[2]).collect() };
        let coming = high(&r);
        assert!(!coming.is_empty() && coming.len() < seen_walls(&r).len(), "what is black and grey does not move");
        assert!(coming.iter().all(|e| r.g.alphas[e] < 60) && r.g.coords[&up][2] > 303.4 && !r.g.unseen.contains(&up));
        let gives = r.works.0.lock().unwrap().gives;
        let mut last = r.g.coords[&coming[0]][2];
        for _ in 0..25 {
            r.frames(1);
            let now = r.g.coords[&coming[0]][2];
            assert!(now <= last && last - now < 0.1);
            last = now;
        }
        assert_eq!((last, r.g.alphas[&coming[0]], r.g.coords[&up][2]), (AT[2], 255, 303.05));
        assert_eq!(r.g.alphas[&down], 140, "dimmed, under");
        assert_eq!(r.works.0.lock().unwrap().gives, gives, "nothing is made on the way");

        // Down again: what was there is there at once, and what goes is still seen, on its way up.
        r.s.show_as(&p, AT, &on(0));
        r.until(State::Ready, |_| {});
        assert!(ground.iter().all(|e| seen_walls(&r).contains(e)));
        assert!(coming.iter().all(|e| seen_walls(&r).contains(e)));
        r.frames(10);
        assert!(coming.iter().all(|e| r.g.coords[e][2] > AT[2] && r.g.alphas[e] < 200));
        r.frames(30);
        assert!(coming.iter().all(|e| r.g.unseen.contains(e) || !r.g.existing.contains(e)));
        assert!(r.g.unseen.contains(&up));
        assert_eq!(r.g.alphas[&down], 255);

        // And up once more, with what was kept.
        r.s.show_as(&p, AT, &on(1));
        r.until(State::Ready, |_| {});
        r.frames(40);
        assert!(seen_walls(&r).iter().all(|e| r.g.coords[e] == AT && r.g.alphas.get(e).is_none_or(|a| *a == 255)));
        assert_eq!((r.g.alphas[&up], r.g.unseen.contains(&up)), (255, false));
        r.s.clear();
        r.frames(100);
        assert_eq!(r.g.existing.len(), 1);
    }

    #[test]
    fn the_object_in_hand_is_that_of_the_storey_one_is_on() {
        let mut r = Run::new();
        r.s.show_as(&two(), AT, &View { hidden: Some(0), ..on(1) });
        r.until(State::Ready, |_| {});
        r.frames(1);
        let of = |r: &Run, m: u64| r.g.existing.iter().copied().find(|e| r.g.models.get(e) == Some(&m)).unwrap();
        assert!(r.g.unseen.contains(&of(&r, 0x78)) && !r.g.unseen.contains(&of(&r, 0x77)));
    }

    #[test]
    fn an_editor_has_even_lights_over_the_storey_it_is_on() {
        let p = two();
        for n in 0..2 {
            let all = even(&p, n, false);
            assert_eq!(all.len(), 4);
            assert!(all.iter().all(|l| l[0].abs() == 200 && l[1].abs() == 200 && l[2] == p.base(n) + 280 + EVEN_CM.2));
        }
        let mut wide = p.clone();
        wide.walls.push(Wall { a: [-3_000, -3_000], b: [3_000, 3_000], thick: 10, left: 0, right: 0, ..Default::default() });
        assert_eq!(even(&wide, 0, false).len(), 9);
        assert!(even(&wide, 0, true).iter().all(|l| l[2] == -EVEN_CM.2), "the ceiling is lit from under the floor");
        let mut r = Run::new();
        r.s.show_as(&p, AT, &on(0));
        r.until(State::Ready, |_| {});
        r.g.lights.clear();
        r.frames(1);
        assert_eq!(r.g.lights.len(), 4 * EVEN_EACH + 1, "the lamp of the storey above is out");
        r.s.work_light(false);
        r.g.lights.clear();
        r.frames(1);
        assert_eq!(r.g.lights.len(), 1, "its own lamp alone, as who lives there sees it");
    }

    #[test]
    fn a_plan_asked_for_each_frame_that_always_fails_is_given_up_after_a_few_tries() {
        let mut r = Run::new();
        r.works.0.lock().unwrap().refuses = true;
        let p = Plan::default();
        for _ in 0..3_000 {
            r.s.show_as(&p, AT, &open([true, false, false, false]));
            r.frames(1);
            if r.s.job.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        r.s.show(&p, AT);
        assert_eq!(r.s.state(), State::Failed("no".into()), "it stays so, whatever is asked for");
        assert_eq!(r.works.0.lock().unwrap().dresses, SAME as usize);
        // Going in again tries again.
        r.s.clear();
        r.works.0.lock().unwrap().refuses = false;
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        // Something stands: only the plan that fails is given up, not the editor.
        r.works.0.lock().unwrap().refuses = true;
        for _ in 0..600 {
            r.s.show(&changed(50), AT);
            r.frames(1);
            if r.s.job.is_some() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        assert_eq!(r.s.state(), State::Failed("no".into()));
        r.works.0.lock().unwrap().refuses = false;
        r.s.show(&changed(80), AT);
        r.until(State::Ready, |_| {});
    }

    #[test]
    fn the_same_reason_at_another_address_is_the_same() {
        assert_eq!(gist("unreadable game memory at 0x12"), gist("unreadable game memory at 0xf0"));
        assert_ne!(gist("the boxes of a part: no"), gist("the picture of a part: no"));
    }
}
