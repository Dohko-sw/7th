//! The ladders of a home. The game knows nothing of them, and no climbing of its own works on what
//! is not its: the body is held still without collision, as on furniture, and taken along
//! ([`seventh_house::ladder`] says by where). Whatever happens, it is the game's again at once.

use std::collections::HashSet;

use seventh_house::ladder::{Climb, climbs};
use seventh_house::plan::Plan;
use seventh_house::act;

use super::act::{Around, Offer};
use super::stash::floor_of;
use super::BODY_M;
use crate::natives::{Entity, Game};

/// How far from its foot, or from where one steps off, the key is for it.
const REACH_M: f32 = 1.0;
/// How fast one goes, and how long it takes at least and at most.
const CLIMBS_MPS: f32 = 2.4;
const WALKS_MPS: f32 = 3.0;
const TAKES_MS: std::ops::RangeInclusive<u64> = 1_200..=1_800;
const DRIFT_M: f32 = 0.02;
/// Something else put the body elsewhere.
const MOVED_M: f32 = 1.5;
/// Seen on the ladder, and not on one of the floors.
const BESIDE_M: f32 = 0.5;
const OFF_FLOOR_M: f32 = 0.25;
/// Once up or down, when it is looked at whether one stands there.
const LOOK_AFTER_MS: u64 = 700;

#[derive(Clone, Copy, Debug)]
struct On {
    ped: Entity,
    climb: Climb,
    up: bool,
    since: u64,
    /// The steps to its foot, and the climb.
    walks: u64,
    takes: u64,
    /// Where they stood.
    from: [f32; 3],
    root: [f32; 3],
    heading: f32,
    /// How far off it the body was found at most.
    drift: f32,
}

#[derive(Default)]
pub(super) struct Ladders {
    all: Vec<Climb>,
    /// The plan's own middle, on the ground floor.
    zero: [f32; 3],
    on: Option<On>,
    /// Who was let go where, to say how it went.
    done: Option<(Entity, bool, [f32; 3], f32, u64)>,
    logged: HashSet<bool>,
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

impl Ladders {
    pub fn is_on(&self) -> bool {
        self.on.is_some()
    }

    /// The middle of a body, so far of the way up.
    fn body(&self, c: &Climb, k: f64) -> [f32; 3] {
        let f = c.feet(k);
        [self.zero[0] + f[0] as f32 / 100.0, self.zero[1] + f[1] as f32 / 100.0, self.zero[2] + f[2] as f32 / 100.0 + BODY_M]
    }

    /// Whether a body that does not move is on a ladder of this home, between its floors.
    pub fn holds(&self, pos: [f32; 3]) -> bool {
        self.all.iter().any(|c| self.is_there(c, pos))
    }

    fn is_there(&self, c: &Climb, pos: [f32; 3]) -> bool {
        let (low, high) = (self.body(c, 0.0)[2], self.body(c, 1.0)[2]);
        let between = (low + OFF_FLOOR_M..high + 0.1).contains(&pos[2]) && (pos[2] - high).abs() > 0.03;
        // Over the last steps the floor above is right under the feet.
        let line = |k: i32| self.body(c, f64::from(k) / 40.0);
        between && (0..=40).map(line).any(|q| far(q, pos) < if q[2] > high - OFF_FLOOR_M { 0.15 } else { BESIDE_M })
    }

    /// Out of here, or dead: the body is the game's again at once. One that was still on the ladder
    /// stands at the nearer end of it, never half way.
    pub fn stop(&mut self, g: &mut impl Game) {
        self.all.clear();
        self.done = None;
        // Forgotten once it is free only: an error on the way is not to leave a body held.
        let Some(on) = self.on else { return };
        if !g.entity_exists(on.ped) {
            self.on = None;
            return;
        }
        let there = g.coords(on.ped).is_some_and(|p| far(p, on.root) < MOVED_M);
        if there && !g.is_dead(on.ped) {
            let [low, high] = [0.0, 1.0].map(|k| self.body(&on.climb, k));
            let to = if on.root[2] - low[2] < high[2] - on.root[2] { low } else { high };
            g.set_coords_no_offset(on.ped, to);
        }
        on.free(g);
        self.on = None;
        tracing::info!("online: home: ladder: left on the way, the body is free");
    }

    /// One frame in a home, on foot; `None`: no ladder here, the key is for something else.
    pub fn frame(&mut self, g: &mut impl Game, a: &Around) -> Option<Offer> {
        if self.on.is_some() {
            self.go_on(g, a);
            return Some(Offer::default());
        }
        self.look_back(g, a.now);
        let zero = floor_of(a.floor, a.plan);
        if !has_any(a.plan) {
            self.all.clear();
            return None;
        }
        (self.zero, self.all) = (zero, climbs(a.plan));
        if g.is_dead(a.ped) {
            return None;
        }
        let (climb, up) = self.near(a)?;
        // One at a time.
        if a.others.iter().any(|(_, o)| self.is_there(&climb, *o)) {
            return None;
        }
        if a.acted {
            self.begin(g, a, climb, up);
            return Some(Offer::default());
        }
        Some(Offer { act: Some(if up { "Monter" } else { "Descendre" }), ..Offer::default() })
    }

    /// The ladder whose foot or whose top the player is at, and whether they go up.
    fn near(&self, a: &Around) -> Option<(Climb, bool)> {
        let cm = |p: [f32; 3]| [0, 1].map(|k| ((p[k] - self.zero[k]) * 100.0).round() as i32);
        let all = self.all.iter().flat_map(|c| [(c, true), (c, false)]).filter_map(|(c, up)| {
            let end = self.body(c, if up { 0.0 } else { 1.0 });
            let off = (end[0] - a.pos[0]).hypot(end[1] - a.pos[1]);
            let storey = c.storey + usize::from(!up);
            let (walls, openings) = match storey.checked_sub(1) {
                None => (&a.plan.walls, &a.plan.openings),
                Some(n) => a.plan.above.get(n).map(|s| (&s.walls, &s.openings))?,
            };
            let here = off < REACH_M && (end[2] - a.pos[2]).abs() < 0.6 && !act::walled(walls, openings, cm(a.pos), cm(end));
            here.then_some((off, *c, up))
        });
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, c, up)| (c, up))
    }

    fn begin(&mut self, g: &mut impl Game, a: &Around, climb: Climb, up: bool) {
        let first = self.body(&climb, if up { 0.0 } else { 1.0 });
        let long = climb.long() as f32 / 100.0;
        g.freeze(a.ped, true);
        g.solid(a.ped, false);
        self.on = Some(On {
            ped: a.ped,
            climb,
            up,
            since: a.now,
            walks: (far(a.pos, first) / WALKS_MPS * 1_000.0) as u64,
            takes: ((long / CLIMBS_MPS * 1_000.0) as u64).clamp(*TAKES_MS.start(), *TAKES_MS.end()),
            from: a.pos,
            root: a.pos,
            heading: (climb.turn as f32).to_radians(),
            drift: 0.0,
        });
    }

    fn go_on(&mut self, g: &mut impl Game, a: &Around) {
        let Some(mut on) = self.on else { return };
        if on.ped != a.ped || g.is_dead(a.ped) || far(a.pos, on.root) > MOVED_M {
            tracing::info!("online: home: ladder: the body went elsewhere, at {:.2?}: it is free", a.pos);
            if g.entity_exists(on.ped) {
                on.free(g);
            }
            self.on = None;
            return;
        }
        let gone = a.now.saturating_sub(on.since);
        let (first, last) = if on.up { (0.0, 1.0) } else { (1.0, 0.0) };
        if gone >= on.walks + on.takes {
            let to = self.body(&on.climb, last);
            g.set_coords_no_offset(on.ped, to);
            g.set_heading(on.ped, on.heading);
            on.free(g);
            self.on = None;
            self.done = Some((on.ped, on.up, to, on.drift, a.now));
            return;
        }
        on.drift = on.drift.max(far(a.pos, on.root));
        on.root = if gone < on.walks {
            let (k, to) = (gone as f32 / on.walks as f32, self.body(&on.climb, first));
            std::array::from_fn(|i| on.from[i] + (to[i] - on.from[i]) * k)
        } else {
            let k = (gone - on.walks) as f64 / on.takes as f64;
            // Slow at both ends.
            let k = k * k * (3.0 - 2.0 * k);
            self.body(&on.climb, first + (last - first) * k)
        };
        if far(a.pos, on.root) > DRIFT_M {
            g.hold_at(on.ped, on.root);
        }
        if g.heading(on.ped).is_some_and(|h| (h - on.heading).sin().abs() > 0.03 || (h - on.heading).cos() < 0.0) {
            g.set_heading(on.ped, on.heading);
        }
        self.on = Some(on);
    }

    /// The first time each way, the log says where one was left and where one stands since.
    fn look_back(&mut self, g: &mut impl Game, now: u64) {
        let Some((ped, up, to, drift, at)) = self.done else { return };
        if now.saturating_sub(at) < LOOK_AFTER_MS {
            return;
        }
        self.done = None;
        let Some(pos) = g.coords(ped) else { return };
        let fell = to[2] - pos[2];
        if fell > 0.6 || self.logged.insert(up) {
            let way = if up { "up" } else { "down" };
            tracing::info!("online: home: ladder: {way}, left at {to:.2?}, {:.2} m off it on the way at most; {LOOK_AFTER_MS} ms later at {pos:.2?}{}", drift, if fell > 0.6 { ": fell" } else { "" });
        }
    }
}

fn has_any(plan: &Plan) -> bool {
    plan.stairs.iter().chain(plan.above.iter().flat_map(|s| &s.stairs)).any(|s| s.ladder)
}

impl On {
    /// Solid before it can fall.
    fn free(&self, g: &mut impl Game) {
        g.solid(self.ped, true);
        g.freeze(self.ped, false);
    }
}
