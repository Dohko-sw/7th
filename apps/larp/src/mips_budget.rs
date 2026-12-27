//! A per-frame time budget for the mip residency update on the hosted
//! layout, ported from the native layout's `native/mips.rs` (0.9.0, where
//! it is on by default): `tex_mip_residency_update_q` runs on the title's
//! render thread under `g_tex_mip_lock`, one job per call, and the title's
//! stream tick (`0x4fd22d0(0)`) drains every ready job in one go. While the
//! camera moves fast (driving), a burst of jobs lands in one frame and the
//! render thread spends milliseconds in uploads before it submits. The
//! budget lets the first job of a frame through unconditionally, and once
//! the frame has spent `LARP_MIPS_FRAME_BUDGET_US` (default 3000) in
//! residency updates it moves the next pending job's ready frame to the
//! next frame (`job + 0x88`), which the tick honours; a synchronous flush
//! (`0x4fd22d0(1)`) ignores the ready frame and still drains everything.
//!
//! `0` disables the budget. The deferral count feeds the frame facts
//! (`larp_core::flight::note_mips_deferred`) and the exit summary.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// Default per-frame render-thread budget for the residency update, in
/// microseconds (the native layout's value).
pub(crate) const DEFAULT_FRAME_BUDGET_US: u64 = 3_000;

pub(crate) fn parse_frame_budget_us(raw: Option<&str>) -> u64 {
    raw.and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(DEFAULT_FRAME_BUDGET_US)
}

pub(crate) fn frame_budget_us() -> u64 {
    static BUDGET: OnceLock<u64> = OnceLock::new();
    *BUDGET.get_or_init(|| parse_frame_budget_us(std::env::var("LARP_MIPS_FRAME_BUDGET_US").ok().as_deref()))
}

/// Lock-free per-frame budget tracker: `(render_frame: u32, spent_us: u32)`
/// packed in one `AtomicU64`, so checking and accumulating take no lock.
pub(crate) struct FrameBudget {
    state: AtomicU64,
    jobs: AtomicU64,
    deferred: AtomicU64,
}

impl FrameBudget {
    pub(crate) const fn new() -> Self {
        Self { state: AtomicU64::new(0), jobs: AtomicU64::new(0), deferred: AtomicU64::new(0) }
    }

    /// Records one completed job of `elapsed_us` on `render_frame` and
    /// returns whether the *next* pending job should be deferred to
    /// `render_frame + 1`. Runs after the job, so at least one job a frame
    /// always goes through. Before the first present (`present_count` 0) and
    /// at frame 0 nothing is deferred: the boot loads everything.
    pub(crate) fn record_and_should_defer(
        &self,
        budget_us: u64,
        present_count: u64,
        render_frame: u32,
        elapsed_us: u64,
    ) -> bool {
        self.jobs.fetch_add(1, Ordering::Relaxed);
        if budget_us == 0 || present_count == 0 || render_frame == 0 {
            return false;
        }
        let add = elapsed_us.min(u64::from(u32::MAX)) as u32;
        let prev = self.state.load(Ordering::Relaxed);
        let prev_frame = (prev >> 32) as u32;
        let spent = if prev_frame == render_frame { (prev as u32).saturating_add(add) } else { add };
        self.state.store((u64::from(render_frame) << 32) | u64::from(spent), Ordering::Relaxed);
        u64::from(spent) >= budget_us
    }

    pub(crate) fn note_deferred(&self) {
        self.deferred.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts(&self) -> (u64, u64) {
        (self.jobs.load(Ordering::Relaxed), self.deferred.load(Ordering::Relaxed))
    }
}

/// Moves `next_ready` (the pending job's `+0x88`) to `render_frame + 1`
/// when it would otherwise run in this tick; a ready frame already in the
/// future (the title's own `render_frame + 2` delay after a GPU drop) is
/// kept. Returns whether anything changed.
pub(crate) fn defer_pending_next(next_ready: &mut u32, render_frame: u32) -> bool {
    if *next_ready > render_frame {
        return false;
    }
    let Some(target) = render_frame.checked_add(1) else {
        return false;
    };
    *next_ready = target;
    true
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_FRAME_BUDGET_US, FrameBudget, defer_pending_next, parse_frame_budget_us};

    #[test]
    fn the_budget_parses_with_the_native_default_and_zero_disables() {
        assert_eq!(parse_frame_budget_us(None), DEFAULT_FRAME_BUDGET_US);
        assert_eq!(parse_frame_budget_us(Some(" 1500 ")), 1500);
        assert_eq!(parse_frame_budget_us(Some("0")), 0);
        assert_eq!(parse_frame_budget_us(Some("bogus")), DEFAULT_FRAME_BUDGET_US);
    }

    #[test]
    fn one_job_a_frame_always_passes_and_the_budget_accumulates_within_a_frame() {
        let b = FrameBudget::new();
        // Boot: nothing deferred before the first present or at frame 0.
        assert!(!b.record_and_should_defer(3000, 0, 10, 50_000));
        assert!(!b.record_and_should_defer(3000, 5, 0, 50_000));
        // Frame 10: 2 ms, then 1.5 ms: the third job of the frame is deferred.
        assert!(!b.record_and_should_defer(3000, 5, 10, 2000));
        assert!(b.record_and_should_defer(3000, 5, 10, 1500));
        // A new frame starts its count anew.
        assert!(!b.record_and_should_defer(3000, 6, 11, 2999));
        assert!(b.record_and_should_defer(3000, 6, 11, 1));
        // Disabled: never.
        assert!(!b.record_and_should_defer(0, 6, 11, 90_000));
        b.note_deferred();
        assert_eq!(b.counts(), (7, 1));
    }

    #[test]
    fn a_pending_job_is_moved_to_the_next_frame_unless_already_later() {
        let mut ready = 10;
        assert!(defer_pending_next(&mut ready, 10));
        assert_eq!(ready, 11);
        let mut ready = 3;
        assert!(defer_pending_next(&mut ready, 10));
        assert_eq!(ready, 11);
        let mut ready = 12;
        assert!(!defer_pending_next(&mut ready, 10), "the title's own later frame is kept");
        assert_eq!(ready, 12);
        let mut ready = u32::MAX;
        assert!(!defer_pending_next(&mut ready, u32::MAX));
    }
}
