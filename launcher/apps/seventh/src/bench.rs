//! The Benchmark screen (`docs/benchmark.md`, section 6): start a run, the
//! runs found under `benchmarks\<id>\run.json` with their traces and the
//! settings they propose. Nothing is sent from here: the game asks at the end
//! of a run, and the cards only say what became of it.
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, RichText, Sense, Stroke};
use egui_phosphor::regular as ph;
use larp_bench::{
    message::{
        Details, Extra, bound_tag, bound_word, date_label, engine_line, fr, go, join, pc_line,
        preset_line,
    },
    run::{Run, SEND_DONE_MARKER, SEND_FAILED_MARKER},
    tune::{Goal, MAX_ITERATIONS, Proposal, TARGETS, Verdict, token_fr},
    ui::{Bound, Health},
};
use larp_launcher::launch::{BENCH_TARGET_KEY, BENCH_TESTER_KEY, BenchSend, bench_target};
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::toml::LmbDoc;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

pub const DIR: &str = "benchmarks";
const SECTION: &str = "launcher";
const POLL: Duration = Duration::from_secs(2);

// ---- files -------------------------------------------------------------------------------------

/// What the send markers say about a run folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Marker {
    #[default]
    None,
    /// Sent: the UTC time.
    Sent(String),
    /// Not sent, for this French reason.
    Refused(String),
}

/// The first line of a run's sent marker says when it went, of the refused one why it did not.
pub fn marker_of(dir: &Path) -> Marker {
    if dir.join(SEND_DONE_MARKER).is_file() {
        Marker::Sent(read_line(&dir.join(SEND_DONE_MARKER)))
    } else if dir.join(SEND_FAILED_MARKER).is_file() {
        Marker::Refused(read_line(&dir.join(SEND_FAILED_MARKER)))
    } else {
        Marker::None
    }
}

/// A run on disk, with what the cards and the message need ready.
pub struct Loaded {
    pub run: Run,
    pub dir: PathBuf,
    /// ms per real frame over the whole run, scenes in order.
    pub trace: Vec<f32>,
    /// Where each scene begins in `trace`, with its name.
    pub scene_starts: Vec<(usize, String)>,
    pub details: Details,
    pub marker: Marker,
}

impl Loaded {
    fn new(run: Run, dir: PathBuf, details: Details) -> Self {
        let mut trace = Vec::new();
        let mut scene_starts = Vec::new();
        for scene in &run.scenes {
            scene_starts.push((trace.len(), scene.name.clone()));
            trace.extend_from_slice(&scene.frames);
        }
        let marker = marker_of(&dir);
        Self {
            run,
            dir,
            trace,
            scene_starts,
            details,
            marker,
        }
    }

    pub fn microstutters(&self) -> usize {
        self.run.scenes.iter().map(|s| s.microstutters.len()).sum()
    }
}

/// Every finished run (`run.json` is written last), newest first.
pub fn load_runs(root: &Path) -> Vec<Loaded> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(root.join(DIR)) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(bytes) = fs::read(dir.join("run.json")) else {
            continue;
        };
        let Ok(run) = serde_json::from_slice::<Run>(&bytes) else {
            continue;
        };
        let details = Details::of_run(&run);
        out.push(Loaded::new(run, dir, details));
    }
    out.sort_by(|a, b| b.run.id.cmp(&a.run.id));
    out
}

/// What changes when a run appears or the game asks for a send: the run
/// folders, their `run.json` modification times and which request files
/// are there. Cheap enough to take every two seconds.
type Signature = Vec<(String, Option<SystemTime>, Marker)>;

fn signature(root: &Path) -> Signature {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join(DIR)) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let mtime = fs::metadata(entry.path().join("run.json"))
                .and_then(|m| m.modified())
                .ok();
            if mtime.is_some() {
                out.push((name, mtime, marker_of(&entry.path())));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn read_line(path: &Path) -> String {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| t.lines().next().map(|l| l.trim().to_string()))
        .unwrap_or_default()
}

// ---- the screen --------------------------------------------------------------------------------

pub enum Event {
    None,
    /// "Lancer un benchmark" was clicked.
    Start,
    /// The tester's name changed: the config is dirty.
    Touched,
}

pub struct View {
    loaded: bool,
    runs: Vec<Loaded>,
    last_signature: Signature,
    next_poll: Instant,
    /// The 7th server and the tester's name, from `lmb.toml`.
    server: BenchSend,
    error: Option<String>,
    /// The run ids picked for the side-by-side, at most two.
    compare: Vec<String>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            loaded: false,
            runs: Vec::new(),
            last_signature: Vec::new(),
            next_poll: Instant::now(),
            server: BenchSend::default(),
            error: None,
            compare: Vec::new(),
        }
    }
}

impl View {
    fn load(&mut self, root: &Path) {
        self.last_signature = signature(root);
        self.runs = load_runs(root);
        self.loaded = true;
    }

    /// Called every frame whatever the tab: watches the folder.
    pub fn tick(&mut self, root: &Path, doc: &LmbDoc) {
        self.server = BenchSend::read(doc);
        if !self.loaded {
            self.load(root);
            self.next_poll = Instant::now() + POLL;
            return;
        }
        let now = Instant::now();
        if now >= self.next_poll {
            self.next_poll = now + POLL;
            let sig = signature(root);
            if sig != self.last_signature {
                self.last_signature = sig;
                self.runs = load_runs(root);
            }
        }
    }

    /// How long the app may sleep before the next `tick` has work.
    pub fn wakeup(&self) -> Duration {
        self.next_poll.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(50), POLL)
    }

    /// Adds the run to the side-by-side, or takes it out; the oldest pick
    /// leaves when a third comes in.
    fn toggle_compare(&mut self, id: &str) {
        if let Some(at) = self.compare.iter().position(|c| c == id) {
            self.compare.remove(at);
        } else {
            self.compare.push(id.to_string());
            if self.compare.len() > 2 {
                self.compare.remove(0);
            }
        }
    }

    /// The tab. `ready` is the app's `ready_to_play`; `running` says a
    /// launch is alive (the button is disabled then).
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        cfg: &mut LmbConfig,
        doc: &LmbDoc,
        ready: bool,
        running: bool,
    ) -> Event {
        let mut event = Event::None;
        if !self.loaded {
            self.load(root);
        }
        theme::header(
            ui,
            ph::CHART_LINE,
            "Benchmark",
            "Un vol de caméra d'un peu plus de deux minutes dans le monde, noté comme VItals : FPS, 1 % low, accrocs, micro-saccades. Les résultats restent dans benchmarks\\.",
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match self.launch_card(ui, cfg, doc, ready, running) {
                    Event::None => {}
                    other => event = other,
                }
                ui.add_space(14.0);
                if self.send_card(ui, cfg) {
                    event = Event::Touched;
                }
                ui.add_space(14.0);
                self.runs_list(ui);
                ui.add_space(12.0);
            });
        event
    }

    fn launch_card(
        &mut self,
        ui: &mut egui::Ui,
        cfg: &mut LmbConfig,
        doc: &LmbDoc,
        ready: bool,
        running: bool,
    ) -> Event {
        let mut event = Event::None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::TIMER, 22.0, theme::ACCENT));
                theme::section(ui, "Lancer un benchmark");
            });
            theme::muted(
                ui,
                "Le jeu démarre ; chargez une partie, le benchmark part tout seul une fois dans le monde. Chaque scène se charge d'abord derrière un écran de chargement : compte un peu plus de deux minutes.",
            );
            ui.add_space(10.0);
            ui.label(RichText::new("Images par seconde visées").family(theme::semibold()));
            ui.add_space(4.0);
            let mut options = vec![("0", "Aucune cible".to_string())];
            let tokens: Vec<String> = TARGETS.iter().map(u16::to_string).collect();
            options.extend(tokens.iter().map(|t| (t.as_str(), format!("{t} FPS"))));
            let picked = bench_target(doc).to_string();
            if let Some(next) = crate::widgets::segmented(ui, &options, &picked) {
                cfg.edit_document(|doc| doc.set(SECTION, BENCH_TARGET_KEY, next.as_str()));
                event = Event::Touched;
            }
            ui.add_space(4.0);
            theme::muted(ui, Goal::notice_fr());
            theme::muted(
                ui,
                &format!("À la fin, le jeu propose les réglages pour l'atteindre et un bouton pour les appliquer et confirmer, {MAX_ITERATIONS} essais au plus."),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let enabled = ready && !running;
                let button = egui::Button::new(
                    RichText::new(format!("{}   Lancer un benchmark", ph::PLAY))
                        .size(16.0)
                        .family(theme::bold())
                        .color(Color32::WHITE),
                )
                .fill(if enabled {
                    theme::ACCENT
                } else {
                    theme::ACCENT_DIM
                })
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(12))
                .min_size(egui::vec2(260.0, 48.0));
                let r = ui.add_enabled(enabled, button);
                let r = if running {
                    r.on_disabled_hover_text("Le jeu tourne déjà")
                } else if !ready {
                    r.on_disabled_hover_text("Le moteur ou le matériel n'est pas encore vérifié")
                } else {
                    r
                };
                if r.clicked() {
                    event = Event::Start;
                }
                if running {
                    theme::muted(ui, "Le jeu tourne : le benchmark s'affichera ici dès qu'il sera écrit.");
                }
            });
        });
        event
    }

    fn send_card(
        &mut self,
        ui: &mut egui::Ui,
        cfg: &mut LmbConfig,
    ) -> bool {
        let mut touched = false;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::PAPER_PLANE_TILT, 22.0, theme::ACCENT));
                theme::section(ui, "Envoi des résultats");
            });
            theme::muted(
                ui,
                "À la fin du benchmark, le jeu demande si vous voulez l'envoyer à notre serveur. Sans votre accord, il reste sur ce PC.",
            );
            if self.server.url.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("{} L'envoi est indisponible sur ce PC.", ph::WARNING))
                        .color(theme::WARN)
                        .size(13.0),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let mut name = self.server.tester.clone();
                let field = egui::TextEdit::singleline(&mut name)
                    .hint_text("testeur anonyme")
                    .char_limit(48)
                    .desired_width(220.0);
                if ui.add(field).changed() {
                    cfg.edit_document(|doc| {
                        if name.trim().is_empty() {
                            doc.remove(SECTION, BENCH_TESTER_KEY);
                        } else {
                            doc.set(SECTION, BENCH_TESTER_KEY, name.as_str());
                        }
                    });
                    self.server.tester = name;
                    touched = true;
                }
                theme::muted(ui, "Le nom affiché avec vos benchmarks, si vous en voulez un.");
            });
            if let Some(e) = &self.error {
                ui.label(RichText::new(format!("{} {e}", ph::WARNING)).color(theme::BAD));
            }
        });
        touched
    }

    fn runs_list(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(theme::icon(ph::CHART_LINE, 22.0, theme::ACCENT));
            theme::section(ui, "Résultats");
            theme::muted(ui, &format!("{} dans benchmarks\\", self.runs.len()));
        });
        ui.add_space(6.0);
        if self.runs.is_empty() {
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::muted(
                    ui,
                    "Aucun benchmark pour l'instant. Lancez-en un : chaque run laisse run.json, frames.csv et rapport.txt dans benchmarks\\<date>\\.",
                );
            });
            return;
        }
        let mut open: Option<PathBuf> = None;
        let mut toggled: Option<String> = None;
        if self.compare_card(ui) {
            ui.add_space(10.0);
        }
        for run in &self.runs {
            let picked = self.compare.iter().any(|c| c == &run.run.id);
            run_card(ui, run, picked, &mut open, &mut toggled);
            ui.add_space(10.0);
        }
        if let Some(dir) = open
            && let Err(e) = crate::tools::open(&dir)
        {
            self.error = Some(format!("{e:#}"));
        }
        if let Some(id) = toggled {
            self.toggle_compare(&id);
        }
    }

    /// The side-by-side of the two picked runs; `false` when fewer are picked.
    fn compare_card(&mut self, ui: &mut egui::Ui) -> bool {
        self.compare
            .retain(|id| self.runs.iter().any(|r| &r.run.id == id));
        if self.compare.len() < 2 {
            if self.compare.len() == 1 {
                theme::muted(
                    ui,
                    "Cochez un second benchmark pour les comparer côte à côte.",
                );
                ui.add_space(6.0);
            }
            return false;
        }
        let a = self.runs.iter().find(|r| r.run.id == self.compare[0]);
        let b = self.runs.iter().find(|r| r.run.id == self.compare[1]);
        let (Some(a), Some(b)) = (a, b) else {
            return false;
        };
        let mut close = false;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::ARROWS_LEFT_RIGHT, 22.0, theme::ACCENT));
                theme::section(ui, "Comparaison");
                theme::muted(
                    ui,
                    &format!(
                        "A : {}   B : {}   (écart = B moins A)",
                        date_label(&a.run.id),
                        date_label(&b.run.id)
                    ),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(format!("{}  Fermer", ph::X))
                                .corner_radius(CornerRadius::same(10)),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
            if let Some(why) = a.run.mismatch(&b.run) {
                ui.label(
                    RichText::new(format!(
                        "{} Comparaison à prendre avec des pincettes : {why}.",
                        ph::WARNING
                    ))
                    .color(theme::WARN)
                    .size(13.0),
                );
            }
            ui.add_space(6.0);
            compare_table(ui, a, b);
        });
        if close {
            self.compare.clear();
        }
        true
    }
}

/// One metric of the side-by-side: how it reads, its decimals, and whether
/// a lower figure is the better one.
struct Metric {
    label: &'static str,
    decimals: usize,
    lower_is_better: bool,
    of: fn(&Loaded, Option<usize>) -> f32,
}

const METRICS: [Metric; 6] = [
    Metric {
        label: "FPS",
        decimals: 0,
        lower_is_better: false,
        of: |r, s| stats_of(r, s).fps,
    },
    Metric {
        label: "1 % low",
        decimals: 0,
        lower_is_better: false,
        of: |r, s| stats_of(r, s).low_1,
    },
    Metric {
        label: "p99 ms",
        decimals: 1,
        lower_is_better: true,
        of: |r, s| stats_of(r, s).p99_ms,
    },
    Metric {
        label: "CPU ms",
        decimals: 1,
        lower_is_better: true,
        of: |r, s| extra_of(r, s).phases.cpu_ms,
    },
    Metric {
        label: "GPU ms",
        decimals: 1,
        lower_is_better: true,
        of: |r, s| extra_of(r, s).phases.gpu_ms,
    },
    Metric {
        label: "VRAM pic Go",
        decimals: 1,
        lower_is_better: true,
        of: |r, s| extra_of(r, s).memory.vram_peak as f32 / 1024.0,
    },
];

fn stats_of(run: &Loaded, scene: Option<usize>) -> &larp_bench::run::Stats {
    match scene {
        Some(i) => &run.run.scenes[i].stats,
        None => &run.run.overall,
    }
}

fn extra_of(run: &Loaded, scene: Option<usize>) -> Extra {
    match scene {
        Some(i) => run.details.scene(i),
        None => run.details.run,
    }
}

/// `+3,2` or `-0,4` for B against A, and whether B is the better one
/// (`None` when they are the same to the shown precision or nothing was
/// measured on one side).
pub fn delta_label(
    a: f32,
    b: f32,
    decimals: usize,
    lower_is_better: bool,
) -> (String, Option<bool>) {
    if a <= 0.0 || b <= 0.0 {
        return ("n/d".to_string(), None);
    }
    let d = b - a;
    let text = if d >= 0.0 {
        format!("+{}", fr(d, decimals))
    } else {
        format!("-{}", fr(-d, decimals))
    };
    let unit = 10f32.powi(decimals as i32);
    if (d * unit).round() == 0.0 {
        return (text, None);
    }
    (text, Some((d < 0.0) == lower_is_better))
}

fn delta_colour(better: Option<bool>) -> Color32 {
    match better {
        Some(true) => theme::ACCENT,
        Some(false) => theme::BAD_MUTED,
        None => theme::MUTED,
    }
}

fn cell(ui: &mut egui::Ui, text: &str, colour: Color32, strong: bool) {
    let mut rich = RichText::new(text).size(13.0).color(colour);
    if strong {
        rich = rich.family(theme::semibold());
    }
    ui.label(rich);
}

fn header_cell(ui: &mut egui::Ui, text: &str) {
    cell(ui, text, theme::MUTED, true);
}

/// `Ensemble`, then each scene of A (B's scene with the same name, or the
/// one at the same index): rows A, B and the coloured delta.
fn compare_table(ui: &mut egui::Ui, a: &Loaded, b: &Loaded) {
    let mut rows: Vec<(String, Option<usize>, Option<usize>)> =
        vec![("Ensemble".into(), None, None)];
    for (i, scene) in a.run.scenes.iter().enumerate() {
        let in_b = b
            .run
            .scenes
            .iter()
            .position(|s| s.name == scene.name)
            .or((i < b.run.scenes.len()).then_some(i));
        rows.push((scene.name.clone(), Some(i), in_b));
    }
    egui::Grid::new(("bench-compare", &a.run.id, &b.run.id))
        .striped(true)
        .spacing(egui::vec2(18.0, 5.0))
        .show(ui, |ui| {
            header_cell(ui, "Scène");
            for m in &METRICS {
                header_cell(ui, m.label);
            }
            ui.end_row();
            let shown = |v: f32, decimals: usize| {
                if v > 0.0 {
                    fr(v, decimals)
                } else {
                    "n/d".to_string()
                }
            };
            for (name, sa, sb) in rows {
                // The overall row (`sa` is `None`) always has a B side; a
                // scene only when B has one of that name or index.
                let b_has = sa.is_none() || sb.is_some();
                let name: String = name.chars().take(22).collect();
                cell(ui, &format!("A  {name}"), theme::TEXT, true);
                for m in &METRICS {
                    cell(ui, &shown((m.of)(a, sa), m.decimals), theme::TEXT, false);
                }
                ui.end_row();
                cell(ui, "B", theme::TEXT, true);
                for m in &METRICS {
                    if b_has {
                        cell(ui, &shown((m.of)(b, sb), m.decimals), theme::TEXT, false);
                    } else {
                        cell(ui, "absente", theme::MUTED, false);
                    }
                }
                ui.end_row();
                cell(ui, "écart", theme::MUTED, false);
                for m in &METRICS {
                    let (text, better) = if b_has {
                        delta_label((m.of)(a, sa), (m.of)(b, sb), m.decimals, m.lower_is_better)
                    } else {
                        ("n/d".to_string(), None)
                    };
                    cell(ui, &text, delta_colour(better), better.is_some());
                }
                ui.end_row();
            }
        });
}

fn health_colour(health: Health) -> Color32 {
    match health {
        Health::Good => theme::OK,
        Health::Fair => theme::WARN,
        Health::Poor => theme::BAD,
    }
}

fn health_word(health: Health) -> &'static str {
    match health {
        Health::Good => "Fluide",
        Health::Fair => "Passable",
        Health::Poor => "Saccadé",
    }
}

fn stat(ui: &mut egui::Ui, value: &str, label: &str, color: Color32) {
    egui::Frame::new()
        .fill(theme::FIELD)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 8))
        .show(ui, |ui| {
            ui.set_min_width(96.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(value)
                        .size(22.0)
                        .family(theme::bold())
                        .color(color),
                );
                ui.label(RichText::new(label).size(12.0).color(theme::MUTED));
            });
        });
}

fn run_card(
    ui: &mut egui::Ui,
    run: &Loaded,
    picked: bool,
    open: &mut Option<PathBuf>,
    toggled: &mut Option<String>,
) {
    let r = &run.run;
    let colour = health_colour(r.health);
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let mut pick = picked;
            if ui
                .checkbox(&mut pick, "")
                .on_hover_text("Comparer ce benchmark avec un autre")
                .changed()
            {
                *toggled = Some(r.id.clone());
            }
            ui.label(
                RichText::new(date_label(&r.id))
                    .size(17.0)
                    .family(theme::semibold()),
            );
            egui::Frame::new()
                .fill(colour.gamma_multiply(0.25))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(health_word(r.health))
                            .size(12.5)
                            .color(colour),
                    );
                });
            if !r.route.is_empty() {
                theme::muted(ui, &format!("route {}", r.route));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(format!("{}  Ouvrir le dossier", ph::FOLDER_OPEN))
                            .corner_radius(CornerRadius::same(10)),
                    )
                    .clicked()
                {
                    *open = Some(run.dir.clone());
                }
            });
        });
        let sent = match &run.marker {
            Marker::None => None,
            Marker::Sent(at) if at.is_empty() => Some((format!("{} Envoyé", ph::CHECK), theme::OK)),
            Marker::Sent(at) => Some((format!("{} Envoyé · {at}", ph::CHECK), theme::OK)),
            Marker::Refused(why) => Some((format!("{} Non envoyé : {why}", ph::WARNING), theme::WARN)),
        };
        if let Some((text, colour)) = sent {
            ui.label(RichText::new(text).color(colour).size(13.0));
        }
        if !r.headline.is_empty() {
            ui.label(
                RichText::new(&r.headline)
                    .size(19.0)
                    .family(theme::bold())
                    .color(colour),
            );
        }
        if !r.advice.is_empty() {
            theme::muted(ui, &r.advice);
        }
        if let Some(proposal) = &r.proposal {
            ui.add_space(10.0);
            proposal_block(ui, proposal);
        }
        ui.add_space(8.0);
        let s = &r.overall;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            stat(ui, &fr(s.fps, 0), "FPS", Color32::WHITE);
            stat(ui, &fr(s.low_1, 0), "1 % low", theme::TEXT);
            stat(ui, &fr(s.low_01, 0), "0,1 % low", theme::TEXT);
            stat(
                ui,
                &s.hitches.to_string(),
                "accrocs",
                if s.hitches > 0 {
                    theme::WARN
                } else {
                    theme::TEXT
                },
            );
            let micro = run.microstutters();
            stat(
                ui,
                &micro.to_string(),
                "micro-saccades",
                if micro > 0 { theme::WARN } else { theme::TEXT },
            );
            stat(ui, &format!("{} ms", fr(s.p99_ms, 1)), "p99", theme::TEXT);
            stat(
                ui,
                &format!("{} s", fr(s.seconds, 0)),
                &format!("{} images", s.frames),
                theme::TEXT,
            );
        });
        ui.add_space(8.0);
        trace(ui, run, 120.0);
        let x = &run.details.run;
        if x.has_phases() || x.has_memory() {
            ui.add_space(10.0);
            ui.columns(2, |cols| {
                phases_block(&mut cols[0], x);
                memory_block(&mut cols[1], x);
            });
        }
        if !r.scenes.is_empty() {
            ui.add_space(10.0);
            scene_table(ui, run);
        }
        ui.add_space(8.0);
        theme::muted(ui, &engine_line(r));
        theme::muted(ui, &preset_line(r));
        theme::muted(ui, &pc_line(r));
        for note in &r.notes {
            ui.label(
                RichText::new(format!("{} {note}", ph::INFO))
                    .color(theme::WARN)
                    .size(13.0),
            );
        }
    });
}

/// `Réglages proposés`: the scores as labelled bars, then each change and why.
fn proposal_block(ui: &mut egui::Ui, p: &Proposal) {
    egui::Frame::new()
        .fill(theme::BG)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Réglages proposés").size(15.0).family(theme::semibold()));
                theme::muted(ui, &format!("essai {} sur {MAX_ITERATIONS}", p.iteration));
            });
            let reached = matches!(p.verdict, Verdict::ReachedKeep | Verdict::Relax);
            ui.label(
                RichText::new(format!("Cible {} FPS : {}", p.target_fps, p.verdict.words_fr()))
                    .color(if reached { theme::OK } else { theme::MUTED }),
            );
            ui.add_space(6.0);
            ui.columns(3, |cols| {
                let scores = [
                    ("Qualité", p.scores.quality),
                    ("Performance", p.scores.performance),
                    ("Fluidité", p.scores.fluidity),
                ];
                for (ui, (label, score)) in cols.iter_mut().zip(scores) {
                    ui.label(RichText::new(format!("{label} : {score} %")).size(13.0));
                    ui.add(
                        egui::ProgressBar::new(f32::from(score) / 100.0)
                            .desired_height(6.0)
                            .fill(theme::ACCENT),
                    );
                }
            });
            ui.add_space(6.0);
            for c in &p.changes {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{} : {} → {}",
                        c.label_fr,
                        token_fr(&c.key, &c.from),
                        token_fr(&c.key, &c.to)
                    ));
                    theme::muted(ui, &c.reason_fr);
                });
            }
            theme::muted(ui, &p.text_fr);
        });
}

const GAME: Color32 = theme::ACCENT;
const SUBMIT: Color32 = Color32::from_rgb(120, 190, 255);
const WAIT: Color32 = Color32::from_rgb(110, 120, 140);
const GPU: Color32 = Color32::from_rgb(150, 120, 240);

fn bound_colour(bound: Bound) -> Color32 {
    match bound {
        Bound::Cpu => theme::WARN,
        Bound::Gpu => GPU,
        Bound::Balanced => theme::OK,
        Bound::Unknown => theme::MUTED,
    }
}

/// A horizontal bar of `segments` (ms, colour) over `scale` ms.
fn bar(ui: &mut egui::Ui, width: f32, segments: &[(f32, Color32)], scale: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 14.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), theme::BG);
    let mut x = rect.left();
    for (ms, colour) in segments {
        let w = (ms / scale.max(0.001)).clamp(0.0, 1.0) * rect.width();
        if w > 0.0 {
            let seg = egui::Rect::from_min_size(
                egui::pos2(x, rect.top()),
                egui::vec2(w.min(rect.right() - x), rect.height()),
            );
            p.rect_filled(seg, CornerRadius::ZERO, *colour);
            x += w;
        }
    }
}

fn block_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(14.5).family(theme::semibold()));
}

fn legend(ui: &mut egui::Ui, items: &[(&str, Color32)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (text, colour) in items {
            ui.label(RichText::new(ph::CIRCLE).size(9.0).color(*colour));
            ui.label(RichText::new(*text).size(12.0).color(theme::MUTED));
        }
    });
}

/// Where a frame's time went: the CPU bar split into game, submit and the
/// wait on present, the GPU busy bar, both on one scale, the bound word,
/// the p99 of each side.
fn phases_block(ui: &mut egui::Ui, x: &Extra) {
    block_title(ui, "Phases");
    if !x.has_phases() {
        theme::muted(ui, "Pas de mesure des phases sur ce benchmark.");
        return;
    }
    let p = &x.phases;
    let scale = p.cpu_ms.max(p.gpu_ms).max(x.cpu_p99_ms.max(x.gpu_p99_ms) * 0.6).max(1.0);
    let label_w = 34.0;
    let value_w = 64.0;
    let bar_w = (ui.available_width() - label_w - value_w - 24.0).max(60.0);
    let split: [(f32, Color32); 3] = [
        (p.game_ms, GAME),
        (p.submit_ms, SUBMIT),
        (p.present_wait_ms, WAIT),
    ];
    let shares: f32 = split.iter().map(|(ms, _)| ms).sum();
    for (name, segments, total) in [
        (
            "CPU",
            if shares > 0.0 { split.to_vec() } else { vec![(p.cpu_ms, GAME)] },
            p.cpu_ms,
        ),
        ("GPU", vec![(p.gpu_ms, GPU)], p.gpu_ms),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized(
                [label_w, 14.0],
                egui::Label::new(RichText::new(name).size(12.5).color(theme::MUTED)),
            );
            bar(ui, bar_w, &segments, scale);
            ui.label(RichText::new(format!("{} ms", fr(total, 1))).size(12.5));
        });
    }
    if shares > 0.0 {
        legend(
            ui,
            &[
                (&format!("jeu {}", fr(p.game_ms, 1)), GAME),
                (&format!("soumission {}", fr(p.submit_ms, 1)), SUBMIT),
                (&format!("attente present {}", fr(p.present_wait_ms, 1)), WAIT),
            ],
        );
    }
    let mut extras = Vec::new();
    if p.pso_ms > 0.0 {
        extras.push(format!("pipelines {} ms", fr(p.pso_ms, 1)));
    }
    if p.stream_ms > 0.0 {
        extras.push(format!("streaming {} ms", fr(p.stream_ms, 1)));
    }
    if x.pipelines_missing > 0 {
        extras.push(format!("{} pipelines manquants", x.pipelines_missing));
    }
    if x.draws_avg > 0.0 {
        extras.push(format!("{} draws par image", fr(x.draws_avg, 0)));
    }
    if !extras.is_empty() {
        ui.label(RichText::new(join(&extras)).size(12.5).color(theme::MUTED));
    }
    ui.horizontal_wrapped(|ui| {
        let word = bound_word(p.bound);
        if !word.is_empty() {
            let colour = bound_colour(p.bound);
            egui::Frame::new()
                .fill(colour.gamma_multiply(0.25))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(RichText::new(word).size(12.5).color(colour));
                });
        }
        if x.cpu_p99_ms > 0.0 || x.gpu_p99_ms > 0.0 {
            ui.label(
                RichText::new(format!(
                    "p99 CPU {} ms · GPU {} ms",
                    fr(x.cpu_p99_ms, 1),
                    fr(x.gpu_p99_ms, 1)
                ))
                .size(12.5)
                .color(theme::MUTED),
            );
        }
    });
}

/// VRAM from start to end with the peak and the budget as a bar, then RAM.
fn memory_block(ui: &mut egui::Ui, x: &Extra) {
    block_title(ui, "Mémoire");
    if !x.has_memory() {
        theme::muted(ui, "Pas de mesure mémoire sur ce benchmark.");
        return;
    }
    let m = &x.memory;
    if m.vram_peak > 0 {
        let scale = m.vram_budget.max(m.vram_peak).max(1) as f32;
        let over_budget = m.vram_budget > 0 && m.vram_peak > m.vram_budget;
        ui.horizontal(|ui| {
            ui.add_sized(
                [44.0, 14.0],
                egui::Label::new(RichText::new("VRAM").size(12.5).color(theme::MUTED)),
            );
            let bar_w = (ui.available_width() - 150.0).max(60.0);
            bar(
                ui,
                bar_w,
                &[
                    (m.vram_end as f32, theme::VRAM),
                    (
                        m.vram_peak.saturating_sub(m.vram_end) as f32,
                        if over_budget {
                            theme::BAD_MUTED
                        } else {
                            theme::VRAM.gamma_multiply(0.5)
                        },
                    ),
                ],
                scale,
            );
            ui.label(
                RichText::new(format!("{} -> {} Go", go(m.vram_start), go(m.vram_end))).size(12.5),
            );
        });
        let mut parts = vec![format!("pic {} Go", go(m.vram_peak))];
        if m.vram_budget > 0 {
            parts.push(format!("budget {} Go", go(m.vram_budget)));
        }
        ui.label(
            RichText::new(join(&parts))
                .size(12.5)
                .color(if over_budget { theme::BAD_MUTED } else { theme::MUTED }),
        );
    }
    if m.ram_peak > 0 {
        ui.label(
            RichText::new(format!(
                "RAM {} -> {} Go · pic {} Go",
                go(m.ram_start),
                go(m.ram_end),
                go(m.ram_peak)
            ))
            .size(12.5),
        );
    }
}

/// One row per scene: the frame figures, then the CPU and GPU time, the
/// VRAM peak, the missing pipelines and the bound tag (`n/d` when the
/// engine did not measure them).
fn scene_table(ui: &mut egui::Ui, run: &Loaded) {
    egui::Grid::new(("bench-scenes", &run.run.id))
        .striped(true)
        .spacing(egui::vec2(16.0, 4.0))
        .show(ui, |ui| {
            for h in [
                "Scène",
                "FPS",
                "1 % low",
                "p99",
                "CPU",
                "GPU",
                "VRAM pic",
                "Pipelines manquants",
                "Limite",
            ] {
                header_cell(ui, h);
            }
            ui.end_row();
            for (i, scene) in run.run.scenes.iter().enumerate() {
                let x = run.details.scene(i);
                let name: String = scene.name.chars().take(22).collect();
                cell(ui, &name, theme::TEXT, true);
                cell(ui, &fr(scene.stats.fps, 0), theme::TEXT, false);
                cell(ui, &fr(scene.stats.low_1, 0), theme::TEXT, false);
                cell(ui, &format!("{} ms", fr(scene.stats.p99_ms, 1)), theme::TEXT, false);
                let ms = |v: f32| {
                    if v > 0.0 {
                        format!("{} ms", fr(v, 1))
                    } else {
                        "n/d".to_string()
                    }
                };
                cell(ui, &ms(x.phases.cpu_ms), theme::TEXT, false);
                cell(ui, &ms(x.phases.gpu_ms), theme::TEXT, false);
                cell(
                    ui,
                    &if x.memory.vram_peak > 0 {
                        format!("{} Go", go(x.memory.vram_peak))
                    } else {
                        "n/d".into()
                    },
                    theme::TEXT,
                    false,
                );
                cell(
                    ui,
                    &if x.has_phases() { x.pipelines_missing.to_string() } else { "n/d".into() },
                    if x.pipelines_missing > 0 { theme::WARN } else { theme::TEXT },
                    false,
                );
                cell(
                    ui,
                    bound_tag(x.phases.bound),
                    bound_colour(x.phases.bound),
                    x.phases.bound != Bound::Unknown,
                );
                ui.end_row();
            }
        });
}

/// Frame time over the run: each pixel column shows the slowest frame of
/// its slice of time, so a hitch is never averaged away. Guide lines at
/// 60 and 30 FPS, faint bars where a scene begins.
fn trace(ui: &mut egui::Ui, run: &Loaded, height: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), theme::BG);
    let frames = &run.trace;
    if frames.is_empty() {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Aucune image enregistrée",
            FontId::new(13.0, egui::FontFamily::Proportional),
            theme::MUTED,
        );
        return;
    }
    let total_ms: f32 = frames.iter().sum::<f32>().max(1.0);
    let top_ms = (run.run.overall.p99_ms * 1.6).clamp(40.0, 120.0);
    let inner = rect.shrink2(egui::vec2(6.0, 6.0));
    let y_of = |ms: f32| inner.bottom() - (ms / top_ms).clamp(0.0, 1.0) * inner.height();
    for (ms, label) in [(1000.0 / 60.0, "60"), (1000.0 / 30.0, "30")] {
        if ms < top_ms {
            let y = y_of(ms);
            p.line_segment(
                [egui::pos2(inner.left(), y), egui::pos2(inner.right(), y)],
                Stroke::new(1.0, Color32::from_white_alpha(28)),
            );
            p.text(
                egui::pos2(inner.right() - 2.0, y - 2.0),
                Align2::RIGHT_BOTTOM,
                format!("{label} FPS"),
                FontId::new(10.5, egui::FontFamily::Proportional),
                theme::MUTED,
            );
        }
    }
    // Scene starts, by time.
    let mut at_ms = 0.0;
    let mut next_scene = 0;
    let columns = inner.width().max(1.0) as usize;
    let mut maxes = vec![0.0f32; columns];
    for (i, ms) in frames.iter().enumerate() {
        while next_scene < run.scene_starts.len() && run.scene_starts[next_scene].0 == i {
            let x = inner.left() + at_ms / total_ms * inner.width();
            if next_scene > 0 {
                p.line_segment(
                    [egui::pos2(x, inner.top()), egui::pos2(x, inner.bottom())],
                    Stroke::new(1.0, Color32::from_white_alpha(40)),
                );
            }
            let name: String = run.scene_starts[next_scene].1.chars().take(14).collect();
            p.text(
                egui::pos2(x + 4.0, inner.top()),
                Align2::LEFT_TOP,
                name,
                FontId::new(10.5, egui::FontFamily::Proportional),
                theme::MUTED,
            );
            next_scene += 1;
        }
        let col = ((at_ms / total_ms) * columns as f32) as usize;
        let col = col.min(columns - 1);
        maxes[col] = maxes[col].max(*ms);
        at_ms += ms;
    }
    let step = inner.width() / columns.max(1) as f32;
    let mut points = Vec::with_capacity(columns);
    let mut last = frames[0];
    for (i, m) in maxes.iter().enumerate() {
        // An empty column (a long frame spanning several) repeats the last value.
        let v = if *m > 0.0 { *m } else { last };
        last = v;
        points.push(egui::pos2(inner.left() + step * i as f32, y_of(v)));
    }
    p.add(egui::Shape::line(points, Stroke::new(1.5, theme::ACCENT)));
    // Hitches, as dots in bad at their time.
    let mut scene_offset_ms = 0.0;
    for scene in &run.run.scenes {
        for h in &scene.hitches {
            let x = inner.left()
                + ((scene_offset_ms + h.at * 1000.0) / total_ms).clamp(0.0, 1.0) * inner.width();
            p.circle_filled(egui::pos2(x, y_of(h.ms)), 3.0, theme::BAD);
        }
        scene_offset_ms += scene.frames.iter().sum::<f32>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_bench::{
        run::{Engine, Hardware, Hitch, Microstutter, Preset, SceneRun, Stats},
        ui::{Memory, Phases},
    };

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("7th-bench-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// A run with phase and memory figures, as the engine will write them.
    fn extra() -> Extra {
        Extra {
            phases: Phases {
                cpu_ms: 12.3,
                game_ms: 6.1,
                submit_ms: 3.0,
                present_wait_ms: 3.2,
                gpu_ms: 9.8,
                pso_ms: 0.4,
                stream_ms: 0.2,
                bound: Bound::Cpu,
            },
            memory: Memory {
                vram_start: 6246,
                vram_end: 7578,
                vram_peak: 8090,
                vram_budget: 14336,
                ram_start: 8397,
                ram_end: 9318,
                ram_peak: 9523,
            },
            cpu_p99_ms: 18.2,
            gpu_p99_ms: 14.0,
            pipelines_missing: 3,
            draws_avg: 1840.0,
        }
    }

    /// The run with `x` written into it and into every scene.
    fn with_details(mut run: Run, x: &Extra) -> Run {
        run.phases = x.phases;
        run.memory = x.memory;
        run.cpu_p99_ms = x.cpu_p99_ms;
        run.gpu_p99_ms = x.gpu_p99_ms;
        run.pipelines_missing = x.pipelines_missing;
        run.draws_avg = x.draws_avg;
        for s in &mut run.scenes {
            s.phases = x.phases;
            s.memory = x.memory;
            s.cpu_p99_ms = x.cpu_p99_ms;
            s.gpu_p99_ms = x.gpu_p99_ms;
            s.pipelines_missing = x.pipelines_missing;
            s.draws_avg = x.draws_avg;
        }
        run
    }

    fn sample() -> Run {
        let stats = Stats {
            frames: 7200,
            seconds: 120.0,
            fps: 60.4,
            low_1: 41.2,
            low_01: 28.9,
            p50_ms: 16.2,
            p95_ms: 22.1,
            p99_ms: 31.7,
            worst_ms: 112.0,
            hitches: 2,
        };
        let scene = |name: &str, index: u32| SceneRun {
            name: name.into(),
            zone_index: index,
            stats: stats.clone(),
            fps_shown: if index == 0 { Some(118.0) } else { None },
            presents: 14400,
            frames: vec![16.0, 17.0, 50.0, 16.0],
            hitches: vec![Hitch {
                at: 1.0,
                ms: 50.0,
                pos: [0.0; 3],
                cause: larp_bench::ui::Cause::Shaders,
            }],
            microstutters: vec![Microstutter {
                at: 0.5,
                ms: 24.0,
                late_ms: 8.0,
            }],
            camera_held: 0,
            ..Default::default()
        };
        Run {
            schema: 1,
            env: Default::default(),
            id: "20261227-101200".into(),
            engine: Engine {
                name: "7th".into(),
                version: "0.9.0".into(),
                build_stamp: "1b".into(),
            },
            hardware: Hardware {
                cpu: "AMD Ryzen 7 9800X3D".into(),
                gpu: "NVIDIA GeForce RTX 5080".into(),
                driver: "595.84".into(),
                vram_mib: 16384,
                ram_mib: 32768,
                width: 2560,
                height: 1440,
                refresh_hz: Some(240.0),
                windows: "Windows 11 26300".into(),
            },
            preset: Preset {
                name: "Ultra".into(),
                upscaler: "DLSS".into(),
                quality: "Qualité".into(),
                frame_gen: "x2".into(),
                ray_reconstruction: "activée".into(),
                rt: "ultra".into(),
                path_tracing: "désactivé".into(),
                resolution_scale: "100 %".into(),
                reflex: "boost".into(),
                vsync: "désactivée".into(),
                cap_fps: "aucun".into(),
            },
            route: "leonida-7th".into(),
            route_hash: "abc".into(),
            overall: stats.clone(),
            scenes: vec![scene("Plage de nuit", 0), scene("Autoroute", 1)],
            notes: vec!["Le score ne compte que les images réelles".into()],
            health: Health::Fair,
            headline: "Fluide avec quelques accrocs".into(),
            advice: "Relancez après le préchauffage des shaders.".into(),
            ..Default::default()
        }
    }

    fn write_line(path: &Path, line: &str) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, format!("{}\n", line.trim()))
    }

    #[test]
    fn runs_load_newest_first_and_only_when_finished() {
        let dir = temp("load");
        let runs = dir.join(DIR);
        fs::create_dir_all(runs.join("20261227-101200")).unwrap();
        fs::create_dir_all(runs.join("20261228-090000")).unwrap();
        fs::create_dir_all(runs.join("20261229-000000")).unwrap(); // unfinished: no run.json
        let mut a = sample();
        a.id = "20261227-101200".into();
        let mut b = sample();
        b.id = "20261228-090000".into();
        fs::write(
            runs.join("20261227-101200/run.json"),
            serde_json::to_vec(&a).unwrap(),
        )
        .unwrap();
        fs::write(
            runs.join("20261228-090000/run.json"),
            serde_json::to_vec(&b).unwrap(),
        )
        .unwrap();
        fs::write(runs.join("20261228-090000/rapport.txt"), "Titre\n").unwrap();
        let loaded = load_runs(&dir);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].run.id, "20261228-090000");
        assert_eq!(loaded[0].trace.len(), 8);
        assert_eq!(
            loaded[0].scene_starts,
            vec![
                (0, "Plage de nuit".to_string()),
                (4, "Autoroute".to_string())
            ]
        );
        assert_eq!(loaded[0].microstutters(), 2);
        // An old run.json has no phase or memory figures: defaults, no error.
        assert!(!loaded[0].details.run.has_phases());
        assert_eq!(loaded[0].details.run, Extra::default());
        assert_eq!(loaded[0].details.scenes, vec![Extra::default(); 2]);
        assert_eq!(loaded[0].marker, Marker::None);
        assert_eq!(signature(&dir).len(), 2);
        // The send markers are part of the signature and of the marker.
        write_line(&runs.join("20261227-101200").join(SEND_FAILED_MARKER), "Serveur injoignable").unwrap();
        assert_eq!(signature(&dir)[0].2, Marker::Refused("Serveur injoignable".into()));
        write_line(&runs.join("20261227-101200").join(SEND_DONE_MARKER), "2026-12-27 10:13:00 UTC").unwrap();
        assert_eq!(
            marker_of(&runs.join("20261227-101200")),
            Marker::Sent("2026-12-27 10:13:00 UTC".into())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn details_come_from_the_run_and_old_files_still_load() {
        let x = extra();
        let run = with_details(sample(), &x);
        let d = Details::of_run(&run);
        assert_eq!(d.run, x);
        assert_eq!(d.scenes.len(), 2);
        assert_eq!(d.scene(1), x);
        assert_eq!(d.scene(7), Extra::default());
        assert!(d.run.has_phases() && d.run.has_memory());
        let plain = Details::of_run(&sample());
        assert_eq!(plain.run, Extra::default());
        assert_eq!(plain.scenes, vec![Extra::default(); 2]);
        // A run.json from before the phase and memory fields: the keys are
        // not there at all, at the run level nor in the scenes.
        let mut v = serde_json::to_value(&run).unwrap();
        let strip = |o: &mut serde_json::Value| {
            let map = o.as_object_mut().unwrap();
            for key in ["phases", "memory", "cpu_p99_ms", "gpu_p99_ms", "pipelines_missing", "draws_avg", "cpu_ms", "gpu_ms"] {
                map.remove(key);
            }
        };
        strip(&mut v);
        for s in v["scenes"].as_array_mut().unwrap() {
            strip(s);
        }
        let old = serde_json::to_vec(&v).unwrap();
        assert!(!String::from_utf8_lossy(&old).contains("phases"));
        let back: Run = serde_json::from_slice(&old).unwrap();
        assert_eq!(back, sample());
        let d = Details::of_run(&back);
        assert_eq!(d, plain);
        assert!(!d.run.has_phases() && !d.run.has_memory());
    }

    #[test]
    fn delta_labels_tell_better_from_worse() {
        assert_eq!(delta_label(60.0, 63.2, 0, false), ("+3".into(), Some(true)));
        assert_eq!(delta_label(60.0, 55.0, 0, false), ("-5".into(), Some(false)));
        assert_eq!(delta_label(31.7, 28.1, 1, true), ("-3,6".into(), Some(true)));
        assert_eq!(delta_label(12.0, 12.9, 1, true), ("+0,9".into(), Some(false)));
        assert_eq!(delta_label(12.0, 12.04, 1, true), ("+0,0".into(), None));
        assert_eq!(delta_label(0.0, 12.0, 1, true), ("n/d".into(), None));
        assert_eq!(bound_word(Bound::Gpu), "limité par le GPU");
        assert_eq!(bound_word(Bound::Balanced), "équilibré");
        assert_eq!(bound_word(Bound::Unknown), "");
        assert_eq!(bound_tag(Bound::Unknown), "n/d");
    }

}
