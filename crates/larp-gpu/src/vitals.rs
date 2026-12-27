//! Frame facts for the VItals benchmark (`vitals-host`, shared memory
//! `Local\\VItals-1-<pid>`). VItals times the title's Presents itself through
//! its own DXGI hook; what it cannot know is why a frame was late. This
//! module tells it, once per presented frame: the CPU time preparing the
//! frame, the card's busy time where the card clock is watched, the time in
//! memory copies, the draws, and the draws or dispatches a pipeline that was
//! not ready dropped. Nothing happens until [`init`] ran, and nothing blocks.
//!
//! VItals attaches a record to one of its Presents only when the record's
//! `begin` lies within 2 ms of that Present's own begin. Where frame
//! generation presents through Streamline's proxy, the native swap chain is
//! presented by Streamline's pacer, off our thread and at its own times, so a
//! record timed at our call matches by chance alone. With the VItals mod
//! loaded, [`crate::vitals_presents`] watches the native swap chain's
//! `Present` and `Present1` instead, and every native Present gets its own
//! record: the last one of a cycle (the native Presents between two of our
//! Presents) is the real frame, the others are generated frames. Without the
//! watch, one record per frame is timed at our own Present, as before.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static ON: AtomicBool = AtomicBool::new(false);
static PRESENT_BEGIN: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static PREV_DROPPED: AtomicU64 = AtomicU64::new(0);
static PREV_COPY_US: AtomicU64 = AtomicU64::new(0);
/// Set once [`crate::vitals_presents`] watches the native swap chain.
static WATCHED: AtomicBool = AtomicBool::new(false);
/// Native Presents seen by the watch and not yet published: `(begin, end)`.
static PENDING: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
/// The facts of the frame before, waiting for its cycle of native Presents.
static LAST_BODY: Mutex<Option<(u64, vitals_host::Frame)>> = Mutex::new(None);
static TALLY: Mutex<Tally> = Mutex::new(Tally::new());

/// Opens the ring once, at startup. `name` is how VItals labels this runtime
/// when it compares runs; `version` tells one build from another.
pub fn init(name: &str, version: &str) -> bool {
    let on = vitals_host::init(name, version);
    ON.store(on, Ordering::Release);
    if on {
        tracing::info!(name, version, "vitals: frame facts published for the VItals benchmark (shared memory Local\\VItals-1-<pid>)");
    } else {
        tracing::info!("vitals: shared memory not available, no frame facts published");
    }
    on
}

/// Whether the ring is open.
pub(crate) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Right before the swap chain's Present, on the presenting thread. The first
/// call of a frame marks where its cycle of native Presents begins.
#[inline]
pub(crate) fn present_begins() {
    if ON.load(Ordering::Relaxed) {
        let _ = PRESENT_BEGIN.compare_exchange(0, vitals_host::now(), Ordering::Relaxed, Ordering::Relaxed);
    }
}

/// [`crate::vitals_presents`] says the native swap chain is watched: records
/// follow its Presents from here on.
pub(crate) fn presents_watched() {
    WATCHED.store(true, Ordering::Release);
}

/// A native Present the watch saw succeed: `begin` and `end` around the call.
pub(crate) fn native_present(begin: u64, end: u64) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    // A pacer that stopped feeding us facts must not grow this without bound.
    if pending.len() >= 1024 {
        pending.drain(..512);
    }
    pending.push((begin, end));
}

/// What the meter knows about the frame just presented.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    /// Draws and dispatches of the frame.
    pub draws: u64,
    /// CPU time preparing the frame, in microseconds.
    pub cpu_us: u64,
    /// The card's busy time over the frame, where the card clock is watched.
    pub gpu_busy_us: Option<u64>,
    /// Draws and dispatches dropped since process start ([`crate::draw::dropped_total`]).
    pub dropped_total: u64,
    /// Microseconds in memory copies since the meter's last second began
    /// ([`crate::host::PREPARING`], reset every second).
    pub copy_us_since_second: u64,
}

fn saturate(us: u64) -> u32 {
    us.min(u64::from(u32::MAX)) as u32
}

/// The record for one frame. `prev_dropped` and `prev_copy` are the values of
/// the frame before; a copy counter lower than before was reset by the meter,
/// and the frame then gets what accrued since the reset.
pub(crate) fn record(begin: u64, end: u64, id: u64, facts: &Facts, prev_dropped: u64, prev_copy: u64) -> vitals_host::Frame {
    let copy_us = if facts.copy_us_since_second >= prev_copy {
        facts.copy_us_since_second - prev_copy
    } else {
        facts.copy_us_since_second
    };
    vitals_host::Frame {
        begin: if begin == 0 { end } else { begin },
        end,
        id,
        kind: vitals_host::Kind::Rendered,
        cpu_us: Some(saturate(facts.cpu_us)),
        gpu_us: facts.gpu_busy_us.map(saturate),
        copy_us: Some(saturate(copy_us)),
        draws: Some(saturate(facts.draws)),
        shader_misses: Some(saturate(facts.dropped_total.saturating_sub(prev_dropped))),
    }
}

/// The native Presents of the cycle that ended at `boundary` (our Present
/// after them), taken out of `pending` in order.
pub(crate) fn take_cycle(pending: &mut Vec<(u64, u64)>, boundary: u64) -> Vec<(u64, u64)> {
    let n = pending.iter().take_while(|(begin, _)| *begin < boundary).count();
    pending.drain(..n).collect()
}

/// One record per native Present of a cycle, carrying the frame's facts: the
/// last Present shows the real frame, the ones before it generated frames.
pub(crate) fn cycle_records(presents: &[(u64, u64)], body: &vitals_host::Frame) -> Vec<vitals_host::Frame> {
    let last = presents.len().saturating_sub(1);
    presents
        .iter()
        .enumerate()
        .map(|(i, &(begin, end))| vitals_host::Frame {
            begin,
            end,
            kind: if i == last { vitals_host::Kind::Rendered } else { vitals_host::Kind::Generated },
            ..*body
        })
        .collect()
}

/// What the watch saw, said every few seconds: how many native Presents a
/// frame of ours gets, and how many came in bursts (under a millisecond
/// after the one before, as a pacer that leaves the spacing to the display
/// hardware issues them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tally {
    since: u64,
    cycles: u64,
    presents: u64,
    bursts: u64,
    fewest: u64,
    most: u64,
}

impl Tally {
    const fn new() -> Self {
        Self { since: 0, cycles: 0, presents: 0, bursts: 0, fewest: u64::MAX, most: 0 }
    }

    /// Adds a cycle; `burst_under` is the gap, in the clock's ticks, under
    /// which two Presents count as one burst.
    pub(crate) fn add(&mut self, presents: &[(u64, u64)], burst_under: u64) {
        let n = presents.len() as u64;
        self.cycles += 1;
        self.presents += n;
        self.fewest = self.fewest.min(n);
        self.most = self.most.max(n);
        self.bursts += presents.windows(2).filter(|w| w[1].0.saturating_sub(w[0].0) < burst_under).count() as u64;
    }

    /// `Some(line)` once `every` ticks have passed since the last line.
    pub(crate) fn line(&mut self, now: u64, every: u64) -> Option<String> {
        if self.since == 0 {
            self.since = now;
            return None;
        }
        if now.saturating_sub(self.since) < every || self.cycles == 0 {
            return None;
        }
        let line = format!(
            "vitals: native presents per frame={:.2} (fewest {} most {}) bursts={} cycles={}",
            self.presents as f64 / self.cycles as f64,
            self.fewest,
            self.most,
            self.bursts,
            self.cycles
        );
        *self = Self { since: now, ..Self::new() };
        Some(line)
    }
}

/// Called by the meter once per presented frame, after the Present returned.
pub(crate) fn frame(facts: &Facts) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let end = vitals_host::now();
    let begin = PRESENT_BEGIN.swap(0, Ordering::Relaxed);
    let id = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    let prev_dropped = PREV_DROPPED.swap(facts.dropped_total, Ordering::Relaxed);
    let prev_copy = PREV_COPY_US.swap(facts.copy_us_since_second, Ordering::Relaxed);
    let body = record(begin, end, id, facts, prev_dropped, prev_copy);
    if !WATCHED.load(Ordering::Acquire) {
        vitals_host::frame(&body);
        return;
    }
    // The cycle of the frame before ended where this frame's Present began;
    // without a Present of ours this frame, it ends now.
    let boundary = if begin == 0 { end } else { begin };
    let cycle = take_cycle(&mut PENDING.lock().unwrap_or_else(|e| e.into_inner()), boundary);
    let last = LAST_BODY.lock().unwrap_or_else(|e| e.into_inner()).replace((id, body));
    if cycle.is_empty() {
        return;
    }
    let facts_before = match last {
        Some((_, before)) => before,
        // Presents before the first facts: timed and told apart, nothing more.
        None => vitals_host::Frame { id: id.saturating_sub(1), ..Default::default() },
    };
    for frame in cycle_records(&cycle, &facts_before) {
        vitals_host::frame(&frame);
    }
    let freq = vitals_host::frequency().max(1);
    let line = {
        let mut tally = TALLY.lock().unwrap_or_else(|e| e.into_inner());
        tally.add(&cycle, freq / 1000);
        tally.line(end, freq * 5)
    };
    if let Some(line) = line {
        let [ours, other_chain, nested, untimed] = crate::vitals_presents::seen();
        tracing::info!(
            dlssg_shown_per_frame = crate::slfg::shown_per_frame(),
            presents_ours = ours,
            presents_other_chain = other_chain,
            presents_nested = nested,
            presents_untimed = untimed,
            "{line}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitals_host::Kind;

    #[test]
    fn a_frame_record_carries_the_meter_facts_in_microseconds() {
        let facts = Facts { draws: 9_000, cpu_us: 4_200, gpu_busy_us: Some(12_000), dropped_total: 17, copy_us_since_second: 900 };
        let f = record(100, 160, 7, &facts, 12, 300);
        assert_eq!((f.begin, f.end, f.id, f.kind), (100, 160, 7, Kind::Rendered));
        assert_eq!(f.cpu_us, Some(4_200));
        assert_eq!(f.gpu_us, Some(12_000));
        assert_eq!(f.copy_us, Some(600));
        assert_eq!(f.draws, Some(9_000));
        assert_eq!(f.shader_misses, Some(5));
    }

    #[test]
    fn unknown_begin_and_unwatched_card_and_a_reset_copy_counter() {
        let facts = Facts { draws: 1, cpu_us: u64::MAX, gpu_busy_us: None, dropped_total: 3, copy_us_since_second: 250 };
        // The copy counter was reset by the meter's second: 250 accrued since.
        let f = record(0, 500, 1, &facts, 3, 40_000);
        assert_eq!(f.begin, 500);
        assert_eq!(f.gpu_us, None);
        assert_eq!(f.cpu_us, Some(u32::MAX));
        assert_eq!(f.copy_us, Some(250));
        assert_eq!(f.shader_misses, Some(0));
    }

    #[test]
    fn a_cycle_is_the_native_presents_before_our_next_present() {
        // Streamline's pacer presented the generated frame inside our call at
        // 1000 and the real frame 16 ms later; our next Present began at 3200;
        // the next generated frame followed it.
        let mut pending = vec![(1_010, 1_020), (2_600, 2_610), (3_210, 3_220)];
        let cycle = take_cycle(&mut pending, 3_200);
        assert_eq!(cycle, vec![(1_010, 1_020), (2_600, 2_610)]);
        assert_eq!(pending, vec![(3_210, 3_220)]);
        assert!(take_cycle(&mut pending, 3_200).is_empty());
    }

    #[test]
    fn the_last_present_of_a_cycle_is_the_real_frame_and_all_carry_the_facts() {
        let facts = Facts { draws: 5_000, cpu_us: 30_000, gpu_busy_us: Some(19_000), dropped_total: 2, copy_us_since_second: 90 };
        let body = record(0, 999, 41, &facts, 2, 0);
        let records = cycle_records(&[(1_010, 1_020), (1_030, 1_040), (2_600, 2_610), (2_620, 2_630)], &body);
        assert_eq!(records.len(), 4);
        assert_eq!(records.iter().map(|r| r.kind).collect::<Vec<_>>(), vec![Kind::Generated, Kind::Generated, Kind::Generated, Kind::Rendered]);
        assert_eq!(records.iter().map(|r| (r.begin, r.end)).collect::<Vec<_>>(), vec![(1_010, 1_020), (1_030, 1_040), (2_600, 2_610), (2_620, 2_630)]);
        assert!(records.iter().all(|r| r.id == 41 && r.cpu_us == Some(30_000) && r.gpu_us == Some(19_000) && r.draws == Some(5_000)));
        // Frame generation off: the one Present is the real frame.
        let alone = cycle_records(&[(7, 8)], &body);
        assert_eq!(alone.len(), 1);
        assert_eq!(alone[0].kind, Kind::Rendered);
    }

    #[test]
    fn the_tally_counts_presents_per_frame_and_bursts_and_speaks_every_so_often() {
        let mut tally = Tally::new();
        assert_eq!(tally.line(100, 50), None);
        tally.add(&[(110, 111), (112, 113), (300, 301), (302, 303)], 10);
        tally.add(&[(500, 501), (700, 701)], 10);
        assert_eq!(tally.line(140, 50), None);
        let line = tally.line(160, 50).expect("a line after 50 ticks");
        assert_eq!(line, "vitals: native presents per frame=3.00 (fewest 2 most 4) bursts=2 cycles=2");
        // Said, and counting afresh from that moment.
        assert_eq!(tally.line(230, 50), None);
    }
}
