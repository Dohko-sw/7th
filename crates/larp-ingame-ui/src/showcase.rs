use larp_ui::hits::{HitMap, Part};
use larp_ui::primitives::{FramePacket, OutputSpec, PacketError};
use larp_ui::text::TextSystem;

use crate::achievements::{AchievementNotice, AchievementSettingsView, AchievementsSnapshot};
use crate::bundle::BundleNotice;
use crate::host::{
    BindGroup, BindingRow, DisplayInfo, HostError, MAX_BENCH_ROUTES, MAX_BINDING_ROWS, OverlayHost,
    ScreenshotNotice, Sensitivity, ToastKind,
};
use crate::prewarm::{PrewarmLook, PrewarmReport};
use larp_bench::ui::{
    ChangeView, ProposalView,
    BenchPhase, BenchSnapshot, Bound, Cause, Health, Mark, MarkKind, Memory,
    Phases, RunSummary, SceneSummary, SendState, TRACE_POINTS, Text,
};
use crate::input::{InputEvent, InputKind, Key, PadButton, PadFamily, WHEEL_DOWN_VK, WHEEL_UP_VK};
use crate::line::Line;
use crate::settings::{SettingId, Settings, Tab, When, value};
use crate::shell::{OverlayShell, node};
use crate::telemetry::{FgHealth, FrameSample, PerfStatus};
use crate::truth::PipelineBase;
use larp_settings_core::pipeline::{GpuVendor, NvidiaArch, PipelineIntent, SystemCaps};

pub const NAMES: [&str; 15] = [
    "01_hint_toast_4k.png",
    "02_hud_compact_4k.png",
    "03_hud_expanded_4k.png",
    "04_quicksheet_conflict_4k.png",
    "05_quicksheet_fixed_restart_4k.png",
    "06_bindings_4k.png",
    "07_bindings_capture_4k.png",
    "08_benchmark_live_4k.png",
    "09_benchmark_results_4k.png",
    "10_benchmark_results_details_4k.png",
    "11_boot_compiling_4k.png",
    "12_boot_loading_cache_4k.png",
    "13_benchmark_results_send_4k.png",
    "14_benchmark_proposal_4k.png",
    "15_benchmark_loading_4k.png",
];

#[derive(Clone, Debug, Default)]
pub struct RecordingHost {
    pub applied: Vec<(SettingId, u16, When)>,
    pub persisted: Vec<(SettingId, u16)>,
    pub undone: Vec<Vec<(SettingId, u16)>>,
    pub toasts: Vec<ToastKind>,
    pub force_restart: Option<SettingId>,
    pub fail_apply: Option<SettingId>,
    pub fail_persist: Option<SettingId>,
    pub timing: Vec<(SettingId, When)>,
    pub holds: Vec<(SettingId, u16)>,
    pub held: Option<Settings>,
    pub fixed: Vec<SettingId>,
    pub clamped: Vec<SettingId>,
    pub held_back: Vec<(SettingId, &'static str)>,
    pub running_bvh: Option<&'static str>,
    pub bundles: usize,
    pub refuse_bundle: bool,
    pub bundle_done: Option<BundleNotice>,
    pub shot_done: Option<ScreenshotNotice>,
    pub exits: usize,
    pub achievements: Option<AchievementsSnapshot>,
    pub ach_toasts: Vec<AchievementNotice>,
    pub ach_settings_saved: Vec<AchievementSettingsView>,
    pub ach_test_toasts: usize,
    pub caps: Option<SystemCaps>,
    pub intent: Option<PipelineIntent>,
    pub no_pipeline: bool,
    pub saved: [Option<&'static str>; crate::host::SAVED_PRESET_SLOTS],
    /// The bindings table the host lists; empty means the feature is unsupported.
    pub bindings: Vec<BindingRow>,
    pub rebinds: Vec<(u16, u8, u8)>,
    pub clears: Vec<(u16, u8)>,
    pub resets: usize,
    /// Every `set_capture` call, in order.
    pub captures: Vec<bool>,
    /// What `rebind` reports as displaced.
    pub displaced: Option<&'static str>,
    pub refuse_bindings: bool,
    /// The mouse sensitivities (look, aim); `None` means the host has none.
    pub sens: [Option<f32>; 2],
    pub sens_set: Vec<(Sensitivity, f32)>,
    pub refuse_sensitivity: bool,
    /// The benchmark: the routes offered, what the engine reports, and the runs kept.
    pub bench_routes: Vec<(&'static str, &'static str)>,
    pub bench_snapshot: Option<BenchSnapshot>,
    pub bench_last: Option<Box<RunSummary>>,
    pub bench_history: Vec<Box<RunSummary>>,
    pub bench_applies: usize,
    /// The proposal is saved but asks for a restart.
    pub bench_apply_restarts: bool,
    pub bench_stops: usize,
    pub refuse_bench: bool,
    /// Send requests the shell made, and whether the host refuses them.
    pub bench_sends: usize,
    pub refuse_send: bool,
}

impl RecordingHost {
    pub fn calls(&self) -> usize {
        self.applied.len() + self.persisted.len() + self.undone.len() + self.toasts.len()
    }
}

impl OverlayHost for RecordingHost {
    fn apply_live_setting(
        &mut self,
        id: SettingId,
        value: u16,
        when: When,
    ) -> Result<When, HostError> {
        if self.fail_apply == Some(id) {
            return Err(HostError::Rejected);
        }
        let effective = if self.force_restart == Some(id) {
            When::Start
        } else {
            when
        };
        self.applied.push((id, value, effective));
        Ok(effective)
    }

    fn persist_setting(&mut self, id: SettingId, value: u16) -> Result<(), HostError> {
        if self.fail_persist == Some(id) {
            return Err(HostError::Io);
        }
        self.persisted.push((id, value));
        Ok(())
    }

    fn undo_last(&mut self, restored: &[(SettingId, u16)]) {
        self.undone.push(restored.to_vec());
    }

    fn current_display_info(&self) -> DisplayInfo {
        display_4k()
    }

    fn trigger_toast(&mut self, kind: ToastKind) {
        self.toasts.push(kind);
    }

    fn held_reason(&self, id: SettingId) -> Option<&'static str> {
        self.held_back.iter().find(|(held, _)| *held == id).map(|(_, why)| *why)
    }

    fn running_bvh_tier(&self) -> Option<&'static str> {
        self.running_bvh
    }

    fn timing(&self, id: SettingId) -> When {
        self.timing
            .iter()
            .find(|(t, _)| *t == id)
            .map_or(id.spec().when, |(_, w)| *w)
    }

    fn current(&self, id: SettingId) -> Option<u16> {
        self.holds.iter().find(|(h, _)| *h == id).map(|(_, v)| *v)
    }

    fn snapshot(&self) -> Option<Settings> {
        self.held
    }

    fn saved_preset_names(&self) -> [Option<Line<32>>; crate::host::SAVED_PRESET_SLOTS] {
        self.saved.map(|name| name.map(|name| Line::format(format_args!("{name}"))))
    }

    fn pipeline_base(&self) -> Option<PipelineBase> {
        (!self.no_pipeline).then(|| PipelineBase {
            intent: self.intent.clone().unwrap_or_default(),
            caps: self.caps.unwrap_or_else(rtx_50_caps),
        })
    }

    fn poll_achievement_toast(&mut self) -> Option<AchievementNotice> {
        if self.ach_toasts.is_empty() {
            None
        } else {
            Some(self.ach_toasts.remove(0))
        }
    }

    fn achievements_snapshot(&self) -> Option<AchievementsSnapshot> {
        self.achievements
    }

    fn set_achievement_settings(&mut self, settings: AchievementSettingsView) -> Result<(), HostError> {
        self.ach_settings_saved.push(settings);
        if let Some(snap) = self.achievements.as_mut() {
            snap.settings = settings;
        }
        Ok(())
    }

    fn trigger_test_achievement_toast(&mut self) -> Result<(), HostError> {
        self.ach_test_toasts += 1;
        let pos = self
            .achievements
            .map_or(Default::default(), |s| s.settings.position);
        self.ach_toasts.push(AchievementNotice {
            id: 14,
            title: crate::line::Line::format(format_args!("Daredevil Circuit")),
            subtitle: crate::line::Line::format(format_args!("Test Preview · 40G")),
            gamerscore: 40,
            tier: crate::achievements::AchievementTier::Silver,
            secret: false,
            progress_only: false,
            position: pos,
        });
        Ok(())
    }

    fn fixed(&self, id: SettingId) -> bool {
        self.fixed.contains(&id)
    }

    fn clamped(&self, id: SettingId) -> bool {
        self.clamped.contains(&id)
    }

    fn poll_screenshot_toast(&mut self) -> Option<ScreenshotNotice> {
        self.shot_done.take()
    }

    fn exit_game(&mut self) -> bool {
        self.exits += 1;
        true
    }

    fn request_bug_bundle(&mut self) -> Result<(), HostError> {
        self.bundles += 1;
        if self.refuse_bundle {
            return Err(HostError::Rejected);
        }
        Ok(())
    }

    fn poll_bundle_toast(&mut self) -> Option<BundleNotice> {
        self.bundle_done.take()
    }

    fn binding_rows(&self, out: &mut [Option<BindingRow>; MAX_BINDING_ROWS]) -> usize {
        let n = self.bindings.len().min(MAX_BINDING_ROWS);
        for (slot, row) in out.iter_mut().zip(self.bindings.iter()) {
            *slot = Some(*row);
        }
        n
    }

    fn rebind(&mut self, index: u16, slot: u8, vk: u8) -> Result<Line<120>, HostError> {
        if self.refuse_bindings {
            return Err(HostError::Rejected);
        }
        self.rebinds.push((index, slot, vk));
        let mut label = Line::new();
        self.key_label(vk, &mut label);
        if let Some(row) = self.bindings.iter_mut().find(|r| r.index == index) {
            row.keys[usize::from(slot.min(1))] = label;
        }
        Ok(self
            .displaced
            .map_or_else(Line::new, |who| Line::format(format_args!("{who}"))))
    }

    fn clear_binding(&mut self, index: u16, slot: u8) -> Result<(), HostError> {
        if self.refuse_bindings {
            return Err(HostError::Rejected);
        }
        self.clears.push((index, slot));
        if let Some(row) = self.bindings.iter_mut().find(|r| r.index == index) {
            row.keys[usize::from(slot.min(1))] = Line::format(format_args!("—"));
        }
        Ok(())
    }

    fn reset_bindings(&mut self) -> Result<(), HostError> {
        if self.refuse_bindings {
            return Err(HostError::Rejected);
        }
        self.resets += 1;
        if !self.bindings.is_empty() {
            self.bindings = sample_bindings();
        }
        Ok(())
    }

    fn key_label(&self, vk: u8, out: &mut Line<16>) {
        *out = Line::format(format_args!("{}", key_name(vk)));
    }

    fn set_capture(&mut self, on: bool) {
        self.captures.push(on);
    }

    fn sensitivity(&self, which: Sensitivity) -> Option<f32> {
        self.sens[which.index()]
    }

    fn set_sensitivity(&mut self, which: Sensitivity, value: f32) -> Result<(), HostError> {
        if self.refuse_sensitivity {
            return Err(HostError::Rejected);
        }
        self.sens_set.push((which, value));
        self.sens[which.index()] = Some(value);
        Ok(())
    }

    fn bench_routes(&self, out: &mut [Option<Line<32>>; MAX_BENCH_ROUTES]) -> usize {
        let n = self.bench_routes.len().min(MAX_BENCH_ROUTES);
        for (slot, (name, _)) in out.iter_mut().zip(self.bench_routes.iter()) {
            *slot = Some(Line::format(format_args!("{name}")));
        }
        n
    }

    fn bench_route_text(&self, index: u8) -> Option<&'static str> {
        self.bench_routes.get(usize::from(index)).map(|(_, text)| *text)
    }

    fn bench_apply_proposal(&mut self, _live_graph: bool) -> Result<bool, HostError> {
        self.bench_applies += 1;
        if self.bench_apply_restarts {
            return Ok(false);
        }
        self.bench_snapshot = Some(BenchSnapshot {
            phase: BenchPhase::Waiting,
            ..BenchSnapshot::default()
        });
        Ok(true)
    }

    fn bench_stop(&mut self) {
        self.bench_stops += 1;
        self.bench_snapshot = None;
    }

    fn bench_snapshot(&self) -> Option<BenchSnapshot> {
        self.bench_snapshot
    }

    fn bench_last(&self) -> Option<Box<RunSummary>> {
        self.bench_last.clone()
    }

    fn bench_can_send(&self) -> bool {
        true
    }

    fn bench_request_send(&mut self) -> Result<(), HostError> {
        if self.refuse_send || self.bench_last.is_none() {
            return Err(HostError::Unavailable);
        }
        self.bench_sends += 1;
        Ok(())
    }

    fn bench_compare(&self, run: &RunSummary, compare: u8) -> Option<Box<RunSummary>> {
        if compare == crate::bench::COMPARE_NONE {
            return None;
        }
        self.bench_history
            .iter()
            .filter(|other| other.id != run.id)
            .max_by(|a, b| {
                if compare == crate::bench::COMPARE_BEST {
                    a.fps.total_cmp(&b.fps)
                } else {
                    a.id.as_str().cmp(b.id.as_str())
                }
            })
            .cloned()
    }
}

/// The route the showcase offers: six zones of the engine's shape, 116 s in all.
pub const SAMPLE_ROUTE: &str = "route
start 2
settle 4
zone Vinewood 16
zone Autoroute 18
zone Centre-ville 20
zone Port 12
zone Plage 16
zone Desert 8
";

pub fn sample_routes() -> Vec<(&'static str, &'static str)> {
    vec![("Leonida 7th", SAMPLE_ROUTE)]
}

/// A frame-time trace: a base of `ms`, a gentle swell, and the hitches at `spikes` (bucket, ms).
fn sample_trace(ms: f32, swell: f32, spikes: &[(usize, f32)]) -> [f32; TRACE_POINTS] {
    let mut out = [0.0; TRACE_POINTS];
    for (i, v) in out.iter_mut().enumerate() {
        let k = i as f32 / TRACE_POINTS as f32;
        let wave = (k * 6.283 * 1.5).sin() * swell + (k * 6.283 * 7.0).sin() * swell * 0.3;
        *v = ms + wave;
    }
    for &(at, spike) in spikes {
        out[at.min(TRACE_POINTS - 1)] = spike;
    }
    out
}

/// Where a frame of `ms` went: the CPU side split three ways, the GPU busy a
/// little under it (GPU-bound scenes get the other way round), in ms.
fn sample_phases(ms: f32, gpu_bound: bool) -> Phases {
    let (cpu, gpu) = if gpu_bound { (ms * 0.62, ms * 0.94) } else { (ms * 0.93, ms * 0.71) };
    Phases {
        cpu_ms: cpu,
        game_ms: cpu * 0.55,
        submit_ms: cpu * 0.22,
        present_wait_ms: cpu * 0.23,
        gpu_ms: gpu,
        pso_ms: if gpu_bound { 0.0 } else { ms * 0.04 },
        stream_ms: ms * 0.02,
        bound: if gpu_bound { Bound::Gpu } else { Bound::Cpu },
    }
}

/// The memory of a scene or a run: VRAM growing by `grow` MiB over it, RAM a little, in MiB.
fn sample_memory(vram_start: u32, grow: u32) -> Memory {
    Memory {
        vram_start,
        vram_end: vram_start + grow,
        vram_peak: vram_start + grow + 310,
        vram_budget: 15_974,
        ram_start: 10_445,
        ram_end: 10_445 + grow / 3,
        ram_peak: 10_445 + grow / 3 + 102,
    }
}

fn sample_scene(name: &str, ms: f32, swell: f32, spikes: &[(usize, f32, Cause)], micro: &[usize]) -> SceneSummary {
    let fps = 1000.0 / ms;
    let spike_ms: Vec<(usize, f32)> = spikes.iter().map(|&(at, v, _)| (at, v)).collect();
    let mut marks = [Mark::default(); larp_bench::ui::MAX_MARKS];
    let mut mark_len = 0u8;
    for &(at, v, cause) in spikes {
        marks[usize::from(mark_len)] = Mark { at_bucket: at as u16, ms: v, kind: MarkKind::Hitch, cause, pos: [0.0; 3] };
        mark_len += 1;
    }
    for &at in micro {
        if usize::from(mark_len) < marks.len() {
            marks[usize::from(mark_len)] = Mark { at_bucket: at as u16, ms: ms * 1.6, kind: MarkKind::Microstutter, cause: Cause::Unknown, pos: [0.0; 3] };
            mark_len += 1;
        }
    }
    SceneSummary {
        name: Text::from_str(name),
        fps,
        low_1: fps * 0.68,
        fps_shown: Some(fps * 1.9),
        p50_ms: ms,
        p95_ms: ms * 1.35,
        p99_ms: ms * 1.8,
        worst_ms: spikes.iter().map(|s| s.1).fold(ms * 2.0, f32::max),
        frames: (16.0 * fps) as u32,
        seconds: 16.0,
        hitches: spikes.len() as u16,
        micro: micro.len() as u16,
        trace: sample_trace(ms, swell, &spike_ms),
        marks,
        mark_len,
        phases: sample_phases(ms, name != "Centre-ville"),
        memory: sample_memory(9_421 + (name.len() as u32 % 5) * 120, 410),
        pipelines_missing: spikes.iter().filter(|s| s.2 == Cause::Shaders).count() as u16 * 2,
        draws: 6_800 + name.len() as u32 * 310,
    }
}

/// A finished run with six scenes; `good` makes the clean one, else the one with hitches.
pub fn sample_run(id: &str, good: bool) -> Box<RunSummary> {
    let (base, swell) = if good { (15.9, 1.4) } else { (18.4, 2.6) };
    let hitches: &[(usize, f32, Cause)] = if good { &[] } else { &[(62, 110.0, Cause::Gpu), (171, 74.0, Cause::Shaders)] };
    let micro: &[usize] = if good { &[] } else { &[40, 95, 130, 200] };
    let scenes = [
        sample_scene("Vinewood", base, swell, &[], &[]),
        sample_scene("Autoroute", base * 0.92, swell, hitches, micro),
        sample_scene("Centre-ville", base * 1.12, swell * 1.3, if good { &[] } else { &[(120, 58.0, Cause::Cpu)] }, &[]),
        sample_scene("Port", base * 0.97, swell, &[], if good { &[] } else { &[30, 180] }),
        sample_scene("Plage", base * 0.9, swell * 0.8, &[], &[]),
        sample_scene("Desert", base * 0.86, swell * 0.7, &[], &[]),
    ];
    let mut run = RunSummary::default();
    run.id = Text::from_str(id);
    run.health = if good { Health::Good } else { Health::Fair };
    run.headline = Text::from_str(if good { "Fluide : 63 FPS réels, aucun accroc." } else { "Jouable : 54 FPS réels, 3 accrocs sur l'autoroute et en ville." });
    run.advice = Text::from_str(if good { "Rien à changer, la génération d'images double la cadence sans à-coups." } else { "Baissez la qualité des ombres ou passez l'upscaler en Équilibré pour tenir 60." });
    run.playback = Text::from_str(if good { "" } else { "Micro-saccades : 6 images en retard de plus de 1,6 fois la médiane, surtout sur l'autoroute." });
    run.fps = 1000.0 / base;
    run.fps_shown = Some(1000.0 / base * 1.9);
    run.low_1 = run.fps * 0.66;
    run.low_01 = run.fps * 0.48;
    run.hitches = scenes.iter().map(|s| s.hitches).sum();
    run.micro = scenes.iter().map(|s| s.micro).sum();
    run.frames = scenes.iter().map(|s| s.frames).sum();
    run.seconds = 116.0;
    run.engine = Text::from_str("7th 1.0");
    run.preset = Text::from_str("Élevé, DLSS Qualité, FG 2x");
    run.pc = Text::from_str("RTX 5080 16 Go · Ryzen 7 9800X3D · 32 Go · pilote 595.84");
    run.scene_len = scenes.len() as u8;
    run.scenes[..scenes.len()].copy_from_slice(&scenes);
    run.trace = sample_trace(base, swell, if good { &[] } else { &[(62, 110.0), (171, 74.0)] });
    run.phases = sample_phases(base, true);
    run.memory = sample_memory(9_421, 614);
    run.pipelines_missing = scenes.iter().map(|s| s.pipelines_missing).sum();
    run.folder = Text::format(format_args!("C:\\Users\\joueur\\Documents\\7th\\benchmarks\\{id}"));
    run.sent = SendState::NotSent;
    Box::new(run)
}

/// A run toward 60 FPS and what it proposes, the `iteration`th of its session.
pub fn sample_proposal_run(id: &str, iteration: u8) -> Box<RunSummary> {
    let mut run = sample_run(id, false);
    let mut p = ProposalView {
        target_fps: 60,
        quality: 81,
        performance: 100,
        fluidity: 84,
        measured_fps: 54.0,
        predicted_fps: 63.0,
        verdict: Text::from_str("réglages proposés"),
        text: Text::from_str(
            "La carte graphique limite (17,9 ms par image contre 14,2 ms pour le processeur) : 54 FPS. Attendez-vous à environ 63 FPS ; le benchmark suivant confirme (essai 2 sur 6).",
        ),
        change_len: 3,
        change_count: 3,
        iteration,
        may_continue: iteration < larp_bench::tune::MAX_ITERATIONS,
        ..ProposalView::default()
    };
    for (slot, (label, from, to, reason)) in p.changes.iter_mut().zip([
        ("Qualité d'upscaling", "Qualité", "Équilibré", "moins de pixels à calculer pour la carte graphique"),
        ("Qualité des volumétriques", "Ultra", "Élevé", "brouillard et rayons lumineux moins détaillés"),
        ("Limite d'images par seconde", "Illimité", "60 FPS", "une limite à la cible régularise le rythme"),
    ]) {
        *slot = ChangeView {
            label: Text::from_str(label),
            from: Text::from_str(from),
            to: Text::from_str(to),
            reason: Text::from_str(reason),
        };
    }
    run.proposal = Some(p);
    run
}

/// The live state in the middle of a run: scene 2 of 6 with 14 s left, a hitch and two microstutters in view.
pub fn sample_snapshot(phase: BenchPhase) -> BenchSnapshot {
    let mut s = BenchSnapshot {
        phase,
        scene: 1,
        scenes: 6,
        scene_name: Text::from_str("Autoroute"),
        seconds_in: 4.0,
        seconds_total: 18.0,
        load: 0.62,
        fps_real: 88.0,
        fps_shown: Some(167.0),
        phases: sample_phases(11.4, true),
        vram_used_mib: 10_035,
        vram_budget_mib: 15_974,
        ram_mib: 11_162,
        pipelines_missing: 2,
        draws: 9_150,
        ..BenchSnapshot::default()
    };
    s.recent = sample_trace(11.4, 1.1, &[(150, 48.0)]);
    s.recent_len = TRACE_POINTS as u16;
    s.recent_hitches[0] = (150, 48.0);
    s.recent_hitch_len = 1;
    s.recent_micro[0] = 60;
    s.recent_micro[1] = 205;
    s.recent_micro_len = 2;
    s
}

pub fn sample_history() -> Vec<Box<RunSummary>> {
    vec![
        sample_run("20261227-101200", true),
        sample_run("20261226-214500", false),
        sample_run("20261224-183000", true),
    ]
}

/// French display names for the keys the showcase and tests use.
pub fn key_name(vk: u8) -> &'static str {
    match vk {
        0x01 => "Souris 1",
        0x02 => "Souris 2",
        0x04 => "Souris 3",
        0x05 => "Souris 4",
        0x06 => "Souris 5",
        WHEEL_UP_VK => "Molette haut",
        WHEEL_DOWN_VK => "Molette bas",
        0x08 => "Retour arr.",
        0x09 => "Tab",
        0x0D => "Entrée",
        0x10 | 0xA0 => "Maj gauche",
        0xA1 => "Maj droite",
        0x11 | 0xA2 => "Ctrl gauche",
        0xA3 => "Ctrl droite",
        0x12 | 0xA4 => "Alt gauche",
        0xA5 => "Alt droite",
        0x1B => "Échap",
        0x20 => "Espace",
        0x41 => "A",
        0x44 => "D",
        0x45 => "E",
        0x46 => "F",
        0x4D => "M",
        0x51 => "Q",
        0x52 => "R",
        0x53 => "S",
        0x5A => "Z",
        0x70 => "F1",
        0x74 => "F5",
        0x78 => "F9",
        _ => "?",
    }
}

fn binding(
    index: u16,
    group: BindGroup,
    label: &str,
    about: &str,
    keys: [&str; 2],
    single: bool,
) -> BindingRow {
    BindingRow {
        index,
        group,
        label: Line::format(format_args!("{label}")),
        about: Line::format(format_args!("{about}")),
        keys: [
            Line::format(format_args!("{}", keys[0])),
            Line::format(format_args!("{}", keys[1])),
        ],
        single,
    }
}

/// The table the showcase's bindings screen lists: an AZERTY layout over the four groups.
pub fn sample_bindings() -> Vec<BindingRow> {
    use BindGroup::*;
    vec![
        binding(
            0,
            OnFoot,
            "Avancer",
            "Déplace le personnage vers l'avant.",
            ["Z", "—"],
            false,
        ),
        binding(
            1,
            OnFoot,
            "Reculer",
            "Déplace le personnage vers l'arrière.",
            ["S", "—"],
            false,
        ),
        binding(
            2,
            OnFoot,
            "Gauche",
            "Pas de côté vers la gauche.",
            ["Q", "—"],
            false,
        ),
        binding(
            3,
            OnFoot,
            "Droite",
            "Pas de côté vers la droite.",
            ["D", "—"],
            false,
        ),
        binding(
            4,
            OnFoot,
            "Sauter",
            "Saute ; maintenu près d'un rebord, grimpe.",
            ["Espace", "Souris 4"],
            false,
        ),
        binding(
            5,
            OnFoot,
            "Sprint",
            "Court tant que la touche est maintenue.",
            ["Maj gauche", "—"],
            false,
        ),
        binding(
            6,
            OnFoot,
            "Viser",
            "Vise avec l'arme équipée.",
            ["Souris 2", "—"],
            false,
        ),
        binding(
            7,
            OnFoot,
            "Tirer",
            "Tire avec l'arme équipée.",
            ["Souris 1", "—"],
            false,
        ),
        binding(
            8,
            Driving,
            "Accélérer",
            "Accélère le véhicule.",
            ["Z", "—"],
            false,
        ),
        binding(
            9,
            Driving,
            "Freiner",
            "Freine, puis recule.",
            ["S", "—"],
            false,
        ),
        binding(10, Driving, "Klaxon", "Klaxonne.", ["Souris 3", "—"], false),
        binding(
            11,
            Driving,
            "Frein à main",
            "Dérape avec le frein à main.",
            ["Espace", "—"],
            false,
        ),
        binding(
            12,
            Flight,
            "Monter",
            "Prend de l'altitude.",
            ["Espace", "—"],
            false,
        ),
        binding(
            13,
            Flight,
            "Descendre",
            "Perd de l'altitude.",
            ["Ctrl gauche", "—"],
            false,
        ),
        binding(
            14,
            Other,
            "Corps à corps",
            "Frappe au corps à corps.",
            ["F", "—"],
            true,
        ),
        binding(
            15,
            Other,
            "Confirmer",
            "Valide dans les menus.",
            ["Entrée", "—"],
            true,
        ),
        binding(
            16,
            Other,
            "Annuler",
            "Revient en arrière dans les menus.",
            ["Échap", "—"],
            true,
        ),
        binding(
            17,
            Other,
            "Pause",
            "Ouvre le menu pause.",
            ["Échap", "—"],
            true,
        ),
        binding(18, Other, "Carte", "Ouvre la carte.", ["M", "—"], true),
    ]
}

/// An RTX 50 machine with every optional runtime installed.
pub fn rtx_50_caps() -> SystemCaps {
    SystemCaps {
        gpu_vendor: GpuVendor::Nvidia,
        nvidia_arch: NvidiaArch::Blackwell50,
        vram_mib: 32_768,
        hags_enabled: true,
        has_streamline_dll: true,
        has_dlssg_dll: true,
        has_mfg_unlocker_dll: true,
        has_sm86_fg_dll: true,
        has_xess_fg_dll: true,
        has_dlss5_fp8: true,
        has_dlss5_fp16: true,
        hdr_capable: true,
        vrr_capable: true,
        refresh_hz: Some(144),
    }
}

pub fn display_4k() -> DisplayInfo {
    DisplayInfo {
        width: 3840,
        height: 2160,
        refresh_hz: 144,
        vrr: true,
        hdr: true,
        peak_nits: 1000,
    }
}

pub fn perf_status() -> PerfStatus {
    PerfStatus {
        fg: FgHealth::Active,
        fg_factor: 2,
        fg_name: "Skodar",
        upscaler: "DLSS K",
        rt: true,
        hdr: true,
        reflex_cap_fps: 118,
        vram_used_gb: 9.8,
        vram_total_gb: 31.4,
        ram_used_gb: 18.4,
        ..PerfStatus::default()
    }
}

pub fn gameplay_samples() -> [FrameSample; 600] {
    let mut seed = 0x9e37_79b9u32;
    let mut out = std::array::from_fn(|i| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let noise = (seed % 1000) as f32 / 1000.0 - 0.5;
        let frame = 13.1 + noise * 0.6 + (i as f32 * 0.19).sin() * 0.18;
        FrameSample {
            frame_ms: frame,
            gpu_ms: Some(frame * 0.83),
            cpu_ms: frame * 0.55,
        }
    });
    for (i, ms) in [
        (571usize, 21.4f32),
        (572, 15.2),
        (589, 18.6),
        (120, 24.0),
        (330, 19.5),
    ] {
        out[i].frame_ms = ms;
        out[i].gpu_ms = Some(ms * 0.83);
        out[i].cpu_ms = ms * 0.55;
    }
    let tail = &mut out[600 - 60..];
    let mean = tail.iter().map(|s| s.frame_ms as f64).sum::<f64>() / 60.0;
    let shift = (13.1 - mean) as f32;
    for s in tail.iter_mut() {
        s.frame_ms += shift;
    }
    out
}

struct Driver {
    shell: OverlayShell,
    host: RecordingHost,
    t: f64,
}

impl Driver {
    fn new(boot: Settings) -> Self {
        let mut shell = OverlayShell::new(boot, display_4k(), 0.0);
        shell.set_perf_status(perf_status());
        Self {
            shell,
            host: RecordingHost::default(),
            t: 0.0,
        }
    }

    fn feed_until(&mut self, t: f64) {
        let samples = gameplay_samples();
        let start = self.t;
        let n = samples.len();
        for (i, s) in samples.iter().enumerate() {
            let at = start + (t - start) * (i + 1) as f64 / n as f64;
            self.shell.push_frame_sample(*s);
            self.shell.tick(at, &mut self.host);
        }
        self.t = t;
    }

    fn wait(&mut self, dt: f64) {
        let end = self.t + dt;
        while self.t < end {
            self.t = (self.t + 1.0 / 120.0).min(end);
            self.shell.tick(self.t, &mut self.host);
        }
    }

    fn send(&mut self, kind: InputKind) {
        self.shell
            .handle(InputEvent { t: self.t, kind }, &mut self.host);
    }

    fn key(&mut self, key: Key) {
        self.send(InputKind::Key { key, down: true });
        self.wait(0.05);
        self.send(InputKind::Key { key, down: false });
        self.wait(0.05);
    }

    fn pad_down(&mut self, button: PadButton, down: bool) {
        self.send(InputKind::Pad {
            button,
            down,
            family: PadFamily::Xbox,
        });
    }

    fn pad(&mut self, button: PadButton) {
        self.pad_down(button, true);
        self.wait(0.06);
        self.pad_down(button, false);
        self.wait(0.12);
    }

    fn chord(&mut self) {
        self.pad_down(PadButton::Start, true);
        self.wait(0.04);
        self.pad_down(PadButton::Select, true);
        self.wait(0.1);
        self.pad_down(PadButton::Start, false);
        self.pad_down(PadButton::Select, false);
        self.wait(0.02);
    }

    /// Opens the sheet with F10 and walks to the Controls tab's first row, the bindings button.
    fn open_controls(&mut self) {
        self.key(Key::F10);
        self.wait(0.6);
        while self.shell.tab() != Tab::Controls {
            self.key(Key::Tab);
        }
        self.wait(0.3);
    }
}

pub fn fix_button_center(hits: &HitMap) -> Option<(f32, f32)> {
    hits.iter()
        .find(|h| h.node == node::FIX && h.part == Part::Button)
        .map(|h| (h.rect.x + h.rect.w * 0.5, h.rect.y + h.rect.h * 0.5))
}

pub fn states(spec: OutputSpec) -> Result<Vec<(&'static str, OverlayShell)>, PacketError> {
    let mut out = Vec::with_capacity(NAMES.len());

    let mut a = Driver::new(Settings::defaults().with(SettingId::PerfHud, value::HUD_OFF));
    a.wait(1.2);
    out.push((NAMES[0], a.shell.clone()));

    a.feed_until(10.0);
    a.key(Key::F9);
    a.wait(0.9);
    out.push((NAMES[1], a.shell.clone()));

    a.key(Key::F9);
    a.wait(0.9);
    out.push((NAMES[2], a.shell.clone()));

    let boot = Settings::defaults()
        .with(SettingId::RayReconstruction, value::ON)
        .with(SettingId::Upscaler, 1)
        .with(SettingId::PerfHud, value::HUD_COMPACT)
        .with(SettingId::BootHint, value::OFF);
    let mut b = Driver::new(boot);
    b.feed_until(8.0);
    b.chord();
    b.wait(0.3);
    for _ in 0..b.shell.rows().as_slice().iter().position(|&id| id == SettingId::RtQuality).unwrap_or(0) {
        b.pad(PadButton::DpadDown);
    }
    b.pad(PadButton::DpadRight);
    b.wait(1.0);
    out.push((NAMES[3], b.shell.clone()));

    let mut packet = FramePacket::with_capacity();
    let mut text = TextSystem::new();
    let drawn = b.shell.build(&mut packet, &mut text, spec, 1)?;
    let at = fix_button_center(packet.hits()).ok_or(PacketError::ZeroOutput)?;
    let displayed = packet.stamp();
    b.shell.presented(displayed, drawn);
    for down in [true, false] {
        b.send(InputKind::PointerButton {
            x: at.0,
            y: at.1,
            down,
            displayed,
        });
    }
    b.wait(0.3);
    out.push((NAMES[4], b.shell));

    let boot = Settings::defaults()
        .with(SettingId::PerfHud, value::HUD_COMPACT)
        .with(SettingId::BootHint, value::OFF);
    let mut c = Driver::new(boot);
    c.host.bindings = sample_bindings();
    c.host.sens = [Some(1.0), Some(0.85)];
    c.feed_until(6.0);
    c.open_controls();
    c.key(Key::Enter);
    for _ in 0..crate::shell::BIND_SENS_ROWS + 4 {
        c.key(Key::Down);
    }
    c.wait(0.6);
    out.push((NAMES[5], c.shell.clone()));

    c.key(Key::Right);
    c.key(Key::Enter);
    c.wait(0.3);
    out.push((NAMES[6], c.shell));

    // The benchmark: the live strip, the results and their details.
    let boot = Settings::defaults()
        .with(SettingId::PerfHud, value::HUD_OFF)
        .with(SettingId::BootHint, value::OFF);
    let mut d = Driver::new(boot);
    d.host.bench_routes = sample_routes();
    d.host.bench_history = sample_history();
    d.host.bench_last = d.host.bench_history.first().cloned();
    d.feed_until(6.0);
    d.host.bench_snapshot = Some(sample_snapshot(BenchPhase::Flying));
    d.wait(0.4);
    out.push((NAMES[7], d.shell.clone()));

    d.host.bench_last = Some(sample_run("20261227-153000", false));
    d.host.bench_snapshot = Some(sample_snapshot(BenchPhase::Done));
    d.wait(0.4);
    out.push((NAMES[8], d.shell.clone()));

    // The details: the second scene and its second mark.
    d.key(Key::Tab);
    d.key(Key::Down);
    d.key(Key::Right);
    d.wait(0.3);
    out.push((NAMES[9], d.shell.clone()));

    // Back on the summary, Enter on `Envoyer à notre serveur`: shot 13, kept for the end.
    d.key(Key::Tab);
    while d.shell.bench().focused_action().is_none() {
        d.key(Key::Down);
    }
    d.key(Key::Enter);
    d.wait(0.3);
    let send_shot = d.shell.clone();

    // The pipeline screens: compiling with a count, loading the cache with an unknown total.
    let boot = Settings::defaults()
        .with(SettingId::PerfHud, value::HUD_OFF)
        .with(SettingId::BootHint, value::OFF);
    let mut e = Driver::new(boot);
    e.shell.set_prewarm_titles("Compilation des pipelines", "Chargement du cache des pipelines");
    e.shell.set_prewarm(PrewarmReport::active(1_240, 3_210, false, PrewarmLook::Boot), e.t);
    e.wait(1.5);
    out.push((NAMES[10], e.shell.clone()));

    e.shell.set_prewarm(PrewarmReport::active(0, 0, true, PrewarmLook::Boot), e.t);
    e.wait(1.5);
    out.push((NAMES[11], e.shell));

    out.push((NAMES[12], send_shot));

    // A run with a target: the proposed settings beside the scenes, the focus on the button that applies them.
    let boot = Settings::defaults()
        .with(SettingId::PerfHud, value::HUD_OFF)
        .with(SettingId::BootHint, value::OFF);
    let mut f = Driver::new(boot);
    f.host.bench_routes = sample_routes();
    f.feed_until(6.0);
    f.host.bench_snapshot = Some(sample_snapshot(BenchPhase::Flying));
    f.wait(0.2);
    f.host.bench_last = Some(sample_proposal_run("20261227-153000", 1));
    f.host.bench_snapshot = Some(sample_snapshot(BenchPhase::Done));
    f.wait(0.4);
    while f.shell.bench().focused_action() != Some(crate::bench::ResultsAction::Apply) {
        f.key(Key::Down);
    }
    f.wait(0.3);
    out.push((NAMES[13], f.shell));

    // A scene that loads before it is flown.
    let boot = Settings::defaults()
        .with(SettingId::PerfHud, value::HUD_OFF)
        .with(SettingId::BootHint, value::OFF);
    let mut g = Driver::new(boot);
    g.host.bench_routes = sample_routes();
    g.feed_until(6.0);
    g.host.bench_snapshot = Some(sample_snapshot(BenchPhase::Loading));
    g.wait(1.0);
    out.push((NAMES[14], g.shell));
    Ok(out)
}

pub fn frames(
    spec: OutputSpec,
    text: &mut TextSystem,
) -> Result<Vec<(&'static str, FramePacket)>, PacketError> {
    let mut out = Vec::with_capacity(NAMES.len());
    for (i, (name, mut shell)) in states(spec)?.into_iter().enumerate() {
        let mut packet = FramePacket::with_capacity();
        shell.build(&mut packet, text, spec, 10 + i as u64)?;
        out.push((name, packet));
    }
    Ok(out)
}

/// The panel on each category, every row shown (HDR and the achievements on).
pub fn categories(spec: OutputSpec, text: &mut TextSystem) -> Result<Vec<(Tab, FramePacket)>, PacketError> {
    let boot = Settings::defaults()
        .with(SettingId::BootHint, value::OFF)
        .with(SettingId::Hdr, value::ON);
    let mut d = Driver::new(boot);
    let mut achievements = AchievementsSnapshot::default();
    achievements.settings.enabled = true;
    d.host.achievements = Some(achievements);
    d.feed_until(6.0);
    d.key(Key::F10);
    d.wait(0.6);
    let mut out = Vec::new();
    for i in 0..Tab::ALL.len() {
        let mut packet = FramePacket::with_capacity();
        d.shell.build(&mut packet, text, spec, 40 + i as u64)?;
        out.push((d.shell.tab(), packet));
        d.key(Key::Tab);
        d.wait(0.6);
    }
    Ok(out)
}

pub fn closed_frame(spec: OutputSpec, text: &mut TextSystem) -> Result<FramePacket, PacketError> {
    let boot = Settings::defaults()
        .with(SettingId::BootHint, value::OFF)
        .with(SettingId::PerfHud, value::HUD_OFF);
    let mut d = Driver::new(boot);
    d.feed_until(2.0);
    let mut packet = FramePacket::with_capacity();
    d.shell.build(&mut packet, text, spec, 1)?;
    Ok(packet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::ToastKind;
    use crate::shell::{HudMode, SheetState, ToastState};

    const SPEC: OutputSpec = OutputSpec::new(3840, 2160, 1);

    #[test]
    fn the_showcase_is_driven_into_the_promised_states() {
        use crate::shell::Screen;
        let s = states(SPEC).unwrap();
        let names: Vec<_> = s.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, NAMES);
        let live = &s[7].1;
        assert_eq!(live.screen(), Screen::BenchLive);
        assert!(live.bench().running());
        assert!(!live.is_idle());
        let results = &s[8].1;
        assert_eq!(results.screen(), Screen::BenchResults);
        assert_eq!((results.bench().focused_action(), results.bench().details), (None, false));
        assert!(results.bench().shown.is_some() && results.bench().compared.is_some());
        let details = s[9].1.bench();
        assert_eq!((details.scene, details.mark, details.details), (1, 1, true));
        let send = &s[12].1;
        assert_eq!(send.screen(), Screen::BenchResults);
        assert_eq!(send.bench().focused_action(), Some(crate::bench::ResultsAction::Send));
        assert_eq!(send.bench().shown_sent(), SendState::Requested);
        assert!(send.bench().is_last());
        assert!(!send.bench().shown.as_ref().unwrap().folder.is_empty());
        let proposal = &s[13].1;
        assert_eq!(proposal.bench().focused_action(), Some(crate::bench::ResultsAction::Apply));
        assert!(s[10].1.prewarm_visible());
        assert!(s[11].1.prewarm_visible());
        let bindings = &s[5].1;
        assert_eq!(bindings.sheet_state(), SheetState::Open);
        assert_eq!(bindings.screen(), Screen::Bindings);
        assert_eq!(bindings.binding_rows().len(), sample_bindings().len());
        assert_eq!(bindings.binding_focus(), Some(4));
        assert!(!bindings.capturing());
        let capture = &s[6].1;
        assert!(capture.capturing());
        assert_eq!(capture.capture(), Some((4, 1)));
        let (_, hint) = &s[0];
        assert!(hint.hint_visible());
        assert_eq!(hint.hud_mode(), HudMode::Off);
        assert_eq!(s[1].1.hud_mode(), HudMode::Compact);
        assert_eq!(s[2].1.hud_mode(), HudMode::Expanded);
        let stats = s[1].1.telemetry().stats();
        assert_eq!(
            format!("{:.0} FPS · {:.1} ms", stats.fps, stats.frame_ms),
            "76 FPS · 13.1 ms"
        );
        assert!(stats.jitter_ms < 1.0);
        let conflict = &s[3].1;
        assert_eq!(conflict.sheet_state(), SheetState::Open);
        assert_eq!(conflict.truth().count(), 1);
        assert_eq!(conflict.pending_restart().count(), 0);
        assert_eq!(conflict.focused(), Some(SettingId::RtQuality));
        assert_eq!(
            conflict.settings().get(SettingId::RtQuality),
            value::RT_CRISP
        );
        let fixed = &s[4].1;
        assert!(fixed.truth().is_empty());
        assert_eq!(fixed.pending_restart().count(), 0);
        assert!(fixed.undo_available());
        assert_eq!(fixed.toast_state(), ToastState::Visible);
        assert!(fixed.view().flash[SettingId::Upscaler.index()] > 0.2);
    }

    fn overlaps(a: [i32; 4], b: [i32; 4]) -> bool {
        a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
    }

    fn toast_and_hud_pairs(packet: &FramePacket) -> (usize, usize, Vec<String>) {
        use larp_ui::primitives::{SLOT_CORNER, SLOT_TOP};
        let glass = packet.glass();
        let tops: Vec<_> = glass.iter().filter(|g| g.slot == SLOT_TOP).collect();
        let huds: Vec<_> = glass.iter().filter(|g| g.slot == SLOT_CORNER).collect();
        let mut hits = Vec::new();
        for top in &tops {
            for hud in &huds {
                if overlaps(top.rect, hud.rect) {
                    hits.push(format!("{:?} over {:?}", top.rect, hud.rect));
                }
            }
        }
        (tops.len(), huds.len(), hits)
    }

    #[test]
    fn toasts_stack_clear_of_the_hud_in_every_state() {
        use larp_ui::blur::ui_scale;
        use larp_ui::views::Painter;
        let mut text = TextSystem::new();
        for (name, packet) in frames(SPEC, &mut text).unwrap() {
            let (_, _, hits) = toast_and_hud_pairs(&packet);
            assert!(hits.is_empty(), "{name}: {hits:?}");
        }
        let fixed = states(SPEC).unwrap().remove(4).1;
        let mut packet = FramePacket::with_capacity();
        text.set_scale(ui_scale(SPEC.width, SPEC.height));
        let mut sampled = 0;
        for (hud, morph) in [("compact", 0.0f32), ("expanded", 1.0)] {
            for level in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                for toast in [ToastKind::AutoFixed, ToastKind::BootHint] {
                    let mut v = fixed.view();
                    v.hud_vis = 1.0;
                    v.hud_morph = morph;
                    v.notice_kind = ToastKind::AutoFixed;
                    v.notice = if toast == ToastKind::AutoFixed {
                        level
                    } else {
                        0.0
                    };
                    v.hint = if toast == ToastKind::BootHint {
                        level
                    } else {
                        0.0
                    };
                    packet.reset(SPEC, 1);
                    let mut p = Painter::new(&mut packet, &mut text);
                    crate::paint::overlay(&mut p, &v);
                    assert!(p.error().is_none());
                    packet.finish();
                    use larp_ui::primitives::{SLOT_CORNER, SLOT_MIDDLE};
                    let glass = packet.glass();
                    let corner = glass.iter().find(|g| g.slot == SLOT_CORNER).unwrap();
                    let scale = ui_scale(SPEC.width, SPEC.height);
                    let margin = (crate::paint::HUD_MARGIN * scale) as i32;
                    assert_eq!(corner.rect[1], margin);
                    // The panel is opaque, no glass: a quad covers its whole 660 x full-height area.
                    let panel_w = crate::paint::PANEL_W * scale;
                    let panel = packet
                        .quads()
                        .iter()
                        .find(|q| q.rect[2] - q.rect[0] >= panel_w - 1.0 && q.rect[3] - q.rect[1] >= SPEC.height as f32 - 1.0)
                        .expect("the panel's plate");
                    let plate = [panel.rect[0] as i32, panel.rect[1] as i32, panel.rect[2] as i32, panel.rect[3] as i32];
                    assert!(!overlaps(corner.rect, plate), "{:?} over the panel {plate:?}", corner.rect);
                    let _ = SLOT_MIDDLE;
                    let (tops, huds, hits) = toast_and_hud_pairs(&packet);
                    assert!(huds >= 1, "{hud} {level} {toast:?}");
                    assert!(hits.is_empty(), "{hud} t={level} {toast:?}: {hits:?}");
                    if level > 0.0 {
                        assert!(tops >= 1, "{hud} {level} {toast:?}");
                        sampled += 1;
                    }
                }
            }
        }
        assert_eq!(sampled, 16);
    }

    #[test]
    fn the_closed_frame_is_empty() {
        let mut text = TextSystem::new();
        let p = closed_frame(SPEC, &mut text).unwrap();
        assert_eq!(p.slot_mask(), 0);
        assert!(p.quads().is_empty() && p.glass().is_empty() && p.hits().is_empty());
    }
}
