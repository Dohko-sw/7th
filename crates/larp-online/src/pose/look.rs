//! The player's own bones, looked at every frame while someone is close, some 22 times a second
//! while someone is near, and what of them
//! is sent: the turn under its parent of every bone an animation moves, the places of the few that
//! are moved out of theirs. How a bone counts as moved is FasterMP's (`mods/sixm/src/pose.rs`,
//! GPL-3.0-or-later). See CREDITS.md.

use seventh_proto::pose::{Bones, MAX_PLACES, MAX_TURNS, ROOT_PLACES, ROOTS};

use super::title::Drawn;

/// With someone close enough to be hit, this near, and with nobody nearer than that but someone
/// within the last.
pub const CLOSE_M: f32 = 20.0;
pub const NEAR_M: f32 = 45.0;
pub const FAR_M: f32 = 85.0;
/// Every frame up to 60 a second.
const CLOSE_EVERY_MS: u64 = 15;
const NEAR_EVERY_MS: u64 = 45;
const FAR_EVERY_MS: u64 = 90;
/// Nothing changed: said again only so often. One lost in a row does not end it ([`super::play`]).
const STILL_EVERY_MS: u64 = 130;
/// Less than this is no change: a quarter of a degree, 4 mm.
const SAME_COS: f32 = 0.999_997_6;
const SAME_M: f32 = 0.004;
/// Once a bone moved this much under its parent its place is sent too.
const MOVED_M: f32 = 0.005;
/// With more of them moving than one pose holds (a face has hundreds), those that move the most of
/// the body are in each, and this many of the others take turns.
const SHARE: usize = 48;
/// Nothing of a body is further from it.
const BODY_M: f32 = 30.0;

type Joint = ([f32; 4], [f32; 3]);

fn unit(q: [f32; 4]) -> Option<[f32; 4]> {
    let n = q.iter().map(|v| v * v).sum::<f32>();
    (0.8..1.2).contains(&n).then(|| q.map(|v| v / n.sqrt()))
}

fn times(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let r = times(times(q, [v[0], v[1], v[2], 0.0]), [-q[0], -q[1], -q[2], q[3]]);
    [r[0], r[1], r[2]]
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

/// Bone `i` under its parent; `None`: it makes no sense.
fn joint(d: &Drawn, i: usize) -> Option<Joint> {
    let (q, at) = (unit(d.turn(i))?, d.place(i));
    let (q, at) = match d.parent(i) {
        None => (q, at),
        Some(p) => {
            let up = unit(d.turn(p))?;
            let back = [-up[0], -up[1], -up[2], up[3]];
            let from = d.place(p);
            (times(back, q), turned(back, std::array::from_fn(|k| at[k] - from[k])))
        }
    };
    (at.iter().all(|v| v.abs() < BODY_M) && q.iter().all(|v| v.is_finite())).then_some((q, at))
}

/// How far each bone's furthest part is from it: its turn moves that much.
fn reach(d: &Drawn) -> Vec<f32> {
    let mut out = vec![0.0f32; d.len()];
    for i in 0..d.len() {
        let mut up = d.parent(i);
        while let Some(p) = up {
            out[p] = out[p].max(apart(d.place(i), d.place(p)));
            up = d.parent(p);
        }
    }
    out
}

#[derive(Debug, Default)]
pub struct Looker {
    due: u64,
    looked: Option<u64>,
    /// The places last sent, and when; each bone's turn as last sent.
    sent: Option<(u64, Vec<(u16, [f32; 3])>)>,
    said: Vec<Option<[f32; 4]>>,
    /// Whose turn it is among those that share.
    turn_of: usize,
    seq: u16,
    /// Each bone's place at first, and whether it ever left it.
    first: Vec<[f32; 3]>,
    moved: Vec<bool>,
    joints: Vec<Option<Joint>>,
}

impl Looker {
    /// Whether the bones are to be looked at now, with the nearest player this far.
    pub fn due(&mut self, now: u64, nearest: f32) -> bool {
        let every = if nearest <= CLOSE_M {
            CLOSE_EVERY_MS
        } else if nearest <= NEAR_M {
            NEAR_EVERY_MS
        } else if nearest <= FAR_M {
            FAR_EVERY_MS
        } else {
            return false;
        };
        if now < self.due {
            return false;
        }
        self.due = self.due.max(now.saturating_sub(every)) + every;
        true
    }

    /// What is to be sent of the bones as they are; `t` is stamped by who sends it.
    pub fn look(&mut self, now: u64, d: &Drawn, animated: impl Fn(usize) -> bool) -> Option<Bones> {
        self.joints.clear();
        self.joints.extend((0..d.len()).map(|i| joint(d, i)));
        if self.joints.len() < ROOTS || self.joints[..ROOTS].iter().any(Option::is_none) {
            return None;
        }
        if self.first.len() != d.len() {
            self.first = self.joints.iter().map(|j| j.map_or([f32::NAN; 3], |j| j.1)).collect();
            self.moved = vec![false; d.len()];
            self.said = vec![None; d.len()];
        }
        for (i, j) in self.joints.iter().enumerate() {
            let Some((_, at)) = j else { continue };
            if self.first[i][0].is_nan() {
                self.first[i] = *at;
            }
            self.moved[i] |= apart(self.first[i], *at) > MOVED_M;
        }
        let mut turns: Vec<usize> = (0..d.len()).filter(|&i| i < ROOTS || animated(i) && self.joints[i].is_some()).collect();
        let mut places: Vec<usize> = turns.iter().copied().filter(|&i| i < ROOT_PLACES || self.moved[i]).collect();
        let at = |i: usize| self.joints[i].unwrap_or_default();
        // Looked at before some are left for the next pose: those are still to be said.
        let still = turns.iter().all(|&i| self.said[i].is_some_and(|q| same_turn(q, at(i).0)));
        if turns.len() > MAX_TURNS || places.len() > MAX_PLACES {
            // Those that move the most of the body.
            let reach = reach(d);
            let sort = |of: &mut [usize]| of.sort_by(|&a, &b| reach[b].total_cmp(&reach[a]).then(a.cmp(&b)));
            if turns.len() > MAX_TURNS {
                sort(&mut turns[ROOTS..]);
                let mut rest = turns.split_off(MAX_TURNS - SHARE);
                rest.sort_unstable();
                let from = self.turn_of % rest.len();
                turns.extend(rest.iter().cycle().skip(from).take(SHARE));
                self.turn_of = (from + SHARE) % rest.len();
                turns.sort_unstable();
            }
            if places.len() > MAX_PLACES {
                sort(&mut places[ROOT_PLACES..]);
                places.truncate(MAX_PLACES);
                places.sort_unstable();
            }
        }
        let b = Bones {
            seq: self.seq.wrapping_add(1),
            t: 0,
            back: self.looked.replace(now).map_or(0, |t| now.saturating_sub(t).min(255) as u8),
            rig: d.rig(),
            turns: turns.into_iter().map(|i| (i as u16, at(i).0)).collect(),
            places: places.into_iter().map(|i| (i as u16, at(i).1)).collect(),
        };
        if still && self.sent.as_ref().is_some_and(|(t, p)| now.saturating_sub(*t) < STILL_EVERY_MS && same_places(p, &b.places)) {
            return None;
        }
        self.seq = b.seq;
        self.sent = Some((now, b.places.clone()));
        b.turns.iter().for_each(|&(i, q)| self.said[i as usize] = Some(q));
        Some(b)
    }

    /// Nobody was sent any for a while, or it is another body: the next is the first.
    pub fn forget(&mut self) {
        *self = Looker { seq: self.seq, due: self.due, ..Looker::default() };
    }
}

pub(super) fn same_turn(a: [f32; 4], b: [f32; 4]) -> bool {
    (0..4).map(|k| a[k] * b[k]).sum::<f32>().abs() > SAME_COS
}

fn same_places(a: &[(u16, [f32; 3])], b: &[(u16, [f32; 3])]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.0 == q.0 && apart(p.1, q.1) < SAME_M)
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::Body;
    use super::*;

    /// A turn about x by `a`.
    fn pitch(a: f32) -> [f32; 4] {
        [(a / 2.0).sin(), 0.0, 0.0, (a / 2.0).cos()]
    }

    fn drawn(b: &Body) -> Drawn {
        let mut d = Drawn::default();
        assert!(d.read(b.at()));
        d
    }

    #[test]
    fn a_bone_is_sent_as_it_is_under_its_parent() {
        let mut body = Body::new(10);
        // The third bends by one, the fourth by half as much again; the rest straight on.
        body.draw(3, pitch(1.0), [0.0, 0.0, 0.3]);
        body.draw(4, pitch(1.5), [0.0, -(0.1f32 * 1.0f32.sin()), 0.3 + 0.1 * 1.0f32.cos()]);
        let b = Looker::default().look(1_000, &drawn(&body), |i| i != 6).unwrap();
        let turn = |i: u16| b.turns.iter().find(|t| t.0 == i).unwrap().1;
        assert!((2.0 * turn(3)[0].asin() - 1.0).abs() < 1e-4 && (2.0 * turn(4)[0].asin() - 0.5).abs() < 1e-4);
        assert!(!b.turns.iter().any(|t| t.0 == 6), "one the game works out");
        assert_eq!(b.places.len(), 2, "nothing left its place");
        assert_eq!((b.rig, b.seq), (drawn(&body).rig(), 1));
        let j = joint(&drawn(&body), 4).unwrap().1;
        assert!(apart(j, [0.0, 0.0, 0.1]) < 1e-5, "{j:?}");
    }

    #[test]
    fn who_stands_still_is_sent_seven_times_a_second() {
        let mut body = Body::new(10);
        let mut l = Looker::default();
        let mut sent = Vec::new();
        for now in (1_000..3_000).step_by(16) {
            if now > 2_000 {
                body.draw(5, pitch((now - 2_000) as f32 / 1_000.0), [0.0, 0.0, 0.5]);
            }
            if l.due(now, 30.0) {
                sent.extend(l.look(now, &drawn(&body), |_| true).map(|b| (now, b)));
            }
        }
        let still = sent.iter().filter(|s| s.0 <= 2_000).count();
        assert!((7..=8).contains(&still), "{still}");
        assert!((21..=23).contains(&(sent.len() - still)), "{}", sent.len() - still);
        assert!(sent.windows(2).all(|w| w[1].1.seq == w[0].1.seq + 1));
        assert!(sent[1..].iter().all(|s| (30..=64).contains(&s.1.back)), "looked at all the while");
    }

    #[test]
    fn close_every_frame_far_off_half_as_often_as_near_and_further_off_never() {
        let mut l = Looker::default();
        let mut times = |far: f32, from: u64| (from..from + 9_000).step_by(16).filter(|&now| l.due(now, far)).count();
        assert_eq!([times(5.0, 10_000), times(30.0, 20_000), times(70.0, 30_000), times(90.0, 40_000)], [563, 201, 101, 0]);
        assert_eq!(times(f32::INFINITY, 50_000), 0);
    }

    #[test]
    fn a_bone_moved_out_of_its_place_is_sent_with_it_from_then_on() {
        let mut body = Body::new(10);
        let mut l = Looker::default();
        l.look(0, &drawn(&body), |_| true);
        body.draw(9, [0.0, 0.0, 0.0, 1.0], [0.0, 0.05, 0.9]);
        assert_eq!(l.look(45, &drawn(&body), |_| true).unwrap().places[2].0, 9);
        body.draw(9, [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.9]);
        assert_eq!(l.look(90, &drawn(&body), |_| true).unwrap().places.len(), 3);
    }

    #[test]
    fn of_too_many_bones_those_that_move_most_of_the_body_go() {
        let d = drawn(&Body::new(500));
        let b = Looker::default().look(0, &d, |_| true).unwrap();
        assert_eq!(b.turns.len(), MAX_TURNS);
        // In one line the first reach the furthest.
        assert!(b.turns.iter().take(MAX_TURNS - SHARE).enumerate().all(|(i, t)| i == t.0 as usize));
        assert!(b.encode().len() < 1_190);
    }

    #[test]
    fn the_others_take_turns_until_all_is_said_and_then_it_is_still() {
        let mut body = Body::new(300);
        let mut l = Looker::default();
        let mut said = std::collections::BTreeSet::new();
        let mut sent = 0;
        for now in (0..100).step_by(16) {
            let Some(b) = l.look(now, &drawn(&body), |_| true) else { break };
            assert!(b.turns.windows(2).all(|w| w[0].0 < w[1].0), "in order, none twice");
            said.extend(b.turns.iter().map(|t| t.0));
            sent += 1;
        }
        assert_eq!((said.len(), sent), (300, (300 - MAX_TURNS + SHARE).div_ceil(SHARE)));
        // A finger alone is told within as many poses.
        body.draw(290, pitch(0.5), [0.0, 0.0, 29.0]);
        let told = (1_000..1_100).step_by(16).filter_map(|now| l.look(now, &drawn(&body), |_| true));
        assert!(told.into_iter().any(|b| b.turns.iter().any(|t| t.0 == 290)));
    }

    #[test]
    fn a_body_that_makes_no_sense_is_not_sent() {
        let mut body = Body::new(10);
        body.draw(2, [0.0; 4], [0.0; 3]);
        assert!(Looker::default().look(0, &drawn(&body), |_| true).is_none());
        body.draw(2, [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
        body.draw(7, [f32::NAN; 4], [f32::INFINITY; 3]);
        let b = Looker::default().look(0, &drawn(&body), |_| true).unwrap();
        // Nor what hangs on it.
        assert!(!b.turns.iter().any(|t| t.0 == 7 || t.0 == 8) && b.turns.len() == 8);
    }
}
