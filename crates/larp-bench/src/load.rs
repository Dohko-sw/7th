//! When a benchmark scene is loaded: the test the flight
//! (`apps/larp/src/bench_route.rs`) puts to the world behind the loading
//! screen before the camera leaves. The title says nothing of the kind to a
//! script, so the answer is read from what loading does: textures are made,
//! pipelines are compiled, the ground comes in, and frames are late.
//!
//! A city never stops making textures (cars and people come and go), so
//! "none for a while" is a test that never passes; what is asked is that
//! the rate falls to a small part of what this very load reached, and that
//! it stopped falling: a loaded street of Leonida still makes 40 to 150 a
//! second with the camera at rest (run 20261231-112505, where a fixed limit
//! of 40 held four scenes to the longest wait).

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// A rate of new textures (per second) at or under this is calm whatever
/// the load reached.
const CALM_TEXTURES_LEAST: f32 = 8.0;
/// Over this, a rate is calm only once it stopped falling.
const CALM_TEXTURES_MOST: f32 = 40.0;
/// No rate over this part of the highest of the load is calm.
const CALM_TEXTURES_PART: f32 = 0.05;
/// A rate under this part of the one a calm earlier is still falling.
const STILL_FALLING: f32 = 0.6;
/// The ground is waited for until this part of the longest wait: a spot
/// that has none must not hold every run to the limit.
const GROUND_PATIENCE: f32 = 0.5;

/// What the world did since the last reading.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Seconds since the last reading, pauses left out.
    pub dt: f32,
    /// ms per engine frame over them.
    pub frame_ms: f32,
    /// Textures made since the engine started.
    pub textures_made: u64,
    /// Pipelines being made or waiting to be.
    pub pipelines: u64,
    /// Whether the ground under the path is there.
    pub ground: bool,
}

/// What a scene's load came to, kept with the scene's results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LoadReport {
    /// Seconds behind the loading screen.
    pub seconds: f32,
    /// The world was calm when the camera left; false: the wait ran out.
    pub calm: bool,
    /// New textures per second when it left, and at the most.
    pub textures_per_s: f32,
    pub textures_most: f32,
    pub pipelines: u64,
    pub ground: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Wait,
    /// Loaded: the camera leaves now.
    Calm,
    /// The longest wait is over: it leaves anyway, and the run says so.
    GaveUp,
}

#[derive(Clone, Debug)]
pub struct LoadGate {
    calm_sec: f32,
    max_sec: f32,
    elapsed: f32,
    /// `(dt, frame_ms, textures made in it, everything else was ready)`.
    window: VecDeque<(f32, f32, u64, bool)>,
    window_sec: f32,
    /// The calm's length before the window: `(dt, textures made in it)`.
    before: VecDeque<(f32, u64)>,
    before_sec: f32,
    /// Textures made in each whole second of the load, for the log.
    seconds: Vec<u64>,
    made: Option<u64>,
    most: f32,
    last: Reading,
}

impl LoadGate {
    /// Calm for `calm_sec` in a row ends the wait, `max_sec` ends it anyway.
    pub fn new(calm_sec: f32, max_sec: f32) -> Self {
        Self {
            calm_sec,
            max_sec,
            elapsed: 0.0,
            window: VecDeque::new(),
            window_sec: 0.0,
            before: VecDeque::new(),
            before_sec: 0.0,
            seconds: Vec::new(),
            made: None,
            most: 0.0,
            last: Reading::default(),
        }
    }

    /// Takes a reading, in every stage of the load: the highest rate is
    /// often reached while the camera goes over the path.
    pub fn read(&mut self, r: Reading) {
        let dt = r.dt.max(0.0);
        self.elapsed += dt;
        let new = self.made.replace(r.textures_made).map_or(0, |was| r.textures_made.saturating_sub(was));
        self.last = r;
        if dt <= 0.0 {
            return;
        }
        let second = self.elapsed as usize;
        if self.seconds.len() <= second {
            self.seconds.resize(second + 1, 0);
        }
        self.seconds[second] += new;
        let ground = r.ground || self.elapsed >= self.max_sec * GROUND_PATIENCE;
        self.window.push_back((dt, r.frame_ms, new, ground && r.pipelines == 0));
        self.window_sec += dt;
        while let Some(&(first, _, new, _)) = self.window.front()
            && self.window_sec - first >= self.calm_sec
        {
            self.window.pop_front();
            self.window_sec -= first;
            self.set_before(first, new);
        }
        if self.window_sec >= self.calm_sec {
            self.most = self.most.max(self.textures_per_s());
        }
    }

    /// Drops what was read so far from the calm (not from the highest rate):
    /// the camera is back at its start, and the wait proper begins.
    pub fn restart_calm(&mut self) {
        for (dt, _, new, _) in std::mem::take(&mut self.window) {
            self.set_before(dt, new);
        }
        self.window_sec = 0.0;
    }

    fn set_before(&mut self, dt: f32, new: u64) {
        self.before.push_back((dt, new));
        self.before_sec += dt;
        while let Some(&(first, _)) = self.before.front()
            && self.before_sec - first >= self.calm_sec
        {
            self.before.pop_front();
            self.before_sec -= first;
        }
    }

    /// New textures per second in the calm's length before this one.
    fn textures_per_s_before(&self) -> f32 {
        if self.before_sec <= 0.0 {
            return 0.0;
        }
        self.before.iter().map(|&(_, new)| new).sum::<u64>() as f32 / self.before_sec
    }

    /// Textures made in each second of the load.
    pub fn seconds(&self) -> &[u64] {
        &self.seconds
    }

    pub fn textures_per_s(&self) -> f32 {
        if self.window_sec <= 0.0 {
            return 0.0;
        }
        self.window.iter().map(|&(_, _, new, _)| new).sum::<u64>() as f32 / self.window_sec
    }

    /// The rate of new textures that counts as calm for this load whether or not it still falls.
    pub fn calm_rate(&self) -> f32 {
        (self.most * CALM_TEXTURES_PART).clamp(CALM_TEXTURES_LEAST, CALM_TEXTURES_MOST)
    }

    pub fn verdict(&self) -> Verdict {
        if self.is_calm() {
            Verdict::Calm
        } else if self.elapsed >= self.max_sec {
            Verdict::GaveUp
        } else {
            Verdict::Wait
        }
    }

    fn is_calm(&self) -> bool {
        // The sum of many steps falls a hair short of the length they make.
        if self.window_sec + 1e-3 < self.calm_sec || !self.window.iter().all(|&(.., ready)| ready) {
            return false;
        }
        let rate = self.textures_per_s();
        let level = rate <= self.most * CALM_TEXTURES_PART && rate >= self.textures_per_s_before() * STILL_FALLING;
        if rate > self.calm_rate() && !level {
            return false;
        }
        let ms: Vec<f32> = self.window.iter().map(|&(_, ms, ..)| ms).collect();
        crate::stats::hitches(&ms).is_empty()
    }

    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    /// How much of the calm asked for is there, 0..1, for the bar.
    pub fn calm_part(&self) -> f32 {
        if self.calm_sec <= 0.0 { 1.0 } else { (self.window_sec / self.calm_sec).clamp(0.0, 1.0) }
    }

    pub fn report(&self) -> LoadReport {
        LoadReport {
            seconds: self.elapsed,
            calm: self.is_calm(),
            textures_per_s: self.textures_per_s(),
            textures_most: self.most,
            pipelines: self.last.pipelines,
            ground: self.last.ground,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.02;

    struct World {
        gate: LoadGate,
        made: f64,
    }

    impl World {
        fn new(calm: f32, max: f32) -> Self {
            Self { gate: LoadGate::new(calm, max), made: 1000.0 }
        }

        /// `seconds` of 50 frames a second making `rate` textures a second;
        /// where the verdict first was not `Wait`, and what it was.
        fn run(&mut self, seconds: f32, rate: f64, pipelines: u64, ground: bool) -> Option<(f32, Verdict)> {
            for i in 0..(seconds / DT).round() as u32 {
                self.made += rate * f64::from(DT);
                self.gate.read(Reading { dt: DT, frame_ms: DT * 1000.0, textures_made: self.made as u64, pipelines, ground });
                let v = self.gate.verdict();
                if v != Verdict::Wait {
                    return Some((i as f32 * DT, v));
                }
            }
            None
        }
    }

    #[test]
    fn a_world_that_goes_quiet_is_loaded_one_calm_later() {
        let mut w = World::new(1.0, 20.0);
        assert_eq!(w.run(3.0, 900.0, 0, true), None);
        let (after, v) = w.run(5.0, 0.0, 0, true).unwrap();
        assert_eq!(v, Verdict::Calm);
        assert!((0.8..=1.1).contains(&after), "{after}");
        let r = w.gate.report();
        assert!(r.calm && (r.textures_most - 900.0).abs() < 60.0, "{r:?}");
    }

    #[test]
    fn traffic_that_never_stops_making_textures_does_not_hold_the_start() {
        // The test this replaces asked for none at all and ran to its limit
        // in every scene.
        let mut w = World::new(1.0, 20.0);
        assert_eq!(w.run(2.0, 600.0, 0, true), None);
        assert_eq!(w.run(5.0, 25.0, 0, true).unwrap().1, Verdict::Calm);
        // The same trickle is no sign of anything where the load was small.
        let mut small = World::new(1.0, 4.0);
        assert_eq!(small.run(10.0, 25.0, 0, true).unwrap().1, Verdict::GaveUp);
    }

    #[test]
    fn a_big_load_still_counts_as_loading_at_a_tenth_of_its_rate() {
        let mut w = World::new(1.0, 6.0);
        assert_eq!(w.run(2.0, 3000.0, 0, true), None);
        let (_, v) = w.run(10.0, 300.0, 0, true).unwrap();
        assert_eq!((v, w.gate.report().calm), (Verdict::GaveUp, false));
    }

    #[test]
    fn a_busy_street_is_loaded_once_its_rate_stops_falling() {
        // The highest and the last rates of the seven scenes of run 20261231-112505.
        for (most, rest) in [(7024.0, 151.0), (11150.0, 65.0), (3851.0, 67.0), (3340.0, 64.0), (4574.0, 39.0), (3991.0, 38.0), (3095.0, 39.0)] {
            let mut w = World::new(1.0, 25.0);
            assert_eq!(w.run(3.0, most, 0, true), None);
            assert_eq!(w.run(1.5, most * 0.2, 0, true), None);
            w.gate.restart_calm();
            let (after, v) = w.run(20.0, rest, 0, true).unwrap();
            assert!(v == Verdict::Calm && after <= 2.2, "{most} to {rest}: {after} {v:?}");
        }
    }

    #[test]
    fn a_rate_that_still_falls_is_a_load_that_goes_on() {
        let mut w = World::new(1.0, 25.0);
        assert_eq!(w.run(2.0, 8000.0, 0, true), None);
        // Under a twentieth of the highest, but halved every second.
        for rate in [350.0, 175.0, 87.0] {
            assert_eq!(w.run(1.0, rate, 0, true), None, "{rate}");
        }
        assert_eq!(w.run(5.0, 80.0, 0, true).unwrap().1, Verdict::Calm);
        // All but the first reading, which has nothing to be compared with.
        let made = w.made - 1000.0 - 8000.0 * f64::from(DT);
        assert!((w.gate.seconds().iter().sum::<u64>() as f64 - made).abs() <= 1.0);
    }

    #[test]
    fn a_pipeline_in_the_making_holds_the_start() {
        let mut w = World::new(1.0, 20.0);
        assert_eq!(w.run(4.0, 0.0, 2, true), None);
        let (after, v) = w.run(4.0, 0.0, 0, true).unwrap();
        assert!(v == Verdict::Calm && (0.8..=1.1).contains(&after), "{after} {v:?}");
    }

    #[test]
    fn a_late_frame_holds_the_start_until_a_calm_without_one() {
        let mut w = World::new(1.0, 20.0);
        assert_eq!(w.run(0.5, 0.0, 0, true), None);
        w.gate.read(Reading { dt: 0.09, frame_ms: 90.0, textures_made: w.made as u64, pipelines: 0, ground: true });
        let (after, v) = w.run(4.0, 0.0, 0, true).unwrap();
        assert!(v == Verdict::Calm && after >= 0.85, "{after} {v:?}");
    }

    #[test]
    fn the_ground_is_waited_for_but_not_for_ever() {
        let mut w = World::new(1.0, 10.0);
        let (after, v) = w.run(20.0, 0.0, 0, false).unwrap();
        assert_eq!(v, Verdict::Calm);
        assert!((5.8..=6.2).contains(&after), "half the longest wait, then the calm: {after}");
    }

    #[test]
    fn calm_read_before_the_camera_is_back_does_not_count() {
        let mut w = World::new(1.0, 20.0);
        assert_eq!(w.run(0.9, 0.0, 0, true), None);
        w.gate.restart_calm();
        assert_eq!(w.gate.calm_part(), 0.0);
        let (after, _) = w.run(4.0, 0.0, 0, true).unwrap();
        assert!(after >= 0.95, "{after}");
        assert!((w.gate.elapsed() - 1.9).abs() < 0.05);
    }

    #[test]
    fn a_reading_without_time_moves_nothing() {
        let mut g = LoadGate::new(1.0, 5.0);
        g.read(Reading { dt: 0.0, textures_made: 10, ground: true, ..Reading::default() });
        assert_eq!((g.elapsed(), g.textures_per_s(), g.verdict()), (0.0, 0.0, Verdict::Wait));
    }
}
