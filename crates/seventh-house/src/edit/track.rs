//! The track of a race ([`Track`]), drawn from above with the tool of the bases ([`super::yard`]):
//! where the cars start, then what they drive through, in its order. A click on the way between two
//! gates puts one more there.

use serde::{Deserialize, Serialize};

use super::geo::{self, P};
use super::overlay::{Line, Overlay, Tint};
use super::yard::{sentence, turn_of, Form, Kind, Step, Yard, OVER};
use crate::race::{Gate, Track, GATES, RACERS, USUAL_WIDE, WIDE};

const START: usize = 0;
const GATE: usize = 1;
const KINDS: [Kind; 2] = [
    Kind { step: Step::Start, name: "Départ", most: 1, form: Form::Ring(150.0), arrow: Some((420.0, 110.0)), turns: true, towards: false, roofs: true, ink: Some(Tint::Held) },
    // A way may be on a bridge.
    Kind { step: Step::Gates, name: "Passage", most: *GATES.end(), form: Form::Bar(140.0), arrow: Some((420.0, 130.0)), turns: true, towards: false, roofs: true, ink: Some(Tint::Held) },
];
/// The place of a car of the grid, wide and long.
const CAR: [f64; 2] = [200.0, 470.0];

/// What the page shows of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub step: Step,
    pub start: bool,
    pub gates: usize,
    /// It comes back to its start.
    pub closed: bool,
    /// The gate picked, or the last: its number from 1, and how wide it is, in metres. 0: none.
    pub gate: usize,
    pub wide: i32,
    /// Of a lap, in metres.
    pub long: i32,
    pub undo: bool,
    pub redo: bool,
    pub dirty: bool,
    pub top: bool,
    /// Why it cannot be kept as it is.
    pub refused: Option<String>,
}

/// As wide as a gate may be, in centimetres.
pub(super) fn wide(cm: f64) -> f64 {
    cm.clamp(f64::from(*WIDE.start()) * 100.0, f64::from(*WIDE.end()) * 100.0)
}

/// To the centimetre: a track goes in one call.
fn short(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

impl Yard {
    /// To draw a track: a new one around this place, `[x, y, z, heading]` in the world, or the one
    /// there is, from its start.
    pub fn for_track(at: [f32; 4], known: Option<&Track>) -> Yard {
        let gates: Vec<[f32; 4]> = known.map_or_else(Vec::new, |t| t.gates.iter().map(|g| [g.at[0], g.at[1], g.at[2], g.turn]).collect());
        let start = known.map(|t| t.start);
        let mut y = Yard::with(start.unwrap_or(at), &KINDS, &[], vec![start.into_iter().collect(), gates]);
        y.now.round = known.is_none_or(|t| t.closed);
        for (s, g) in y.now.spots[GATE].iter_mut().zip(known.iter().flat_map(|t| &t.gates)) {
            s.wide = f64::from(g.wide) * 100.0;
        }
        y.is_kept();
        y.command(super::YardDo::Step { step: Step::Start });
        y
    }

    pub(super) fn is_track(&self) -> bool {
        self.has_step(Step::Start)
    }

    /// The places of the track: the rest of it is not drawn. Without a start it has one at 0.
    pub fn track(&self) -> Track {
        let gate = |(p, s): ([f32; 4], &super::yard::Spot)| Gate { at: [short(p[0]), short(p[1]), short(p[2])], turn: (p[3] * 1_000.0).round() / 1_000.0, wide: short((s.wide * 0.01) as f32) };
        Track {
            start: self.places(START).pop().unwrap_or_default(),
            gates: self.places(GATE).into_iter().zip(&self.now.spots[GATE]).map(gate).collect(),
            closed: self.now.round,
            ..Track::default()
        }
    }

    /// Why it cannot be raced on as it is drawn.
    pub fn track_refused(&self) -> Option<String> {
        match () {
            _ if self.now.spots[START].is_empty() => Some("Il manque le départ.".into()),
            _ if self.now.spots[GATE].is_empty() => Some("Il manque les passages.".into()),
            _ => self.track().check_way().err().map(|why| sentence(&why)),
        }
    }

    pub fn track_view(&self) -> View {
        let gates = &self.now.spots[GATE];
        let gate = self.picked_of(Step::Gates).or(gates.len().checked_sub(1));
        View {
            step: self.step_now(),
            start: !self.now.spots[START].is_empty(),
            gates: gates.len(),
            closed: self.now.round,
            gate: gate.map_or(0, |i| i + 1),
            wide: gate.map_or(0, |i| (gates[i].wide * 0.01).round() as i32),
            long: if self.now.spots[START].is_empty() { 0 } else { self.track().long().round() as i32 },
            undo: self.may_undo(),
            redo: self.may_redo(),
            dirty: self.is_dirty(),
            top: self.camera.is_top(),
            refused: self.track_refused(),
        }
    }

    /// What comes before one more gate at the end.
    pub(super) fn before_last(&self) -> Option<[f64; 3]> {
        self.now.spots[GATE].last().or(self.now.spots[START].first()).map(|s| s.at)
    }

    /// As wide as the one before it.
    pub(super) fn put_wide(&self, kind: usize) -> f64 {
        match self.is_track() && kind == GATE {
            true => self.now.spots[GATE].last().map_or(f64::from(USUAL_WIDE) * 100.0, |s| s.wide),
            false => 0.0,
        }
    }

    /// On the way from one gate to the next: which one would be there, and how it is turned.
    pub(super) fn between(&self, kind: usize, q: [f64; 3]) -> Option<(usize, f64)> {
        if !self.is_track() || kind != GATE {
            return None;
        }
        let flat = |q: [f64; 3]| -> P { [q[0], q[1]] };
        let gates = &self.now.spots[GATE];
        let mut from = self.now.spots[START].first().map(|s| s.at);
        for (i, g) in gates.iter().enumerate() {
            if let Some(a) = from.replace(g.at) {
                let (along, off) = geo::along(flat(a), flat(g.at), flat(q));
                let on = geo::add(flat(a), geo::mul(geo::unit(geo::sub(flat(g.at), flat(a))), along));
                if (0.0..=geo::far(flat(a), flat(g.at))).contains(&along) && self.near([on[0], on[1], q[2]], q) && off.is_finite() {
                    return Some((i, turn_of(a, g.at)));
                }
            }
        }
        None
    }

    /// The way from gate to gate, the line of a circuit, and the places of the grid.
    pub(super) fn way_over(&self, o: &mut Overlay) {
        let up = |q: [f32; 3]| [q[0], q[1], q[2] + OVER as f32 * 0.01];
        let mut line = |a: [f32; 3], b: [f32; 3], tint: Tint, wide: f32| o.lines.push(Line { from: up(a), to: up(b), tint, wide });
        let t = self.track();
        let has = !self.now.spots[START].is_empty();
        let mut from = has.then_some([t.start[0], t.start[1], t.start[2]]);
        let way = if has { t.lap() } else { t.gates.clone() };
        for g in &way {
            if let Some(a) = from.replace(g.at) {
                line(a, g.at, Tint::Good, 3.0);
            }
        }
        if !has {
            return;
        }
        if let (true, Some(g)) = (t.closed, way.last()) {
            let [a, b] = g.ends();
            line(a, b, Tint::Good, 6.0);
        }
        for n in 0..usize::from(*RACERS.end()) {
            let [x, y, z, turn] = t.place(n);
            let (s, c) = turn.sin_cos();
            let [w, l] = CAR.map(|v| (v * 0.005) as f32);
            let at = |r: f32, a: f32| [x + c * r - s * a, y + s * r + c * a, z];
            let box_ = [at(-w, -l), at(w, -l), at(w, l), at(-w, l)];
            for k in 0..4 {
                line(box_[k], box_[(k + 1) % 4], Tint::Handle, 1.5);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::yard::tests::Hands;
    use super::super::{vk, Mods, YardDo};
    use super::*;

    const AT: [f32; 4] = [1_000.0, -500.0, 12.0, 0.0];

    fn to(h: &mut Hands, step: Step) {
        h.0.command(YardDo::Step { step });
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.15
    }

    /// A start and two gates: to the north, then to the west.
    fn drawn() -> Hands {
        let mut h = Hands::with(Yard::for_track(AT, None));
        h.click(1_002.0, -511.0);
        to(&mut h, Step::Gates);
        h.click(1_002.0, -493.0);
        h.click(984.0, -493.0);
        h
    }

    #[test]
    fn a_track_is_drawn_and_says_what_is_missing() {
        let mut h = Hands::with(Yard::for_track(AT, None));
        let missing = |h: &Hands, what: &str| assert!(h.0.track_refused().unwrap().contains(what), "{what}: {:?}", h.0.track_refused());
        assert!(h.0.track_view().step == Step::Start && !h.0.track_view().dirty && h.0.track_view().closed);
        missing(&h, "manque le départ");
        h.click(1_002.0, -511.0);
        missing(&h, "manque les passages");
        to(&mut h, Step::Gates);
        h.click(1_002.0, -493.0);
        missing(&h, "de 2 à 60");
        h.click(984.0, -493.0);
        // Too small to race on, and long enough with the gates farther.
        missing(&h, "parcours fait");
        let t = h.0.track();
        assert!(near(t.start[0], 1_002.0) && near(t.start[1], -511.0) && t.closed && t.gates.len() == 2, "{t:?}");
        // Each looks away from what is before it.
        assert!(t.gates[0].turn.abs() < 0.03 && near(t.gates[1].turn, std::f32::consts::FRAC_PI_2), "{t:?}");
        assert!(t.gates.iter().all(|g| g.wide == USUAL_WIDE));
        let labels: Vec<String> = h.0.overlay().labels.into_iter().map(|l| l.text).collect();
        assert_eq!(labels, ["Départ", "1", "2"]);
        h.0.command(YardDo::Round { on: false });
        assert_eq!(h.0.overlay().labels.last().unwrap().text, "Arrivée");
        assert!(!h.0.track().closed && h.0.track_view().dirty);
        h.0.command(YardDo::Undo);
        assert!(h.0.track().closed);
    }

    #[test]
    fn a_gate_is_put_between_two_dragged_widened_and_removed() {
        let mut h = drawn();
        h.click(991.0, -493.0);
        let x = |h: &Hands| h.0.track().gates.iter().map(|g| g.at[0].round()).collect::<Vec<_>>();
        assert_eq!(x(&h), [1_002.0, 991.0, 984.0], "on the way between the two");
        assert!(near(h.0.track().gates[1].turn, std::f32::consts::FRAC_PI_2));
        assert_eq!((h.0.track_view().gate, h.0.track_view().wide), (2, 16));
        h.0.command(YardDo::Widen { by: 4 });
        assert_eq!(h.0.track().gates.iter().map(|g| g.wide).collect::<Vec<_>>(), [16.0, 20.0, 16.0]);
        h.0.command(YardDo::Widen { by: -90 });
        assert_eq!(h.0.track().gates[1].wide, *WIDE.start());
        h.drag([991.0, -493.0], [991.0, -500.0]);
        let g = h.0.track().gates[1];
        assert!(near(g.at[1], -500.0) && near(g.turn, std::f32::consts::FRAC_PI_2), "{g:?}");
        h.0.command(YardDo::Turn { by: 90 });
        assert!(near(h.0.track().gates[1].turn.abs(), std::f32::consts::PI));
        // The one just held goes, not the last; then the last.
        assert!(h.0.key(vk::DELETE, Mods::default()));
        assert_eq!(x(&h), [1_002.0, 984.0]);
        h.0.command(YardDo::Delete);
        assert_eq!(x(&h), [1_002.0]);
        h.0.command(YardDo::Undo);
        h.0.command(YardDo::Undo);
        assert_eq!(x(&h), [1_002.0, 991.0, 984.0]);
        // Only a gate is widened.
        to(&mut h, Step::Start);
        let was = h.0.track();
        h.0.command(YardDo::Widen { by: 4 });
        assert_eq!(h.0.track(), was);
    }

    #[test]
    fn a_track_drawn_again_is_the_one_kept() {
        let t = crate::race::track();
        let mut y = Yard::for_track([0.0; 4], Some(&t));
        assert!(!y.track_view().dirty && y.track_refused().is_none(), "{:?}", y.track_refused());
        let b = y.track();
        assert!(b.closed && b.gates.len() == 4 && b.gates.iter().zip(&t.gates).all(|(a, b)| (0..3).all(|k| near(a.at[k], b.at[k])) && a.wide == b.wide));
        assert!(b.gates.iter().zip(&t.gates).all(|(a, b)| (a.turn - b.turn).sin().abs() < 0.01));
        assert_eq!(y.track_view().long, t.long().round() as i32);
        // No more than that.
        y.command(YardDo::Step { step: Step::Gates });
        let most = Track { gates: (0..*GATES.end()).map(|i| Gate { at: [0.0, 20.0 * i as f32, 0.0], ..t.gates[0] }).collect(), ..t };
        let mut h = Hands::with(Yard::for_track(AT, Some(&Track { start: AT, ..most })));
        to(&mut h, Step::Gates);
        h.click(1_003.0, -497.0);
        assert_eq!(h.0.track().gates.len(), *GATES.end());
    }
}
