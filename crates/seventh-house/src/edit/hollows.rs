//! What is cut in the ceiling of a storey, or in its floor to make a mezzanine of it: where it can
//! be, how it is drawn, and how its corners are pulled.

use super::body::Sizes;
use super::closed::{Closed, closed};
use super::geo::{self, P, p};
use super::graph::Why;
use super::hand::{Grip, Handle, Hold};
use super::{Editor, Mods, Thing, overlay, place, stairs};
use crate::catalogue::{self, Place};
use crate::hollow::{CORNERS, Hollow, holds};
use crate::page::{Cut, Set, Tool};
use crate::plan::{Item, MOST_HOLLOWS, Plan, SLAB};

const TOUCH: f64 = 2.0;
/// The shortest side of one that is drawn.
const SMALLEST: f64 = 40.0;
/// How far out of a wall's face a corner still falls on it.
const BEHIND: f64 = 60.0;

const OUT: Why = "à tracer dans une seule pièce";
const WALL: Why = "un mur passe dans cette découpe";

fn meets(pieces: &[Vec<P>], other: &[P]) -> bool {
    pieces.iter().any(|a| geo::deep(a, other) > TOUCH)
}

/// The lowest and the highest a ceiling's goes: there is a floor over it but on the last storey.
pub fn rises(house: &Plan, at: usize, height: i32) -> (i32, i32) {
    let most = if at + 1 < house.storeys() { SLAB - 5 } else { *crate::hollow::RISES.end() };
    ((crate::hollow::HEADROOM - height).clamp(*crate::hollow::RISES.start(), 0), most)
}

/// Each is in one room, off the walls, the stairs and the others; nothing stands on a void.
pub fn fit(house: &Plan, sizes: &Sizes) -> Result<(), Why> {
    for n in 0..house.storeys() {
        let own = |f: fn(&crate::plan::Storey) -> &Vec<Hollow>, ground: &Vec<Hollow>| if n == 0 { ground.is_empty() } else { f(&house.above[n - 1]).is_empty() };
        if own(|s| &s.voids, &house.voids) && own(|s| &s.ceilings, &house.ceilings) {
            continue;
        }
        let Some(f) = house.storey(n) else { break };
        let rooms = closed(&f.walls);
        for void in [true, false] {
            let all: Vec<Vec<Vec<P>>> = f.hollows(void).iter().map(Hollow::pieces).collect();
            for (i, one) in all.iter().enumerate() {
                if !rooms.iter().any(|c| c.has(f.hollows(void)[i].inside())) {
                    return Err(OUT);
                }
                if f.walls.iter().any(|w| meets(one, &place::foot(w))) {
                    return Err(WALL);
                }
                if all[..i].iter().flatten().any(|o| meets(one, o)) {
                    return Err("deux découpes se chevauchent");
                }
            }
            if void {
                let of_stairs = f.stairs.iter().map(|s| s.corners(stairs::rise(&f))).chain(house.wells(n));
                if of_stairs.into_iter().any(|s| all.iter().any(|v| meets(v, &s))) {
                    return Err("un escalier est là");
                }
                if n > 0 && house.storey(n - 1).is_some_and(|b| b.stairs.iter().any(|s| f.voids.iter().any(|v| holds(&v.outline(), stairs::off(s, stairs::rise(&b)))))) {
                    return Err("l'escalier arrive ici");
                }
                let stands = |i: &&crate::plan::Item| catalogue::find(i.model).is_none_or(|o| matches!(o.place, Place::Floor | Place::Small));
                if f.items.iter().filter(stands).any(|i| all.iter().any(|v| meets(v, &sizes.body(i).corners()))) {
                    return Err("un meuble est là");
                }
                if f.stashes.iter().any(|s| f.voids.iter().any(|v| holds(&v.outline(), p(s.at)))) {
                    return Err("un point de stockage est là");
                }
            } else {
                let over = house.wells(n + 1);
                let voids: Vec<Vec<P>> = house.above.get(n).map(|s| s.voids.iter().flat_map(Hollow::pieces).collect()).unwrap_or_default();
                if all.iter().any(|c| over.iter().any(|w| meets(c, w)) || voids.iter().any(|w| meets(c, w))) {
                    return Err("le plafond est ouvert ici");
                }
            }
        }
    }
    Ok(())
}

/// A corner near `q`: on the faces of the walls it is near, level with the corners of `others`, else
/// on the grid.
pub fn corner(plan: &Plan, room: Option<&Closed>, others: &[P], q: P, grid: i32, near: f64) -> P {
    let mut at = [geo::snap(q[0], grid), geo::snap(q[1], grid)];
    for k in 0..2 {
        let level = others.iter().map(|o| o[k]).filter(|v| (v - q[k]).abs() <= near * 0.5);
        if let Some(v) = level.min_by(|a, b| (a - q[k]).abs().total_cmp(&(b - q[k]).abs())) {
            at[k] = v;
        }
    }
    let Some(room) = room else { return at };
    // The two nearest walls that do not run the same way.
    let mut faces: Vec<(f64, P, P)> = room.sides.iter().filter_map(|&(i, l)| {
        let w = &plan.walls[i];
        let n = place::inward(w, l);
        let face = geo::add(p(w.a), geo::mul(n, f64::from(w.thick) * 0.5));
        let off = geo::dot(geo::sub(q, face), n);
        let s = geo::along(p(w.a), p(w.b), q).0;
        let beside = s > -near && s < f64::from(w.length()) + near;
        (beside && off < near && off > -BEHIND).then_some((off.abs(), face, n))
    }).collect();
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(&(_, a, n)) = faces.first() {
        at = geo::sub(at, geo::mul(n, geo::dot(geo::sub(at, a), n)));
        if let Some(&(_, b, m)) = faces.iter().find(|f| geo::cross(f.2, n).abs() > 0.2) {
            at = geo::meet(a, geo::left(n), b, geo::left(m)).unwrap_or(at);
        }
    }
    at
}

/// From a corner to the one across it, its sides along `u`: turning to the left.
fn rectangle(a: P, b: P, u: P) -> [P; 4] {
    let (d, v) = (geo::sub(b, a), geo::left(u));
    let (x, y) = (geo::dot(d, u), geo::dot(d, v));
    let (from, x, y) = (geo::add(a, geo::add(geo::mul(u, x.min(0.0)), geo::mul(v, y.min(0.0)))), x.abs(), y.abs());
    let at = |s: f64, t: f64| geo::add(from, geo::add(geo::mul(u, s), geo::mul(v, t)));
    [at(0.0, 0.0), at(x, 0.0), at(x, y), at(0.0, y)]
}

/// That form in a rectangle.
fn shaped(r: [P; 4], cut: Cut) -> Hollow {
    let (wide, deep) = (geo::far(r[0], r[1]), geo::far(r[1], r[2]));
    let least = wide.min(deep);
    let toward = |i: usize, j: usize, by: f64| geo::add(r[i], geo::mul(geo::unit(geo::sub(r[j], r[i])), by));
    let (mut points, mut round) = (r.to_vec(), 0);
    match cut {
        Cut::Square => {}
        Cut::Corners => {
            let by = (least * 0.3).min(80.0);
            points = (0..4).flat_map(|i| [toward(i, (i + 3) % 4, by), toward(i, (i + 1) % 4, by)]).collect();
        }
        Cut::Soft => round = (least * 0.25).min(80.0) as i32,
        Cut::Round => round = crate::hollow::ROUNDEST,
        Cut::Bent => {
            let (x, y) = (geo::mul(geo::sub(r[1], r[0]), 0.45), geo::mul(geo::sub(r[3], r[0]), 0.45));
            let inner = geo::add(r[0], geo::add(x, y));
            points = vec![r[0], r[1], geo::add(r[1], y), inner, geo::add(r[3], x), r[3]];
        }
    }
    let mut h = Hollow { points: points.into_iter().map(geo::whole).collect(), ..Hollow::default() };
    h.set_round(None, round);
    h
}

impl Editor {
    /// The level the pointer goes on: the ceiling's when one looks at it.
    pub(super) fn plane(&self) -> f64 {
        if self.under { f64::from(self.plan.height) } else { 0.0 }
    }

    /// Whether the ceiling is looked at from under it.
    pub fn is_under(&self) -> bool {
        self.under
    }

    pub(super) fn look_under(&mut self, on: bool) {
        if self.under == on {
            return;
        }
        self.drop_hold();
        self.under = on;
        self.camera.from_under(on);
        (self.hover, self.knob) = (None, None);
        // Only what is of what one sees stays selected.
        let seen = |t: &Thing| match *t {
            Thing::Hollow { void, .. } => void != on,
            Thing::Room(_) | Thing::Light(_) => true,
            _ => !on,
        };
        self.chosen = self.chosen.filter(seen);
        self.camera.lift(self.base() + self.plane());
        self.last.ray = None;
        self.lower();
    }

    /// Whether a tool is for the ceiling, for the floor, or for both.
    pub(super) fn tool_looks(&self, tool: Tool) -> Option<bool> {
        use crate::page::Face;
        match tool {
            Tool::Hollow { void, .. } => Some(!void),
            Tool::Paint { on, .. } => match on {
                Face::Ceiling => Some(true),
                Face::Floor | Face::Leaf | Face::Frame => Some(false),
                Face::Wall | Face::Walls => None,
            },
            Tool::Item { model } => Some(catalogue::find(model).is_some_and(|o| o.place == Place::Ceiling) && self.under),
            Tool::Select | Tool::Light { .. } | Tool::Pick | Tool::Remove => None,
            _ => Some(false),
        }
    }

    fn room_at(&self, q: P) -> Option<&Closed> {
        self.closed.iter().find(|c| c.has(q))
    }

    /// Where one that is drawn starts from.
    pub(super) fn hollow_from(&self, q: P, mods: Mods) -> P {
        if mods.alt { p(geo::whole(q)) } else { corner(&self.plan, self.room_at(q), &[], q, self.grid, self.near()) }
    }

    /// The storey with what would be cut from there to there.
    pub(super) fn cut_out(&mut self, from: P, q: P, mods: Mods) -> Result<Plan, Why> {
        let Tool::Hollow { void, cut, up, finish } = self.tool else { return Err(OUT) };
        let middle = geo::mul(geo::add(from, q), 0.5);
        let room = self.room_at(middle).or_else(|| self.room_at(from)).ok_or(OUT)?;
        let to = if mods.alt { p(geo::whole(q)) } else { corner(&self.plan, Some(room), &[], q, self.grid, self.near()) };
        // Along the wall it starts from.
        let near = room.sides.iter().map(|&(i, _)| &self.plan.walls[i]).min_by(|a, b| geo::away(p(a.a), p(a.b), from).total_cmp(&geo::away(p(b.a), p(b.b), from)));
        let u = near.map_or([1.0, 0.0], |w| geo::unit(geo::sub(p(w.b), p(w.a))));
        let r = rectangle(from, to, u);
        if geo::far(r[0], r[1]) < SMALLEST || geo::far(r[1], r[2]) < SMALLEST {
            return Err("cette découpe est trop petite");
        }
        let count = |s: &Plan| s.ceilings.len() + s.voids.len() + s.above.iter().map(|s| s.ceilings.len() + s.voids.len()).sum::<usize>();
        if count(&self.house) >= MOST_HOLLOWS {
            return Err("il y a déjà assez de découpes");
        }
        let (least, most) = rises(&self.house, self.at, self.plan.height);
        let h = Hollow { up: if void { 0 } else { up.clamp(least, most) }, finish, ..shaped(r, cut) };
        self.tried = Some(h.clone());
        self.measure = Some(format!("{} × {}", overlay::metres(geo::far(r[0], r[1])), overlay::metres(geo::far(r[1], r[2]))));
        h.check()?;
        let mut new = self.plan.clone();
        new.hollows_mut(void).push(h);
        Ok(self.rehung(new))
    }

    pub(super) fn hollow(&self, void: bool, i: usize) -> Option<&Hollow> {
        self.plan.hollows(void).get(i)
    }

    /// Its corners, and between two of them where another one can be pulled out.
    pub(super) fn knobs(&self, void: bool, i: usize) -> Vec<Handle> {
        let Some(h) = self.hollow(void, i) else { return Vec::new() };
        let n = h.points.len();
        let z = self.plane();
        let handle = |grip: Grip, q: P| Handle { grip, at: [q[0], q[1], z], way: [0.0, 1.0], size: self.size_at(q) };
        let mut all: Vec<Handle> = (0..n).map(|k| handle(Grip::Knob(k), p(h.points[k]))).collect();
        if n < *CORNERS.end() {
            for k in 0..n {
                let (a, b) = (p(h.points[k]), p(h.points[(k + 1) % n]));
                if geo::far(a, b) > 40.0 {
                    all.push(handle(Grip::Between(k), geo::mul(geo::add(a, b), 0.5)));
                }
            }
        }
        all
    }

    /// Its corner goes where the pointer is; one there was not comes out of the side it is on.
    pub(super) fn pull_knob(&mut self, void: bool, index: usize, knob: usize, new: bool, q: P, mods: Mods) {
        let Some(was) = self.hollow(void, index) else { return };
        let mut h = was.clone();
        if new {
            h.add(knob, geo::whole(q));
        }
        let k = if new { knob + 1 } else { knob };
        let n = h.points.len();
        let beside = [p(h.points[(k + n - 1) % n]), p(h.points[(k + 1) % n])];
        let room = self.room_at(was.inside());
        let to = if mods.alt { p(geo::whole(q)) } else { corner(&self.plan, room, &beside, q, self.grid, self.near()) };
        h.points[k] = geo::whole(to);
        self.measure = Some(beside.map(|b| overlay::metres(geo::far(b, to))).join(" · "));
        (self.knob, self.tried) = (Some(k), Some(h.clone()));
        let made = h.check().map(|()| {
            let mut plan = self.plan.clone();
            plan.hollows_mut(void)[index] = h;
            self.rehung(plan)
        });
        self.would(made);
    }

    /// All of it, by so much: against a wall it comes near of.
    pub(super) fn move_hollow(&mut self, void: bool, index: usize, moved: P, mods: Mods) {
        let Some(was) = self.hollow(void, index) else { return };
        let grid = self.step_of(mods);
        let mut by = [geo::snap(moved[0], grid), geo::snap(moved[1], grid)];
        let room = self.room_at(geo::add(was.inside(), moved)).or_else(|| self.room_at(was.inside()));
        if let (false, Some(room)) = (mods.alt, room) {
            let near = self.near();
            for &(i, l) in &room.sides {
                let w = &self.plan.walls[i];
                let n = place::inward(w, l);
                let face = geo::dot(p(w.a), n) + f64::from(w.thick) * 0.5;
                let least = was.points.iter().map(|q| geo::dot(geo::add(p(*q), by), n)).fold(f64::MAX, f64::min) - face;
                let along = geo::along(p(w.a), p(w.b), geo::add(was.inside(), by)).0;
                if (0.0..=f64::from(w.length())).contains(&along) && least < near && least > -BEHIND {
                    by = geo::sub(by, geo::mul(n, least));
                }
            }
        }
        let mut new = self.plan.clone();
        for q in &mut new.hollows_mut(void)[index].points {
            *q = geo::whole(geo::add(p(*q), by));
        }
        self.tried = Some(new.hollows(void)[index].clone());
        let made = new.hollows(void)[index].check().map(|()| self.rehung(new));
        self.would(made);
    }

    /// Another height, finish or roundness of it.
    pub(super) fn hollow_as(&self, void: bool, index: usize, set: Set) -> Result<Plan, String> {
        let mut new = self.plan.clone();
        let h = new.hollows_mut(void).get_mut(index).ok_or("rien à changer ici")?;
        match set {
            Set::Round { to } => h.set_round(self.knob.filter(|k| *k < h.points.len()), to),
            Set::Rise { to } if !void => {
                let (least, most) = rises(&self.house, self.at, self.plan.height);
                h.up = to.clamp(least, most);
            }
            Set::Ceiling { finish } if !void => h.finish = Some(finish),
            Set::Frame { finish } if void => h.finish = Some(finish),
            _ => return Err("rien à changer ici".into()),
        }
        h.check()?;
        Ok(self.rehung(new))
    }

    /// What hangs from a ceiling follows it, and no light stays over it.
    pub(super) fn rehung(&self, mut new: Plan) -> Plan {
        if new.ceilings == self.plan.ceilings {
            return new;
        }
        for i in 0..new.items.len() {
            let item = new.items[i];
            if catalogue::find(item.model).is_some_and(|o| o.place == Place::Ceiling) {
                let q = self.sizes.body(&item).middle();
                let by = new.ceiling_at(q) - self.plan.ceiling_at(q);
                let at = [item.at[0], item.at[1], (item.at[2] + by).max(0)];
                super::change::item_to(&mut new, i, Item { at, ..item });
            }
        }
        for i in 0..new.lights.len() {
            let at = new.lights[i].at;
            new.lights[i].at[2] = at[2].min(new.ceiling_at(p([at[0], at[1]])));
        }
        new
    }

    /// The same one beside it, where there is room.
    pub(super) fn copy_hollow(&mut self, void: bool, index: usize) {
        let Some(was) = self.hollow(void, index).cloned() else { return };
        let size = [0, 1].map(|k| {
            let all = || was.points.iter().map(|q| q[k]);
            all().max().unwrap_or(0) - all().min().unwrap_or(0) + 10
        });
        let mut why = Some(OUT.to_string());
        for by in [[size[0], 0], [-size[0], 0], [0, size[1]], [0, -size[1]]] {
            let mut h = was.clone();
            h.points.iter_mut().for_each(|q| *q = [q[0] + by[0], q[1] + by[1]]);
            let mut new = self.plan.clone();
            new.hollows_mut(void).push(h);
            let new = self.rehung(new);
            match self.allowed(&new) {
                Ok(_) => {
                    self.keep(new);
                    self.chosen = Some(Thing::Hollow { void, index: self.plan.hollows(void).len() - 1 });
                    return;
                }
                Err(w) => why = Some(w),
            }
        }
        self.refused = why;
    }

    /// Takes the corner that is picked out of it.
    pub(super) fn without_knob(&mut self, void: bool, index: usize, knob: usize) {
        let mut new = self.plan.clone();
        let Some(h) = new.hollows_mut(void).get_mut(index) else { return };
        if h.points.len() <= *CORNERS.start() {
            self.refused = Some("il faut au moins trois coins".into());
            return;
        }
        h.remove(knob);
        let made = h.check().map_err(String::from).and_then(|()| {
            let new = self.rehung(new);
            self.allowed(&new).map(|_| new)
        });
        match made {
            Ok(new) => self.keep(new),
            Err(why) => self.refused = Some(why),
        }
        (self.knob, self.hold) = (None, Hold::No);
    }
}
