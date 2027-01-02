//! What lies around Jason and Lucia ([`crate::deal`]), placed with the tool of the bases
//! ([`super::yard`]) from as near as one likes. What is under the pointer is the objects themselves,
//! as big as the game says they are: they are taken where they are seen, and lie on one another.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::camera::Camera;
use super::geo::{self, P};
use super::overlay::{Label, Line, Overlay, Tint};
use super::ray::Ray;
use super::yard::{Form, Held, Kind, Spot, Step, Yard, OVER};
use crate::deal::{Prop, MOST_PROPS, OBJECTS, SET_M};

const THING: usize = 0;
const KINDS: [Kind; 1] = [Kind { step: Step::Things, name: "", most: MOST_PROPS, form: Form::Thing, arrow: None, turns: true, towards: false, roofs: false, ink: None }];
/// How high one is thought to be until the game says it.
const HIGH_CM: f64 = 10.0;
/// What is under something may be this much over its foot: it is sunk in it.
const SUNK_CM: f64 = 15.0;
/// More than is asked for: what is sent is rounded.
const HAIR_M: f64 = 0.05;
/// Small things are taken from a little beside them, in parts of the camera's distance.
const TAKES: f64 = 0.006;

/// What the page shows of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub placed: usize,
    /// The object each click lays down, by its place in [`OBJECTS`].
    pub hand: Option<u16>,
    /// The object that is picked.
    pub chosen: Option<u16>,
    /// How often one was let go too far from them, and did not stay.
    pub turned_away: u32,
    pub undo: bool,
    pub redo: bool,
    pub dirty: bool,
    pub top: bool,
}

#[derive(Debug, Default)]
pub(super) struct Things {
    hand: Option<u16>,
    /// How the one in hand is turned, and how high it is over what is under it.
    turn: f64,
    up: f64,
    /// The one the pointer is on.
    over: Option<usize>,
    /// The lowest and highest corner of each from its origin, as the game says it.
    sizes: HashMap<u16, [[f64; 3]; 2]>,
}

fn flat(q: [f64; 3]) -> P {
    [q[0], q[1]]
}

impl Yard {
    /// To lay out what is around them, `[x, y, z, heading]` in the world, with what there is.
    pub fn for_things(at: [f32; 4], known: &[Prop]) -> Yard {
        let mut y = Yard::with(at, &KINDS, &[], vec![vec![]]);
        y.camera = Camera::close(f64::from(at[3]).to_degrees() + 180.0);
        y.now.spots[THING] = known.iter().map(|p| Spot { at: y.of_world(p.at), turn: f64::from(p.turn), flat: 0, wide: 0.0, what: p.what }).collect();
        y.command(super::YardDo::Step { step: Step::Things });
        y.is_kept();
        y
    }

    fn prop(&self, s: &Spot) -> Prop {
        Prop { what: s.what, at: self.world(s.at), turn: s.turn.rem_euclid(360.0) as f32 }
    }

    pub fn things(&self) -> Vec<Prop> {
        self.now.spots[THING].iter().map(|s| self.prop(s)).collect()
    }

    /// The same with the one in hand, where it would be laid down.
    pub fn things_seen(&self) -> Vec<Prop> {
        self.now.spots[THING].iter().chain(&self.ghost_thing()).map(|s| self.prop(s)).collect()
    }

    pub fn things_view(&self) -> View {
        View {
            placed: self.now.spots[THING].len(),
            hand: self.things.hand,
            chosen: self.chosen_now().map(|i| self.now.spots[THING][i].what),
            turned_away: self.turned_away,
            undo: self.may_undo(),
            redo: self.may_redo(),
            dirty: self.is_dirty(),
            top: self.camera.is_top(),
        }
    }

    /// Those whose size the game has yet to say, by their place in [`OBJECTS`].
    pub fn unmeasured(&self) -> Vec<u16> {
        let mut all: Vec<u16> = self.now.spots[THING].iter().map(|s| s.what).chain(self.things.hand).filter(|w| !self.things.sizes.contains_key(w)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The lowest and highest corner of one from its origin, in metres.
    pub fn measure(&mut self, what: u16, (low, high): ([f32; 3], [f32; 3])) {
        if (0..3).all(|k| low[k].is_finite() && high[k].is_finite() && low[k] <= high[k]) {
            self.things.sizes.insert(what, [low, high].map(|c| c.map(|v| f64::from(v) * 100.0)));
        }
    }

    fn size(&self, what: u16) -> [[f64; 3]; 2] {
        self.things.sizes.get(&what).copied().unwrap_or_else(|| {
            let [w, d] = OBJECTS.get(usize::from(what)).map_or([20.0; 2], |o| o.size.map(f64::from));
            [[-w * 0.5, -d * 0.5, 0.0], [w * 0.5, d * 0.5, HIGH_CM]]
        })
    }

    pub(super) fn is_things(&self) -> bool {
        self.step_now() == Step::Things
    }

    /// Where the look goes into one, and where it meets its top, along the look.
    fn meets(&self, s: &Spot, ray: Ray, wider: f64) -> (Option<f64>, Option<f64>) {
        let [low, high] = self.size(s.what);
        let from = geo::turned(geo::sub(flat(ray.from), flat(s.at)), -s.turn);
        let way = geo::turned(flat(ray.way), -s.turn);
        let (from, way) = ([from[0], from[1], ray.from[2] - s.at[2]], [way[0], way[1], ray.way[2]]);
        let (mut first, mut last) = (0.0_f64, f64::INFINITY);
        for k in 0..3 {
            let (a, b) = (low[k] - wider, high[k] + wider);
            if way[k].abs() < 1e-9 {
                if !(a..=b).contains(&from[k]) {
                    return (None, None);
                }
                continue;
            }
            let (p, q) = ((a - from[k]) / way[k], (b - from[k]) / way[k]);
            (first, last) = (first.max(p.min(q)), last.min(p.max(q)));
        }
        let top = (high[2] - from[2]) / way[2];
        let on = |k: usize| (low[k]..=high[k]).contains(&(from[k] + way[k] * top));
        ((first <= last).then_some(first), (way[2] < -0.02 && top > 0.0 && on(0) && on(1)).then_some(top))
    }

    /// The one under the pointer.
    fn thing_under(&self, ray: Ray) -> Option<usize> {
        let wider = self.camera.distance() * TAKES;
        let all = self.now.spots[THING].iter().enumerate().filter_map(|(i, s)| Some((self.meets(s, ray, wider).0?, i)));
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, i)| i)
    }

    /// What is pulled or laid down, that lies on nothing of its own.
    fn held_thing(&self) -> Option<usize> {
        match self.held {
            Some(Held::Spot(i, _) | Held::Turning(i)) => Some(i),
            _ => None,
        }
    }

    /// Where the look ends: the ground, or the top of what lies before it.
    pub(super) fn on_things(&self, ray: Ray, end: Option<[f64; 3]>) -> Option<[f64; 3]> {
        let held = self.held_thing();
        let far = |q: [f64; 3]| (0..3).map(|k| (q[k] - ray.from[k]) * ray.way[k]).sum::<f64>();
        let tops = self.now.spots[THING].iter().enumerate().filter(|(i, _)| Some(*i) != held).filter_map(|(_, s)| self.meets(s, ray, 0.0).1);
        let top = tops.min_by(f64::total_cmp).filter(|t| end.is_none_or(|e| *t < far(e)));
        top.map(|t| ray.at(t)).or(end)
    }

    /// How high it is where this one stands: the ground, or the top of what it lies on.
    fn under_thing(&self, i: usize, ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) -> f64 {
        let s = self.now.spots[THING][i];
        let foot = s.at[2] + self.size(s.what)[0][2];
        let down = Ray { from: [s.at[0], s.at[1], foot + SUNK_CM], way: [0.0, 0.0, -1.0] };
        let tops = self.now.spots[THING].iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, o)| self.meets(o, down, 0.0).1);
        let top = tops.map(|t| down.at(t)[2]).max_by(f64::total_cmp);
        let floor = self.height(flat(s.at), foot, ground);
        top.into_iter().chain(floor).max_by(f64::total_cmp).unwrap_or(foot)
    }

    /// Where the origin of this object is, with its foot so much over `q`.
    fn rests(&self, what: u16, q: [f64; 3]) -> [f64; 3] {
        [q[0], q[1], q[2] + self.things.up - self.size(what)[0][2]]
    }

    /// Where the one that is pulled is now.
    pub(super) fn pulled(&self, i: usize, q: [f64; 3]) -> [f64; 3] {
        self.now.spots[THING].get(i).map_or(q, |s| self.rests(s.what, q))
    }

    fn ghost_thing(&self) -> Option<Spot> {
        let what = self.things.hand.filter(|_| self.held.is_none() && self.now.spots[THING].len() < MOST_PROPS)?;
        Some(Spot { at: self.rests(what, self.hover?), turn: self.things.turn, flat: 0, wide: 0.0, what })
    }

    pub(super) fn points_at(&mut self, ray: Option<Ray>) {
        self.things.over = ray.filter(|_| self.things.hand.is_none() && self.held.is_none()).and_then(|r| self.thing_under(r));
    }

    /// A press there: the one in hand is laid down, else the one under the pointer is taken.
    pub(super) fn press_thing(&mut self, q: [f64; 3], ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) {
        self.chosen = None;
        if let Some(s) = self.ghost_thing() {
            self.now.spots[THING].push(s);
            let i = self.now.spots[THING].len() - 1;
            (self.held, self.chosen) = (Some(Held::Turning(i)), Some(i));
        } else if let (None, Some(i)) = (self.things.hand, self.last.ray.and_then(|r| self.thing_under(r))) {
            let z = self.under_thing(i, ground);
            let s = self.now.spots[THING][i];
            self.things.up = s.at[2] + self.size(s.what)[0][2] - z;
            (self.held, self.chosen) = (Some(Held::Spot(i, [s.at[0] - q[0], s.at[1] - q[1], z - q[2]])), Some(i));
        }
    }

    /// One is farther from them than it may be.
    pub(super) fn any_too_far(&self) -> bool {
        let most = (f64::from(SET_M) - HAIR_M) * 100.0;
        self.now.spots[THING].iter().any(|s| s.at.iter().map(|v| v * v).sum::<f64>().sqrt() > most)
    }

    pub(super) fn hold_thing(&mut self, what: Option<u16>) {
        self.things.hand = what.filter(|w| usize::from(*w) < OBJECTS.len());
        (self.things.up, self.things.over, self.chosen) = (0.0, None, None);
    }

    /// Nothing more in hand; whether something was.
    pub(super) fn empty_hand(&mut self) -> bool {
        let had = self.things.hand.is_some();
        self.hold_thing(None);
        had
    }

    /// The one in hand, in degrees to the left; whether there is one.
    pub(super) fn turn_hand(&mut self, by: f64) -> bool {
        let has = self.things.hand.is_some();
        if has {
            self.things.turn = geo::round_turn(self.things.turn + by);
        }
        has
    }

    pub(super) fn raise_thing(&mut self, by: f64) {
        if self.things.hand.is_some() {
            self.things.up = (self.things.up + by).clamp(-200.0, 1_000.0);
        } else if let Some(i) = self.chosen_now() {
            self.change(|d| d.spots[THING][i].at[2] += by);
        }
    }

    /// The foot of the one picked and of the one under the pointer, and their names.
    pub(super) fn things_over(&self, o: &mut Overlay) {
        let chosen = self.chosen_now();
        let over = self.things.over.filter(|i| Some(*i) != chosen);
        let all = chosen.map(|i| (i, Tint::Held)).into_iter().chain(over.map(|i| (i, Tint::Hover)));
        let placed = all.filter_map(|(i, tint)| Some((*self.now.spots[THING].get(i)?, tint)));
        for (s, tint) in placed.chain(self.ghost_thing().map(|s| (s, Tint::Chosen))) {
            let [low, high] = self.size(s.what);
            let at = |x: f64, y: f64, z: f64| {
                let q = geo::add(flat(s.at), geo::turned([x, y], s.turn));
                self.world([q[0], q[1], s.at[2] + z])
            };
            let corners = [[low[0], low[1]], [high[0], low[1]], [high[0], high[1]], [low[0], high[1]]];
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                o.lines.push(Line { from: at(a[0], a[1], low[2] + 1.0), to: at(b[0], b[1], low[2] + 1.0), tint, wide: 2.5 });
            }
            let middle = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
            o.labels.push(Label { at: at(middle[0], middle[1], high[2] + OVER), text: OBJECTS[usize::from(s.what)].name.into(), tint });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::yard::tests::Hands;
    use super::super::{vk, Mods, YardDo};
    use super::*;
    use crate::deal::check;

    const AT: [f32; 4] = [1_000.0, -500.0, 12.0, 0.0];
    const TABLE: u16 = 42;
    const BRICK: u16 = 3;

    fn hands(known: &[Prop]) -> Hands {
        let mut h = Hands::with(Yard::for_things(AT, known));
        // Its origin is in the middle of its foot; a brick's in its middle.
        h.0.measure(TABLE, ([-0.9, -0.4, 0.0], [0.9, 0.4, 0.75]));
        h.0.measure(BRICK, ([-0.12, -0.09, -0.04], [0.12, 0.09, 0.04]));
        h
    }

    fn key(h: &mut Hands, key: u8) {
        assert!(h.0.key(key, Mods::default()), "{key}");
    }

    #[test]
    fn a_packet_is_laid_on_a_table_and_taken_from_it() {
        let mut h = hands(&[]);
        assert_eq!((h.0.things().len(), h.0.is_dirty()), (0, false));
        h.click(1_001.0, -500.0);
        assert!(h.0.things().is_empty(), "nothing in hand");
        h.0.command(YardDo::Hold { what: Some(TABLE) });
        assert_eq!(h.0.unmeasured(), Vec::<u16>::new());
        h.click(1_001.0, -500.0);
        assert_eq!((h.0.things().len(), h.0.things_view().chosen, h.0.things_view().dirty), (1, Some(TABLE), true));
        let table = h.0.things()[0];
        assert!((table.at[2] - 12.1).abs() < 0.05, "on the ground: {table:?}");
        h.0.command(YardDo::Hold { what: Some(BRICK) });
        // The same in hand: one more with each click, the second on the first.
        let top = table.at[2] + 0.75;
        h.click_at([1_001.0, -500.0, top]);
        h.click_at([1_001.0, -500.0, top + 0.08]);
        let all = h.0.things();
        assert!(all.len() == 3 && (all[1].at[2] - top - 0.04).abs() < 0.01 && (all[2].at[2] - top - 0.12).abs() < 0.01, "{all:?}");
        assert_eq!(h.0.things_seen().len(), 4, "the next one is seen under the pointer");
        // The hand empty, the one on top is pulled along the table.
        key(&mut h, vk::ESCAPE);
        assert_eq!((h.0.things_view().hand, h.0.things_seen().len()), (None, 3));
        h.drag_at([1_001.0, -500.0, top + 0.16], [1_001.5, -500.2, top + 0.16]);
        let moved = h.0.things()[2];
        assert!((moved.at[2] - top - 0.04).abs() < 0.02 && (moved.at[0] - 1_001.5).abs() < 0.15, "beside it, on the table: {moved:?}");
        assert_eq!(h.0.things()[1], all[1]);
        key(&mut h, vk::DELETE);
        h.0.command(YardDo::Undo);
        h.0.command(YardDo::Undo);
        assert_eq!(h.0.things(), all);
        assert_eq!(check(&h.0.things(), AT), Ok(()));
    }

    #[test]
    fn one_is_turned_and_raised_in_hand_or_once_it_lies_there() {
        let mut h = hands(&[Prop { what: BRICK, at: [1_001.0, -500.0, 12.14], turn: 350.0 }]);
        assert_eq!((h.0.things()[0].turn, h.0.is_dirty()), (350.0, false));
        h.click_at([1_001.0, -500.0, 12.18]);
        assert_eq!(h.0.things_view().chosen, Some(BRICK));
        key(&mut h, b'R');
        key(&mut h, b'E');
        key(&mut h, b'E');
        key(&mut h, b'F');
        let p = h.0.things()[0];
        assert!((p.turn - 5.0).abs() < 1e-3 && (p.at[2] - 12.19).abs() < 1e-3, "{p:?}");
        // Pulled, it stays as high over the ground as it was.
        h.drag_at([1_001.0, -500.0, 12.23], [1_003.0, -500.0, 12.43]);
        let p = h.0.things()[0];
        assert!((p.at[2] - (12.0 + (p.at[0] - 1_000.0) * 0.1) - 0.09).abs() < 0.02 && p.at[0] > 1_002.5, "{p:?}");
        h.0.command(YardDo::Hold { what: Some(BRICK) });
        key(&mut h, b'R');
        key(&mut h, b'E');
        h.click(1_000.0, -503.0);
        let p = h.0.things()[1];
        assert!((p.turn - 15.0).abs() < 1e-3 && (p.at[2] - 12.09).abs() < 0.01, "{p:?}");
    }

    #[test]
    fn nothing_lies_far_from_them_and_there_are_no_more_than_that() {
        let mut h = hands(&[Prop { what: BRICK, at: [1_010.0, -500.0, 13.04], turn: 0.0 }]);
        h.0.command(YardDo::Hold { what: Some(BRICK) });
        h.0.visit([1_031.0, -500.0, 15.1]);
        h.0.step(0.2, &[], Mods::default(), &mut |_| None);
        h.click(1_031.0, -500.0);
        assert_eq!((h.0.things().len(), h.0.things_view().turned_away), (1, 1));
        let many: Vec<Prop> = (0..MOST_PROPS).map(|i| Prop { what: BRICK, at: [990.0 + i as f32 * 0.3, -505.0, 12.0], turn: 0.0 }).collect();
        let mut h = hands(&many);
        h.0.command(YardDo::Hold { what: Some(TABLE) });
        h.click(1_001.0, -500.0);
        assert_eq!((h.0.things().len(), h.0.things_seen().len()), (MOST_PROPS, MOST_PROPS));
        h.0.command(YardDo::Hold { what: Some(999) });
        assert_eq!(h.0.things_view().hand, None);
        h.0.command(YardDo::Clear);
        assert!(h.0.things().is_empty() && h.0.is_dirty());
    }
}
