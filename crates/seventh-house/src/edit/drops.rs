//! Where the deliveries go ([`Drop`]), placed one after the other from above with the tool of the
//! bases ([`super::yard`]), over the whole map: the camera goes from one to the next.

use serde::{Deserialize, Serialize};

use super::overlay::Tint;
use super::yard::{Form, Kind, Spot, Step, Yard};
use crate::haul::{self, Drop, APART_M, DROP_M, MOST_DROPS};

const POINT: usize = 0;
/// More than is asked for: what is sent is rounded ([`short`]), and is to pass all the same.
const HAIR_M: f32 = 0.05;
const KINDS: [Kind; 1] = [
    // A road may be on a bridge.
    Kind { step: Step::Drops, name: "Point", most: MOST_DROPS, form: Form::Ring(DROP_M as f64 * 100.0), arrow: None, turns: false, towards: false, roofs: true, ink: Some(Tint::Held) },
];

/// What the page shows of it. Places are in metres, on the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub points: Vec<[i32; 2]>,
    /// The one picked, from 1; 0: none.
    pub chosen: usize,
    /// What the camera looks at, to the nearest 20 m.
    pub here: [i32; 2],
    /// How often a point was let go too near another one, and did not stay.
    pub turned_away: u32,
    pub undo: bool,
    pub redo: bool,
    pub top: bool,
}

/// To the centimetre: all of them go in one call.
fn short(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

impl Yard {
    /// To place the drop points, from this place, `[x, y, z, heading]` in the world, with those
    /// there are.
    pub fn for_drops(at: [f32; 4], known: &[Drop]) -> Yard {
        let mut y = Yard::with(at, &KINDS, &[], vec![known.iter().map(|d| [d.at[0], d.at[1], d.at[2], 0.0]).collect()]);
        y.command(super::YardDo::Step { step: Step::Drops });
        y
    }

    pub fn drops(&self) -> Vec<Drop> {
        self.places(POINT).iter().map(|p| Drop { id: 0, at: [short(p[0]), short(p[1]), short(p[2])] }).collect()
    }

    pub fn drops_view(&self) -> View {
        let here = self.looked_at();
        View {
            points: self.places(POINT).iter().map(|p| [p[0].round() as i32, p[1].round() as i32]).collect(),
            chosen: self.chosen_now().map_or(0, |i| i + 1),
            here: [here[0], here[1]].map(|v| (v / 20.0).round() as i32 * 20),
            turned_away: self.turned_away,
            undo: self.may_undo(),
            redo: self.may_redo(),
            top: self.camera.is_top(),
        }
    }

    /// Whether another point than the `i`th is too near to one there.
    pub(super) fn is_too_near(&self, i: Option<usize>, s: &Spot) -> bool {
        let at = self.world(s.at);
        self.now.spots[POINT].iter().enumerate().any(|(j, o)| Some(j) != i && haul::flat(at, self.world(o.at)) < APART_M + HAIR_M)
    }

    pub(super) fn any_too_near(&self) -> bool {
        self.now.spots[POINT].iter().enumerate().any(|(i, s)| self.is_too_near(Some(i), s))
    }

    /// The point after or before the one picked, from 1, all round; the first, or the last, when
    /// none is.
    pub(super) fn beside(&self, after: bool) -> usize {
        let n = self.now.spots[POINT].len();
        match (self.chosen_now(), after) {
            _ if n == 0 => 0,
            (Some(i), true) => (i + 1) % n + 1,
            (Some(i), false) => (i + n - 1) % n + 1,
            (None, true) => 1,
            (None, false) => n,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::yard::tests::Hands;
    use super::super::{vk, Mods, YardDo};
    use super::*;

    const AT: [f32; 4] = [1_000.0, -500.0, 12.0, 0.0];

    fn all(n: usize) -> Vec<Drop> {
        (0..n).map(|i| Drop { id: i as i64 + 1, at: [1_000.0 + 400.0 * i as f32, -500.0, 12.0 + 40.0 * i as f32] }).collect()
    }

    fn x(h: &Hands) -> Vec<i32> {
        h.0.drops_view().points.iter().map(|p| p[0]).collect()
    }

    fn key(h: &mut Hands, key: u8) -> usize {
        assert!(h.0.key(key, Mods::default()));
        h.0.drops_view().chosen
    }

    #[test]
    fn points_are_placed_dragged_removed_and_taken_back_in_one_view() {
        let mut h = Hands::with(Yard::for_drops(AT, &[]));
        assert!(h.0.drops().is_empty() && !h.0.is_dirty());
        h.click(1_004.0, -497.0);
        assert!(h.0.is_dirty() && !h.0.holds());
        let at = h.0.drops()[0].at;
        assert!((at[0] - 1_004.0).abs() < 0.15 && (at[1] + 497.0).abs() < 0.15 && (at[2] - 12.4).abs() < 0.15, "on the ground: {at:?}");
        assert_eq!(h.0.overlay().labels[0].text, "Point 1");
        h.0.is_kept();
        h.drag([1_004.0, -497.0], [990.0, -505.0]);
        assert_eq!((x(&h), h.0.is_dirty()), (vec![990], true));
        // Away, and the next one there.
        h.0.visit([2_000.0, 300.0, 112.0]);
        h.0.step(0.2, &[], Mods::default(), &mut |q| Some(12.0 + (q[0] - 1_000.0) * 0.1));
        assert_eq!(h.0.drops_view().here, [2_000, 300]);
        h.click_at([2_001.0, 300.0, 112.1]);
        assert_eq!((x(&h), h.0.drops_view().chosen), (vec![990, 2_001], 2));
        assert!(h.0.key(vk::DELETE, Mods::default()));
        assert_eq!(x(&h), [990]);
        h.0.command(YardDo::Undo);
        assert_eq!(x(&h), [990, 2_001]);
        assert_eq!(haul::check_drops(&h.0.drops()), Ok(()));
    }

    #[test]
    fn one_too_near_another_does_not_stay() {
        let mut h = Hands::with(Yard::for_drops(AT, &all(1)));
        h.click(1_020.0, -500.0);
        assert_eq!((x(&h), h.0.drops_view().turned_away, h.0.is_dirty()), (vec![1_000], 1, false));
        // Nor one dragged there: it is where it was.
        let mut h = Hands::with(Yard::for_drops(AT, &[all(1)[0], Drop { id: 2, at: [1_310.0, -500.0, 43.0] }]));
        h.0.visit([1_310.0, -500.0, 43.0]);
        h.0.step(0.2, &[], Mods::default(), &mut |_| None);
        h.drag([1_310.0, -500.0], [1_295.0, -500.0]);
        assert_eq!((x(&h), h.0.drops_view().turned_away, h.0.holds()), (vec![1_000, 1_310], 1, false));
        h.drag([1_310.0, -500.0], [1_325.0, -500.0]);
        assert_eq!((x(&h), h.0.drops_view().turned_away), (vec![1_000, 1_325], 1));
    }

    #[test]
    fn nothing_is_placed_before_the_ground_is_there() {
        let mut h = Hands::with(Yard::for_drops(AT, &[]));
        let at = h.0.camera.place([0.0, 0.0, 0.0], 16.0 / 9.0).unwrap();
        for left in [false, true, false] {
            let ray = Some(h.0.camera.ray(at.0, at.1, 16.0 / 9.0));
            h.0.pointer(super::super::Pointer { ray, left, ..Default::default() }, &mut |_| None);
        }
        assert!(h.0.drops().is_empty());
    }

    #[test]
    fn one_goes_from_point_to_point_and_there_are_no_more_than_that() {
        let known = all(MOST_DROPS);
        let mut h = Hands::with(Yard::for_drops(AT, &known));
        assert_eq!((h.0.is_dirty(), h.0.drops().len(), h.0.drops_view().chosen), (false, MOST_DROPS, 0));
        assert_eq!([key(&mut h, b'N'), key(&mut h, b'N'), key(&mut h, b'B'), key(&mut h, b'B')], [1, 2, 1, MOST_DROPS]);
        // There at once, as high as it is.
        assert_eq!(h.0.looked_at().map(f32::round), known[MOST_DROPS - 1].at);
        h.0.command(YardDo::See { n: 99 });
        h.0.command(YardDo::See { n: 0 });
        assert_eq!(h.0.drops_view().chosen, MOST_DROPS);
        h.0.command(YardDo::See { n: 3 });
        assert_eq!(h.0.drops_view().here[0], 1_800);
        h.0.command(YardDo::Centre);
        assert_eq!(h.0.drops_view().chosen, 3);
        h.0.visit([1_000.0, 900.0, 12.0]);
        h.click_at([1_000.0, 900.0, 12.0]);
        assert_eq!((h.0.drops().len(), h.0.drops_view().turned_away), (MOST_DROPS, 0));
        h.0.command(YardDo::Clear);
        assert!(h.0.drops().is_empty());
        assert_eq!(key(&mut h, b'N'), 0);
        h.0.command(YardDo::Undo);
        assert_eq!(h.0.drops().len(), MOST_DROPS);
    }
}
