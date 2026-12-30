//! What is under the pointer.

use super::body::Sizes;
use super::closed::Closed;
use super::geo::{self, P};
use super::graph::ends;
use super::ray::Ray;
use super::stairs;
use crate::hollow::{self, Layer};
use crate::plan::Plan;

/// How high a wall that is down still is.
pub const STUMP: f64 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    /// A side of a wall: how far along from its `a`, and how high.
    Wall { wall: usize, left: bool, along: f64, high: f64 },
    Opening(usize),
    /// `top`: seen from above, where something can stand.
    Item { index: usize, top: bool },
    Light(usize),
    Entry,
    Stair(usize),
    Stash(usize),
    /// Cut in the floor, or in the ceiling.
    Hollow { layer: Layer, index: usize },
    /// The floor, and the closed room it is of.
    Floor { room: Option<usize> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub spot: Spot,
    pub at: [f64; 3],
}

pub struct Scene<'a> {
    pub plan: &'a Plan,
    pub closed: &'a [Closed],
    pub sizes: &'a Sizes,
    /// The walls that are down.
    pub down: &'a [bool],
    /// It is the ground floor: one arrives there.
    pub ground: bool,
    /// One looks at the ceiling: it is where the floor would be, and what stands is not there.
    pub under: bool,
}

/// What is not to be pointed at.
#[derive(Debug, Clone, Copy, Default)]
pub struct Without {
    pub item: Option<usize>,
    pub items: bool,
    pub openings: bool,
    /// The lights, the storage points and the arrival.
    pub marks: bool,
    pub stairs: bool,
    pub hollows: bool,
}

impl Scene<'_> {
    pub fn room(&self, q: P) -> Option<usize> {
        self.closed.iter().position(|c| c.has(q))
    }

    pub fn wall_height(&self, i: usize) -> f64 {
        if self.down.get(i).copied().unwrap_or(false) { STUMP } else { self.plan.height as f64 }
    }

    /// The first wall the ray comes on.
    pub fn wall(&self, ray: &Ray) -> Option<(f64, Spot)> {
        let hits = self.plan.walls.iter().enumerate().filter_map(|(i, w)| {
            let (a, b) = ends(w);
            let u = geo::unit(geo::sub(b, a));
            let turn = |v: P| [geo::dot(v, u), geo::cross(u, v)];
            let (from, way) = (turn(geo::sub([ray.from[0], ray.from[1]], a)), turn([ray.way[0], ray.way[1]]));
            let own = Ray { from: [from[0], from[1], ray.from[2]], way: [way[0], way[1], ray.way[2]] };
            let half = w.thick as f64 * 0.5;
            let (t, face) = own.enters([0.0, -half, 0.0], [geo::far(a, b), half, self.wall_height(i)])?;
            let q = own.at(t);
            // From above or at its end: the side one looks from.
            let left = if face == 1 { q[1] > 0.0 } else { from[1] > 0.0 };
            Some((t, Spot::Wall { wall: i, left, along: q[0], high: q[2] }))
        });
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub fn under(&self, ray: &Ray, without: Without) -> Option<Hit> {
        self.first(ray, without).map(|(t, spot)| Hit { spot, at: ray.at(t) })
    }

    /// The objects the ray comes on before anything else, the one that is meant first: a box holds
    /// more than its object, so what stands in the box of a larger one goes before it.
    pub fn items(&self, ray: &Ray) -> Vec<(usize, Hit)> {
        let Some((_, Spot::Item { .. })) = self.first(ray, Without::default()) else { return Vec::new() };
        let end = self.first(ray, Without { items: true, ..Without::default() }).map_or(f64::MAX, |(t, _)| t);
        let low = if self.under { f64::from(self.plan.height) * 0.5 } else { f64::MIN };
        let bodies = self.plan.items.iter().map(|i| self.sizes.body(i)).enumerate().filter(|(_, b)| b.bottom() >= low);
        let mut hits: Vec<_> = bodies.filter_map(|(i, b)| b.hit(ray).filter(|(t, _)| *t < end).map(|(t, top)| (t, top, i, b))).collect();
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        // One may stand in another that stands in a third.
        let mut from = 0;
        while let Some(i) = (0..hits.len()).find(|i| *i != from && hits[*i].3.stands_in(&hits[from].3)) {
            from = i;
        }
        if from < hits.len() {
            let meant = hits.remove(from);
            hits.insert(0, meant);
        }
        hits.into_iter().map(|(t, top, index, _)| (index, Hit { spot: Spot::Item { index, top }, at: ray.at(t) })).collect()
    }

    fn first(&self, ray: &Ray, without: Without) -> Option<(f64, Spot)> {
        let mut best: Option<(f64, Spot)> = None;
        let mut take = |t: f64, spot: Spot| {
            if best.is_none_or(|b| t < b.0) {
                best = Some((t, spot));
            }
        };
        let z = if self.under { f64::from(self.plan.height) } else { 0.0 };
        let level = (z - ray.from[2]) / ray.way[2];
        if let Some(q) = ray.level(z) {
            let holds = |h: &hollow::Hollow| hollow::holds(&h.outline(), q);
            let of = |layer: Layer| {
                // The last one is over the others.
                let index = self.plan.hollows(layer).iter().rposition(holds)?;
                Some(Spot::Hollow { layer, index })
            };
            let cut = if without.hollows { None } else if self.under { of(Layer::Ceiling) } else { of(Layer::Void).or_else(|| of(Layer::Zone)) };
            take(level, cut.unwrap_or_else(|| Spot::Floor { room: self.room(q) }));
        }
        if let Some((t, spot)) = self.wall(ray) {
            let opening = match spot {
                Spot::Wall { wall, along, high, .. } if !without.openings => self.plan.openings.iter().position(|o| {
                    let low = high <= STUMP + 0.1 || (o.sill as f64 - 2.0..(o.sill + o.high) as f64 + 2.0).contains(&high);
                    o.wall == wall && (along - o.at as f64).abs() <= o.wide as f64 * 0.5 && low
                }),
                _ => None,
            };
            take(t, opening.map_or(spot, Spot::Opening));
        }
        if !without.items {
            for (i, item) in self.plan.items.iter().enumerate().filter(|(i, _)| without.item != Some(*i)) {
                let body = self.sizes.body(item);
                if self.under && body.bottom() < z * 0.5 {
                    continue;
                }
                if let Some((t, top)) = body.hit(ray) {
                    take(t, Spot::Item { index: i, top });
                }
            }
        }
        if !without.stairs && !self.under {
            for (i, s) in self.plan.stairs.iter().enumerate() {
                if let Some(t) = stairs::hit(s, stairs::rise(self.plan), ray) {
                    take(t, Spot::Stair(i));
                }
            }
        }
        if !without.items && !without.marks {
            for (i, l) in self.plan.lights.iter().enumerate() {
                let c = l.at.map(f64::from);
                if let Some((t, _)) = ray.enters(c.map(|v| v - 14.0), c.map(|v| v + 14.0)) {
                    take(t, Spot::Light(i));
                }
            }
            for (i, s) in self.plan.stashes.iter().enumerate().filter(|_| !self.under) {
                let q = s.at.map(f64::from);
                if let Some((t, _)) = ray.enters([q[0] - 26.0, q[1] - 26.0, 0.0], [q[0] + 26.0, q[1] + 26.0, 26.0]) {
                    take(t, Spot::Stash(i));
                }
            }
            let e = self.plan.entry.map(f64::from);
            if let Some((t, _)) = ray.enters([e[0] - 22.0, e[1] - 22.0, 0.0], [e[0] + 22.0, e[1] + 22.0, 12.0]).filter(|_| self.ground && !self.under) {
                take(t, Spot::Entry);
            }
        }
        best
    }
}

/// The walls that hide a room from the camera: behind them, seen from it, there is one.
pub fn hiding(plan: &Plan, closed: &[Closed], eye: [f64; 3]) -> Vec<bool> {
    let mut looks = vec![[false; 2]; plan.walls.len()];
    for (w, left) in closed.iter().flat_map(|c| &c.sides) {
        looks[*w][usize::from(*left)] = true;
    }
    let hides = |(i, w): (usize, &crate::plan::Wall)| {
        let (a, b) = ends(w);
        let off = geo::along(a, b, [eye[0], eye[1]]).1;
        // From nearly above or along it, it hides nothing.
        let steep = off.abs() < 0.3 * eye[2].max(0.0);
        !steep && looks[i][usize::from(off < 0.0)]
    };
    plan.walls.iter().enumerate().map(hides).collect()
}
