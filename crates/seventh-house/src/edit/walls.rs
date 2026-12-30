//! Walls by their points: cut in two, taken by a corner, drawn one after the other.

use super::geo::{self, P, p};
use super::graph::{self, Why, ends};
use super::hand::Hold;
use super::pick::{STUMP, Spot};
use super::place::{self, Aim};
use super::{Editor, Mods, Ray, Thing, overlay, swing};
use crate::plan::{Plan, Wall};

/// The walls one draws.
const THICK: i32 = 15;

/// Where a wall would be cut, so far from its `a`, or why it cannot be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    pub wall: usize,
    pub along: f64,
    pub why: Option<Why>,
}

impl Mark {
    pub fn at(&self, plan: &Plan) -> P {
        let (a, b) = ends(&plan.walls[self.wall]);
        geo::add(a, geo::mul(geo::unit(geo::sub(b, a)), self.along))
    }
}

pub fn wall(a: P, b: P) -> Wall {
    Wall { a: geo::whole(a), b: geo::whole(b), thick: THICK, left: 0, right: 0, ..Default::default() }
}

/// Degrees between two walls out of `at`, 0 to 180.
fn between(at: P, a: P, b: P) -> f64 {
    let (u, v) = (geo::sub(a, at), geo::sub(b, at));
    geo::cross(u, v).atan2(geo::dot(u, v)).to_degrees().abs()
}

impl Editor {
    /// The step of the grid now.
    pub(super) fn step_of(&self, mods: Mods) -> i32 {
        if mods.alt { 0 } else { self.grid }
    }

    fn aim(mods: Mods) -> Aim {
        match mods {
            Mods { alt: true, .. } => Aim::Free,
            Mods { shift: true, .. } => Aim::Straight,
            _ => Aim::Soft,
        }
    }

    /// The wall under the pointer and how far along it, or the nearest to it on the floor.
    pub(super) fn wall_at(&self, ray: &Ray) -> Option<(usize, f64)> {
        if let Some((_, Spot::Wall { wall, along, .. })) = self.scene().wall(ray) {
            return Some((wall, along));
        }
        let q = ray.level(0.0)?;
        let near = |w: &Wall| geo::away(p(w.a), p(w.b), q);
        let (i, w) = self.plan.walls.iter().enumerate().min_by(|a, b| near(a.1).total_cmp(&near(b.1)))?;
        (near(w) <= 60.0).then(|| (i, geo::along(p(w.a), p(w.b), q).0))
    }

    /// On the grid from the wall's end, or in its middle.
    pub(super) fn on_wall(&self, wall: usize, along: f64, mods: Mods) -> f64 {
        let middle = self.plan.walls[wall].length() as f64 * 0.5;
        if !mods.alt && (along - middle).abs() < 12.0 { middle } else { geo::snap(along, self.step_of(mods)) }
    }

    pub(super) fn marked(&self, ray: &Ray, mods: Mods) -> Option<Mark> {
        let (wall, along) = self.wall_at(ray)?;
        let along = self.on_wall(wall, along, mods);
        Some(match graph::cut_at(&self.plan, wall, along) {
            Ok(along) => Mark { wall, along, why: None },
            Err(why) => Mark { wall, along: along.clamp(0.0, self.plan.walls[wall].length() as f64), why: Some(why) },
        })
    }

    pub(super) fn cut(&mut self, mark: Mark) {
        let new = mark.why.map_or_else(|| graph::cut(&self.plan, mark.wall, mark.along), Err);
        match new.map_err(String::from).and_then(|n| self.allowed(&n).map(|_| n)) {
            Ok(n) => self.keep(n),
            Err(why) => self.refused = Some(why),
        }
    }

    /// Makes the two walls of a corner one again.
    pub(super) fn join(&mut self, corner: [i32; 2]) {
        let looks = self.chosen.and_then(|t| self.point_of(t)).map(|(_, n)| n);
        self.drop_hold();
        let new = graph::join(&self.plan, corner).map_err(String::from);
        match new.and_then(|n| self.allowed(&n).map(|_| n)) {
            Ok(n) => {
                let wall = matches!(self.chosen, Some(Thing::Wall { .. }));
                self.keep(n);
                if wall {
                    self.chosen = looks.and_then(|n| self.wall_through(p(corner), n));
                }
            }
            Err(why) => {
                self.refused = Some(why);
                self.corner = Some(corner);
            }
        }
    }

    /// The corners of the walls of what is selected, and how high their handles are.
    pub(super) fn corners(&self) -> Vec<[f64; 3]> {
        let walls: Vec<usize> = match self.chosen {
            Some(Thing::Wall { wall, .. }) => vec![wall],
            Some(Thing::Room(r)) => self.closed.get(r).map(|c| c.sides.iter().map(|s| s.0).collect()).unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut all: Vec<[i32; 2]> = walls.iter().flat_map(|&i| [self.plan.walls[i].a, self.plan.walls[i].b]).collect();
        all.sort_unstable();
        all.dedup();
        all.into_iter().map(|q| [q[0] as f64, q[1] as f64, STUMP + 4.0]).collect()
    }

    /// The corner held goes where the pointer is, or stays at the last place it could be.
    pub(super) fn swing(&mut self, corner: [i32; 2], q: P, mods: Mods) {
        let mine = swing::holding(&self.plan, corner);
        let others: Vec<P> = mine.iter().map(|m| p(m.1)).collect();
        // Not caught by itself.
        let mut still = self.plan.clone();
        graph::remove(&mut still, &mine.iter().map(|m| m.0).collect::<Vec<_>>());
        let to = geo::whole(place::end(&still, &others, q, self.step_of(mods), self.near(), Self::aim(mods)));
        let new = swing::corner(&self.plan, &self.sizes, corner, to).map_err(String::from);
        match new.and_then(|n| self.allowed(&n).map(|h| (n, h))) {
            Ok((n, h)) => {
                self.sketch(n, h);
                self.refused = None;
                if let Hold::Corner { to: at, .. } = &mut self.hold {
                    *at = to;
                }
                let mut says: Vec<String> = others.iter().take(3).map(|o| overlay::metres(geo::far(*o, p(to)))).collect();
                if let [a, b] = others[..] {
                    says.push(overlay::degrees(between(p(to), a, b)));
                }
                self.measure = Some(says.join(" · "));
            }
            Err(why) => self.refused = Some(why),
        }
    }

    /// Where the wall being drawn starts.
    pub(super) fn drawn_from(&self) -> Option<P> {
        if let Hold::DrawWall { from } = self.hold { Some(from) } else { self.chain.last().copied() }
    }

    /// A wall from there to where the pointer is, as it would be.
    pub(super) fn draw(&mut self, from: P, q: P, mods: Mods) {
        let to = place::end(&self.plan, &[from], q, self.step_of(mods), self.near(), Self::aim(mods));
        self.start = Some(to);
        if geo::far(from, to) < 1.0 {
            (self.draft, self.refused, self.measure) = (None, None, None);
            return;
        }
        // With the wall it leaves, when there is one.
        let start = geo::whole(from);
        let angle = match swing::holding(&self.plan, start)[..] {
            [(_, o)] => Some(between(from, p(o), to)),
            _ => None,
        };
        let long = overlay::metres(geo::far(from, to));
        self.measure = Some(angle.map_or(long.clone(), |a| format!("{long} · {}", overlay::degrees(a))));
        let mut new = self.plan.clone();
        let made = graph::insert(&mut new, wall(from, to), &[]).map(|()| self.settled(new));
        self.would(made);
    }

    /// The button is let go: a click is a corner, from which the next wall goes.
    pub(super) fn drawn(&mut self, from: P) {
        let to = self.start.take().unwrap_or(from);
        let draft = self.draft.take();
        if geo::far(from, to) < 1.0 {
            // On the last corner again: that was all.
            self.chain = if self.chain.is_empty() { vec![from] } else { Vec::new() };
            return;
        }
        if self.refused.is_some() {
            return;
        }
        // On a wall or a corner there was, its own first one too, the walls are closed.
        let ends = self.plan.walls.iter().any(|w| geo::away(p(w.a), p(w.b), to) < 1.0);
        let mut chain = std::mem::take(&mut self.chain);
        if let Some(d) = draft {
            self.keep(d.floor);
        }
        self.chosen = None;
        if !chain.is_empty() && !ends {
            chain.push(to);
            self.chain = chain;
        }
    }

    /// Joined where they go on in one line, but at the corners there were, each room as it was.
    pub(super) fn settled(&self, mut new: Plan) -> Plan {
        graph::merge(&mut new, &graph::idle(&self.plan));
        graph::settle(&self.plan, &mut new);
        new
    }
}
