//! (From vimp-proto 0.1.0, MIT: see LICENSE-VIMP.txt beside this crate.)
//! Where a remote entity is, on the shared clock: the reference for the client's playback
//! (client/vimp.cpp does the same in C++), and what the tests measure.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use crate::{tdiff, Drive, Pose};

/// The poses of one entity by the shared-clock time they were taken. A receiver plays them a
/// fixed delay behind the clock: between two samples it interpolates; past the last one it
/// carries it forward by its velocity, for at most `max_extrapolate_ms`.
#[derive(Debug, Clone)]
pub struct Timeline {
    samples: VecDeque<(u32, Pose)>,
    pub max_extrapolate_ms: u32,
    cap: usize,
}

impl Default for Timeline {
    fn default() -> Self {
        Timeline { samples: VecDeque::new(), max_extrapolate_ms: 250, cap: 24 }
    }
}

impl Timeline {
    /// Adds a pose taken at `t`, in time order whatever order it arrived in; a repeat is ignored.
    pub fn push(&mut self, t: u32, p: Pose) {
        let i = self.samples.partition_point(|(s, _)| tdiff(*s, t) < 0);
        if self.samples.get(i).is_some_and(|(s, _)| *s == t) {
            return;
        }
        // Older than everything kept and the buffer is full: of no use.
        if i == 0 && self.samples.len() >= self.cap {
            return;
        }
        self.samples.insert(i, (t, p));
        while self.samples.len() > self.cap {
            self.samples.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn last_t(&self) -> Option<u32> {
        self.samples.back().map(|s| s.0)
    }

    /// The pose at shared-clock time `t`.
    pub fn at(&self, t: u32) -> Option<Pose> {
        let (first_t, first) = *self.samples.front()?;
        let (last_t, last) = *self.samples.back()?;
        if tdiff(t, last_t) >= 0 {
            let dt = (tdiff(t, last_t) as u32).min(self.max_extrapolate_ms) as f32 / 1000.0;
            let mut out = last;
            for k in 0..3 {
                out.pos[k] += last.vel[k] * dt;
            }
            return Some(out);
        }
        if tdiff(t, first_t) <= 0 {
            return Some(first);
        }
        let i = self.samples.partition_point(|(s, _)| tdiff(*s, t) <= 0);
        let (ta, a) = self.samples[i - 1];
        let (tb, b) = self.samples[i];
        let f = tdiff(t, ta) as f32 / tdiff(tb, ta).max(1) as f32;
        let mut out = b;
        for k in 0..3 {
            out.pos[k] = a.pos[k] + (b.pos[k] - a.pos[k]) * f;
            out.vel[k] = a.vel[k] + (b.vel[k] - a.vel[k]) * f;
        }
        // Angles are radians, as the game has them.
        out.heading = (a.heading + turn(a.heading, b.heading) * f).rem_euclid(TAU);
        for k in 0..2 {
            out.rot[k] = a.rot[k] + turn(a.rot[k], b.rot[k]) * f;
        }
        // A state (jumping, in a car) shows from the sample that has it.
        let near = if f < 0.5 { a } else { b };
        out.flags = near.flags;
        // The pedals too; the wheel turns between two.
        out.drive = near.drive.map(|d| match (a.drive, b.drive) {
            (Some(a), Some(b)) => Drive { steer: (a.steer as f32 + (b.steer as f32 - a.steer as f32) * f).round() as i8, ..d },
            _ => d,
        });
        Some(out)
    }
}

/// How a vehicle turned and changed its speed is measured over about this long, and at most.
const OVER_MS: (i32, i32) = (70, 400);
/// Slower than this (m/s) it has no way to follow.
const ROLLS: f32 = 4.0;
/// No vehicle turns faster (rad/s), brakes or gains more (m/s2): a knock, not a bend.
const TURNS: f32 = 1.6;
const SPINS: f32 = 2.5;
const BRAKES: f32 = -14.0;
const GAINS: f32 = 11.0;
/// Carried on for no longer than this: after it, as straight as its last speed.
const KEEPS_S: f32 = 0.2;
/// Nothing heard for longer: it waits there.
const GOES_ON_MS: u32 = 450;

impl Timeline {
    /// As [`Timeline::at`], for something on wheels: past the last pose it goes on turning, and
    /// gaining or losing speed, as it did between the last ones. Two cars beside each other in a
    /// bend are shown beside each other, not one of them on the outside of it.
    pub fn ahead(&self, t: u32) -> Option<Pose> {
        let straight = self.at(t)?;
        let (last_t, last) = *self.samples.back()?;
        if tdiff(t, last_t) <= 0 {
            return Some(straight);
        }
        let before = |ms: i32| self.samples.iter().rev().find(|(s, _)| tdiff(last_t, *s) >= ms);
        let Some((from_t, from)) = before(OVER_MS.0).filter(|(s, _)| tdiff(last_t, *s) <= OVER_MS.1) else { return Some(straight) };
        let span = tdiff(last_t, *from_t) as f32 / 1000.0;
        let (v0, v1) = (from.vel[0].hypot(from.vel[1]), last.vel[0].hypot(last.vel[1]));
        if v0 < ROLLS || v1 < ROLLS {
            return Some(straight);
        }
        let way = |v: &[f32; 3]| v[1].atan2(v[0]);
        let (bend, gain) = (turn(way(&from.vel), way(&last.vel)) / span, (v1 - v0) / span);
        // Struck, or thrown round: nothing of that goes on.
        if bend.abs() > 2.0 * TURNS || !(4.0 * BRAKES..=4.0 * GAINS).contains(&gain) {
            return Some(straight);
        }
        let dt = (tdiff(t, last_t) as u32).min(GOES_ON_MS) as f32 / 1000.0;
        let kept = dt.min(KEEPS_S);
        let (bend, gain) = (bend.clamp(-TURNS, TURNS), gain.clamp(BRAKES, GAINS));
        // It stops, and does not back up.
        let after = (v1 + gain * kept).max(0.0);
        let far = (v1 + after) * 0.5 * kept + after * (dt - kept);
        let (mid, end) = (way(&last.vel) + bend * kept * 0.5, way(&last.vel) + bend * kept);
        let spin = (turn(from.heading, last.heading) / span).clamp(-SPINS, SPINS);
        Some(Pose {
            pos: [last.pos[0] + mid.cos() * far, last.pos[1] + mid.sin() * far, last.pos[2] + last.vel[2] * kept],
            vel: [end.cos() * after, end.sin() * after, last.vel[2]],
            heading: (last.heading + spin * kept).rem_euclid(TAU),
            ..straight
        })
    }
}

/// The short way round from one angle to another.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_x(x: f32, vx: f32) -> Pose {
        Pose { pos: [x, 0.0, 0.0], vel: [vx, 0.0, 0.0], ..Pose::default() }
    }

    #[test]
    fn interpolates_in_time_order_whatever_the_arrival_order() {
        let mut tl = Timeline::default();
        tl.push(100, at_x(1.0, 0.0));
        tl.push(0, at_x(0.0, 0.0));
        tl.push(100, at_x(9.0, 0.0)); // a repeat
        assert_eq!(tl.len(), 2);
        assert!((tl.at(50).unwrap().pos[0] - 0.5).abs() < 1e-5);
        assert_eq!(tl.at(0).unwrap().pos[0], 0.0);
    }

    #[test]
    fn extrapolates_a_little_past_the_last_sample() {
        let mut tl = Timeline::default();
        tl.push(1000, at_x(0.0, 2.0));
        assert!((tl.at(1100).unwrap().pos[0] - 0.2).abs() < 1e-5);
        assert!((tl.at(5000).unwrap().pos[0] - 0.5).abs() < 1e-5); // capped at 250 ms
    }

    #[test]
    fn heading_takes_the_short_way_round() {
        let mut tl = Timeline::default();
        tl.push(0, Pose { heading: TAU - 0.2, ..Pose::default() });
        tl.push(100, Pose { heading: 0.2, ..Pose::default() });
        let h = tl.at(50).unwrap().heading;
        assert!(h < 0.01 || h > TAU - 0.01, "{h}");
    }

    #[test]
    fn the_wheel_turns_between_two_poses_and_the_pedals_are_the_nearest() {
        let with = |steer, brake| Pose { drive: Some(Drive { steer, brake, ..Drive::default() }), ..Pose::default() };
        let mut tl = Timeline::default();
        tl.push(0, with(0, 0));
        tl.push(100, with(100, 50));
        assert_eq!(tl.at(25).unwrap().drive, with(25, 0).drive);
        assert_eq!(tl.at(75).unwrap().drive, with(75, 50).drive);
        tl.push(200, Pose::default());
        assert_eq!((tl.at(125).unwrap().drive, tl.at(175).unwrap().drive), (with(100, 50).drive, None));
    }

    #[test]
    fn works_across_the_clock_wrap() {
        let mut tl = Timeline::default();
        tl.push(u32::MAX - 49, at_x(0.0, 0.0));
        tl.push(50, at_x(1.0, 0.0));
        assert!((tl.at(0).unwrap().pos[0] - 0.5).abs() < 0.02);
    }

    /// One drive, known at every millisecond.
    struct Way(Vec<Pose>);

    impl Way {
        /// `does`: what the driver wants at a time in s, of speed (m/s2) and turn (rad/s). Neither
        /// comes at once, as with a real car.
        fn of(ms: usize, from: f32, does: impl Fn(f32) -> (f32, f32)) -> Way {
            let (mut p, mut v, mut way, mut gain, mut bend) = ([0.0f32; 2], from, 0.0f32, 0.0f32, 0.0f32);
            let mut all = Vec::new();
            for i in 0..ms {
                let (a, w) = does(i as f32 / 1000.0);
                gain += (a - gain).clamp(-0.06, 0.06);
                bend += (w - bend).clamp(-0.003, 0.003);
                v = (v + gain * 0.001).max(0.0);
                way += bend * 0.001;
                p = [p[0] + way.cos() * v * 0.001, p[1] + way.sin() * v * 0.001];
                all.push(Pose { pos: [p[0], p[1], 0.0], vel: [way.cos() * v, way.sin() * v, 0.0], heading: (way - PI / 2.0).rem_euclid(TAU), ..Pose::default() });
            }
            Way(all)
        }

        /// A road race: 250 km/h, braking, bends both ways, out of them again.
        fn race() -> Way {
            Way::of(40_000, 30.0, |t| match t % 10.0 {
                x if x < 4.0 => (9.0, 0.0),
                x if x < 5.5 => (-12.0, 0.0),
                x if x < 7.0 => (0.0, 0.55),
                x if x < 7.5 => (5.0, 0.0),
                x if x < 9.0 => (2.0, -0.45),
                _ => (9.0, 0.0),
            })
        }

        /// What someone else's game shows of it, sent every `every` ms over a line of `delay` ms and
        /// up to `jitter` more that loses a part: how far off in metres, the mean and the most, and
        /// how unevenly it goes from one frame to the next.
        fn seen(&self, every: usize, delay: u64, jitter: u64, loss: f64, show: impl Fn(&Timeline, u32) -> Option<Pose>) -> (f32, f32, f32) {
            let mut rng = crate::sim::Rng::new(7);
            let mut on_way: Vec<(u64, u32)> = Vec::new();
            let mut tl = Timeline::default();
            let (mut sum, mut most, mut shakes, mut n) = (0.0f32, 0.0f32, 0.0f32, 0);
            let mut was: Option<(Pose, Pose)> = None;
            for t in 0..self.0.len() {
                if t % every == 0 && !rng.chance(loss) {
                    on_way.push((t as u64 + delay + (rng.f() * jitter as f64) as u64, t as u32));
                }
                on_way.retain(|&(at, sent)| {
                    if at <= t as u64 {
                        tl.push(sent, self.0[sent as usize]);
                    }
                    at > t as u64
                });
                if t < 1_000 || t % 16 != 0 {
                    continue;
                }
                let (real, here) = (self.0[t], show(&tl, t as u32).unwrap());
                let off = real.dist2(&here).sqrt();
                let step = |a: &Pose, b: &Pose| [b.pos[0] - a.pos[0], b.pos[1] - a.pos[1]];
                if let Some((r, h)) = was {
                    let (r, h) = (step(&r, &real), step(&h, &here));
                    shakes += (r[0] - h[0]).hypot(r[1] - h[1]);
                }
                was = Some((real, here));
                (sum, most, n) = (sum + off, most.max(off), n + 1);
            }
            (sum / n as f32, most, shakes / n as f32)
        }
    }

    /// Lines as players have them: how long, how uneven, how much of it is lost.
    const LINES: [(u64, u64, f64); 4] = [(25, 10, 0.0), (60, 30, 0.01), (90, 60, 0.03), (130, 80, 0.05)];

    #[test]
    fn in_a_race_a_car_is_shown_where_it_is_and_not_beside_its_bend() {
        let way = Way::race();
        for (delay, jitter, loss) in LINES {
            for every in [15, 33] {
                let straight = way.seen(every, delay, jitter, loss, Timeline::at);
                let ahead = way.seen(every, delay, jitter, loss, Timeline::ahead);
                assert!(ahead.0 < straight.0 * 0.5 && ahead.1 < straight.1 * 0.8, "{delay} {every}: {ahead:?} for {straight:?}");
                assert!(ahead.2 < straight.2, "no less even: {ahead:?} for {straight:?}");
            }
        }
        // On a usual line, within a hand of where it is.
        assert!(way.seen(15, 60, 30, 0.01, Timeline::ahead).0 < 0.15);
    }

    #[test]
    fn nobody_else_is_shown_worse_for_it() {
        let straight = Way::of(20_000, 30.0, |_| (0.0, 0.0));
        let city = Way::of(60_000, 0.0, |t| match t % 12.0 {
            x if x < 3.0 => (3.0, 0.0),
            x if x < 5.0 => (0.0, 0.3),
            x if x < 8.0 => (-4.0, 0.0),
            _ => (0.0, 0.0),
        });
        for (delay, jitter, loss) in LINES {
            let (a, b) = (straight.seen(33, delay, jitter, loss, Timeline::at), straight.seen(33, delay, jitter, loss, Timeline::ahead));
            assert!(b.0 <= a.0 + 0.01 && b.1 <= a.1 + 0.02, "{delay}: {b:?} for {a:?}");
            let (a, b) = (city.seen(33, delay, jitter, loss, Timeline::at), city.seen(33, delay, jitter, loss, Timeline::ahead));
            assert!(b.0 <= a.0 && b.1 <= a.1 * 1.1, "{delay}: {b:?} for {a:?}");
        }
    }

    #[test]
    fn a_crash_is_not_carried_on_and_a_stop_is_not_backed_out_of() {
        let pose = |x: f32, v: [f32; 2]| Pose { pos: [x, 0.0, 0.0], vel: [v[0], v[1], 0.0], ..Pose::default() };
        let mut tl = Timeline::default();
        (0..5).for_each(|i| tl.push(i * 33, pose(i as f32 * 1.65, [50.0, 0.0])));
        tl.push(165, pose(8.25, [6.0, 6.0]));
        assert_eq!(tl.ahead(265), tl.at(265), "into a wall");
        let mut tl = Timeline::default();
        (0..5).for_each(|i| tl.push(i * 33, pose(0.0, [6.0 - i as f32 * 0.4, 0.0])));
        let p = tl.ahead(132 + 250).unwrap();
        assert!(p.vel[0] >= 0.0 && p.pos[0] > 0.0 && p.pos[0] < tl.at(132 + 250).unwrap().pos[0]);
        // Between two poses, or with one alone, as ever.
        assert_eq!(tl.ahead(50), tl.at(50));
        let mut one = Timeline::default();
        one.push(0, pose(0.0, [30.0, 0.0]));
        assert_eq!(one.ahead(100), one.at(100));
    }
}
