//! `LARP_EVEN_FRAMES`: holds a frame that came early back towards the recent
//! mean, just before it is presented.
//!
//! Why: with the title's lists translated by threads of ours
//! (`LARP_DEFER_LISTS`), work finished ahead of its frame makes frames long
//! and short in turn. On an i9-10900K with an RTX 5070 Ti a mirror-heavy
//! street ran at 38 and 15 ms alternately (27 ms mean) where the title's own
//! threads gave an even 35 ms: more frames, less smooth.
//!
//! How: [`Even`] keeps the last [`KEPT`] natural frame times (from the
//! previous frame's release to this one being ready) and holds a frame that
//! is shorter than their mean by more than [`SLACK`] until that mean. The
//! mean is taken over natural times, never over times already held, so a
//! hold cannot raise the target that asked for it. A frame longer than the
//! mean is never held, and one hold is at most [`MOST`].
//!
//! `auto` (unset) holds only while threads of ours translate; `1` always;
//! `0` never. Frame generation, `VSync`, and an explicit `LARP_FRAME_PACING`
//! pace frames themselves and turn it off.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Natural frame times the target is the mean of: long enough to cover
/// several long and short pairs, short enough to follow the camera.
const KEPT: usize = 8;
/// A frame this close to the mean is presented at once.
const SLACK: Duration = Duration::from_micros(1500);
/// The longest one frame is held.
const MOST: Duration = Duration::from_millis(14);
/// A frame this long is a loading screen or a pause: start over.
const BREAK: Duration = Duration::from_millis(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    Deferring,
    Always,
}

impl Mode {
    fn parse(asked: Option<&str>) -> Self {
        match asked.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            None | Some("" | "auto") => Self::Deferring,
            Some("1" | "on" | "true" | "yes") => Self::Always,
            Some(_) => Self::Off,
        }
    }
}

struct Even {
    released: Option<Instant>,
    natural: [Duration; KEPT],
    count: usize,
}

impl Even {
    const fn new() -> Self {
        Self { released: None, natural: [Duration::ZERO; KEPT], count: 0 }
    }

    /// How long to hold the frame that is ready at `now`.
    fn hold(&mut self, now: Instant) -> Duration {
        let Some(last) = self.released else {
            self.released = Some(now);
            return Duration::ZERO;
        };
        let natural = now.saturating_duration_since(last);
        if natural > BREAK {
            *self = Self::new();
            self.released = Some(now);
            return Duration::ZERO;
        }
        self.natural[self.count % KEPT] = natural;
        self.count += 1;
        let hold = if self.count < KEPT {
            Duration::ZERO
        } else {
            let mean = self.natural.iter().sum::<Duration>() / KEPT as u32;
            let early = mean.saturating_sub(natural);
            if early > SLACK { early.min(MOST) } else { Duration::ZERO }
        };
        self.released = Some(now + hold);
        hold
    }
}

static EVEN: Mutex<Even> = Mutex::new(Even::new());

fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = Mode::parse(std::env::var("LARP_EVEN_FRAMES").ok().as_deref());
        tracing::info!(?mode, "even frames (LARP_EVEN_FRAMES)");
        mode
    })
}

/// How even the presented frames were, said once a minute in every session
/// (not only under the benchmark, whose camera a script tick moves).
struct Minute {
    last: Option<Instant>,
    last_ms: Option<f64>,
    frames: u32,
    sum_ms: f64,
    step_ms: f64,
    steps: u32,
    jumps: u32,
    held: u32,
    held_ms: f64,
    deferring: u32,
}

/// A change from one frame to the next that is easily seen.
const JUMP_MS: f64 = 8.0;
const SAID_EVERY_MS: f64 = 60_000.0;

impl Minute {
    const fn new() -> Self {
        Self {
            last: None,
            last_ms: None,
            frames: 0,
            sum_ms: 0.0,
            step_ms: 0.0,
            steps: 0,
            jumps: 0,
            held: 0,
            held_ms: 0.0,
            deferring: 0,
        }
    }

    /// A frame released at `at` after a hold of `hold`; true when a minute is full.
    fn note(&mut self, at: Instant, hold: Duration, deferring: bool) -> bool {
        let Some(last) = self.last.replace(at) else { return false };
        let took = at.saturating_duration_since(last);
        if took > BREAK {
            self.last_ms = None;
            return false;
        }
        let ms = took.as_secs_f64() * 1000.0;
        if let Some(before) = self.last_ms.replace(ms) {
            let step = (ms - before).abs();
            self.step_ms += step;
            self.steps += 1;
            self.jumps += u32::from(step > JUMP_MS);
        }
        self.frames += 1;
        self.sum_ms += ms;
        self.deferring += u32::from(deferring);
        if !hold.is_zero() {
            self.held += 1;
            self.held_ms += hold.as_secs_f64() * 1000.0;
        }
        self.sum_ms >= SAID_EVERY_MS
    }

    fn say(&mut self) {
        let frames = f64::from(self.frames.max(1));
        let (waited, waited_most) = crate::list::take_thin_waits();
        tracing::info!(
            frames = self.frames,
            mean_ms = format_args!("{:.1}", self.sum_ms / frames),
            step_ms = format_args!("{:.2}", self.step_ms / f64::from(self.steps.max(1))),
            jumps_per_1000 = format_args!("{:.0}", f64::from(self.jumps) * 1000.0 / f64::from(self.steps.max(1))),
            held_percent = format_args!("{:.0}", f64::from(self.held) * 100.0 / frames),
            held_ms_per_frame = format_args!("{:.2}", self.held_ms / frames),
            ours_translate_percent = format_args!("{:.0}", f64::from(self.deferring) * 100.0 / frames),
            submit_wait_ms_per_frame = format_args!("{:.2}", waited / frames),
            submit_wait_most_ms = format_args!("{waited_most:.1}"),
            helped_lists_per_frame = format_args!("{:.1}", crate::list::take_thin_spilled() as f64 / frames),
            "even frames: this minute"
        );
        *self = Self { last: self.last, last_ms: self.last_ms, ..Self::new() };
    }
}

static MINUTE: Mutex<Minute> = Mutex::new(Minute::new());

/// Called on the presenting thread right before the title's frame is
/// presented. `paced_elsewhere`: something else already sets the cadence.
pub(crate) fn before_present(paced_elsewhere: bool) {
    let deferring = crate::list::thin_deferring();
    let wanted = match mode() {
        Mode::Off => false,
        Mode::Always => true,
        Mode::Deferring => deferring,
    };
    let hold = {
        let mut even = EVEN.lock().unwrap_or_else(|e| e.into_inner());
        if !wanted || paced_elsewhere || crate::frame::pacing_mode() != crate::frame::PacingMode::Cap {
            *even = Even::new();
            Duration::ZERO
        } else {
            even.hold(Instant::now())
        }
    };
    crate::frame::sleep_precise(hold);
    let mut minute = MINUTE.lock().unwrap_or_else(|e| e.into_inner());
    if minute.note(Instant::now(), hold, deferring) {
        minute.say();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: f64) -> Duration {
        Duration::from_secs_f64(v / 1000.0)
    }

    /// Runs `natural(i, previous hold)` frames; the released intervals.
    fn run(frames: usize, natural: impl Fn(usize, f64) -> f64) -> Vec<f64> {
        let mut even = Even::new();
        let mut at = Instant::now();
        even.hold(at);
        let mut held = 0.0;
        let mut out = Vec::new();
        for i in 0..frames {
            let work = ms(natural(i, held));
            let hold = even.hold(at + work);
            held = hold.as_secs_f64() * 1000.0;
            at += work + hold;
            out.push((work + hold).as_secs_f64() * 1000.0);
        }
        out.split_off(KEPT * 4)
    }

    fn step(v: &[f64]) -> f64 {
        v.windows(2).map(|w| (w[0] - w[1]).abs()).sum::<f64>() / (v.len() - 1) as f64
    }

    fn mean(v: &[f64]) -> f64 {
        v.iter().sum::<f64>() / v.len() as f64
    }

    #[test]
    fn long_and_short_in_turn_evens_out_without_slowing_when_work_overlaps() {
        // The next frame's work goes on while this one is held.
        let v = run(200, |i, held| if i % 2 == 0 { 38.0 - held } else { 15.0 });
        assert!((mean(&v) - 26.5).abs() < 0.3, "{}", mean(&v));
        assert!(step(&v) < 12.0, "{}", step(&v));
    }

    #[test]
    fn a_hold_the_next_frame_does_not_win_back_never_runs_away() {
        let v = run(400, |i, _| if i % 2 == 0 { 38.0 } else { 15.0 });
        assert!(mean(&v) < 32.5, "{}", mean(&v));
        assert!(v.iter().all(|&f| f < 38.1));
    }

    #[test]
    fn even_frames_are_never_held() {
        let v = run(200, |i, _| 30.0 + (i % 3) as f64 * 0.5);
        assert!(v.iter().all(|&f| f <= 31.01), "{v:?}");
    }

    #[test]
    fn a_frame_after_one_hitch_is_held_at_most_a_little() {
        let v = run(200, |i, _| if i == 100 { 90.0 } else { 25.0 });
        assert!(v.iter().filter(|&&f| f > 34.0).count() == 1, "{v:?}");
    }

    #[test]
    fn a_pause_starts_over() {
        let mut even = Even::new();
        let mut at = Instant::now();
        for i in 0..40 {
            at += ms(if i % 2 == 0 { 38.0 } else { 15.0 });
            at += even.hold(at);
        }
        at += ms(500.0);
        assert_eq!(even.hold(at), Duration::ZERO);
        assert_eq!(even.hold(at + ms(5.0)), Duration::ZERO);
    }

    #[test]
    fn a_minute_counts_steps_and_leaves_out_pauses() {
        let mut m = Minute::new();
        let mut at = Instant::now();
        m.note(at, Duration::ZERO, false);
        for i in 0..100 {
            at += ms(if i % 2 == 0 { 38.0 } else { 15.0 });
            m.note(at, Duration::ZERO, true);
        }
        at += ms(5000.0);
        assert!(!m.note(at, Duration::ZERO, true));
        assert_eq!((m.frames, m.steps, m.jumps, m.deferring), (100, 99, 99, 100));
        assert!((m.step_ms / 99.0 - 23.0).abs() < 0.01);
        assert!((m.sum_ms - 2650.0).abs() < 0.1);
    }

    #[test]
    fn even_frames_words() {
        assert_eq!(Mode::parse(None), Mode::Deferring);
        assert_eq!(Mode::parse(Some(" AUTO ")), Mode::Deferring);
        assert_eq!(Mode::parse(Some("1")), Mode::Always);
        assert_eq!(Mode::parse(Some("0")), Mode::Off);
        assert_eq!(Mode::parse(Some("bogus")), Mode::Off);
    }
}
