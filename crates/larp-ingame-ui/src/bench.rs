//! The live strip and the results screen of a run the launcher started
//! (`docs/ingame-ui-v3.md`, sections 6 and 7): the state the shell keeps and
//! the French texts. Everything here is fixed capacity; the `Box<RunSummary>`
//! values come from the host in `tick()`, never in `build()`.

use larp_bench::ui::{
    BenchPhase, BenchSnapshot, Bound, Cause, Mark, MarkKind, Memory, Phases,
    ProposalView, RunSummary, SceneSummary, SendState,
};

use larp_ui::theme::SPRING_PAGE;

use crate::anim::Anim;
use crate::host::{MAX_BENCH_ROUTES, OverlayHost};
use crate::line::Line;

pub const COMPARE_LAST: u8 = 0;
pub const COMPARE_BEST: u8 = 1;
pub const COMPARE_NONE: u8 = 2;

/// The French word for a hitch cause, lower case, for a mark line.
pub fn cause_words(cause: Cause) -> &'static str {
    match cause {
        Cause::Unknown => "cause inconnue",
        Cause::Shaders => "shaders en cours de chargement",
        Cause::Copies => "copies mémoire",
        Cause::Gpu => "carte graphique occupée",
        Cause::Cpu => "processeur occupé",
        Cause::Display => "attente d'affichage",
    }
}

/// `Accroc, 110 ms, carte graphique occupée` or `Micro-saccade, 24 ms`.
pub fn mark_line(mark: &Mark) -> Line<96> {
    match mark.kind {
        MarkKind::Hitch => Line::format(format_args!(
            "Accroc, {:.0} ms, {}",
            mark.ms,
            cause_words(mark.cause)
        )),
        MarkKind::Microstutter => Line::format(format_args!("Micro-saccade, {:.0} ms", mark.ms)),
    }
}

/// `2:46` for a route or scene length in seconds.
pub fn mmss(seconds: f32) -> Line<8> {
    let total = seconds.max(0.0).round() as u32;
    Line::format(format_args!("{}:{:02}", total / 60, total % 60))
}

/// `63 FPS, 1 % low 41`.
pub fn fps_low(fps: f32, low_1: f32) -> Line<32> {
    Line::format(format_args!("{:.0} FPS, 1 % low {:.0}", fps, low_1))
}

/// `2026-12-27 10:12` from a run id `20261227-101200`; the id itself when it has another shape.
pub fn stamp(id: &str) -> Line<24> {
    let b = id.as_bytes();
    if b.len() >= 13 && b[8] == b'-' && b[..8].iter().chain(&b[9..13]).all(u8::is_ascii_digit) {
        Line::format(format_args!(
            "{}-{}-{} {}:{}",
            &id[0..4],
            &id[4..6],
            &id[6..8],
            &id[9..11],
            &id[11..13]
        ))
    } else {
        Line::format(format_args!("{id}"))
    }
}

/// `63 FPS, 1 % low 41 · 7th 1.0.0 · 2026-12-27 10:12`.
pub fn run_caption(run: &RunSummary) -> Line<96> {
    Line::format(format_args!(
        "{} · {} · {}",
        fps_low(run.fps, run.low_1).as_str(),
        run.engine.as_str(),
        stamp(run.id.as_str()).as_str()
    ))
}

/// `limité par le GPU`, `limité par le CPU`, `CPU et GPU à égalité` (the
/// report's words, `larp_bench::ui::Bound::words`); empty when unknown.
pub fn bound_words(bound: Bound) -> &'static str {
    match bound {
        Bound::Unknown => "",
        Bound::Cpu => "limité par le CPU",
        Bound::Gpu => "limité par le GPU",
        Bound::Balanced => "CPU et GPU à égalité",
    }
}

/// The short tag of a bound: `GPU`, `CPU`, `équilibré`; empty when unknown.
pub fn bound_tag(bound: Bound) -> &'static str {
    match bound {
        Bound::Unknown => "",
        Bound::Cpu => "CPU",
        Bound::Gpu => "GPU",
        Bound::Balanced => "équilibré",
    }
}

/// `28,6 ms`.
pub fn ms_text(ms: f32) -> Line<16> {
    Line::format(format_args!("{ms:.1} ms")).fr()
}

/// MiB as `9,8` (GiB, one decimal, French).
pub fn gib_text(mib: u32) -> Line<16> {
    Line::format(format_args!("{:.1}", mib as f32 / 1024.0)).fr()
}

/// `9 150`: thousands split by a space, as French counts are written.
pub fn thousands(n: u32) -> Line<16> {
    let mut out = Line::new();
    let digits: Line<16> = Line::format(format_args!("{n}"));
    let s = digits.as_str();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            let _ = core::fmt::Write::write_char(&mut out, ' ');
        }
        let _ = core::fmt::Write::write_char(&mut out, c);
    }
    out
}

/// `0:42 restant` for the time left in the current zone.
pub fn remaining(s: &BenchSnapshot) -> Line<24> {
    let left = (s.seconds_total - s.seconds_in.max(0.0)).max(0.0);
    Line::format(format_args!("{} restant", mmss(left).as_str()))
}

/// Whether the loading screen covers the picture: nothing is measured, nothing moves yet.
pub fn covers(phase: BenchPhase) -> bool {
    matches!(phase, BenchPhase::Waiting | BenchPhase::Loading)
}

/// `Scène 3 sur 7`; empty before the run knows its scenes.
pub fn scene_line(s: &BenchSnapshot) -> Line<128> {
    if s.scenes == 0 {
        return Line::new();
    }
    Line::format(format_args!("Scène {} sur {}", u16::from(s.scene) + 1, s.scenes))
}

/// The line under the zone name while a run is on:
/// `Zone 3/10 · Plage et océan · 0:42 restant` when it flies, else the phase's words.
pub fn phase_line(s: &BenchSnapshot) -> Line<128> {
    match s.phase {
        BenchPhase::Waiting => Line::format(format_args!("Préparation du parcours…")),
        BenchPhase::Loading => scene_line(s),
        BenchPhase::Settling if s.seconds_in < 0.0 => {
            Line::format(format_args!("la mesure démarre dans {:.0} s", (-s.seconds_in).ceil()))
        }
        BenchPhase::Settling => Line::format(format_args!("la mesure démarre dans un instant")),
        BenchPhase::Flying => {
            let mut out: Line<128> = Line::format(format_args!(
                "Zone {}/{}",
                u16::from(s.scene) + 1,
                s.scenes
            ));
            if !s.scene_name.is_empty() {
                let _ = core::fmt::Write::write_fmt(&mut out, format_args!(" · {}", s.scene_name.as_str()));
            }
            let _ = core::fmt::Write::write_fmt(&mut out, format_args!(" · {}", remaining(s).as_str()));
            out
        }
        BenchPhase::Saving => Line::format(format_args!("Enregistrement du résultat…")),
        BenchPhase::Done => Line::format(format_args!("Terminé")),
        BenchPhase::Failed => Line::format(format_args!("{}", s.error.as_str())),
        BenchPhase::Idle => Line::format(format_args!("")),
    }
}

/// `CPU 28,6 ms · GPU 21,1 ms · limité par le GPU`; a part at zero or unknown is left out.
pub fn phases_fact(p: &Phases) -> Line<64> {
    let mut out = Line::new();
    let sep = |out: &mut Line<64>| {
        if !out.is_empty() {
            let _ = core::fmt::Write::write_str(out, " · ");
        }
    };
    if p.cpu_ms > 0.0 {
        sep(&mut out);
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!("CPU {}", ms_text(p.cpu_ms).as_str()));
    }
    if p.gpu_ms > 0.0 {
        sep(&mut out);
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!("GPU {}", ms_text(p.gpu_ms).as_str()));
    }
    if p.bound != Bound::Unknown {
        sep(&mut out);
        let _ = core::fmt::Write::write_str(&mut out, bound_words(p.bound));
    }
    out
}

/// `VRAM 9,8 / 15,6 Go` (the budget only when known); empty at zero.
pub fn vram_fact(used_mib: u32, budget_mib: u32) -> Line<32> {
    match (used_mib, budget_mib) {
        (0, _) => Line::new(),
        (used, 0) => Line::format(format_args!("VRAM {} Go", gib_text(used).as_str())),
        (used, budget) => Line::format(format_args!(
            "VRAM {} / {} Go",
            gib_text(used).as_str(),
            gib_text(budget).as_str()
        )),
    }
}

/// `RAM 10,9 Go`; empty at zero.
pub fn ram_fact(mib: u32) -> Line<32> {
    if mib == 0 {
        Line::new()
    } else {
        Line::format(format_args!("RAM {} Go", gib_text(mib).as_str()))
    }
}

/// `pipelines manquants 2`; empty at zero.
pub fn missing_fact(n: u16) -> Line<32> {
    if n == 0 {
        Line::new()
    } else {
        Line::format(format_args!("pipelines manquants {n}"))
    }
}

/// `9 150 draws`; empty at zero.
pub fn draws_fact(n: u32) -> Line<32> {
    if n == 0 {
        Line::new()
    } else {
        Line::format(format_args!("{} draws", thousands(n).as_str()))
    }
}

pub const MAX_FACTS: usize = 5;

/// The small facts of the live strip, in order, the empty ones left out; returns how many.
pub fn live_facts(s: &BenchSnapshot, out: &mut [Line<64>; MAX_FACTS]) -> usize {
    let mut n = 0;
    let mut push = |line: &str| {
        if !line.is_empty() && n < MAX_FACTS {
            out[n] = Line::format(format_args!("{line}"));
            n += 1;
        }
    };
    push(phases_fact(&s.phases).as_str());
    push(vram_fact(s.vram_used_mib, s.vram_budget_mib).as_str());
    push(ram_fact(s.ram_mib).as_str());
    push(missing_fact(s.pipelines_missing).as_str());
    push(draws_fact(s.draws).as_str());
    n
}

/// `CPU 14,2 ms · GPU 11,1 ms · VRAM 9,8 Go` for a scene row; zero parts left out.
pub fn scene_compact(scene: &SceneSummary) -> Line<96> {
    let mut out = Line::new();
    let sep = |out: &mut Line<96>| {
        if !out.is_empty() {
            let _ = core::fmt::Write::write_str(out, " · ");
        }
    };
    if scene.phases.cpu_ms > 0.0 {
        sep(&mut out);
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!("CPU {}", ms_text(scene.phases.cpu_ms).as_str()));
    }
    if scene.phases.gpu_ms > 0.0 {
        sep(&mut out);
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!("GPU {}", ms_text(scene.phases.gpu_ms).as_str()));
    }
    let vram = scene.memory.vram_peak.max(scene.memory.vram_end);
    if vram > 0 {
        sep(&mut out);
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!("VRAM {} Go", gib_text(vram).as_str()));
    }
    out
}

/// Whether a memory block has anything to show.
pub fn memory_known(m: &Memory) -> bool {
    m.vram_start | m.vram_end | m.vram_peak | m.ram_start | m.ram_end | m.ram_peak != 0
}

/// Whether a phases block has anything to show.
pub fn phases_known(p: &Phases) -> bool {
    p.cpu_ms > 0.0 || p.gpu_ms > 0.0
}

/// `9,2 → 9,8 Go · pic 10,1` for the VRAM of a scene or a run (the budget is drawn apart).
pub fn vram_line(m: &Memory) -> Line<64> {
    let mut out: Line<64> = Line::format(format_args!(
        "{} → {} Go",
        gib_text(m.vram_start).as_str(),
        gib_text(m.vram_end).as_str()
    ));
    if m.vram_peak > 0 {
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!(" · pic {}", gib_text(m.vram_peak).as_str()));
    }
    out
}

/// `10,2 → 10,9 Go · pic 11,0` for the RAM.
pub fn ram_line(m: &Memory) -> Line<64> {
    let mut out: Line<64> = Line::format(format_args!(
        "{} → {} Go",
        gib_text(m.ram_start).as_str(),
        gib_text(m.ram_end).as_str()
    ));
    if m.ram_peak > 0 {
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!(" · pic {}", gib_text(m.ram_peak).as_str()));
    }
    out
}

/// `jeu 14,2 · envoi 6,1 · attente 8,3`: the CPU split, zero parts left out.
pub fn cpu_split(p: &Phases) -> Line<64> {
    let mut out = Line::new();
    for (label, v) in [("jeu", p.game_ms), ("envoi", p.submit_ms), ("attente", p.present_wait_ms)] {
        if v <= 0.0 {
            continue;
        }
        if !out.is_empty() {
            let _ = core::fmt::Write::write_str(&mut out, " · ");
        }
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!("{label} {:.1}", v));
    }
    out.fr()
}

/// `pipelines 1,2 · flux 0,4`: what held the GPU side back, zero parts left out.
pub fn gpu_split(p: &Phases) -> Line<64> {
    let mut out = Line::new();
    for (label, v) in [("pipelines", p.pso_ms), ("flux", p.stream_ms)] {
        if v <= 0.0 {
            continue;
        }
        if !out.is_empty() {
            let _ = core::fmt::Write::write_str(&mut out, " · ");
        }
        let _ = core::fmt::Write::write_fmt(&mut out, format_args!("{label} {:.1}", v));
    }
    out.fr()
}

/// The words of the send button in a state.
pub fn send_label(sent: SendState) -> &'static str {
    match sent {
        SendState::NotSent => "Envoyer à notre serveur",
        SendState::Requested => "Envoi au serveur…",
        SendState::Sent => "Envoyé à notre serveur",
        SendState::Failed => "Serveur : échec, réessayer",
    }
}

/// The most zones the progress bar reads from a route text.
const MAX_ZONES: usize = 32;

/// How far the whole run is, 0..1: the zones flown so far plus the part of the
/// current one, weighted by the zone lengths of the route text when it has
/// them, else by count. Allocation-free, for `tick()`.
pub fn run_progress(route_text: Option<&str>, s: &BenchSnapshot) -> f32 {
    let scenes = usize::from(s.scenes);
    if scenes == 0 || !matches!(s.phase, BenchPhase::Loading | BenchPhase::Settling | BenchPhase::Flying | BenchPhase::Saving) {
        return match s.phase {
            BenchPhase::Saving | BenchPhase::Done => 1.0,
            _ => 0.0,
        };
    }
    let scene = usize::from(s.scene).min(scenes - 1);
    let part = if s.seconds_total > 0.0 {
        (s.seconds_in / s.seconds_total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut lengths = [0.0f32; MAX_ZONES];
    let mut zones = 0usize;
    if let Some(text) = route_text {
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let mut words = line.split_whitespace();
            let Some(word) = words.next() else { continue };
            if !word.eq_ignore_ascii_case("zone") || zones >= MAX_ZONES {
                continue;
            }
            let _name = words.next();
            lengths[zones] = words
                .next()
                .and_then(|w| w.parse::<f32>().ok())
                .filter(|n| n.is_finite() && *n > 0.0)
                .unwrap_or(0.0);
            zones += 1;
        }
    }
    let total: f32 = lengths[..zones].iter().sum();
    if zones == scenes && total > 0.0 && lengths[..zones].iter().all(|&l| l > 0.0) {
        let before: f32 = lengths[..scene].iter().sum();
        ((before + lengths[scene] * part) / total).clamp(0.0, 1.0)
    } else {
        ((scene as f32 + part) / scenes as f32).clamp(0.0, 1.0)
    }
}

/// The buttons of the results: apply the proposed settings and confirm them (the last run,
/// while its session may go on), send to the 7th server (the last run, when this PC has
/// one), back. A new benchmark starts from the launcher only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsAction {
    Send,
    Apply,
    Back,
}

impl ResultsAction {
    pub fn label(self, sent: SendState) -> &'static str {
        match self {
            ResultsAction::Send => send_label(sent),
            ResultsAction::Apply => "Appliquer et confirmer",
            ResultsAction::Back => "Retour",
        }
    }
}

/// The buttons of a results screen, in order.
#[derive(Clone, Copy, Debug)]
pub struct Actions([ResultsAction; 3], usize);

impl std::ops::Deref for Actions {
    type Target = [ResultsAction];
    fn deref(&self) -> &[ResultsAction] {
        &self.0[..self.1]
    }
}

/// The length of a route from its text: the shared parser when the text is
/// valid, else a tolerant scan of the `start`, `settle` and `zone` lines
/// (`zone <name> [<seconds>]`, a top-level `settle` is the default per zone).
pub fn route_seconds(text: &str) -> Option<f32> {
    if let Ok(route) = larp_bench::route::parse_route(text) {
        return Some(route.total_seconds());
    }
    let mut start = 0.0f32;
    let mut settle = 3.0f32;
    let mut zones = 0u32;
    let mut zone_seconds = 0.0f32;
    let mut zone_settle_overrides = 0.0f32;
    let mut overridden = 0u32;
    let mut last_zone_overridden = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let mut words = line.split_whitespace();
        let Some(word) = words.next() else { continue };
        let rest: [Option<&str>; 2] = [words.next(), words.next()];
        let num = |w: Option<&str>| {
            w.and_then(|w| w.parse::<f32>().ok())
                .filter(|n| n.is_finite() && *n >= 0.0)
        };
        match word.to_ascii_lowercase().as_str() {
            "start" => start = num(rest[0]).unwrap_or(0.0),
            "settle" | "hold" if zones > 0 => {
                if let Some(n) = num(rest[0]) {
                    if !last_zone_overridden {
                        overridden += 1;
                        last_zone_overridden = true;
                    }
                    zone_settle_overrides += n;
                }
            }
            "settle" => settle = num(rest[0]).unwrap_or(settle),
            "zone" => {
                zones += 1;
                last_zone_overridden = false;
                zone_seconds += num(rest[1]).unwrap_or(0.0);
            }
            _ => {}
        }
    }
    if zones == 0 {
        return None;
    }
    Some(start + zone_seconds + zone_settle_overrides + settle * (zones - overridden) as f32)
}

/// What the shell keeps of the benchmark between frames.
#[derive(Clone)]
pub struct BenchState {
    pub routes: [Option<Line<32>>; MAX_BENCH_ROUTES],
    pub route_len: usize,
    pub route_seconds: [Option<f32>; MAX_BENCH_ROUTES],
    /// The route texts, for the progress bar of a run.
    pub route_texts: [Option<&'static str>; MAX_BENCH_ROUTES],
    pub route: u8,
    pub compare: u8,
    pub live_graph: bool,
    /// The live state, polled every tick while a run is on.
    pub snapshot: Option<BenchSnapshot>,
    /// The phase the shell last acted on.
    pub phase: BenchPhase,
    /// The last run saved: the only one that can be sent or tuned from here.
    pub last: Option<Box<RunSummary>>,
    /// The run the results screen shows and the one drawn behind it.
    pub shown: Option<Box<RunSummary>>,
    pub compared: Option<Box<RunSummary>>,
    /// Results screen: the scene and the mark picked in the details.
    pub scene: usize,
    pub mark: usize,
    /// The full figures instead of the summary the screen opens on.
    pub details: bool,
    /// Results screen: the focused button, 1-based into `actions()`; 0 while
    /// nothing has the focus, or the scene list of the details has it.
    pub action: usize,
    /// What the send button shows: the engine's word when it has one, else the shell's.
    pub sent: SendState,
    /// Whether this PC has a server to send runs to.
    pub can_send: bool,
    /// When the shown run's send state was last read back from the host.
    pub sent_polled_at: f64,
    /// The sheet was opened by the run itself (the launcher started it): leaving the
    /// results closes the sheet instead of going back to the tabs.
    pub adopted: bool,
    /// How far the whole run is, 0..1, for the strip's progress bar.
    pub progress: f32,
    /// The loading screen, 0..1: up at once, off in a short fade.
    pub cover: Anim,
    /// Its bar, eased between the engine's readings.
    pub load: Anim,
}

impl Default for BenchState {
    fn default() -> Self {
        Self {
            routes: [None; MAX_BENCH_ROUTES],
            route_len: 0,
            route_seconds: [None; MAX_BENCH_ROUTES],
            route_texts: [None; MAX_BENCH_ROUTES],
            route: 0,
            compare: COMPARE_LAST,
            live_graph: true,
            snapshot: None,
            phase: BenchPhase::Idle,
            last: None,
            shown: None,
            compared: None,
            scene: 0,
            mark: 0,
            details: false,
            action: 0,
            sent: SendState::NotSent,
            can_send: false,
            sent_polled_at: 0.0,
            adopted: false,
            progress: 0.0,
            cover: Anim::unit(0.0, SPRING_PAGE, 0.0),
            load: Anim::unit(0.0, SPRING_PAGE, 0.0),
        }
    }
}

impl BenchState {
    /// Moves the loading screen with the run. It goes up in one frame, since the camera jumps
    /// right after; the scene's bar starts from nothing.
    pub fn follow_load(&mut self, now: Option<&BenchSnapshot>, t: f64, reduce_motion: bool) {
        let up = now.is_some_and(|s| covers(s.phase));
        if up {
            let fresh = self.cover.target() < 1.0;
            let load = now.map_or(0.0, |s| s.load.clamp(0.0, 1.0));
            self.cover.set(1.0, t, true);
            self.load.set(load, t, reduce_motion || fresh || load < self.load.target());
        } else {
            self.cover.set(0.0, t, reduce_motion);
        }
    }

    /// Reads the routes, their lengths and the last run from the host (on open, not in `build()`).
    pub fn refresh(&mut self, host: &dyn OverlayHost) {
        self.route_len = host.bench_routes(&mut self.routes).min(MAX_BENCH_ROUTES);
        for i in 0..MAX_BENCH_ROUTES {
            self.route_texts[i] = (i < self.route_len)
                .then(|| host.bench_route_text(i as u8))
                .flatten();
            self.route_seconds[i] = self.route_texts[i].and_then(route_seconds);
        }
        if usize::from(self.route) >= self.route_len {
            self.route = 0;
        }
        self.last = host.bench_last();
    }

    pub fn routes(&self) -> &[Option<Line<32>>] {
        &self.routes[..self.route_len]
    }

    /// The scene picked on the results screen.
    pub fn scene_count(&self) -> usize {
        self.shown.as_ref().map_or(0, |run| run.scenes().len())
    }

    pub fn mark_count(&self) -> usize {
        self.shown
            .as_ref()
            .and_then(|run| run.scenes().get(self.scene))
            .map_or(0, |scene| {
                usize::from(scene.mark_len).min(scene.marks.len())
            })
    }

    pub fn step_scene(&mut self, delta: i32) {
        let n = self.scene_count();
        if n == 0 {
            return;
        }
        self.scene = (self.scene as i32 + delta).rem_euclid(n as i32) as usize;
        self.mark = 0;
    }

    pub fn step_mark(&mut self, delta: i32) {
        let n = self.mark_count();
        if n == 0 {
            return;
        }
        self.mark = (self.mark as i32 + delta).rem_euclid(n as i32) as usize;
    }

    /// The text of the chosen route, when the host gave it.
    pub fn route_text(&self) -> Option<&'static str> {
        self.route_texts.get(usize::from(self.route)).copied().flatten()
    }

    /// Whether the shown run is the one that can be sent or tuned: the last run saved.
    pub fn is_last(&self) -> bool {
        match (self.shown.as_deref(), self.last.as_deref()) {
            (Some(shown), Some(last)) => shown.id == last.id,
            _ => false,
        }
    }

    /// The settings the shown run proposes, if it had a target.
    pub fn proposal(&self) -> Option<&ProposalView> {
        self.shown.as_deref().and_then(|run| run.proposal.as_ref())
    }

    /// Whether they can be applied: the last run's, before the sixth run.
    pub fn apply_available(&self) -> bool {
        self.is_last() && self.proposal().is_some_and(|p| p.may_continue)
    }

    /// The buttons under the results, in order.
    pub fn actions(&self) -> Actions {
        let mut out = Actions([ResultsAction::Back; 3], 0);
        let mut push = |action| {
            out.0[out.1] = action;
            out.1 += 1;
        };
        if self.apply_available() {
            push(ResultsAction::Apply);
        }
        if self.is_last() && self.can_send {
            push(ResultsAction::Send);
        }
        push(ResultsAction::Back);
        out
    }

    /// The focused button, if the focus is below the scene list.
    pub fn focused_action(&self) -> Option<ResultsAction> {
        self.action.checked_sub(1).and_then(|i| self.actions().get(i).copied())
    }

    /// Down on the results screen: the next scene when the details list them, then the buttons.
    pub fn step_down(&mut self) {
        let n = self.scene_count();
        if self.details && self.action == 0 && self.scene + 1 < n {
            self.scene += 1;
            self.mark = 0;
        } else if self.action < self.actions().len() {
            self.action += 1;
        }
    }

    /// Up on the results screen: the previous button, then the scenes.
    pub fn step_up(&mut self) {
        if self.action > usize::from(!self.details) {
            self.action -= 1;
        } else if self.details && self.scene > 0 {
            self.scene -= 1;
            self.mark = 0;
        }
    }

    /// The send state to show: the engine's once it says more than the shell knows.
    pub fn shown_sent(&self) -> SendState {
        let engine = self.shown.as_deref().map_or(SendState::NotSent, |run| run.sent);
        match (self.sent, engine) {
            (SendState::Requested, done @ (SendState::Sent | SendState::Failed)) => done,
            (SendState::NotSent, other) => other,
            (own, _) => own,
        }
    }

    /// Whether a run is on: the strip is drawn and the input held.
    pub fn running(&self) -> bool {
        self.snapshot.is_some_and(|s| {
            !matches!(
                s.phase,
                BenchPhase::Idle | BenchPhase::Done | BenchPhase::Failed
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_length_counts_zones_settle_and_start() {
        let text = "route test\nstart 2\nsettle 3\nzone a 30\nzone b 40\nsettle 5\n";
        assert_eq!(route_seconds(text), Some(2.0 + 30.0 + 3.0 + 40.0 + 5.0));
        // Garbage lines the shared parser refuses still give a length.
        let loose = "zone one 10\nbogus line here\nzone two 20 # comment\n";
        assert_eq!(route_seconds(loose), Some(10.0 + 20.0 + 6.0));
        assert_eq!(route_seconds("nothing"), None);
        assert_eq!(mmss(166.0).as_str(), "2:46");
        assert_eq!(mmss(0.0).as_str(), "0:00");
    }

    #[test]
    fn french_texts_read_as_the_design_says() {
        assert_eq!(fps_low(63.4, 41.2).as_str(), "63 FPS, 1 % low 41");
        assert_eq!(stamp("20261227-101200").as_str(), "2026-12-27 10:12");
        assert_eq!(stamp("run-7").as_str(), "run-7");
        let hitch = Mark {
            at_bucket: 3,
            ms: 110.0,
            kind: MarkKind::Hitch,
            cause: Cause::Gpu,
            pos: [0.0; 3],
        };
        assert_eq!(
            mark_line(&hitch).as_str(),
            "Accroc, 110 ms, carte graphique occupée"
        );
        let micro = Mark {
            kind: MarkKind::Microstutter,
            ms: 24.4,
            ..hitch
        };
        assert_eq!(mark_line(&micro).as_str(), "Micro-saccade, 24 ms");
        let mut run = RunSummary::default();
        run.id = larp_bench::ui::Text::from_str("20261227-101200");
        run.engine = larp_bench::ui::Text::from_str("7th 1.0.0");
        run.fps = 63.0;
        run.low_1 = 41.0;
        assert_eq!(
            run_caption(&run).as_str(),
            "63 FPS, 1 % low 41 · 7th 1.0.0 · 2026-12-27 10:12"
        );
    }

    #[test]
    fn the_phase_line_counts_zones_and_the_time_left() {
        let mut s = BenchSnapshot {
            phase: BenchPhase::Flying,
            scene: 2,
            scenes: 10,
            seconds_in: 18.0,
            seconds_total: 60.0,
            ..BenchSnapshot::default()
        };
        s.scene_name = larp_bench::ui::Text::from_str("Plage et océan");
        assert_eq!(remaining(&s).as_str(), "0:42 restant");
        assert_eq!(phase_line(&s).as_str(), "Zone 3/10 · Plage et océan · 0:42 restant");
        s.seconds_in = -2.4;
        s.phase = BenchPhase::Settling;
        assert_eq!(phase_line(&s).as_str(), "la mesure démarre dans 3 s");
        s.phase = BenchPhase::Loading;
        assert_eq!(phase_line(&s).as_str(), "Scène 3 sur 10");
        assert!(covers(s.phase) && covers(BenchPhase::Waiting) && !covers(BenchPhase::Settling));
        assert_eq!(scene_line(&BenchSnapshot::default()).as_str(), "");
        s.phase = BenchPhase::Flying;
        assert_eq!(remaining(&s).as_str(), "1:00 restant", "settling counts as nothing flown");
        s.seconds_in = 75.0;
        assert_eq!(remaining(&s).as_str(), "0:00 restant");
    }

    #[test]
    fn zero_facts_are_hidden_and_the_others_read_in_french() {
        let mut s = BenchSnapshot::default();
        let mut facts = [Line::new(); MAX_FACTS];
        assert_eq!(live_facts(&s, &mut facts), 0, "nothing known: nothing shown");
        s.phases.cpu_ms = 28.6;
        s.phases.gpu_ms = 21.1;
        s.phases.bound = Bound::Gpu;
        s.vram_used_mib = 10_035;
        s.vram_budget_mib = 15_974;
        s.ram_mib = 11_162;
        s.pipelines_missing = 2;
        s.draws = 9_150;
        assert_eq!(live_facts(&s, &mut facts), 5);
        assert_eq!(facts[0].as_str(), "CPU 28,6 ms · GPU 21,1 ms · limité par le GPU");
        assert_eq!(facts[1].as_str(), "VRAM 9,8 / 15,6 Go");
        assert_eq!(facts[2].as_str(), "RAM 10,9 Go");
        assert_eq!(facts[3].as_str(), "pipelines manquants 2");
        assert_eq!(facts[4].as_str(), "9 150 draws");
        s.phases.gpu_ms = 0.0;
        s.phases.bound = Bound::Unknown;
        s.vram_budget_mib = 0;
        s.ram_mib = 0;
        s.pipelines_missing = 0;
        assert_eq!(live_facts(&s, &mut facts), 3);
        assert_eq!(facts[0].as_str(), "CPU 28,6 ms");
        assert_eq!(facts[1].as_str(), "VRAM 9,8 Go");
        assert_eq!(facts[2].as_str(), "9 150 draws");
        assert_eq!(thousands(999).as_str(), "999");
        assert_eq!(thousands(1_234_567).as_str(), "1 234 567");
        assert_eq!(bound_words(Bound::Balanced), "CPU et GPU à égalité");
        assert_eq!(bound_words(Bound::Unknown), "");
        assert_eq!(bound_tag(Bound::Cpu), "CPU");
        let m = Memory { vram_start: 9_421, vram_end: 10_035, vram_peak: 10_342, vram_budget: 15_974, ram_start: 10_445, ram_end: 11_162, ram_peak: 11_264 };
        assert_eq!(vram_line(&m).as_str(), "9,2 → 9,8 Go · pic 10,1");
        assert_eq!(ram_line(&m).as_str(), "10,2 → 10,9 Go · pic 11,0");
        assert!(memory_known(&m) && !memory_known(&Memory::default()));
        let p = Phases { cpu_ms: 28.6, game_ms: 14.2, submit_ms: 6.1, present_wait_ms: 8.3, gpu_ms: 21.1, pso_ms: 1.2, stream_ms: 0.0, bound: Bound::Gpu };
        assert_eq!(cpu_split(&p).as_str(), "jeu 14,2 · envoi 6,1 · attente 8,3");
        assert_eq!(gpu_split(&p).as_str(), "pipelines 1,2");
        assert!(phases_known(&p) && !phases_known(&Phases::default()));
        let scene = SceneSummary { phases: p, memory: m, ..SceneSummary::default() };
        assert_eq!(scene_compact(&scene).as_str(), "CPU 28,6 ms · GPU 21,1 ms · VRAM 10,1 Go");
        assert_eq!(scene_compact(&SceneSummary::default()).as_str(), "");
        assert_eq!(send_label(SendState::Failed), "Serveur : échec, réessayer");
    }

    #[test]
    fn the_run_progress_weights_zones_by_their_length() {
        let text = "route\nstart 2\nzone a 30\nzone b 10\nzone c 60\n";
        let mut s = BenchSnapshot { phase: BenchPhase::Flying, scene: 1, scenes: 3, seconds_in: 5.0, seconds_total: 10.0, ..BenchSnapshot::default() };
        assert!((run_progress(Some(text), &s) - 35.0 / 100.0).abs() < 1e-5);
        // A text whose zones do not match the engine's count: by count.
        assert!((run_progress(Some("zone a 30\n"), &s) - 0.5).abs() < 1e-5);
        assert!((run_progress(None, &s) - 0.5).abs() < 1e-5);
        s.phase = BenchPhase::Done;
        assert_eq!(run_progress(Some(text), &s), 1.0);
        s.phase = BenchPhase::Waiting;
        assert_eq!(run_progress(Some(text), &s), 0.0);
    }

    #[test]
    fn the_results_focus_walks_the_scenes_then_the_buttons() {
        let mut b = BenchState::default();
        let mut run = RunSummary::default();
        run.id = larp_bench::ui::Text::from_str("20261227-101200");
        run.scene_len = 2;
        b.shown = Some(Box::new(run.clone()));
        b.can_send = true;
        assert!(!b.is_last(), "no last run: nothing to send");
        assert_eq!(&*b.actions(), [ResultsAction::Back]);
        b.last = Some(Box::new(run));
        assert!(b.is_last());
        assert_eq!(&*b.actions(), [ResultsAction::Send, ResultsAction::Back]);
        assert_eq!(b.focused_action(), None, "nothing is sent by a key pressed too soon");
        // The summary has no scene list: the arrows walk the buttons.
        b.step_down();
        assert_eq!((b.scene, b.focused_action()), (0, Some(ResultsAction::Send)));
        b.step_up();
        assert_eq!(b.focused_action(), Some(ResultsAction::Send), "the first button holds");
        b.action = 0;
        b.details = true;
        b.step_down();
        assert_eq!((b.scene, b.action), (1, 0));
        b.step_down();
        assert_eq!((b.scene, b.action), (1, 1));
        assert_eq!(b.focused_action(), Some(ResultsAction::Send));
        b.step_down();
        b.step_down();
        assert_eq!(b.focused_action(), Some(ResultsAction::Back), "the last button holds");
        b.step_up();
        b.step_up();
        assert_eq!((b.scene, b.action), (1, 0));
        b.step_up();
        b.step_up();
        assert_eq!((b.scene, b.action), (0, 0), "the first scene holds");
        b.sent = SendState::Requested;
        assert_eq!(b.shown_sent(), SendState::Requested);
        b.shown.as_mut().unwrap().sent = SendState::Sent;
        assert_eq!(b.shown_sent(), SendState::Sent, "the engine's word wins once it has one");
        b.can_send = false;
        assert_eq!(&*b.actions(), [ResultsAction::Back], "a PC with nowhere to send offers no send");
    }

    #[test]
    fn the_default_compares_with_the_last_run() {
        let b = BenchState::default();
        assert_eq!((b.compare, b.live_graph, b.route), (COMPARE_LAST, true, 0));
        assert!(!b.running());
    }
}
