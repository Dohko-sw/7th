//! Turns frame times into figures. All times are in milliseconds.
//!
//! Ported from the VItals mod (`vitals-core/src/stats.rs`, MIT, see
//! `LICENSE-VITALS`): the figures, the hitch rule and the handed-over
//! microstutter rule. The on-screen variant is left out because the engine
//! has no screen times for its presents.

use crate::run::Stats;

fn percentile(sorted: &[f32], part: f32) -> f32 {
    let rank = (part * sorted.len() as f32).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// The 99th percentile of `values` (any order), 0 when there are none.
pub fn p99(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    percentile(&sorted, 0.99)
}

fn average_fps_of_slowest(sorted: &[f32], part: f32) -> f32 {
    let count = ((sorted.len() as f32 * part).ceil() as usize).max(1);
    let slow: f32 = sorted[sorted.len() - count..].iter().sum();
    1000.0 * count as f32 / slow
}

impl Stats {
    /// Looks for hitches in each scene on its own, because a cut between scenes isn't one.
    pub fn of(scenes: &[&[f32]]) -> Self {
        let mut sorted: Vec<f32> = scenes.concat();
        if sorted.is_empty() {
            return Self::default();
        }
        sorted.sort_by(f32::total_cmp);
        let total: f64 = sorted.iter().map(|&ms| f64::from(ms)).sum();
        Self {
            frames: sorted.len(),
            seconds: (total / 1000.0) as f32,
            fps: (sorted.len() as f64 * 1000.0 / total) as f32,
            low_1: average_fps_of_slowest(&sorted, 0.01),
            low_01: average_fps_of_slowest(&sorted, 0.001),
            p50_ms: percentile(&sorted, 0.5),
            p95_ms: percentile(&sorted, 0.95),
            p99_ms: percentile(&sorted, 0.99),
            worst_ms: sorted[sorted.len() - 1],
            hitches: scenes.iter().map(|s| hitches(s).len()).sum(),
        }
    }

    /// The frame rate that V-Sync or a limiter seems to hold, if any.
    pub fn cap(&self) -> Option<u32> {
        const COMMON_CAPS: [u32; 8] = [30, 40, 60, 72, 120, 144, 165, 240];
        const ENOUGH_FRAMES: usize = 100;
        let steady = self.frames > ENOUGH_FRAMES && self.p95_ms - self.p50_ms < self.p50_ms * 0.03;
        let fps = 1000.0 / self.p50_ms;
        COMMON_CAPS
            .into_iter()
            .find(|&cap| steady && (fps - cap as f32).abs() < cap as f32 * 0.015)
    }
}

/// When a frame counts as late, compared with the usual time of the frames around it.
struct Limits {
    times_usual: f32,
    ms_over_usual: f32,
    at_least_ms: f32,
}

/// At a steady 30 or 60 FPS, this is about one missed screen refresh.
const HITCH: Limits = Limits {
    times_usual: 1.45,
    ms_over_usual: 10.0,
    at_least_ms: 25.0,
};
/// Enough to see as uneven motion.
const LATE_HANDED_OVER: Limits = Limits {
    times_usual: 1.1,
    ms_over_usual: 3.0,
    at_least_ms: 0.0,
};

/// Returns the indexes of frames that took so long that a player would notice.
pub fn hitches(ms: &[f32]) -> Vec<usize> {
    late(ms, &HITCH, median)
        .into_iter()
        .map(|(i, _)| i)
        .collect()
}

/// Frames that were handed over late, but not enough for a hitch. Returns
/// their indexes and how late they were. The frame after a hitch is often
/// late too, and belongs to it.
pub fn microstutters(ms: &[f32]) -> Vec<(usize, f32)> {
    let hitches = hitches(ms);
    let part_of_hitch = |i: usize| hitches.iter().any(|h| h.abs_diff(i) <= 1);
    late(ms, &LATE_HANDED_OVER, median)
        .into_iter()
        .filter(|(i, _)| !part_of_hitch(*i))
        .collect()
}

fn median(sorted: &[f32]) -> f32 {
    sorted[sorted.len() / 2]
}

/// Compares only with nearby frames, so that a slower part of a scene isn't one long stutter.
fn late(ms: &[f32], limits: &Limits, usual_time: impl Fn(&[f32]) -> f32) -> Vec<(usize, f32)> {
    const REACH: usize = 15;
    let mut nearby = Vec::with_capacity(REACH * 2 + 1);
    let mut found = Vec::new();
    for (i, &this) in ms.iter().enumerate() {
        if this < limits.at_least_ms {
            continue;
        }
        nearby.clear();
        nearby.extend_from_slice(&ms[i.saturating_sub(REACH)..(i + REACH + 1).min(ms.len())]);
        nearby.sort_by(f32::total_cmp);
        let usual = usual_time(&nearby);
        if this > usual * limits.times_usual && this > usual + limits.ms_over_usual {
            found.push((i, this - usual));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p99_takes_any_order_and_is_zero_without_values() {
        assert_eq!(p99(&[]), 0.0);
        assert_eq!(p99(&[5.0]), 5.0);
        let mut v: Vec<f32> = (1..=200).map(|i| i as f32).collect();
        v.reverse();
        assert_eq!(p99(&v), 198.0);
    }

    #[test]
    fn steady_run_has_no_hitches_and_a_cap() {
        let s = Stats::of(&[&[1000.0 / 60.0; 600]]);
        assert!((s.fps - 60.0).abs() < 0.01 && (s.low_1 - 60.0).abs() < 0.01);
        assert_eq!((s.hitches, s.cap()), (0, Some(60)));
    }

    #[test]
    fn one_slow_frame_is_found_and_lowers_the_lows() {
        let mut ms = vec![10.0; 999];
        ms[500] = 110.0;
        assert_eq!(hitches(&ms), [500]);
        ms[100] = 21.0;
        assert_eq!(hitches(&ms), [500], "too short for a player to feel");
        assert_eq!(microstutters(&ms).len(), 1);
        let mut thirty = vec![33.3; 200];
        (thirty[50], thirty[100]) = (44.5, 50.0);
        assert_eq!(
            (hitches(&thirty), microstutters(&thirty).len()),
            (vec![100], 1)
        );
        ms[100] = 10.0;
        let s = Stats::of(&[&ms]);
        assert!((s.fps - 999.0 / 10.09).abs() < 0.1);
        assert!((s.low_1 - 1000.0 * 10.0 / 200.0).abs() < 0.01);
        assert!((s.low_01 - 1000.0 / 110.0).abs() < 0.01);
        assert_eq!(s.p99_ms, 10.0);
    }

    #[test]
    fn the_frame_after_a_hitch_belongs_to_it() {
        let mut ms = vec![16.7; 300];
        (ms[150], ms[151]) = (90.0, 21.0);
        assert_eq!(hitches(&ms), [150]);
        assert!(
            microstutters(&ms).is_empty(),
            "the late frame right after a hitch is part of it"
        );
    }

    #[test]
    fn slower_section_is_not_a_hitch() {
        let ms: Vec<f32> = [vec![8.0; 100], vec![20.0; 100]].concat();
        assert!(hitches(&ms).is_empty());
        assert_eq!(Stats::of(&[&[]]), Stats::default());
    }
}
