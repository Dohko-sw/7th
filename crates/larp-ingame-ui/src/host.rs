use crate::achievements::{AchievementNotice, AchievementSettingsView, AchievementsSnapshot};
use crate::bundle::BundleNotice;
use crate::line::Line;
use crate::settings::{SettingId, Settings, When};
use crate::truth::PipelineBase;
use larp_bench::ui::{BenchSnapshot, RunSummary, SendTarget};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GamePauseState {
    Playing,
    NativePauseMenu,
    Cutscene,
    Frontend,
    Loading,
}

impl GamePauseState {
    pub fn allows_sheet(self) -> bool {
        self != GamePauseState::Cutscene
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayInfo {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u16,
    pub vrr: bool,
    pub hdr: bool,
    pub peak_nits: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToastKind {
    BootHint,
    AutoFixed,
    Undone,
    SettingSaved(SettingId, When),
    FgCameraWarning,
    StorageWarning,
    ApplyFailed(SettingId),
    SaveFailed(SettingId),
    BundleCapturing,
    PresetExported(Line<192>),
    ExportFailed,
    Bundle(BundleNotice),
    Screenshot(ScreenshotNotice),
    Achievement(AchievementNotice),
    /// A key just bound was taken away from these actions (French labels, comma separated).
    KeyDisplaced(Line<120>),
    /// The host refused a binding change (rebind, clear or reset).
    BindingFailed,
    /// The bindings table went back to the preset.
    BindingsReset,
    /// The benchmark could not start, or the engine gave up on it (its words when it had any).
    BenchFailed(Option<Line<120>>),
    /// The proposed settings are saved, but one of them waits for a restart: no confirmation run yet.
    BenchRestart,
    /// The host refused a sensitivity change.
    SensitivityFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScreenshotNotice {
    Saved(Line<192>),
    Failed(Line<192>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostError {
    Rejected,
    Unavailable,
    Io,
    /// The host does not implement this feature (the defaulted binding methods).
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockReason {
    Override,
    Benchmark,
    Launch,
    Unavailable,
}

impl LockReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::Override => "Imposé par [overrides]",
            Self::Benchmark => "Verrouillé par le benchmark",
            Self::Launch => "Verrouillé par le lanceur",
            Self::Unavailable => "Indisponible sur ce PC",
        }
    }
}

/// The two mouse sensitivities the binding screen edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sensitivity {
    /// Looking around (`controls.ini` `sensitivity`).
    Look,
    /// Aiming down sights (`controls.ini` `ads_sensitivity`).
    Aim,
}

impl Sensitivity {
    pub const ALL: [Sensitivity; 2] = [Sensitivity::Look, Sensitivity::Aim];

    pub fn label(self) -> &'static str {
        match self {
            Sensitivity::Look => "Sensibilité souris",
            Sensitivity::Aim => "Sensibilité en visée",
        }
    }

    /// Lowest and highest value the slider offers.
    pub fn range(self) -> (f32, f32) {
        match self {
            Sensitivity::Look => (0.10, 5.00),
            Sensitivity::Aim => (0.10, 3.00),
        }
    }

    pub const STEP: f32 = 0.05;

    pub fn index(self) -> usize {
        self as usize
    }

    /// `value` moved by `delta` steps and kept inside the range.
    pub fn stepped(self, value: f32, delta: i32) -> f32 {
        let (lo, hi) = self.range();
        let steps = ((value - lo) / Self::STEP).round() + delta as f32;
        (lo + steps * Self::STEP).clamp(lo, hi)
    }
}

/// The most built-in benchmark routes the overlay reads.
pub const MAX_BENCH_ROUTES: usize = 8;

/// Saved preset files the Graphics Preset row offers after the five built in.
pub const SAVED_PRESET_SLOTS: usize = 4;

/// The most rows the key-binding panel lists.
pub const MAX_BINDING_ROWS: usize = 60;

/// The section a bindable action is listed under on the key-binding panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindGroup {
    OnFoot,
    Driving,
    Flight,
    Other,
}

impl BindGroup {
    pub const ALL: [BindGroup; 4] = [
        BindGroup::OnFoot,
        BindGroup::Driving,
        BindGroup::Flight,
        BindGroup::Other,
    ];

    /// The French header the panel shows for this group.
    pub fn label(self) -> &'static str {
        match self {
            BindGroup::OnFoot => "À pied",
            BindGroup::Driving => "Conduite",
            BindGroup::Flight => "Vol",
            BindGroup::Other => "Autres",
        }
    }
}

/// One bindable action as the key-binding panel lists it.
#[derive(Clone, Copy, Debug)]
pub struct BindingRow {
    /// Stable index into the host's table.
    pub index: u16,
    pub group: BindGroup,
    /// French label.
    pub label: Line<40>,
    pub about: Line<120>,
    /// Key names as shown ("Souris 4", "Molette haut", "—").
    pub keys: [Line<16>; 2],
    /// Only one slot (SINGLE_KEY_CONTROLS).
    pub single: bool,
}

impl BindingRow {
    /// The number of keycap slots this row shows.
    pub fn slots(&self) -> u8 {
        if self.single { 1 } else { 2 }
    }
}

pub trait OverlayHost {
    fn apply_live_setting(
        &mut self,
        id: SettingId,
        value: u16,
        when: When,
    ) -> Result<When, HostError>;
    fn persist_setting(&mut self, id: SettingId, value: u16) -> Result<(), HostError>;
    fn undo_last(&mut self, restored: &[(SettingId, u16)]);
    fn current_display_info(&self) -> DisplayInfo;
    fn trigger_toast(&mut self, kind: ToastKind);

    /// The startup pipeline the truth checker resolves sheet values against; `None` shows no banners.
    fn pipeline_base(&self) -> Option<PipelineBase> {
        None
    }

    /// When a change to `id` takes effect in this host.
    fn timing(&self, id: SettingId) -> When {
        id.spec().when
    }

    /// The value the host now holds for `id`, read back after a linked setting changed it.
    fn current(&self, _id: SettingId) -> Option<u16> {
        None
    }

    /// Exact display text when `id` holds an off-grid custom value (`!settings.is_known(id)`),
    /// e.g. `"3600 MB"`, `"90 FPS"`, `"240 nits"`.
    fn custom_label(&self, _id: SettingId) -> Option<Line<32>> {
        None
    }

    /// Names of the saved presets the Graphics Preset row offers after the five built in; empty slots are skipped.
    fn saved_preset_names(&self) -> [Option<Line<32>>; SAVED_PRESET_SLOTS] {
        [None; SAVED_PRESET_SLOTS]
    }

    /// Writes the current settings as a preset file and returns its name.
    fn export_preset(&mut self) -> Result<Line<192>, HostError> {
        Err(HostError::Unavailable)
    }

    /// Every value the host now holds, read again each time the sheet opens; `None` keeps the sheet's own.
    fn snapshot(&self) -> Option<Settings> {
        None
    }

    /// Whether `id` is fixed for this run outside the sheet, so the sheet shows it locked.
    fn fixed(&self, _id: SettingId) -> bool {
        false
    }

    fn lock_reason(&self, id: SettingId) -> Option<LockReason> {
        self.fixed(id).then_some(LockReason::Launch)
    }

    /// Asks the host for a bug bundle: the next frame's picture, the logs, settings and save, zipped.
    fn request_bug_bundle(&mut self) -> Result<(), HostError> {
        Err(HostError::Unavailable)
    }

    /// How the bundle last asked for ended, once it has; `None` while it is still being made.
    fn poll_bundle_toast(&mut self) -> Option<BundleNotice> {
        None
    }

    /// Why the saved choice of `id` is not what runs right now.
    fn held_reason(&self, _id: SettingId) -> Option<&'static str> {
        None
    }

    /// The ray-tracing structure tier the title runs with right now, where it can be read back.
    fn running_bvh_tier(&self) -> Option<&'static str> {
        None
    }

    /// Whether `id` is currently clamped by an engine safety guard below the saved choice.
    fn clamped(&self, _id: SettingId) -> bool {
        false
    }

    /// Completion from the screenshot writer or a capture error.
    fn poll_screenshot_toast(&mut self) -> Option<ScreenshotNotice> {
        None
    }

    /// Requests a clean shutdown of the running title from the Quick Panel's Exit Game button.
    fn exit_game(&mut self) -> bool {
        false
    }

    /// Drains the next pending achievement unlock or progress notice for the toast queue.
    fn poll_achievement_toast(&mut self) -> Option<AchievementNotice> {
        None
    }

    /// Current achievements summary, settings, and row snapshot for the F10 Achievements tab.
    fn achievements_snapshot(&self) -> Option<AchievementsSnapshot> {
        None
    }

    /// Applies and persists updated achievement settings from the F10 Achievements tab.
    fn set_achievement_settings(&mut self, _settings: AchievementSettingsView) -> Result<(), HostError> {
        Err(HostError::Unavailable)
    }

    /// Fires a sample achievement toast and chime preview immediately.
    fn trigger_test_achievement_toast(&mut self) -> Result<(), HostError> {
        Err(HostError::Unavailable)
    }

    /// Fills `out` with the bindable actions in display order and returns how many; none when unsupported.
    fn binding_rows(&self, _out: &mut [Option<BindingRow>; MAX_BINDING_ROWS]) -> usize {
        0
    }

    /// Binds `vk` to slot `slot` (0 or 1) of row `index`; returns the labels of
    /// the actions that lost that key, for the toast.
    fn rebind(&mut self, _index: u16, _slot: u8, _vk: u8) -> Result<Line<120>, HostError> {
        Err(HostError::Unsupported)
    }

    fn clear_binding(&mut self, _index: u16, _slot: u8) -> Result<(), HostError> {
        Err(HostError::Unsupported)
    }

    fn reset_bindings(&mut self) -> Result<(), HostError> {
        Err(HostError::Unsupported)
    }

    /// The display name of a VK, in French ("Souris 1", "Molette bas", "Espace", "Maj gauche", "F5", "A").
    fn key_label(&self, vk: u8, out: &mut Line<16>) {
        out.clear();
        let _ = core::fmt::Write::write_fmt(out, format_args!("0x{vk:02X}"));
    }

    /// Capture on/off: the host stops feeding the title and lets mouse buttons through as RawKey.
    fn set_capture(&mut self, _on: bool) {}

    /// The mouse sensitivity `which` now in force; `None` when the host has no mouse layer.
    fn sensitivity(&self, _which: Sensitivity) -> Option<f32> {
        None
    }

    /// Sets and persists the mouse sensitivity `which`; it takes effect live.
    fn set_sensitivity(&mut self, _which: Sensitivity, _value: f32) -> Result<(), HostError> {
        Err(HostError::Unsupported)
    }

    /// Fills `out` with the French names of the built-in benchmark routes and returns how many.
    fn bench_routes(&self, _out: &mut [Option<Line<32>>; MAX_BENCH_ROUTES]) -> usize {
        0
    }

    /// The route text of route `index` (`zone`, `settle`, `start` lines), for its length; `None` when unknown.
    fn bench_route_text(&self, _index: u8) -> Option<&'static str> {
        None
    }

    /// Applies and saves the settings the last run proposes, then starts the
    /// confirmation run; `Ok(false)` when they are saved but a restart must
    /// come first. The click is the player's consent.
    fn bench_apply_proposal(&mut self, _live_graph: bool) -> Result<bool, HostError> {
        Err(HostError::Unsupported)
    }

    fn bench_stop(&mut self) {}

    /// `Some` while a run is on or just ended.
    fn bench_snapshot(&self) -> Option<BenchSnapshot> {
        None
    }

    /// The last run saved; called on open and on Done, never in `build()`.
    fn bench_last(&self) -> Option<Box<RunSummary>> {
        None
    }

    /// The run `run` is compared with (`compare`: 0 last, 1 best, 2 none).
    fn bench_compare(&self, _run: &RunSummary, _compare: u8) -> Option<Box<RunSummary>> {
        None
    }

    /// Where this PC can send a run, by `SendTarget`: a button each.
    fn bench_can_send(&self) -> [bool; 2] {
        [false; 2]
    }

    /// Sends the last run to `target` from the game; `RunSummary::sent` then follows it.
    /// The click in the game is the player's consent, nothing else is asked.
    fn bench_request_send(&mut self, _target: SendTarget) -> Result<(), HostError> {
        Err(HostError::Unsupported)
    }
}
