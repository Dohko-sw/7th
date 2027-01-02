//! The pointer's work: what is pressed, dragged and let go, for each tool.

use super::body::Body;
use super::geo::{self, P, p};
use super::graph::{self, Held as Why};
use super::pick::{Hit, Spot, Without};
use super::place::{self, MANY_STASHES, FULL_WALL, OUT};
use super::walls::wall;
use super::closed::closed;
use super::change::Dab;
use super::{Draft, Editor, Held, InHand, Looks, Mods, Pointer, Ray, STILL, Thing, change, overlay, stairs};
use crate::catalogue::{self, Place};
use crate::page::{Face, Set, Tool};
use crate::hollow::Layer;
use crate::plan::{SWINGS, Coat, Hole, Item, Light, MOST_STASHES, Opening, Plan, Stair, Stash, Wall};
use crate::uses::{LOOKS, Use, about};

/// Where a wall lamp or a picture goes when the pointer does not say.
const EYES: f64 = 160.0;
/// The smallest room drawn, inside its walls' middles.
const SMALLEST: f64 = 60.0;

/// What the button holds since it was pressed.
#[derive(Debug, Clone, PartialEq)]
pub enum Hold {
    No,
    /// Something pressed that moves once the pointer does.
    Maybe { what: Thing, at: [f32; 2], hit: [f64; 3] },
    /// Nothing that can be dragged.
    Still,
    /// The view, turned by the pointer; let go before it moved, a click on that.
    Look { what: Option<Thing> },
    /// A run of walls, how far it is now, where it was taken and at what height.
    Pull { run: Vec<usize>, by: f64, from: P, z: f64 },
    /// A corner, where it is now, how high its handle is and where it was pressed.
    Corner { corner: [i32; 2], to: [i32; 2], z: f64, at: [f32; 2] },
    MoveRoom { room: usize, from: P, by: [i32; 2] },
    /// `grab`: from the pointer to the object's middle, as high as it was taken.
    MoveItem { index: usize, grab: P, z: f64 },
    TurnItem { index: usize },
    LiftItem { index: usize, off: f64 },
    MoveLight { index: usize, grab: P },
    LiftLight { index: usize, off: f64 },
    MoveOpening { index: usize },
    MoveStair { index: usize, grab: P, z: f64 },
    TurnStair { index: usize },
    MoveStash { index: usize, grab: P, z: f64 },
    MoveEntry { grab: P },
    TurnEntry,
    DrawWall { from: P },
    DrawRoom { from: P },
    /// What is cut out, from corner to corner.
    DrawHollow { from: P },
    /// A corner of what is cut out; `new`: one that comes out of the side after that corner.
    Knob { layer: Layer, index: usize, knob: usize, new: bool, at: [f32; 2] },
    MoveHollow { layer: Layer, index: usize, from: P },
    /// What is in hand goes there when the button is let go; the pointer turns it until then,
    /// about its middle.
    Put { at: P, middle: P },
    Arrive { at: P },
    Paint,
}

/// What an arrow or a ring does.
#[derive(Debug, Clone, PartialEq)]
pub enum Grip {
    Pull(Vec<usize>),
    Corner([i32; 2]),
    /// A corner of what is cut out, and the middle of the side after it.
    Knob(usize),
    Between(usize),
    MoveRoom(usize),
    Turn,
    Lift,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
    pub grip: Grip,
    pub at: [f64; 3],
    /// Which way its arrow points.
    pub way: P,
    pub size: f64,
}

impl Handle {
    /// Its middle, for the pointer.
    fn heart(&self) -> [f64; 3] {
        match self.grip {
            Grip::Lift => [self.at[0], self.at[1], self.at[2] + self.size * 0.5],
            Grip::MoveRoom(_) | Grip::Turn | Grip::Corner(_) | Grip::Knob(_) | Grip::Between(_) => self.at,
            _ => [self.at[0] + self.way[0] * self.size * 0.5, self.at[1] + self.way[1] * self.size * 0.5, self.at[2]],
        }
    }
}

fn flat(item: &[i32; 3]) -> P {
    p([item[0], item[1]])
}

impl Editor {
    /// How large something is drawn to look the same from everywhere.
    pub(super) fn size_at(&self, q: P) -> f64 {
        let e = self.eye();
        (geo::far(q, [e[0], e[1]]).hypot(e[2] - self.plane()) * 0.045).clamp(16.0, 240.0)
    }

    /// How near the pointer must be to a corner or a wall.
    pub(super) fn near(&self) -> f64 {
        (self.size_at(self.last.ray.and_then(|r| r.level(self.plane())).unwrap_or_default()) * 0.45).clamp(8.0, 40.0)
    }

    /// The arrows and rings of what is selected.
    pub(super) fn handles(&self) -> Vec<Handle> {
        let mut all = Vec::new();
        if self.tool != Tool::Select || !matches!(self.hold, Hold::No) {
            return all;
        }
        if let Some(Thing::Hollow { layer, index }) = self.chosen {
            return self.knobs(layer, index);
        }
        if self.under && !matches!(self.chosen, Some(Thing::Item(_) | Thing::Light(_))) {
            return all;
        }
        let plan = &self.plan;
        // Seen from above, an arrow that stands would only cover what it raises.
        let e = self.eye();
        let from_above = |q: P| geo::far(q, [e[0], e[1]]) < e[2] * 0.4;
        let mut arrow = |run: Vec<usize>, sign: f64| {
            let n = geo::mul(graph::normal(plan, &run), sign);
            let points: Vec<P> = run.iter().flat_map(|&i| [p(plan.walls[i].a), p(plan.walls[i].b)]).collect();
            let u = geo::left(n);
            let by = |q: &P| geo::dot(*q, u);
            let first = points.iter().copied().min_by(|a, b| by(a).total_cmp(&by(b))).unwrap_or_default();
            let last = points.iter().copied().max_by(|a, b| by(a).total_cmp(&by(b))).unwrap_or_default();
            let mid = geo::mul(geo::add(first, last), 0.5);
            let size = self.size_at(mid);
            let at = geo::add(mid, geo::mul(n, plan.walls[run[0]].thick as f64 * 0.5 + size * 0.25));
            let z = if self.down.get(run[0]).copied().unwrap_or(false) { super::pick::STUMP + 4.0 } else { 100.0 };
            all.push(Handle { grip: Grip::Pull(run), at: [at[0], at[1], z], way: n, size });
        };
        match self.chosen {
            Some(Thing::Wall { wall, .. }) => {
                arrow(vec![wall], 1.0);
                arrow(vec![wall], -1.0);
            }
            Some(Thing::Room(r)) => {
                let Some(c) = self.closed.get(r) else { return all };
                let mut seen: Vec<usize> = Vec::new();
                for &(i, left) in &c.sides {
                    // Not both sides of a wall that ends in the room.
                    if seen.contains(&i) || c.sides.contains(&(i, !left)) {
                        continue;
                    }
                    let run = graph::run(plan, &c.sides, i);
                    seen.extend(&run);
                    arrow(run, if left { -1.0 } else { 1.0 });
                }
                let q = p(c.middle());
                all.push(Handle { grip: Grip::MoveRoom(r), at: [q[0], q[1], 3.0], way: [0.0, 1.0], size: self.size_at(q) });
            }
            Some(Thing::Item(i)) => {
                let b = self.sizes.body(&plan.items[i]);
                let m = b.middle();
                let size = self.size_at(m);
                let hung = catalogue::find(plan.items[i].model).is_some_and(|o| o.place == Place::Wall);
                if !hung {
                    let front = geo::turned([0.0, -1.0], b.turn);
                    let q = geo::add(m, geo::mul(front, self.ring(&b)));
                    all.push(Handle { grip: Grip::Turn, at: [q[0], q[1], b.bottom() + 2.0], way: front, size });
                }
                if !from_above(m) {
                    all.push(Handle { grip: Grip::Lift, at: [m[0], m[1], b.top() + size * 0.15], way: [0.0, 1.0], size });
                }
            }
            Some(Thing::Light(i)) => {
                let l = &plan.lights[i];
                let q = flat(&l.at);
                if !from_above(q) {
                    all.push(Handle { grip: Grip::Lift, at: [q[0], q[1], l.at[2] as f64 + 18.0], way: [0.0, 1.0], size: self.size_at(q) });
                }
            }
            Some(Thing::Stair(i)) => {
                let b = Body::of_stair(&plan.stairs[i], stairs::rise(plan));
                let front = geo::turned([0.0, -1.0], b.turn);
                let q = geo::add(b.at, geo::mul(front, self.ring(&b)));
                all.push(Handle { grip: Grip::Turn, at: [q[0], q[1], 2.0], way: front, size: self.size_at(b.at) });
            }
            Some(Thing::Entry) => {
                let way = geo::turned([0.0, 1.0], plan.facing as f64);
                let q = geo::add(p(plan.entry), geo::mul(way, 60.0));
                all.push(Handle { grip: Grip::Turn, at: [q[0], q[1], 3.0], way, size: self.size_at(q) });
            }
            _ => {}
        }
        for at in self.corners() {
            let q = [at[0], at[1]];
            all.push(Handle { grip: Grip::Corner(geo::whole(q)), at, way: [0.0, 1.0], size: self.size_at(q) });
        }
        all
    }

    /// The radius of the ring an object is turned by.
    pub(super) fn ring(&self, b: &Body) -> f64 {
        let m = b.middle();
        geo::far(b.corners()[0], m) + self.size_at(m) * 0.5
    }

    pub(super) fn handle_at(&self, ray: &Ray) -> Option<Handle> {
        let miss = |h: &Handle| ray.misses(h.heart()) / h.size;
        // Those beside an object leave it to be taken itself, however small it is.
        let near = |h: &Handle| match h.grip {
            Grip::Turn | Grip::Lift => 0.36,
            Grip::Corner(_) | Grip::Knob(_) => 0.3,
            Grip::Between(_) => 0.22,
            _ => 0.55,
        };
        self.handles().into_iter().filter(|h| miss(h) < near(h)).min_by(|a, b| miss(a).total_cmp(&miss(b)))
    }

    /// What the player does with the pointer now.
    pub fn pointer(&mut self, now: Pointer) {
        // On the floor one is on, as on the ground.
        let now = Pointer { ray: now.ray.map(|r| r.over(self.base())), ..now };
        let was = std::mem::replace(&mut self.last, now);
        let floor = now.ray.and_then(|r| r.level(self.plane()));
        if now.wheel != 0 && now.ray.is_some() {
            self.camera.zoom(now.wheel, floor);
        }
        let pressed = now.right && !was.right || now.middle && !was.middle;
        if pressed && now.ray.is_some() && self.looks.is_none() {
            let pan = if now.right && now.mods.ctrl { floor } else { None };
            self.looks = Some(Looks { from: now.at, went: false, pan });
        }
        self.look(&was, &now, floor);
        self.lower();
        if now.left && !was.left {
            if let Some(ray) = now.ray {
                self.refused = None;
                self.press(&ray, now);
            }
        } else if now.left {
            if let Some(ray) = now.ray {
                self.drag(&ray, now);
            }
        } else if was.left {
            self.release(now);
        }
        if let (false, Some(ray)) = (now.left, now.ray) {
            self.hover(&ray, now.mods);
        } else if now.ray.is_none() && self.hold == Hold::No {
            (self.hover, self.ghost, self.start, self.mark) = (None, None, None, None);
            if !self.chain.is_empty() {
                (self.draft, self.measure) = (None, None);
            }
        }
    }

    /// Turns the view while a button that does is held, wherever the pointer goes.
    fn look(&mut self, was: &Pointer, now: &Pointer, floor: Option<P>) {
        let Some(mut l) = self.looks else { return };
        // Let go, it is for `release` to say what it was.
        let left = matches!(self.hold, Hold::Look { .. });
        if !(now.right || now.middle || left) {
            self.looks = None;
            if was.right && !l.went {
                // A click of the right button lets go, as Escape.
                self.cancel();
            }
            return;
        }
        l.went |= (now.at[0] - l.from[0]).hypot(now.at[1] - l.from[1]) >= STILL;
        self.looks = Some(l);
        let moved = [now.at[0] - was.at[0], now.at[1] - was.at[1]].map(|d| if d.is_finite() { d.clamp(-1.0, 1.0) } else { 0.0 });
        match (l.pan, floor) {
            _ if !l.went => {}
            (Some(held), Some(under)) => self.camera.drag(held, under),
            (Some(_), None) => {}
            (None, _) => self.camera.turn(moved[0], moved[1]),
        }
    }

    fn hit(&self, ray: &Ray, without: Without) -> Option<Hit> {
        self.scene().under(ray, without)
    }

    /// What a click at the pointer is for.
    fn meant(&self, ray: &Ray) -> Option<Hit> {
        let items = self.scene().items(ray);
        // One chosen by going through them can be dragged from there.
        let kept = self.through.filter(|i| self.chosen == Some(Thing::Item(*i))).and_then(|i| items.iter().find(|h| h.0 == i));
        kept.or(items.first()).map(|h| h.1).or_else(|| self.hit(ray, Without::default()))
    }

    /// The next object under the pointer after the one chosen.
    fn next(&mut self, ray: &Ray, index: usize) {
        let mut all: Vec<usize> = self.scene().items(ray).iter().map(|h| h.0).collect();
        all.sort_unstable();
        if let Some(at) = all.iter().position(|i| *i == index).filter(|_| all.len() > 1) {
            let next = all[(at + 1) % all.len()];
            (self.chosen, self.through) = (Some(Thing::Item(next)), Some(next));
        }
    }

    fn thing(hit: &Hit) -> Option<Thing> {
        Some(match hit.spot {
            Spot::Wall { wall, left, .. } => Thing::Wall { wall, left },
            Spot::Opening(i) => Thing::Opening(i),
            Spot::Item { index, .. } => Thing::Item(index),
            Spot::Light(i) => Thing::Light(i),
            Spot::Entry => Thing::Entry,
            Spot::Stair(i) => Thing::Stair(i),
            Spot::Stash(i) => Thing::Stash(i),
            Spot::Hollow { layer, index } => Thing::Hollow { layer, index },
            Spot::Floor { room } => Thing::Room(room?),
        })
    }

    fn hover(&mut self, ray: &Ray, mods: Mods) {
        (self.hover, self.start, self.ghost, self.mark) = (None, None, None, None);
        match self.tool {
            Tool::Cut => {
                self.mark = self.marked(ray, mods);
                self.refused = self.mark.and_then(|m| m.why).map(String::from);
            }
            Tool::Select | Tool::Pick => {
                if self.tool == Tool::Pick || self.handle_at(ray).is_none() {
                    self.hover = self.meant(ray).as_ref().and_then(Self::thing);
                }
            }
            Tool::Remove => {
                let hit = self.meant(ray);
                // A room is not for one blow.
                self.hover = hit.as_ref().and_then(Self::thing).filter(|t| !matches!(t, Thing::Room(_) | Thing::Entry));
            }
            Tool::Paint { on, .. } => self.hover = self.painted(ray, on, mods),
            Tool::Wall | Tool::Room { .. } => {
                let Some(q) = ray.level(self.plane()) else { return };
                match self.chain.last() {
                    Some(from) => self.draw(*from, q, mods),
                    None => self.start = Some(place::point(&self.plan, q, self.step_of(mods), self.near()).0),
                }
            }
            Tool::Hollow { .. } => self.start = ray.level(self.plane()).map(|q| self.hollow_from(q, mods)),
            Tool::Item { .. } | Tool::Light { .. } | Tool::Opening { .. } | Tool::Stair { .. } | Tool::Stash => self.ghost = self.offer(ray, None, mods),
            Tool::Entry => {
                self.start = ray.level(self.plane());
                let good = self.start.is_some_and(|q| self.scene().room(q).is_some());
                self.refused = (!good).then(|| OUT.into());
            }
        }
    }

    /// The wall or the room the brush is on.
    fn painted(&self, ray: &Ray, on: Face, mods: Mods) -> Option<Thing> {
        let on = if on == Face::Wall && mods.shift { Face::Walls } else { on };
        if matches!(on, Face::Leaf | Face::Frame) {
            let hit = self.hit(ray, Without { items: true, stairs: true, ..Without::default() })?;
            let Spot::Opening(i) = hit.spot else { return None };
            let kind = self.plan.openings.get(i)?.kind;
            return (kind == Hole::Door || kind == Hole::Window && on == Face::Frame).then_some(Thing::Opening(i));
        }
        let hit = self.hit(ray, Without { items: true, openings: true, stairs: on != Face::Floor, hollows: !matches!(on, Face::Ceiling | Face::Floor), ..Without::default() })?;
        let room = |side: (usize, bool)| self.closed.iter().position(|c| c.sides.contains(&side)).map(Thing::Room);
        match (hit.spot, on) {
            (Spot::Wall { wall, left, .. }, Face::Wall) => Some(Thing::Wall { wall, left }),
            (Spot::Wall { wall, left, .. }, _) => room((wall, left)),
            (Spot::Stair(i), Face::Floor) => Some(Thing::Stair(i)),
            (Spot::Hollow { layer: Layer::Void, .. }, _) => None,
            (Spot::Hollow { layer, index }, Face::Ceiling | Face::Floor) => Some(Thing::Hollow { layer, index }),
            (Spot::Floor { room }, Face::Walls | Face::Floor | Face::Ceiling) => room.map(Thing::Room),
            _ => None,
        }
    }

    /// Where what is in hand would go; `index`: the one of the plan that is moved.
    fn offer(&mut self, ray: &Ray, index: Option<usize>, mods: Mods) -> Option<InHand> {
        let (what, good) = match self.tool {
            Tool::Item { model } => {
                let item = Item { model, at: [0; 3], turn: self.turn };
                let q = self.before(ray)?;
                let (item, good) = self.seat(item, index, ray, q, mods);
                (Held::Item { index, item }, good)
            }
            Tool::Light { colour, power, reach } => {
                let q = ray.level(self.plane())?;
                let grid = self.step_of(mods);
                let q = geo::whole([geo::snap(q[0], grid), geo::snap(q[1], grid)]);
                let top = self.plan.ceiling_at(p(q));
                let z = (top - 30 + self.lift).clamp(0, top);
                let good = self.scene().room(p(q)).map(|_| ()).ok_or(OUT);
                (Held::Light { index, light: Light { at: [q[0], q[1], z], colour, power, reach } }, good)
            }
            Tool::Opening { hole, style, wide, high, sill, leaf, frame } => {
                let swing = (hole == Hole::Door).then_some(self.swing).flatten();
                let o = Opening { wall: 0, kind: hole, style, at: 0, wide, sill, high, leaf, frame, swing, shut: hole == Hole::Door && self.shut };
                let (opening, good) = self.hang(o, index, ray, mods)?;
                (Held::Opening { index, opening }, good)
            }
            Tool::Stair { flight, wide, ladder } => {
                let stair = Stair { at: [0; 2], turn: self.turn, flight, wide, finish: self.steps, ladder };
                let (stair, good) = self.stair_at(stair, index, self.before(ray)?, mods);
                (Held::Stair { index, stair }, good)
            }
            Tool::Stash => {
                let (stash, good) = self.stash_at(self.before(ray)?, mods);
                let good = if self.house.points() < MOST_STASHES { good } else { Err(MANY_STASHES) };
                (Held::Stash { index, stash }, good)
            }
            _ => return None,
        };
        self.refused = good.err().map(String::from);
        Some(InHand { what, good: good.is_ok() })
    }

    /// An opening on the wall under the pointer, or the nearest to it on the floor.
    fn hang(&self, o: Opening, index: Option<usize>, ray: &Ray, mods: Mods) -> Option<(Opening, Result<(), graph::Why>)> {
        let (wall, s) = self.wall_at(ray)?;
        let s = self.on_wall(wall, s, mods);
        let high = o.high.min(self.plan.height);
        let o = Opening { wall, high, sill: if o.kind == Hole::Window { o.sill.min(self.plan.height - high) } else { 0 }, ..o };
        match place::slot(&self.plan, wall, s, o.wide, index) {
            Some(at) => Some((Opening { at, ..o }, Ok(()))),
            None => Some((Opening { at: s as i32, ..o }, Err(FULL_WALL))),
        }
    }

    /// The floor under the pointer; when it is on a wall that stands, just before that.
    fn before(&self, ray: &Ray) -> Option<P> {
        match self.scene().wall(ray) {
            Some((_, Spot::Wall { wall, left, along, high })) if high > super::pick::STUMP + 0.5 => {
                let w = &self.plan.walls[wall];
                let u = geo::unit(geo::sub(p(w.b), p(w.a)));
                let out = geo::mul(place::inward(w, left), w.thick as f64 * 0.5 + 1.0);
                Some(geo::add(p(w.a), geo::add(geo::mul(u, along), out)))
            }
            _ => ray.level(self.plane()),
        }
    }

    fn stash_at(&self, q: P, mods: Mods) -> (Stash, Result<(), graph::Why>) {
        let grid = self.step_of(mods);
        let at = geo::whole([geo::snap(q[0], grid), geo::snap(q[1], grid)]);
        (Stash { at }, self.scene().room(p(at)).map(|_| ()).ok_or(OUT))
    }

    fn stair_at(&self, stair: Stair, index: Option<usize>, q: P, mods: Mods) -> (Stair, Result<(), graph::Why>) {
        stairs::seat(&self.house, self.at, &self.plan, &self.closed, &self.sizes, stair, index, q, self.step_of(mods), mods.alt)
    }

    /// The storey with another turn, flight, width or finish of its stairs.
    pub(super) fn stair_as(&self, index: usize, set: Set) -> Result<Plan, String> {
        let new = change::set(&self.plan, &self.closed, &self.sizes, Some(Thing::Stair(index)), set)?;
        if !matches!(set, Set::Floor { .. }) {
            stairs::allowed(&self.house, self.at, &self.plan, &self.closed, &self.sizes, &new.stairs[index], Some(index))?;
        }
        Ok(new)
    }

    /// The wall something hangs on, by its side towards it.
    fn hangs_on(&self, item: &Item) -> Option<(usize, bool)> {
        let q = flat(&item.at);
        let far = |&(i, left): &(usize, bool)| {
            let w = &self.plan.walls[i];
            let off = geo::dot(geo::sub(q, p(w.a)), place::inward(w, left)) - w.thick as f64 * 0.5;
            (off > -2.0).then(|| geo::away(p(w.a), p(w.b), q))
        };
        let sides = self.closed.iter().flat_map(|c| &c.sides).filter_map(|s| far(s).map(|f| (f, *s)));
        sides.filter(|s| s.0 < 80.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1)
    }

    /// The turn the player gave an object: from the wall it hangs on, when it hangs on one.
    pub(super) fn own_turn(&self, item: &Item) -> i32 {
        if catalogue::find(item.model).is_none_or(|o| o.place != Place::Wall) {
            return item.turn;
        }
        let back = self.hangs_on(item).map(|(i, left)| place::back_to(place::inward(&self.plan.walls[i], left)).round());
        back.map_or(0, |b| geo::round_turn(item.turn as f64 - b) as i32)
    }

    /// The middle an object turns about.
    fn pivot(&self, index: usize) -> P {
        let item = &self.plan.items[index];
        self.pivot.filter(|(was, _)| was == item).map_or_else(|| self.sizes.body(item).middle(), |(_, m)| m)
    }

    /// An object turned about `middle`, that of its box, and out of the walls, unless it was
    /// already in one.
    fn spun(&self, was: &Item, middle: P, turn: f64) -> Item {
        let own = self.sizes.body(was);
        let mut b = Body { turn: geo::round_turn(turn).round(), ..own };
        b.put(middle);
        let ceiling = catalogue::find(was.model).is_some_and(|o| o.place == Place::Ceiling);
        if let (false, Some(r)) = (ceiling, change::room_near(&self.plan, &self.closed, middle)) {
            let out = |b: Body| place::clear(&self.plan, &self.closed[r], b);
            if geo::far(out(own).at, own.at) < 1.0 {
                b = out(b);
            }
        }
        let at = geo::whole(b.at);
        Item { at: [at[0], at[1], was.at[2]], turn: b.turn as i32, ..*was }
    }

    /// The storey with an object turned so; `last`: it is to be kept, and turns on about the same
    /// middle.
    pub(super) fn turned(&mut self, index: usize, to: i32, last: bool) -> Plan {
        let middle = self.pivot(index);
        let item = self.spun(&self.plan.items[index], middle, to as f64);
        let mut new = self.plan.clone();
        change::item_to(&mut new, index, item);
        if last {
            self.pivot = Some((item, middle));
        }
        new
    }

    /// The objects of the storey but the one in hand.
    fn others(&self, index: Option<usize>) -> Vec<Body> {
        let all = self.plan.items.iter().enumerate().filter(|(i, _)| Some(*i) != index);
        all.map(|(_, item)| self.sizes.body(item)).collect()
    }

    /// Whether another object is in its box, so that a click can be for either.
    pub(super) fn covered(&self, index: usize) -> bool {
        let Some(b) = self.plan.items.get(index).map(|i| self.sizes.body(i)) else { return false };
        let over = |o: &Body| b.bottom().max(o.bottom()) + 2.0 < b.top().min(o.top()) && geo::deep(&b.corners(), &o.corners()) > 5.0;
        self.others(Some(index)).iter().any(over)
    }

    /// Beside another that hangs on the same side of a wall: how far along it, and how high its
    /// middle is when that is near. `half`: of what is in hand, along the wall and high.
    fn hung(&self, index: Option<usize>, side: (usize, bool), s: f64, middle: f64, half: [f64; 2]) -> Option<(f64, f64)> {
        const NEAR: f64 = 15.0;
        let w = &self.plan.walls[side.0];
        let (a, b) = (p(w.a), p(w.b));
        let u = geo::unit(geo::sub(b, a));
        let hangs = |i: &Item| catalogue::find(i.model).is_some_and(|o| o.place == Place::Wall) && self.hangs_on(i) == Some(side);
        let all = self.plan.items.iter().enumerate().filter(|(i, item)| Some(*i) != index && hangs(item));
        let beside = all.filter_map(|(_, item)| {
            let o = self.sizes.body(item);
            let at = geo::along(a, b, o.middle()).0;
            let full = half[0] + o.half_along(u);
            let to = if s < at { at - full } else { at + full };
            let its = (o.bottom() + o.top()) * 0.5;
            let level = (middle - its).abs() < half[1] + (o.top() - o.bottom()) * 0.5;
            (level && (to - s).abs() <= NEAR).then(|| (to, if (middle - its).abs() <= NEAR { its } else { middle }))
        });
        beside.min_by(|x, y| (x.0 - s).abs().total_cmp(&(y.0 - s).abs()))
    }

    /// An object with its middle where the pointer is, put down as its kind is, its turn being the
    /// player's own. `q`: on the floor, for what stands.
    fn seat(&self, item: Item, index: Option<usize>, ray: &Ray, q: P, mods: Mods) -> (Item, Result<(), graph::Why>) {
        let scene = self.scene();
        let height = self.plan.height as f64;
        let kind = catalogue::find(item.model).map_or(Place::Floor, |o| o.place);
        let grid = self.step_of(mods);
        let mut b = self.sizes.body(&item);
        let mut good = Ok(());
        // From its point up to its foot.
        let foot = b.size.min[2] as f64;
        match kind {
            Place::Floor | Place::Small => {
                let on = self.hit(ray, Without { item: index, openings: true, marks: true, ..Without::default() });
                let mut low = 0.0;
                b.put(q);
                b.z = self.lift as f64 - foot;
                if let (Place::Small, Some(Hit { spot: Spot::Item { top: true, index: under }, at })) = (kind, on) {
                    low = scene.sizes.body(&self.plan.items[under]).top();
                    let fine = if mods.alt { 0 } else { 5 };
                    b.put([geo::snap(at[0], fine), geo::snap(at[1], fine)]);
                } else if mods.alt {
                } else if let Some(r) = change::room_near(&self.plan, &self.closed, q) {
                    let small = if kind == Place::Small { grid.min(10) } else { grid };
                    b = place::stand(&self.plan, &self.closed[r], b, q, small, !self.by_hand && kind == Place::Floor, &self.others(index));
                }
                if scene.room(b.middle()).is_none() {
                    good = Err(OUT);
                } else if low == 0.0 {
                    good = stairs::stands(&self.house, self.at, &self.plan, &b.corners());
                }
                b.z = low - foot + self.lift as f64;
            }
            Place::Ceiling => {
                b.put([geo::snap(q[0], grid), geo::snap(q[1], grid)]);
                b.z = f64::from(self.plan.ceiling_at(b.middle())) - b.size.max[2] as f64 + self.lift.min(0) as f64;
                if scene.room(b.middle()).is_none() {
                    good = Err(OUT);
                }
            }
            Place::Wall => {
                let hit = match scene.wall(ray) {
                    Some((_, Spot::Wall { wall, left, along, high })) => Some((wall, left, along, (high > super::pick::STUMP + 0.5 && high < height - 0.5).then_some(high))),
                    _ => self.closed.iter().flat_map(|c| &c.sides).find_map(|&(i, left)| {
                        let w = &self.plan.walls[i];
                        let off = geo::dot(geo::sub(q, p(w.a)), place::inward(w, left));
                        (geo::away(p(w.a), p(w.b), q) < 80.0 && off > 0.0).then(|| (i, left, geo::along(p(w.a), p(w.b), q).0, None))
                    }),
                };
                match hit {
                    None => (b.at, b.z, good) = (q, EYES, Err("à poser sur un mur")),
                    Some((i, left, s, high)) => {
                        let w = &self.plan.walls[i];
                        let n = place::inward(w, left);
                        b.turn = geo::round_turn(place::back_to(n).round() + b.turn);
                        let u = geo::unit(geo::sub(p(w.b), p(w.a)));
                        let half = b.half_along(u).min(w.length() as f64 * 0.5);
                        let (low, top) = (b.size.min[2] as f64, b.size.max[2] as f64);
                        let middle = geo::snap(high.unwrap_or(EYES), if mods.alt { 1 } else { 5 }) + self.lift as f64;
                        let beside = if mods.alt { None } else { self.hung(index, (i, left), s, middle, [half, (top - low) * 0.5]) };
                        let (s, middle) = beside.unwrap_or((geo::snap(s, grid), middle));
                        let s = s.clamp(half, w.length() as f64 - half);
                        let out = w.thick as f64 * 0.5 + b.half_along(n);
                        b.put(geo::add(p(w.a), geo::add(geo::mul(u, s), geo::mul(n, out))));
                        b.z = (middle - (low + top) * 0.5).min(height - top).max(-low);
                        if !self.closed.iter().any(|c| c.sides.contains(&(i, left))) {
                            good = Err(OUT);
                        }
                    }
                }
            }
        }
        let at = geo::whole(b.at);
        let z = b.z.round() as i32;
        if good.is_ok() && !(0..=self.plan.top()).contains(&z) {
            good = Err("trop haut ou trop bas");
        }
        (Item { model: item.model, at: [at[0], at[1], z.clamp(0, self.plan.top())], turn: geo::round_turn(b.turn).round() as i32 }, good)
    }

    fn press(&mut self, ray: &Ray, now: Pointer) {
        let mods = now.mods;
        self.draft = None;
        let handle = self.handle_at(ray);
        (self.hold, self.corner, self.knob) = (Hold::Still, None, None);
        let grid = self.step_of(mods);
        match self.tool {
            Tool::Cut => match self.marked(ray, mods) {
                Some(mark) => self.cut(mark),
                None => self.view_by(None, now),
            },
            Tool::Select => {
                if let Some(h) = handle {
                    self.grip(&h, ray, now);
                    return;
                }
                let hit = self.meant(ray);
                let what = hit.as_ref().and_then(Self::thing);
                self.again = what.is_some() && what == self.chosen;
                let again = match (what, self.chosen) {
                    (Some(Thing::Wall { wall: a, .. }), Some(Thing::Wall { wall: b, .. })) => a == b,
                    // A room goes by its own handle.
                    (Some(Thing::Wall { .. } | Thing::Room(_)), _) => false,
                    // One can be as large as a room: the view turns there as well.
                    (Some(Thing::Hollow { .. }), _) => self.again,
                    _ => true,
                };
                if let (Some(what), Some(hit), true) = (what, hit, again) {
                    self.chosen = Some(what);
                    self.hold = Hold::Maybe { what, at: now.at, hit: hit.at };
                } else {
                    self.view_by(what, now);
                }
            }
            Tool::Wall | Tool::Room { .. } => {
                let Some(q) = ray.level(self.plane()) else { return };
                if let Some(from) = self.chain.last().copied() {
                    self.hold = Hold::DrawWall { from };
                    self.draw(from, q, mods);
                    return;
                }
                let from = place::point(&self.plan, q, grid, self.near()).0;
                self.start = Some(from);
                let room = matches!(self.tool, Tool::Room { .. }) && !mods.shift;
                self.hold = if room { Hold::DrawRoom { from } } else { Hold::DrawWall { from } };
            }
            Tool::Hollow { .. } => {
                let Some(q) = ray.level(self.plane()) else { return };
                let from = self.hollow_from(q, mods);
                self.start = Some(from);
                self.hold = Hold::DrawHollow { from };
            }
            Tool::Remove => {
                self.hover(ray, mods);
                if let Some(t) = self.hover {
                    self.take_away(t);
                    self.hold = Hold::Still;
                } else {
                    self.view_by(None, now);
                }
            }
            Tool::Paint { .. } => {
                self.hold = Hold::Paint;
                self.stroke(ray, mods);
            }
            Tool::Item { .. } | Tool::Light { .. } | Tool::Opening { .. } | Tool::Stair { .. } | Tool::Stash => {
                self.ghost = self.offer(ray, None, mods);
                let at = ray.level(self.plane()).unwrap_or_default();
                let middle = if let Some(InHand { what: Held::Item { item, .. }, .. }) = self.ghost { self.sizes.body(&item).middle() } else { at };
                self.hold = Hold::Put { at, middle };
            }
            Tool::Entry => {
                if let Some(q) = ray.level(self.plane()) {
                    let at = [geo::snap(q[0], grid), geo::snap(q[1], grid)];
                    self.hold = Hold::Arrive { at };
                    self.arrive(at, self.plan.facing);
                }
            }
            Tool::Pick => self.pick(ray),
        }
    }

    /// The view goes with the pointer; let go where it was pressed, that is selected.
    fn view_by(&mut self, what: Option<Thing>, now: Pointer) {
        self.hold = Hold::Look { what };
        self.looks.get_or_insert(Looks { from: now.at, went: false, pan: None });
    }

    /// The eyedropper: in hand, the same as what is there.
    fn pick(&mut self, ray: &Ray) {
        let Some(hit) = self.meant(ray) else { return };
        let plan = &self.plan;
        match hit.spot {
            Spot::Item { index, .. } => {
                self.chosen = Some(Thing::Item(index));
                self.duplicate();
            }
            Spot::Opening(i) => {
                self.chosen = Some(Thing::Opening(i));
                self.duplicate();
            }
            Spot::Light(i) => {
                self.chosen = Some(Thing::Light(i));
                self.duplicate();
            }
            Spot::Stair(i) => {
                self.chosen = Some(Thing::Stair(i));
                self.duplicate();
            }
            Spot::Stash(_) => self.take(Tool::Stash),
            Spot::Hollow { layer: layer @ (Layer::Ceiling | Layer::Zone), index } => {
                let Coat { finish, turn } = self.coat_of(plan, layer, &plan.hollows(layer)[index]);
                self.take(Tool::Paint { on: if layer == Layer::Zone { Face::Floor } else { Face::Ceiling }, finish, turn });
            }
            Spot::Wall { wall, left, .. } => {
                let Coat { finish, turn } = plan.walls[wall].coat(left);
                self.take(Tool::Paint { on: Face::Wall, finish, turn });
            }
            Spot::Floor { room: Some(r) } => {
                let of = if self.under { Face::Ceiling } else { Face::Floor };
                if let Some((finish, turn)) = plan.rooms.get(r).map(|r| if self.under { (r.ceiling, r.ceiling_turn) } else { (r.floor, r.floor_turn) }) {
                    self.take(Tool::Paint { on: of, finish, turn });
                }
            }
            _ => {}
        }
        self.hold = Hold::Still;
    }

    fn grip(&mut self, h: &Handle, ray: &Ray, now: Pointer) {
        let level = |z: f64| ray.level(z);
        self.hold = match (&h.grip, self.chosen) {
            (Grip::Pull(run), _) => Hold::Pull { run: run.clone(), by: 0.0, from: level(h.at[2]).unwrap_or([h.at[0], h.at[1]]), z: h.at[2] },
            (Grip::Corner(corner), _) => {
                self.corner = Some(*corner);
                Hold::Corner { corner: *corner, to: *corner, z: h.at[2], at: now.at }
            }
            (Grip::Knob(knob) | Grip::Between(knob), Some(Thing::Hollow { layer, index })) => {
                let new = matches!(h.grip, Grip::Between(_));
                self.knob = Some(*knob).filter(|_| !new);
                Hold::Knob { layer, index, knob: *knob, new, at: now.at }
            }
            (Grip::MoveRoom(room), _) => Hold::MoveRoom { room: *room, from: level(0.0).unwrap_or([h.at[0], h.at[1]]), by: [0; 2] },
            (Grip::Turn, Some(Thing::Item(index))) => Hold::TurnItem { index },
            (Grip::Turn, Some(Thing::Stair(index))) => Hold::TurnStair { index },
            (Grip::Turn, _) => Hold::TurnEntry,
            (Grip::Lift, Some(Thing::Item(index))) => {
                let i = &self.plan.items[index];
                Hold::LiftItem { index, off: i.at[2] as f64 - ray.height(flat(&i.at)).unwrap_or(h.at[2]) }
            }
            (Grip::Lift, Some(Thing::Light(index))) => {
                let l = &self.plan.lights[index];
                Hold::LiftLight { index, off: l.at[2] as f64 - ray.height(flat(&l.at)).unwrap_or(h.at[2]) }
            }
            _ => Hold::Still,
        };
    }

    /// The plan as it would be, when it can be.
    pub(super) fn would(&mut self, new: Result<Plan, graph::Why>) {
        match new.map_err(String::from).and_then(|n| self.allowed(&n).map(|h| (n, h))) {
            Ok((n, h)) => {
                self.sketch(n, h);
                self.refused = None;
            }
            Err(why) => (self.draft, self.refused) = (None, Some(why)),
        }
    }

    fn arrive(&mut self, at: P, facing: i32) {
        let entry = geo::whole(at);
        let new = if self.scene().room(p(entry)).is_some() { Ok(Plan { entry, facing, ..self.plan.clone() }) } else { Err(OUT) };
        self.would(new);
    }

    fn stroke(&mut self, ray: &Ray, mods: Mods) {
        let Tool::Paint { on, finish, turn } = self.tool else { return };
        let dab = Dab { finish: Some(finish), turn: Some(turn) };
        self.hover = self.painted(ray, on, mods);
        let on = if on == Face::Wall && mods.shift { Face::Walls } else { on };
        let mut new = self.draft.as_ref().map_or(&self.plan, |d| &d.floor).clone();
        let (side, room) = match self.hover {
            Some(Thing::Wall { wall, left }) => (Some((wall, left)), None),
            Some(Thing::Room(r)) => (None, Some(r)),
            Some(Thing::Hollow { layer, index }) => {
                dab.on_hollow(&mut new.hollows_mut(layer)[index], Coat::default());
                return self.would(Ok(new));
            }
            Some(Thing::Stair(i)) => {
                new.stairs[i].finish = finish;
                return self.would(Ok(new));
            }
            Some(Thing::Opening(i)) => {
                if change::dress(&mut new, i, on, finish).is_ok() {
                    self.would(Ok(new));
                }
                return;
            }
            _ => return,
        };
        if change::paint(&mut new, &self.closed, on, dab, side, room).is_ok() {
            self.would(Ok(new));
        }
    }

    fn drag(&mut self, ray: &Ray, now: Pointer) {
        let mods = now.mods;
        let grid = self.step_of(mods);
        let floor = ray.level(self.plane());
        match self.hold.clone() {
            Hold::No | Hold::Still | Hold::Look { .. } => {}
            Hold::Maybe { what, at, hit: [x, y, z] } => {
                let hit = [x, y];
                if (now.at[0] - at[0]).hypot(now.at[1] - at[1]) < STILL {
                    return;
                }
                self.hold = match what {
                    Thing::Item(index) => {
                        let i = &self.plan.items[index];
                        // Once placed it only turns when the player turns it.
                        (self.turn, self.by_hand, self.lift) = (self.own_turn(i), true, 0);
                        // Something standing in the middle of nowhere keeps the height it was given.
                        if catalogue::find(i.model).is_none_or(|o| o.place == Place::Floor) {
                            self.lift = self.sizes.body(i).bottom().round() as i32;
                        }
                        Hold::MoveItem { index, grab: geo::sub(self.sizes.body(i).middle(), hit), z }
                    }
                    Thing::Light(index) => Hold::MoveLight { index, grab: [0.0; 2] },
                    Thing::Opening(index) => Hold::MoveOpening { index },
                    Thing::Stair(index) => {
                        self.turn = self.plan.stairs[index].turn;
                        Hold::MoveStair { index, grab: geo::sub(p(self.plan.stairs[index].at), hit), z }
                    }
                    Thing::Stash(index) => Hold::MoveStash { index, grab: geo::sub(p(self.plan.stashes[index].at), hit), z },
                    Thing::Entry => Hold::MoveEntry { grab: geo::sub(p(self.plan.entry), hit) },
                    Thing::Wall { wall, .. } => Hold::Pull { run: vec![wall], by: 0.0, from: floor.unwrap_or(hit), z: 0.0 },
                    Thing::Hollow { layer, index } => Hold::MoveHollow { layer, index, from: hit },
                    Thing::Room(_) => Hold::Still,
                };
                self.drag(ray, now);
            }
            Hold::Pull { run, by, from, z } => {
                if let Some(q) = ray.level(z) {
                    self.pull(&run, by, geo::sub(q, from), mods);
                }
            }
            Hold::Corner { corner, z, at, to } => {
                // A click only picks it.
                let still = corner == to && (now.at[0] - at[0]).hypot(now.at[1] - at[1]) < STILL;
                if let (false, Some(q)) = (still, ray.level(z)) {
                    self.swing(corner, q, mods);
                }
            }
            Hold::DrawHollow { from } => {
                let Some(q) = floor else { return };
                let still = geo::far(q, from) < 5.0;
                (self.start, self.tried) = (Some(from), None);
                if still {
                    (self.draft, self.refused) = (None, None);
                    return;
                }
                let made = self.cut_out(from, q, mods);
                self.would(made);
            }
            Hold::Knob { layer, index, knob, new, at } => {
                let still = self.tried.is_none() && (now.at[0] - at[0]).hypot(now.at[1] - at[1]) < STILL;
                if let (false, Some(q)) = (still, floor) {
                    self.pull_knob(layer, index, knob, new, q, mods);
                }
            }
            Hold::MoveHollow { layer, index, from } => {
                if let Some(q) = floor {
                    self.move_hollow(layer, index, geo::sub(q, from), mods);
                }
            }
            Hold::MoveRoom { room, from, .. } => {
                let Some(q) = floor else { return };
                let d = geo::sub(q, from);
                let by = geo::whole([geo::snap(d[0], grid), geo::snap(d[1], grid)]);
                self.hold = Hold::MoveRoom { room, from, by };
                self.measure = Some(overlay::metres(geo::len(p(by))));
                self.would(graph::move_room(&self.plan, room, by));
            }
            Hold::MoveItem { index, grab, z } => {
                let was = self.plan.items[index];
                let q = ray.level(z).map(|q| geo::add(q, grab)).filter(|q| self.scene().room(*q).is_some());
                // Past a wall, it stays before it.
                let Some(q) = q.or_else(|| self.before(ray)) else { return };
                let item = Item { turn: self.turn, ..was };
                let (item, good) = self.seat(item, Some(index), ray, q, mods);
                self.ghost = Some(InHand { what: Held::Item { index: Some(index), item }, good: good.is_ok() });
                let mut new = self.plan.clone();
                change::item_to(&mut new, index, item);
                self.would(good.map(|()| new));
            }
            Hold::TurnItem { index } => {
                let was = self.plan.items[index];
                let q = self.pivot(index);
                let Some(to) = ray.level(self.sizes.body(&was).bottom().max(0.0)).filter(|to| geo::far(*to, q) > 3.0) else { return };
                let d = geo::sub(to, q);
                // The front, that looks down the plan when it is not turned, follows the pointer.
                let new = self.turned(index, place::turn(d[0].atan2(-d[1]).to_degrees(), mods.alt), false);
                let item = new.items[index];
                self.measure = Some(overlay::degrees(item.turn as f64));
                self.ghost = Some(InHand { what: Held::Item { index: Some(index), item }, good: true });
                self.would(Ok(new));
            }
            Hold::LiftItem { index, off } => {
                let was = self.plan.items[index];
                let Some(z) = ray.height(flat(&was.at)) else { return };
                let foot = self.sizes.body(&was).size.min[2] as f64;
                let low = geo::snap(z + off + foot, if mods.alt { 1 } else { 5 }).max(0.0);
                let z = ((low - foot).round() as i32).clamp(0, self.plan.top());
                let item = Item { at: [was.at[0], was.at[1], z], ..was };
                self.measure = Some(overlay::metres(low));
                self.ghost = Some(InHand { what: Held::Item { index: Some(index), item }, good: true });
                let mut new = self.plan.clone();
                change::item_to(&mut new, index, item);
                self.would(Ok(new));
            }
            Hold::MoveLight { index, .. } | Hold::LiftLight { index, .. } => {
                let mut light = self.plan.lights[index];
                if let Hold::LiftLight { off, .. } = self.hold {
                    let Some(z) = ray.height(flat(&light.at)) else { return };
                    light.at[2] = (geo::snap(z + off, if mods.alt { 1 } else { 5 }) as i32).clamp(0, self.plan.ceiling_at(flat(&light.at)));
                    self.measure = Some(overlay::metres(light.at[2] as f64));
                } else {
                    let Some(q) = ray.level(light.at[2] as f64).or(floor) else { return };
                    let q = geo::whole([geo::snap(q[0], grid), geo::snap(q[1], grid)]);
                    light.at = [q[0], q[1], light.at[2].min(self.plan.ceiling_at(p(q)))];
                }
                let good = self.scene().room(flat(&light.at)).is_some();
                self.ghost = Some(InHand { what: Held::Light { index: Some(index), light }, good });
                let mut new = self.plan.clone();
                new.lights[index] = light;
                self.would(if good { Ok(new) } else { Err(OUT) });
            }
            Hold::MoveOpening { index } => {
                let Some((opening, good)) = self.hang(self.plan.openings[index], Some(index), ray, mods) else { return };
                self.ghost = Some(InHand { what: Held::Opening { index: Some(index), opening }, good: good.is_ok() });
                let mut new = self.plan.clone();
                new.openings[index] = opening;
                self.would(good.map(|()| new));
            }
            Hold::MoveStair { index, grab, z } => {
                let Some(q) = ray.level(z).or(floor) else { return };
                let stair = Stair { turn: self.turn, ..self.plan.stairs[index] };
                let (stair, good) = self.stair_at(stair, Some(index), geo::add(q, grab), mods);
                self.ghost = Some(InHand { what: Held::Stair { index: Some(index), stair }, good: good.is_ok() });
                let mut new = self.plan.clone();
                new.stairs[index] = stair;
                self.would(good.map(|()| new));
            }
            Hold::TurnStair { index } => {
                let was = self.plan.stairs[index];
                let Some(d) = floor.map(|q| geo::sub(q, p(was.at))).filter(|d| geo::len(*d) > 25.0) else { return };
                let step = if mods.alt { 15.0 } else { 90.0 };
                let to = geo::round_turn((d[0].atan2(-d[1]).to_degrees() / step).round() * step) as i32;
                let new = self.stair_as(index, Set::Turn { to });
                let stair = new.as_ref().map_or(Stair { turn: to, ..was }, |n| n.stairs[index]);
                self.measure = Some(overlay::degrees(to as f64));
                self.ghost = Some(InHand { what: Held::Stair { index: Some(index), stair }, good: new.is_ok() });
                match new {
                    Ok(n) => self.would(Ok(n)),
                    Err(why) => (self.draft, self.refused) = (None, Some(why)),
                }
            }
            Hold::MoveStash { index, grab, z } => {
                let Some(q) = ray.level(z) else { return };
                let (stash, good) = self.stash_at(geo::add(q, grab), mods);
                self.ghost = Some(InHand { what: Held::Stash { index: Some(index), stash }, good: good.is_ok() });
                let mut new = self.plan.clone();
                new.stashes[index] = stash;
                self.would(good.map(|()| new));
            }
            Hold::MoveEntry { grab } => {
                if let Some(q) = floor {
                    let q = geo::add(q, grab);
                    self.arrive([geo::snap(q[0], grid), geo::snap(q[1], grid)], self.plan.facing);
                }
            }
            Hold::TurnEntry | Hold::Arrive { .. } => {
                let at = if let Hold::Arrive { at } = self.hold { at } else { p(self.plan.entry) };
                let Some(d) = floor.map(|q| geo::sub(q, at)).filter(|d| geo::len(*d) > 25.0) else { return };
                self.arrive(at, place::turn((-d[0]).atan2(d[1]).to_degrees(), mods.alt));
            }
            Hold::DrawWall { from } => {
                if let Some(q) = floor {
                    self.draw(from, q, mods);
                }
            }
            Hold::DrawRoom { from } => {
                let Some(q) = floor else { return };
                let to = place::point(&self.plan, q, grid, self.near()).0;
                self.start = Some(to);
                let size = geo::sub(to, from);
                let (wide, deep) = (size[0].abs(), size[1].abs());
                self.measure = Some(format!("{} × {}", overlay::metres(wide), overlay::metres(deep)));
                if wide < 1.0 && deep < 1.0 {
                    (self.draft, self.refused) = (None, None);
                    return;
                }
                let made = if wide < SMALLEST || deep < SMALLEST { Err("cette pièce serait trop petite") } else { self.with_room(from, to) };
                self.would(made);
            }
            Hold::Put { at, middle } => {
                if matches!(self.tool, Tool::Opening { .. } | Tool::Stair { .. }) {
                    self.ghost = self.offer(ray, None, mods);
                } else if let (Some(InHand { what: Held::Item { index, item }, good }), Some(q)) = (self.ghost, floor) {
                    // Turned towards the pointer, once it is away.
                    let d = geo::sub(q, at);
                    let hung = catalogue::find(item.model).is_some_and(|o| o.place == Place::Wall);
                    if geo::len(d) > 30.0 && !hung {
                        let item = self.spun(&item, middle, place::turn(d[0].atan2(-d[1]).to_degrees(), mods.alt) as f64);
                        (self.turn, self.by_hand) = (item.turn, true);
                        self.measure = Some(overlay::degrees(item.turn as f64));
                        self.ghost = Some(InHand { what: Held::Item { index, item }, good });
                    }
                }
            }
            Hold::Paint => self.stroke(ray, mods),
        }
    }

    fn with_room(&self, from: P, to: P) -> Result<Plan, graph::Why> {
        let (x0, x1) = (from[0].min(to[0]), from[0].max(to[0]));
        let (y0, y1) = (from[1].min(to[1]), from[1].max(to[1]));
        let c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let mut new = self.plan.clone();
        for i in 0..4 {
            graph::insert(&mut new, wall(c[i], c[(i + 1) % 4]), &[])?;
        }
        let mut new = self.settled(new);
        if let Tool::Room { is } = self.tool {
            // Those that were not there, within what was drawn.
            let rooms = closed(&new.walls);
            for (i, c) in rooms.iter().enumerate() {
                let q = p(c.middle());
                let within = (x0..=x1).contains(&q[0]) && (y0..=y1).contains(&q[1]);
                if is != Use::Other && within && !self.closed.iter().any(|o| o.has(q) && (o.area - c.area).abs() < 1.0) {
                    change::wear(&mut new, &rooms, i, &LOOKS[about(is).look])?;
                    new.rooms[i].is = is;
                }
            }
        }
        Ok(new)
    }

    /// The room there is for what the room in hand is for.
    fn is_for(&mut self, q: P) {
        let Tool::Room { is } = self.tool else { return };
        let Some(r) = self.scene().room(q).filter(|_| is != Use::Other) else { return };
        let mut new = self.plan.clone();
        new.rooms[r].is = is;
        self.keep(new);
    }

    /// The sides of walls the brush covers there.
    pub(super) fn coat(&self, t: Thing) -> Vec<(usize, bool)> {
        match t {
            Thing::Wall { wall, left } => change::seen(&self.plan, &self.closed, (wall, left)),
            Thing::Room(r) => self.closed.get(r).map(|c| c.sides.clone()).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Pulls a run of walls towards where the pointer went, as far as it can go.
    fn pull(&mut self, run: &[usize], by: f64, moved: P, mods: Mods) {
        let n = graph::normal(&self.plan, run);
        let grid = self.step_of(mods);
        let here = geo::dot(p(self.plan.walls[run[0]].a), n);
        let want = geo::dot(moved, n);
        let straight = n[0].abs() < 0.01 || n[1].abs() < 0.01;
        // Its line on the grid; one that slants goes by steps of the grid.
        let mut to = if straight { geo::snap(here + want, grid) - here } else { geo::snap(want, grid) };
        if !mods.alt {
            // Level with another wall.
            let level = (self.plan.walls.iter().enumerate())
                .filter(|(i, w)| !run.contains(i) && geo::cross(geo::unit(geo::sub(p(w.b), p(w.a))), geo::left(n)).abs() < 0.01)
                .map(|(_, w)| geo::dot(p(w.a), n) - here)
                .filter(|d| (d - want).abs() < 14.0)
                .min_by(|a, b| (a - want).abs().total_cmp(&(b - want).abs()));
            to = level.unwrap_or(to);
        }
        let to = to.clamp(-6_000.0, 6_000.0);
        let step = f64::from(if grid > 1 { grid } else { 5 });
        let (mut at, mut good, mut why) = (by, by, None);
        // Step by step: what is in the way is not jumped over.
        while (to - at).abs() > 1e-6 {
            at += (to - at).clamp(-step, step);
            let new = if at.abs() < 1e-6 { Ok(self.plan.clone()) } else { graph::pull(&self.plan, &self.sizes, run, at) };
            match new {
                Ok(new) => match self.allowed(&new) {
                    Ok(house) => {
                        self.sketch(new, house);
                        (good, why) = (at, None);
                    }
                    Err(w) => why = Some(w),
                },
                Err(Why::Not(w)) => why = Some(w.into()),
                Err(Why::Stop(w)) => {
                    why = Some(w.into());
                    break;
                }
            }
        }
        if let Hold::Pull { by, .. } = &mut self.hold {
            *by = good;
        }
        self.refused = why;
        self.measure = (good.abs() > 1e-6).then(|| overlay::metres(good.abs()));
    }

    fn release(&mut self, now: Pointer) {
        let hold = std::mem::replace(&mut self.hold, Hold::No);
        self.measure = None;
        match hold {
            Hold::Put { .. } => {
                self.start = None;
                return self.put(now.mods);
            }
            Hold::Maybe { what: Thing::Item(index), .. } => {
                if let (true, Some(ray)) = (self.again, now.ray) {
                    self.next(&ray, index);
                }
                return;
            }
            Hold::DrawWall { from } => return self.drawn(from),
            Hold::DrawRoom { from } if self.draft.is_none() && self.start.is_none_or(|s| geo::far(s, from) < 1.0) => {
                self.start = None;
                return self.is_for(now.ray.and_then(|r| r.level(self.plane())).unwrap_or(from));
            }
            Hold::Look { what } => {
                if !self.looks.is_some_and(|l| l.went) {
                    self.chosen = what;
                }
                if !(now.right || now.middle) {
                    self.looks = None;
                }
                return;
            }
            _ => {}
        }
        (self.ghost, self.start) = (None, None);
        let tried = self.tried.take();
        let Some(Draft { floor: new, .. }) = self.draft.take() else { return };
        if let Hold::TurnItem { index } = hold {
            self.pivot = Some((new.items[index], self.pivot(index)));
        }
        // What a wall or a room is called after, by where it is.
        let was = self.chosen;
        let mark = match (&hold, was) {
            (Hold::Pull { run, by, .. }, _) => {
                let n = geo::mul(graph::normal(&self.plan, run), *by);
                Some(n)
            }
            (Hold::MoveRoom { by, .. }, _) => Some(p(*by)),
            _ => None,
        };
        let point = match (&hold, was) {
            (Hold::Corner { corner, to, .. }, Some(Thing::Wall { wall, left })) => {
                let w = self.plan.walls[wall];
                let at = |q: [i32; 2]| if q == *corner { *to } else { q };
                Some(looks(&Wall { a: at(w.a), b: at(w.b), ..w }, left))
            }
            _ => was.and_then(|t| self.point_of(t)),
        };
        self.keep(new);
        self.chosen = match (was, point) {
            (Some(Thing::Wall { .. }), Some((q, n))) => {
                let q = geo::add(q, mark.unwrap_or_default());
                self.wall_through(q, n)
            }
            (Some(Thing::Room(_)), Some((q, _))) => {
                let moved = geo::add(q, mark.unwrap_or_default());
                let still = matches!(hold, Hold::Pull { .. }).then(|| self.scene().room(q)).flatten();
                still.or_else(|| self.scene().room(moved)).map(Thing::Room)
            }
            _ => self.chosen.or(was).filter(|t| !matches!(t, Thing::Wall { .. } | Thing::Room(_))),
        };
        match hold {
            // Another one can follow at once.
            Hold::DrawRoom { .. } | Hold::Arrive { .. } => self.chosen = None,
            Hold::Corner { to, .. } if self.chosen.is_some() => self.corner = Some(to),
            Hold::Knob { knob, new, .. } if tried.is_some() => self.knob = Some(if new { knob + 1 } else { knob }),
            Hold::DrawHollow { .. } => {
                let Tool::Hollow { layer, .. } = self.tool else { return };
                if !now.mods.shift {
                    self.take(Tool::Select);
                    self.chosen = Some(Thing::Hollow { layer, index: self.plan.hollows(layer).len() - 1 });
                }
            }
            _ => {}
        }
    }

    /// A point by which a wall or a room is found again, and the way a wall's side looks.
    pub(super) fn point_of(&self, t: Thing) -> Option<(P, P)> {
        match t {
            Thing::Wall { wall, left } => {
                Some(looks(self.plan.walls.get(wall)?, left))
            }
            Thing::Room(r) => Some((p(self.plan.rooms.get(r)?.at), [0.0; 2])),
            _ => None,
        }
    }

    pub(super) fn wall_through(&self, q: P, looks: P) -> Option<Thing> {
        let on = |w: &Wall| geo::away(p(w.a), p(w.b), q) < 4.0 && geo::dot(place::inward(w, true), looks).abs() > 0.9;
        let wall = self.plan.walls.iter().position(on)?;
        Some(Thing::Wall { wall, left: geo::dot(place::inward(&self.plan.walls[wall], true), looks) > 0.0 })
    }

    /// What is in hand comes into the plan; with Shift another one follows.
    fn put(&mut self, mods: Mods) {
        let Some(InHand { what, good: true }) = self.ghost else { return };
        let mut new = self.plan.clone();
        let mut dark = false;
        let made = match what {
            Held::Item { item, .. } => {
                new.items.push(item);
                if let Some(l) = change::light_of(&self.plan, &self.sizes, &item) {
                    dark = new.lights.len() >= crate::plan::MOST_LIGHTS;
                    if !dark {
                        new.lights.push(l);
                    }
                }
                Thing::Item(new.items.len() - 1)
            }
            Held::Light { light, .. } => {
                new.lights.push(light);
                Thing::Light(new.lights.len() - 1)
            }
            Held::Opening { opening, .. } => {
                new.openings.push(opening);
                Thing::Opening(new.openings.len() - 1)
            }
            Held::Stair { stair, .. } => {
                new.stairs.push(stair);
                Thing::Stair(new.stairs.len() - 1)
            }
            Held::Stash { stash, .. } => {
                new.stashes.push(stash);
                Thing::Stash(new.stashes.len() - 1)
            }
        };
        match self.allowed(&new) {
            Err(why) => self.refused = Some(why),
            Ok(_) => {
                self.keep(new);
                if !mods.shift {
                    self.take(Tool::Select);
                    self.chosen = Some(made);
                }
                if dark {
                    self.refused = Some(format!("cette lampe n'éclaire pas : {} lumières au plus", crate::plan::MOST_LIGHTS));
                }
            }
        }
    }

    pub(super) fn turn_by(&mut self, by: i32) {
        let turned = |t: i32| geo::round_turn(f64::from(t.saturating_add(by.clamp(-360, 360)))).round() as i32;
        match (&self.hold, self.tool, self.chosen) {
            (&Hold::Put { middle, .. }, Tool::Item { .. }, _) => {
                if let Some(InHand { what: Held::Item { index, item }, good }) = self.ghost {
                    let item = self.spun(&item, middle, turned(item.turn) as f64);
                    (self.turn, self.by_hand) = (item.turn, true);
                    self.ghost = Some(InHand { what: Held::Item { index, item }, good });
                }
            }
            (Hold::MoveItem { .. } | Hold::MoveStair { .. } | Hold::Put { .. }, ..) | (Hold::No, Tool::Item { .. } | Tool::Stair { .. }, _) => {
                if let (Some(InHand { what: Held::Item { item, .. }, .. }), false) = (self.ghost, self.by_hand) {
                    // From how it stands against its wall.
                    self.turn = self.own_turn(&item);
                }
                (self.turn, self.by_hand) = (turned(self.turn), true);
                if let Some(ray) = self.last.ray {
                    let now = self.last;
                    if self.hold == Hold::No { self.hover(&ray, now.mods) } else { self.drag(&ray, now) }
                }
            }
            (Hold::No, _, Some(Thing::Item(i))) => {
                let new = self.turned(i, turned(self.plan.items[i].turn), true);
                match self.allowed(&new) {
                    Ok(_) => self.keep(new),
                    Err(why) => self.refused = Some(why),
                }
            }
            (Hold::No, ..) if self.turns_finish() => self.turn_finish(by),
            (Hold::No, _, Some(Thing::Stair(i))) => {
                let new = self.stair_as(i, Set::Turn { to: turned(self.plan.stairs[i].turn) });
                match new.and_then(|n| self.allowed(&n).map(|_| n)) {
                    Ok(n) => self.keep(n),
                    Err(why) => self.refused = Some(why),
                }
            }
            (Hold::No, Tool::Opening { .. }, _) => {
                self.swing = Some(self.swing.map_or(0, |s| (s + 1) % SWINGS));
                if let Some(ray) = self.last.ray {
                    self.hover(&ray, self.last.mods);
                }
            }
            (Hold::No, _, Some(Thing::Opening(i))) if self.plan.openings[i].kind == Hole::Door => {
                let mut new = self.plan.clone();
                new.openings[i].swing = Some(new.openings[i].swing.map_or(0, |s| (s + 1) % SWINGS));
                self.keep(new);
            }
            (Hold::No, _, Some(Thing::Entry)) => {
                let facing = turned(self.plan.facing);
                self.keep(Plan { facing, ..self.plan.clone() });
            }
            _ => {}
        }
    }

    /// Whether what a key turns now is stairs.
    /// Whether what is selected or in hand has a finish whose picture can be turned.
    pub(super) fn turns_finish(&self) -> bool {
        matches!((self.tool, self.chosen), (Tool::Paint { .. } | Tool::Hollow { layer: Layer::Zone, .. }, _) | (_, Some(Thing::Wall { .. } | Thing::Room(_) | Thing::Hollow { layer: Layer::Ceiling | Layer::Zone, .. })))
    }

    /// The picture of a finish the other way: the one in hand, or that of what is selected.
    fn turn_finish(&mut self, by: i32) {
        let turned = |t: i32| super::whole_turn(t.saturating_add(by.clamp(-360, 360)));
        match self.tool {
            Tool::Paint { on, finish, turn } => {
                self.pot = (on, finish, turned(turn));
                self.tool = Tool::Paint { on, finish, turn: self.pot.2 };
                return;
            }
            Tool::Hollow { layer, cut, up, finish, turn } => {
                self.tool = Tool::Hollow { layer, cut, up, finish, turn: turned(turn) };
                return;
            }
            _ => {}
        }
        let Some(t) = self.chosen else { return };
        let (on, was) = match t {
            Thing::Wall { wall, left } => (Face::Wall, self.plan.walls[wall].coat(left).turn),
            Thing::Room(r) if self.under => (Face::Ceiling, self.plan.rooms[r].ceiling_turn),
            Thing::Room(r) => (Face::Floor, self.plan.rooms[r].floor_turn),
            Thing::Hollow { layer, index } => (if layer == Layer::Zone { Face::Floor } else { Face::Ceiling }, self.coat_of(&self.plan, layer, &self.plan.hollows(layer)[index]).turn),
            _ => return,
        };
        self.command(crate::page::Do::Set { set: Set::Way { on, to: turned(was) }, live: false });
    }

    pub(super) fn turns_stairs(&self) -> bool {
        matches!(self.tool, Tool::Stair { .. }) || matches!(self.chosen, Some(Thing::Stair(_)))
    }

    pub(super) fn raise(&mut self, by: i32) {
        let bound = |z: i32| z.saturating_add(by).clamp(0, self.plan.top());
        match (&self.hold, self.tool, self.chosen) {
            (Hold::MoveItem { .. }, ..) | (_, Tool::Item { .. } | Tool::Light { .. }, _) => self.lift = (self.lift + by).clamp(-600, 600),
            (Hold::No, _, Some(Thing::Item(i))) => {
                let mut new = self.plan.clone();
                let was = new.items[i];
                change::item_to(&mut new, i, Item { at: [was.at[0], was.at[1], bound(was.at[2])], ..was });
                self.keep(new);
            }
            (Hold::No, _, Some(Thing::Light(i))) => {
                let mut new = self.plan.clone();
                new.lights[i].at[2] = bound(new.lights[i].at[2]);
                self.keep(new);
            }
            _ => {}
        }
    }
}

/// The middle of a wall, and the way one of its sides looks.
fn looks(w: &Wall, left: bool) -> (P, P) {
    (geo::mul(geo::add(p(w.a), p(w.b)), 0.5), place::inward(w, left))
}
