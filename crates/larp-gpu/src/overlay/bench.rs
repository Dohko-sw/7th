//! The native benchmark's engine side (`docs/benchmark.md`, section 4):
//! starts and stops the camera flight of `bench_route`, records one record
//! per present while a zone flies, scores and saves the run, and serves the
//! overlay its snapshots and summaries.
//!
//! The flight lives in the engine binary (`apps/larp/src/bench_route.rs`),
//! which depends on this crate: it hands a [`Driver`] of function pointers
//! over at startup (`spawn_spot::start_route`), and the flight's hooks
//! (`larp_bench::flight::Hooks`) call back into this module on the title's
//! script thread. `presented` runs on the present thread once per engine
//! present, which is one real frame: the engine's sampling sits above the
//! driver's pacer, so nothing is joined, and `shown_frames` says how many
//! frames the pacer showed for it.
//!
//! Where a frame's time went comes from `larp_core::flight` (the flight
//! recorder's per-present `FlightFrame`, collected for the run through
//! `want_frames`). The host pushes that frame right *after* it calls
//! `presented`, so the newest frame at a present is the previous present's:
//! each record's phases are filled in at the next present, matched by
//! `present_id` (section 5.1 of `docs/benchmark.md`). Memory and pipeline
//! queues are sampled every 0,25 s with the snapshot, never per present.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use larp_bench::flight::{FlightPhase, Hooks, Progress};
use larp_bench::load::LoadReport;
use larp_bench::route::{Route, builtin, parse_route, route_hash, zone_label};
use larp_bench::run::{self, Detail, Engine, Hardware, Preset, Run, SceneRun, Store};
use larp_bench::send::{self, Sender};
use larp_bench::tune::{self, Change, Goal, Proposal};
use larp_bench::ui::{BenchPhase, BenchSnapshot, MAX_HISTORY, MAX_MARKS, RunSummary, SendState, TRACE_POINTS, Text};
use larp_core::flight::{FlightFrame, qpc_freq, qpc_to_us};
use larp_ingame_ui::GamePauseState;


/// How the engine binary lets this module drive the camera flight.
#[derive(Clone, Copy)]
pub struct Driver {
    /// `bench_route::start_runtime`: refuses while a run is on; the error is French.
    pub start: fn(Route, Hooks) -> Result<(), String>,
    /// `bench_route::stop_runtime`: the flight fails with `Benchmark arrêté` on its next tick.
    pub stop: fn(),
    /// `bench_route::progress`.
    pub progress: fn() -> Option<Progress>,
}

static DRIVER: OnceLock<Driver> = OnceLock::new();
/// The host's snapshot of the live settings, for a run started by `LARP_BENCH_START`.
static PRESET_SOURCE: OnceLock<fn() -> Preset> = OnceLock::new();
/// The host's reading of the rows a proposal may change, for every run.
static SETTINGS_SOURCE: OnceLock<fn() -> LiveSettings> = OnceLock::new();
/// A recorder exists (a run is on or being saved): `presented` does work.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// `LARP_BENCH_START` already started its run.
static AUTO_STARTED: AtomicBool = AtomicBool::new(false);
static REC: Mutex<Option<Recorder>> = Mutex::new(None);
static SNAPSHOT: Mutex<Option<BenchSnapshot>> = Mutex::new(None);
/// Newest first, `None` until first read from disk.
static HISTORY: Mutex<Option<Vec<Box<RunSummary>>>> = Mutex::new(None);
/// When the listed runs' send markers were last re-read.
static MARKERS_READ: Mutex<Option<Instant>> = Mutex::new(None);
/// The folder of the run a `larp-bench-send` thread is sending, while it does.
static SENDING: Mutex<Option<String>> = Mutex::new(None);

/// Seconds of real frames the live graph keeps.
const RECENT_SECONDS: f32 = 8.0;
const SNAPSHOT_EVERY_S: f32 = 0.25;
/// The send markers of the listed runs are re-read at most this often.
const MARKERS_EVERY: Duration = Duration::from_secs(2);

/// Installed once by the engine binary at startup.
pub fn install_driver(driver: Driver) {
    let _ = DRIVER.set(driver);
}

/// Installed by the overlay host: how to read the live settings as a `Preset`
/// when `LARP_BENCH_START` starts a run without the menu.
pub fn set_preset_source(source: fn() -> Preset) {
    let _ = PRESET_SOURCE.set(source);
}

/// The tunable settings as a run starts (`docs/benchmark.md`, section 9).
#[derive(Clone, Debug, Default)]
pub struct LiveSettings {
    /// `section.key` -> `lmb.toml` token.
    pub settings: BTreeMap<String, String>,
    /// The keys the menu cannot change here: never proposed.
    pub locked: Vec<String>,
}

/// Installed by the overlay host, like [`set_preset_source`].
pub fn set_settings_source(source: fn() -> LiveSettings) {
    let _ = SETTINGS_SOURCE.set(source);
}

/// A run's place in its tuning session.
#[derive(Clone, Debug, PartialEq)]
struct Tuning {
    target: u16,
    /// From 1.
    iteration: u8,
    /// The first run's id; `None` for the first run itself.
    session: Option<String>,
    applied: Vec<Change>,
}

impl Tuning {
    fn first(target: u16) -> Option<Self> {
        (TARGET_MIN..=TARGET_MAX).contains(&target).then(|| Self { target, iteration: 1, session: None, applied: Vec::new() })
    }

    /// The confirmation of `run` once `done` was applied; `None` when the
    /// session is over.
    fn after(run: &Run, done: Vec<Change>) -> Option<Self> {
        let proposal = run.proposal.as_ref().filter(|p| p.may_continue())?;
        let mut applied = run.applied.clone();
        applied.extend(done);
        Some(Self {
            target: proposal.target_fps,
            iteration: proposal.iteration.max(1) + 1,
            session: Some(run.session.clone().unwrap_or_else(|| run.id.clone())),
            applied,
        })
    }
}

const TARGET_MIN: u16 = 20;
const TARGET_MAX: u16 = 360;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Pipelines being made or waiting to be: 0 once a scene has all it draws with.
pub fn pipelines_in_the_making() -> u64 {
    crate::pipeline::make::waiting() + crate::pipeline::make::making_now()
}

/// Whether a run is measured without frame generation: always, except the
/// one that confirms frame generation as a proposed setting.
fn holds_generation(tuning: Option<&Tuning>) -> bool {
    !tuning.is_some_and(|t| t.applied.iter().any(|c| c.key == tune::FG_KEY && c.to != "off"))
}

/// The settings a run without frame generation was measured with.
fn without_generation(live: &mut LiveSettings, preset: &mut Preset) {
    if let Some(token) = live.settings.get_mut(tune::FG_KEY) {
        *token = "off".into();
    }
    preset.frame_gen = "Désactivé".into();
}

/// The built-in routes: French name, route text.
pub fn routes() -> &'static [(&'static str, &'static str)] {
    builtin()
}

/// The counters `presented` differences, as read at the last present.
#[derive(Clone, Copy, Default)]
struct Counters {
    drawn: u64,
    dropped: u64,
    blocked_us: u64,
}

impl Counters {
    fn now(drawn: u64, dropped: u64, blocked_us: u64) -> Self {
        Self { drawn, dropped, blocked_us }
    }
}

/// Memory and pipeline queues, read every 0,25 s (DXGI and process queries
/// are not for every present) and repeated into each record until the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sample {
    vram_used_mib: u32,
    vram_budget_mib: u32,
    /// The process's private (committed) bytes.
    ram_mib: u32,
    pipelines_waiting: u32,
    pipelines_making: u32,
}

impl Sample {
    fn read() -> Self {
        let mib = |bytes: u64| (bytes >> 20).min(u64::from(u32::MAX)) as u32;
        let count = |n: u64| n.min(u64::from(u32::MAX)) as u32;
        let (vram_used_mib, vram_budget_mib) = crate::host::host_if_initialized()
            .and_then(|h| h.video_memory())
            .map_or((0, 0), |[budget, used, ..]| (mib(used), mib(budget)));
        Self {
            vram_used_mib,
            vram_budget_mib,
            ram_mib: mib(crate::host::private_bytes()),
            pipelines_waiting: count(crate::pipeline::make::waiting()),
            pipelines_making: count(crate::pipeline::make::making_now()),
        }
    }

    /// Nothing was read yet (before the first sample of a run).
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// `b - a` in ms when both timestamps exist and are in order.
fn span_ms(a: u64, b: u64, freq: u64) -> Option<f32> {
    (a != 0 && b != 0 && b >= a).then(|| qpc_to_us(b - a, freq) as f32 / 1000.0)
}

/// Fills a record's phases from the flight frame that ended with its
/// present: game (previous present end to first submit), submit (first to
/// last submit), present wait (call to return), and the frame's counters.
/// The CPU time is taken from the same frame when it has one, so that it
/// agrees with the phases (the value given at the present was the previous
/// frame's, `larp_core::flight::last_cpu_ms` being stored at present end).
fn fill_phases(d: &mut Detail, f: &FlightFrame, freq: u64) {
    let us = |v: u64| v as f32 / 1000.0;
    d.game_ms = span_ms(f.prev_present_end, f.first_submit_begin, freq);
    d.submit_ms = span_ms(f.first_submit_begin, f.last_submit_end, freq);
    d.present_wait_ms = span_ms(f.present_call, f.present_end, freq);
    if let Some(cpu) = span_ms(f.prev_present_end, f.present_call, freq).filter(|&ms| ms > 0.0) {
        d.cpu_ms = Some(cpu);
    }
    d.pso_ms = Some(us(f.pso_wait_us));
    d.stream_ms = Some(us(f.tex_drain_us + f.mips_us + f.ds_wait_us));
    d.bink_ms = Some(us(f.bink_us));
    d.submits = Some(f.submits);
    d.max_submit_ms = Some(f.max_submit_us as f32 / 1000.0);
    d.fg_state = Some(f.fg_state);
    d.rt_compact_count = Some(f.rt_compact_count);
    d.mips_deferred = Some(f.mips_deferred);
}

struct ZoneRec {
    index: usize,
    name: String,
    started: Instant,
    details: Vec<Detail>,
    shown: u64,
    unfocused: u32,
}

struct Recorder {
    route: Route,
    hash: String,
    preset: Preset,
    live: LiveSettings,
    tuning: Option<Tuning>,
    compare: u8,
    started: Instant,
    zone: Option<ZoneRec>,
    scenes: Vec<(SceneRun, Vec<Detail>)>,
    /// What the load of each zone came to, by zone.
    loads: BTreeMap<usize, LoadReport>,
    /// Frame generation was on and is held off for this run.
    fg_held: bool,
    last: Option<Counters>,
    fg_seen: bool,
    unfocused: u32,
    /// `(seconds since start, ms, frames shown)` of the last `RECENT_SECONDS`.
    recent: VecDeque<(f32, f32, u32)>,
    snapshot_at: f32,
    phase: BenchPhase,
    progress: Progress,
    /// The newest flight frame seen (its `present_id`).
    last_frame_id: u64,
    /// The `present_id` of the frame that ends with the last record pushed,
    /// whose phases are filled when that frame shows up.
    expect_frame: Option<u64>,
    /// The latest memory and pipeline reading, repeated into each record.
    sample: Sample,
}

impl Recorder {
    fn new(route: Route, text: &str, preset: Preset, compare: u8, tuning: Option<Tuning>) -> Self {
        let zones = route.zones.len();
        Self {
            route,
            hash: route_hash(text),
            preset,
            live: LiveSettings::default(),
            tuning,
            compare,
            started: Instant::now(),
            zone: None,
            scenes: Vec::new(),
            loads: BTreeMap::new(),
            fg_held: false,
            last: None,
            fg_seen: false,
            unfocused: 0,
            recent: VecDeque::new(),
            snapshot_at: -1.0,
            phase: BenchPhase::Waiting,
            progress: Progress { zones, ..Progress::default() },
            last_frame_id: 0,
            expect_frame: None,
            sample: Sample::default(),
        }
    }

    /// The frame that ended with the last record's present has arrived: its
    /// phases go into that record. A frame with another id (missed, or the
    /// record is from before this zone) fills nothing.
    fn take_frame(&mut self, frame: Option<FlightFrame>) {
        let Some(f) = frame else { return };
        if self.expect_frame == Some(f.present_id)
            && let Some(zone) = self.zone.as_mut()
            && let Some(d) = zone.details.last_mut()
        {
            fill_phases(d, &f, qpc_freq());
            self.expect_frame = None;
        }
        self.last_frame_id = f.present_id;
    }

    fn seconds(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    /// One engine present. `dt_ms` is the interval since the last one (one
    /// real frame). `cpu_ms` is `larp_core::flight::last_cpu_ms()`, `gpu_busy`
    /// the card's busy share of the last second, from which the frame's GPU
    /// time is derived as the F9 HUD does.
    #[allow(clippy::too_many_arguments)]
    fn present(
        &mut self,
        dt_ms: f32,
        shown_frames: u32,
        cpu_ms: f32,
        gpu_busy: Option<f32>,
        now: Counters,
        focused: bool,
        frame: Option<FlightFrame>,
    ) {
        let shown = shown_frames.max(1);
        let prev = self.last.replace(now);
        if matches!(self.progress.phase, FlightPhase::Waiting | FlightPhase::Loading) {
            // Behind the loading screen: no figure, not even of the live strip, is of these frames.
            self.take_frame(frame);
            self.expect_frame = None;
            self.recent.clear();
            return;
        }
        let t = self.seconds();
        self.recent.push_back((t, dt_ms, shown));
        while self.recent.front().is_some_and(|(at, ..)| t - at > RECENT_SECONDS) {
            self.recent.pop_front();
        }
        self.take_frame(frame);
        if !self.progress.measuring() {
            self.expect_frame = None;
            return;
        }
        if shown > 1 {
            self.fg_seen = true;
        }
        let sample = self.sample;
        let Some(zone) = self.zone.as_mut() else { return };
        let Some(prev) = prev else { return };
        let delta = |a: u64, b: u64| a.saturating_sub(b).min(u64::from(u32::MAX)) as u32;
        zone.shown += u64::from(shown);
        if !focused {
            zone.unfocused += 1;
            self.unfocused += 1;
        }
        let dropped = delta(now.dropped, prev.dropped);
        let sampled = |v: u32| (!sample.is_empty()).then_some(v);
        zone.details.push(Detail {
            at: zone.started.elapsed().as_secs_f32(),
            ms: dt_ms,
            real_ms: None,
            generated: Some(false),
            cpu_ms: (cpu_ms > 0.0 && cpu_ms.is_finite()).then_some(cpu_ms),
            gpu_ms: gpu_busy.filter(|b| b.is_finite()).map(|b| dt_ms * b),
            draws: Some(delta(now.drawn, prev.drawn)),
            shader_misses: Some(dropped),
            pso_blocked_ms: Some(now.blocked_us.saturating_sub(prev.blocked_us) as f32 / 1000.0),
            pos: self.progress.pos,
            dropped: Some(dropped),
            vram_used_mib: sampled(sample.vram_used_mib),
            vram_budget_mib: sampled(sample.vram_budget_mib),
            ram_mib: sampled(sample.ram_mib),
            pipelines_waiting: sampled(sample.pipelines_waiting),
            pipelines_making: sampled(sample.pipelines_making),
            ..Detail::default()
        });
        // The frame ending with this present is the one after the newest seen.
        self.expect_frame = Some(self.last_frame_id + 1);
    }

    fn zone_begins(&mut self, index: usize, name: &str) {
        self.expect_frame = None;
        // The flight starts a zone over when the game's script changes under it: what was read is dropped.
        if let Some(cut) = self.zone.take() {
            eprintln!("bench: zone {} '{}' starts over, {} frames dropped", cut.index + 1, cut.name, cut.details.len());
            self.unfocused = self.unfocused.saturating_sub(cut.unfocused);
        }
        self.zone = Some(ZoneRec {
            index,
            name: name.to_owned(),
            started: Instant::now(),
            details: Vec::with_capacity(4096),
            shown: 0,
            unfocused: 0,
        });
        self.phase = BenchPhase::Flying;
    }

    /// `frame` is the ring's newest frame at this moment: the last record's
    /// own frame may already be in it.
    fn zone_ends(&mut self, index: usize, frame: Option<FlightFrame>) {
        self.take_frame(frame);
        self.expect_frame = None;
        let Some(mut zone) = self.zone.take() else { return };
        if zone.index != index {
            tracing::warn!(begun = zone.index, ended = index, "bench: zone indexes disagree");
        }
        let mut scene = SceneRun::new(&zone_label(&zone.name), index as u32, &mut zone.details, &[]);
        scene.set_shown(zone.shown as usize);
        scene.camera_held = self.progress.missed as usize;
        scene.load = self.loads.get(&index).copied();
        eprintln!(
            "bench: zone {} '{}' scored: {} frames, {:.1} fps, 1% low {:.1}, {} hitches, {} microstutters, {} shown, {} unfocused; \
             cpu {:.1} ms (game {:.1}, submit {:.1}, present wait {:.1}), gpu {:.1} ms, {:?}, {} frames on missing pipelines, vram {} MiB (peak {}), ram {} MiB",
            index + 1,
            zone.name,
            scene.stats.frames,
            scene.stats.fps,
            scene.stats.low_1,
            scene.hitches.len(),
            scene.microstutters.len(),
            zone.shown,
            zone.unfocused,
            scene.phases.cpu_ms,
            scene.phases.game_ms,
            scene.phases.submit_ms,
            scene.phases.present_wait_ms,
            scene.phases.gpu_ms,
            scene.phases.bound,
            scene.pipelines_missing,
            scene.memory.vram_end,
            scene.memory.vram_peak,
            scene.memory.ram_end,
        );
        self.scenes.push((scene, zone.details));
        self.phase = BenchPhase::Settling;
    }

    fn update_phase(&mut self, progress: Progress) {
        self.progress = progress;
        self.phase = match progress.phase {
            FlightPhase::Waiting => BenchPhase::Waiting,
            FlightPhase::Loading => BenchPhase::Loading,
            FlightPhase::Settling => BenchPhase::Settling,
            // The lead: flown, not measured yet.
            FlightPhase::Flying if progress.settling => BenchPhase::Settling,
            FlightPhase::Flying => BenchPhase::Flying,
            FlightPhase::Done => self.phase,
        };
    }

    fn snapshot(&self) -> BenchSnapshot {
        let mut snap = BenchSnapshot {
            phase: self.phase,
            scene: self.progress.zone.min(u8::MAX as usize) as u8,
            scenes: self.progress.zones.min(u8::MAX as usize) as u8,
            scene_name: Text::from_str(&zone_label(self.progress.zone_name.as_str())),
            seconds_in: self.progress.seconds_in,
            seconds_total: self.progress.seconds_total,
            load: self.progress.load,
            ..BenchSnapshot::default()
        };
        let t = self.seconds();
        let last_second: Vec<&(f32, f32, u32)> = self.recent.iter().filter(|(at, ..)| t - at <= 1.0).collect();
        let span: f32 = last_second.iter().map(|(_, ms, _)| ms).sum::<f32>() / 1000.0;
        if span > 0.0 {
            snap.fps_real = last_second.len() as f32 / span;
            let shown: u32 = last_second.iter().map(|(.., s)| s).sum();
            if shown as f32 > last_second.len() as f32 * 1.1 {
                snap.fps_shown = Some(shown as f32 / span);
            }
        }
        let ms: Vec<f32> = self.recent.iter().map(|(_, ms, _)| *ms).collect();
        let n = ms.len();
        let slot = |i: usize| if n <= TRACE_POINTS { i } else { i * TRACE_POINTS / n };
        if n <= TRACE_POINTS {
            snap.recent[..n].copy_from_slice(&ms);
            snap.recent_len = n as u16;
        } else {
            for (i, &v) in ms.iter().enumerate() {
                let s = slot(i);
                snap.recent[s] = snap.recent[s].max(v);
            }
            snap.recent_len = TRACE_POINTS as u16;
        }
        for (i, idx) in larp_bench::stats::hitches(&ms).into_iter().take(MAX_MARKS).enumerate() {
            snap.recent_hitches[i] = (slot(idx) as u16, ms[idx]);
            snap.recent_hitch_len = (i + 1) as u8;
        }
        for (i, (idx, _)) in larp_bench::stats::microstutters(&ms).into_iter().take(MAX_MARKS).enumerate() {
            snap.recent_micro[i] = slot(idx) as u16;
            snap.recent_micro_len = (i + 1) as u8;
        }
        // The phases of the last second's records of the zone being flown.
        if let Some(zone) = &self.zone {
            let since = zone.started.elapsed().as_secs_f32() - 1.0;
            let tail = &zone.details[zone.details.partition_point(|d| d.at < since)..];
            snap.phases = run::phases_of(tail);
            snap.pipelines_missing =
                tail.iter().filter(|d| d.pso_ms.or(d.pso_blocked_ms).is_some_and(|ms| ms > 0.0)).count().min(usize::from(u16::MAX)) as u16;
            let draws: Vec<u32> = tail.iter().filter_map(|d| d.draws).collect();
            if !draws.is_empty() {
                snap.draws = (draws.iter().map(|&n| u64::from(n)).sum::<u64>() / draws.len() as u64) as u32;
            }
        }
        snap.vram_used_mib = self.sample.vram_used_mib;
        snap.vram_budget_mib = self.sample.vram_budget_mib;
        snap.ram_mib = self.sample.ram_mib;
        snap
    }
}

/// A saved run as the overlay lists it: with its folder and the send state
/// its markers say.
fn summarize(run: &Run, store: &Store) -> Box<RunSummary> {
    let mut summary = Box::new(RunSummary::from(run));
    let folder = store.folder(&run.id);
    summary.folder = Text::from_str(&folder.to_string_lossy());
    summary.sent = run::send_state_in(&folder);
    summary
}

/// Re-reads the send markers of the listed runs, at most every `MARKERS_EVERY`;
/// a run being sent by the game itself reads `Requested` whatever its markers say.
fn refresh_markers(list: &mut [Box<RunSummary>]) {
    let mut read = lock(&MARKERS_READ);
    if read.is_some_and(|at| at.elapsed() < MARKERS_EVERY) {
        return;
    }
    *read = Some(Instant::now());
    drop(read);
    let sending = lock(&SENDING).clone();
    for summary in list.iter_mut().filter(|s| !s.folder.is_empty()) {
        // In flight: the marker on disk is the previous attempt's.
        summary.sent = if sending.as_deref() == Some(summary.folder.as_str()) {
            SendState::Requested
        } else {
            run::send_state_in(Path::new(summary.folder.as_str()))
        };
    }
}

fn publish_snapshot(snap: BenchSnapshot) {
    *lock(&SNAPSHOT) = Some(snap);
}

fn publish_phase(phase: BenchPhase, error: &str) {
    let mut guard = lock(&SNAPSHOT);
    let snap = guard.get_or_insert_with(BenchSnapshot::default);
    snap.phase = phase;
    snap.error = Text::from_str(error);
}

const HOOKS: Hooks = Hooks { zone_loaded: on_zone_loaded, zone_begins: on_zone_begins, zone_ends: on_zone_ends, done: on_done, failed: on_failed };

fn on_zone_loaded(index: usize, load: LoadReport) {
    if let Some(r) = lock(&REC).as_mut() {
        r.loads.insert(index, load);
    }
}

fn on_zone_begins(index: usize, name: &str) {
    let mut rec = lock(&REC);
    if let Some(r) = rec.as_mut() {
        r.zone_begins(index, name);
        let snap = r.snapshot();
        drop(rec);
        publish_snapshot(snap);
    }
}

fn on_zone_ends(index: usize) {
    let frame = larp_core::flight::last_frame();
    let mut rec = lock(&REC);
    if let Some(r) = rec.as_mut() {
        r.zone_ends(index, frame);
        let snap = r.snapshot();
        drop(rec);
        publish_snapshot(snap);
    }
}

fn on_done() {
    let Some(rec) = lock(&REC).take() else { return };
    crate::dlssfg::hold(false);
    larp_core::flight::want_frames(false);
    publish_phase(BenchPhase::Saving, "");
    let ((run, compare), scenes) = finish(rec, run::larp_env(std::env::vars()));
    let save = move || {
        let store = Store::new(&install_root());
        let older_runs = store.latest(MAX_HISTORY);
        let older = pick_comparison(&older_runs, &run, compare);
        let csv = run::csv(&scenes);
        let report = run::report_fr(&run, older);
        match store.save(&run, &csv, &report) {
            Ok(folder) => {
                eprintln!("bench: saved {}", folder.display());
                tracing::info!(folder = %folder.display(), fps = run.overall.fps, "bench: run saved");
            }
            Err(e) => {
                tracing::warn!(error = %e, "bench: run not saved");
                eprintln!("bench: ERROR: run not saved: {e}");
                RECORDING.store(false, Ordering::Release);
                publish_phase(BenchPhase::Failed, "Le benchmark n'a pas pu être enregistré");
                return;
            }
        }
        let mut history = lock(&HISTORY);
        let list = history.get_or_insert_with(|| older_runs.iter().map(|r| summarize(r, &store)).collect());
        list.insert(0, summarize(&run, &store));
        list.truncate(MAX_HISTORY);
        drop(history);
        RECORDING.store(false, Ordering::Release);
        publish_phase(BenchPhase::Done, "");
    };
    // Writing the files is not for the script thread.
    if std::thread::Builder::new().name("larp-bench-save".into()).spawn(save).is_err() {
        RECORDING.store(false, Ordering::Release);
        publish_phase(BenchPhase::Failed, "Le benchmark n'a pas pu être enregistré");
    }
}

fn on_failed(reason: &str) {
    let had = lock(&REC).take().is_some();
    crate::dlssfg::hold(false);
    larp_core::flight::want_frames(false);
    RECORDING.store(false, Ordering::Release);
    if had {
        eprintln!("bench: failed: {reason}");
        publish_phase(BenchPhase::Failed, &french_reason(reason));
    }
}

/// The flight's log reason, as the player reads it.
fn french_reason(reason: &str) -> String {
    if reason.starts_with("Benchmark arrêté") {
        "Benchmark arrêté".into()
    } else if reason.starts_with("camera failed to take over") {
        "La caméra du benchmark n'a pas pu prendre la main".into()
    } else if reason.starts_with("script owner election timed out") {
        "Aucun script du jeu n'a répondu : chargez une partie et réessayez".into()
    } else if reason.starts_with("camera orientation invalid") {
        "La caméra du benchmark a perdu son orientation".into()
    } else if reason.starts_with("script owner thread changed") {
        "Le script du jeu a changé en plein vol".into()
    } else if reason.starts_with("CREATE_CAMERA_WITH_PARAMS failed") {
        "La caméra du benchmark n'a pas pu être créée".into()
    } else if reason.starts_with("panic") {
        "Erreur interne du benchmark".into()
    } else {
        format!("Benchmark interrompu : {reason}")
    }
}

/// Builds the run from the recorder, with its comparison choice; `env` is
/// the engine's `LARP_*` environment (`run::larp_env`), already redacted.
fn finish(
    rec: Recorder,
    env: std::collections::BTreeMap<String, String>,
) -> ((Run, u8), Vec<(String, Vec<Detail>)>) {
    let mut scenes = Vec::with_capacity(rec.scenes.len());
    let mut details = Vec::with_capacity(rec.scenes.len());
    for (scene, d) in rec.scenes {
        details.push((scene.name.clone(), d));
        scenes.push(scene);
    }
    let mut notes = Vec::new();
    if rec.fg_held {
        notes.push(String::from("Génération d'images coupée pendant la mesure, puis remise"));
    }
    let rushed = scenes.iter().filter(|s: &&SceneRun| s.load.is_some_and(|l| !l.calm)).count();
    if rushed > 0 {
        notes.push(format!("Le monde se chargeait encore au départ de {rushed} scène(s) : leurs saccades peuvent venir du chargement"));
    }
    if rec.fg_seen {
        notes.push(String::from("Le score ne compte que les images réelles : la génération d'images était active"));
    }
    let misses: u64 = details.iter().flat_map(|(_, d)| d.iter()).map(|d| u64::from(d.shader_misses.unwrap_or(0))).sum();
    if misses > 0 {
        notes.push(format!("{misses} pipelines manquaient pendant la mesure : relancez pour un score propre"));
    }
    if rec.unfocused > 0 {
        notes.push(format!("La fenêtre du jeu n'avait pas le focus pendant {} images", rec.unfocused));
    }
    let held: usize = scenes.iter().map(|s| s.camera_held).sum();
    if held > 0 {
        notes.push(format!("La caméra n'a pas pu bouger pendant {held} images (aucun tick de script)"));
    }
    if scenes.len() < rec.route.zones.len() {
        notes.push(format!("{} zones sur {} ont été mesurées", scenes.len(), rec.route.zones.len()));
    }
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut run = Run {
        schema: run::SCHEMA,
        id: run::stamp(unix),
        engine: engine(),
        hardware: hardware(),
        preset: rec.preset,
        route: rec.route.name.clone(),
        route_hash: rec.hash,
        scenes,
        notes,
        env,
        settings: rec.live.settings,
        locked: rec.live.locked,
        ..Default::default()
    };
    run.finish();
    if let Some(t) = rec.tuning {
        run.target_fps = Some(t.target);
        run.iteration = t.iteration;
        run.session = Some(t.session.unwrap_or_else(|| run.id.clone()));
        run.applied = t.applied;
        run.proposal = Some(tune::propose(&run, Goal::new(t.target), t.iteration));
    }
    ((run, rec.compare), details)
}

/// The older run to compare with: 0 the last one, 1 the best one, 2 none;
/// never the run itself, never one of another route.
fn pick_comparison<'a>(older: &'a [Run], run: &Run, compare: u8) -> Option<&'a Run> {
    let mut same = older.iter().filter(|r| r.id != run.id && r.route_hash == run.route_hash);
    match compare {
        0 => same.next(),
        1 => same.max_by(|a, b| a.overall.fps.total_cmp(&b.overall.fps)),
        _ => None,
    }
}

fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

/// Hosted executables live under `bin`; the install root is the folder above it.
fn install_root_of(exe_dir: &Path) -> PathBuf {
    if exe_dir.file_name().is_some_and(|name| name.eq_ignore_ascii_case("bin"))
        && let Some(parent) = exe_dir.parent().filter(|dir| !dir.as_os_str().is_empty())
    {
        return parent.to_path_buf();
    }
    exe_dir.to_path_buf()
}

fn install_root() -> PathBuf {
    install_root_of(&exe_dir())
}

fn engine() -> Engine {
    let stamp = std::fs::read_to_string(exe_dir().join("BUILD.txt"))
        .ok()
        .and_then(|t| t.lines().next().map(|l| l.trim().to_owned()))
        .unwrap_or_default();
    Engine { name: "7th".into(), version: env!("CARGO_PKG_VERSION").into(), build_stamp: stamp }
}

fn cpu_brand() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        use core::arch::x86_64::__cpuid;
        // `__cpuid` is safe on x86_64 (the instruction exists on every such
        // processor); the brand string leaves are read only after the
        // extended maximum leaf admits them.
        let most = __cpuid(0x8000_0000).eax;
        if most >= 0x8000_0004 {
            let mut bytes = Vec::with_capacity(48);
            for leaf in 0x8000_0002..=0x8000_0004 {
                let r = __cpuid(leaf);
                for reg in [r.eax, r.ebx, r.ecx, r.edx] {
                    bytes.extend_from_slice(&reg.to_le_bytes());
                }
            }
            let brand = String::from_utf8_lossy(&bytes);
            let brand = brand.trim_matches(char::from(0)).split_whitespace().collect::<Vec<_>>().join(" ");
            if !brand.is_empty() {
                return brand;
            }
        }
    }
    String::from("processeur inconnu")
}

fn ram_mib() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a zeroed structure with its size set, filled by the call.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `m` is a live local of the declared size.
    if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { m.ullTotalPhys >> 20 } else { 0 }
}

fn windows_version() -> String {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    // SAFETY: a zeroed structure with its size set, filled by the call.
    let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
    info.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
    // SAFETY: `info` is a live local of the declared size.
    if unsafe { RtlGetVersion(&mut info) } < 0 {
        return String::from("Windows");
    }
    let name = if info.dwBuildNumber >= 22000 { "Windows 11" } else { "Windows 10" };
    format!("{name} (build {})", info.dwBuildNumber)
}

/// The adapter the engine runs on: description, driver version and VRAM.
/// The live host knows the first two (what the F9 specs strip shows); a
/// DXGI probe gives the dedicated memory of the adapter of that name.
fn gpu() -> (String, String, u64) {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIDevice, IDXGIFactory1};
    use windows::core::Interface;
    let (mut name, mut driver) = crate::host::host_if_initialized().map(|h| h.adapter_specs()).unwrap_or_default();
    let mut vram_mib = 0;
    // SAFETY: read-only DXGI queries on a factory of our own.
    if let Ok(factory) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }
        && let Some((desc, adapter)) = crate::sysprobe::preferred_adapter(&factory)
    {
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        let probed = String::from_utf16_lossy(&desc.Description[..len]).trim().to_owned();
        if name.is_empty() || name == probed {
            vram_mib = (desc.DedicatedVideoMemory >> 20) as u64;
            if name.is_empty() {
                name = probed;
            }
            // SAFETY: a plain query on the live adapter.
            if driver.is_none()
                && let Ok(umd) = unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID) }
            {
                let umd = umd as u64;
                let parts = [umd >> 48, (umd >> 32) & 0xffff, (umd >> 16) & 0xffff, umd & 0xffff];
                driver = Some(if desc.VendorId == 0x10de {
                    let v = (parts[2] % 10) * 10_000 + parts[3];
                    format!("{}.{:02}", v / 100, v % 100)
                } else {
                    format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3])
                });
            }
        }
    }
    if vram_mib == 0
        && let Some(h) = crate::host::host_if_initialized()
        && let Some(groups) = h.video_memory_groups()
    {
        vram_mib = groups[0][0] >> 20;
    }
    (name, driver.unwrap_or_default(), vram_mib)
}

fn hardware() -> Hardware {
    let (gpu, driver, vram_mib) = gpu();
    let [width, height] = crate::host::shown_swap_size();
    Hardware {
        cpu: cpu_brand(),
        gpu,
        driver,
        vram_mib,
        ram_mib: ram_mib(),
        width,
        height,
        refresh_hz: crate::monitor::chosen_refresh_hz().map(|hz| hz as f32),
        windows: windows_version(),
    }
}

/// Starts a run on the built-in route `route`, compared with `compare`
/// (0 last, 1 best, 2 none); `target` is the frame rate the player asks for
/// (0 for none), which makes the run propose settings; `preset` is what the
/// host knows of the live settings, stored in the run as given. The error is
/// French text for the player.
pub fn start(route: u8, compare: u8, live_graph: bool, target: u16, preset: Preset) -> Result<(), &'static str> {
    begin(route, compare, live_graph, preset, Tuning::first(target))
}

/// The newest saved run when its proposal can still be applied and confirmed.
fn pending_run() -> Option<Run> {
    Store::new(&install_root())
        .latest(1)
        .into_iter()
        .next()
        .filter(|run| run.proposal.as_ref().is_some_and(Proposal::may_continue))
}

/// The changes the newest run proposes, while its session may go on.
pub fn pending_proposal() -> Option<Proposal> {
    pending_run()?.proposal
}

/// Starts the confirmation run of the newest run's proposal: the same route
/// and target, one iteration further, `done` being the changes the host has
/// just applied. `tune::MAX_ITERATIONS` runs at most.
pub fn confirm(done: Vec<Change>, live_graph: bool, preset: Preset) -> Result<(), &'static str> {
    let run = pending_run().ok_or("Aucun réglage proposé à confirmer")?;
    let route = routes().iter().position(|(_, text)| route_hash(text) == run.route_hash).unwrap_or(0);
    let tuning = Tuning::after(&run, done).ok_or("Aucun réglage proposé à confirmer")?;
    begin(route as u8, 0, live_graph, preset, Some(tuning))
}

fn begin(route: u8, compare: u8, live_graph: bool, preset: Preset, tuning: Option<Tuning>) -> Result<(), &'static str> {
    let driver = DRIVER.get().ok_or("Le benchmark n'est pas disponible dans ce build")?;
    if super::ingame::shell_follows(GamePauseState::Loading) || super::ingame::shell_follows(GamePauseState::Frontend) {
        return Err("Chargez une partie avant de lancer le benchmark");
    }
    let &(label, text) = routes().get(usize::from(route)).ok_or("Parcours inconnu")?;
    let parsed = parse_route(text).map_err(|e| {
        tracing::warn!(error = %e, "bench: built-in route does not parse");
        "Le parcours est invalide"
    })?;
    // Before the recorder's lock: the host takes its own to answer.
    let mut live = SETTINGS_SOURCE.get().map(|f| f()).unwrap_or_default();
    let mut preset = preset;
    let mut rec = lock(&REC);
    if rec.is_some() {
        return Err("Un benchmark est déjà en cours");
    }
    let session = tuning.as_ref().map(|t| (t.target, t.iteration));
    let hold = holds_generation(tuning.as_ref()) && crate::dlssfg::asked_count() > 0;
    if hold {
        without_generation(&mut live, &mut preset);
    }
    let mut recorder = Recorder::new(parsed.clone(), text, preset, compare, tuning);
    recorder.live = live;
    recorder.fg_held = hold;
    recorder.sample = Sample::read();
    *rec = Some(recorder);
    RECORDING.store(true, Ordering::Release);
    larp_core::flight::want_frames(true);
    if let Err(e) = (driver.start)(parsed, HOOKS) {
        *rec = None;
        RECORDING.store(false, Ordering::Release);
        larp_core::flight::want_frames(false);
        tracing::warn!(error = %e, "bench: the flight did not start");
        return Err(if e.starts_with("Un benchmark") {
            "Un benchmark est déjà en cours"
        } else {
            "Le jeu n'est pas prêt : la caméra scriptée n'est pas disponible"
        });
    }
    if hold {
        // Under the loading screen of the first scene; given back when the run ends, however it does.
        crate::dlssfg::hold(true);
        eprintln!("bench: frame generation held off for the run");
    }
    let snap = rec.as_ref().map(Recorder::snapshot);
    drop(rec);
    if let Some(snap) = snap {
        publish_snapshot(snap);
    }
    eprintln!("bench: started '{label}' (compare={compare}, live_graph={live_graph})");
    if let Some((target, iteration)) = session {
        eprintln!("bench: target {target} fps, run {iteration} of {}", tune::MAX_ITERATIONS);
    }
    Ok(())
}

/// A run is on, its loading screens included.
pub(crate) fn recording() -> bool {
    RECORDING.load(Ordering::Relaxed)
}

/// Stops the run: the flight fails with `Benchmark arrêté` on its next tick,
/// nothing is kept.
pub fn stop() {
    if let Some(driver) = DRIVER.get()
        && RECORDING.load(Ordering::Acquire)
    {
        (driver.stop)();
    }
}

/// `Some` while a run is on or just ended, `None` when idle.
pub fn snapshot() -> Option<BenchSnapshot> {
    *lock(&SNAPSHOT)
}

fn loaded_history(history: &mut Option<Vec<Box<RunSummary>>>) -> &mut Vec<Box<RunSummary>> {
    let list = history.get_or_insert_with(|| {
        let store = Store::new(&install_root());
        store.latest(MAX_HISTORY).iter().map(|r| summarize(r, &store)).collect()
    });
    refresh_markers(list);
    list
}

/// The newest saved run, read from disk on first use; its `sent` state is
/// re-read from the run folder's markers at most every 2 s.
pub fn last() -> Option<Box<RunSummary>> {
    loaded_history(&mut lock(&HISTORY)).first().cloned()
}

fn run_sender() -> Sender {
    Sender {
        url: upload_url().unwrap_or_default(),
        key: std::env::var("LARP_BENCH_KEY").unwrap_or_default(),
        tester: std::env::var("LARP_BENCH_TESTER").unwrap_or_default(),
        build: engine().build_stamp,
        hostname: send::hostname(),
    }
}

/// Whether this PC has a server to send runs to.
pub fn can_send() -> bool {
    run_sender().ready()
}

/// Sends the newest saved run to the 7th server (section 8 of
/// `docs/benchmark.md`), on a `larp-bench-send` thread. The summary reads
/// `Requested` while the send is in flight, then the marker the thread leaves
/// says how it ended. A second click meanwhile is ignored. The error is
/// French text for the player.
pub fn request_send() -> Result<(), &'static str> {
    let mut guard = lock(&HISTORY);
    let list = loaded_history(&mut guard);
    let Some(newest) = list.first_mut() else {
        return Err("Aucun benchmark à envoyer");
    };
    let folder = PathBuf::from(newest.folder.as_str());
    let sender = run_sender();
    {
        let mut sending = lock(&SENDING);
        if sending.is_some() {
            return Ok(());
        }
        *sending = Some(newest.folder.as_str().to_owned());
    }
    newest.sent = SendState::Requested;
    let id = newest.id.as_str().to_owned();
    eprintln!("bench: sending {id}");
    let spawned = std::thread::Builder::new().name("larp-bench-send".into()).spawn(move || {
        match sender.send_run(&folder, &id) {
            Ok(()) => eprintln!("bench: {id} sent"),
            Err(reason) => eprintln!("bench: {id} not sent: {reason}"),
        }
        *lock(&SENDING) = None;
        // The next marker refresh is immediate, so the UI flips at once.
        *lock(&MARKERS_READ) = None;
    });
    if spawned.is_err() {
        *lock(&SENDING) = None;
        newest.sent = SendState::Failed;
        return Err("L'envoi n'a pas pu démarrer");
    }
    Ok(())
}

/// `LARP_BENCH_UPLOAD` when set and not blank: the game sends runs itself.
fn upload_url() -> Option<String> {
    std::env::var("LARP_BENCH_UPLOAD").ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// The run to compare `run` with: 0 the last other run, 1 the best other
/// run, 2 none.
pub fn compare(run: &RunSummary, compare: u8) -> Option<Box<RunSummary>> {
    let mut guard = lock(&HISTORY);
    let list = loaded_history(&mut guard);
    let mut others = list.iter().filter(|r| r.id != run.id);
    match compare {
        0 => others.next().cloned(),
        1 => others.max_by(|a, b| a.fps.total_cmp(&b.fps)).cloned(),
        _ => None,
    }
}

fn auto_start_wanted() -> bool {
    static WANTED: OnceLock<bool> = OnceLock::new();
    *WANTED.get_or_init(|| {
        std::env::var("LARP_BENCH_START")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes"))
    })
}

/// `LARP_BENCH_START=1`: the built-in route starts with recording once the
/// world is up; the flight's own `WaitWorld` then waits for the fade-in and
/// the player ped.
fn auto_start() {
    if AUTO_STARTED.load(Ordering::Relaxed) || !auto_start_wanted() || DRIVER.get().is_none() {
        return;
    }
    if !super::ingame::shell_follows(GamePauseState::Playing) {
        return;
    }
    if AUTO_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let preset = PRESET_SOURCE
        .get()
        .map(|f| f())
        .unwrap_or_else(|| Preset { name: "Réglages en cours".into(), ..Preset::default() });
    let target = std::env::var("LARP_BENCH_TARGET_FPS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    match start(0, 0, true, target, preset) {
        Ok(()) => eprintln!("bench: LARP_BENCH_START: run started"),
        Err(e) => eprintln!("bench: LARP_BENCH_START: {e}"),
    }
}

/// One present, from `ingame::frame_presented_with`: its interval, the frames
/// shown per present under frame generation, and the meter's facts.
#[allow(clippy::too_many_arguments)]
pub(crate) fn presented(
    dt_ms: f32,
    shown_frames: u32,
    cpu_ms: f32,
    gpu_busy: Option<f32>,
    draws: u64,
    dropped: u64,
    pso_blocked_us: u64,
) {
    if !RECORDING.load(Ordering::Relaxed) {
        auto_start();
        return;
    }
    let Some(driver) = DRIVER.get() else { return };
    let frame = larp_core::flight::last_frame();
    let mut guard = lock(&REC);
    let Some(rec) = guard.as_mut() else { return };
    let was = (rec.phase, rec.progress.zone);
    if let Some(progress) = (driver.progress)() {
        rec.update_phase(progress);
    }
    // The loading screen goes up and comes off with the camera, not at the next reading.
    let turned = was != (rec.phase, rec.progress.zone);
    rec.present(
        dt_ms,
        shown_frames,
        cpu_ms,
        gpu_busy,
        Counters::now(draws, dropped, pso_blocked_us),
        crate::frame::window_focused(),
        frame,
    );
    let t = rec.seconds();
    if turned || t - rec.snapshot_at >= SNAPSHOT_EVERY_S {
        rec.snapshot_at = t;
        rec.sample = Sample::read();
        let snap = rec.snapshot();
        drop(guard);
        publish_snapshot(snap);
        // The listed runs' send markers, without ever waiting on the UI thread.
        if let Ok(mut history) = HISTORY.try_lock()
            && let Some(list) = history.as_mut()
        {
            refresh_markers(list);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_route_is_served_and_parses() {
        assert_eq!(routes().len(), 1);
        assert_eq!(routes()[0].0, "Leonida 7th");
        assert!(parse_route(routes()[0].1).is_ok());
    }

    #[test]
    fn install_root_is_the_folder_above_bin() {
        assert_eq!(install_root_of(Path::new("C:/Game/7th/bin")), PathBuf::from("C:/Game/7th"));
        assert_eq!(install_root_of(Path::new("C:/Game/7th/BIN")), PathBuf::from("C:/Game/7th"));
        assert_eq!(install_root_of(Path::new("C:/Game/7th")), PathBuf::from("C:/Game/7th"));
    }

    fn recorder() -> Recorder {
        let (_, text) = routes()[0];
        Recorder::new(parse_route(text).unwrap(), text, Preset::default(), 0, None)
    }

    fn flying(rec: &mut Recorder, zone: usize) {
        rec.update_phase(Progress {
            phase: FlightPhase::Flying,
            zone,
            zones: 7,
            zone_name: Text::from_str(&rec.route.zones[zone].name.clone()),
            seconds_in: 1.0,
            seconds_total: 15.0,
            settling: false,
            load: 0.0,
            pos: [1.0, 2.0, 3.0],
            missed: 2,
        });
    }

    #[test]
    fn presents_are_recorded_only_while_a_zone_flies_and_counters_are_differenced() {
        let mut rec = recorder();
        // Settling: nothing is kept, but the counters are primed.
        rec.present(16.7, 1, 4.0, Some(0.5), Counters::now(100, 5, 1_000), true, None);
        assert!(rec.zone.is_none());
        rec.zone_begins(0, "highway_cars_noon");
        flying(&mut rec, 0);
        rec.present(16.7, 1, 4.0, Some(0.5), Counters::now(1_100, 7, 3_000), true, None);
        rec.present(33.4, 2, 9.0, None, Counters::now(2_100, 7, 3_000), false, None);
        let zone = rec.zone.as_ref().unwrap();
        assert_eq!(zone.details.len(), 2);
        let d = &zone.details[0];
        assert_eq!(
            (d.ms, d.generated, d.cpu_ms, d.draws, d.shader_misses, d.dropped),
            (16.7, Some(false), Some(4.0), Some(1000), Some(2), Some(2))
        );
        assert!((d.gpu_ms.unwrap() - 8.35).abs() < 1e-3 && (d.pso_blocked_ms.unwrap() - 2.0).abs() < 1e-5);
        assert_eq!(d.pos, [1.0, 2.0, 3.0]);
        assert_eq!((d.game_ms, d.vram_used_mib, d.ram_mib), (None, None, None), "no frame, no sample yet");
        assert_eq!((zone.details[1].gpu_ms, zone.details[1].shader_misses), (None, Some(0)));
        assert_eq!((zone.shown, zone.unfocused, rec.fg_seen), (3, 1, true));
        rec.zone_ends(0, None);
        assert_eq!(rec.scenes.len(), 1);
        let scene = &rec.scenes[0].0;
        assert_eq!(
            (scene.name.as_str(), scene.zone_index, scene.stats.frames, scene.presents, scene.camera_held),
            ("Autoroute sous la pluie", 0, 2, 3, 2)
        );
        assert_eq!(rec.phase, BenchPhase::Settling);
    }

    const FREQ_10MHZ: u64 = 10_000_000;

    /// A frame at 10 MHz QPC: game 12,1 ms, submit 9,3 ms, present wait 4,2 ms,
    /// 1 ms of nothing between the last submit and the present call.
    fn a_frame(id: u64) -> FlightFrame {
        let t = |ms: f64| (ms * 10_000.0).round() as u64;
        let base = t(1_000.0) + id * t(30.0);
        FlightFrame {
            present_id: id,
            prev_present_end: base,
            phases_begin: base + t(0.5),
            first_subrender_task: base + t(1.0),
            first_submit_begin: base + t(12.1),
            last_submit_end: base + t(21.4),
            present_call: base + t(22.4),
            present_end: base + t(26.6),
            pso_wait_us: 1_500,
            bink_us: 250,
            tex_drain_us: 300,
            rt_compact_count: 2,
            draws: 9_150,
            fg_state: 7,
            submits: 6,
            max_submit_us: 4_200,
            mips_pre_us: 100,
            mips_us: 700,
            m6_drop_us: 0,
            ds_wait_us: 1_000,
            mips_deferred: 3,
        }
    }

    #[test]
    fn phases_come_from_the_flight_frame_in_milliseconds() {
        let mut d = Detail { ms: 26.6, cpu_ms: Some(4.0), ..Default::default() };
        fill_phases(&mut d, &a_frame(1), FREQ_10MHZ);
        let near = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 1e-3);
        assert!(near(d.game_ms, 12.1) && near(d.submit_ms, 9.3) && near(d.present_wait_ms, 4.2), "{d:?}");
        assert!(near(d.cpu_ms, 22.4), "the CPU time is the frame's, not the previous one's: {d:?}");
        assert!(near(d.pso_ms, 1.5) && near(d.stream_ms, 2.0) && near(d.bink_ms, 0.25) && near(d.max_submit_ms, 4.2), "{d:?}");
        assert_eq!((d.submits, d.fg_state, d.rt_compact_count, d.mips_deferred), (Some(6), Some(7), Some(2), Some(3)));
        // Missing timestamps fill nothing, and keep the CPU time given.
        let mut d = Detail { ms: 26.6, cpu_ms: Some(4.0), ..Default::default() };
        fill_phases(&mut d, &FlightFrame { present_id: 2, present_end: 5, pso_wait_us: 10, ..FlightFrame::default() }, FREQ_10MHZ);
        assert_eq!((d.game_ms, d.submit_ms, d.present_wait_ms, d.cpu_ms, d.pso_ms), (None, None, None, Some(4.0), Some(0.01)));
        assert_eq!(span_ms(10, 5, FREQ_10MHZ), None, "out of order");
    }

    #[test]
    fn a_record_gets_the_phases_of_the_frame_that_ends_at_the_next_present() {
        let mut rec = recorder();
        // Before the zone: frame 1 is the newest.
        rec.present(30.0, 1, 4.0, Some(0.5), Counters::now(0, 0, 0), true, Some(a_frame(1)));
        rec.zone_begins(0, "highway_cars_noon");
        flying(&mut rec, 0);
        rec.sample = Sample { vram_used_mib: 9_830, vram_budget_mib: 15_995, ram_mib: 11_264, pipelines_waiting: 3, pipelines_making: 1 };
        // Record 0: the newest frame is still 1 (the present before the zone); nothing to fill.
        rec.present(30.0, 1, 4.0, Some(0.5), Counters::now(100, 0, 0), true, Some(a_frame(1)));
        // Record 1 arrives with frame 2, the one that ended with record 0.
        rec.present(30.0, 1, 4.0, Some(0.5), Counters::now(200, 0, 0), true, Some(a_frame(2)));
        // Frame 3 was missed by the ring reader: record 1 keeps no phases.
        rec.present(30.0, 1, 4.0, Some(0.5), Counters::now(300, 0, 0), true, Some(a_frame(4)));
        {
            let zone = rec.zone.as_ref().unwrap();
            assert_eq!(zone.details.len(), 3);
            let [d0, d1, d2] = [&zone.details[0], &zone.details[1], &zone.details[2]];
            assert!(d0.game_ms.is_some_and(|g| (g - 12.1).abs() < 1e-3) && d0.cpu_ms.is_some_and(|c| (c - 22.4).abs() < 1e-3), "{d0:?}");
            assert_eq!((d1.game_ms, d1.cpu_ms), (None, Some(4.0)), "{d1:?}");
            assert_eq!(d2.game_ms, None);
            assert_eq!((d0.vram_used_mib, d0.vram_budget_mib, d0.ram_mib, d0.pipelines_waiting, d0.pipelines_making), (Some(9_830), Some(15_995), Some(11_264), Some(3), Some(1)));
            assert_eq!(rec.expect_frame, Some(5));
        }
        // The snapshot shows the last second's phases and the sample.
        let snap = rec.snapshot();
        assert_eq!((snap.vram_used_mib, snap.vram_budget_mib, snap.ram_mib), (9_830, 15_995, 11_264));
        assert!((snap.phases.game_ms - 12.1).abs() < 1e-3, "{:?}", snap.phases);
        assert_eq!(snap.pipelines_missing, 1, "record 0 waited 1,5 ms on a pipeline");
        assert_eq!(snap.draws, 100);
        // The zone ends with the last record's frame already in the ring.
        rec.zone_ends(0, Some(a_frame(5)));
        let scene = &rec.scenes[0].0;
        assert_eq!(scene.pipelines_missing, 2, "records 0 and 2 have frames with a 1,5 ms pipeline wait");
        assert_eq!((scene.memory.vram_start, scene.memory.vram_end, scene.memory.ram_peak), (9_830, 9_830, 11_264));
        assert!((scene.phases.game_ms - 12.1).abs() < 1e-3);
        assert!(rec.scenes[0].1[2].game_ms.is_some(), "the last record got its frame at the zone's end");
        assert_eq!(rec.expect_frame, None);
    }

    #[test]
    fn summaries_carry_their_folder_and_the_send_markers_are_read() {
        let dir = std::env::temp_dir().join(format!("larp-gpu-bench-send-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        let mut run = Run { id: "20261227-103640".into(), ..Default::default() };
        run.finish();
        store.save(&run, "csv", "rapport").unwrap();
        let mut summary = summarize(&run, &store);
        assert_eq!(summary.folder.as_str(), store.folder(&run.id).to_string_lossy());
        assert_eq!(summary.sent, SendState::NotSent);
        std::fs::write(store.folder(&run.id).join(run::SEND_FAILED_MARKER), b"").unwrap();
        assert_eq!(summarize(&run, &store).sent, SendState::Failed);
        std::fs::write(store.folder(&run.id).join(run::SEND_DONE_MARKER), b"").unwrap();
        // The throttle: a refresh right after another changes nothing.
        *lock(&MARKERS_READ) = Some(Instant::now());
        refresh_markers(std::slice::from_mut(&mut summary));
        assert_eq!(summary.sent, SendState::NotSent);
        *lock(&MARKERS_READ) = None;
        refresh_markers(std::slice::from_mut(&mut summary));
        assert_eq!(summary.sent, SendState::Sent);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_run_carries_scenes_notes_env_and_a_fresh_id() {
        let mut rec = recorder();
        rec.present(16.7, 1, 4.0, None, Counters::now(0, 0, 0), true, None);
        for zone in 0..2 {
            rec.zone_begins(zone, &rec.route.zones[zone].name.clone());
            flying(&mut rec, zone);
            for i in 0..600 {
                let dropped = u64::from(zone == 1 && i == 300);
                rec.present(16.7, 1, 4.0, Some(0.4), Counters::now(1_000 * (i + 1), dropped, 0), true, None);
            }
            rec.zone_ends(zone, None);
        }
        let env = run::larp_env([("LARP_ONLINE_TOKEN".to_string(), "abc".to_string()), ("LARP_RR".into(), "1".into())].into_iter());
        let ((run, compare), details) = finish(rec, env);
        assert_eq!(compare, 0);
        assert_eq!(run.schema, run::SCHEMA);
        assert_eq!(run.id.len(), 15);
        assert_eq!(run.route, "leonida-7th-v3");
        assert_eq!(run.route_hash.len(), 16);
        assert_eq!(run.scenes.len(), 2);
        assert_eq!(run.overall.frames, 1200);
        assert!(run.scenes[0].frames.iter().all(|&ms| (ms - 16.7).abs() < 1e-4));
        assert_eq!(details.len(), 2);
        assert_eq!(details[1].0, "Centre-ville, vitres sous la pluie");
        assert!(details[0].1.iter().all(|d| d.cpu_ms == Some(4.0) && d.gpu_ms.is_some()));
        assert!(run.notes.iter().any(|n| n.starts_with("1 pipelines manquaient")), "{:?}", run.notes);
        assert!(run.notes.iter().any(|n| n.contains("2 zones sur 7")), "{:?}", run.notes);
        assert!(run.notes.iter().any(|n| n.contains("aucun tick de script")), "{:?}", run.notes);
        assert!(!run.notes.iter().any(|n| n.contains("génération d'images")));
        assert_eq!(run.env.get("LARP_ONLINE_TOKEN").map(String::as_str), Some("<masqué>"));
        assert_eq!(run.env.get("LARP_RR").map(String::as_str), Some("1"));
        assert_eq!(run.engine.name, "7th");
        assert!(!run.headline.is_empty());
    }

    #[test]
    fn a_target_makes_the_run_propose_and_a_confirmation_continue_its_session() {
        let fly = |tuning: Option<Tuning>| {
            let mut rec = recorder();
            rec.tuning = tuning;
            rec.live.settings.insert(tune::UPSCALER_MODE_KEY.into(), "quality".into());
            rec.live.locked.push(tune::FG_KEY.into());
            rec.present(25.0, 1, 10.0, None, Counters::now(0, 0, 0), true, None);
            rec.zone_begins(0, "highway_cars_noon");
            flying(&mut rec, 0);
            for i in 0..600 {
                rec.present(25.0, 1, 10.0, Some(0.95), Counters::now(1_000 * (i + 1), 0, 0), true, None);
            }
            rec.zone_ends(0, None);
            finish(rec, BTreeMap::new()).0.0
        };
        assert!(fly(Tuning::first(0)).proposal.is_none(), "no target, no proposal");
        let run = fly(Tuning::first(60));
        assert_eq!((run.target_fps, run.iteration, run.session.as_deref()), (Some(60), 1, Some(run.id.as_str())));
        let p = run.proposal.clone().unwrap();
        assert!(p.may_continue(), "{p:#?}");
        assert!(p.changes.iter().all(|c| c.key != tune::FG_KEY), "a locked row is not proposed: {p:#?}");
        let next = Tuning::after(&run, p.changes.clone()).unwrap();
        assert_eq!((next.target, next.iteration, next.session.as_deref()), (60, 2, Some(run.id.as_str())));
        assert_eq!(next.applied, p.changes);
        let mut last = run.clone();
        last.proposal.as_mut().unwrap().iteration = tune::MAX_ITERATIONS;
        assert!(Tuning::after(&last, Vec::new()).is_none(), "six runs at most");
    }

    #[test]
    fn the_comparison_is_the_last_or_best_other_run_of_the_same_route() {
        let mk = |id: &str, fps: f32, hash: &str| {
            let mut r = Run { id: id.into(), route_hash: hash.into(), ..Default::default() };
            r.overall.fps = fps;
            r
        };
        let older = vec![mk("3", 50.0, "a"), mk("2", 70.0, "a"), mk("1", 90.0, "b")];
        let run = mk("4", 60.0, "a");
        assert_eq!(pick_comparison(&older, &run, 0).map(|r| r.id.as_str()), Some("3"));
        assert_eq!(pick_comparison(&older, &run, 1).map(|r| r.id.as_str()), Some("2"));
        assert_eq!(pick_comparison(&older, &run, 2), None);
        let same = vec![mk("4", 60.0, "a")];
        assert_eq!(pick_comparison(&same, &run, 0), None);
    }

    #[test]
    fn the_snapshot_shows_the_last_second_and_recent_hitches() {
        let mut rec = recorder();
        rec.zone_begins(0, "highway_cars_noon");
        flying(&mut rec, 0);
        for i in 0..100 {
            let ms = if i == 50 { 90.0 } else { 10.0 };
            rec.present(ms, 2, 4.0, None, Counters::now(i, 0, 0), true, None);
        }
        let snap = rec.snapshot();
        assert_eq!(snap.phase, BenchPhase::Flying);
        assert_eq!(snap.scene_name.as_str(), "Autoroute sous la pluie");
        assert_eq!((snap.scene, snap.scenes), (0, 7));
        assert!(snap.fps_real > 50.0 && snap.fps_real < 120.0, "{}", snap.fps_real);
        assert!(snap.fps_shown.is_some_and(|s| (s - 2.0 * snap.fps_real).abs() < 1.0));
        assert_eq!(snap.recent_len, 100);
        assert_eq!(snap.recent_hitch_len, 1);
        assert_eq!(snap.recent_hitches[0], (50, 90.0));
    }

    #[test]
    fn the_lead_of_a_zone_is_shown_as_settling_and_not_recorded() {
        let mut rec = recorder();
        rec.zone_begins(0, "highway_cars_noon");
        flying(&mut rec, 0);
        rec.present(16.7, 1, 4.0, None, Counters::now(0, 0, 0), true, None);
        rec.present(16.7, 1, 4.0, None, Counters::now(1, 0, 0), true, None);
        let kept = rec.zone.as_ref().unwrap().details.len();
        assert!(kept > 0);
        rec.update_phase(Progress { settling: true, seconds_in: -1.0, ..rec.progress });
        assert_eq!(rec.phase, BenchPhase::Settling);
        rec.present(300.0, 1, 4.0, None, Counters::now(2, 0, 0), true, None);
        assert_eq!(rec.zone.as_ref().unwrap().details.len(), kept);
    }

    #[test]
    fn nothing_behind_the_loading_screen_is_counted_or_shown() {
        let mut rec = recorder();
        rec.update_phase(Progress { phase: FlightPhase::Loading, load: 0.4, ..rec.progress });
        for i in 0..30 {
            // Generated frames and hitches of the load: none of them is the engine's at play.
            rec.present(400.0, 2, 4.0, None, Counters::now(i, i, 0), true, None);
        }
        let snap = rec.snapshot();
        assert_eq!((snap.phase, snap.load, snap.recent_len, snap.fps_real), (BenchPhase::Loading, 0.4, 0, 0.0));
        assert!(!rec.fg_seen);
        rec.zone_begins(0, "highway_cars_noon");
        flying(&mut rec, 0);
        for i in 0..60 {
            rec.present(20.0, 1, 4.0, None, Counters::now(30 + i, 29, 0), true, None);
        }
        rec.zone_ends(0, None);
        let scene = &rec.scenes[0].0;
        assert_eq!((scene.stats.frames, scene.hitches.len(), scene.stats.worst_ms), (60, 0, 20.0));
        assert_eq!(scene.pipelines_missing, 0, "what the load dropped is not the scene's");
    }

    #[test]
    fn a_scene_keeps_its_load_and_the_run_says_which_were_rushed() {
        let mut rec = recorder();
        for (zone, calm) in [(0, true), (1, false)] {
            rec.loads.insert(zone, LoadReport { seconds: 6.0, calm, ..LoadReport::default() });
            rec.zone_begins(zone, "z");
            flying(&mut rec, zone);
            for i in 0..60 {
                rec.present(20.0, 1, 4.0, None, Counters::now(i, 0, 0), true, None);
            }
            rec.zone_ends(zone, None);
        }
        rec.fg_held = true;
        let ((run, _), _) = finish(rec, BTreeMap::new());
        assert_eq!(run.scenes.iter().map(|s| s.load.unwrap().calm).collect::<Vec<_>>(), [true, false]);
        let note = |part: &str| run.notes.iter().any(|n| n.contains(part));
        assert!(note("départ de 1 scène(s)") && note("Génération d'images coupée"), "{:?}", run.notes);
    }

    #[test]
    fn only_the_run_that_confirms_frame_generation_keeps_it() {
        assert!(holds_generation(None));
        let mut t = Tuning::first(60).unwrap();
        assert!(holds_generation(Some(&t)));
        let change = |to: &str| Change { key: tune::FG_KEY.into(), to: to.into(), ..Change::default() };
        t.applied.push(change("off"));
        assert!(holds_generation(Some(&t)));
        t.applied.push(change("2x"));
        assert!(!holds_generation(Some(&t)));

        let mut live = LiveSettings::default();
        live.settings.insert(tune::FG_KEY.into(), "2x".into());
        let mut preset = Preset { frame_gen: "2×".into(), ..Preset::default() };
        without_generation(&mut live, &mut preset);
        assert_eq!((live.settings[tune::FG_KEY].as_str(), preset.frame_gen.as_str()), ("off", "Désactivé"));
    }

    #[test]
    fn a_zone_that_starts_over_drops_what_was_read_the_first_time() {
        let route = parse_route(routes()[0].1).unwrap();
        let mut rec = Recorder::new(route, routes()[0].1, Preset::default(), 0, None);
        let fly = |rec: &mut Recorder, ms: f32, focused: bool| {
            rec.zone_begins(0, "highway_cars_noon");
            flying(rec, 0);
            for i in 0..60 {
                rec.present(ms, 1, 4.0, None, Counters::now(i, 0, 0), focused, None);
            }
        };
        fly(&mut rec, 100.0, false);
        assert!(rec.unfocused > 0);
        fly(&mut rec, 10.0, true);
        rec.zone_ends(0, None);
        assert_eq!((rec.scenes.len(), rec.unfocused), (1, 0));
        assert!(rec.scenes[0].1.iter().all(|d| d.ms < 50.0), "the first pass is gone");
    }

    #[test]
    fn reasons_read_in_french() {
        assert_eq!(french_reason("Benchmark arrêté"), "Benchmark arrêté");
        assert!(french_reason("camera failed to take over: thread_id=1").starts_with("La caméra"));
        assert!(french_reason("panic during bench_route tick").starts_with("Erreur interne"));
        assert!(french_reason("something else").starts_with("Benchmark interrompu : something else"));
    }

    #[test]
    fn the_hardware_line_has_a_cpu_a_windows_and_ram() {
        let h = hardware();
        assert!(!h.cpu.is_empty());
        assert!(h.windows.starts_with("Windows"));
        assert!(h.ram_mib > 0);
    }

    #[test]
    fn bench_start_is_not_a_bench_mode_variable() {
        let vars = |k: &str| [(k.to_owned(), String::from("1"))];
        assert!(!super::super::ingame::bench_mode(vars("LARP_BENCH_START")));
        assert!(!super::super::ingame::bench_mode(vars("LARP_BENCH_ROUTE")));
        assert!(super::super::ingame::bench_mode(vars("LARP_BENCH_SCENE")));
        assert!(super::super::ingame::bench_mode(vars("LARP_INPUT_SCRIPT")));
        assert!(auto_start_wanted() == std::env::var("LARP_BENCH_START").is_ok_and(|v| v.trim() == "1"));
    }

    #[test]
    fn without_a_driver_start_says_so_in_french() {
        if DRIVER.get().is_none() {
            assert_eq!(start(0, 0, false, 60, Preset::default()), Err("Le benchmark n'est pas disponible dans ce build"));
        }
        assert!(compare(&RunSummary::default(), 2).is_none());
    }

    #[test]
    fn a_sample_reads_without_a_host() {
        let s = Sample::read();
        assert!(s.ram_mib > 0, "the process has private memory: {s:?}");
        assert!(!s.is_empty());
        assert!(Sample::default().is_empty());
    }

    /// A saved run in a fresh temp store; returns the store and the run.
    fn saved_run(tag: &str) -> (PathBuf, Store, Run) {
        let dir = std::env::temp_dir().join(format!("larp-gpu-bench-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        let mut run = Run { id: "20261227-154500".into(), ..Default::default() };
        run.hardware.gpu = "Carte de test".into();
        run.finish();
        store.save(&run, "id,dt\n1,16.7\n", "rapport de test").unwrap();
        (dir, store, run)
    }

    #[test]
    fn a_run_in_flight_reads_requested_whatever_its_markers_say() {
        let (dir, store, run) = saved_run("send-flight");
        let folder = store.folder(&run.id);
        std::fs::write(folder.join(run::SEND_FAILED_MARKER), b"ancien").unwrap();
        let mut summary = summarize(&run, &store);
        assert_eq!(summary.sent, SendState::Failed);
        *lock(&SENDING) = Some(folder.to_string_lossy().into_owned());
        *lock(&MARKERS_READ) = None;
        refresh_markers(std::slice::from_mut(&mut summary));
        assert_eq!(summary.sent, SendState::Requested);
        *lock(&SENDING) = None;
        *lock(&MARKERS_READ) = None;
        refresh_markers(std::slice::from_mut(&mut summary));
        assert_eq!(summary.sent, SendState::Failed);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
