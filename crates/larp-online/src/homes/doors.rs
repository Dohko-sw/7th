//! The doors inside a home, opened and closed by hand. The server keeps how they stand
//! ([`seventh_house::talk::SWING`]); one's own moves at once, and goes back if it says no.

use std::collections::BTreeMap;

use seventh_house::shape::doors::Leaf;
use seventh_house::talk::Swing;

/// From a door to who moves it.
const REACH_M: f32 = 1.3;
/// One looks at it, or stands in it.
const LOOKED_AT: f32 = 0.35;
const IN_IT_M: f32 = 0.5;
/// The feet and the sill.
const STEP_M: f32 = 0.6;
/// A door is not moved again sooner.
const EVERY_MS: u64 = 400;

#[derive(Default)]
pub struct Doors {
    /// Told just before one goes in.
    before: Option<Vec<Swing>>,
    /// Those someone moved, as the server has them. None: it knows nothing of doors.
    known: Option<BTreeMap<u16, bool>>,
    /// Those asked for and not answered: how many times, and how the last one is to be.
    asked: BTreeMap<u16, (u32, bool)>,
    /// How they are shown: the two together.
    shown: BTreeMap<u16, bool>,
    next: u64,
}

/// The door before someone, and how well: the least is the best, as for the furniture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Before {
    pub door: u16,
    pub open: bool,
    pub score: f32,
}

impl Before {
    pub fn says(&self) -> &'static str {
        if self.open { "Fermer la porte" } else { "Ouvrir la porte" }
    }
}

impl Doors {
    /// How those are where the player goes now.
    pub fn told(&mut self, moved: Vec<Swing>) {
        self.before = Some(moved);
    }

    /// The player goes in.
    pub fn come_in(&mut self) {
        let moved = self.before.take();
        *self = Doors { known: moved.map(|m| m.iter().map(|s| (s.door, s.open)).collect()), ..Doors::default() };
        self.show();
    }

    pub fn are_known(&self) -> bool {
        self.known.is_some()
    }

    /// The server says a door moved.
    pub fn hear(&mut self, s: Swing) {
        if let Some(known) = &mut self.known {
            known.insert(s.door, s.open);
            self.show();
        }
    }

    /// The player moves one: what to ask the server.
    pub fn swing(&mut self, b: Before, now: u64) -> Option<Swing> {
        if now < self.next || self.known.is_none() {
            return None;
        }
        self.next = now + EVERY_MS;
        let to = !b.open;
        let times = self.asked.get(&b.door).map_or(0, |a| a.0) + 1;
        self.asked.insert(b.door, (times, to));
        self.show();
        Some(Swing { door: b.door, open: to })
    }

    /// The server answered, be it no: with nothing more asked, the door is as it says.
    pub fn answered(&mut self, door: u16) {
        if let Some(a) = self.asked.get_mut(&door) {
            a.0 -= 1;
            if a.0 == 0 {
                self.asked.remove(&door);
            }
            self.show();
        }
    }

    pub fn shown(&self) -> &BTreeMap<u16, bool> {
        &self.shown
    }

    fn show(&mut self) {
        self.shown = self.known.clone().unwrap_or_default();
        self.shown.extend(self.asked.iter().map(|(&door, a)| (door, a.1)));
    }

    /// The door before someone whose feet are there, `heading` in radians, among the leaves that
    /// move in the plan whose middle is `at`.
    pub fn before(&self, leaves: &[Leaf], at: [f32; 3], feet: [f32; 3], heading: f32) -> Option<Before> {
        let (sin, cos) = heading.sin_cos();
        let how = |l: &Leaf| {
            if (feet[2] - at[2] - l.hinge[2]).abs() > STEP_M {
                return None;
            }
            let open = self.shown.get(&l.door).copied().unwrap_or(!l.starts_shut);
            // The middle of its frame, and that of the leaf that stands open.
            let score = |turned: f32| {
                let m = l.at(turned, l.reach * 0.5);
                let d = [at[0] + m[0] - feet[0], at[1] + m[1] - feet[1]];
                let far = d[0].hypot(d[1]);
                let ahead = (d[0] * -sin + d[1] * cos) / far.max(0.01);
                (far < REACH_M && (ahead > LOOKED_AT || far < IN_IT_M)).then_some(far - 0.5 * ahead)
            };
            let score = [Some(0.0), open.then_some(1.0)].into_iter().flatten().filter_map(score).min_by(f32::total_cmp)?;
            Some(Before { door: l.door, open, score })
        };
        leaves.iter().filter_map(how).min_by(|a, b| a.score.total_cmp(&b.score))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seventh_house::plan::{Opening, Wall};
    use seventh_house::shape::doors::build_hung;
    use seventh_house::Plan;
    use std::f32::consts::PI;

    /// A wall from the south to the north, a door to the south of it that opens to the west, and
    /// one to the north, 2 m further.
    fn leaves() -> Vec<Leaf> {
        let mut p = Plan::default();
        p.walls.push(Wall { a: [0, -400], b: [0, 400], thick: 10, ..Wall::default() });
        let door = Opening { wall: 4, at: 300, wide: 90, high: 210, swing: Some(0), ..Opening::default() };
        p.openings.extend([door, Opening { at: 500, shut: true, ..door }]);
        build_hung(&p, 24).1.leaves
    }

    const AT: [f32; 3] = [500.0, 20.0, 300.0];
    /// To the east, to the west.
    const EAST: f32 = -PI / 2.0;
    const WEST: f32 = PI / 2.0;

    fn there(d: &Doors, x: f32, y: f32, heading: f32) -> Option<(u16, bool)> {
        d.before(&leaves(), AT, [AT[0] + x, AT[1] + y, AT[2]], heading).map(|b| (b.door, b.open))
    }

    #[test]
    fn the_door_one_looks_at_is_offered_from_near_it_on_ones_own_floor() {
        let mut d = Doors::default();
        d.told(vec![]);
        d.come_in();
        assert_eq!(there(&d, 1.0, -1.0, WEST), Some((1, true)));
        assert_eq!(there(&d, 1.0, -1.0, EAST), None, "behind them");
        assert_eq!(there(&d, 1.6, -1.0, WEST), None, "too far");
        assert_eq!(there(&d, 0.0, -1.0, EAST), Some((1, true)), "in the frame, whichever way");
        assert_eq!(there(&d, 1.0, 1.0, WEST), Some((2, false)), "drawn closed");
        // Between the two, the one that is looked at.
        assert_eq!(there(&d, 0.3, 0.0, 0.0), Some((2, false)));
        assert_eq!(there(&d, 0.3, 0.0, PI), Some((1, true)));
        // By its leaf, that stands open to the west.
        assert_eq!(there(&d, -1.2, -1.0, PI), Some((1, true)));
        let up = d.before(&leaves(), AT, [AT[0] + 1.0, AT[1] - 1.0, AT[2] + 3.0], WEST);
        assert_eq!(up, None);
        assert!(d.before(&[], AT, AT, 0.0).is_none());
    }

    #[test]
    fn ones_own_door_moves_at_once_and_goes_back_when_refused() {
        let mut d = Doors::default();
        d.told(vec![Swing { door: 2, open: true }]);
        d.come_in();
        assert_eq!(there(&d, 1.0, 1.0, WEST), Some((2, true)), "moved before they came");
        let b = Before { door: 1, open: true, score: 0.0 };
        assert_eq!((b.says(), Before { open: false, ..b }.says()), ("Fermer la porte", "Ouvrir la porte"));
        assert_eq!(d.swing(b, 1_000), Some(Swing { door: 1, open: false }));
        assert_eq!(d.shown()[&1], false);
        assert_eq!(d.swing(Before { open: false, ..b }, 1_100), None, "not so soon");
        // Refused: as it was.
        d.answered(1);
        assert_eq!(d.shown().get(&1), None);
        // Twice, and the first answer comes between: it does not go back and forth.
        d.swing(b, 2_000).unwrap();
        d.swing(Before { open: false, ..b }, 2_500).unwrap();
        d.hear(Swing { door: 1, open: false });
        d.answered(1);
        assert_eq!(d.shown()[&1], true);
        d.hear(Swing { door: 1, open: true });
        d.answered(1);
        assert_eq!(d.shown()[&1], true);
        // Someone else's.
        d.hear(Swing { door: 1, open: false });
        assert_eq!(d.shown()[&1], false);
        d.answered(1);
    }

    #[test]
    fn a_server_from_before_moves_no_door() {
        let mut d = Doors::default();
        d.told(vec![]);
        d.come_in();
        d.come_in();
        d.hear(Swing { door: 1, open: false });
        assert!(!d.are_known() && d.shown().is_empty());
        assert_eq!(d.swing(Before { door: 1, open: true, score: 0.0 }, 9_000), None);
    }
}
