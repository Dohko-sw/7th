//! The poses of one player in this game: kept by when they were taken, played a little behind the
//! shared clock, as little as they need to come in time. The body's place is asked for the same
//! moment ([`Play::behind`]), so the feet stay where they were put. The cursor that runs a little
//! faster or slower instead of jumping, and the room that grows at once and shrinks slowly, are
//! FasterMP's (`mods/sixm/src/pose/playback.rs`, GPL-3.0-or-later). See CREDITS.md.
//!
//! No game here: [`Play::advance`] is given the time, [`Play::frame`] gives the bones.

use std::collections::VecDeque;

use seventh_proto::pose::{Bones, MAX_SHARED, Rig};
use seventh_proto::tdiff;

use super::look::same_turn;
use super::title::Frame;

/// The least and the most behind the shared clock, and what is kept beyond what the last poses
/// needed. While less is needed this part of the time that passes is taken off again, however often
/// the poses come.
pub const LEAST_MS: f64 = 25.0;
pub const MOST_MS: f64 = 245.0;
const SPARE_MS: f64 = 8.0;
const RELEASE: f64 = 0.06;
/// What one arrival alone needed, of so many, counts up to this much over the rest: one hitch, on the
/// line or in the other's game, is a moment without a new pose, not seconds of everything later.
const NEEDS: usize = 24;
const ALONE_MS: f64 = 45.0;
/// Those that come together were held up together.
const TOGETHER_MS: u64 = 6;
/// The cursor runs at most this much faster or slower than the clock; further off, or after such
/// a frame, it jumps.
const HURRY: f64 = 0.15;
const JUMP_MS: f64 = 500.0;
const LONG_FRAME_MS: u64 = 350;
/// Between two poses further apart nothing is made up.
const APART_MS: i32 = 300;
/// Nothing came for this long: out again. In and out take this long.
pub const SILENT_MS: u64 = 300;
const IN_MS: f32 = 120.0;
const OUT_MS: f32 = 200.0;
const KEPT: usize = 24;
const _: () = assert!(KEPT < u8::MAX as usize);
/// A bone that is not in the poses any more keeps its last turn so long.
const HELD_MS: i32 = 400;
/// A pose from further ahead or behind on the clock is nobody's.
const AHEAD_MS: i32 = 500;
const LATE_MS: i32 = 2_000;

#[derive(Debug, Clone)]
pub struct Play {
    samples: VecDeque<Bones>,
    /// The player's rig, of the last pose.
    pub rig: Rig,
    /// What the poses need, and what the last arrivals did.
    room: f64,
    needs: VecDeque<f64>,
    /// The cursor, behind the shared clock.
    behind: f64,
    last: Option<(u64, u32)>,
    heard: u64,
    /// The cursor reached the room once since the poses began.
    settled: bool,
    pub weight: f32,
    dry: bool,
    /// Poses taken, and times there was none to go on with while the player moved.
    pub taken: u32,
    pub ran_dry: u32,
}

impl Play {
    /// Starts where the body is followed without poses.
    pub fn new(behind: f64) -> Play {
        Play {
            samples: VecDeque::new(),
            rig: Rig::default(),
            room: LEAST_MS,
            needs: VecDeque::new(),
            behind,
            last: None,
            heard: 0,
            settled: false,
            weight: 0.0,
            dry: false,
            taken: 0,
            ran_dry: 0,
        }
    }

    /// How far behind the shared clock the player is shown.
    pub fn behind(&self) -> u32 {
        self.behind.round().max(0.0) as u32
    }

    /// How long until the last pose that came is shown, in ms.
    pub fn lag(&self, clock: u32) -> u32 {
        self.samples.back().map_or(0, |s| tdiff(s.t, self.at(clock)).max(0) as u32)
    }

    /// A pose that arrived at `now`, `clock` on the shared clock.
    pub fn take(&mut self, now: u64, clock: u32, b: Bones) {
        let late = tdiff(clock, b.t);
        if !(-AHEAD_MS..=LATE_MS).contains(&late) {
            return;
        }
        if b.rig != self.rig {
            self.samples.clear();
            self.rig = b.rig;
        }
        let i = self.samples.partition_point(|s| tdiff(s.t, b.t) < 0);
        if self.samples.get(i).is_some_and(|s| s.t == b.t) || i == 0 && self.samples.len() >= KEPT {
            return;
        }
        let mut gap = 0;
        if let Some(prev) = i.checked_sub(1).map(|i| &self.samples[i]) {
            gap = tdiff(b.t, prev.t);
            let since = b.t.wrapping_sub(b.back as u32);
            if b.seq == prev.seq.wrapping_add(1) && tdiff(since, prev.t) > 10 {
                // It stood still until then: nothing was missing.
                let held = Bones { t: since, ..prev.clone() };
                self.samples.insert(i, held);
                gap = b.back as i32;
            }
        }
        if gap <= APART_MS {
            let need = (late + gap) as f64 + SPARE_MS;
            let need = self.needed(need, !self.needs.is_empty() && now.saturating_sub(self.heard) <= TOGETHER_MS);
            self.room = (self.room - gap as f64 * RELEASE).max(need).clamp(LEAST_MS, MOST_MS);
        }
        let i = self.samples.partition_point(|s| tdiff(s.t, b.t) < 0);
        self.samples.insert(i, b);
        while self.samples.len() > KEPT {
            self.samples.pop_front();
        }
        self.heard = now;
        self.taken += 1;
    }

    fn needed(&mut self, need: f64, together: bool) -> f64 {
        match self.needs.back_mut().filter(|_| together) {
            Some(last) => *last = last.max(need),
            None => self.needs.push_back(need),
        }
        if self.needs.len() > NEEDS {
            self.needs.pop_front();
        }
        let (mut most, mut next) = (f64::MIN, f64::MIN);
        for &n in &self.needs {
            (most, next) = if n > most { (n, most) } else { (most, next.max(n)) };
        }
        // The first ones: nothing is known of the line yet.
        if self.needs.len() < 4 { most } else { most.min(next + ALONE_MS) }
    }

    /// One frame. `ready`: the bones can be shown. False: it is over, the body is followed as
    /// without poses again (`idle` behind the clock).
    pub fn advance(&mut self, now: u64, clock: u32, ready: bool, idle: f64) -> bool {
        let (then, was) = self.last.replace((now, clock)).unwrap_or((now, clock));
        let dt = now.saturating_sub(then);
        // The clock itself was set right: the cursor stays where it is and goes there in its time.
        self.behind += (tdiff(clock, was) as i64 - dt as i64) as f64;
        let on = !self.samples.is_empty() && now.saturating_sub(self.heard) < SILENT_MS;
        let goal = if on || self.weight > 0.0 { self.room } else { idle };
        let off = goal - self.behind;
        if dt > LONG_FRAME_MS || off.abs() > JUMP_MS {
            self.behind = goal;
        } else {
            let most = HURRY * dt as f64;
            self.behind += off.clamp(-most, most);
        }
        self.settled |= on && (goal - self.behind).abs() < 1.0;
        let step = if on { if ready { dt as f32 / IN_MS } else { 0.0 } } else { -(dt as f32) / OUT_MS };
        self.weight = (self.weight + step).clamp(0.0, 1.0);
        if !on && self.weight == 0.0 {
            self.samples.clear();
            self.settled = false;
            return (self.behind - idle).abs() > 1.0;
        }
        let dry = on && self.settled && self.moves() && self.samples.back().is_some_and(|s| tdiff(self.at(clock), s.t) > 0);
        self.ran_dry += (dry && !self.dry) as u32;
        self.dry = dry;
        true
    }

    fn at(&self, clock: u32) -> u32 {
        clock.wrapping_sub(self.behind())
    }

    /// The last pose is not the one before it.
    fn moves(&self) -> bool {
        let n = self.samples.len();
        if n < 2 {
            return false;
        }
        let mut moves = false;
        both(&self.samples[n - 1].turns, &self.samples[n - 2].turns, |_, p, q| moves |= !same_turn(p, q));
        moves
    }

    /// The bones at the cursor.
    pub fn frame(&self, clock: u32, out: &mut Frame) {
        (out.turns, out.places, out.weight) = (0, 0, self.weight);
        let at = self.at(clock);
        let i = self.samples.partition_point(|s| tdiff(s.t, at) <= 0);
        let after = self.samples.get(i);
        let Some(a) = i.checked_sub(1).map(|i| &self.samples[i]).or(after) else {
            out.weight = 0.0;
            return;
        };
        let b = after.filter(|b| (1..=APART_MS).contains(&tdiff(b.t, a.t))).unwrap_or(a);
        let f = tdiff(at, a.t).max(0) as f32 / tdiff(b.t, a.t).max(1) as f32;
        let f = if std::ptr::eq(a, b) { 0.0 } else { f };
        self.turns_at(at, i, out);
        both(&a.places, &b.places, |bone, p, q| out.placed(bone, std::array::from_fn(|k| p[k] + (q[k] - p[k]) * f)));
    }
}

impl Play {
    /// Each bone between its own last turn before `at` and its next: not every pose has them all
    /// ([`super::look`]), and one may be lost. `after`: the first sample past `at`.
    fn turns_at(&self, at: u32, after: usize, out: &mut Frame) {
        const NONE: (u8, u16) = (u8::MAX, 0);
        let shared = (self.rig.shared as usize).min(MAX_SHARED);
        let (mut last, mut next) = ([NONE; MAX_SHARED], [NONE; MAX_SHARED]);
        let note = |of: &mut [(u8, u16); MAX_SHARED], n: usize| {
            for (k, t) in self.samples[n].turns.iter().enumerate() {
                if let Some(e) = of.get_mut(t.0 as usize).filter(|e| e.0 == u8::MAX) {
                    *e = (n as u8, k as u16);
                }
            }
        };
        (0..after).rev().take_while(|&n| tdiff(at, self.samples[n].t) <= HELD_MS).for_each(|n| note(&mut last, n));
        // The very last pose is held as long as the body is shown at all.
        if let Some(n) = after.checked_sub(1) {
            note(&mut last, n);
        }
        (after..self.samples.len()).for_each(|n| note(&mut next, n));
        let of = |(n, k): (u8, u16)| self.samples.get(n as usize).map(|s| (s.t, s.turns[k as usize].1));
        for i in 0..shared {
            let q = match (of(last[i]), of(next[i])) {
                (Some((t, p)), Some((u, q))) if (1..=APART_MS).contains(&tdiff(u, t)) => {
                    between(p, q, tdiff(at, t).max(0) as f32 / tdiff(u, t) as f32)
                }
                (Some((_, p)), _) => p,
                // Not before its time, but for the first pose of all.
                (None, Some((_, q))) => q,
                (None, None) => continue,
            };
            out.turned(i as u16, q);
        }
    }
}

/// Every bone of two lists in order, with its value in each; one that is in one of them only has
/// the same in both.
fn both<V: Copy>(a: &[(u16, V)], b: &[(u16, V)], mut each: impl FnMut(u16, V, V)) {
    let (mut i, mut j) = (0, 0);
    loop {
        match (a.get(i), b.get(j)) {
            (None, None) => return,
            (Some(x), Some(y)) if x.0 == y.0 => {
                each(x.0, x.1, y.1);
                (i, j) = (i + 1, j + 1);
            }
            (Some(x), y) if y.is_none_or(|y| x.0 < y.0) => {
                each(x.0, x.1, x.1);
                i += 1;
            }
            (_, Some(y)) => {
                each(y.0, y.1, y.1);
                j += 1;
            }
            (Some(_), None) => unreachable!(),
        }
    }
}

/// The short way from one turn to another.
fn between(a: [f32; 4], b: [f32; 4], f: f32) -> [f32; 4] {
    let dot = (0..4).map(|k| a[k] * b[k]).sum::<f32>();
    let g = if dot < 0.0 { -f } else { f };
    let q: [f32; 4] = std::array::from_fn(|k| a[k] * (1.0 - f) + b[k] * g);
    let n = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    if n > 0.01 { q.map(|v| v / n) } else { a }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use seventh_proto::sim::Rng;

    const IDLE: f64 = 40.0;

    /// A turn about the vertical.
    pub(crate) fn yaw(a: f32) -> [f32; 4] {
        [0.0, 0.0, (a / 2.0).sin(), (a / 2.0).cos()]
    }

    fn angle(q: [f32; 4]) -> f32 {
        2.0 * q[2].atan2(q[3])
    }

    pub(crate) fn pose(seq: u16, t: u32, a: f32) -> Bones {
        Bones {
            seq,
            t,
            back: 45,
            rig: Rig { shared: 30, print: 5 },
            turns: (0..8).map(|i| (i, yaw(a))).collect(),
            places: vec![(0, [a, 0.0, 0.0]), (1, [0.0, 0.0, 0.9])],
        }
    }

    /// A player whose bones turn evenly (1 radian a second), said every so many milliseconds over a
    /// line, watched at 60 frames a second: how far a frame was from where it should be when there was a pose to go on with,
    /// the frames when there was none, the most behind.
    fn watch(seconds: u64, every: u64, from: u32, mut line: impl FnMut(u64, &mut Rng) -> Vec<u64>) -> (f32, u32, u32) {
        let mut rng = Rng::new(9);
        let mut on_way: Vec<(u64, Bones)> = Vec::new();
        let clock = |ms: u64| from.wrapping_add(ms as u32);
        let mut p = Play::new(IDLE);
        let (mut worst, mut dry, mut most) = (0.0f32, 0, 0);
        let mut out = Box::new(Frame::EMPTY);
        for ms in 0..seconds * 1_000 {
            if ms % every == 0 {
                let b = Bones { back: every as u8, ..pose((ms / every) as u16, clock(ms), ms as f32 / 1_000.0 % 3.0) };
                on_way.extend(line(ms, &mut rng).into_iter().map(|d| (ms + d, b.clone())));
            }
            let (here, rest) = on_way.into_iter().partition(|(at, _)| *at <= ms);
            on_way = rest;
            here.into_iter().for_each(|(_, b)| p.take(ms, clock(ms), b));
            if ms % 16 == 0 && ms > 100 {
                assert!(p.advance(ms, clock(ms), true, IDLE));
                p.frame(clock(ms), &mut out);
                if ms > 3_000 {
                    let want = (ms as f32 - p.behind() as f32) / 1_000.0 % 3.0;
                    // Not where it starts over.
                    dry += p.dry as u32;
                    if !p.dry && (0.3..2.8).contains(&want) {
                        worst = worst.max((angle(out.turn[5].q) - want).abs());
                    }
                    most = most.max(p.behind());
                    assert_eq!(out.weight, 1.0);
                }
            }
        }
        (worst, dry, most)
    }

    #[test]
    fn on_a_good_line_it_is_smooth_a_tenth_of_a_second_behind() {
        let (worst, dry, most) = watch(20, 45, 0, |_, r| vec![25 + r.next_u64() % 12]);
        assert!(worst < 0.003, "{worst}");
        assert!((LEAST_MS as u32..=95).contains(&most), "{most} ms");
        assert_eq!(dry, 0);
    }

    #[test]
    fn close_by_every_frame_comes_and_half_the_delay_is_gone() {
        // Two players 20 ms from the server, there and back; one pose in fifty is lost.
        let line = |_, r: &mut Rng| if r.next_u64() % 50 == 0 { vec![] } else { vec![20 + r.next_u64() % 6] };
        let (worst, dry, most) = watch(40, 16, 0, line);
        assert!(worst < 0.003, "{worst}");
        assert!(dry <= 40, "{dry} frames");
        // The most: just after two in a row were lost.
        assert!((40..=80).contains(&most), "{most} ms");
        let (_, dry, most) = watch(20, 16, 0, |_, _| vec![18]);
        assert!(dry == 0 && most <= 45, "{most} ms");
    }

    #[test]
    fn one_hitch_does_not_make_the_next_seconds_late() {
        // Every ten seconds nothing comes for a quarter of a second, then all of it at once.
        let line = |ms: u64, _: &mut Rng| vec![if ms % 10_000 > 9_750 { 18 + 10_000 - ms % 10_000 } else { 18 }];
        let (_, dry, most) = watch(40, 16, 0, line);
        assert!(most <= 45 + ALONE_MS as u32 + 5, "{most} ms");
        assert!(dry <= 4 * 16, "{dry} frames");
    }

    #[test]
    fn lost_late_and_doubled_poses_and_the_clock_starting_over_do_not_show() {
        let (worst, dry, most) = watch(40, 45, u32::MAX - 9_000, |_, r| {
            let one = 25 + r.next_u64() % 60;
            match r.next_u64() % 20 {
                0 => vec![],
                1 | 2 => vec![one, one + 30],
                _ => vec![one],
            }
        });
        assert!(worst < 0.003, "{worst}");
        // Only when two or more in a row are lost: one frame in fifty at most.
        assert!(dry <= 40 * 60 / 50, "{dry} frames");
        assert!(most <= MOST_MS as u32, "{most} ms");
    }

    #[test]
    fn it_never_jumps_when_the_line_gets_worse_or_the_clock_is_set_right() {
        let mut p = Play::new(IDLE);
        let mut at = 0.0;
        for ms in 0..6_000u64 {
            let skew = if ms > 4_000 { 30 } else { 0 };
            let delay = if ms > 2_000 { 90 } else { 10 };
            if ms % 45 == 0 && ms > delay {
                p.take(ms, ms as u32 + skew, pose((ms / 45) as u16, ms as u32 + skew - delay as u32, 0.0));
            }
            if ms % 16 == 0 {
                p.advance(ms, ms as u32 + skew, true, IDLE);
                let now = ms as f64 + skew as f64 - p.behind;
                assert!(ms < 100 || (13.0..19.0).contains(&(now - at)), "{} at {ms}", now - at);
                at = now;
            }
        }
        assert!(p.behind > 130.0);
    }

    #[test]
    fn it_comes_in_and_goes_out_smoothly_and_is_over_half_a_second_after_the_last() {
        let mut p = Play::new(IDLE);
        let mut out = Box::new(Frame::EMPTY);
        let (mut weights, mut over) = (Vec::new(), None);
        for ms in (0..4_000u64).step_by(15) {
            if ms % 45 == 0 && ms <= 990 {
                p.take(ms, ms as u32, pose((ms / 45) as u16, ms as u32, 1.0));
            }
            // What the game does itself is not known yet.
            let goes_on = p.advance(ms, ms as u32, ms > 300, IDLE);
            p.frame(ms as u32, &mut out);
            weights.push((ms, out.weight));
            if !goes_on {
                over.get_or_insert(ms);
            }
        }
        let at = |t: u64| weights.iter().find(|w| w.0 >= t).unwrap().1;
        assert_eq!((at(300), at(435), at(1_250)), (0.0, 1.0, 1.0));
        assert!(weights.windows(2).all(|w| (w[1].1 - w[0].1).abs() < 0.13));
        assert!(at(1_380) > 0.3 && at(990 + 510) == 0.0);
        // And the body is where it is followed without poses.
        assert!((1_500..2_000).contains(&over.unwrap()), "{over:?}");
    }

    #[test]
    fn a_body_that_stood_still_starts_when_the_player_did() {
        let mut p = Play::new(80.0);
        p.take(0, 0, pose(1, 0, 0.0));
        // Looked at every 45 ms, unchanged, until it moved at 200.
        p.take(200, 200, pose(2, 200, 1.0));
        let mut out = Box::new(Frame::EMPTY);
        p.behind = 0.0;
        for (t, want) in [(100, 0.0), (155, 0.0), (200, 1.0)] {
            p.frame(t, &mut out);
            assert!((angle(out.turn[0].q) - want).abs() < 1e-3, "{t}");
        }
        assert!(p.room < 100.0, "no reason to wait longer");
        // One is missing between them: it moved all the while.
        p.take(300, 300, pose(4, 300, 2.0));
        p.frame(250, &mut out);
        assert!((angle(out.turn[0].q) - 1.5).abs() < 0.02);
    }

    #[test]
    fn the_same_again_and_what_is_from_another_time_are_not_taken() {
        let mut p = Play::new(IDLE);
        p.take(5_000, 5_000, pose(1, 4_990, 0.0));
        p.take(5_001, 5_001, pose(1, 4_990, 9.0));
        p.take(5_001, 5_001, pose(2, 9_000, 9.0));
        p.take(5_001, 5_001, pose(2, 2_000, 9.0));
        p.take(5_001, 5_001, pose(2, u32::MAX, 9.0));
        assert_eq!((p.taken, p.samples.len()), (1, 1));
        for i in 0..200u16 {
            p.take(6_000, 6_000, pose(i, 5_000 + i as u32, 0.0));
        }
        assert_eq!(p.samples.len(), KEPT);
    }

    #[test]
    fn poses_of_another_rig_do_not_mix_with_the_old() {
        let mut p = Play::new(IDLE);
        p.take(0, 0, pose(1, 0, 0.0));
        p.take(45, 45, Bones { rig: Rig { shared: 31, print: 5 }, ..pose(2, 45, 1.0) });
        assert_eq!((p.samples.len(), p.rig.shared), (1, 31));
    }

    #[test]
    fn bones_that_take_turns_go_on_smoothly_each_on_its_own_time() {
        let mut p = Play::new(IDLE);
        let mut out = Box::new(Frame::EMPTY);
        for ms in (0..2_000u64).step_by(16) {
            let n = ms / 16;
            // Bone 6 is in every third pose, bone 7 in the first ones only.
            let mut b = Bones { back: 16, ..pose(n as u16, ms as u32, ms as f32 / 1_000.0) };
            b.turns.retain(|t| t.0 != 6 || n % 3 == 0);
            b.turns.retain(|t| t.0 != 7 || ms < 500);
            p.take(ms, ms as u32, b);
            p.advance(ms, ms as u32, true, IDLE);
            p.frame(ms as u32, &mut out);
            let shown = |i: u16| out.turn[..out.turns as usize].iter().find(|t| t.bone as u16 == i).map(|t| angle(t.q));
            if ms > 1_500 {
                let want = (ms as f32 - p.behind() as f32) / 1_000.0;
                assert!((shown(5).unwrap() - want).abs() < 0.002);
                assert!((shown(6).unwrap() - want).abs() < 0.02, "{:?} {want}", shown(6));
                assert_eq!(shown(7), None, "gone with the poses that had it");
            }
        }
    }

    #[test]
    fn a_bone_in_one_pose_only_is_shown_as_it_is_there() {
        let mut seen = Vec::new();
        both(&[(1, 'a'), (3, 'b'), (4, 'c')], &[(2, 'd'), (3, 'e'), (9, 'f')], |i, a, b| seen.push((i, a, b)));
        assert_eq!(seen, [(1, 'a', 'a'), (2, 'd', 'd'), (3, 'b', 'e'), (4, 'c', 'c'), (9, 'f', 'f')]);
        let h = between(yaw(0.0), yaw(1.0).map(|v| -v), 0.5);
        assert!((angle(h) - 0.5).abs() < 1e-3);
    }
}
