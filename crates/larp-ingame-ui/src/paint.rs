use larp_ui::hits::Part;
use larp_ui::primitives::{Rect, SLOT_CORNER, SLOT_MIDDLE, SLOT_TOP, Shape};
use larp_ui::theme::{Rgba, TypeToken, ty, vd};
use larp_ui::views::Painter;

use crate::achievements::{
    AchievementFilter, AchievementNotice, AchievementRowView, AchievementTier,
    AchievementToastPosition, AchievementToastsMode, AchievementsSnapshot,
};
use crate::bench::BenchState;
use crate::bundle;
use crate::host::{BindGroup, BindingRow, DisplayInfo, ScreenshotNotice, Sensitivity, ToastKind};
use crate::paint_bench;
use crate::input::Device;
use crate::line::Line;
use crate::prewarm::{self, PrewarmLook, PrewarmView};
use crate::restart::PendingSet;
use crate::settings::{Control, IdSet, Rows, SETTING_COUNT, SettingId, Settings, Tab, When, row_disabled_reason, value};
use crate::shell::{Screen, UndoRecord, ViewMode, node};
use crate::telemetry::{
    FgHealth, PerfStats, PerfStatus, SPARK_FRAMES, base_and_output_fps, base_and_output_low1_fps,
};
use crate::truth::{Status, Truth};

pub const ROW_H: f32 = 54.0;
/// The air between two rows: a row is drawn `ROW_H - ROW_GAP` tall.
pub const ROW_GAP: f32 = 2.0;
pub const ACH_ROW_H: f32 = 64.0;
/// The side panel: 660 design px wide, hugging the left edge, full height.
pub const PANEL_W: f32 = 660.0;
/// The accent line on the panel's right edge, where it meets the game.
pub const PANEL_EDGE_W: f32 = 4.0;
/// The backdrop of every opaque surface (the panel, the benchmark screens, the
/// boot screen), the launcher's look: a near-black blue-tinted gradient, lighter
/// at the top-left, with a soft accent glow over its top.
const BACKDROP_STOPS: [Rgba; 3] = [Rgba::hex(0x0E1420), Rgba::hex(0x0B0F17), vd::SURFACE_0];
const BACKDROP_GLOW: [Rgba; 3] = [vd::ACCENT.with_alpha(28), vd::ACCENT.with_alpha(8), vd::ACCENT.with_alpha(0)];
/// The glow covers this share of the backdrop's height, from its top.
const BACKDROP_GLOW_H: f32 = 0.45;
/// Panel header and tab bar heights (design px), from the panel's top edge.
pub const HEADER_H: f32 = 120.0;
pub const TABS_H: f32 = 56.0;
/// The prompt bar at the bottom of the panel (keycaps and French action words).
pub const PROMPT_H: f32 = 56.0;
/// Screen y where the rows start: the header and the tab bar, plus a breath.
pub const ROWS_TOP: f32 = HEADER_H + TABS_H + 8.0;
/// Screen y where the bindings screen's content starts (it has no tab bar).
pub const BIND_TOP: f32 = HEADER_H + 8.0;
/// Group header above the first row of each `BindGroup`.
pub const BIND_HEADER_H: f32 = 48.0;
/// The two sensitivity sliders at the top of the bindings screen, and the gap under them.
pub const BIND_SENS_BLOCK_H: f32 = 2.0 * ROW_H + 12.0;
pub const HUD_MARGIN: f32 = 4.0;
/// The compact F9 card: 220 x 56 design px.
pub const HUD_COMPACT_W: f32 = 220.0;
pub const HUD_COMPACT_H: f32 = 56.0;
pub const HUD_EXPANDED_W: f32 = 320.0;
const HUD_VRAM_H: f32 = 30.0;
const CLASSIC_HUD_MARGIN: f32 = 28.0;
const CLASSIC_HUD_COMPACT_H: f32 = 44.0;
const CLASSIC_HUD_EXPANDED_W: f32 = 420.0;
const CLASSIC_HUD_EXPANDED_H: f32 = 366.0;
const CLASSIC_SPEC_H: f32 = 24.0;
const CLASSIC_SPEC_GAP: f32 = 6.0;
const SPARK_MS_RANGE: f32 = 25.0;
const VRAM_AMBER: f32 = 0.85;
const VRAM_CORAL: f32 = 0.93;
const HUD_DETAIL_ROW_H: f32 = 22.0;
const HUD_RADIUS: f32 = vd::RADIUS_M;
const HUD_PLATE: Rgba = vd::SURFACE_1.with_alpha(252);
pub const MENU_KEYS: &str = "F10";
pub const MENU_KEYS_WITH_CHORD: &str = "F10 / Start+Select";
/// Row content sits 18 px inside the row (label at x + 18, value at right - 18).
pub(crate) const ROW_INSET: f32 = 18.0;
/// Rows sit this far inside the panel, past the accent edge.
const PANEL_PAD: f32 = 12.0;
/// The width a row's content has: the panel less its edge, padding and insets.
#[cfg(test)]
pub(crate) const PANEL_INNER_W: f32 = PANEL_W - PANEL_EDGE_W - 2.0 * (PANEL_PAD + ROW_INSET);
const BANNER_H: f32 = 76.0;
const CARD_H: f32 = 100.0;
pub(crate) const GAP: f32 = 12.0;
pub(crate) const WHITE: Rgba = Rgba::hex(0xFFFFFF);
pub(crate) const VISIBLE: f32 = 0.002;
/// The flattened blurb: a rule, the row's label and two lines of 15.
const BLURB_H: f32 = 88.0;
const SCROLLBAR_W: f32 = 3.0;
pub const EXPORT_LABEL: &str = "Exporter le réglage";
pub const BUNDLE_LABEL: &str = "Rapport de bug (Ctrl+F12)";
pub const EXIT_GAME_LABEL: &str = "Quitter le jeu";
pub const EXIT_CONFIRM_LABEL: &str = "Quitter le jeu ? Entrée ou A pour confirmer";
pub const BACK_LABEL: &str = "Retour";
pub const RESET_LABEL: &str = "Réinitialiser les touches";
/// The restart banner's link word, the tail of `restart_banner_lines`.
pub const RESTART_LATER: &str = "Redémarrer plus tard";
pub const CAPTURE_HINT: [&str; 2] = [
    "Appuie sur une touche ou un bouton de souris.",
    "Échap annule, Suppr efface.",
];
/// Keycap and prompt text: 15, the keycap in bold.
pub(crate) const PROMPT_KEY_TYPE: TypeToken = TypeToken {
    size: 15.0,
    line: 20.0,
    semibold: true,
};
pub(crate) const PROMPT_TYPE: TypeToken = TypeToken {
    size: 15.0,
    line: 20.0,
    semibold: false,
};
/// The logo in the header.
const LOGO: f32 = 60.0;
const PILL_PLATE: f32 = 0.9;
const PILL_TINT: f32 = 0.063;
/// The v2 glass box is gone; these names stay for the callers that size by them.
pub const BOX_MARGIN: f32 = 0.0;
pub const BOX_MIN_W: f32 = PANEL_W;
pub const BOX_MAX_W: f32 = PANEL_W;
pub const OBSIDIAN: Rgba = vd::SURFACE_0;

/// The panel's width: fixed, or the whole screen when it is narrower.
pub fn box_width(full_w: f32) -> f32 {
    PANEL_W.min(full_w).max(0.0)
}

/// The panel's rectangle when fully open.
pub fn panel_rect(full_w: f32, full_h: f32) -> Rect {
    Rect::new(0.0, 0.0, box_width(full_w), full_h)
}

pub fn delta_label(delta: f32) -> Option<(Line<16>, Rgba)> {
    let n = delta.round();
    if n >= 1.0 {
        Some((Line::format(format_args!("+{n:.0} FPS")), vd::STATUS_SUCCESS))
    } else if n <= -1.0 {
        Some((Line::format(format_args!("-{:.0} FPS", -n)), vd::ACCENT_CORAL))
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Strong,
    Muted,
    Faint,
}

impl Tone {
    fn color(self) -> Rgba {
        match self {
            Tone::Strong => vd::TEXT_PRIMARY,
            Tone::Muted => vd::TEXT_SECONDARY,
            Tone::Faint => vd::TEXT_TERTIARY,
        }
    }
}

pub fn menu_keys(settings: &Settings) -> &'static str {
    if settings.is_on(SettingId::PadChord) {
        MENU_KEYS_WITH_CHORD
    } else {
        MENU_KEYS
    }
}

pub fn hint_segments(settings: &Settings) -> [(&'static str, Tone); 5] {
    [
        ("Graphismes : ", Tone::Muted),
        (menu_keys(settings), Tone::Strong),
        ("  ·  ", Tone::Faint),
        ("Moniteur de performance : ", Tone::Muted),
        ("F9", Tone::Strong),
    ]
}

pub fn hint_text(settings: &Settings) -> Line<80> {
    let mut l = Line::new();
    for (s, _) in hint_segments(settings) {
        let _ = core::fmt::Write::write_str(&mut l, s);
    }
    l
}

/// The restart banner: its head line, and the tail that ends with the `RESTART_LATER` link.
pub fn restart_banner_lines(n: u32) -> (Line<64>, &'static str) {
    let head = if n == 1 {
        Line::format(format_args!("1 réglage prend effet au redémarrage"))
    } else {
        Line::format(format_args!("{n} réglages prennent effet au redémarrage"))
    };
    (head, "Continuer à jouer ou Redémarrer plus tard")
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub t: f64,
    pub reduce_motion: bool,
    pub settings: Settings,
    pub effective: [When; SETTING_COUNT],
    pub locked: IdSet,
    pub lock_reasons: [Option<crate::host::LockReason>; crate::settings::SETTING_COUNT],
    pub clamped: IdSet,
    pub held: [Option<&'static str>; SETTING_COUNT],
    pub running_bvh: Option<&'static str>,
    pub display: DisplayInfo,
    pub sheet: f32,
    pub sheet_open: bool,
    pub exit_confirm: bool,
    pub tab: Tab,
    pub tab_pos: f32,
    pub mode: ViewMode,
    pub mode_pos: f32,
    pub rows: Rows,
    pub hover: Option<usize>,
    pub focus_visible: bool,
    pub fps_delta: Option<f32>,
    pub focus: usize,
    pub focus_y: f32,
    pub flash: [f32; SETTING_COUNT],
    pub truth: Truth,
    pub saved_presets: [Option<Line<32>>; crate::host::SAVED_PRESET_SLOTS],
    pub custom_labels: [Option<Line<32>>; SETTING_COUNT],
    pub query: Line<32>,
    pub searching: bool,
    pub pending: PendingSet,
    pub banner: bool,
    pub hud_vis: f32,
    pub spark: [f32; SPARK_FRAMES],
    pub spark_n: usize,
    pub hud_morph: f32,
    pub stats: PerfStats,
    pub status: PerfStatus,
    pub hint: f32,
    pub notice: f32,
    pub notice_kind: ToastKind,
    pub undo_live: bool,
    pub fixed: UndoRecord,
    pub device: Device,
    pub prewarm: Option<PrewarmView>,
    pub achievements_enabled: bool,
    pub ach_filter: AchievementFilter,
    pub ach_scroll_px: f32,
    pub ach_scroll_manual: bool,
    pub ach_toast: Option<AchievementNotice>,
    pub ach_toast_level: f32,
    /// The first focus slot after the rows (the bindings footer, the restart banner's link).
    pub footer_slot_base: usize,
    /// The Overlay tab lists its three button rows after its settings.
    pub overlay_buttons: bool,
    pub screen: Screen,
    pub bind_len: usize,
    pub bind_slot: u8,
    /// A capture in progress: (row, slot) on the bindings screen.
    pub capture: Option<(usize, u8)>,
    /// The mouse sensitivities (look, aim) the bindings screen shows.
    pub sens: [Option<f32>; crate::shell::BIND_SENS_ROWS],
    pub bench_route: u8,
    pub bench_compare: u8,
    pub bench_live_graph: bool,
    pub bench_scene: usize,
    pub bench_mark: usize,
    pub bench_details: bool,
}

impl View {
    pub(crate) fn motion(&self) -> f32 {
        if self.reduce_motion { 0.0 } else { 1.0 }
    }

    /// How much of the screen's left side the panel covers right now.
    pub(crate) fn sheet_visible_w(&self, fw: f32) -> f32 {
        let lane = box_width(fw);
        if self.sheet <= VISIBLE || self.screen == Screen::BenchLive {
            0.0
        } else if self.reduce_motion {
            lane
        } else {
            lane * self.sheet.clamp(0.0, 1.0)
        }
    }

    pub(crate) fn explained(&self) -> Option<SettingId> {
        let rows = self.rows.as_slice();
        if !self.sheet_open || self.screen != Screen::Settings {
            return None;
        }
        self.hover.or(Some(self.focus)).and_then(|i| rows.get(i).copied())
    }

    /// Whether the focus ring is drawn on slot `i` of the open sheet.
    pub(crate) fn focused_slot(&self, i: usize) -> bool {
        self.sheet_open && self.focus_visible && self.focus == i
    }
}

pub(crate) fn faded(c: Rgba, f: f32) -> Rgba {
    c.with_alpha((c.a as f32 * f.clamp(0.0, 1.0)).round() as u8)
}

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn overlay(p: &mut Painter, v: &View) {
    overlay_with_achievements(p, v, None);
}

pub fn overlay_with_achievements(
    p: &mut Painter,
    v: &View,
    achievements: Option<&AchievementsSnapshot>,
) {
    overlay_full(p, v, achievements, &[], None);
}

/// Paints the whole overlay: the panel (settings tabs, the bindings screen or a
/// benchmark screen), the live strip, the HUD and the toasts.
pub fn overlay_full(
    p: &mut Painter,
    v: &View,
    achievements: Option<&AchievementsSnapshot>,
    bindings: &[Option<BindingRow>],
    bench: Option<&BenchState>,
) {
    p.set_screen_origin();
    let fw = p.full_w();
    let boot = v.prewarm.filter(|w| w.look == PrewarmLook::Boot && w.level > VISIBLE);
    let banner = v.prewarm.filter(|w| w.look == PrewarmLook::Banner && w.level > VISIBLE && v.settings.is_on(SettingId::ShaderToast));
    let bench_screen = v.sheet_open && v.screen.is_bench();
    if v.sheet > VISIBLE || boot.is_some() {
        p.begin_slot(SLOT_MIDDLE);
        if let Some(w) = boot {
            prewarm::paint_boot(p, &w);
        }
        if bench_screen {
            match v.screen {
                Screen::BenchLive => paint_bench::live_strip(p, v, bench),
                _ => paint_bench::results(p, v, bench),
            }
        } else if v.sheet > VISIBLE {
            sheet(p, v, achievements, bindings);
        }
    }
    if v.hud_vis > VISIBLE {
        p.begin_slot(SLOT_CORNER);
        hud(p, v);
    }
    let has_ach_toast = v.ach_toast.is_some() && v.ach_toast_level > VISIBLE;
    let ext = crate::ext::painter();
    if v.hint > VISIBLE || v.notice > VISIBLE || has_ach_toast || banner.is_some() || ext.is_some() {
        p.begin_slot(SLOT_TOP);
        if let Some(w) = banner {
            prewarm::paint_banner(p, &w);
        }
        let sheet_w = v.sheet_visible_w(fw);
        // Toasts sit at the bottom centre of the panel while it is open, above its prompt bar.
        let panel_open = v.sheet_open && matches!(v.screen, Screen::Settings | Screen::Bindings) && sheet_w > VISIBLE;
        let (center, floor) = if panel_open {
            // Above the prompt bar, and above the conflict card and the restart banner when they show.
            (sheet_w * 0.5, settings_stack_top(v, p.full_h() - PROMPT_H) - 4.0)
        } else {
            (fw * 0.5, p.full_h())
        };
        let mut lane = ToastLane::new(center, floor, hud_footprint(p, v));
        if v.hint > VISIBLE {
            lane.above[0] = Some(hint_toast(p, v, lane));
        }
        if v.notice > VISIBLE {
            lane.above[1] = Some(notice_toast(p, v, lane));
        }
        if let Some(notice) = v.ach_toast.filter(|_| v.ach_toast_level > VISIBLE) {
            achievement_toast(p, v, notice, lane, sheet_w);
        }
        if let Some(paint) = ext {
            p.set_opacity(1.0);
            p.set_screen_origin();
            paint(p);
        }
    }
    p.set_opacity(1.0);
}

/// The opaque backdrop of a surface: the launcher's diagonal gradient (lighter
/// at the top-left, surface_0 at the bottom-right) and one soft accent glow
/// fading down from the top. No edge, no line, no pattern: two quads.
pub(crate) fn backdrop(p: &mut Painter, r: Rect) {
    p.gradient(r, BACKDROP_STOPS, 135.0, 0.0);
    let glow = Rect::new(r.x, r.y, r.w, r.h * BACKDROP_GLOW_H);
    p.gradient(glow, BACKDROP_GLOW, 180.0, 0.0);
}

fn sheet(
    p: &mut Painter,
    v: &View,
    achievements: Option<&AchievementsSnapshot>,
    bindings: &[Option<BindingRow>],
) {
    let (fw, fh) = (p.full_w(), p.full_h());
    let sw = box_width(fw);
    let level = v.sheet.clamp(0.0, 1.0);
    let slide = (1.0 - v.sheet.min(1.02)) * sw * v.motion();
    let panel = Rect::new(-slide, 0.0, sw, fh);

    p.set_opacity(1.0);
    p.hit(node::SCRIM, Part::Button, Rect::new(0.0, 0.0, fw, fh));
    p.set_opacity(if v.reduce_motion {
        level
    } else {
        (level * 2.5).min(1.0)
    });
    backdrop(p, panel);
    p.rect(Rect::new(panel.right() - PANEL_EDGE_W, panel.y, PANEL_EDGE_W, panel.h), vd::ACCENT, 0.0);
    p.hit(node::SHEET, Part::Row, panel);
    p.push_clip(panel);

    let x = panel.x + PANEL_PAD + ROW_INSET;
    let right = panel.right() - PANEL_EDGE_W - PANEL_PAD - ROW_INSET;
    let prompt_top = panel.bottom() - PROMPT_H;

    header(p, v, panel, x, right);
    match v.screen {
        Screen::Bindings => bindings_screen(p, v, bindings, panel, x, right, prompt_top),
        _ => {
            tabs(p, v, panel, x, right);
            if v.tab == Tab::Achievements {
                achievements_tab(p, v, achievements, panel, x, right, prompt_top - GAP);
            } else {
                settings_tab(p, v, panel, x, right, prompt_top);
            }
        }
    }

    prompt_bar(p, v, Rect::new(panel.x, prompt_top, panel.w - PANEL_EDGE_W, PROMPT_H));
    p.pop_clip();
}

/// The top of the restart banner and the conflict card stack of a settings tab (the prompt bar's top when neither shows).
fn settings_stack_top(v: &View, prompt_top: f32) -> f32 {
    if v.screen != Screen::Settings || v.tab == Tab::Achievements {
        return prompt_top;
    }
    let mut top = prompt_top;
    if v.banner {
        top -= GAP + BANNER_H;
    }
    if !v.truth.is_empty() {
        top -= GAP + CARD_H;
    }
    top
}

/// The rows of a settings tab, the blurb under them, then the conflict card and the restart banner.
fn settings_tab(p: &mut Painter, v: &View, panel: Rect, x: f32, right: f32, prompt_top: f32) {
    let mut stack_top = prompt_top - GAP;
    let banner_y = stack_top - BANNER_H;
    if v.banner {
        stack_top = banner_y;
    }
    let card_y = stack_top - GAP - CARD_H;
    if !v.truth.is_empty() {
        stack_top = card_y;
    }
    let explained = v.explained();
    let blurb_h = explained.map_or(BLURB_H, |id| {
        BLURB_H + 20.0 * v.settings.blurb(id).len().saturating_sub(2) as f32
    });
    let blurb_y = stack_top - blurb_h;
    stack_top = blurb_y;

    let total_rows = v.rows.len() + if v.overlay_buttons { 3 } else { 0 };
    let view_h = stack_top - 8.0 - ROWS_TOP;
    let clip = Rect::new(panel.x, ROWS_TOP - 4.0, panel.w, stack_top - ROWS_TOP - 4.0);
    p.push_clip(clip);
    let scroll = row_scroll(v.focus_y, total_rows, view_h);
    rows(p, v, x, right, scroll);
    p.pop_clip();
    scrollbar(p, panel, clip, total_rows as f32 * ROW_H - ROW_GAP, scroll);

    let full = Rect::new(x - ROW_INSET, blurb_y, right - x + 2.0 * ROW_INSET, blurb_h);
    match explained {
        Some(id) => blurb(p, &v.settings, id, full),
        None if v.overlay_buttons && v.focus >= v.rows.len() => {
            let (label, lines): (&str, [&str; 2]) = match v.focus - v.rows.len() {
                0 => (EXPORT_LABEL, ["Écrit les réglages actuels dans un fichier de préréglage.", "Il apparaît ensuite dans la liste des préréglages."]),
                1 => (BUNDLE_LABEL, ["Capture l'image suivante, les journaux et les réglages.", "Tout reste sur ce PC, rien n'est envoyé automatiquement."]),
                _ => (EXIT_GAME_LABEL, ["Ferme le jeu proprement.", "Une seconde pression confirme."]),
            };
            blurb_lines(p, label, &lines, full);
        }
        None => {}
    }
    if !v.truth.is_empty() {
        conflict_card(p, v, Rect::new(x - ROW_INSET, card_y, right - x + 2.0 * ROW_INSET, CARD_H));
    }
    if v.banner {
        restart_banner(p, v, Rect::new(x - ROW_INSET, banner_y, right - x + 2.0 * ROW_INSET, BANNER_H));
    }
}

/// A 3 px scrollbar inside the panel's right edge while `content_h` overflows `clip`.
pub(crate) fn scrollbar(p: &mut Painter, panel: Rect, clip: Rect, content_h: f32, scroll: f32) {
    let view_h = clip.h;
    if content_h <= view_h + 0.5 || view_h <= 0.0 {
        return;
    }
    let track = Rect::new(
        panel.right() - PANEL_EDGE_W - 6.0 - SCROLLBAR_W,
        clip.y + 4.0,
        SCROLLBAR_W,
        view_h - 8.0,
    );
    p.rect(track, vd::SURFACE_3, vd::RADIUS_PILL);
    let thumb_h = (track.h * view_h / content_h).max(24.0).min(track.h);
    let travel = (content_h - view_h).max(1.0);
    let thumb_y = track.y + (track.h - thumb_h) * (scroll / travel).clamp(0.0, 1.0);
    p.rect(
        Rect::new(track.x, thumb_y, SCROLLBAR_W, thumb_h),
        vd::TEXT_DIM,
        vd::RADIUS_PILL,
    );
}

/// How far the rows scroll up so the focused one shows whole in `view_h`; none while every row fits.
pub fn row_scroll(focus_y: f32, rows: usize, view_h: f32) -> f32 {
    let content = rows as f32 * ROW_H - ROW_GAP;
    let max = (content - view_h).max(0.0);
    (focus_y + ROW_H - ROW_GAP - view_h).clamp(0.0, max)
}

fn header(p: &mut Painter, v: &View, panel: Rect, x: f32, right: f32) {
    let top = panel.y;
    p.logo(x, top + 14.0, LOGO);
    let search = (v.screen == Screen::Settings && (v.searching || !v.query.as_str().is_empty()))
        .then(|| Line::<48>::format(format_args!("Recherche : {}{}", v.query.as_str(), if v.searching { "_" } else { "" })));
    let heading = match &search {
        Some(line) => line.as_str(),
        None if v.screen == Screen::Bindings => crate::settings::OPEN_BINDINGS_LABEL,
        None => v.tab.label(),
    };
    let rate_left = rate_badge(p, v, right, top + 28.0);
    let title_room = if v.screen == Screen::Bindings {
        right - x
    } else {
        right - 2.0 * SEG_W - GAP - x
    };
    let _ = rate_left;
    p.push_clip(Rect::new(x, top, title_room.max(0.0), HEADER_H));
    p.text(heading, x, top + 102.0, ty::ROW, vd::TEXT_DIM, false);
    p.pop_clip();

    if v.screen == Screen::Bindings {
        return;
    }
    let labels = ["Simple", "Avancé"];
    let seg = Rect::new(right - SEG_W * 2.0, top + 66.0, SEG_W * 2.0, 36.0);
    p.rect(seg, vd::SURFACE_1, vd::RADIUS_PILL);
    p.border(seg, vd::EDGE, 1.0, vd::RADIUS_PILL, None);
    let knob = Rect::new(
        seg.x + 3.0 + SEG_W * v.mode_pos.clamp(0.0, 1.0),
        seg.y + 3.0,
        SEG_W - 6.0,
        seg.h - 6.0,
    );
    p.rect(knob, vd::SURFACE_3, vd::RADIUS_PILL);
    p.border(knob, vd::BORDER_STRONG, 1.0, vd::RADIUS_PILL, None);
    for (i, label) in labels.iter().enumerate() {
        let active = (i == 1) == (v.mode == ViewMode::Advanced);
        let color = if active { vd::TEXT } else { vd::TEXT_DIM };
        let cx = seg.x + SEG_W * (i as f32 + 0.5);
        p.text_center(label, cx, seg.y + 23.0, ty::HINT, color);
        let id = if i == 0 {
            node::MODE_SIMPLE
        } else {
            node::MODE_ADVANCED
        };
        p.hit(
            id,
            Part::Button,
            Rect::new(seg.x + SEG_W * i as f32, seg.y, SEG_W, seg.h),
        );
    }
}

/// One half of the Simple / Avancé segmented control.
const SEG_W: f32 = 96.0;

fn rate_badge(p: &mut Painter, v: &View, right: f32, baseline: f32) -> f32 {
    let mut edge = right;
    if let Some((label, color)) = v.fps_delta.and_then(delta_label) {
        let w = p.measure(label.as_str(), ty::CAPTION, true) + 20.0;
        let pill = Rect::new(right - w, baseline - 17.0, w, 24.0);
        p.rect(pill, faded(vd::SURFACE_0, PILL_PLATE), vd::RADIUS_PILL);
        p.rect(pill, faded(color, PILL_TINT), vd::RADIUS_PILL);
        p.text(label.as_str(), pill.x + 10.0, baseline, ty::CAPTION, color, true);
        edge = pill.x - 8.0;
    }
    let unit_w = p.measure("FPS", ty::CAPTION, false);
    let unit_x = edge - unit_w;
    p.text("FPS", unit_x, baseline, ty::CAPTION, vd::TEXT_DIM, false);
    let value: Line<16> = if v.stats.samples == 0 {
        Line::format(format_args!("--"))
    } else {
        Line::format(format_args!("{:.0}", v.stats.fps))
    };
    let body = TypeToken {
        semibold: true,
        ..ty::BODY
    };
    p.text_right(value.as_str(), unit_x - 4.0, baseline, body, vd::TEXT, true)
}

/// The flattened blurb: a 1 px surface_3 rule, the label at 17 semibold, the lines at 15 text_dim.
pub(crate) fn blurb_lines(p: &mut Painter, label: &str, lines: &[&str], r: Rect) {
    p.rect(Rect::new(r.x, r.y, r.w, 1.0), vd::SURFACE_3, 0.0);
    p.push_clip(r);
    let x = r.x + ROW_INSET;
    p.text(label, x, r.y + 30.0, ty::LABEL, vd::TEXT, false);
    for (line, text) in lines.iter().enumerate() {
        p.text(text, x, r.y + 54.0 + 20.0 * line as f32, ty::HINT, vd::TEXT_DIM, false);
    }
    p.pop_clip();
}

fn blurb(p: &mut Painter, settings: &Settings, id: SettingId, r: Rect) {
    blurb_lines(p, id.spec().label, settings.blurb(id), r);
}

fn tabs(p: &mut Painter, v: &View, panel: Rect, x: f32, right: f32) {
    let y = panel.y + HEADER_H;
    let h = TABS_H;
    let inner = right - x;
    let tabs = Tab::shown(v.achievements_enabled);
    let count = tabs.len();
    let mut widths = [0.0f32; Tab::ALL.len()];
    for (i, tab) in tabs.iter().enumerate() {
        widths[i] = p.measure(tab.short_label(), TAB_TYPE, false) + TAB_PAD;
    }
    let total = widths.iter().sum::<f32>();
    let extra = ((inner - total) / count as f32).max(0.0);
    // When the labels do not fit, the bar scrolls so the active tab shows whole.
    let bar_w = total.max(inner);
    let mut xs = [0.0f32; Tab::ALL.len() + 1];
    xs[0] = x;
    for i in 0..count {
        widths[i] += extra;
        xs[i + 1] = xs[i] + widths[i];
    }
    let last = count - 1;
    let pos = v.tab_pos.clamp(0.0, last as f32);
    let (i0, frac) = (pos.floor() as usize, pos.fract());
    let i1 = (i0 + 1).min(last);
    let ix = lerp(xs[i0], xs[i1], frac);
    let iw = lerp(widths[i0], widths[i1], frac);
    let overflow = (bar_w - inner).max(0.0);
    let scroll = if overflow > 0.0 {
        ((ix + iw * 0.5 - x) - inner * 0.5).clamp(0.0, overflow)
    } else {
        0.0
    };
    p.push_clip(Rect::new(x - 4.0, y, inner + 8.0, h));
    // Hairline under the whole bar, the accent underline under the active tab.
    p.rect(Rect::new(x, y + h - 1.0, inner, 1.0), vd::EDGE, 0.0);
    p.rect(
        Rect::new(ix - scroll + 6.0, y + h - 3.0, iw - 12.0, 3.0),
        vd::ACCENT,
        1.5,
    );
    for (i, tab) in tabs.iter().enumerate() {
        let color = if *tab == v.tab {
            vd::TEXT
        } else {
            vd::TEXT_DIM
        };
        let slot = Rect::new(xs[i] - scroll, y, widths[i], h);
        p.text_center(
            tab.short_label(),
            slot.x + slot.w * 0.5,
            y + 34.0,
            TAB_TYPE,
            color,
        );
        p.hit(node::TAB_BASE + tab.index() as u32, Part::Tab, slot);
    }
    p.pop_clip();
}

/// Tab labels: body size, semibold, with this much room around each.
pub(crate) const TAB_TYPE: TypeToken = TypeToken {
    size: 16.0,
    line: 20.0,
    semibold: true,
};
const TAB_PAD: f32 = 8.0;

fn when_color(w: When) -> Rgba {
    match w {
        When::Now => vd::STATUS_SUCCESS,
        When::Reset => vd::STATUS_INFO,
        When::Start => vd::STATUS_WARNING,
    }
}

fn octagon(p: &mut Painter, x: f32, cy: f32, size: f32) {
    octagon_tinted(p, x, cy, size, vd::STATUS_DANGER);
}

fn octagon_tinted(p: &mut Painter, x: f32, cy: f32, size: f32, fill: Rgba) {
    p.shape(
        Rect::new(x, cy - size * 0.5, size, size),
        Shape::Octagon,
        fill,
    );
    let bar = (size * 0.11).max(2.0);
    p.rect(
        Rect::new(x + (size - bar) * 0.5, cy - size * 0.28, bar, size * 0.36),
        vd::TEXT_PRIMARY,
        1.0,
    );
    p.rect(
        Rect::new(x + (size - bar) * 0.5, cy + size * 0.16, bar, bar),
        vd::TEXT_PRIMARY,
        1.0,
    );
}

fn sheen_line(p: &mut Painter, r: Rect, strength: f32) {
    let edge = faded(WHITE, 0.0);
    let mid = faded(WHITE, strength);
    p.gradient(Rect::new(r.x, r.y, r.w, 1.0), [edge, mid, edge], 90.0, 0.0);
}

/// A focused control outside the row lists (the achievements tab): surface_2 plate, focus ring.
fn focus_frame(p: &mut Painter, r: Rect) {
    p.rect(r, vd::SURFACE_2, vd::RADIUS_S);
    p.border(r, vd::FOCUS_RING, 2.0, vd::RADIUS_S, None);
}

/// The focused row: filled accent, as VItals inverts its rows.
pub(crate) fn focus_fill(p: &mut Painter, r: Rect) {
    p.rect(r, vd::ACCENT, vd::RADIUS_XS);
}

/// The plate under a row: accent when focused, surface_2 when hovered, else a hairline below.
pub(crate) fn row_plate(p: &mut Painter, r: Rect, focused: bool, hovered: bool, rule: bool) {
    if focused {
        focus_fill(p, r);
    } else if hovered {
        p.rect(r, vd::SURFACE_2, vd::RADIUS_XS);
    } else if rule {
        p.rect(Rect::new(r.x + ROW_INSET, r.bottom() + 1.0, r.w - 2.0 * ROW_INSET, 1.0), vd::EDGE, 0.0);
    }
}

/// The rectangle of row `i` in a 54 px list starting at `top`.
pub(crate) fn row_rect(x: f32, right: f32, top: f32, i: usize, scroll: f32) -> Rect {
    Rect::new(x - ROW_INSET, top + i as f32 * ROW_H - scroll, right - x + 2.0 * ROW_INSET, ROW_H - ROW_GAP)
}

fn rows(p: &mut Painter, v: &View, x: f32, right: f32, scroll: f32) {
    let n = v.rows.len();
    let extra = if v.overlay_buttons { 3 } else { 0 };
    let total = n + extra;
    let ring = v.sheet_open && v.focus_visible && v.focus < total;
    for i in 0..total {
        let row = row_rect(x, right, ROWS_TOP, i, scroll);
        if row.bottom() < ROWS_TOP - 4.0 {
            continue;
        }
        let focused = ring && i == v.focus;
        let hovered = v.sheet_open && v.hover == Some(i);
        let next_plain = i + 1 < total && !(ring && i + 1 == v.focus) && v.hover != Some(i + 1);
        row_plate(p, row, focused, hovered, next_plain);
        let ink = if focused { WHITE } else { vd::TEXT };
        let dim = if focused { WHITE } else { vd::TEXT_DIM };
        let cy = row.y + row.h * 0.5;
        let lx = row.x + ROW_INSET;
        let vr = row.right() - ROW_INSET;
        if i >= n {
            // The Overlay tab's button rows.
            let (label, node_id) = match i - n {
                0 => (EXPORT_LABEL, node::EXPORT),
                1 => (BUNDLE_LABEL, node::BUG_BUNDLE),
                _ => (EXIT_GAME_LABEL, node::EXIT_GAME),
            };
            let confirm = node_id == node::EXIT_GAME && v.exit_confirm;
            p.text(label, lx, cy + 7.0, ty::ROW, if confirm && !focused { vd::WARN } else { ink }, false);
            if confirm {
                p.text_right("Entrée pour confirmer", vr - 22.0, cy + 6.0, ty::BODY, dim, false);
            }
            p.text_right("›", vr, cy + 8.0, ty::SECTION, dim, false);
            p.hit(node_id, Part::Button, row);
            continue;
        }
        let id = v.rows.as_slice()[i];
        let spec = id.spec();
        let button = spec.control == Control::Button;
        let flash = v.flash[id.index()];
        if flash > 0.01 && !focused {
            p.border(
                row,
                faded(vd::ACCENT, 0.95 * flash),
                2.0,
                vd::RADIUS_XS,
                Some((faded(vd::ACCENT, 0.3 * flash), 10.0)),
            );
        }
        let mut lw = p.text(spec.label, lx, cy + 7.0, ty::ROW, ink, false);
        if spec.advanced {
            lw += 8.0 + caption_pill(p, "AV", lx + lw + 8.0, cy, focused);
        }
        if v.truth.involves(id) {
            octagon(p, lx + lw + 10.0, cy, 18.0);
            lw += 28.0;
        }
        let locked = v.locked.contains(id);
        let clamped = v.clamped.contains(id);
        let disabled_reason = row_disabled_reason(&v.settings, id);
        let when = v.effective[id.index()];
        let node_id = node::ROW_BASE + id.index() as u32;
        if button {
            // The label hit keeps the row focusable like any other; the button hit on top opens it.
            p.hit(node_id, Part::Label, row);
            p.hit(node_id, Part::Button, row);
            p.text_right("›", vr, cy + 8.0, ty::SECTION, dim, false);
            continue;
        }
        // A short caption after the label says what is special about the row, when anything is.
        let badge: Option<(Rgba, &str)> = if locked {
            Some((vd::TEXT_TERTIARY, v.lock_reasons[id.index()].unwrap_or(crate::host::LockReason::Launch).label()))
        } else if let Some(reason) = disabled_reason {
            Some((vd::TEXT_TERTIARY, reason))
        } else if let Some(reason) = v.held[id.index()] {
            Some((vd::WARN, reason))
        } else if clamped {
            Some((vd::WARN, "(limité)"))
        } else if when == When::Start {
            if v.pending.contains(id) {
                Some((vd::WARN, "Redémarrage requis"))
            } else {
                Some((vd::TEXT_DIM, "Redémarrage"))
            }
        } else if id == SettingId::FrameGen && v.status.fg_name == "Streamline" {
            Some((when_color(when), "En direct · Streamline"))
        } else if id == SettingId::FrameGen && v.status.fg_name == "NGX" {
            Some((when_color(when), "En direct · NGX"))
        } else if when == When::Reset {
            Some((when_color(when), when.badge()))
        } else {
            None
        };
        let value_ink = if locked || disabled_reason.is_some() {
            if focused { faded(WHITE, 0.7) } else { vd::TEXT_TERTIARY }
        } else {
            ink
        };
        p.hit(node_id, Part::Label, row);
        let control_left = match spec.control {
            _ if locked || disabled_reason.is_some() => {
                p.text_right(value_label(v, id), vr, cy + 6.0, ty::BODY, value_ink, false)
            }
            Control::Toggle => {
                let track = toggle(p, vr, cy, v.settings.is_on(id), focused);
                p.hit(node_id, Part::Toggle, arrow_target(track, row));
                track.x
            }
            Control::Choice => {
                let (left, right_arrow) = stepper(p, vr, cy, value_label(v, id), value_ink, dim);
                p.hit(node_id, Part::StepLeft, arrow_target(left, row));
                p.hit(node_id, Part::StepRight, arrow_target(right_arrow, row));
                left.x
            }
            Control::Slider => {
                let steps = spec.options.len().saturating_sub(1).max(1) as f32;
                let f = v.settings.get(id) as f32 / steps;
                let d = spec.default as f32 / steps;
                let (track, knob_x) = slider(p, vr, cy, value_label(v, id), f, Some(d), value_ink, focused);
                let left = track.x - ARROW_PAD;
                let end = track.right() + ARROW_PAD;
                p.hit(node_id, Part::StepLeft, Rect::new(left, row.y, knob_x - left, row.h));
                p.hit(node_id, Part::StepRight, Rect::new(knob_x, row.y, end - knob_x, row.h));
                track.x
            }
            Control::Button => vr,
        };
        if let Some((color, text)) = badge {
            let color = if focused { faded(WHITE, 0.8) } else { color };
            let bx = lx + lw + 12.0;
            let room = control_left - 12.0 - bx;
            if room > 40.0 {
                p.push_clip(Rect::new(bx, row.y, room, row.h));
                p.rect(Rect::new(bx, cy - 3.0, 6.0, 6.0), color, vd::RADIUS_PILL);
                let bw = p.text(text, bx + 12.0, cy + 5.0, ty::CAPTION, color, false);
                if id == SettingId::RawBvhQuality
                    && let Some(running) = v.running_bvh
                {
                    p.text(running, bx + 20.0 + bw, cy + 5.0, ty::CAPTION, dim, false);
                }
                p.pop_clip();
            }
        }
    }
}

/// A small outlined caption pill ("AV" for advanced rows); returns its width.
fn caption_pill(p: &mut Painter, label: &str, x: f32, cy: f32, on_accent: bool) -> f32 {
    let w = p.measure(label, ty::KEYCAP, false) + 12.0;
    let r = Rect::new(x, cy - 9.0, w, 18.0);
    let ink = if on_accent { faded(WHITE, 0.85) } else { vd::TEXT_DIM };
    p.border(r, if on_accent { faded(WHITE, 0.5) } else { vd::BORDER_STRONG }, 1.0, vd::RADIUS_XS, None);
    p.text_center(label, x + w * 0.5, cy + 4.0, ty::KEYCAP, ink);
    w
}

pub(crate) const ARROW_PAD: f32 = 6.0;

pub(crate) fn arrow_target(painted: Rect, row: Rect) -> Rect {
    Rect::new(
        painted.x - ARROW_PAD,
        row.y,
        painted.w + 2.0 * ARROW_PAD,
        row.h,
    )
}

/// A 44 x 24 toggle pill, right-aligned at `right`; returns its track.
pub(crate) fn toggle(p: &mut Painter, right: f32, cy: f32, on: bool, on_accent: bool) -> Rect {
    let track = Rect::new(right - 44.0, cy - 12.0, 44.0, 24.0);
    let (fill, knob) = match (on, on_accent) {
        (true, false) => (vd::ACCENT, WHITE),
        (true, true) => (WHITE, vd::ACCENT),
        (false, false) => (vd::SURFACE_3, vd::TEXT_DIM),
        (false, true) => (faded(WHITE, 0.25), WHITE),
    };
    p.rect(track, fill, vd::RADIUS_PILL);
    if !on && !on_accent {
        p.border(track, vd::BORDER_STRONG, 1.0, vd::RADIUS_PILL, None);
    }
    let kx = if on { track.right() - 21.0 } else { track.x + 3.0 };
    p.rect(Rect::new(kx, cy - 9.0, 18.0, 18.0), knob, vd::RADIUS_PILL);
    track
}

pub(crate) fn value_label(v: &View, id: SettingId) -> &str {
    let saved = usize::from(v.settings.get(id)).checked_sub(usize::from(value::PRESET_FIRST_SAVED));
    match saved.and_then(|i| v.saved_presets.get(i)).and_then(Option::as_ref) {
        Some(name) if id == SettingId::GraphicsPreset => name.as_str(),
        _ => v.custom_labels[id.index()].as_ref().map_or_else(|| v.settings.label(id), Line::as_str),
    }
}

/// `‹ valeur ›`, right-aligned at `right`; returns the two arrow rectangles.
pub(crate) fn stepper(p: &mut Painter, right: f32, cy: f32, value: &str, color: Rgba, arrows: Rgba) -> (Rect, Rect) {
    let shown: Line<32> = Line::format(format_args!("{value}")).fr();
    let aw = p.measure("›", ty::ROW, false);
    p.text_right("›", right, cy + 7.0, ty::ROW, arrows, false);
    let right_arrow = Rect::new(right - aw, cy - 10.0, aw, 20.0);
    let x = p.text_right(shown.as_str(), right - aw - 10.0, cy + 6.0, ty::BODY, color, false);
    p.text_right("‹", x - 10.0, cy + 7.0, ty::ROW, arrows, false);
    let left_arrow = Rect::new(x - 10.0 - aw, cy - 10.0, aw, 20.0);
    (left_arrow, right_arrow)
}

/// A slider: its value text right-aligned, a 120 px track with the knob at `f` (0..1) left of it.
pub(crate) fn slider(
    p: &mut Painter,
    right: f32,
    cy: f32,
    label: &str,
    f: f32,
    default: Option<f32>,
    color: Rgba,
    on_accent: bool,
) -> (Rect, f32) {
    let shown: Line<32> = Line::format(format_args!("{label}")).fr();
    let tw = p.measure(shown.as_str(), ty::BODY, true);
    let value_x = right - tw.max(64.0);
    p.text(shown.as_str(), value_x, cy + 6.0, ty::BODY, color, true);
    let w = 120.0;
    let x = value_x - 16.0 - w;
    let f = f.clamp(0.0, 1.0);
    let track = Rect::new(x, cy - 2.0, w, 4.0);
    let (rail, fill, knob, tick) = if on_accent {
        (faded(WHITE, 0.3), WHITE, WHITE, faded(WHITE, 0.6))
    } else {
        (vd::SURFACE_3, vd::ACCENT, vd::TEXT, vd::TEXT_FAINT)
    };
    p.rect(track, rail, vd::RADIUS_PILL);
    p.rect(Rect::new(x, cy - 2.0, w * f, 4.0), fill, vd::RADIUS_PILL);
    if let Some(d) = default {
        p.rect(Rect::new(x + w * d.clamp(0.0, 1.0) - 1.0, cy - 7.0, 2.0, 14.0), tick, 1.0);
    }
    let kx = x + w * f;
    p.rect(Rect::new(kx - 7.0, cy - 7.0, 14.0, 14.0), knob, vd::RADIUS_PILL);
    (track, kx)
}

/// Top of bindings row `i` (design px from the key rows' top), with a group header before each group's first row.
pub fn bind_row_top(rows: &[Option<BindingRow>], i: usize) -> f32 {
    let mut y = 0.0;
    let mut prev: Option<BindGroup> = None;
    for row in rows.iter().take(i + 1).flatten() {
        if prev != Some(row.group) {
            prev = Some(row.group);
            y += BIND_HEADER_H;
        }
        if rows.get(i).is_some_and(|r| r.as_ref().is_some_and(|r| core::ptr::eq(r, row))) {
            return y;
        }
        y += ROW_H;
    }
    y
}

/// The height of the sensitivity block, the key rows and their group headers (the footer is pinned).
pub fn bind_content_h(rows: &[Option<BindingRow>]) -> f32 {
    let n = rows.iter().take_while(|r| r.is_some()).count();
    let body = if n == 0 { 0.0 } else { bind_row_top(rows, n - 1) + ROW_H };
    BIND_SENS_BLOCK_H + body
}

/// How far the bindings list scrolls so the focused element (at `focus_y` from the content's top) shows whole.
pub fn bind_scroll(focus_y: f32, content_h: f32, view_h: f32) -> f32 {
    let max = (content_h - view_h).max(0.0);
    (focus_y + ROW_H + BIND_HEADER_H - view_h).clamp(0.0, max)
}

fn bindings_screen(
    p: &mut Painter,
    v: &View,
    rows: &[Option<BindingRow>],
    panel: Rect,
    x: f32,
    right: f32,
    prompt_top: f32,
) {
    use crate::shell::BIND_SENS_ROWS;
    let inner = right - x;
    let n = rows.len().min(v.bind_len);
    let rows = &rows[..n];
    let blurb_h = BLURB_H;
    let blurb_y = prompt_top - GAP - blurb_h;
    // The footer row (Retour | Réinitialiser) is pinned above the blurb.
    let footer_top = blurb_y - GAP - ROW_H;
    let view_h = footer_top - GAP - BIND_TOP;
    let clip = Rect::new(panel.x, BIND_TOP - 4.0, panel.w, view_h + 4.0);
    let content_h = bind_content_h(rows);
    let scroll = bind_scroll(v.focus_y, content_h, view_h);
    let capture = v.capture.filter(|&(row, _)| row < n);
    let back_slot = BIND_SENS_ROWS + n;

    p.push_clip(clip);
    // The two sensitivity sliders.
    for (k, which) in Sensitivity::ALL.iter().enumerate() {
        let rect = row_rect(x, right, BIND_TOP, k, scroll);
        let focused = v.focused_slot(k);
        let hovered = v.sheet_open && v.hover == Some(k);
        row_plate(p, rect, focused, hovered, k + 1 < BIND_SENS_ROWS && !v.focused_slot(k + 1) && v.hover != Some(k + 1));
        let ink = if focused { WHITE } else { vd::TEXT };
        let cy = rect.y + rect.h * 0.5;
        p.text(which.label(), rect.x + ROW_INSET, cy + 7.0, ty::ROW, ink, false);
        let node_id = node::BIND_SENS_BASE + k as u32;
        p.hit(node_id, Part::Label, rect);
        match v.sens[k] {
            Some(value) => {
                let (lo, hi) = which.range();
                let f = (value - lo) / (hi - lo);
                let text: Line<16> = Line::format(format_args!("{value:.2}"));
                let (track, knob_x) = slider(p, rect.right() - ROW_INSET, cy, text.as_str(), f, None, ink, focused);
                let left = track.x - ARROW_PAD;
                let end = track.right() + ARROW_PAD;
                p.hit(node_id, Part::StepLeft, Rect::new(left, rect.y, knob_x - left, rect.h));
                p.hit(node_id, Part::StepRight, Rect::new(knob_x, rect.y, end - knob_x, rect.h));
            }
            None => {
                p.text_right("Indisponible", rect.right() - ROW_INSET, cy + 6.0, ty::BODY, if focused { faded(WHITE, 0.7) } else { vd::TEXT_TERTIARY }, false);
            }
        }
    }
    let keys_top = BIND_TOP + BIND_SENS_BLOCK_H;
    let mut prev: Option<BindGroup> = None;
    for (i, row) in rows.iter().enumerate() {
        let Some(row) = row else { break };
        let slot = i + BIND_SENS_ROWS;
        let top = keys_top + bind_row_top(rows, i) - scroll;
        if prev != Some(row.group) {
            prev = Some(row.group);
            let hy = top - BIND_HEADER_H;
            if hy + BIND_HEADER_H >= clip.y && hy <= clip.bottom() {
                p.text(row.group.label(), x, hy + 36.0, ty::SECTION, vd::TEXT, false);
            }
        }
        if top + ROW_H < clip.y || top > clip.bottom() {
            continue;
        }
        let rect = Rect::new(x - ROW_INSET, top, inner + 2.0 * ROW_INSET, ROW_H - 2.0);
        let focused = v.focused_slot(slot);
        let hovered = v.sheet_open && v.hover == Some(slot);
        let next_header = rows.get(i + 1).and_then(|r| r.as_ref()).is_some_and(|r| r.group != row.group);
        let rule = i + 1 < n && !next_header && !v.focused_slot(slot + 1) && v.hover != Some(slot + 1);
        row_plate(p, rect, focused, hovered, rule);
        let ink = if focused { WHITE } else { vd::TEXT };
        let cy = top + rect.h * 0.5;
        let unbound = row
            .keys
            .iter()
            .take(usize::from(row.slots()))
            .all(|k| k.as_str().is_empty() || k.as_str() == "—");
        p.text(row.label.as_str(), x, cy + 7.0, ty::ROW, ink, false);
        let node_row = node::BIND_ROW_BASE + i as u32;
        p.hit(node_row, Part::Label, rect);
        // Keycaps, secondary at the right edge, primary left of it.
        let mut edge = right;
        for slot_k in (0..row.slots()).rev() {
            let text = row.keys[usize::from(slot_k)].as_str();
            let text = if text.is_empty() { "—" } else { text };
            let capturing = capture == Some((i, slot_k));
            let focus_slot = focused && v.bind_slot == slot_k;
            let shown = if capturing { "…" } else { text };
            let w = (p.measure(shown, ty::KEYCAP, false) + 20.0).max(56.0);
            let r = Rect::new(edge - w, cy - 13.0, w, 26.0);
            let plate = if focused { faded(WHITE, 0.18) } else { vd::SURFACE_3 };
            p.rect(r, plate, vd::RADIUS_XS);
            if capturing {
                p.rect(r, if focused { faded(WHITE, 0.35) } else { vd::FOCUS_FILL }, vd::RADIUS_XS);
            }
            if capturing || focus_slot {
                p.border(r, if focused { WHITE } else { vd::ACCENT }, 2.0, vd::RADIUS_XS, None);
            } else {
                p.border(r, if focused { faded(WHITE, 0.4) } else { vd::EDGE }, 1.0, vd::RADIUS_XS, None);
            }
            let key_ink = if focused || capturing {
                WHITE
            } else if text == "—" {
                if unbound { vd::BAD } else { vd::TEXT_DIM }
            } else {
                vd::TEXT
            };
            p.text_center(shown, r.x + r.w * 0.5, cy + 4.0, ty::KEYCAP, key_ink);
            p.hit(
                node::BIND_KEY_BASE + 2 * i as u32 + u32::from(slot_k),
                Part::Button,
                Rect::new(r.x - 4.0, rect.y, r.w + 8.0, rect.h),
            );
            edge = r.x - 8.0;
        }
    }
    p.pop_clip();
    scrollbar(p, panel, clip, content_h, scroll);

    // The pinned footer: Retour on the left half, Réinitialiser on the right.
    let full_w = inner + 2.0 * ROW_INSET;
    let half = (full_w - GAP) * 0.5;
    for (k, (label, node_id)) in [(BACK_LABEL, node::BIND_BACK), (RESET_LABEL, node::BIND_RESET)].into_iter().enumerate() {
        let slot = back_slot + k;
        let rect = Rect::new(x - ROW_INSET + k as f32 * (half + GAP), footer_top, half, ROW_H - ROW_GAP);
        let focused = v.focused_slot(slot);
        if focused {
            focus_fill(p, rect);
        } else {
            p.rect(rect, vd::SURFACE_1, vd::RADIUS_XS);
            p.border(rect, vd::EDGE, 1.0, vd::RADIUS_XS, None);
        }
        let ink = if focused { WHITE } else { vd::TEXT };
        p.text_center(label, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5 + 7.0, ty::ROW, ink);
        p.hit(node_id, Part::Button, rect);
    }

    // Blurb: the capture hint while capturing, else the focused (or hovered) element's about text.
    let card = Rect::new(x - ROW_INSET, blurb_y, inner + 2.0 * ROW_INSET, blurb_h);
    let explained_slot = v.hover.filter(|_| capture.is_none()).or(Some(v.focus));
    match (capture, explained_slot) {
        (Some((row, _)), _) => {
            let head: Line<64> = match rows.get(row).copied().flatten() {
                Some(r) if !r.label.as_str().is_empty() => {
                    Line::format(format_args!("{} : capture…", r.label.as_str()))
                }
                _ => Line::format(format_args!("Capture…")),
            };
            blurb_lines(p, head.as_str(), &CAPTURE_HINT, card);
        }
        (None, Some(slot)) if slot < BIND_SENS_ROWS => {
            let lines = match Sensitivity::ALL[slot] {
                Sensitivity::Look => ["Vitesse de la caméra à la souris, de 0,10 à 5,00.", "Prend effet tout de suite et reste enregistrée."],
                Sensitivity::Aim => ["Vitesse de la souris en visée, de 0,10 à 3,00.", "Un multiplicateur de la sensibilité souris."],
            };
            blurb_lines(p, Sensitivity::ALL[slot].label(), &lines, card);
        }
        (None, Some(slot)) if slot == back_slot => {
            blurb_lines(p, BACK_LABEL, &["Revient à l'onglet Commandes."], card);
        }
        (None, Some(slot)) if slot == back_slot + 1 => {
            blurb_lines(p, RESET_LABEL, &["Remet toutes les touches du préréglage en place.", "Les touches personnalisées sont perdues."], card);
        }
        (None, Some(slot)) => match slot.checked_sub(BIND_SENS_ROWS).and_then(|i| rows.get(i).copied().flatten()) {
            Some(row) => {
                p.rect(Rect::new(card.x, card.y, card.w, 1.0), vd::SURFACE_3, 0.0);
                p.push_clip(card);
                let bx = card.x + ROW_INSET;
                p.text(row.label.as_str(), bx, card.y + 30.0, ty::LABEL, vd::TEXT, false);
                p.wrap(row.about.as_str(), bx, card.y + 54.0, card.w - 2.0 * ROW_INSET, ty::HINT, vd::TEXT_DIM);
                p.pop_clip();
            }
            None if n == 0 => blurb_lines(p, "Aucune action à lier sur cette version.", &[], card),
            None => {}
        },
        (None, None) => {}
    }
}

fn conflict_card(p: &mut Painter, v: &View, r: Rect) {
    let Some((feature, status)) = v.truth.first() else {
        return;
    };
    let blocked = matches!(status, Status::Blocked { .. });
    let (tone, text_tone, verb) = if blocked {
        (vd::STATUS_DANGER, vd::STATUS_DANGER_TEXT, "bloqué")
    } else {
        (vd::STATUS_WARNING, vd::STATUS_WARNING, "ajusté")
    };
    p.rect(r, faded(vd::SURFACE_VOID, 0.55), vd::RADIUS_M);
    p.rect(r, faded(tone, 0.10), vd::RADIUS_M);
    p.border(r, faded(tone, 0.55), 1.0, vd::RADIUS_M, None);
    octagon(p, r.x + 18.0, r.y + 30.0, 24.0);
    let more = v.truth.count().saturating_sub(1);
    let title: Line<80> = if more > 0 {
        Line::format(format_args!("{} {verb} · +{more} de plus", feature.title()))
    } else {
        Line::format(format_args!("{} {verb}", feature.title()))
    };
    p.text(
        title.as_str(),
        r.x + 54.0,
        r.y + 36.0,
        ty::LABEL,
        text_tone,
        false,
    );
    let why_x = r.x + 54.0;
    let ww = p.text(
        "Pourquoi ?",
        why_x,
        r.y + 72.0,
        ty::LABEL,
        vd::TEXT_PRIMARY,
        false,
    );
    p.push_clip(Rect::new(why_x + ww + 8.0, r.y, r.right() - why_x - ww - 16.0, r.h));
    p.text(
        status.reason(),
        why_x + ww + 8.0,
        r.y + 72.0,
        ty::CAPTION,
        vd::TEXT_SECONDARY,
        false,
    );
    p.pop_clip();
    if v.truth.first_fix().is_none() {
        return;
    }

    let label = "Corriger";
    let lw = p.measure(label, ty::LABEL, false);
    let pill = Rect::new(r.right() - 16.0 - lw - 32.0, r.y + 12.0, lw + 32.0, 36.0);
    p.border(
        pill,
        faded(vd::ACCENT_CYAN, 0.0),
        1.0,
        vd::RADIUS_PILL,
        Some((faded(vd::ACCENT_CYAN, 0.45), 10.0)),
    );
    p.rect(pill, vd::ACCENT_CYAN, vd::RADIUS_PILL);
    p.text(
        label,
        pill.x + 16.0,
        pill.y + 24.0,
        ty::LABEL,
        vd::ON_ACCENT,
        false,
    );
    let gw = glyph_width(p, v.device, Cue::Fix);
    let gx = pill.x - 10.0 - gw;
    glyph(p, v.device, Cue::Fix, Screen::Settings, gx, pill.y + 18.0);
    p.hit(
        node::FIX,
        Part::Button,
        Rect::new(
            gx - 4.0,
            pill.y - 4.0,
            pill.right() - gx + 8.0,
            pill.h + 8.0,
        ),
    );
}

fn restart_banner(p: &mut Painter, v: &View, r: Rect) {
    p.rect(r, faded(vd::SURFACE_VOID, 0.62), vd::RADIUS_M);
    p.rect(r, faded(vd::STATUS_WARNING, 0.09), vd::RADIUS_M);
    p.border(r, faded(vd::STATUS_WARNING, 0.55), 1.0, vd::RADIUS_M, None);
    p.restart_icon(r.x + 30.0, r.y + 30.0, 11.0, vd::STATUS_WARNING);
    let (head, tail) = restart_banner_lines(v.pending.count());
    let x = r.x + 56.0;
    p.text(
        head.as_str(),
        x,
        r.y + 32.0,
        ty::LABEL,
        vd::TEXT_PRIMARY,
        false,
    );
    let (lead, link) = tail.split_at(tail.len() - RESTART_LATER.len());
    let lw = p.text(lead, x, r.y + 58.0, ty::CAPTION, vd::TEXT_SECONDARY, false);
    let lx = x + lw;
    let kw = p.text(link, lx, r.y + 58.0, ty::CAPTION, vd::FOCUS_RING, false);
    p.rect(Rect::new(lx, r.y + 62.0, kw, 1.5), vd::FOCUS_RING, 0.0);
    let link_r = Rect::new(lx - 8.0, r.y + 40.0, kw + 16.0, 30.0);
    if v.sheet_open && v.focus == v.footer_slot_base {
        p.border(link_r, vd::FOCUS_RING, 2.0, vd::RADIUS_S, None);
    }
    p.hit(node::LATER, Part::Button, link_r);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Change,
    Back,
    Fix,
    Mode,
    Tabs,
}

const CUES: [Cue; 5] = [Cue::Change, Cue::Back, Cue::Tabs, Cue::Fix, Cue::Mode];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    A,
    B,
    X,
    Y,
    Cross,
    Circle,
    Square,
    Triangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    Face(Face),
    Caps(&'static str, Option<&'static str>),
}

fn glyph_for(device: Device, cue: Cue) -> Glyph {
    glyph_for_screen(device, cue, Screen::Settings)
}

/// The keyboard keys differ on the binding panel: Suppr clears a slot and R
/// resets the table, where the settings screen uses X and M.
fn glyph_for_screen(device: Device, cue: Cue, screen: Screen) -> Glyph {
    match (device, cue, screen) {
        (Device::Keyboard, Cue::Fix, Screen::Bindings) => return Glyph::Caps("Suppr", None),
        (Device::Keyboard, Cue::Mode, Screen::Bindings) => return Glyph::Caps("R", None),
        _ => {}
    }
    match (device, cue) {
        (Device::Xbox, Cue::Change) => Glyph::Face(Face::A),
        (Device::Xbox, Cue::Back) => Glyph::Face(Face::B),
        (Device::Xbox, Cue::Fix) => Glyph::Face(Face::X),
        (Device::Xbox, Cue::Mode) => Glyph::Face(Face::Y),
        (Device::Xbox, Cue::Tabs) => Glyph::Caps("LB", Some("RB")),
        (Device::PlayStation, Cue::Change) => Glyph::Face(Face::Cross),
        (Device::PlayStation, Cue::Back) => Glyph::Face(Face::Circle),
        (Device::PlayStation, Cue::Fix) => Glyph::Face(Face::Square),
        (Device::PlayStation, Cue::Mode) => Glyph::Face(Face::Triangle),
        (Device::PlayStation, Cue::Tabs) => Glyph::Caps("L1", Some("R1")),
        (Device::Keyboard, Cue::Change) => Glyph::Caps("Entrée", None),
        (Device::Keyboard, Cue::Back) => Glyph::Caps("Échap", None),
        (Device::Keyboard, Cue::Fix) => Glyph::Caps("X", None),
        (Device::Keyboard, Cue::Mode) => Glyph::Caps("M", None),
        (Device::Keyboard, Cue::Tabs) => Glyph::Caps("Q/E", None),
    }
}

const FACE: f32 = 24.0;

/// A keycap of the prompt bar: a surface_3 plate with the key at 15 bold; returns its width.
pub(crate) fn prompt_keycap(p: &mut Painter, label: &str, x: f32, cy: f32) -> f32 {
    let tw = p.measure(label, PROMPT_KEY_TYPE, false);
    let w = (tw + 16.0).max(28.0);
    let r = Rect::new(x, cy - 13.0, w, 26.0);
    p.rect(r, vd::SURFACE_3, vd::RADIUS_XS);
    p.border(r, vd::EDGE, 1.0, vd::RADIUS_XS, None);
    p.text_center(label, x + w * 0.5, cy + 5.0, PROMPT_KEY_TYPE, vd::TEXT);
    w
}

fn caps_width(p: &mut Painter, label: &str) -> f32 {
    (p.measure(label, PROMPT_KEY_TYPE, false) + 16.0).max(28.0)
}

fn glyph_width(p: &mut Painter, device: Device, cue: Cue) -> f32 {
    match glyph_for(device, cue) {
        Glyph::Face(_) => FACE,
        Glyph::Caps(a, None) => caps_width(p, a),
        Glyph::Caps(a, Some(b)) => caps_width(p, a) + 4.0 + caps_width(p, b),
    }
}

fn glyph(p: &mut Painter, device: Device, cue: Cue, screen: Screen, x: f32, cy: f32) -> f32 {
    match glyph_for_screen(device, cue, screen) {
        Glyph::Face(f) => {
            face(p, f, x, cy);
            FACE
        }
        Glyph::Caps(a, second) => {
            let mut w = prompt_keycap(p, a, x, cy);
            if let Some(b) = second {
                w += 4.0 + prompt_keycap(p, b, x + w + 4.0, cy);
            }
            w
        }
    }
}

/// A keycap or a pad face for an arbitrary key name, as the benchmark screens prompt (`Haut/Bas`).
pub(crate) fn prompt_glyph(p: &mut Painter, device: Device, keyboard: &str, pad: Option<Cue>, x: f32, cy: f32) -> f32 {
    match (device, pad) {
        (Device::Keyboard, _) | (_, None) => prompt_keycap(p, keyboard, x, cy),
        (device, Some(cue)) => glyph(p, device, cue, Screen::Settings, x, cy),
    }
}

fn face(p: &mut Painter, f: Face, x: f32, cy: f32) {
    let r = Rect::new(x, cy - FACE * 0.5, FACE, FACE);
    let (cx, s) = (x + FACE * 0.5, FACE * 0.22);
    let letter = |p: &mut Painter, fill: Rgba, c: &str| {
        p.rect(r, fill, vd::RADIUS_PILL);
        p.text_center(c, cx, cy + 5.0, ty::OVERLINE, vd::ON_ACCENT);
    };
    match f {
        Face::A => letter(p, vd::STATUS_SUCCESS, "A"),
        Face::B => letter(p, vd::STATUS_DANGER_TEXT, "B"),
        Face::X => letter(p, vd::STATUS_INFO, "X"),
        Face::Y => letter(p, vd::STATUS_WARNING, "Y"),
        _ => {
            p.rect(r, vd::SURFACE_HOVER, vd::RADIUS_PILL);
            p.border(r, vd::BORDER_CONTROL, 1.0, vd::RADIUS_PILL, None);
            match f {
                Face::Cross => {
                    p.segment([cx - s, cy - s], [cx + s, cy + s], 2.0, vd::STATUS_INFO);
                    p.segment([cx - s, cy + s], [cx + s, cy - s], 2.0, vd::STATUS_INFO);
                }
                Face::Circle => p.border(
                    Rect::new(cx - s, cy - s, s * 2.0, s * 2.0),
                    vd::STATUS_DANGER_TEXT,
                    2.0,
                    vd::RADIUS_PILL,
                    None,
                ),
                Face::Square => p.border(
                    Rect::new(cx - s, cy - s, s * 2.0, s * 2.0),
                    vd::ACCENT_MAGENTA,
                    2.0,
                    1.0,
                    None,
                ),
                _ => {
                    let (a, b, c) = (
                        [cx, cy - s * 1.1],
                        [cx + s * 1.1, cy + s * 0.8],
                        [cx - s * 1.1, cy + s * 0.8],
                    );
                    for (u, w) in [(a, b), (b, c), (c, a)] {
                        p.segment(u, w, 2.0, vd::STATUS_SUCCESS);
                    }
                }
            }
        }
    }
}

fn cue_label(v: &View, cue: Cue) -> &'static str {
    if v.screen == Screen::Bindings {
        return match cue {
            Cue::Change => "Capturer",
            Cue::Back => "Retour",
            Cue::Fix => "Effacer",
            Cue::Mode => "Réinit.",
            Cue::Tabs => "",
        };
    }
    match cue {
        Cue::Change => "Choisir",
        Cue::Back => "Fermer",
        Cue::Fix if v.truth.first_fix().is_none() && v.undo_live => "Annuler",
        Cue::Fix => "Corriger",
        Cue::Mode => "Mode",
        Cue::Tabs => "Onglets",
    }
}

/// One `keycap action` pair of a prompt bar; returns the width used.
pub(crate) fn prompt_item(p: &mut Painter, glyph_w: f32, label: &str, x: f32, cy: f32) -> f32 {
    let lw = p.text(label, x + glyph_w + 8.0, cy + 5.0, PROMPT_TYPE, vd::TEXT, false);
    glyph_w + 8.0 + lw + 24.0
}

/// The bar itself: surface_2, a hairline on top.
pub(crate) fn prompt_plate(p: &mut Painter, r: Rect) {
    p.rect(r, vd::SURFACE_2, 0.0);
    p.rect(Rect::new(r.x, r.y, r.w, 1.0), vd::EDGE, 0.0);
}

/// The panel's prompt bar: the cues as keycaps and French action words, or the exit confirmation.
fn prompt_bar(p: &mut Painter, v: &View, r: Rect) {
    prompt_plate(p, r);
    let cy = r.y + r.h * 0.5;
    let mut x = r.x + PANEL_PAD + ROW_INSET;
    if v.exit_confirm {
        p.text(EXIT_CONFIRM_LABEL, x, cy + 5.0, PROMPT_TYPE, vd::WARN, false);
        return;
    }
    p.push_clip(r);
    for cue in CUES {
        if v.screen == Screen::Settings
            && cue == Cue::Fix
            && v.truth.first_fix().is_none()
            && !v.undo_live
        {
            continue;
        }
        if v.screen == Screen::Bindings && cue == Cue::Tabs {
            continue;
        }
        let gw = glyph(p, v.device, cue, v.screen, x, cy);
        x += prompt_item(p, gw, cue_label(v, cue), x, cy);
    }
    p.pop_clip();
}

pub fn rate_line_with_status(stats: &PerfStats, status: &PerfStatus) -> Line<96> {
    use core::fmt::Write;
    let mut line = if stats.samples == 0 {
        Line::format(format_args!("-- FPS | -- ms"))
    } else if let Some((base, out)) = base_and_output_fps(stats, status) {
        Line::format(format_args!(
            "{:.0}->{:.0} FPS ({}x) | {:.1} ms",
            base, out, status.fg_factor, stats.frame_ms
        ))
    } else {
        Line::format(format_args!(
            "{:.0} FPS | {:.1} ms",
            stats.fps, stats.frame_ms
        ))
    };
    let (used, total) = (status.vram_used_gb, status.vram_total_gb);
    if used.is_finite() && used >= 0.0 && total.is_finite() && total > 0.0 {
        let whole = total.round();
        let _ = if (total - whole).abs() < 0.05 {
            write!(line, " | VRAM {used:.1}/{whole:.0}G")
        } else {
            write!(line, " | VRAM {used:.1}/{total:.1}G")
        };
    }
    let ram = status.ram_used_gb;
    if ram.is_finite() && ram > 0.0 {
        let _ = write!(line, " | RAM {ram:.1}G");
    }
    line
}

fn rate_line(stats: &PerfStats) -> Line<40> {
    if stats.samples == 0 {
        Line::format(format_args!("-- FPS · -- ms"))
    } else {
        Line::format(format_args!(
            "{:.0} FPS · {:.1} ms",
            stats.fps, stats.frame_ms
        ))
    }
}

fn hud_specs_line(status: &PerfStatus) -> Option<&str> {
    let specs = status.specs.as_str();
    (!specs.is_empty()).then_some(specs)
}

fn hud_layout(
    p: &mut Painter,
    v: &View,
    rate: &str,
    specs: Option<&str>,
    details: &[Line<128>],
) -> Rect {
    let (fps, ms) = hud_compact_text(v);
    let unit = if v.stats.samples == 0 { "" } else { "FPS" };
    let fps_w = p.measure(fps.as_str(), ty::SECTION, true)
        + 5.0
        + p.measure(unit, ty::CAPTION, false)
        + 10.0
        + p.measure(ms.as_str(), ty::CAPTION, true);
    let mut base = fps_w.max(HUD_COMPACT_W - 24.0);
    let _ = rate;
    if let Some(specs) = specs {
        base = base.max(p.measure(specs, ty::CAPTION, true));
    }
    let detail = details
        .iter()
        .fold(base.max(HUD_EXPANDED_W - 24.0), |width, line| {
            width.max(p.measure(line.as_str(), ty::CAPTION, true))
        });
    let morph = v.hud_morph.clamp(0.0, 1.0);
    let w = (lerp(base, detail, morph) + 24.0).min(p.full_w() - 2.0 * HUD_MARGIN);
    let compact_h = HUD_COMPACT_H + if specs.is_some() { HUD_DETAIL_ROW_H } else { 0.0 };
    let h = compact_h + hud_expanded_extra_h(v, details.len()) * morph;
    // The free area is the game, right of the panel; it shrinks no further than the card.
    let sheet_w = v.sheet_visible_w(p.full_w());
    let avail_w = (p.full_w() - sheet_w).max(w + 2.0 * HUD_MARGIN);
    let left = p.full_w() - avail_w;
    let x = if v.status.hud_corner.is_center() {
        left + ((avail_w - w) * 0.5).max(HUD_MARGIN)
    } else if v.status.hud_corner.is_right() {
        (p.full_w() - HUD_MARGIN - w).max(left + HUD_MARGIN)
    } else {
        left + HUD_MARGIN
    };
    let y = if v.status.hud_corner.is_bottom() {
        (p.full_h() - HUD_MARGIN - h).max(HUD_MARGIN)
    } else {
        HUD_MARGIN
    };
    Rect::new(x, y, w, h)
}

/// The detail rows, the VRAM bar and the pipelines line the expanded card adds under the compact one.
fn hud_expanded_extra_h(v: &View, details: usize) -> f32 {
    let mut h = details as f32 * HUD_DETAIL_ROW_H;
    if hud_vram(v).is_some() {
        h += HUD_VRAM_H;
    }
    if hud_pipelines(v).is_some() {
        h += HUD_DETAIL_ROW_H;
    }
    h + 6.0
}

/// VRAM used and budget in GB, when the host has a reading.
fn hud_vram(v: &View) -> Option<(f32, f32)> {
    let (used, total) = (v.status.vram_used_gb, v.status.vram_total_gb);
    (used.is_finite() && used >= 0.0 && total.is_finite() && total > 0.0).then_some((used, total))
}

/// Pipelines being made right now, while the prewarm is still running.
fn hud_pipelines(v: &View) -> Option<(u64, u64)> {
    let w = v.prewarm?;
    (w.of > 0 && w.made < w.of).then_some((w.made, w.of))
}

/// The compact card's big number ("76" or "66→131") and its frame-time caption.
fn hud_compact_text(v: &View) -> (Line<24>, Line<24>) {
    if v.stats.samples == 0 {
        return (
            Line::format(format_args!("--")),
            Line::format(format_args!("-- ms")),
        );
    }
    let fps = match base_and_output_fps(&v.stats, &v.status) {
        Some((base, out)) => Line::format(format_args!("{base:.0}→{out:.0}")),
        None => Line::format(format_args!("{:.0}", v.stats.fps)),
    };
    (
        fps,
        Line::format(format_args!("{:.1} ms", v.stats.frame_ms)).fr(),
    )
}

/// Whether the 1 % low has fallen under half the average.
fn hud_unsteady(stats: &PerfStats) -> bool {
    stats.samples > 0
        && stats.low1_fps.is_finite()
        && stats.low1_fps > 0.0
        && stats.low1_fps < stats.fps * 0.5
}

fn timing_line(gpu_ms: Option<f32>, cpu_ms: f32) -> Option<Line<128>> {
    let gpu = gpu_ms.filter(|ms| ms.is_finite() && *ms >= 0.0);
    let cpu = (cpu_ms.is_finite() && cpu_ms > 0.0).then_some(cpu_ms);
    match (gpu, cpu) {
        (Some(g), Some(c)) => Some(Line::format(format_args!("GPU  {g:.1} ms  |  CPU  {c:.1} ms")).fr()),
        (Some(g), None) => Some(Line::format(format_args!("GPU  {g:.1} ms")).fr()),
        (None, Some(c)) => Some(Line::format(format_args!("CPU  {c:.1} ms")).fr()),
        (None, None) => None,
    }
}

fn hud_details(v: &View) -> ([Line<128>; 4], usize) {
    let status = &v.status;
    let low_line = if let Some((base, out)) = base_and_output_low1_fps(&v.stats, status) {
        Line::format(format_args!("1 % low  {base:.0}->{out:.0} FPS"))
    } else if v.stats.low1_fps.is_finite() && v.stats.low1_fps > 0.0 {
        Line::format(format_args!("1 % low  {:.0} FPS", v.stats.low1_fps))
    } else {
        Line::format(format_args!("1 % low  --"))
    };
    let (fg, _) = fg_line(status);
    let upscaler = if status.upscaler.is_empty() { "Natif" } else { status.upscaler };
    let mut rows = [Line::new(); 4];
    let mut len = 0;
    rows[len] = low_line;
    len += 1;
    if let Some(timing) = timing_line(v.stats.gpu_ms, v.stats.cpu_ms) {
        rows[len] = timing;
        len += 1;
    }
    rows[len] = Line::format(format_args!("{upscaler}  |  {}", fg.as_str()));
    len += 1;
    let commit = status.commit_gb;
    if commit.is_finite() && commit > 0.0 {
        rows[len] = Line::format(format_args!("Mémoire engagée  {commit:.1} Go")).fr();
        len += 1;
    }
    (rows, len)
}

fn chip(p: &mut Painter, x: f32, y: f32, label: &str, fill: Option<Rgba>) -> f32 {
    let w = p.measure(label, ty::OVERLINE, false) + 20.0;
    let r = Rect::new(x, y, w, 24.0);
    match fill {
        Some(c) => p.rect(r, c, vd::RADIUS_PILL),
        None => p.gradient(r, vd::SUNSET_STOPS, vd::SUNSET_ANGLE_DEG, vd::RADIUS_PILL),
    }
    p.text(
        label,
        x + 10.0,
        y + 17.0,
        ty::OVERLINE,
        vd::ON_ACCENT,
        false,
    );
    w
}

struct Chips {
    fg: Line<24>,
    items: [(&'static str, Option<Rgba>); 3],
    len: usize,
}

fn chips(s: &PerfStatus) -> Chips {
    let name = if s.fg_name.is_empty() {
        "FG"
    } else {
        s.fg_name
    };
    let fg = if s.fg == FgHealth::Off {
        Line::new()
    } else {
        Line::format(format_args!("{name} {}×", s.fg_factor))
    };
    let mut out = Chips {
        fg,
        items: [("", None); 3],
        len: 0,
    };
    let mut push = |label: &'static str, c: Rgba| {
        out.items[out.len] = (label, Some(c));
        out.len += 1;
    };
    if !s.upscaler.is_empty() {
        push(s.upscaler, vd::ACCENT_CYAN);
    }
    if s.rt {
        push("RT", vd::STATUS_EXPERIMENTAL);
    }
    if s.hdr {
        push("HDR", vd::STATUS_INFO);
    }
    out
}

fn chips_width(p: &mut Painter, c: &Chips) -> f32 {
    let mut w = 0.0;
    if !c.fg.as_str().is_empty() {
        w += p.measure(c.fg.as_str(), ty::OVERLINE, false) + 26.0;
    }
    for (label, _) in &c.items[..c.len] {
        w += p.measure(label, ty::OVERLINE, false) + 26.0;
    }
    (w - 6.0).max(0.0)
}

fn draw_chips(p: &mut Painter, c: &Chips, x: f32, y: f32) {
    let mut cx = x;
    if !c.fg.as_str().is_empty() {
        cx += chip(p, cx, y, c.fg.as_str(), None) + 6.0;
    }
    for (label, fill) in &c.items[..c.len] {
        cx += chip(p, cx, y, label, *fill) + 6.0;
    }
}

fn health_color(fps: f32) -> Rgba {
    if fps >= 58.0 {
        vd::STATUS_SUCCESS
    } else if fps >= 40.0 {
        vd::STATUS_WARNING
    } else {
        vd::ACCENT_CORAL
    }
}

fn is_classic_hud(v: &View) -> bool {
    v.settings.get(SettingId::PerfOverlayStyle) == value::PERF_STYLE_CLASSIC
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::new(
        lerp(a.x, b.x, t),
        lerp(a.y, b.y, t),
        lerp(a.w, b.w, t),
        lerp(a.h, b.h, t),
    )
}

fn classic_rate_line(v: &View) -> Line<64> {
    if let Some((raw, presented)) = base_and_output_fps(&v.stats, &v.status) {
        Line::format(format_args!(
            "{raw:.0}->{presented:.0} FPS · {:.1} ms",
            v.stats.frame_ms
        ))
    } else {
        Line::format(format_args!("{}", rate_line(&v.stats).as_str()))
    }
}

fn classic_fps(v: &View) -> Line<32> {
    if let Some((raw, presented)) = base_and_output_fps(&v.stats, &v.status) {
        Line::format(format_args!("{raw:.0}->{presented:.0}"))
    } else if v.stats.samples == 0 {
        Line::format(format_args!("--"))
    } else {
        Line::format(format_args!("{:.0}", v.stats.fps))
    }
}

fn classic_hud_frames(p: &mut Painter, v: &View) -> (Rect, Rect) {
    let margin = CLASSIC_HUD_MARGIN;
    let corner = v.status.hud_corner;
    // The free area is the game, right of the panel.
    let full_w = p.full_w();
    let available = full_w - v.sheet_visible_w(full_w);
    let left = full_w - available;
    let width_limit = (available - 2.0 * margin).max(1.0);
    let full_h = p.full_h();
    let bottom = corner.is_bottom();
    let drop = (1.0 - v.hud_vis) * if bottom { 14.0 } else { -14.0 } * v.motion();
    let frame = |w: f32, h: f32| {
        let w = w.min(width_limit);
        let x = if corner.is_center() {
            left + ((available - w) * 0.5).max(margin)
        } else if corner.is_right() {
            (full_w - margin - w).max(left + margin)
        } else {
            left + margin
        };
        let y = if bottom {
            (full_h - margin - h).max(margin)
        } else {
            margin
        };
        Rect::new(x, y + drop, w, h)
    };
    let rate = classic_rate_line(v);
    let rate_w = p.measure(rate.as_str(), ty::LABEL, true);
    let cw = chips_width(p, &chips(&v.status));
    let compact_w = 18.0 + 8.0 + 10.0 + rate_w + if cw > 0.0 { 16.0 + cw } else { 0.0 } + 12.0;
    (
        frame(compact_w, CLASSIC_HUD_COMPACT_H),
        frame(CLASSIC_HUD_EXPANDED_W, CLASSIC_HUD_EXPANDED_H),
    )
}

fn classic_specs_rect(v: &View, hud: Rect) -> Rect {
    let y = if v.status.hud_corner.is_bottom() {
        hud.y - CLASSIC_SPEC_GAP - CLASSIC_SPEC_H
    } else {
        hud.bottom() + CLASSIC_SPEC_GAP
    };
    Rect::new(hud.x, y, hud.w, CLASSIC_SPEC_H)
}

fn classic_hud_footprint(p: &mut Painter, v: &View) -> Rect {
    let (compact, expanded) = classic_hud_frames(p, v);
    let hud = lerp_rect(compact, expanded, v.hud_morph.clamp(0.0, 1.0));
    if hud_specs_line(&v.status).is_some() {
        let specs = classic_specs_rect(v, hud);
        Rect::new(
            hud.x,
            hud.y.min(specs.y),
            hud.w,
            hud.h + CLASSIC_SPEC_GAP + CLASSIC_SPEC_H,
        )
    } else {
        hud
    }
}

fn classic_hud(p: &mut Painter, v: &View) {
    let vis = v.hud_vis;
    let morph = v.hud_morph.clamp(0.0, 1.0);
    let c = chips(&v.status);
    let rate = classic_rate_line(v);
    let (compact, expanded) = classic_hud_frames(p, v);
    let r = lerp_rect(compact, expanded, morph);
    let radius = lerp(CLASSIC_HUD_COMPACT_H * 0.5, vd::RADIUS_L, morph);
    p.set_opacity(vis);
    p.glass(r, vd::GLASS_TINT_FULL, [radius; 4], vd::SHEEN_MAX);
    sheen_line(
        p,
        Rect::new(r.x + radius, r.y, (r.w - radius * 2.0).max(0.0), 1.0),
        0.35,
    );
    p.push_clip(r);
    let compact_alpha = (1.0 - morph * 2.5).clamp(0.0, 1.0) * vis;
    if compact_alpha > VISIBLE {
        p.set_opacity(compact_alpha);
        let cy = compact.y + CLASSIC_HUD_COMPACT_H * 0.5;
        let x = compact.x + 18.0;
        p.rect(
            Rect::new(x, cy - 4.0, 8.0, 8.0),
            health_color(v.stats.fps),
            vd::RADIUS_PILL,
        );
        let rate_w = p.text(
            rate.as_str(),
            x + 18.0,
            cy + 6.0,
            ty::LABEL,
            vd::TEXT_PRIMARY,
            true,
        );
        draw_chips(p, &c, x + 18.0 + rate_w + 16.0, cy - 12.0);
    }
    let expanded_alpha = ((morph - 0.35) / 0.65).clamp(0.0, 1.0) * vis;
    if expanded_alpha > VISIBLE {
        p.set_opacity(expanded_alpha);
        classic_expanded_hud(
            p,
            v,
            Rect::new(r.x, r.y, expanded.w, CLASSIC_HUD_EXPANDED_H),
            &c,
        );
    }
    p.pop_clip();
    if let Some(specs) = hud_specs_line(&v.status) {
        let specs_rect = classic_specs_rect(v, r);
        p.set_opacity(vis);
        p.glass(specs_rect, vd::GLASS_TINT_FULL, [12.0; 4], vd::SHEEN_MAX);
        p.push_clip(specs_rect);
        p.text(
            specs,
            specs_rect.x + 12.0,
            specs_rect.y + 17.0,
            ty::CAPTION,
            vd::TEXT_PRIMARY,
            true,
        );
        p.pop_clip();
    }
    p.set_opacity(1.0);
}

fn frame_time(ms: Option<f32>) -> Line<16> {
    match ms {
        Some(ms) => Line::format(format_args!("{ms:.1} ms")),
        None => Line::format(format_args!("-")),
    }
}

fn classic_expanded_hud(p: &mut Painter, v: &View, r: Rect, c: &Chips) {
    let x = r.x + 20.0;
    let inner = r.w - 40.0;
    let s = &v.stats;
    let fps = classic_fps(v);
    let fw = p.text(
        fps.as_str(),
        x,
        r.y + 44.0,
        ty::TITLE_L,
        vd::TEXT_PRIMARY,
        true,
    );
    p.text(
        "FPS",
        x + fw + 6.0,
        r.y + 44.0,
        ty::OVERLINE,
        vd::TEXT_SECONDARY,
        false,
    );
    let ms: Line<16> = Line::format(format_args!("{:.1} ms", s.frame_ms));
    p.text_right(
        ms.as_str(),
        x + inner,
        r.y + 44.0,
        ty::LABEL,
        vd::TEXT_SECONDARY,
        true,
    );
    draw_chips(p, c, x, r.y + 58.0);

    let g = Rect::new(x, r.y + 94.0, inner, 96.0);
    sparkline(p, v, g);

    let low = if s.low1_fps > 0.0 {
        Line::format(format_args!("{:.0} fps", s.low1_fps))
    } else {
        Line::format(format_args!("-"))
    };
    let cols = [
        ("GPU", frame_time(s.gpu_ms)),
        ("CPU", frame_time((s.cpu_ms > 0.0).then_some(s.cpu_ms))),
        ("1% LOW", low),
    ];
    let col_w = inner / 3.0;
    for (i, (label, text)) in cols.iter().enumerate() {
        let cx = x + col_w * i as f32;
        p.text(
            label,
            cx,
            r.y + 216.0,
            ty::OVERLINE,
            vd::TEXT_SECONDARY,
            false,
        );
        p.text(
            text.as_str(),
            cx,
            r.y + 240.0,
            ty::LABEL,
            vd::TEXT_PRIMARY,
            true,
        );
    }

    let st = &v.status;
    let vy = r.y + 272.0;
    p.text("VRAM", x, vy, ty::OVERLINE, vd::TEXT_SECONDARY, false);
    let vram: Line<32> = Line::format(format_args!(
        "{:.1} / {:.1} GB",
        st.vram_used_gb, st.vram_total_gb
    ));
    p.text_right(
        vram.as_str(),
        x + inner,
        vy,
        ty::CAPTION,
        vd::TEXT_PRIMARY,
        true,
    );
    let frac = st.vram_fraction();
    let bar = Rect::new(x, vy + 9.0, inner, 6.0);
    p.rect(bar, vd::SURFACE_HOVER, vd::RADIUS_PILL);
    let fill = if frac > VRAM_CORAL {
        vd::ACCENT_CORAL
    } else if frac > VRAM_AMBER {
        vd::STATUS_WARNING
    } else {
        vd::STATUS_INFO
    };
    p.rect(
        Rect::new(bar.x, bar.y, bar.w * frac, bar.h),
        fill,
        vd::RADIUS_PILL,
    );

    if st.commit_gb.is_finite() && st.commit_gb > 0.0 {
        let memory: Line<64> = if st.ram_used_gb.is_finite() && st.ram_used_gb > 0.0 {
            Line::format(format_args!("RAM {:.1} GB  |  Commit {:.1} GB", st.ram_used_gb, st.commit_gb))
        } else {
            Line::format(format_args!("Commit {:.1} GB", st.commit_gb))
        };
        p.text(memory.as_str(), x, r.y + 315.0, ty::CAPTION, vd::TEXT_SECONDARY, false);
    }
    let (line, warn) = fg_line(st);
    let fy = r.y + 344.0;
    let dot = if warn {
        vd::STATUS_WARNING
    } else if st.fg == FgHealth::Off {
        vd::TEXT_TERTIARY
    } else {
        vd::STATUS_SUCCESS
    };
    p.rect(Rect::new(x, fy - 9.0, 8.0, 8.0), dot, vd::RADIUS_PILL);
    let color = if warn {
        vd::STATUS_WARNING
    } else {
        vd::TEXT_SECONDARY
    };
    p.text(line.as_str(), x + 16.0, fy, ty::CAPTION, color, false);
}

fn spark_range(frame_ms: f32) -> f32 {
    if frame_ms > 20.0 {
        SPARK_MS_RANGE.max((frame_ms * 1.4).ceil())
    } else {
        SPARK_MS_RANGE
    }
}

fn sparkline(p: &mut Painter, v: &View, g: Rect) {
    p.rect(g, faded(vd::SURFACE_VOID, 0.55), vd::RADIUS_S);
    let plot = g.inset(8.0, 8.0);
    let range = spark_range(v.stats.frame_ms);
    let to_y = |ms: f32| plot.bottom() - (ms.clamp(0.0, range) / range) * plot.h;
    for (ms, label) in [(16.6f32, "16.6"), (8.3, "8.3")] {
        let y = to_y(ms);
        p.rect(
            Rect::new(plot.x + 34.0, y, plot.w - 34.0, 1.0),
            faded(vd::BORDER_CONTROL, 0.55),
            0.0,
        );
        p.text(
            label,
            plot.x,
            y + 5.0,
            ty::OVERLINE,
            vd::TEXT_SECONDARY,
            true,
        );
    }
    let n = v.spark_n.min(SPARK_FRAMES);
    if n < 2 {
        return;
    }
    let data = &v.spark[..n];
    let spike_ms = (v.stats.frame_ms * 1.35).max(16.6);
    let x0 = plot.x + 38.0;
    let step = (plot.right() - x0) / (SPARK_FRAMES - 1) as f32;
    let start = SPARK_FRAMES - n;
    let at = |i: usize| [x0 + (start + i) as f32 * step, to_y(data[i])];
    for i in 0..n - 1 {
        let spike = data[i].max(data[i + 1]) > spike_ms;
        let color = if spike {
            vd::ACCENT_CORAL
        } else {
            vd::ACCENT_CYAN
        };
        p.segment(at(i), at(i + 1), if spike { 2.5 } else { 2.0 }, color);
    }
    for (i, &ms) in data.iter().enumerate() {
        if ms > spike_ms {
            let [px, py] = at(i);
            p.rect(
                Rect::new(px - 4.0, py - 4.0, 8.0, 8.0),
                vd::ACCENT_CORAL,
                vd::RADIUS_PILL,
            );
        }
    }
}

fn hud_footprint(p: &mut Painter, v: &View) -> Option<Rect> {
    if v.hud_vis <= VISIBLE {
        return None;
    }
    if is_classic_hud(v) {
        return Some(classic_hud_footprint(p, v));
    }
    let rate = rate_line_with_status(&v.stats, &v.status);
    let specs = hud_specs_line(&v.status);
    let (details, len) = hud_details(v);
    Some(hud_layout(p, v, rate.as_str(), specs, &details[..len]))
}

fn hud(p: &mut Painter, v: &View) {
    if is_classic_hud(v) {
        classic_hud(p, v);
        return;
    }
    let rate = rate_line_with_status(&v.stats, &v.status);
    let specs = hud_specs_line(&v.status);
    let (details, len) = hud_details(v);
    let details = &details[..len];
    let r = hud_layout(p, v, rate.as_str(), specs, details);
    let morph = v.hud_morph.clamp(0.0, 1.0);
    p.set_opacity(v.hud_vis);
    p.glass(r, HUD_PLATE, [HUD_RADIUS; 4], 0.0);
    p.border(r, vd::EDGE, 1.0, HUD_RADIUS, None);
    p.push_clip(r);
    let x = r.x + 12.0;
    let inner = r.w - 24.0;
    // Compact: the rate in section size, the frame time beside it, a 2 px health bar under.
    let (fps, ms) = hud_compact_text(v);
    let fw = p.text(fps.as_str(), x, r.y + 32.0, ty::SECTION, vd::TEXT, true);
    let unit = if v.stats.samples == 0 { "" } else { "FPS" };
    let uw = p.text(
        unit,
        x + fw + 5.0,
        r.y + 32.0,
        ty::CAPTION,
        vd::TEXT_DIM,
        false,
    );
    p.text(
        ms.as_str(),
        x + fw + 5.0 + uw + 10.0,
        r.y + 32.0,
        ty::CAPTION,
        vd::TEXT_DIM,
        true,
    );
    let bar_color = if hud_unsteady(&v.stats) {
        vd::WARN
    } else {
        vd::ACCENT
    };
    p.rect(Rect::new(x, r.y + 44.0, inner, 2.0), bar_color, 1.0);
    let mut y = r.y + HUD_COMPACT_H;
    if let Some(specs) = specs {
        p.text(specs, x, y + 14.0, ty::CAPTION, vd::TEXT_DIM, true);
        y += HUD_DETAIL_ROW_H;
    }
    if morph > VISIBLE {
        p.set_opacity(v.hud_vis * morph);
        p.push_clip(Rect::new(r.x, y, r.w, (r.bottom() - y).max(0.0)));
        for line in details {
            p.text(line.as_str(), x, y + 16.0, ty::CAPTION, vd::TEXT, true);
            y += HUD_DETAIL_ROW_H;
        }
        if let Some((used, total)) = hud_vram(v) {
            let frac = (used / total).clamp(0.0, 1.0);
            let color = if frac >= VRAM_CORAL {
                vd::BAD
            } else if frac >= VRAM_AMBER {
                vd::WARN
            } else {
                vd::VRAM
            };
            let caption: Line<48> = Line::format(format_args!("VRAM  {used:.1} / {total:.1} Go")).fr();
            p.text(
                caption.as_str(),
                x,
                y + 15.0,
                ty::CAPTION,
                vd::TEXT_DIM,
                true,
            );
            let track = Rect::new(x, y + 21.0, inner, 4.0);
            p.rect(track, vd::SURFACE_3, vd::RADIUS_PILL);
            p.rect(
                Rect::new(x, y + 21.0, inner * frac, 4.0),
                color,
                vd::RADIUS_PILL,
            );
            y += HUD_VRAM_H;
        }
        if let Some((made, of)) = hud_pipelines(v) {
            let line: Line<48> = Line::format(format_args!("Pipelines  {made} / {of}"));
            p.text(line.as_str(), x, y + 16.0, ty::CAPTION, vd::TEXT, true);
        }
        p.pop_clip();
    }
    p.pop_clip();
    p.set_opacity(1.0);
}

pub fn fg_line(st: &PerfStatus) -> (Line<96>, bool) {
    let name = if st.fg_name.is_empty() { "FG" } else { st.fg_name };
    let mut cap: Line<32> = Line::new();
    if st.reflex_cap_fps > 0 {
        cap = Line::format(format_args!(" · Reflex plafonné à {} FPS", st.reflex_cap_fps));
    }
    match st.fg {
        FgHealth::Off => (
            Line::format(format_args!("Génération d'images désactivée{}", cap.as_str())),
            false,
        ),
        FgHealth::Active => (
            Line::format(format_args!("{name} {}×{}", st.fg_factor, cap.as_str())),
            false,
        ),
        FgHealth::Paused => (
            Line::format(format_args!(
                "{name} {}× en pause{}",
                st.fg_factor,
                cap.as_str()
            )),
            true,
        ),
        FgHealth::Fallback => (
            Line::format(format_args!("{name} revenu à 1×{}", cap.as_str())),
            true,
        ),
    }
}

/// Where the system toasts go: bottom-center cards that stack upwards, clear of a bottom HUD.
#[derive(Clone, Copy)]
struct ToastLane {
    center: f32,
    full_h: f32,
    avoid: Option<Rect>,
    /// Toasts already placed in this lane (the hint, then the notice); the next one stacks past them.
    above: [Option<Rect>; 2],
}

/// Achievement toasts at a top position keep the old top lane.
const TOAST_TOP: f32 = 36.0;
/// Gap between the bottom edge and the first system toast.
const TOAST_BOTTOM: f32 = 40.0;
const TOAST_H: f32 = 48.0;
const TOAST_GAP: f32 = 12.0;
const TOAST_SLIDE: f32 = 24.0;

impl ToastLane {
    fn new(center: f32, full_h: f32, avoid: Option<Rect>) -> Self {
        Self {
            center,
            full_h,
            avoid,
            above: [None; 2],
        }
    }

    fn overlaps_x(r: &Rect, x: f32, w: f32) -> bool {
        x < r.right() && x + w > r.x
    }

    /// Bottom-anchored: the card sits `TOAST_BOTTOM` above the bottom edge, or above whatever already sits there.
    fn place(&self, x: f32, w: f32, h: f32, level: f32, motion: f32) -> Rect {
        let base = self.full_h - TOAST_BOTTOM - h;
        let hud = self.avoid.filter(|r| r.bottom() > base - TOAST_GAP);
        let blocked_to = [hud, self.above[0], self.above[1]]
            .into_iter()
            .flatten()
            .filter(|r| Self::overlaps_x(r, x, w))
            .map(|r| r.y - TOAST_GAP - h)
            .reduce(f32::min);
        let slide = (1.0 - level.clamp(0.0, 1.0)) * TOAST_SLIDE * motion;
        let y = match blocked_to {
            Some(clear) => base.min(clear) - slide,
            None => base + slide,
        };
        Rect::new(x, y, w, h)
    }

    /// Top-anchored, under a top HUD and under whatever already sits there (achievement toasts at a top position).
    fn place_top(&self, x: f32, w: f32, h: f32, level: f32, motion: f32) -> Rect {
        let hud = self.avoid.filter(|r| r.y < TOAST_TOP + h + TOAST_GAP);
        let blocked_to = [hud]
            .into_iter()
            .flatten()
            .filter(|r| Self::overlaps_x(r, x, w))
            .map(|r| r.bottom() + TOAST_GAP)
            .reduce(f32::max);
        let slide = (1.0 - level.clamp(0.0, 1.0)) * TOAST_SLIDE * motion;
        let y = match blocked_to {
            Some(clear) => TOAST_TOP.max(clear) + slide,
            None => TOAST_TOP - slide,
        };
        Rect::new(x, y, w, h)
    }

    /// The lowest free y for a bottom-anchored card of `h` at `x..x+w`, clear of the HUD and the system toasts.
    fn bottom_clear(&self, x: f32, w: f32, h: f32, base_y: f32) -> f32 {
        let mut y = base_y;
        if let Some(hud) = self.avoid
            && Self::overlaps_x(&hud, x, w)
            && y < hud.bottom()
            && y + h > hud.y
        {
            y = hud.y - TOAST_GAP - h;
        }
        for r in self.above.into_iter().flatten() {
            if Self::overlaps_x(&r, x, w) && y + h + TOAST_GAP > r.y {
                y = y.min(r.y - TOAST_GAP - h);
            }
        }
        y
    }
}

fn toast_rect(lane: ToastLane, w: f32, level: f32, motion: f32) -> Rect {
    lane.place(lane.center - w * 0.5, w, TOAST_H, level, motion)
}

/// A toast card: surface_1 glass with a 1 px edge, no icon.
fn toast_shell(p: &mut Painter, r: Rect, level: f32) {
    p.set_opacity(level.clamp(0.0, 1.0));
    p.glass(r, vd::GLASS_TINT_FULL, [vd::RADIUS_M; 4], 0.0);
    p.border(r, vd::EDGE, 1.0, vd::RADIUS_M, None);
}

fn segments_width(p: &mut Painter, segments: &[(&str, Tone)], token: TypeToken) -> f32 {
    segments
        .iter()
        .map(|(s, _)| p.measure(s, token, false))
        .sum()
}

fn hint_toast(p: &mut Painter, v: &View, lane: ToastLane) -> Rect {
    let segments = hint_segments(&v.settings);
    let tw = segments_width(p, &segments, ty::BODY);
    let r = toast_rect(lane, tw + 40.0, v.hint, v.motion());
    toast_shell(p, r, v.hint);
    let mut x = r.x + 20.0;
    for (s, tone) in segments {
        x += p.text(s, x, r.y + 30.0, ty::BODY, tone.color(), false);
    }
    p.set_opacity(1.0);
    r
}

pub(crate) fn notice_message(
    kind: ToastKind,
    first_fixed: Option<(SettingId, u16, u16)>,
    fixed_len: usize,
    settings: &Settings,
) -> Line<224> {
    match (kind, first_fixed, fixed_len) {
        (ToastKind::Screenshot(ScreenshotNotice::Saved(path)), _, _) =>
            Line::format(format_args!("Capture enregistrée dans {}", path.as_str())),
        (ToastKind::Screenshot(ScreenshotNotice::Failed(error)), _, _) =>
            Line::format(format_args!("Capture impossible : {}", error.as_str())),
        (ToastKind::StorageWarning, _, _) => Line::format(format_args!(
            "Stockage lent. Installez le jeu sur un SSD NVMe interne pour limiter l'apparition tardive des textures."
        )),
        (ToastKind::FgCameraWarning, _, _) => {
            Line::format(format_args!("Attention : la projection peut flouter la route derrière les voitures"))
        }
        (ToastKind::SettingSaved(SettingId::FrameGen, When::Start), _, _) =>
            Line::format(format_args!("Enregistré. Redémarrez le jeu pour lancer la génération d'images Streamline")),
        (ToastKind::SettingSaved(_, When::Start), _, _) => Line::format(format_args!("Enregistré. Prend effet au redémarrage")),
        (ToastKind::SettingSaved(_, When::Reset), _, _) => Line::format(format_args!("Enregistré. Prend effet à la prochaine réinitialisation de l'image")),
        (ToastKind::SettingSaved(_, When::Now), _, _) => Line::format(format_args!("Appliqué en direct")),
        (ToastKind::Undone, _, _) => Line::format(format_args!("Correction annulée")),
        (ToastKind::BundleCapturing, _, _) => Line::format(format_args!("Capture du rapport de bug…")),
        (ToastKind::PresetExported(name), _, _) => Line::format(format_args!("Réglage exporté dans presets\\{}", name.as_str())),
        (ToastKind::ExportFailed, _, _) => Line::format(format_args!("Impossible d'exporter le réglage")),
        (ToastKind::Bundle(n), _, _) if n.is_saved() && n.in_default_folder() => {
            Line::format(format_args!("Enregistré dans {}\\{}. Tout reste sur ce PC, rien n'est envoyé.", bundle::FOLDER, n.name()))
        }
        (ToastKind::Bundle(n), _, _) if n.is_saved() => {
            Line::format(format_args!("Enregistré : {}. Tout reste sur ce PC, rien n'est envoyé.", n.name()))
        }
        (ToastKind::Bundle(_), _, _) => Line::format(format_args!("Impossible d'enregistrer le rapport de bug")),
        (ToastKind::BenchFailed(Some(error)), _, _) => {
            Line::format(format_args!("Benchmark interrompu : {}", error.as_str()))
        }
        (ToastKind::BenchFailed(None), _, _) => Line::format(format_args!("Impossible de lancer le benchmark")),
        (ToastKind::BenchRestart, _, _) => {
            Line::format(format_args!("Réglages enregistrés. Redémarrez le jeu, puis relancez le benchmark"))
        }
        (ToastKind::SensitivityFailed, _, _) => Line::format(format_args!("Impossible de changer la sensibilité")),
        (ToastKind::Achievement(n), _, _) => Line::format(format_args!("{}", n.title.as_str())),
        (ToastKind::KeyDisplaced(who), _, _) => {
            Line::format(format_args!("Touche retirée de : {}", who.as_str()))
        }
        (ToastKind::BindingFailed, _, _) => {
            Line::format(format_args!("Impossible de changer cette touche"))
        }
        (ToastKind::BindingsReset, _, _) => Line::format(format_args!("Touches réinitialisées")),
        (ToastKind::ApplyFailed(id), _, _) => Line::format(format_args!(
            "Impossible de changer {}, {} conservé",
            id.spec().label,
            settings.label(id)
        )),
        (ToastKind::SaveFailed(id), _, _) => Line::format(format_args!(
            "{} changé mais pas enregistré",
            id.spec().label
        )),
        (_, Some((id, _, new)), 1) => Line::format(format_args!(
            "Correction : {} passé à {}",
            id.spec().label,
            id.spec().options.get(new as usize).copied().unwrap_or("")
        )),
        (_, _, n) => Line::format(format_args!("Correction : {n} réglages changés")),
    }
}


fn notice_toast(p: &mut Painter, v: &View, lane: ToastLane) -> Rect {
    let msg = notice_message(v.notice_kind, v.fixed.get(0), v.fixed.len(), &v.settings);
    let mw = p.measure(msg.as_str(), ty::BODY, false);
    let undo = v.undo_live && v.notice_kind == ToastKind::AutoFixed;
    let gw = glyph_width(p, v.device, Cue::Fix);
    let uw = p.measure("Annuler", ty::BODY, false);
    let tail = if undo { 24.0 + gw + 8.0 + uw } else { 0.0 };
    let r = toast_rect(lane, 20.0 + mw + tail + 20.0, v.notice, v.motion());
    toast_shell(p, r, v.notice);
    let cy = r.y + r.h * 0.5;
    let ink = if matches!(
        v.notice_kind,
        ToastKind::ApplyFailed(_)
            | ToastKind::SaveFailed(_)
            | ToastKind::ExportFailed
            | ToastKind::BindingFailed
            | ToastKind::BenchFailed(_)
            | ToastKind::SensitivityFailed
            | ToastKind::Screenshot(ScreenshotNotice::Failed(_))
    ) || matches!(v.notice_kind, ToastKind::Bundle(n) if !n.is_saved())
    {
        vd::STATUS_DANGER_TEXT
    } else if matches!(v.notice_kind, ToastKind::FgCameraWarning | ToastKind::StorageWarning) {
        vd::WARN
    } else {
        vd::TEXT
    };
    p.text(msg.as_str(), r.x + 20.0, cy + 6.0, ty::BODY, ink, false);
    if undo {
        let ux = r.x + 20.0 + mw + 24.0;
        p.rect(
            Rect::new(ux - 12.0, cy - 12.0, 1.0, 24.0),
            vd::BORDER_STRONG,
            0.0,
        );
        glyph(p, v.device, Cue::Fix, Screen::Settings, ux, cy);
        p.text(
            "Annuler",
            ux + gw + 8.0,
            cy + 6.0,
            ty::BODY,
            vd::FOCUS_RING,
            false,
        );
        p.hit(
            node::UNDO,
            Part::Button,
            Rect::new(ux - 8.0, r.y, gw + uw + 24.0, r.h),
        );
    }
    p.set_opacity(1.0);
    r
}

const ACH_GOLD: Rgba = Rgba::hex(0xF5C451);
const ACH_GOLD_LIGHT: Rgba = Rgba::hex(0xFFE58F);
const ACH_GOLD_DEEP: Rgba = Rgba::hex(0xC99326);
const ACH_EMERALD: Rgba = Rgba::hex(0x2ECC8F);
const ACH_SILVER: Rgba = Rgba::hex(0xD4DCE6);
const ACH_GRAPHITE: Rgba = Rgba::hex(0x11131A).with_alpha(242);

fn tier_accent(tier: AchievementTier) -> Rgba {
    match tier {
        AchievementTier::Gold => ACH_GOLD,
        AchievementTier::Mythic => ACH_GOLD_LIGHT,
        AchievementTier::Silver => ACH_SILVER,
        AchievementTier::Bronze => ACH_EMERALD,
    }
}

fn draw_trophy_emblem(
    p: &mut Painter,
    cx: f32,
    cy: f32,
    r: f32,
    tier: AchievementTier,
    unlocked: bool,
    secret_masked: bool,
) {
    let medallion = Rect::new(cx - r, cy - r, r * 2.0, r * 2.0);
    let accent = if unlocked {
        tier_accent(tier)
    } else {
        vd::TEXT_DISABLED
    };
    let fill = if !unlocked {
        faded(vd::SURFACE_BASE, 0.92)
    } else if tier.is_rare() {
        Rgba::hex(0x241C0E).with_alpha(244)
    } else if tier == AchievementTier::Silver {
        Rgba::hex(0x181E28).with_alpha(244)
    } else {
        Rgba::hex(0x0E211A).with_alpha(244)
    };
    let rim = if unlocked {
        faded(accent, 0.85)
    } else {
        vd::BORDER_HAIRLINE
    };
    p.rect(medallion, fill, r);
    p.border(medallion, rim, 1.5, r, None);

    let s = r / 20.0;
    if secret_masked {
        // Minimal SDF padlock silhouette for masked secret achievements.
        p.border(
            Rect::new(cx - 4.5 * s, cy - 8.5 * s, 9.0 * s, 9.0 * s),
            vd::TEXT_TERTIARY,
            2.0 * s,
            4.5 * s,
            None,
        );
        p.rect(
            Rect::new(cx - 6.5 * s, cy - 1.5 * s, 13.0 * s, 10.0 * s),
            vd::TEXT_TERTIARY,
            2.2 * s,
        );
        p.rect(
            Rect::new(cx - 1.4 * s, cy + 1.5 * s, 2.8 * s, 4.2 * s),
            vd::SURFACE_BASE,
            1.2 * s,
        );
        return;
    }

    // Left and right curved trophy handles.
    let handle_y = cy - 6.5 * s;
    let handle_w = 4.2 * s;
    let handle_h = 7.0 * s;
    p.border(
        Rect::new(cx - 9.4 * s, handle_y, handle_w, handle_h),
        accent,
        1.5 * s,
        2.2 * s,
        None,
    );
    p.border(
        Rect::new(cx + 5.2 * s, handle_y, handle_w, handle_h),
        accent,
        1.5 * s,
        2.2 * s,
        None,
    );
    // Trophy cup bowl (rounded bottom chalice).
    let cup = Rect::new(cx - 6.2 * s, cy - 8.2 * s, 12.4 * s, 10.2 * s);
    p.rect_corners(cup, accent, [1.8 * s, 1.8 * s, 6.2 * s, 6.2 * s]);
    // Top rim highlight.
    p.rect(
        Rect::new(cx - 6.8 * s, cy - 8.8 * s, 13.6 * s, 1.8 * s),
        if unlocked { faded(WHITE, 0.80) } else { accent },
        0.9 * s,
    );
    // Star/diamond center emblem on rare tiers.
    if unlocked && tier.is_rare() {
        p.shape(
            Rect::new(cx - 2.4 * s, cy - 5.2 * s, 4.8 * s, 4.8 * s),
            Shape::Octagon,
            Rgba::hex(0x241C0E).with_alpha(220),
        );
    }
    // Narrow stem + tiered pedestal base.
    p.rect(Rect::new(cx - 1.6 * s, cy + 1.4 * s, 3.2 * s, 5.2 * s), accent, 0.8 * s);
    p.rect(Rect::new(cx - 4.4 * s, cy + 5.8 * s, 8.8 * s, 2.0 * s), accent, 1.0 * s);
    p.rect(Rect::new(cx - 6.6 * s, cy + 7.6 * s, 13.2 * s, 2.4 * s), accent, 1.2 * s);
}

fn achievement_toast_rect(
    lane: ToastLane,
    fw: f32,
    fh: f32,
    sheet_w: f32,
    w: f32,
    h: f32,
    pos: AchievementToastPosition,
    level: f32,
    motion: f32,
) -> Rect {
    let hidden = 1.0 - level.clamp(0.0, 1.0);
    let margin = 28.0;
    match pos {
        AchievementToastPosition::TopCenter => {
            let x = (lane.center - w * 0.5).clamp(margin, (fw - w - margin).max(margin));
            lane.place_top(x, w, h, level, motion)
        }
        AchievementToastPosition::BottomCenter => {
            let x = (lane.center - w * 0.5).clamp(margin, (fw - w - margin).max(margin));
            let base_y = lane
                .bottom_clear(x, w, h, (fh - 36.0 - h).max(margin))
                .max(margin);
            let y = base_y + hidden * (h + 48.0) * motion;
            Rect::new(x, y, w, h)
        }
        AchievementToastPosition::TopRight => {
            let x = (fw - margin - w).max(sheet_w + margin);
            lane.place_top(x, w, h, level, motion)
        }
        AchievementToastPosition::BottomRight => {
            let x = (fw - margin - w).max(sheet_w + margin);
            let base_y = lane
                .bottom_clear(x, w, h, (fh - 36.0 - h).max(margin))
                .max(margin);
            let y = base_y + hidden * (h + 48.0) * motion;
            Rect::new(x, y, w, h)
        }
    }
}

fn achievement_toast(
    p: &mut Painter,
    v: &View,
    notice: AchievementNotice,
    lane: ToastLane,
    sheet_w: f32,
) {
    let badge_text = if notice.tier == AchievementTier::Mythic && notice.gamerscore == 0 {
        Line::<16>::format(format_args!("MYTHIQUE"))
    } else if notice.gamerscore > 0 {
        Line::<16>::format(format_args!("{}G", notice.gamerscore))
    } else {
        Line::<16>::new()
    };
    let badge_w = if badge_text.as_str().is_empty() {
        0.0
    } else {
        p.measure(badge_text.as_str(), ty::CAPTION, true) + 22.0
    };
    let title_w = p.measure(notice.title.as_str(), ty::LABEL, false);
    let sub_w = p.measure(notice.subtitle.as_str(), ty::CAPTION, false);
    let text_w = title_w.max(sub_w);
    let card_h = 68.0;
    let card_w = (76.0 + text_w + if badge_w > 0.0 { badge_w + 20.0 } else { 0.0 } + 22.0)
        .clamp(320.0, 520.0);

    let r = achievement_toast_rect(
        lane,
        p.full_w(),
        p.full_h(),
        sheet_w,
        card_w,
        card_h,
        notice.position,
        v.ach_toast_level,
        v.motion(),
    );

    let level = v.ach_toast_level.clamp(0.0, 1.0);
    let accent = if notice.tier.is_rare() {
        ACH_GOLD
    } else {
        ACH_EMERALD
    };
    p.set_opacity(level);
    p.glass(r, ACH_GRAPHITE, [14.0; 4], vd::SHEEN_MAX);
    p.border(r, faded(accent, 0.55), 1.0, 14.0, None);
    sheen_line(p, Rect::new(r.x + 14.0, r.y, r.w - 28.0, 1.0), 0.42);

    // Left vertical accent bar (gold for Gold/Mythic, emerald for Bronze/Silver).
    let bar = Rect::new(r.x + 7.0, r.y + 10.0, 4.0, r.h - 20.0);
    if notice.tier.is_rare() {
        p.gradient(bar, [ACH_GOLD_LIGHT, ACH_GOLD, ACH_GOLD_DEEP], 180.0, 2.0);
    } else {
        p.rect(bar, ACH_EMERALD, 2.0);
    }

    // Procedural SDF trophy medallion.
    draw_trophy_emblem(
        p,
        r.x + 39.0,
        r.y + r.h * 0.5,
        19.0,
        notice.tier,
        !notice.progress_only,
        false,
    );

    // Achievement title + unlock subtitle (clipped cleanly before badge).
    let text_x = r.x + 70.0;
    let text_right = if badge_w > 0.0 {
        r.right() - badge_w - 22.0
    } else {
        r.right() - 18.0
    };
    p.push_clip(Rect::new(text_x, r.y + 4.0, (text_right - text_x).max(0.0), r.h - 8.0));
    p.text(
        notice.title.as_str(),
        text_x,
        r.y + 30.0,
        ty::LABEL,
        vd::TEXT_PRIMARY,
        false,
    );
    p.text(
        notice.subtitle.as_str(),
        text_x,
        r.y + 51.0,
        ty::CAPTION,
        if notice.tier.is_rare() { ACH_GOLD_LIGHT } else { vd::TEXT_SECONDARY },
        false,
    );
    p.pop_clip();

    // Right Gamerscore / Mythic pill badge.
    if badge_w > 0.0 {
        let badge_r = Rect::new(r.right() - badge_w - 14.0, r.y + (r.h - 28.0) * 0.5, badge_w, 28.0);
        p.rect(badge_r, faded(vd::SURFACE_VOID, 0.90), vd::RADIUS_PILL);
        p.rect(badge_r, faded(accent, 0.14), vd::RADIUS_PILL);
        p.border(badge_r, faded(accent, 0.50), 1.0, vd::RADIUS_PILL, None);
        p.text_center(
            badge_text.as_str(),
            badge_r.x + badge_r.w * 0.5,
            badge_r.y + 19.0,
            ty::CAPTION,
            if notice.tier.is_rare() { ACH_GOLD_LIGHT } else { vd::TEXT_PRIMARY },
        );
    }

    p.set_opacity(1.0);
}

fn achievements_tab(
    p: &mut Painter,
    v: &View,
    achievements: Option<&AchievementsSnapshot>,
    sheet: Rect,
    x: f32,
    right: f32,
    export_y: f32,
) {
    let default_snap = AchievementsSnapshot::default();
    let ach = achievements.unwrap_or(&default_snap);
    let inner = right - x;
    let card_x = x - 12.0;
    let card_w = inner + 24.0;

    // 1. Summary header card (+ optional external-mod coexistence pill).
    let has_ext = !ach.external_mod.as_str().is_empty();
    let summary_h = if has_ext { 92.0 } else { 66.0 };
    let summary_r = Rect::new(card_x, ROWS_TOP, card_w, summary_h);
    p.rect(summary_r, faded(vd::SURFACE_BASE, 0.88), vd::RADIUS_M);
    p.border(summary_r, vd::BORDER_HAIRLINE, 1.0, vd::RADIUS_M, None);

    let count_line = Line::<48>::format(format_args!(
        "{} / {} débloqués",
        ach.unlocked_base, ach.total_base
    ));
    let gs_line = Line::<48>::format(format_args!(
        "{} / {} G",
        ach.earned_gamerscore, ach.total_gamerscore
    ));
    p.text(count_line.as_str(), x, ROWS_TOP + 28.0, ty::LABEL, vd::TEXT_PRIMARY, true);
    p.text_right(gs_line.as_str(), right, ROWS_TOP + 28.0, ty::LABEL, ACH_GOLD_LIGHT, true);

    // Overall progress bar.
    let bar_y = ROWS_TOP + 42.0;
    let bar_r = Rect::new(x, bar_y, inner, 8.0);
    p.rect(bar_r, vd::SURFACE_VOID, 4.0);
    let frac = if ach.total_base > 0 {
        (f32::from(ach.unlocked_base) / f32::from(ach.total_base)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if frac > 0.001 {
        let fill_w = (inner * frac).max(8.0);
        p.gradient(
            Rect::new(x, bar_y, fill_w, 8.0),
            [ACH_EMERALD, ACH_GOLD, ACH_GOLD_LIGHT],
            90.0,
            4.0,
        );
    }

    if has_ext {
        let pill_r = Rect::new(x, ROWS_TOP + 58.0, inner, 24.0);
        p.rect(pill_r, faded(vd::STATUS_WARNING, 0.14), vd::RADIUS_PILL);
        p.border(pill_r, faded(vd::STATUS_WARNING, 0.45), 1.0, vd::RADIUS_PILL, None);
        let note = match ach.settings.toasts {
            AchievementToastsMode::Auto => Line::<96>::format(format_args!(
                "Mod externe actif ({}) : toasts LMB en pause (Auto)",
                ach.external_mod.as_str()
            )),
            AchievementToastsMode::On => Line::<96>::format(format_args!(
                "Mod externe actif ({}) : toasts LMB forcés (Activé)",
                ach.external_mod.as_str()
            )),
            AchievementToastsMode::Off => Line::<96>::format(format_args!(
                "Mod externe actif ({}) : toasts LMB désactivés",
                ach.external_mod.as_str()
            )),
        };
        p.push_clip(pill_r);
        p.text(
            note.as_str(),
            pill_r.x + 12.0,
            pill_r.y + 16.0,
            ty::OVERLINE,
            vd::STATUS_WARNING,
            false,
        );
        p.pop_clip();
    }

    // 2. Filter chips row (focus slot 0).
    let filter_y = summary_r.bottom() + 10.0;
    let filter_h = 34.0;
    let chip_gap = 8.0;
    let chip_w = (card_w - chip_gap * 2.0) / 3.0;
    let filter_ring = v.sheet_open && v.focus_visible && v.focus == 0;
    if filter_ring {
        focus_frame(p, Rect::new(card_x - 3.0, filter_y - 3.0, card_w + 6.0, filter_h + 6.0));
    }
    let filter_specs = [
        (AchievementFilter::All, ach.rows().len(), node::ACH_FILTER_ALL),
        (AchievementFilter::Unlocked, ach.unlocked_count(), node::ACH_FILTER_UNLOCKED),
        (AchievementFilter::Locked, ach.locked_count(), node::ACH_FILTER_LOCKED),
    ];
    for (i, (filt, cnt, hit_node)) in filter_specs.iter().enumerate() {
        let cr = Rect::new(card_x + (chip_w + chip_gap) * i as f32, filter_y, chip_w, filter_h);
        let active = v.ach_filter == *filt;
        let bg = if active {
            vd::SURFACE_HOVER
        } else {
            faded(vd::SURFACE_BASE, 0.85)
        };
        let border = if active {
            vd::ACCENT_CYAN
        } else {
            vd::BORDER_HAIRLINE
        };
        p.rect(cr, bg, vd::RADIUS_PILL);
        p.border(cr, border, 1.0, vd::RADIUS_PILL, None);
        let lbl = Line::<32>::format(format_args!("{} ({cnt})", filt.label()));
        p.text_center(
            lbl.as_str(),
            cr.x + cr.w * 0.5,
            cr.y + 22.0,
            ty::CAPTION,
            if active { vd::TEXT_PRIMARY } else { vd::TEXT_SECONDARY },
        );
        p.hit(*hit_node, Part::Button, cr);
    }

    // 3. Settings & Test Strip pinned above footer buttons.
    let strip_h = 112.0;
    let strip_y = export_y - GAP - strip_h;
    let strip_r = Rect::new(card_x, strip_y, card_w, strip_h);
    p.rect(strip_r, faded(vd::SURFACE_BASE, 0.88), vd::RADIUS_M);
    p.border(strip_r, vd::BORDER_HAIRLINE, 1.0, vd::RADIUS_M, None);

    let filtered_count = ach.filtered_count(v.ach_filter);
    let ctrl_base = 1 + filtered_count;
    let pad_in = 10.0;
    let col_gap = 8.0;
    let row_gap = 8.0;
    let cell_w = (strip_r.w - pad_in * 2.0 - col_gap * 2.0) / 3.0;
    let cell_h = (strip_r.h - pad_in * 2.0 - row_gap) / 2.0;
    let cfg = ach.settings;

    let ctrl_labels = [
        (
            "TOASTS",
            Line::<24>::format(format_args!("{}", cfg.toasts.label())),
            node::ACH_CTRL_TOASTS,
            false,
            false,
        ),
        (
            "SON",
            Line::<24>::format(format_args!("{}", if cfg.sound { "Activé" } else { "Désactivé" })),
            node::ACH_CTRL_SOUND,
            false,
            false,
        ),
        (
            "VOLUME",
            Line::<24>::format(format_args!("{}%", cfg.volume)),
            node::ACH_CTRL_VOLUME,
            true,
            false,
        ),
        (
            "POSITION",
            Line::<24>::format(format_args!("{}", cfg.position.short_label())),
            node::ACH_CTRL_POSITION,
            false,
            false,
        ),
        (
            "SECRETS",
            Line::<24>::format(format_args!("{}", if cfg.hide_secrets { "Masqués" } else { "Affichés" })),
            node::ACH_CTRL_SECRETS,
            false,
            false,
        ),
        (
            "APERÇU",
            Line::<24>::format(format_args!("Tester un toast")),
            node::ACH_CTRL_TEST_TOAST,
            false,
            true,
        ),
    ];

    for (i, (k, val, hit_node, is_stepper, is_action)) in ctrl_labels.iter().enumerate() {
        let col = i % 3;
        let row = i / 3;
        let cr = Rect::new(
            strip_r.x + pad_in + (cell_w + col_gap) * col as f32,
            strip_r.y + pad_in + (cell_h + row_gap) * row as f32,
            cell_w,
            cell_h,
        );
        let focused = v.sheet_open && v.focus_visible && v.focus == ctrl_base + i;
        if focused {
            focus_frame(p, cr);
        } else if *is_action {
            p.rect(cr, faded(ACH_GOLD, 0.16), vd::RADIUS_M);
            p.border(cr, faded(ACH_GOLD, 0.55), 1.0, vd::RADIUS_M, None);
        } else {
            p.rect(cr, faded(vd::SURFACE_RAISED, 0.90), vd::RADIUS_M);
            p.border(cr, vd::BORDER_HAIRLINE, 1.0, vd::RADIUS_M, None);
        }
        p.push_clip(cr);
        if *is_action {
            p.text_center(
                val.as_str(),
                cr.x + cr.w * 0.5,
                cr.y + cr.h * 0.5 + 5.0,
                ty::CAPTION,
                ACH_GOLD_LIGHT,
            );
        } else {
            p.text(k, cr.x + 10.0, cr.y + 14.0, ty::OVERLINE, vd::TEXT_TERTIARY, false);
            p.text(val.as_str(), cr.x + 10.0, cr.y + 33.0, ty::CAPTION, vd::TEXT_PRIMARY, true);
        }
        p.pop_clip();
        if *is_stepper {
            p.hit_stepper(*hit_node, cr, cr.x + cr.w * 0.5);
        } else {
            p.hit(*hit_node, Part::Button, cr);
        }
    }

    // 4. Scrollable achievements list viewport.
    let list_top = filter_y + filter_h + 10.0;
    let list_h = (strip_y - 10.0 - list_top).max(ACH_ROW_H);
    let list_clip = Rect::new(sheet.x, list_top, sheet.w, list_h);
    p.push_clip(list_clip);

    if filtered_count == 0 {
        let empty = match v.ach_filter {
            AchievementFilter::Unlocked => "Aucun succès débloqué pour l'instant.",
            AchievementFilter::Locked => "Tous les succès sont débloqués !",
            AchievementFilter::All => "Aucun succès enregistré pour ce jeu.",
        };
        p.text_center(
            empty,
            sheet.x + sheet.w * 0.5,
            list_top + list_h * 0.45,
            ty::LABEL,
            vd::TEXT_SECONDARY,
        );
    } else {
        let content_h = filtered_count as f32 * ACH_ROW_H - 6.0;
        let max_scroll = (content_h - list_h).max(0.0);
        let mut scroll = v.ach_scroll_px.clamp(0.0, max_scroll);
        if v.focus_visible && !v.ach_scroll_manual && v.focus >= 1 && v.focus <= filtered_count {
            let fy = (v.focus - 1) as f32 * ACH_ROW_H;
            if fy < scroll {
                scroll = fy;
            } else if fy + ACH_ROW_H - 6.0 > scroll + list_h {
                scroll = (fy + ACH_ROW_H - 6.0 - list_h).clamp(0.0, max_scroll);
            }
        }

        let mut visible_idx = 0usize;
        for row in ach.rows() {
            if !AchievementsSnapshot::matches_filter(row, v.ach_filter) {
                continue;
            }
            let row_idx = visible_idx;
            visible_idx += 1;
            let y = list_top + row_idx as f32 * ACH_ROW_H - scroll;
            if y + ACH_ROW_H < list_top || y > list_top + list_h {
                continue;
            }
            paint_achievement_row(
                p,
                v,
                row,
                row_idx,
                Rect::new(card_x, y, card_w - 6.0, ACH_ROW_H - 6.0),
                cfg.hide_secrets,
            );
        }

        // Thin scrollbar indicator on the right edge when content overflows.
        if max_scroll > 1.0 {
            let track = Rect::new(card_x + card_w - 3.0, list_top + 2.0, 3.0, list_h - 4.0);
            p.rect(track, faded(vd::BORDER_HAIRLINE, 0.5), 1.5);
            let thumb_h = (track.h * (list_h / content_h)).clamp(24.0, track.h);
            let thumb_y = track.y + (track.h - thumb_h) * (scroll / max_scroll);
            p.rect(Rect::new(track.x, thumb_y, track.w, thumb_h), vd::BORDER_CONTROL, 1.5);
        }
    }

    p.pop_clip();
}

fn paint_achievement_row(
    p: &mut Painter,
    v: &View,
    row: &AchievementRowView,
    row_idx: usize,
    r: Rect,
    hide_secrets: bool,
) {
    let focused = v.sheet_open && v.focus_visible && v.focus == 1 + row_idx;
    if focused {
        focus_frame(p, r);
    } else {
        p.rect(
            r,
            if row.unlocked() {
                faded(vd::SURFACE_RAISED, 0.85)
            } else {
                faded(vd::SURFACE_BASE, 0.72)
            },
            vd::RADIUS_M,
        );
        p.border(
            r,
            if row.unlocked() {
                faded(tier_accent(row.tier), 0.30)
            } else {
                faded(vd::BORDER_HAIRLINE, 0.65)
            },
            1.0,
            vd::RADIUS_M,
            None,
        );
    }

    let masked = row.masked(hide_secrets);
    draw_trophy_emblem(
        p,
        r.x + 26.0,
        r.y + r.h * 0.5,
        16.0,
        row.tier,
        row.unlocked(),
        masked,
    );

    let right_col_w = 88.0;
    let text_x = r.x + 52.0;
    let text_w = (r.w - 52.0 - right_col_w - 10.0).max(40.0);

    p.push_clip(Rect::new(text_x, r.y + 2.0, text_w, r.h - 4.0));
    let title = if masked {
        "Succès secret"
    } else {
        row.title.as_str()
    };
    p.text(
        title,
        text_x,
        r.y + 23.0,
        ty::LABEL,
        if row.unlocked() { vd::TEXT_PRIMARY } else { vd::TEXT_SECONDARY },
        false,
    );

    if masked {
        p.text(
            "Continuez à jouer pour débloquer ce succès secret.",
            text_x,
            r.y + 44.0,
            ty::CAPTION,
            vd::TEXT_TERTIARY,
            false,
        );
    } else if !row.unlocked() && row.max_value > 1 {
        let cur = row.current_value();
        let prog = Line::<48>::format(format_args!(
            "{cur} / {} · {}%",
            row.max_value, row.percent
        ));
        let bar_w = (text_w * 0.44).clamp(60.0, 130.0);
        let bar_y = r.y + 38.0;
        p.rect(Rect::new(text_x, bar_y, bar_w, 6.0), vd::SURFACE_VOID, 3.0);
        if row.percent > 0 {
            let fill = (bar_w * (f32::from(row.percent) / 100.0)).max(6.0);
            p.rect(Rect::new(text_x, bar_y, fill, 6.0), tier_accent(row.tier), 3.0);
        }
        p.text(
            prog.as_str(),
            text_x + bar_w + 10.0,
            r.y + 45.0,
            ty::CAPTION,
            vd::TEXT_TERTIARY,
            true,
        );
    } else {
        p.text(
            row.description.as_str(),
            text_x,
            r.y + 44.0,
            ty::CAPTION,
            vd::TEXT_TERTIARY,
            false,
        );
    }
    p.pop_clip();

    // Right column: Gamerscore + local unlock date / Imported / Locked.
    let badge = if row.tier == AchievementTier::Mythic && row.gamerscore == 0 {
        Line::<16>::format(format_args!("MYTHIC"))
    } else if row.gamerscore > 0 {
        Line::<16>::format(format_args!("{}G", row.gamerscore))
    } else {
        Line::<16>::new()
    };
    if !badge.as_str().is_empty() {
        p.text_right(
            badge.as_str(),
            r.right() - 12.0,
            r.y + 23.0,
            ty::CAPTION,
            if row.unlocked() {
                tier_accent(row.tier)
            } else {
                vd::TEXT_TERTIARY
            },
            true,
        );
    }
    let status = if row.unlocked() {
        if row.unlocked_date.as_str().is_empty() {
            Line::<24>::format(format_args!("Débloqué"))
        } else {
            row.unlocked_date
        }
    } else if row.percent > 0 {
        Line::<24>::format(format_args!("{}%", row.percent))
    } else {
        Line::<24>::format(format_args!("Verrouillé"))
    };
    p.text_right(
        status.as_str(),
        r.right() - 12.0,
        r.y + 44.0,
        ty::OVERLINE,
        if row.unlocked() {
            ACH_EMERALD
        } else {
            vd::TEXT_DISABLED
        },
        true,
    );

    p.hit(node::ACH_ROW_BASE + row_idx as u32, Part::Row, r);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::FgHealth;

    #[test]
    fn expanded_hud_omits_unknown_gpu_and_formats_known_timings() {
        assert_eq!(timing_line(Some(7.5), 3.2).as_ref().map(Line::as_str), Some("GPU  7,5 ms  |  CPU  3,2 ms"));
        assert_eq!(timing_line(None, 3.2).as_ref().map(Line::as_str), Some("CPU  3,2 ms"));
        assert_eq!(timing_line(Some(7.5), 0.0).as_ref().map(Line::as_str), Some("GPU  7,5 ms"));
        assert!(timing_line(None, 0.0).is_none());
    }

    #[test]
    fn a_saved_choice_reports_the_actual_apply_timing() {
        let message = |id, when| notice_message(ToastKind::SettingSaved(id, when), None, 0, &Settings::defaults());
        assert_eq!(message(SettingId::Vsync, When::Now).as_str(), "Appliqué en direct");
        assert_eq!(message(SettingId::Hdr, When::Start).as_str(), "Enregistré. Prend effet au redémarrage");
        assert!(message(SettingId::FrameGen, When::Start).as_str().contains("Redémarrez le jeu pour lancer la génération d'images Streamline"));
    }

    #[test]
    fn the_hint_and_banner_copy_is_exact() {
        let chord = Settings::defaults();
        let solo = chord.with(SettingId::PadChord, crate::settings::value::OFF);
        assert_eq!(
            hint_text(&chord).as_str(),
            "Graphismes : F10 / Start+Select  ·  Moniteur de performance : F9"
        );
        assert_eq!(
            hint_text(&solo).as_str(),
            "Graphismes : F10  ·  Moniteur de performance : F9"
        );
        assert_eq!(menu_keys(&chord), "F10 / Start+Select");
        assert_eq!(menu_keys(&solo), "F10");
        let (head, tail) = restart_banner_lines(2);
        assert_eq!(
            format!("{} : {tail}", head.as_str()),
            "2 réglages prennent effet au redémarrage : Continuer à jouer ou Redémarrer plus tard"
        );
        assert!(tail.ends_with(RESTART_LATER));
        assert_eq!(
            restart_banner_lines(1).0.as_str(),
            "1 réglage prend effet au redémarrage"
        );
    }

    #[test]
    fn the_fg_health_line_reads_naturally_and_warns_on_trouble() {
        let st = PerfStatus {
            fg: FgHealth::Active,
            fg_factor: 2,
            fg_name: "Skodar",
            reflex_cap_fps: 118,
            ..PerfStatus::default()
        };
        let (l, warn) = fg_line(&st);
        assert_eq!(l.as_str(), "Skodar 2× · Reflex plafonné à 118 FPS");
        assert!(!warn);
        let (uncapped, uncapped_warn) = fg_line(&PerfStatus { reflex_cap_fps: 0, ..st });
        assert_eq!((uncapped.as_str(), uncapped_warn), ("Skodar 2×", false));
        for fg in [FgHealth::Paused, FgHealth::Fallback] {
            assert!(fg_line(&PerfStatus { fg, ..st }).1);
        }
        assert!(!fg_line(&PerfStatus { fg: FgHealth::Off, ..st }).1);
        for (fg_name, label) in [("DLSS", "DLSS"), ("XeSS", "XeSS"), ("Skodar", "Skodar"), ("", "FG")] {
            for fg in [FgHealth::Off, FgHealth::Active, FgHealth::Paused, FgHealth::Fallback] {
                let status = PerfStatus { fg_name, fg, ..st };
                let line = fg_line(&status).0;
                if fg != FgHealth::Off {
                    assert!(line.as_str().starts_with(label));
                }
                assert!(!line.as_str().contains("Smooth") && !line.as_str().contains("Uneven"), "{}", line.as_str());
            }
        }
    }

    fn linear(c: u8) -> f64 {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }

    fn luminance(c: Rgba) -> f64 {
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    fn over(top: Rgba, under: Rgba) -> Rgba {
        let a = f32::from(top.a) / 255.0;
        let mix = |t: u8, u: u8| (f32::from(t) * a + f32::from(u) * (1.0 - a)).round() as u8;
        Rgba { r: mix(top.r, under.r), g: mix(top.g, under.g), b: mix(top.b, under.b), a: 255 }
    }

    #[test]
    fn the_panel_is_opaque_and_its_text_reads_on_it() {
        assert_eq!(OBSIDIAN.a, 255);
        let worst = over(OBSIDIAN, WHITE);
        let card = over(vd::SURFACE_1, worst);
        // The focused row: white on the accent fill, large text, so 3:1 is the bar.
        let (a, b) = (luminance(WHITE), luminance(vd::ACCENT));
        assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 3.0);
        for bg in [worst, card] {
            for fg in [
                vd::TEXT,
                vd::TEXT_DIM,
                vd::TEXT_TERTIARY,
                vd::FOCUS_RING,
                vd::STATUS_DANGER_TEXT,
                vd::WARN,
                vd::OK,
                vd::VRAM,
            ] {
                let (a, b) = (luminance(fg), luminance(bg));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{fg:?} on {bg:?}: {ratio:.2}");
            }
        }
    }

    fn to_linear(c: Rgba) -> [f64; 3] {
        [linear(c.r), linear(c.g), linear(c.b)]
    }

    fn blend_linear(top: Rgba, under: [f64; 3]) -> [f64; 3] {
        let a = f64::from(top.a) / 255.0;
        let t = to_linear(top);
        [0, 1, 2].map(|i| t[i] * a + under[i] * (1.0 - a))
    }

    fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
        let l = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let (a, b) = (l(a), l(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn the_boot_screen_reads_on_its_own_opaque_surface() {
        use crate::prewarm::{COUNT_INK, FILL, HEADING_INK, PERCENT_INK, TITLE_INK, TRACK};
        // The frame is the backdrop: every stop of its gradient, plain and under the glow's strongest stop.
        let plain = BACKDROP_STOPS.map(to_linear);
        let glowing = plain.map(|bg| blend_linear(BACKDROP_GLOW[0], bg));
        for bg in plain.into_iter().chain(glowing) {
            for fg in [HEADING_INK, PERCENT_INK, COUNT_INK, TITLE_INK, vd::TEXT_DIM] {
                let ratio = contrast(blend_linear(fg, bg), bg);
                assert!(ratio >= 4.5, "{fg:?} on the boot surface: {ratio:.2}");
            }
            // The accent fill reads against the surface; the translucent white track is a step, not ink.
            let fill = contrast(blend_linear(FILL, bg), bg);
            assert!(fill >= 3.0, "fill on the boot surface: {fill:.2}");
            let ratio = contrast(blend_linear(FILL, bg), blend_linear(TRACK, bg));
            assert!(ratio >= 1.5, "fill over track on the boot surface: {ratio:.2}");
        }
    }

    #[test]
    fn the_gameplay_pill_reads_over_a_thousand_nit_sky() {
        use crate::prewarm::{HEADING_INK, PERCENT_INK, PILL_PLATE};
        assert!(PILL_PLATE.a >= HUD_PLATE.a);
        for paper in [80.0, 150.0, 203.0, 300.0] {
            let sky = [1000.0 / paper; 3];
            let plate = blend_linear(PILL_PLATE, sky);
            for fg in [HEADING_INK, PERCENT_INK] {
                let ratio = contrast(blend_linear(fg, plate), plate);
                assert!(ratio >= 4.5, "{fg:?} at {paper} nit paper white: {ratio:.2}");
            }
        }
    }

    #[test]
    fn hud_paper_white_reads_over_a_thousand_nit_sky() {
        for paper in [80.0, 150.0, 203.0, 300.0] {
            let sky = [1000.0 / paper; 3];
            let plate = blend_linear(HUD_PLATE, sky);
            assert!(contrast(to_linear(WHITE), plate) >= 4.5, "WHITE at {paper} nits");
            assert!(
                contrast(to_linear(vd::TEXT_PRIMARY), plate) >= 4.5,
                "TEXT_PRIMARY detail rows must meet 4.5:1 at {paper} nits"
            );
        }
    }

    #[test]
    fn detailed_hud_has_no_duplicate_vram_omits_dead_gpu_splits_fg_low1_and_honors_corners_and_specs() {
        use crate::settings::value;
        use crate::shell::OverlayShell;
        use crate::showcase::display_4k;
        use crate::telemetry::HudCorner;
        use larp_ui::primitives::{FramePacket, OutputSpec};
        use larp_ui::text::TextSystem;

        let boot = Settings::defaults().with(SettingId::PerfHud, value::HUD_EXPANDED);
        let mut v = OverlayShell::new(boot, display_4k(), 0.0).view();
        v.hud_vis = 1.0;
        v.hud_morph = 1.0;
        v.stats = PerfStats {
            samples: 60,
            fps: 240.0,
            frame_ms: 4.16,
            gpu_ms: None,
            cpu_ms: 3.4,
            low1_fps: 200.0,
            jitter_ms: 0.2,
        };
        v.status = PerfStatus {
            fg: FgHealth::Active,
            fg_factor: 4,
            fg_name: "Skodar",
            upscaler: "DLSS",
            vram_used_gb: 0.0,
            vram_total_gb: 0.0,
            ram_used_gb: 18.4,
            commit_gb: 28.6,
            specs: Line::format(format_args!("RTX 5090 | v0.7.0 | 3840x2160")),
            ..PerfStatus::default()
        };

        let rate = rate_line_with_status(&v.stats, &v.status);
        assert!(!rate.as_str().contains("VRAM"), "zero VRAM budget must not print: {}", rate.as_str());
        let (details, len) = hud_details(&v);
        let lines: Vec<&str> = details[..len].iter().map(Line::as_str).collect();
        assert_eq!(lines[0], "1 % low  50->200 FPS");
        assert_eq!(lines.last(), Some(&"Mémoire engagée  28,6 Go"));
        assert_eq!(lines[1], "CPU  3,4 ms");
        assert!(lines[2].starts_with("DLSS  |  Skodar 4"), "got: {}", lines[2]);
        assert!(lines.iter().all(|l| !l.contains("VRAM")), "no duplicate VRAM in details: {lines:?}");
        assert!(lines.iter().all(|l| !l.contains("GPU  -")), "no dead GPU - in details: {lines:?}");

        // Without FG active, 1% low is a single FPS number.
        v.status.fg = FgHealth::Off;
        v.status.fg_factor = 1;
        v.stats.gpu_ms = Some(6.2);
        let (details_no_fg, len_no_fg) = hud_details(&v);
        assert_eq!(details_no_fg[0].as_str(), "1 % low  200 FPS");
        assert_eq!(details_no_fg[1].as_str(), "GPU  6,2 ms  |  CPU  3,4 ms");
        assert_eq!(len_no_fg, 4);

        // Compact mode with hud_specs enabled reserves room for the specs strip instead of clipping it.
        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        packet.reset(OutputSpec::new(1920, 1080, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        v.hud_morph = 0.0;
        let compact_with_specs = hud_footprint(&mut p, &v).expect("visible");
        assert_eq!(compact_with_specs.h, HUD_COMPACT_H + HUD_DETAIL_ROW_H);

        // Default corner is TopRight; all five anchors position cleanly inside screen bounds.
        assert_eq!(HudCorner::default(), HudCorner::TopRight);
        for corner in [
            HudCorner::TopLeft,
            HudCorner::TopCenter,
            HudCorner::TopRight,
            HudCorner::BottomLeft,
            HudCorner::BottomRight,
        ] {
            v.status.hud_corner = corner;
            v.hud_morph = 1.0;
            let r = hud_footprint(&mut p, &v).expect("visible");
            if corner.is_center() {
                let expected_x = ((p.full_w() - r.w) * 0.5).max(HUD_MARGIN);
                assert!((r.x - expected_x).abs() < 0.01, "{corner:?}: {r:?}");
            } else if corner.is_right() {
                assert!((r.right() - (p.full_w() - HUD_MARGIN)).abs() < 0.01, "{corner:?}: {r:?}");
            } else {
                assert!((r.x - HUD_MARGIN).abs() < 0.01, "{corner:?}: {r:?}");
            }
            let lane = ToastLane::new(r.x + r.w * 0.5, p.full_h(), Some(r));
            let toast = toast_rect(lane, 300.0, 1.0, 1.0);
            if corner.is_bottom() {
                assert!(
                    (r.bottom() - (p.full_h() - HUD_MARGIN)).abs() < 0.01,
                    "{corner:?}: {r:?}"
                );
                assert!(
                    toast.bottom() + TOAST_GAP <= r.y + 0.01,
                    "{corner:?}: a bottom HUD lifts the toast above it: {toast:?}"
                );
            } else {
                assert!((r.y - HUD_MARGIN).abs() < 0.01, "{corner:?}: {r:?}");
                assert_eq!(
                    toast.bottom(),
                    p.full_h() - TOAST_BOTTOM,
                    "{corner:?}: a top HUD leaves the toast at the bottom"
                );
            }
        }
    }

    #[test]
    fn the_frame_rate_pill_reads_at_4_5_to_1_once_composited_in_linear_light() {
        let glass = blend_linear(OBSIDIAN, to_linear(vd::GLASS_WORST_CASE));
        let scenes = [[0.0; 3], to_linear(vd::GLASS_WORST_CASE), glass];
        for delta in [12.0, -12.0] {
            let (_, ink) = delta_label(delta).expect("label");
            for scene in scenes {
                let plate = blend_linear(faded(vd::SURFACE_VOID, PILL_PLATE), scene);
                let pill = blend_linear(faded(ink, PILL_TINT), plate);
                let ratio = contrast(to_linear(ink), pill);
                assert!(ratio >= 4.5, "{ink:?} over {scene:?}: {ratio:.2}");
            }
            let old = blend_linear(faded(ink, 0.16), to_linear(vd::GLASS_WORST_CASE));
            assert!(contrast(to_linear(ink), old) < 4.5);
        }
    }

    #[test]
    fn the_panel_is_660_design_px_wide_and_never_leaves_the_screen() {
        assert_eq!(box_width(1920.0), PANEL_W);
        assert_eq!(box_width(2560.0), PANEL_W);
        assert_eq!(box_width(3840.0), PANEL_W);
        assert_eq!(box_width(1280.0), PANEL_W);
        assert_eq!(box_width(500.0), 500.0);
        let r = panel_rect(1920.0, 1080.0);
        assert_eq!((r.x, r.y, r.w, r.h), (0.0, 0.0, PANEL_W, 1080.0));
        let r = panel_rect(500.0, 1080.0);
        assert_eq!((r.x, r.w), (0.0, 500.0));
    }

    #[test]
    fn the_frame_rate_delta_reads_plus_or_minus_in_mint_or_coral() {
        let (gain, mint) = delta_label(8.2).expect("gain");
        assert_eq!((gain.as_str(), mint), ("+8 FPS", vd::STATUS_SUCCESS));
        let (loss, coral) = delta_label(-4.6).expect("loss");
        assert_eq!((loss.as_str(), coral), ("-5 FPS", vd::ACCENT_CORAL));
        assert!(delta_label(0.4).is_none());
        assert!(delta_label(-0.4).is_none());
    }

    #[test]
    fn the_fg_camera_warning_toast_names_the_selected_mode_and_fits_720p() {
        use larp_ui::primitives::{FramePacket, OutputSpec};
        use larp_ui::text::TextSystem;

        let projection = Settings::defaults().with(SettingId::FgCamera, value::FG_CAMERA_PROJECTION);
        let message = notice_message(ToastKind::FgCameraWarning, None, 0, &projection);
        assert_eq!(message.as_str(), "Attention : la projection peut flouter la route derrière les voitures");

        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        packet.reset(OutputSpec::new(1280, 720, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        let lane = ToastLane::new(640.0, 720.0, None);
        let mw = p.measure(message.as_str(), ty::BODY, false);
        let r = toast_rect(lane, 20.0 + mw + 20.0, 1.0, 1.0);
        assert!(r.x >= 0.0 && r.right() <= 1280.0, "{r:?}");
        assert!(r.bottom() <= 720.0 - TOAST_BOTTOM + 0.01, "{r:?}");
    }

    #[test]

    fn stacked_toasts_keep_their_gap_at_every_pair_of_fade_levels() {
        let huds = [
            None,
            Some(Rect::new(760.0, 4.0, 400.0, 56.0)),
            Some(Rect::new(700.0, 1080.0 - 4.0 - 190.0, 520.0, 190.0)),
        ];
        let levels = || (0..=50).map(|i| i as f32 / 50.0);
        for hud in huds {
            for motion in [0.0, 1.0] {
                for (hint_level, notice_level) in levels().flat_map(|a| levels().map(move |b| (a, b))) {
                    let mut lane = ToastLane::new(960.0, 1080.0, hud);
                    let hint = toast_rect(lane, 420.0, hint_level, motion);
                    lane.above[0] = Some(hint);
                    let notice = toast_rect(lane, 640.0, notice_level, motion);
                    lane.above[1] = Some(notice);
                    let top = achievement_toast_rect(
                        lane, 1920.0, 1080.0, 0.0, 400.0, 68.0, AchievementToastPosition::TopCenter, notice_level, motion,
                    );
                    let bottom = achievement_toast_rect(
                        lane,
                        1920.0,
                        1080.0,
                        0.0,
                        400.0,
                        68.0,
                        AchievementToastPosition::BottomCenter,
                        1.0,
                        motion,
                    );
                    // System toasts stack upwards from the bottom edge; the achievement card at a bottom
                    // position goes above them, at a top position it stays under a top HUD.
                    for r in [hint, notice, top, bottom] {
                        assert!([r.x, r.y, r.w, r.h].iter().all(|n| n.is_finite()) && r.y >= 0.0, "{r:?}");
                        if let Some(h) = hud {
                            let apart = r.bottom() <= h.y
                                || r.y >= h.bottom()
                                || r.right() <= h.x
                                || r.x >= h.right();
                            assert!(apart, "{r:?} over {h:?}");
                        }
                    }
                    assert!(
                        hint.bottom() <= 1080.0 - TOAST_BOTTOM + TOAST_SLIDE + 0.01,
                        "{hint:?}"
                    );
                    assert!(
                        notice.bottom() + TOAST_GAP <= hint.y + 0.01,
                        "{hud:?} {hint_level} {notice_level}: {notice:?} {hint:?}"
                    );
                    assert!(
                        bottom.bottom() + TOAST_GAP <= notice.y + 0.01,
                        "{hud:?}: {bottom:?} {notice:?}"
                    );
                    assert!(top.y >= TOAST_TOP - TOAST_SLIDE - 0.01, "{top:?}");
                }
            }
        }
    }

    #[test]
    fn every_blurb_is_plain_and_fits_its_card_in_the_narrowest_box() {
        use crate::settings::SettingId;
        use larp_ui::primitives::{FramePacket, OutputSpec};
        use larp_ui::text::TextSystem;
        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        packet.reset(OutputSpec::new(1920, 1080, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        let inner = PANEL_INNER_W;
        let mut wide = Vec::new();
        let settings = Settings::defaults();
        let standard = SettingId::ALL
            .into_iter()
            .map(|id| (id, settings.blurb(id)));
        let backend = SettingId::StreamlineFg;
        let backend_blurbs = (0..backend.spec().options.len())
            .map(|i| (backend, settings.with(backend, i as u16).blurb(backend)));
        let fg_camera = SettingId::FgCamera;
        let fg_camera_blurbs = (0..fg_camera.spec().options.len())
            .map(|i| (fg_camera, settings.with(fg_camera, i as u16).blurb(fg_camera)));
        for (id, lines) in standard.chain(backend_blurbs).chain(fg_camera_blurbs) {
            for line in lines {
                assert!(!line.is_empty(), "{id:?}");
                assert!(!line.contains("LARP_"), "{id:?}: {line}");
                let w = p.measure(line, ty::HINT, false);
                if w > inner {
                    wide.push(format!("{id:?}: {line} ({w:.0})"));
                }
            }
        }
        assert!(wide.is_empty(), "wider than the card's {inner}: {wide:#?}");
    }

    #[test]
    fn the_fallback_tab_labels_fit_the_narrowest_sheet() {
        use larp_ui::primitives::{FramePacket, OutputSpec};
        use larp_ui::text::TextSystem;
        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        packet.reset(OutputSpec::new(1280, 720, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        let width: f32 = Tab::ALL.iter()
            .map(|tab| p.measure(tab.short_label(), TAB_TYPE, false) + TAB_PAD)
            .sum();
        assert!(width <= PANEL_INNER_W, "{width}");
    }

    #[test]

    fn the_button_rows_and_the_footer_labels_fit_the_panel() {
        use larp_ui::primitives::{FramePacket, OutputSpec};
        use larp_ui::text::TextSystem;
        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        packet.reset(OutputSpec::new(1920, 1080, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        // A button row keeps its chevron and 60 px of air after the label.
        for label in [EXPORT_LABEL, BUNDLE_LABEL, EXIT_GAME_LABEL, BACK_LABEL, RESET_LABEL] {
            let w = p.measure(label, ty::ROW, false);
            assert!(w + 60.0 <= PANEL_INNER_W, "{label} is {w:.0} wide in a {PANEL_INNER_W:.0} row");
        }
        let confirm = p.measure(EXIT_CONFIRM_LABEL, PROMPT_TYPE, false);
        assert!(confirm + 2.0 * (PANEL_PAD + ROW_INSET) <= PANEL_W, "{confirm}");
        assert!(BUNDLE_LABEL.contains(bundle::HOTKEY));
        assert!(bundle::BUTTON_LABEL.contains(bundle::HOTKEY));
    }

    #[test]
    fn the_rows_scroll_only_as_far_as_the_focused_row_needs() {
        assert_eq!(row_scroll(9.0 * ROW_H, 10, 10.0 * ROW_H), 0.0);
        let view = 4.0 * ROW_H;
        assert_eq!(row_scroll(0.0, 10, view), 0.0);
        assert_eq!(row_scroll(3.0 * ROW_H, 10, view), 0.0);
        for i in 0..10 {
            let focus_y = i as f32 * ROW_H;
            let s = row_scroll(focus_y, 10, view);
            let top = focus_y - s;
            assert!(top >= 0.0 && top + ROW_H - ROW_GAP <= view, "row {i}: scroll {s}");
            assert!(s <= 10.0 * ROW_H - ROW_GAP - view);
        }
        assert_eq!(row_scroll(9.0 * ROW_H, 10, view), 10.0 * ROW_H - ROW_GAP - view);
    }

    #[test]
    fn f9_hud_shows_base_to_output_fps_split_specs_strip_and_local_bug_toast() {
        use crate::bundle::BundleNotice;
        use crate::line::Line;
        use crate::telemetry::{FgHealth, PerfStats, PerfStatus};

        let mut status = PerfStatus::default();
        status.fg = FgHealth::Active;
        status.fg_factor = 4;
        status.fg_name = "Skodar";
        status.specs = Line::format(format_args!("RTX 5090 | drv 621.01 | v0.7.0 | 3840x2160 | DLSS + Skodar 4x"));

        let stats = PerfStats {
            samples: 60,
            fps: 240.0,
            low1_fps: 200.0,
            frame_ms: 4.16,
            cpu_ms: 3.0,
            gpu_ms: Some(3.5),
            jitter_ms: 0.2,
        };
        let line = rate_line_with_status(&stats, &status);
        assert_eq!(line.as_str(), "60->240 FPS (4x) | 4.2 ms");
        assert_eq!(rate_line_with_status(&stats, &PerfStatus::default()).as_str(), "240 FPS | 4.2 ms");
        assert!(status.specs.as_str().contains("Skodar 4x"), "got: {}", status.specs.as_str());

        let msg = notice_message(
            ToastKind::Bundle(BundleNotice::saved("bug-repro-20261216.zip")),
            None,
            0,
            &Settings::defaults(),
        );
        assert!(msg.as_str().contains("bug-repro-20261216.zip"), "got: {}", msg.as_str());
        assert!(msg.as_str().contains("rien n'est envoyé"), "got: {}", msg.as_str());
    }

    #[test]
    fn classic_hud_renders_the_glass_pill_and_card_with_both_fps_readings() {
        use crate::shell::OverlayShell;
        use crate::showcase::display_4k;
        use crate::telemetry::HudCorner;
        use larp_ui::primitives::{FramePacket, Kind, OutputSpec, pack_radius};
        use larp_ui::text::TextSystem;

        let settings =
            Settings::defaults().with(SettingId::PerfOverlayStyle, value::PERF_STYLE_CLASSIC);
        let mut v = OverlayShell::new(settings, display_4k(), 0.0).view();
        v.hud_vis = 1.0;
        v.hud_morph = 0.0;
        v.stats = mini_stats(96.0, 10.4);
        v.status = PerfStatus {
            fg: FgHealth::Active,
            fg_factor: 2,
            fg_name: "DLSS",
            upscaler: "DLSS RR",
            rt: true,
            hdr: true,
            vram_used_gb: 15.0,
            vram_total_gb: 16.0,
            ..PerfStatus::default()
        };
        v.spark = [10.4; SPARK_FRAMES];
        v.spark[SPARK_FRAMES - 3] = 21.0;
        v.spark_n = SPARK_FRAMES;
        assert_eq!(classic_rate_line(&v).as_str(), "48->96 FPS · 10.4 ms");
        assert_eq!(classic_fps(&v).as_str(), "48->96");

        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        for corner in [
            HudCorner::TopLeft,
            HudCorner::TopCenter,
            HudCorner::TopRight,
            HudCorner::BottomLeft,
            HudCorner::BottomRight,
        ] {
            v.status.hud_corner = corner;
            v.sheet = 1.0;
            packet.reset(OutputSpec::new(1920, 1080, 1), 1);
            let mut p = Painter::new(&mut packet, &mut text);
            let pill = hud_footprint(&mut p, &v).unwrap();
            assert_eq!(pill.h, CLASSIC_HUD_COMPACT_H);
            assert!(pill.x >= v.sheet_visible_w(p.full_w()), "{corner:?}: {pill:?} over the panel");
            assert!(pill.right() <= p.full_w(), "{corner:?}: {pill:?}");
            let rate = classic_rate_line(&v);
            let chip_w = chips_width(&mut p, &chips(&v.status));
            assert!(pill.w >= p.measure(rate.as_str(), ty::LABEL, true) + chip_w + 63.0);
            p.begin_slot(SLOT_CORNER);
            hud(&mut p, &v);
            assert_eq!(p.error(), None);
            assert!(
                packet
                    .quads()
                    .iter()
                    .any(|q| q.kind() == Kind::Glass && q.radii == [pack_radius(22.0); 4])
            );
            for color in [
                vd::STATUS_SUCCESS,
                vd::ACCENT_CYAN,
                vd::STATUS_EXPERIMENTAL,
                vd::STATUS_INFO,
            ] {
                assert!(packet.quads().iter().any(|q| q.color[0] == color.pack()));
            }
        }
        v.hud_morph = 1.0;
        packet.reset(OutputSpec::new(1920, 1080, 1), 2);
        let mut p = Painter::new(&mut packet, &mut text);
        let card = hud_footprint(&mut p, &v).unwrap();
        assert_eq!((card.w, card.h), (420.0, 366.0));
        assert!(p.measure(classic_fps(&v).as_str(), ty::TITLE_L, true) < card.w - 150.0);
        p.begin_slot(SLOT_CORNER);
        hud(&mut p, &v);
        assert_eq!(p.error(), None);
        assert!(packet.quads().iter().any(|q| q.kind() == Kind::Glass));
        for color in [vd::ACCENT_CYAN, vd::ACCENT_CORAL] {
            assert!(
                packet
                    .quads()
                    .iter()
                    .any(|q| q.kind() == Kind::SparklineSeg && q.color[0] == color.pack())
            );
        }
        assert!(spark_range(35.0) > 35.0);

        v.status.fg = FgHealth::Off;
        v.stats = mini_stats(60.0, 16.7);
        assert_eq!(classic_rate_line(&v).as_str(), "60 FPS · 16.7 ms");
        assert_eq!(classic_fps(&v).as_str(), "60");
    }

    fn mini_status(vram_used_gb: f32, vram_total_gb: f32, ram_used_gb: f32) -> PerfStatus {
        PerfStatus { vram_used_gb, vram_total_gb, ram_used_gb, ..PerfStatus::default() }
    }

    fn mini_stats(fps: f32, frame_ms: f32) -> PerfStats {
        PerfStats { samples: 60, fps, frame_ms, ..PerfStats::default() }
    }

    #[test]
    fn the_mini_pill_appends_compact_vram_and_ram_to_the_rate() {
        let generated = PerfStatus { fg: FgHealth::Active, fg_factor: 2, ..mini_status(14.2, 32.0, 18.4) };
        assert_eq!(
            rate_line_with_status(&mini_stats(131.0, 7.6), &generated).as_str(),
            "66->131 FPS (2x) | 7.6 ms | VRAM 14.2/32G | RAM 18.4G"
        );
        assert_eq!(
            rate_line_with_status(&mini_stats(65.0, 15.4), &mini_status(8.4, 11.8, 12.0)).as_str(),
            "65 FPS | 15.4 ms | VRAM 8.4/11.8G | RAM 12.0G"
        );
        assert_eq!(
            rate_line_with_status(&PerfStats::default(), &mini_status(14.2, 32.0, 18.4)).as_str(),
            "-- FPS | -- ms | VRAM 14.2/32G | RAM 18.4G"
        );
        for (total, shown) in [
            (32.0, "32G"),
            (31.96, "32G"),
            (24.04, "24G"),
            (16.0, "16G"),
            (0.97, "1G"),
            (31.4, "31.4G"),
            (23.94, "23.9G"),
            (11.8, "11.8G"),
            (0.5, "0.5G"),
        ] {
            let line = rate_line_with_status(&mini_stats(65.0, 15.4), &mini_status(0.0, total, 0.0));
            assert_eq!(line.as_str(), format!("65 FPS | 15.4 ms | VRAM 0.0/{shown}"), "{total}");
        }
    }

    #[test]
    fn the_mini_pill_leaves_out_vram_and_ram_it_has_no_reading_for() {
        let stats = mini_stats(65.0, 15.4);
        let bare = "65 FPS | 15.4 ms";
        assert_eq!(rate_line_with_status(&stats, &PerfStatus::default()).as_str(), bare);
        for total in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(rate_line_with_status(&stats, &mini_status(14.2, total, 0.0)).as_str(), bare, "total {total}");
            assert_eq!(
                rate_line_with_status(&stats, &mini_status(14.2, total, 18.4)).as_str(),
                "65 FPS | 15.4 ms | RAM 18.4G",
                "total {total}"
            );
        }
        for used in [-0.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(rate_line_with_status(&stats, &mini_status(used, 32.0, 0.0)).as_str(), bare, "used {used}");
        }
        for ram in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                rate_line_with_status(&stats, &mini_status(14.2, 32.0, ram)).as_str(),
                "65 FPS | 15.4 ms | VRAM 14.2/32G",
                "ram {ram}"
            );
            assert_eq!(rate_line_with_status(&stats, &mini_status(14.2, 0.0, ram)).as_str(), bare, "ram {ram}");
        }
    }

    #[test]

    fn the_compact_card_holds_its_widest_rate_unclipped_at_1080p_1440p_and_4k() {
        use crate::host::DisplayInfo;
        use crate::settings::value;
        use crate::shell::OverlayShell;
        use crate::showcase::display_4k;
        use larp_ui::primitives::{FramePacket, OutputSpec};
        use larp_ui::text::TextSystem;

        let widest = "240->960 FPS (4x) | 104.2 ms | VRAM 123.4/127.5G | RAM 255.9G";
        let status = PerfStatus { fg: FgHealth::Active, fg_factor: 4, ..mini_status(123.4, 127.5, 255.9) };
        let stats = mini_stats(960.0, 104.2);
        assert_eq!(rate_line_with_status(&stats, &status).as_str(), widest);
        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        for (width, height) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            let display = DisplayInfo { width, height, ..display_4k() };
            let boot = Settings::defaults().with(SettingId::PerfHud, value::HUD_COMPACT);
            let mut v = OverlayShell::new(boot, display, 0.0).view();
            v.hud_vis = 1.0;
            v.hud_morph = 0.0;
            v.stats = stats;
            v.status = status;
            packet.reset(OutputSpec::new(width, height, 1), 1);
            let mut p = Painter::new(&mut packet, &mut text);
            let (fps, ms) = hud_compact_text(&v);
            assert_eq!((fps.as_str(), ms.as_str()), ("240→960", "104,2 ms"));
            let content = p.measure(fps.as_str(), ty::SECTION, true)
                + 5.0
                + p.measure("fps", ty::CAPTION, false)
                + 10.0
                + p.measure(ms.as_str(), ty::CAPTION, true);
            let r = hud_footprint(&mut p, &v).expect("a shown card has a footprint");
            assert!(r.w >= HUD_COMPACT_W, "{width}x{height}: {r:?}");
            assert!(
                r.w - 24.0 >= content - 0.01,
                "{width}x{height}: the card is narrower than its rate line"
            );
            assert_eq!(
                r.h, HUD_COMPACT_H,
                "{width}x{height}: the card grew without details"
            );
            assert!(
                (r.right() - (p.full_w() - HUD_MARGIN)).abs() < 0.01 && r.y == HUD_MARGIN,
                "{width}x{height}: {r:?}"
            );
            overlay(&mut p, &v);
            assert!(p.error().is_none(), "{width}x{height}");
        }
        let mut v = OverlayShell::new(Settings::defaults(), display_4k(), 0.0).view();
        v.stats = mini_stats(76.0, 13.1);
        assert_eq!(hud_compact_text(&v).0.as_str(), "76");
        v.stats.low1_fps = 30.0;
        assert!(hud_unsteady(&v.stats));
        v.stats.low1_fps = 61.0;
        assert!(!hud_unsteady(&v.stats));
    }

    #[test]
    fn top_center_hud_and_shader_toast_toggle_behave_as_configured() {
        use crate::host::DisplayInfo;
        use crate::prewarm::{PrewarmLook, PrewarmView};
        use crate::settings::value;
        use crate::shell::OverlayShell;
        use crate::showcase::display_4k;
        use crate::telemetry::HudCorner;
        use larp_ui::primitives::{FramePacket, OutputSpec};
        use larp_ui::text::TextSystem;

        let display = DisplayInfo { width: 1920, height: 1080, ..display_4k() };
        let boot_cfg = Settings::defaults()
            .with(SettingId::PerfHud, value::HUD_COMPACT)
            .with(SettingId::ShaderToast, value::OFF);
        let mut v = OverlayShell::new(boot_cfg, display, 0.0).view();
        v.hud_vis = 1.0;
        v.hud_morph = 0.0;
        v.stats = mini_stats(90.0, 11.1);
        v.status = PerfStatus { hud_corner: HudCorner::TopCenter, ..PerfStatus::default() };
        let mut packet = FramePacket::with_capacity();
        let mut text = TextSystem::new();
        packet.reset(OutputSpec::new(1920, 1080, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        let r = hud_footprint(&mut p, &v).expect("top-center hud has a footprint");
        let center = r.x + r.w * 0.5;
        assert!((center - p.full_w() * 0.5).abs() < 0.5, "expected centered x, got {r:?}");
        assert_eq!(r.y, HUD_MARGIN);

        // With ShaderToast = OFF, gameplay Banner is suppressed (SLOT_TOP stays clear), while Boot screen still renders.
        v.hud_vis = 0.0;
        v.hint = 0.0;
        v.notice = 0.0;
        v.sheet = 0.0;
        v.prewarm = Some(PrewarmView {
            t: 0.5,
            level: 1.0,
            look: PrewarmLook::Banner,
            made: 10,
            of: 100,
            fill: 0.1,
            title: Line::format(format_args!("COMPILATION DES PIPELINES")),
            loading_cache: false,
            reduce_motion: false,
        });
        packet.reset(OutputSpec::new(1920, 1080, 1), 2);
        {
            let mut p = Painter::new(&mut packet, &mut text);
            overlay(&mut p, &v);
        }
        packet.finish();
        assert_eq!(packet.slot_mask() & SLOT_TOP, 0, "shader toast OFF must suppress PrewarmLook::Banner");

        v.prewarm = Some(PrewarmView {
            t: 0.5,
            level: 1.0,
            look: PrewarmLook::Boot,
            made: 10,
            of: 100,
            fill: 0.1,
            title: Line::format(format_args!("COMPILATION DES PIPELINES")),
            loading_cache: false,
            reduce_motion: false,
        });
        packet.reset(OutputSpec::new(1920, 1080, 1), 3);
        {
            let mut p = Painter::new(&mut packet, &mut text);
            overlay(&mut p, &v);
        }
        packet.finish();
        assert_ne!(packet.slot_mask() & SLOT_MIDDLE, 0, "shader toast OFF must never suppress boot hold screen");
    }

    #[test]
    fn every_device_has_a_glyph_for_every_cue() {
        for d in [Device::Xbox, Device::PlayStation, Device::Keyboard] {
            let faces: Vec<_> = CUES.iter().map(|&c| glyph_for(d, c)).collect();
            for (i, a) in faces.iter().enumerate() {
                for b in &faces[i + 1..] {
                    assert_ne!(a, b, "{d:?}");
                }
            }
        }
    }
}
