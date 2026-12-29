//! `LARP_DEFER_LISTS=auto`: whether threads of ours translate the lists
//! written down, chosen by trying both while the title runs.
//!
//! Why: testers' A/Bs of the deferral (larpcity/larp#2837) split by machine.
//! Where cores sit idle (an 18-core Xeon, 12- and 16-core Ryzens under
//! Linux, X3D parts) our threads take the translation off the title's
//! render workers and frames are 12-24% shorter. Where the title already
//! keeps the cores busy (a 5700G, a 5900X under Windows with an RTX 4090),
//! our threads compete with the title's, the submission waits for a list a
//! descheduled thread of ours holds, and frames come long and short in turn.
//! Neither core counts nor cache sizes told the two apart beforehand; the
//! frames themselves do.
//!
//! How: the lists are always written down (`thin`); what changes is who
//! translates a chunk handed over. Deferring, threads of ours do; not, the
//! title's thread that recorded it does, at once, as before the deferral
//! (`Front::hand_over`). The switch takes effect at the next chunk, keeps
//! the chunks of a list in order (a list already with a thread of ours
//! stays with it) and needs no other change to a list.
//!
//! [`Adapt`] tries each way for a [`WINDOW`] in turn, [`PAIRS`] times, then
//! keeps the faster for [`HOLD`] and tries again ([`RETRY`] after a trial
//! that could compare too few pairs). A window is scored by its
//! mean frame time, plus half the mean change from one frame to the next
//! (uneven frames count against a way even when the mean is shorter), plus a
//! quarter of how far its longest frame lies above the mean (a way that
//! hitches loses though its mean is shorter: the window's longest of ~30-60
//! frames is its p97-p98). Only
//! neighbouring windows of a like load are compared (draws a frame within
//! [`LIKE_DRAWS`]), as the title's load moves with the camera. Deferring is
//! kept only if it wins by [`MARGIN`] in most pairs; a tie keeps the title's
//! threads, which costs less processor time.
//!
//! On processors with threads to spare there is a third way, [`Way::Wide`]:
//! more threads of ours. Measured on a 10-core i9-10900K (2026-12-27), the
//! four threads of [`Way::Narrow`] were each busy 90-95% of the time, so
//! frames waited for them; with eight each was busy 50-58% and the mean frame
//! was shorter in nine of the ten benchmark scenes. A trial compares two
//! neighbouring ways; the wide one is tried once the narrow one has beaten
//! the title's threads, and must beat the narrow one by the same margin.
//!
//! What a trial learns is kept ([`Seen`]). Over six sessions on that
//! i9-10900K the narrow way was better in all 20 usable trials (median score
//! 0.90) and the wide one in 10 of 13 (0.95), yet a third to nearly half of
//! the time in play went to trials, each half spent in the worse way, and a
//! trial that could compare nothing fell back to the title's threads. So: a
//! trial waits for the world to be drawn and ends as soon as it is clear; one
//! that finds nothing changes nothing; a way that won stays until it is no
//! longer better; and each trial that agrees with the last doubles the time
//! to the next, up to [`HOLD_MOST`].
//!
//! Where there is room for the wide way, the narrow one also stands from the
//! start ([`PRIOR`]). Six runs of the seven-scene benchmark on that i9-10900K
//! (2026-12-29): threads of ours were better in every scene, by 10 to 26%, yet
//! the first trial, run while the world still streams in, found too little to
//! leave the title's threads in four of the six, and they were kept for one to
//! two minutes; one run flew all seven scenes with them, 13% slower. A clear
//! loss still puts the title's threads back at the first trial.

use std::time::{Duration, Instant};

/// How long each way is tried at a time.
pub(super) const WINDOW: Duration = Duration::from_millis(1000);
/// What of a window is not counted: lists recorded before the switch are
/// still being submitted.
const SETTLE: Duration = Duration::from_millis(200);
/// Windows of each way per trial.
pub(super) const PAIRS: usize = 6;
/// How long the better way is kept before the next trial.
pub(super) const HOLD: Duration = Duration::from_secs(60);
/// The longest a way that keeps winning is kept between two trials (half of
/// it for the title's threads: another place may have cores to spare).
pub(super) const HOLD_MOST: Duration = Duration::from_secs(240);
/// How many of the last pairs of one comparison are remembered.
const REMEMBERED: usize = 2 * PAIRS;
/// After a trial that could compare too few pairs (menus, a loading screen),
/// how long until the next: not [`HOLD`], which kept the title's threads for
/// the first ~33 s in the world after every start (JokieDev on #3863, -12%).
pub(super) const RETRY: Duration = Duration::from_secs(5);
/// Neighbouring windows are compared only if their draws a frame are within
/// this share of each other.
const LIKE_DRAWS: f64 = 0.20;
/// Below this many draws a frame (menus, loading screens) a window says
/// nothing about the world and is not counted.
const FEW_DRAWS: f64 = 500.0;
/// What the narrow way is taken to score against the title's threads before
/// any trial, on a processor with room for [`Way::Wide`] (the median of the
/// trials on the i9-10900K): worth one trial's pairs.
const PRIOR: f64 = 0.90;
/// The share by which deferring must score better in a pair to count as a
/// win.
const MARGIN: f64 = 0.03;
/// The weight of the frame-to-frame change in a window's score.
const UNEVEN: f64 = 0.5;
/// The weight of the longest frame's distance above the mean.
const TAIL: f64 = 0.25;

/// A window's frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Window {
    frames: u32,
    /// Sum of the frame times, ms.
    ms: f64,
    /// Sum of the changes from one frame time to the next, ms.
    steps: f64,
    steps_n: u32,
    draws: f64,
    /// The longest frame, ms.
    worst: f64,
}

impl Window {
    fn add(&mut self, ms: f64, step: Option<f64>, draws: f64) {
        self.frames += 1;
        self.ms += ms;
        self.worst = self.worst.max(ms);
        self.draws += draws;
        if let Some(step) = step {
            self.steps += step;
            self.steps_n += 1;
        }
    }

    fn draws(&self) -> f64 {
        self.draws / f64::from(self.frames.max(1))
    }

    /// Mean frame time, plus [`UNEVEN`] times the mean change from one frame
    /// to the next, plus [`TAIL`] times the longest frame's distance above the
    /// mean, ms; `None` if the window says nothing.
    fn score(&self) -> Option<f64> {
        if self.frames < 3 || self.draws() < FEW_DRAWS {
            return None;
        }
        let mean = self.ms / f64::from(self.frames);
        let uneven = if self.steps_n > 0 { self.steps / f64::from(self.steps_n) } else { 0.0 };
        Some(mean + UNEVEN * uneven + TAIL * (self.worst - mean).max(0.0))
    }
}

/// Who translates, the least processor time first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Way {
    /// The title's threads.
    Title,
    /// A few threads of ours.
    Narrow,
    /// More threads of ours.
    Wide,
}

/// What a trial found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Verdict {
    /// Whether the way with more threads of ours won.
    pub(super) defer: bool,
    /// Pairs compared, and of them those it won.
    pub(super) pairs: usize,
    pub(super) wins: usize,
    /// Median over the pairs of its score over the other's (below 1: it is
    /// better).
    pub(super) ratio: f64,
}

/// A trial's end: what was compared, what it found and how long it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Decision {
    pub(super) less: Way,
    pub(super) more: Way,
    pub(super) kept: Way,
    pub(super) verdict: Verdict,
    pub(super) hold: Duration,
}

/// The ratios of the last pairs of one comparison, over its trials.
#[derive(Debug, Default)]
struct Seen(Vec<f64>);

impl Seen {
    fn add(&mut self, ratios: &[f64]) {
        self.0.extend_from_slice(ratios);
        let old = self.0.len().saturating_sub(REMEMBERED);
        self.0.drain(..old);
    }
}

fn median(ratios: &[f64]) -> f64 {
    let mut r = ratios.to_vec();
    r.sort_by(f64::total_cmp);
    match r.len() {
        0 => 1.0,
        n if n % 2 == 1 => r[n / 2],
        n => (r[n / 2 - 1] + r[n / 2]) / 2.0,
    }
}

/// The score of more threads of ours over that of fewer, of each pair of
/// (more, fewer) windows that can be compared.
fn ratios(pairs: &[(Window, Window)]) -> Vec<f64> {
    pairs
        .iter()
        .filter_map(|(on, off)| {
            let (a, b) = (on.score()?, off.score()?);
            let (da, db) = (on.draws(), off.draws());
            ((da - db).abs() <= LIKE_DRAWS * da.max(db)).then_some(a / b)
        })
        .collect()
}

/// Whether a trial need not go on: half its pairs are in and every one says
/// the same by more than [`MARGIN`].
fn clear(ratios: &[f64]) -> bool {
    ratios.len() * 2 >= PAIRS
        && (ratios.iter().all(|&r| r < 1.0 - MARGIN) || ratios.iter().all(|&r| r > 1.0 + MARGIN))
}

/// Decides from a trial's `ratios`, what earlier trials of the same two ways
/// `seen` (this one's included), and whether the way of more threads `stands`
/// (it is the one kept so far).
///
/// A way that does not stand must win by [`MARGIN`] in most pairs, or by half
/// of it over all remembered pairs. One that stands leaves when it clearly
/// loses, or when neither this trial nor the remembered ones show a gain. A
/// trial of few usable pairs (under half) changes nothing.
fn verdict(ratios: &[f64], seen: &Seen, stands: bool) -> Verdict {
    let n = ratios.len();
    let wins = ratios.iter().filter(|&&r| r < 1.0 - MARGIN).count();
    let losses = ratios.iter().filter(|&&r| r > 1.0 + MARGIN).count();
    let (ratio, over_all) = (median(ratios), median(&seen.0));
    let defer = if n * 2 < PAIRS {
        stands
    } else if stands {
        let loses = losses * 2 > n && ratio > 1.0 + MARGIN;
        let no_gain = ratio > 1.0 - MARGIN / 3.0 && over_all > 1.0 - MARGIN / 3.0;
        !(loses || no_gain)
    } else {
        let now = wins * 2 > n && ratio < 1.0 - MARGIN;
        let over_time = seen.0.len() > PAIRS && ratio < 1.0 && over_all < 1.0 - MARGIN / 2.0;
        now || over_time
    };
    Verdict { defer, pairs: n, wins, ratio }
}

#[derive(Debug)]
enum Phase {
    /// Trying: the window under way, with the way of more threads of ours or
    /// not, and the windows so far (that way's waits for its pair).
    Trying { since: Instant, more: bool, window: Window, waiting: Option<Window>, pairs: Vec<(Window, Window)> },
    /// Keeping a way until `until`, and then until the world is drawn.
    Keeping { until: Instant },
}

impl Phase {
    fn trying(since: Instant) -> Self {
        Phase::Trying { since, more: true, window: Window::default(), waiting: None, pairs: Vec::new() }
    }
}

/// The controller: told of each presented frame, says which way to
/// translate.
#[derive(Debug)]
pub(super) struct Adapt {
    way: Way,
    /// The way the last trial kept.
    kept: Way,
    /// The way with the most threads of ours this processor has room for.
    top: Way,
    /// The two ways the trial under way (or the next one) compares.
    less: Way,
    more: Way,
    /// Whether [`Way::Wide`] has been compared since the narrow way last
    /// lost: until then its first trial does not wait for [`HOLD`].
    widened: bool,
    /// What the trials of each comparison found: the narrow way against the
    /// title's, and the wide one against the narrow.
    seen: [Seen; 2],
    /// Trials in a row that kept the way before them.
    agreed: u32,
    /// Draws a frame, smoothed over some ten frames.
    load: f64,
    phase: Phase,
    last: Option<Instant>,
    last_ms: Option<f64>,
    drawn: Option<u64>,
}

impl Adapt {
    /// Starts trying once the world is drawn, a few threads of ours first;
    /// `top` is [`Way::Narrow`] or [`Way::Wide`]. Until then the title's
    /// threads translate, or the narrow way's where there is room for the wide
    /// one ([`PRIOR`]).
    pub(super) fn new(now: Instant, top: Way) -> Self {
        let mut seen: [Seen; 2] = Default::default();
        let first = if top == Way::Wide {
            seen[0].add(&[PRIOR; PAIRS]);
            Way::Narrow
        } else {
            Way::Title
        };
        Adapt {
            way: first,
            kept: first,
            top,
            less: Way::Title,
            more: Way::Narrow,
            widened: false,
            seen,
            agreed: 0,
            load: 0.0,
            phase: Phase::Keeping { until: now },
            last: None,
            last_ms: None,
            drawn: None,
        }
    }

    /// Who translates now.
    pub(super) fn way(&self) -> Way {
        self.way
    }

    /// Takes what a trial found: the way to keep, the pair to compare next
    /// and when.
    fn decide(&mut self, now: Instant, ratios: &[f64]) -> Decision {
        let (less, more) = (self.less, self.more);
        let usable = ratios.len() * 2 >= PAIRS;
        let seen = &mut self.seen[usize::from(more == Way::Wide)];
        if usable {
            seen.add(ratios);
        }
        let verdict = verdict(ratios, seen, self.kept >= more);
        let kept = if verdict.defer { more } else { less };
        if usable {
            self.agreed = if kept == self.kept { self.agreed + 1 } else { 0 };
        }
        if more == Way::Wide && usable {
            self.widened = true;
        }
        if kept == Way::Title {
            self.widened = false;
        }
        let up = match kept {
            Way::Title => false,
            Way::Wide => true,
            // The narrow way is checked against each neighbour in turn; a
            // trial that could compare too little is done over.
            Way::Narrow if self.top < Way::Wide => false,
            Way::Narrow if usable => more == Way::Narrow,
            Way::Narrow => more == Way::Wide,
        };
        (self.less, self.more) = if up { (Way::Narrow, Way::Wide) } else { (Way::Title, Way::Narrow) };
        let hold = if !usable || (up && !self.widened) {
            RETRY
        } else {
            let most = if kept == Way::Title { HOLD_MOST / 2 } else { HOLD_MOST };
            (HOLD * (1 << self.agreed.min(8))).min(most)
        };
        self.way = kept;
        self.kept = kept;
        self.phase = Phase::Keeping { until: now + hold };
        Decision { less, more, kept, verdict, hold }
    }

    /// The frame presented at `now` was held to a background cap (the window
    /// lost the focus): its length says nothing about who translates. A trial
    /// under way is dropped and done over once the focus is back; a way being
    /// kept stays.
    pub(super) fn capped(&mut self, now: Instant) {
        (self.last, self.last_ms, self.drawn) = (None, None, None);
        let again = now + WINDOW;
        match &mut self.phase {
            Phase::Keeping { until } => *until = (*until).max(again),
            Phase::Trying { .. } => {
                self.way = self.kept;
                self.phase = Phase::Keeping { until: again };
            }
        }
    }

    /// A frame presented at `now`, with `drawn` draws counted so far. A
    /// decision when a trial ends.
    pub(super) fn frame(&mut self, now: Instant, drawn: u64) -> Option<Decision> {
        let ms = self.last.map(|l| now.saturating_duration_since(l).as_secs_f64() * 1000.0);
        let draws = self.drawn.map(|d| drawn.saturating_sub(d) as f64);
        let step = match (ms, self.last_ms) {
            (Some(a), Some(b)) => Some((a - b).abs()),
            _ => None,
        };
        self.last = Some(now);
        self.last_ms = ms;
        self.drawn = Some(drawn);
        if let Some(draws) = draws {
            self.load += (draws - self.load) / 10.0;
        }
        match &mut self.phase {
            Phase::Keeping { until } => {
                if now >= *until && self.load >= FEW_DRAWS {
                    self.way = self.more;
                    self.phase = Phase::trying(now);
                }
                None
            }
            Phase::Trying { since, more, window, waiting, pairs } => {
                let into = now.saturating_duration_since(*since);
                if let (Some(ms), Some(draws)) = (ms, draws)
                    && into >= SETTLE
                {
                    window.add(ms, step, draws);
                }
                if into < WINDOW {
                    return None;
                }
                let done = std::mem::take(window);
                if *more {
                    *waiting = Some(done);
                } else if let Some(on) = waiting.take() {
                    pairs.push((on, done));
                }
                *more = !*more;
                *since = now;
                self.way = if *more { self.more } else { self.less };
                if !*more {
                    return None;
                }
                let found = ratios(pairs);
                if pairs.len() < PAIRS && !clear(&found) {
                    return None;
                }
                Some(self.decide(now, &found))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames of `ms` each (alternating `ms + jitter` and `ms - jitter`) with
    /// `draws` draws, deferring or not, for `secs` seconds from `at`.
    fn run(a: &mut Adapt, at: &mut Instant, drawn: &mut u64, secs: f64, frame: impl Fn(bool, u64) -> (f64, u64)) -> Vec<Verdict> {
        let end = *at + Duration::from_secs_f64(secs);
        let mut out = Vec::new();
        let mut n = 0;
        while *at < end {
            let (ms, draws) = frame(a.way() != Way::Title, n);
            n += 1;
            *at += Duration::from_secs_f64(ms / 1000.0);
            *drawn += draws;
            out.extend(a.frame(*at, *drawn).map(|d| d.verdict));
        }
        out
    }

    /// Like [`run`], told the way: each decision as (less, more, kept).
    fn ways(a: &mut Adapt, at: &mut Instant, drawn: &mut u64, secs: f64, ms: impl Fn(Way) -> f64) -> Vec<(Way, Way, Way)> {
        let end = *at + Duration::from_secs_f64(secs);
        let mut out = Vec::new();
        while *at < end {
            *at += Duration::from_secs_f64(ms(a.way()) / 1000.0);
            *drawn += 6000;
            out.extend(a.frame(*at, *drawn).map(|d| (d.less, d.more, d.kept)));
        }
        out
    }

    #[test]
    fn more_threads_are_tried_soon_after_a_few_won_and_kept_where_better() {
        use Way::*;
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Wide);
        let ms = |w| match w { Title => 27.3, Narrow => 24.0, Wide => 21.6 };
        // Two trials and the short wait between them, well inside HOLD.
        let v = ways(&mut a, &mut at, &mut drawn, 32.0, ms);
        assert_eq!(v, [(Title, Narrow, Narrow), (Narrow, Wide, Wide)]);
        assert_eq!(a.way(), Wide);
    }

    #[test]
    fn a_few_threads_stay_where_more_only_compete_with_the_title() {
        use Way::*;
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Wide);
        let ms = |w| match w { Title => 27.0, Narrow => 24.0, Wide => 25.0 };
        let v = ways(&mut a, &mut at, &mut drawn, 32.0, ms);
        assert_eq!(v, [(Title, Narrow, Narrow), (Narrow, Wide, Narrow)]);
        // Then held (four times as long, as neither trial changed anything),
        // and checked against the title's threads next.
        let v = ways(&mut a, &mut at, &mut drawn, 4.0 * HOLD.as_secs_f64() + 7.0, ms);
        assert_eq!(v, [(Title, Narrow, Narrow)]);
        assert_eq!(a.way(), Narrow);
    }

    #[test]
    fn the_wide_way_steps_down_to_the_titles_threads_where_the_load_changed() {
        use Way::*;
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Wide);
        ways(&mut a, &mut at, &mut drawn, 32.0, |w| match w { Title => 27.0, Narrow => 24.0, Wide => 21.0 });
        assert_eq!(a.way(), Wide);
        let v = ways(&mut a, &mut at, &mut drawn, 145.0, |w| match w { Title => 20.0, Narrow => 24.0, Wide => 28.0 });
        assert_eq!(v, [(Narrow, Wide, Narrow), (Title, Narrow, Title)]);
    }

    #[test]
    fn with_room_to_spare_ours_translate_before_and_after_an_unclear_first_trial() {
        // 2026-12-29, 11:18: the world still streaming in, two of four pairs
        // won at 0.974, and the title's threads were kept for two minutes.
        use Way::*;
        let at = Instant::now();
        let mut a = Adapt::new(at, Wide);
        assert_eq!(a.way(), Narrow);
        assert_eq!(a.decide(at, &[0.94, 1.01, 0.95, 1.02]).kept, Narrow);
        // Nor does one trial that finds no gain at all undo it; two do.
        let mut a = Adapt::new(at, Wide);
        let even = [1.0; PAIRS];
        assert_eq!(a.decide(at, &even).kept, Narrow);
        (a.less, a.more) = (Title, Narrow);
        assert_eq!(a.decide(at, &even).kept, Title);
        // Without that room the title's threads still go first.
        assert_eq!(Adapt::new(at, Narrow).way(), Title);
    }

    #[test]
    fn a_clear_loss_puts_the_titles_threads_back_at_the_first_trial() {
        // The 5900X + RTX 4090 of the reports has room for the wide way too.
        use Way::*;
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Wide);
        let v = ways(&mut a, &mut at, &mut drawn, 9.0, |w| if w == Title { 21.0 } else { 24.0 });
        assert_eq!(v, [(Title, Narrow, Title)]);
    }

    #[test]
    fn frames_capped_in_the_background_decide_nothing() {
        // 2026-12-28: trials under the 30 fps background cap found every way
        // alike and kept the title's threads for a minute after each.
        use Way::*;
        let (mut at, mut drawn) = (Instant::now(), 0);
        let ms = |w| match w { Title => 33.0, Narrow => 25.0, Wide => 22.0 };
        let mut a = Adapt::new(at, Wide);
        ways(&mut a, &mut at, &mut drawn, 6.0, ms);
        for _ in 0..3000 {
            at += Duration::from_micros(33_333);
            a.capped(at);
            assert_eq!(a.way(), Narrow, "nothing was found yet: what it started with");
        }
        // Back in front: tried again at once, not after HOLD.
        let v = ways(&mut a, &mut at, &mut drawn, 34.0, ms);
        assert_eq!(v, [(Title, Narrow, Narrow), (Narrow, Wide, Wide)]);
        // A way that was found is kept through the background.
        for _ in 0..3000 {
            at += Duration::from_micros(33_333);
            a.capped(at);
            assert_eq!(a.way(), Wide);
        }
        let v = ways(&mut a, &mut at, &mut drawn, 16.0, ms);
        assert_eq!(v, [(Narrow, Wide, Wide)]);
    }

    #[test]
    fn the_wide_way_is_never_tried_without_room_for_it() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let v = ways(&mut a, &mut at, &mut drawn, 200.0, |w| if w == Way::Title { 33.0 } else { 25.0 });
        assert!(v.len() >= 2 && v.iter().all(|d| *d == (Way::Title, Way::Narrow, Way::Narrow)), "{v:?}");
    }

    #[test]
    fn deferring_is_kept_where_it_makes_frames_shorter() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].defer, "{v:?}");
        assert!(v[0].pairs * 2 >= PAIRS);
        assert!(a.way() != Way::Title);
    }

    #[test]
    fn the_titles_threads_are_kept_where_deferring_is_slower() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 52.0 } else { 48.0 }, 11_700));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(!v[0].defer, "{v:?}");
        assert!(a.way() == Way::Title);
    }

    #[test]
    fn a_shorter_mean_with_frames_long_and_short_in_turn_loses() {
        // The 5900X + RTX 4090 report: deferring a little shorter on average
        // but each frame 35 ms off the one before.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, n| {
            if defer { (if n % 2 == 0 { 30.0 } else { 62.0 }, 12_000) } else { (47.0, 11_800) }
        });
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn a_shorter_mean_with_a_hitch_every_second_loses() {
        // jfm1894 on #3863: a mean ~19% shorter, but one 80 ms frame in each
        // window; without the tail in the score deferring would win.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, n| {
            if defer { (if n % 30 == 0 { 80.0 } else { 25.0 }, 6000) } else { (33.0, 6000) }
        });
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn a_tie_keeps_the_titles_threads() {
        // At a frame-rate cap both ways give the same frames.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |_, _| (16.7, 7000));
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn menus_and_loading_screens_start_no_trial() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let v = run(&mut a, &mut at, &mut drawn, 60.0, |defer, _| (if defer { 10.0 } else { 16.0 }, 120));
        assert!(v.is_empty(), "{v:?}");
        assert_eq!(a.way(), Way::Title);
        // JokieDev on #3863: the menus' trial held the title's threads for
        // about 33 s into the world. Now a clear win takes three pairs.
        let v = run(&mut a, &mut at, &mut drawn, 7.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].defer && a.way() == Way::Narrow, "{v:?}");
    }

    #[test]
    fn a_trial_that_compares_nothing_keeps_the_way_that_won() {
        // 2026-12-29, 07:09:04: two usable pairs, both won, and the title's
        // threads were put back.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        run(&mut a, &mut at, &mut drawn, 8.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(a.way(), Way::Narrow);
        // The camera goes from a busy street to the sky and back each second.
        let start = at;
        let mut v = Vec::new();
        while v.is_empty() && at < start + Duration::from_secs(300) {
            let sky = (at - start).as_secs() % 2 == 0;
            at += Duration::from_millis(25);
            drawn += if sky { 1500 } else { 9000 };
            v.extend(a.frame(at, drawn));
        }
        assert_eq!((v[0].kept, v[0].hold), (Way::Narrow, RETRY), "{v:?}");
        assert!(v[0].verdict.pairs * 2 < PAIRS);
    }

    #[test]
    fn a_way_that_won_stays_through_a_trial_with_a_small_gain() {
        // 2026-12-29, 07:22:30: 0.979 is a gain, yet it cost a minute with
        // the title's threads.
        let won = Seen(vec![0.90; PAIRS]);
        let v = verdict(&[0.96, 0.979, 0.99], &won, true);
        assert!(v.defer, "{v:?}");
        // It does not win on its own against a way that stands.
        assert!(!verdict(&[0.96, 0.979, 0.99], &Seen(vec![0.96, 0.979, 0.99]), false).defer);
        // A clear loss counts at once, whatever came before.
        assert!(!verdict(&[1.08, 1.05, 1.10, 0.99], &won, true).defer);
    }

    #[test]
    fn a_small_gain_seen_over_several_trials_wins() {
        // The wide way over the narrow one on the i9-10900K: 0.95 at the
        // median, seldom by the margin in most pairs of one trial.
        let trial = [0.955, 0.98, 1.01, 0.96, 0.985, 0.965];
        assert!(!verdict(&trial, &Seen(trial.to_vec()), false).defer);
        assert!(verdict(&trial, &Seen([trial, trial].concat()), false).defer);
        // Twice nothing stays nothing.
        let even = [0.99, 1.01, 1.0, 0.98, 1.02, 0.995];
        assert!(!verdict(&even, &Seen([even, even].concat()), false).defer);
    }

    #[test]
    fn trials_that_agree_grow_rare() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Wide);
        let start = at;
        let (mut worse, mut frames) = (0, 0);
        while at < start + Duration::from_secs(900) {
            let ms = match a.way() { Way::Title => 27.6, Way::Narrow => 25.0, Way::Wide => 23.6 };
            worse += u32::from(a.way() != Way::Wide);
            frames += 1;
            at += Duration::from_secs_f64(ms / 1000.0);
            drawn += 6000;
            a.frame(at, drawn);
        }
        // It was a third to nearly half of the time in play.
        assert!(worse * 20 < frames, "{worse} of {frames}");
        assert_eq!(a.way(), Way::Wide);
    }

    #[test]
    fn windows_of_unlike_load_are_not_compared() {
        let on = Window { frames: 40, ms: 40.0 * 25.0, steps: 0.0, steps_n: 39, draws: 40.0 * 4000.0, worst: 25.0 };
        let off = Window { frames: 30, ms: 30.0 * 33.0, steps: 0.0, steps_n: 29, draws: 30.0 * 9000.0, worst: 33.0 };
        let found = ratios(&[(on, off); PAIRS]);
        assert!(found.is_empty());
        assert!(!verdict(&found, &Seen::default(), false).defer);
    }

    #[test]
    fn the_way_is_kept_for_the_hold_then_tried_again() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at, Way::Narrow);
        let mut v = Vec::new();
        while v.is_empty() {
            v = run(&mut a, &mut at, &mut drawn, 1.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        }
        assert_eq!(v.len(), 1);
        // Kept: no trial (no switching) until the hold ends.
        let mut switched = false;
        let end = at + HOLD - Duration::from_secs(2);
        while at < end {
            at += Duration::from_millis(25);
            drawn += 6000;
            assert!(a.frame(at, drawn).is_none());
            switched |= a.way() == Way::Title;
        }
        assert!(!switched);
        // Then tried again, and the second trial ends with a verdict too.
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, _| (if defer { 40.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(!v[0].defer);
    }
}
