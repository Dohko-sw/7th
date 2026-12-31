//! The benchmark painting (`docs/ingame-ui-v3.md`, section 6): the live strip
//! while a run is on and the full-screen results.

use larp_bench::ui::{Bound, Health, MarkKind, Memory, Phases, ProposalView, RunSummary, SceneSummary, SendState, TRACE_POINTS};
use larp_ui::hits::Part;
use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken, ty, vd};
use larp_ui::views::Painter;

use crate::bench::{self, BenchState, ResultsAction};
use crate::input::Device;
use crate::line::Line;
use crate::paint::{
    Cue, PROMPT_H, PROMPT_KEY_TYPE, PROMPT_TYPE, View, WHITE, backdrop, faded, prompt_glyph, prompt_item,
    prompt_plate,
};
use crate::prewarm;
use crate::shell::node;

/// The live strip at the bottom of the screen: 196 design px (zone line, trace,
/// big FPS, facts row, progress), or the short form with the graph off.
pub const STRIP_H: f32 = 196.0;
pub const STRIP_SHORT_H: f32 = 112.0;
/// The trace's FPS scale: the top of a trace is this many FPS.
const TRACE_TOP_FPS: f32 = 120.0;
const SIXTY: f32 = 60.0;
const THIRTY: f32 = 30.0;

const BIG: TypeToken = TypeToken {
    size: 88.0,
    line: 96.0,
    semibold: true,
};
const HEADLINE: TypeToken = TypeToken {
    size: 68.0,
    line: 76.0,
    semibold: true,
};
const SUMMARY: TypeToken = TypeToken {
    size: 46.0,
    line: 54.0,
    semibold: true,
};
const SENTENCE: TypeToken = TypeToken {
    size: 25.0,
    line: 34.0,
    semibold: false,
};
const FACT: TypeToken = TypeToken {
    size: 60.0,
    line: 66.0,
    semibold: true,
};
const FACT_LABEL: TypeToken = TypeToken {
    size: 21.0,
    line: 28.0,
    semibold: false,
};
const SCENE_NAME: TypeToken = TypeToken {
    size: 34.0,
    line: 40.0,
    semibold: true,
};
/// 1000 / ms as a 0..1 height on a trace whose top is `TRACE_TOP_FPS`.
fn fps_level(ms: f32) -> f32 {
    if ms <= 0.0 {
        return 0.0;
    }
    (1000.0 / ms / TRACE_TOP_FPS).clamp(0.0, 1.0)
}

fn level_y(r: Rect, level: f32) -> f32 {
    r.bottom() - r.h * level.clamp(0.0, 1.0)
}

/// The 60 and 30 FPS reference lines, labelled at the right edge.
fn reference_lines(p: &mut Painter, r: Rect, labels: bool) {
    for (fps, label) in [(SIXTY, "60"), (THIRTY, "30")] {
        let y = level_y(r, fps / TRACE_TOP_FPS);
        p.rect(Rect::new(r.x, y, r.w, 1.0), faded(vd::TEXT_FAINT, 0.7), 0.0);
        if labels {
            p.text(
                label,
                r.right() + 6.0,
                y + 4.0,
                ty::KEYCAP,
                vd::TEXT_FAINT,
                true,
            );
        }
    }
}

/// A trace of `ms` per bucket as a line, `step` buckets per segment.
fn trace(p: &mut Painter, r: Rect, ms: &[f32], step: usize, width: f32, color: Rgba) {
    let n = ms.len();
    if n < 2 {
        return;
    }
    let step = step.max(1);
    let dx = r.w / (n - 1) as f32;
    let mut prev = [r.x, level_y(r, fps_level(ms[0]))];
    let mut i = step;
    while i < n {
        let next = [r.x + i as f32 * dx, level_y(r, fps_level(ms[i]))];
        p.segment(prev, next, width, color);
        prev = next;
        i += step;
    }
    if (n - 1) % step != 0 {
        let next = [r.right(), level_y(r, fps_level(ms[n - 1]))];
        p.segment(prev, next, width, color);
    }
}

/// A hitch mark: a `bad` circle at the bucket, the ms beside it.
fn hitch_circle(
    p: &mut Painter,
    r: Rect,
    bucket: usize,
    buckets: usize,
    ms: f32,
    big: bool,
    picked: bool,
) {
    if buckets < 2 {
        return;
    }
    let x = r.x + r.w * bucket as f32 / (buckets - 1) as f32;
    let y = level_y(r, fps_level(ms)).max(r.y + 8.0);
    let d = if big { 14.0 } else { 10.0 };
    p.rect(
        Rect::new(x - d * 0.5, y - d * 0.5, d, d),
        vd::BAD,
        vd::RADIUS_PILL,
    );
    if picked {
        p.border(
            Rect::new(x - d, y - d, 2.0 * d, 2.0 * d),
            WHITE,
            2.0,
            vd::RADIUS_PILL,
            None,
        );
    }
    let label: Line<16> = Line::format(format_args!("{ms:.0} ms"));
    let token = if big { ty::CAPTION } else { ty::KEYCAP };
    let tw = p.measure(label.as_str(), token, true);
    let lx = (x + d * 0.5 + 4.0).min(r.right() - tw);
    p.text(label.as_str(), lx, y - d * 0.5 - 2.0, token, vd::BAD, true);
}

/// A microstutter tick: 2.5 px of `bad` at the base line.
fn micro_tick(p: &mut Painter, r: Rect, bucket: usize, buckets: usize) {
    if buckets < 2 {
        return;
    }
    let x = r.x + r.w * bucket as f32 / (buckets - 1) as f32;
    p.rect(
        Rect::new(x - 1.25, r.bottom() - 8.0, 2.5, 8.0),
        vd::BAD,
        0.0,
    );
}

fn health_color(health: Health) -> Rgba {
    match health {
        Health::Good => vd::TEXT,
        Health::Fair => vd::WARN,
        Health::Poor => vd::BAD,
    }
}

fn fps_text(fps: f32) -> Line<16> {
    Line::format(format_args!("{fps:.0}"))
}

fn count_text(n: u32) -> Line<16> {
    Line::format(format_args!("{n}"))
}

const LOADING_TITLE: &str = "CHARGEMENT DU MONDE";
const LOADING_HELP: &str = "La caméra part dès que la scène est chargée. Rien n'est mesuré avant.";
/// From the title's baseline down to the scene's name, and from there to the bar.
const LOADING_NAME_GAP: f32 = 58.0;
const LOADING_BAR_GAP: f32 = 34.0;

/// The screen while a run is on: the loading screen over the whole picture until the scene is
/// loaded, the live strip under it as it comes off.
pub(crate) fn live(p: &mut Painter, v: &View, bench: Option<&BenchState>) {
    let cover = bench.map_or(0.0, |b| b.cover.value(v.t).clamp(0.0, 1.0));
    if cover < 1.0 {
        live_strip(p, v, bench);
    }
    if cover > crate::paint::VISIBLE
        && let Some(b) = bench
    {
        loading_screen(p, v, b, cover);
    }
}

/// The launcher's backdrop, opaque, with the logo, the scene and how far its load is.
fn loading_screen(p: &mut Painter, v: &View, b: &BenchState, level: f32) {
    let (fw, fh) = (p.full_w(), p.full_h());
    p.set_opacity(level);
    backdrop(p, Rect::new(0.0, 0.0, fw, fh));
    let bar = prewarm::boot_bar(fw, fh);
    let cx = fw * 0.5;
    let name_y = bar.y - LOADING_BAR_GAP;
    let title_y = name_y - LOADING_NAME_GAP;
    p.logo(cx - prewarm::LOGO * 0.5, title_y - prewarm::LOGO_GAP - prewarm::LOGO, prewarm::LOGO);
    p.text_center(LOADING_TITLE, cx, title_y, prewarm::HEADING, prewarm::TITLE_INK);
    let empty = Default::default();
    let s = b.snapshot.as_ref().unwrap_or(&empty);
    let name = if s.scene_name.is_empty() { "Benchmark" } else { s.scene_name.as_str() };
    p.text_center(name, cx, name_y, SCENE_NAME, vd::TEXT);

    let load = b.load.value(v.t).clamp(0.0, 1.0);
    p.rect(bar, prewarm::TRACK, prewarm::BAR_RADIUS);
    let w = bar.w * load;
    if w >= 1.0 {
        let fill = Rect::new(bar.x, bar.y, w, bar.h);
        p.gradient(fill, [prewarm::FILL, prewarm::FILL, prewarm::FILL_LIGHT], 90.0, prewarm::BAR_RADIUS.min(w * 0.5));
    }
    let y = bar.bottom() + prewarm::READOUT_GAP + prewarm::PERCENT.size * 0.72;
    p.text(bench::scene_line(s).as_str(), bar.x, y - 4.0, prewarm::COUNT, prewarm::COUNT_INK, true);
    let percent: Line<8> = Line::format(format_args!("{:.0}%", load * 100.0));
    p.text_right(percent.as_str(), bar.right(), y, prewarm::PERCENT, prewarm::PERCENT_INK, true);
    p.text_center(LOADING_HELP, cx, y + prewarm::HELP_GAP, prewarm::HELP, vd::TEXT_DIM);
    screen_prompts(p, v.device, &[("Échap", Some(Cue::Back), "Arrêter")]);
    p.set_opacity(1.0);
}

/// The live strip while a run is on, and the small `Échap Arrêter` prompt above it:
/// the zone and its time left, the last 8 s of frame times, the big FPS, a row
/// of facts (CPU and GPU time, memory, pipelines, draws) and the run's progress.
pub(crate) fn live_strip(p: &mut Painter, v: &View, bench: Option<&BenchState>) {
    let (fw, fh) = (p.full_w(), p.full_h());
    let empty = BenchState::default();
    let b = bench.unwrap_or(&empty);
    let snap = b.snapshot;
    let graph_on = b.live_graph;
    let h = if graph_on { STRIP_H } else { STRIP_SHORT_H };
    let strip = Rect::new(0.0, fh - h, fw, h);
    p.set_opacity(1.0);
    backdrop(p, strip);
    p.rect(Rect::new(0.0, strip.y, fw, 3.0), vd::ACCENT, 0.0);

    // The prompt, a small bar at the strip's top left.
    let key_w = p.measure("Échap", PROMPT_KEY_TYPE, false) + 16.0;
    let label_w = p.measure("Arrêter", PROMPT_TYPE, false);
    let prompt = Rect::new(
        0.0,
        strip.y - 36.0,
        40.0 + key_w + 8.0 + label_w + 24.0,
        36.0,
    );
    let cy = prompt.y + 18.0;
    prompt_plate(p, prompt);
    let gw = prompt_glyph(p, v.device, "Échap", Some(Cue::Back), 40.0, cy);
    prompt_item(p, gw, "Arrêter", 40.0, cy);

    let x = 40.0;
    let Some(s) = snap else {
        p.text("Benchmark", x, strip.y + 58.0, SCENE_NAME, vd::TEXT, false);
        p.text(
            "En attente du moteur…",
            x,
            strip.y + 88.0,
            ty::BODY,
            vd::TEXT_DIM,
            false,
        );
        return;
    };
    let name = if s.scene_name.is_empty() {
        "Benchmark"
    } else {
        s.scene_name.as_str()
    };
    p.text(name, x, strip.y + 58.0, SCENE_NAME, vd::TEXT, false);
    let sub = bench::phase_line(&s);
    p.text(
        sub.as_str(),
        x,
        strip.y + 88.0,
        ty::BODY,
        vd::TEXT_DIM,
        true,
    );
    if !graph_on {
        progress_bar(p, Rect::new(x, strip.bottom() - 14.0, fw - 2.0 * x, 4.0), b.progress);
        return;
    }

    // The big FPS at the right, its labels under it.
    let big = fps_text(s.fps_real);
    let right = fw - 40.0;
    let value_left = p.text_right(big.as_str(), right, strip.y + 92.0, BIG, vd::TEXT, true);
    p.text_right(
        "FPS réels",
        right,
        strip.y + 118.0,
        ty::HINT,
        vd::TEXT_DIM,
        false,
    );
    if let Some(shown) = s.fps_shown {
        let line: Line<48> = Line::format(format_args!("{shown:.0} avec génération d'images"));
        p.text_right(
            line.as_str(),
            right,
            strip.y + 138.0,
            ty::HINT,
            vd::TEXT_DIM,
            true,
        );
    }

    // The trace of the last 8 s between the texts, the CPU and GPU times of the
    // last second as thin levels over it.
    let gx = 520.0;
    let gr = (value_left - 80.0).max(gx + 200.0);
    let graph = Rect::new(gx, strip.y + 22.0, gr - gx, 96.0);
    reference_lines(p, graph, true);
    let n = usize::from(s.recent_len).min(TRACE_POINTS);
    if n >= 2 {
        trace(p, graph, &s.recent[..n], 1, 2.0, vd::ACCENT);
        for &(bucket, ms) in s
            .recent_hitches
            .iter()
            .take(usize::from(s.recent_hitch_len))
        {
            hitch_circle(p, graph, usize::from(bucket).min(n - 1), n, ms, true, false);
        }
        for &bucket in s.recent_micro.iter().take(usize::from(s.recent_micro_len)) {
            micro_tick(p, graph, usize::from(bucket).min(n - 1), n);
        }
    }
    for (ms, label, color) in [
        (s.phases.cpu_ms, "CPU", vd::WARN),
        (s.phases.gpu_ms, "GPU", vd::VRAM),
    ] {
        let level = fps_level(ms);
        if ms <= 0.0 || level >= 1.0 {
            continue;
        }
        let y = level_y(graph, level);
        p.rect(Rect::new(graph.x, y, graph.w, 1.0), faded(color, 0.75), 0.0);
        p.text(label, graph.x + 4.0, y - 3.0, ty::KEYCAP, color, false);
    }

    // The facts row, then the run's progress along the bottom.
    let mut facts = [Line::<64>::new(); bench::MAX_FACTS];
    let count = bench::live_facts(&s, &mut facts);
    let mut fx = x;
    let facts_y = strip.y + 162.0;
    for (i, fact) in facts.iter().take(count).enumerate() {
        if fx > fw - 200.0 {
            break;
        }
        let ink = if i == 0 { vd::TEXT } else { vd::TEXT_DIM };
        fx += p.text(fact.as_str(), fx, facts_y, ty::BODY, ink, true) + 28.0;
    }
    progress_bar(p, Rect::new(x, strip.y + 178.0, fw - 2.0 * x, 4.0), b.progress);
}

/// A thin bar of the whole run: surface_3 track, accent fill.
fn progress_bar(p: &mut Painter, r: Rect, progress: f32) {
    p.rect(r, vd::SURFACE_3, vd::RADIUS_PILL);
    let w = r.w * progress.clamp(0.0, 1.0);
    if w >= 1.0 {
        p.rect(Rect::new(r.x, r.y, w, r.h), vd::ACCENT, vd::RADIUS_PILL);
    }
}

/// The screen-wide prompt bar of the full-screen screens.
fn screen_prompts(p: &mut Painter, device: Device, items: &[(&str, Option<Cue>, &str)]) {
    let (fw, fh) = (p.full_w(), p.full_h());
    let bar = Rect::new(0.0, fh - PROMPT_H, fw, PROMPT_H);
    prompt_plate(p, bar);
    let cy = bar.y + PROMPT_H * 0.5;
    let mut x = 64.0;
    for &(key, cue, label) in items {
        let gw = prompt_glyph(p, device, key, cue, x, cy);
        x += prompt_item(p, gw, label, x, cy);
    }
}

fn fact(p: &mut Painter, x: f32, y: f32, value: &str, label: &str, color: Rgba) -> f32 {
    let vw = p.text(value, x, y, FACT, color, true);
    let lw = p.text(label, x, y + 30.0, FACT_LABEL, vd::TEXT_DIM, false);
    vw.max(lw) + 56.0
}

/// A small pill after a name: `GPU`, `CPU`, `équilibré`; returns its width, 0 for no text.
fn tag(p: &mut Painter, x: f32, baseline: f32, text: &str, color: Rgba) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let tw = p.measure(text, ty::CAPTION, false);
    let r = Rect::new(x, baseline - 15.0, tw + 14.0, 20.0);
    p.rect(r, vd::SURFACE_3, vd::RADIUS_XS);
    p.text(text, x + 7.0, baseline - 1.0, ty::CAPTION, color, false);
    r.w
}

fn bound_color(bound: Bound) -> Rgba {
    match bound {
        Bound::Unknown => vd::TEXT_FAINT,
        Bound::Cpu => vd::WARN,
        Bound::Gpu => vd::VRAM,
        Bound::Balanced => vd::OK,
    }
}

/// `s` cut to `w` with an ellipsis when it does not fit.
fn fit(p: &mut Painter, s: &str, w: f32, token: TypeToken) -> Line<192> {
    let full = p.measure(s, token, false);
    if full <= w || s.is_empty() {
        return Line::format(format_args!("{s}"));
    }
    let chars = s.chars().count().max(1);
    let avg = full / chars as f32;
    let keep = ((w - avg * 1.5) / avg).max(0.0) as usize;
    let cut = s.char_indices().nth(keep).map_or(s.len(), |(i, _)| i);
    Line::format(format_args!("{}…", &s[..cut]))
}

/// The results blocks' size: two side by side right of the facts, or under them.
const BLOCK_W: f32 = 340.0;
const BLOCK_H: f32 = 104.0;
const BLOCK_GAP: f32 = 24.0;
/// The buttons of the results.
const BUTTON_H: f32 = 44.0;
/// The summary's blocks: the head, the three figures, one proposed setting, the space between.
const HEAD_H: f32 = 134.0;
const TILE_H: f32 = 112.0;
const CHANGE_H: f32 = 56.0;
const GAP: f32 = 20.0;

/// `Phases`: two stacked bars, the CPU side split into game, submit and present
/// wait, the GPU busy time; the bound word at the right.
fn phases_block(p: &mut Painter, phases: &Phases, r: Rect) {
    p.rect(r, faded(vd::SURFACE_1, 0.92), vd::RADIUS_S);
    p.border(r, vd::EDGE, 1.0, vd::RADIUS_S, None);
    let x = r.x + 18.0;
    let w = r.w - 36.0;
    p.text("Phases", x, r.y + 24.0, ty::HINT, vd::TEXT_DIM, false);
    let bound = bench::bound_words(phases.bound);
    if !bound.is_empty() {
        p.text_right(bound, x + w, r.y + 24.0, ty::CAPTION, bound_color(phases.bound), false);
    }
    let scale = phases.cpu_ms.max(phases.gpu_ms).max(0.001);
    let bar_x = x + 44.0;
    let bar_w = w - 44.0 - 84.0;
    // CPU: game, submit, present wait; what is left of cpu_ms is drawn as the base.
    let y = r.y + 48.0;
    p.text("CPU", x, y, ty::CAPTION, vd::TEXT_DIM, false);
    let bar = Rect::new(bar_x, y - 11.0, bar_w, 10.0);
    p.rect(bar, vd::SURFACE_3, vd::RADIUS_XS);
    let cpu_w = bar_w * (phases.cpu_ms / scale).clamp(0.0, 1.0);
    if cpu_w >= 1.0 {
        p.rect(Rect::new(bar_x, bar.y, cpu_w, bar.h), faded(vd::ACCENT, 0.45), vd::RADIUS_XS);
    }
    let mut sx = bar_x;
    for (ms, color) in [
        (phases.game_ms, vd::ACCENT),
        (phases.submit_ms, vd::FOCUS_RING),
        (phases.present_wait_ms, vd::TEXT_FAINT),
    ] {
        let sw = bar_w * (ms / scale).clamp(0.0, 1.0);
        if sw >= 1.0 && sx + sw <= bar_x + cpu_w + 0.5 {
            p.rect(Rect::new(sx, bar.y, sw, bar.h), color, 0.0);
            sx += sw;
        }
    }
    p.text_right(bench::ms_text(phases.cpu_ms).as_str(), x + w, y, ty::BODY, vd::TEXT, true);
    let split = bench::cpu_split(phases);
    if !split.is_empty() {
        p.text(split.as_str(), bar_x, y + 18.0, ty::CAPTION, vd::TEXT_FAINT, true);
    }
    // GPU busy, the pipeline wait on top of it.
    let y = r.y + 86.0;
    p.text("GPU", x, y, ty::CAPTION, vd::TEXT_DIM, false);
    let bar = Rect::new(bar_x, y - 11.0, bar_w, 10.0);
    p.rect(bar, vd::SURFACE_3, vd::RADIUS_XS);
    let gpu_w = bar_w * (phases.gpu_ms / scale).clamp(0.0, 1.0);
    if gpu_w >= 1.0 {
        p.rect(Rect::new(bar_x, bar.y, gpu_w, bar.h), vd::VRAM, vd::RADIUS_XS);
    }
    let pso_w = bar_w * (phases.pso_ms / scale).clamp(0.0, 1.0);
    if pso_w >= 1.0 {
        p.rect(Rect::new(bar_x, bar.y, pso_w.min(bar_w), bar.h), vd::WARN, 0.0);
    }
    p.text_right(bench::ms_text(phases.gpu_ms).as_str(), x + w, y, ty::BODY, vd::TEXT, true);
}

/// `Mémoire`: VRAM start to end and peak, a bar against the budget, then the RAM.
fn memory_block(p: &mut Painter, m: &Memory, r: Rect) {
    p.rect(r, faded(vd::SURFACE_1, 0.92), vd::RADIUS_S);
    p.border(r, vd::EDGE, 1.0, vd::RADIUS_S, None);
    let x = r.x + 18.0;
    let w = r.w - 36.0;
    p.text("Mémoire", x, r.y + 24.0, ty::HINT, vd::TEXT_DIM, false);
    let y = r.y + 48.0;
    p.text("VRAM", x, y, ty::CAPTION, vd::TEXT_DIM, false);
    p.text(bench::vram_line(m).as_str(), x + 52.0, y, ty::BODY, vd::TEXT, true);
    let mut bar = Rect::new(x + 52.0, y + 8.0, w - 52.0, 6.0);
    if m.vram_budget > 0 {
        let budget: Line<24> = Line::format(format_args!("{} Go", bench::gib_text(m.vram_budget).as_str()));
        let bw = p.text_right(budget.as_str(), x + w, y + 14.0, ty::CAPTION, vd::TEXT_FAINT, true);
        bar.w = (bw - 10.0 - bar.x).max(40.0);
    }
    p.rect(bar, vd::SURFACE_3, vd::RADIUS_XS);
    if m.vram_budget > 0 {
        let end_w = bar.w * (m.vram_end as f32 / m.vram_budget as f32).clamp(0.0, 1.0);
        if end_w >= 1.0 {
            p.rect(Rect::new(bar.x, bar.y, end_w, bar.h), vd::VRAM, vd::RADIUS_XS);
        }
        let peak_x = bar.x + bar.w * (m.vram_peak as f32 / m.vram_budget as f32).clamp(0.0, 1.0);
        if m.vram_peak > 0 {
            p.rect(Rect::new(peak_x - 1.0, bar.y - 2.0, 2.0, bar.h + 4.0), vd::TEXT, 0.0);
        }
    }
    let y = r.y + 86.0;
    p.text("RAM", x, y, ty::CAPTION, vd::TEXT_DIM, false);
    p.text(bench::ram_line(m).as_str(), x + 52.0, y, ty::BODY, vd::TEXT, true);
}

/// One button of the results, `actions()[i]`; `primary` is filled without the focus too.
/// Returns its width.
fn action_button(p: &mut Painter, b: &BenchState, i: usize, primary: bool, x: f32, y: f32) -> f32 {
    let actions = b.actions();
    let Some(&action) = actions.get(i) else { return 0.0 };
    let sent = b.shown_sent();
    let label = action.label(sent);
    let r = Rect::new(x, y, p.measure(label, ty::ROW, false) + 40.0, BUTTON_H);
    let focused = b.action == i + 1;
    p.rect(r, if focused || primary { vd::ACCENT } else { vd::SURFACE_3 }, vd::RADIUS_PILL);
    if focused {
        p.border(r, WHITE, 2.0, vd::RADIUS_PILL, None);
    } else if !primary {
        p.border(r, vd::EDGE, 1.0, vd::RADIUS_PILL, None);
    }
    let ink = match action {
        _ if focused || primary => WHITE,
        ResultsAction::Send => match sent {
            SendState::NotSent => vd::TEXT,
            SendState::Requested => vd::TEXT_DIM,
            SendState::Sent => vd::OK,
            SendState::Failed => vd::WARN,
        },
        _ => vd::TEXT,
    };
    p.text(label, x + 20.0, y + 28.0, ty::ROW, ink, false);
    let node_id = match action {
        ResultsAction::Apply => node::BENCH_APPLY,
        ResultsAction::Send => node::BENCH_SEND,
        ResultsAction::Back => node::BENCH_BACK,
    };
    p.hit(node_id, Part::Button, r);
    r.w
}

/// The switch between the summary and the details, a click away from `Tab`.
fn details_button(p: &mut Painter, label: &str, x: f32, y: f32) {
    let r = Rect::new(x, y, p.measure(label, ty::ROW, false) + 40.0, BUTTON_H);
    p.border(r, vd::EDGE, 1.0, vd::RADIUS_PILL, None);
    p.text(label, x + 20.0, y + 28.0, ty::ROW, vd::TEXT_DIM, false);
    p.hit(node::BENCH_DETAILS, Part::Button, r);
}

/// The buttons under the details: every action in a row, then back to the summary.
fn results_buttons(p: &mut Painter, b: &BenchState, x: f32, y: f32) {
    let mut bx = x;
    for i in 0..b.actions().len() {
        bx += action_button(p, b, i, false, bx, y) + 16.0;
    }
    details_button(p, "Résumé", bx, y);
}

/// The summary the results open on: how the run did against its target, three figures, the
/// proposed settings with their button, the send. Everything else is behind `Détails`.
fn summary(p: &mut Painter, v: &View, b: &BenchState, run: &RunSummary) {
    let (fw, fh) = (p.full_w(), p.full_h());
    let w = (fw - 128.0).min(1040.0);
    let x = (fw - w) * 0.5;
    let actions = b.actions();
    let find = |wanted: fn(&ResultsAction) -> bool| actions.iter().position(wanted);
    let proposal = run.proposal.as_ref();
    let changes = proposal.map_or(&[][..], ProposalView::changes);
    let apply = find(|a| *a == ResultsAction::Apply);
    let sends = b.is_last() && b.can_send;

    // The heights first: the block stands in the middle of what the prompt bar leaves.
    let words: Line<512> = match proposal {
        Some(v) if changes.is_empty() => Line::format(format_args!("{}", v.text.as_str())),
        Some(_) => Line::new(),
        None => Line::format(format_args!(
            "Choisissez un nombre de FPS visé dans le launcher : le benchmark proposera alors les réglages de votre PC."
        )),
    };
    let words_h = if words.is_empty() { 0.0 } else { p.wrapped_height(words.as_str(), w - 56.0, ty::BODY) + 12.0 };
    let send_h = if sends { 116.0 + GAP } else { 0.0 };
    let apply_h = if apply.is_some() { BUTTON_H + 32.0 } else { 0.0 };
    // The title, with the scores under it when there are any.
    let title_h = if proposal.is_some() { 84.0 } else { 58.0 };
    let fixed = HEAD_H + TILE_H + GAP + title_h + words_h + apply_h + GAP + send_h + BUTTON_H;
    let room = fh - PROMPT_H - 48.0 - fixed;
    let shown = changes.len().min((room / CHANGE_H).max(1.0) as usize);
    let left_out = proposal.map_or(0, |v| usize::from(v.change_count)).saturating_sub(shown);
    let more_h = if left_out > 0 { 24.0 } else { 0.0 };
    let total = fixed + shown as f32 * CHANGE_H + more_h;
    let mut y = ((fh - PROMPT_H - total) * 0.5).max(24.0);

    // How it went.
    p.text("Benchmark terminé", x, y + 22.0, ty::BODY, vd::TEXT_DIM, false);
    let seen = run.fps_shown.unwrap_or(run.fps);
    let (title, ink): (Line<96>, Rgba) = match proposal {
        Some(v) if v.reached => (
            Line::format(format_args!("Objectif atteint : {:.0} FPS pour {} visés", v.measured_fps, v.target_fps)),
            vd::OK,
        ),
        Some(v) => (Line::format(format_args!("{:.0} FPS pour {} visés", v.measured_fps, v.target_fps)), vd::WARN),
        None => (Line::format(format_args!("{seen:.0} FPS en moyenne")), vd::TEXT),
    };
    p.text(title.as_str(), x, y + 74.0, SUMMARY, ink, false);
    let limit = match run.phases.bound {
        Bound::Cpu => "C'est le processeur qui limite.",
        Bound::Gpu => "C'est la carte graphique qui limite.",
        Bound::Balanced => "Le processeur et la carte graphique travaillent autant l'un que l'autre.",
        Bound::Unknown => "",
    };
    p.text(limit, x, y + 108.0, ty::ROW, vd::TEXT_DIM, false);
    y += HEAD_H;

    // Three figures.
    let mut average: Line<48> = Line::format(format_args!("FPS en moyenne"));
    if run.fps_shown.is_some() {
        average = Line::format(format_args!("FPS réels, {seen:.0} affichés"));
    }
    let hitches: Line<16> = count_text(u32::from(run.hitches));
    let tiles = [
        (fps_text(run.fps), average.as_str(), vd::TEXT),
        (fps_text(run.low_1), "FPS dans les pires moments", vd::TEXT),
        (hitches, "grosses saccades", if run.hitches > 0 { vd::WARN } else { vd::OK }),
    ];
    let tile_w = (w - 2.0 * GAP) / 3.0;
    for (i, (value, label, ink)) in tiles.iter().enumerate() {
        let r = Rect::new(x + i as f32 * (tile_w + GAP), y, tile_w, TILE_H);
        card(p, r);
        p.text(value.as_str(), r.x + 28.0, r.y + 62.0, SUMMARY, *ink, true);
        p.text(label, r.x + 28.0, r.y + 92.0, ty::BODY, vd::TEXT_DIM, false);
    }
    y += TILE_H + GAP;

    // The proposed settings.
    let r = Rect::new(x, y, w, title_h + words_h + shown as f32 * CHANGE_H + more_h + apply_h);
    card(p, r);
    let (ix, iw) = (r.x + 28.0, r.w - 56.0);
    p.text("Réglages proposés", ix, r.y + 40.0, ty::SECTION, vd::TEXT, false);
    if let Some(v) = proposal {
        if !changes.is_empty() {
            let expected: Line<48> = Line::format(format_args!("environ {:.0} FPS attendus", v.predicted_fps));
            p.text_right(expected.as_str(), ix + iw, r.y + 40.0, ty::ROW, vd::OK, false);
        }
        let scores: Line<96> = Line::format(format_args!(
            "Qualité {} %   ·   Performance {} %   ·   Fluidité {} %",
            v.quality, v.performance, v.fluidity
        ));
        p.text(scores.as_str(), ix, r.y + 66.0, ty::BODY, vd::TEXT_DIM, false);
    }
    let mut cy = r.y + title_h;
    if !words.is_empty() {
        p.wrap(words.as_str(), ix, cy + ty::BODY.line * 0.8, iw, ty::BODY, vd::TEXT_DIM);
        cy += words_h;
    }
    for c in &changes[..shown] {
        p.rect(Rect::new(ix, cy, iw, 1.0), vd::EDGE, 0.0);
        let values: Line<80> = Line::format(format_args!("{} → {}", c.from.as_str(), c.to.as_str()));
        let vw = p.measure(values.as_str(), ty::ROW, false);
        p.text_right(values.as_str(), ix + iw, cy + 32.0, ty::ROW, vd::FOCUS_RING, false);
        let label = fit(p, c.label.as_str(), iw - vw - 24.0, ty::ROW);
        p.text(label.as_str(), ix, cy + 24.0, ty::ROW, vd::TEXT, false);
        let reason = fit(p, c.reason.as_str(), iw - vw - 24.0, ty::HINT);
        p.text(reason.as_str(), ix, cy + 43.0, ty::HINT, vd::TEXT_FAINT, false);
        cy += CHANGE_H;
    }
    if left_out > 0 {
        let more: Line<48> = Line::format(format_args!(
            "et {left_out} autre{} réglage{}",
            if left_out > 1 { "s" } else { "" },
            if left_out > 1 { "s" } else { "" }
        ));
        p.text(more.as_str(), ix, cy + 16.0, ty::HINT, vd::TEXT_DIM, false);
        cy += more_h;
    }
    if let (Some(i), Some(v)) = (apply, proposal) {
        cy += 12.0;
        let bw = action_button(p, b, i, true, ix, cy);
        let run_n: Line<48> =
            Line::format(format_args!("Essai {} sur {}", v.iteration, larp_bench::tune::MAX_ITERATIONS));
        p.text(run_n.as_str(), ix + bw + 20.0, cy + 28.0, ty::BODY, vd::TEXT_FAINT, false);
    }
    y = r.bottom() + GAP;

    // The send.
    if sends {
        let r = Rect::new(x, y, w, 116.0);
        card(p, r);
        p.text("Envoyer ce benchmark ?", r.x + 28.0, r.y + 36.0, ty::SECTION, vd::TEXT, false);
        let mut bx = r.x + 28.0;
        for (i, action) in actions.iter().enumerate() {
            if *action == ResultsAction::Send {
                bx += action_button(p, b, i, false, bx, r.y + 54.0) + 16.0;
            }
        }
        p.text("Il aide à améliorer 7th. Sans ce clic, rien ne part.", bx + 4.0, r.y + 82.0, ty::BODY, vd::TEXT_FAINT, false);
        y = r.bottom() + GAP;
    }

    if let Some(i) = find(|a| *a == ResultsAction::Back) {
        let bw = action_button(p, b, i, false, x, y);
        details_button(p, "Détails", x + bw + 16.0, y);
    }
    screen_prompts(
        p,
        v.device,
        &[
            ("Flèches", None, "Choisir"),
            ("Entrée", Some(Cue::Change), "Valider"),
            ("Tab", Some(Cue::Tabs), "Détails"),
            ("Échap", Some(Cue::Back), "Retour"),
        ],
    );
}

fn card(p: &mut Painter, r: Rect) {
    p.rect(r, faded(vd::SURFACE_1, 0.92), vd::RADIUS_L);
    p.border(r, vd::EDGE, 1.0, vd::RADIUS_L, None);
}

/// The results screen: the summary, or on request (`Tab`) verdict, facts, the phases and memory of the whole run,
/// one row per scene, details on request, the buttons.
pub(crate) fn results(p: &mut Painter, v: &View, bench: Option<&BenchState>) {
    let (fw, fh) = (p.full_w(), p.full_h());
    let screen = Rect::new(0.0, 0.0, fw, fh);
    p.set_opacity(1.0);
    backdrop(p, screen);
    p.hit(node::SHEET, Part::Row, screen);
    let empty = BenchState::default();
    let b = bench.unwrap_or(&empty);
    let x = 64.0;
    let right = fw - 64.0;
    let Some(run) = b.shown.as_deref() else {
        p.text("Aucun résultat", x, 120.0, HEADLINE, vd::TEXT, false);
        p.text(
            "Le moteur n'a pas rendu de résultat pour cette course.",
            x,
            170.0,
            SENTENCE,
            vd::TEXT_DIM,
            false,
        );
        screen_prompts(p, v.device, &[("Échap", Some(Cue::Back), "Retour")]);
        return;
    };
    if !b.details {
        summary(p, v, b, run);
        return;
    }
    let compared = b.compared.as_deref();

    // Verdict.
    let headline: Line<120> = Line::format(format_args!("{}", run.headline.as_str())).fr();
    let head_bottom = p.wrap(
        headline.as_str(),
        x,
        104.0,
        right - x,
        HEADLINE,
        health_color(run.health),
    );
    let mut y = head_bottom + 46.0;
    if !run.advice.is_empty() {
        let advice: Line<160> = Line::format(format_args!("{}", run.advice.as_str())).fr();
        y = p.wrap(advice.as_str(), x, y, right - x, SENTENCE, vd::TEXT_DIM) + SENTENCE.line;
    }
    if !run.playback.is_empty() {
        let playback: Line<160> = Line::format(format_args!("{}", run.playback.as_str())).fr();
        y = p.wrap(playback.as_str(), x, y, right - x, SENTENCE, vd::TEXT_DIM) + SENTENCE.line;
    }

    // Facts.
    let facts_y = y + 44.0;
    let mut fx = x;
    fx += fact(
        p,
        fx,
        facts_y,
        fps_text(run.fps).as_str(),
        "FPS réels",
        vd::TEXT,
    );
    if let Some(shown) = run.fps_shown {
        fx += fact(
            p,
            fx,
            facts_y,
            fps_text(shown).as_str(),
            "FPS avec génération",
            vd::TEXT,
        );
    }
    fx += fact(
        p,
        fx,
        facts_y,
        fps_text(run.low_1).as_str(),
        "1 % low",
        vd::TEXT,
    );
    fx += fact(
        p,
        fx,
        facts_y,
        fps_text(run.low_01).as_str(),
        "0,1 % low",
        vd::TEXT,
    );
    let hitch_color = if run.hitches > 0 { vd::BAD } else { vd::TEXT };
    fx += fact(
        p,
        fx,
        facts_y,
        count_text(u32::from(run.hitches)).as_str(),
        "Accrocs",
        hitch_color,
    );
    let micro_color = if run.micro > 0 { vd::WARN } else { vd::TEXT };
    fx += fact(
        p,
        fx,
        facts_y,
        count_text(u32::from(run.micro)).as_str(),
        "Micro-saccades",
        micro_color,
    );

    // The whole run's phases and memory: beside the facts when they fit, under
    // them when the scenes leave the room, else as one line of text.
    let buttons_y = fh - PROMPT_H - 16.0 - BUTTON_H;
    let scenes_bottom = buttons_y - 20.0;
    let scenes = run.scenes();
    let n = scenes.len();
    let folder_shown = !run.folder.is_empty();
    let mark_line_h = if folder_shown { 62.0 } else { 36.0 };
    let min_row_h = if n > 9 { 36.0 } else { 44.0 };
    let blocks = [
        bench::phases_known(&run.phases),
        bench::memory_known(&run.memory),
    ];
    let shown_blocks = blocks.iter().filter(|&&on| on).count();
    let mut scenes_top = facts_y + 72.0;
    let mut details_top = scenes_top;
    if shown_blocks > 0 {
        let blocks_w = shown_blocks as f32 * BLOCK_W + (shown_blocks - 1) as f32 * BLOCK_GAP;
        let beside = right - blocks_w >= fx - 32.0;
        let under_top = facts_y + 56.0;
        let under_scenes_top = under_top + BLOCK_H + 28.0;
        let under_fits = n as f32 * min_row_h <= scenes_bottom - mark_line_h - under_scenes_top;
        if beside || under_fits {
            let top = if beside { facts_y - 66.0 } else { under_top };
            if !beside {
                scenes_top = under_scenes_top;
                details_top = under_top;
            }
            let mut bx = if beside { right - blocks_w } else { x };
            if blocks[0] {
                phases_block(p, &run.phases, Rect::new(bx, top, BLOCK_W, BLOCK_H));
                bx += BLOCK_W + BLOCK_GAP;
            }
            if blocks[1] {
                memory_block(p, &run.memory, Rect::new(bx, top, BLOCK_W, BLOCK_H));
            }
        } else {
            let mut line: Line<192> = Line::new();
            if blocks[0] {
                let _ = core::fmt::Write::write_fmt(
                    &mut line,
                    format_args!("Phases : {}", bench::phases_fact(&run.phases).as_str()),
                );
            }
            if blocks[1] {
                if !line.is_empty() {
                    let _ = core::fmt::Write::write_str(&mut line, "   ");
                }
                let _ = core::fmt::Write::write_fmt(
                    &mut line,
                    format_args!(
                        "Mémoire : VRAM {} · RAM {}",
                        bench::vram_line(&run.memory).as_str(),
                        bench::ram_line(&run.memory).as_str()
                    ),
                );
            }
            p.push_clip(Rect::new(x, facts_y + 50.0, right - x, 30.0));
            p.text(line.as_str(), x, facts_y + 72.0, ty::BODY, vd::TEXT_DIM, true);
            p.pop_clip();
            scenes_top += 34.0;
            details_top = scenes_top;
        }
    }

    // Scenes in the left column, the picked one's details beside; the buttons under them.
    let list_h = (scenes_bottom - mark_line_h - scenes_top).max(0.0);
    let col_w = (right - x) * 0.56;
    let row_h = if n == 0 {
        0.0
    } else {
        (list_h / n as f32).clamp(min_row_h, 96.0)
    };
    let picked = b.scene.min(n.saturating_sub(1));
    let compared_scenes = compared.map(RunSummary::scenes);
    for (i, scene) in scenes.iter().enumerate() {
        let rect = Rect::new(x, scenes_top + i as f32 * row_h, col_w, row_h - 4.0);
        let is_picked = i == picked;
        if is_picked {
            p.rect(rect, vd::SURFACE_2, vd::RADIUS_XS);
            p.rect(Rect::new(rect.x, rect.y, 4.0, rect.h), vd::ACCENT, 0.0);
        } else {
            p.rect(
                Rect::new(rect.x, rect.bottom() + 1.0, rect.w, 1.0),
                vd::EDGE,
                0.0,
            );
        }
        p.hit(node::BENCH_SCENE_BASE + i as u32, Part::Button, rect);
        let tx = rect.x + 18.0;
        let text_w = (col_w * 0.34).max(220.0);
        let two_lines = row_h >= 58.0;
        let bound_tag = bench::bound_tag(scene.phases.bound);
        let bound_ink = bound_color(scene.phases.bound);
        if two_lines {
            let nw = p.text(
                scene.name.as_str(),
                tx,
                rect.y + 26.0,
                ty::ROW,
                vd::TEXT,
                false,
            );
            tag(p, tx + nw + 12.0, rect.y + 26.0, bound_tag, bound_ink);
            let mut line: Line<128> = Line::format(format_args!(
                "{}",
                bench::fps_low(scene.fps, scene.low_1).as_str()
            ));
            let compact = bench::scene_compact(scene);
            if !compact.is_empty() && text_w >= 520.0 {
                let _ = core::fmt::Write::write_fmt(&mut line, format_args!(" · {}", compact.as_str()));
            }
            p.text(line.as_str(), tx, rect.y + 48.0, ty::BODY, vd::TEXT_DIM, true);
        } else {
            let cy = rect.y + rect.h * 0.5;
            let nw = p.text(scene.name.as_str(), tx, cy + 6.0, ty::ROW, vd::TEXT, false);
            let fw_ = p.text(
                bench::fps_low(scene.fps, scene.low_1).as_str(),
                tx + nw + 16.0,
                cy + 6.0,
                ty::BODY,
                vd::TEXT_DIM,
                true,
            );
            tag(p, tx + nw + 16.0 + fw_ + 12.0, cy + 6.0, bound_tag, bound_ink);
        }
        let graph = Rect::new(
            tx + text_w,
            rect.y + 8.0,
            rect.w - text_w - 18.0 - 36.0,
            rect.h - 16.0,
        );
        if graph.w > 60.0 {
            reference_lines(p, graph, is_picked);
            if let Some(other) = compared_scenes.and_then(|cs| cs.get(i)) {
                trace(p, graph, &other.trace, 2, 1.5, vd::TEXT_FAINT);
            }
            trace(
                p,
                graph,
                &scene.trace,
                2,
                2.0,
                if is_picked {
                    vd::ACCENT
                } else {
                    vd::FOCUS_RING
                },
            );
            let marks = &scene.marks[..usize::from(scene.mark_len).min(scene.marks.len())];
            for (k, mark) in marks.iter().enumerate() {
                let bucket = usize::from(mark.at_bucket).min(TRACE_POINTS - 1);
                let this_one = is_picked && k == b.mark;
                match mark.kind {
                    MarkKind::Hitch => {
                        hitch_circle(p, graph, bucket, TRACE_POINTS, mark.ms, is_picked, this_one)
                    }
                    MarkKind::Microstutter => {
                        micro_tick(p, graph, bucket, TRACE_POINTS);
                        if this_one {
                            let mx = graph.x + graph.w * bucket as f32 / (TRACE_POINTS - 1) as f32;
                            p.border(
                                Rect::new(mx - 7.0, graph.bottom() - 15.0, 14.0, 22.0),
                                WHITE,
                                2.0,
                                vd::RADIUS_XS,
                                None,
                            );
                        }
                    }
                }
            }
        }
    }
    // The picked mark's line under the list, then the folder.
    let line_y = scenes_top + n as f32 * row_h + 26.0;
    if let Some(scene) = scenes.get(picked) {
        let marks = &scene.marks[..usize::from(scene.mark_len).min(scene.marks.len())];
        match marks.get(b.mark.min(marks.len().saturating_sub(1))) {
            Some(mark) => {
                let text = bench::mark_line(mark);
                let pos: Line<16> = Line::format(format_args!(
                    "{} / {}",
                    b.mark.min(marks.len() - 1) + 1,
                    marks.len()
                ));
                let pw = p.text(pos.as_str(), x, line_y, ty::BODY, vd::TEXT_FAINT, true);
                let color = if mark.kind == MarkKind::Hitch {
                    vd::BAD
                } else {
                    vd::WARN
                };
                p.text(text.as_str(), x + pw + 16.0, line_y, ty::BODY, color, true);
            }
            None => {
                p.text(
                    "Aucun accroc dans cette scène.",
                    x,
                    line_y,
                    ty::BODY,
                    vd::TEXT_FAINT,
                    false,
                );
            }
        }
    } else if n == 0 {
        p.text(
            "Aucune scène mesurée.",
            x,
            scenes_top + 26.0,
            ty::BODY,
            vd::TEXT_FAINT,
            false,
        );
    }
    if folder_shown {
        let folder_y = line_y + 26.0;
        let lw = p.text("Dossier : ", x, folder_y, ty::HINT, vd::TEXT_FAINT, false);
        let path = fit(p, run.folder.as_str(), col_w - lw - 8.0, ty::HINT);
        p.text(path.as_str(), x + lw, folder_y, ty::HINT, vd::TEXT_DIM, false);
    }

    let dx = x + col_w + 40.0;
    // The column runs down beside the buttons, to the prompt bar.
    let dr = Rect::new(dx, details_top, right - dx, fh - PROMPT_H - 16.0 - details_top);
    details_block(p, run, scenes.get(picked), compared, dr);

    results_buttons(p, b, x, buttons_y);

    screen_prompts(
        p,
        v.device,
        &[
            ("Haut/Bas", None, "Scène"),
            ("Gauche/Droite", None, "Repère"),
            ("Entrée", Some(Cue::Change), "Choisir"),
            ("Tab", Some(Cue::Tabs), "Résumé"),
            ("Échap", Some(Cue::Back), "Retour"),
        ],
    );
}

/// The details block: percentiles, the slowest frame, the counts, the scene's
/// phases and memory, the hitch list, the PC and the settings.
fn details_block(
    p: &mut Painter,
    run: &RunSummary,
    scene: Option<&SceneSummary>,
    compared: Option<&RunSummary>,
    r: Rect,
) {
    p.rect(r, faded(vd::SURFACE_1, 0.92), vd::RADIUS_S);
    p.border(r, vd::EDGE, 1.0, vd::RADIUS_S, None);
    p.push_clip(r);
    let x = r.x + 24.0;
    let w = r.w - 48.0;
    let mut y = r.y + 36.0;
    let title: Line<64> = match scene {
        Some(s) => Line::format(format_args!("Détails : {}", s.name.as_str())),
        None => Line::format(format_args!("Détails")),
    };
    p.text(title.as_str(), x, y, ty::SECTION, vd::TEXT, false);
    y += 40.0;
    if let Some(s) = scene {
        let rows: [(&str, Line<48>); 6] = [
            (
                "Médiane",
                Line::format(format_args!("{:.1} ms", s.p50_ms)).fr(),
            ),
            (
                "95e percentile",
                Line::format(format_args!("{:.1} ms", s.p95_ms)).fr(),
            ),
            (
                "99e percentile",
                Line::format(format_args!("{:.1} ms", s.p99_ms)).fr(),
            ),
            (
                "Image la plus lente",
                Line::format(format_args!("{:.0} ms", s.worst_ms)),
            ),
            (
                "Images",
                Line::format(format_args!("{} en {:.1} s", s.frames, s.seconds)).fr(),
            ),
            (
                "Accrocs, micro-saccades",
                Line::format(format_args!("{}, {}", s.hitches, s.micro)),
            ),
        ];
        for (label, value) in rows.iter() {
            p.text(label, x, y, ty::BODY, vd::TEXT_DIM, false);
            p.text_right(value.as_str(), x + w, y, ty::BODY, vd::TEXT, true);
            y += 24.0;
        }
        if s.pipelines_missing > 0 || s.draws > 0 {
            let value: Line<32> = Line::format(format_args!(
                "{} · {}",
                s.pipelines_missing,
                bench::thousands(s.draws).as_str()
            ));
            p.text("Pipelines manquants · draws", x, y, ty::BODY, vd::TEXT_DIM, false);
            let color = if s.pipelines_missing > 0 { vd::WARN } else { vd::TEXT };
            p.text_right(value.as_str(), x + w, y, ty::BODY, color, true);
            y += 24.0;
        }
        // The scene's phases and memory as the two small blocks of the run.
        let has_phases = bench::phases_known(&s.phases);
        let has_memory = bench::memory_known(&s.memory);
        let extra = has_phases || has_memory;
        if extra {
            y += 10.0;
            let count = usize::from(has_phases) + usize::from(has_memory);
            let bw = if count == 2 { ((w - BLOCK_GAP) * 0.5).min(BLOCK_W) } else { w.min(BLOCK_W) };
            let mut bx = x;
            if has_phases {
                phases_block(p, &s.phases, Rect::new(bx, y, bw, BLOCK_H));
                bx += bw + BLOCK_GAP;
            }
            if has_memory {
                memory_block(p, &s.memory, Rect::new(bx, y, bw, BLOCK_H));
            }
            y += BLOCK_H + 18.0;
        }
        y += 14.0;
        let marks = &s.marks[..usize::from(s.mark_len).min(s.marks.len())];
        if !marks.is_empty() {
            p.text("Accrocs", x, y, ty::LABEL, vd::TEXT, false);
            y += 26.0;
            let listed = if extra { 3 } else { 8 };
            for mark in marks.iter().take(listed) {
                let line = bench::mark_line(mark);
                let at_s =
                    (s.seconds * f32::from(mark.at_bucket) / TRACE_POINTS as f32).max(0.0) as u32;
                let at: Line<24> = Line::format(format_args!("{}:{:02}", at_s / 60, at_s % 60));
                let aw = p.text(at.as_str(), x, y, ty::HINT, vd::TEXT_FAINT, true);
                p.push_clip(Rect::new(x + aw + 12.0, y - 16.0, w - aw - 12.0, 22.0));
                p.text(
                    line.as_str(),
                    x + aw + 12.0,
                    y,
                    ty::HINT,
                    vd::TEXT_DIM,
                    true,
                );
                p.pop_clip();
                y += 22.0;
            }
            y += 14.0;
        }
    }
    // The run as a whole.
    let pc: Line<128> = Line::format(format_args!("PC : {}", run.pc.as_str()));
    y = p.wrap(pc.as_str(), x, y, w, ty::BODY, vd::TEXT) + 28.0;
    let settings: Line<160> = Line::format(format_args!(
        "Réglages : {} · {} · {} images en {:.0} s",
        run.preset.as_str(),
        run.engine.as_str(),
        run.frames,
        run.seconds
    ));
    y = p.wrap(settings.as_str(), x, y, w, ty::BODY, vd::TEXT) + 28.0;
    if let Some(other) = compared {
        let caption: Line<128> = Line::format(format_args!("Comparé à : {}", bench::run_caption(other).as_str()));
        p.wrap(caption.as_str(), x, y, w, ty::BODY, vd::TEXT_DIM);
    }
    p.pop_clip();
}

