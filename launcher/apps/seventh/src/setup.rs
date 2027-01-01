//! The first-launch configuration: the game folder, the saves to bring in,
//! the shader preparation. Shown once, over every other screen; the Outils
//! screen can open it again. `[launcher] first_run_done` in `lmb.toml`
//! remembers it.
use crate::{
    app::{App, Tab},
    play, theme,
};
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use egui_phosphor::regular as ph;
use larp_launcher::{
    discover,
    saves::{self, ImportResult, SaveSource},
};
use larp_settings_core::toml::LmbDoc;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

const DONE_KEY: &str = "first_run_done";

/// Whether the configuration has still to be done. An install that already
/// names its game folder and predates this screen is not asked again; one
/// left half-way is.
pub fn needed(doc: &LmbDoc) -> bool {
    match doc.get("launcher", DONE_KEY).and_then(|v| v.scalar_text()) {
        Some(v) => !v.trim().eq_ignore_ascii_case("true"),
        None => doc
            .get("meta", "game_dir")
            .and_then(|v| v.scalar_text())
            .is_none_or(|dir| dir.trim().is_empty()),
    }
}

/// A folder (or executable) the title can start from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub exe: PathBuf,
    /// What `[meta] game_dir` gets: the folder when it is enough to find the
    /// executable, else the executable itself.
    pub setting: PathBuf,
    pub missing: Vec<&'static str>,
}

/// Checks what the player picked: the game folder or the `.exe` in it.
pub fn check_game(picked: &Path) -> Result<Game, String> {
    let Some(exe) = discover::resolve_executable(picked) else {
        return Err(if picked.is_dir() {
            "Pas d'exécutable du jeu reconnu dans ce dossier. S'il contient plusieurs .exe, choisis directement celui du jeu.".into()
        } else {
            "Ce fichier n'est pas l'exécutable du jeu.".into()
        });
    };
    if !discover::is_in_game_folder(&exe) {
        return Err("Ce dossier ne contient pas les fichiers du jeu. Choisis le dossier où se trouvent l'exécutable et Bink2Scarlett.dll.".into());
    }
    let dir = exe.parent().unwrap_or(&exe).to_path_buf();
    let missing = discover::game_files(&dir).missing;
    let setting = if discover::resolve_executable(&dir).as_ref() == Some(&exe) {
        dir
    } else {
        exe.clone()
    };
    Ok(Game {
        exe,
        setting,
        missing,
    })
}

/// A new install whose settings nobody chose yet: it may get the preset of this PC's card.
fn fresh(doc: &LmbDoc) -> bool {
    needed(doc) && doc.get("meta", "launcher_preset").is_none()
}

fn is_hex(name: &str, len: usize) -> bool {
    name.len() == len && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether a picked folder or `.zip` is laid out like saves. The import takes
/// a whole folder, so an unrelated one is refused here.
pub fn looks_like_saves(picked: &Path) -> bool {
    if picked.is_file() {
        return picked
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    }
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let own = name(picked);
    if own.eq_ignore_ascii_case("saves") || is_hex(&own, 16) {
        return picked.is_dir();
    }
    if saves::infer_title_id(picked).is_some() {
        return true;
    }
    std::fs::read_dir(picked)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            let child = name(&e.path());
            e.path().is_dir() && (child.eq_ignore_ascii_case("saves") || is_hex(&child, 16))
        })
}

fn import(root: &Path, game: Option<&Path>, source: &Path) -> Result<ImportResult, String> {
    let current = discover::title_id(root, game);
    saves::import_title_id(&current, source)
        .and_then(|id| saves::import_saves(root, &id, source, false))
        .map_err(|e| format!("{e:#}"))
}

fn size(bytes: u64) -> String {
    format!("{:.1} Mo", bytes as f64 / (1024.0 * 1024.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Game,
    Saves,
    Shaders,
}

impl Step {
    const ALL: [(Step, &'static str); 3] = [
        (Step::Game, "Le jeu"),
        (Step::Saves, "Sauvegardes"),
        (Step::Shaders, "Shaders"),
    ];
}

pub struct View {
    /// First configuration of a new install (`fresh`).
    fresh: bool,
    step: Step,
    game: Option<Result<Game, String>>,
    /// The game was found on this PC, not picked.
    found: bool,
    sources: Option<Vec<SaveSource>>,
    sources_rx: Option<mpsc::Receiver<Vec<SaveSource>>>,
    import_rx: Option<mpsc::Receiver<Result<ImportResult, String>>>,
    imported: Option<Result<ImportResult, String>>,
    error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    PickFolder,
    PickExe,
    PickSavesFolder,
    PickSavesZip,
    Import(PathBuf),
    To(Step),
    Later,
    Finish { prepare: bool },
}

fn primary(text: &str) -> egui::Button<'static> {
    egui::Button::new(
        egui::RichText::new(text.to_owned())
            .size(16.0)
            .family(theme::semibold())
            .color(Color32::WHITE),
    )
    .fill(theme::ACCENT)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(12))
    .min_size(egui::vec2(170.0, 46.0))
}

fn secondary(text: String) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(text).size(15.0).family(theme::semibold()))
        .fill(theme::FIELD)
        .stroke(Stroke::new(1.0, theme::CARD_EDGE))
        .corner_radius(CornerRadius::same(12))
        .min_size(egui::vec2(170.0, 46.0))
}

fn note(ui: &mut egui::Ui, icon: &str, text: &str, color: Color32) {
    ui.horizontal_top(|ui| {
        ui.label(theme::icon(icon, 20.0, color));
        ui.add(egui::Label::new(egui::RichText::new(text).color(color)).wrap());
    });
}

fn title(ui: &mut egui::Ui, text: &str, sub: &str) {
    ui.label(egui::RichText::new(text).size(26.0).family(theme::bold()).color(Color32::WHITE));
    ui.add(egui::Label::new(egui::RichText::new(sub).color(theme::MUTED)).wrap());
    ui.add_space(14.0);
}

impl View {
    pub fn new(found: Option<&Path>) -> Self {
        let game = found
            .filter(|exe| discover::is_in_game_folder(exe))
            .and_then(|exe| check_game(exe).ok());
        Self {
            step: Step::Game,
            fresh: false,
            found: game.is_some(),
            game: game.map(Ok),
            sources: None,
            sources_rx: None,
            import_rx: None,
            imported: None,
            error: None,
        }
    }

    fn game(&self) -> Option<&Game> {
        self.game.as_ref().and_then(|g| g.as_ref().ok())
    }

    fn poll(&mut self) -> bool {
        if let Some(rx) = &self.sources_rx
            && let Ok(list) = rx.try_recv()
        {
            self.sources = Some(list);
            self.sources_rx = None;
        }
        if let Some(rx) = &self.import_rx {
            match rx.try_recv() {
                Ok(result) => {
                    self.imported = Some(result);
                    self.import_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.imported = Some(Err("L'import s'est arrêté avant la fin.".into()));
                    self.import_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        self.sources_rx.is_some() || self.import_rx.is_some()
    }

    fn steps(&self, ui: &mut egui::Ui) {
        let at = Step::ALL.iter().position(|(s, _)| *s == self.step).unwrap_or(0);
        ui.horizontal(|ui| {
            for (i, (_, label)) in Step::ALL.iter().enumerate() {
                let color = if i <= at { theme::ACCENT } else { theme::MUTED };
                let mark = if i < at {
                    ph::CHECK.to_owned()
                } else {
                    (i + 1).to_string()
                };
                let (rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                if i <= at {
                    ui.painter().circle_filled(rect.center(), 14.0, theme::ACCENT);
                } else {
                    ui.painter()
                        .circle_stroke(rect.center(), 13.0, Stroke::new(1.5, theme::MUTED));
                }
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    mark,
                    egui::FontId::new(14.0, theme::semibold()),
                    if i <= at { Color32::WHITE } else { theme::MUTED },
                );
                ui.label(egui::RichText::new(*label).family(theme::semibold()).color(if i == at {
                    Color32::WHITE
                } else {
                    color
                }));
                if i + 1 < Step::ALL.len() {
                    ui.add_space(12.0);
                }
            }
        });
    }

    fn game_step(&self, ui: &mut egui::Ui, out: &mut Option<Action>) {
        title(
            ui,
            "Où est le jeu ?",
            "Choisis le dossier du jeu, celui qui contient son exécutable et Bink2Scarlett.dll. Tes propres fichiers restent où ils sont : rien n'est copié ni modifié.",
        );
        match &self.game {
            Some(Ok(game)) => {
                let text = if self.found {
                    "Jeu trouvé sur ce PC. Vérifie que c'est le bon dossier."
                } else {
                    "Jeu reconnu."
                };
                note(ui, ph::CHECK_CIRCLE, text, theme::OK);
                theme::muted(ui, &game.exe.display().to_string());
                if !game.missing.is_empty() {
                    note(
                        ui,
                        ph::WARNING,
                        &format!("Fichiers absents : {}. Le jeu peut refuser de démarrer.", game.missing.join(", ")),
                        theme::WARN,
                    );
                }
            }
            Some(Err(e)) => note(ui, ph::WARNING, e, theme::BAD),
            None => note(ui, ph::INFO, "Aucun jeu trouvé automatiquement sur ce PC.", theme::MUTED),
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui
                .add(secondary(format!("{}  Choisir le dossier", ph::FOLDER_OPEN)))
                .clicked()
            {
                *out = Some(Action::PickFolder);
            }
            if ui
                .add(secondary(format!("{}  Choisir le .exe", ph::FILE)))
                .clicked()
            {
                *out = Some(Action::PickExe);
            }
        });
    }

    fn saves_step(&self, ui: &mut egui::Ui, out: &mut Option<Action>) {
        title(
            ui,
            "Tu as déjà une sauvegarde ?",
            "Importe-la depuis une ancienne installation : son dossier data, un dossier saves ou un .zip. L'original n'est pas touché. Sinon, continue.",
        );
        let busy = self.import_rx.is_some();
        match &self.sources {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    theme::muted(ui, "Recherche de sauvegardes sur ce PC…");
                });
            }
            Some(list) if list.is_empty() => {
                theme::muted(ui, "Aucune autre installation avec des sauvegardes trouvée à côté de celle-ci.");
            }
            Some(list) => {
                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                    for source in list {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 130.0).max(200.0));
                                ui.add(
                                    egui::Label::new(source.path.display().to_string().replace('/', "\\")).truncate(),
                                );
                                theme::muted(
                                    ui,
                                    &format!("{} fichiers, {}", source.slot_count, size(source.total_bytes)),
                                );
                            });
                            if ui.add_enabled(!busy, egui::Button::new("Importer")).clicked() {
                                *out = Some(Action::Import(source.path.clone()));
                            }
                        });
                    }
                });
            }
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!busy, secondary(format!("{}  Choisir un dossier", ph::FOLDER_OPEN)))
                .clicked()
            {
                *out = Some(Action::PickSavesFolder);
            }
            if ui
                .add_enabled(!busy, secondary(format!("{}  Choisir un .zip", ph::ARCHIVE)))
                .clicked()
            {
                *out = Some(Action::PickSavesZip);
            }
        });
        ui.add_space(8.0);
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                theme::muted(ui, "Import en cours…");
            });
        }
        match &self.imported {
            Some(Ok(r)) => note(
                ui,
                ph::CHECK_CIRCLE,
                &match &r.backup_dir {
                    Some(_) => format!("{} fichiers importés. Tes sauvegardes précédentes ont été mises de côté.", r.copied_files),
                    None => format!("{} fichiers importés.", r.copied_files),
                },
                theme::OK,
            ),
            Some(Err(e)) => note(ui, ph::WARNING, &format!("Import impossible : {e}"), theme::BAD),
            None => {}
        }
    }

    fn shaders_step(&self, ui: &mut egui::Ui, ready: Option<&str>, prepared: bool) {
        title(
            ui,
            "Préparer les shaders",
            "Recommandé avant de jouer. Le moteur compile les shaders du jeu à l'avance pour ta carte graphique, puis se ferme tout seul.",
        );
        note(ui, ph::CLOCK, "Compte plusieurs minutes. C'est à refaire seulement quand tu installes une nouvelle version.", theme::TEXT);
        note(ui, ph::INFO, "Si tu passes cette étape, le premier lancement fera ce travail lui-même : l'attente sera plus longue et les commandes resteront bloquées pendant ce temps.", theme::MUTED);
        note(ui, ph::PLUG, "Ferme les autres jeux et laisse le PC branché pendant la préparation.", theme::MUTED);
        ui.add_space(6.0);
        if prepared {
            note(ui, ph::CHECK_CIRCLE, "Les shaders sont déjà prêts pour cette version.", theme::OK);
        }
        if let Some(reason) = ready {
            note(ui, ph::WARNING, reason, theme::WARN);
        }
    }
}

impl App {
    pub fn open_setup(&mut self) {
        let mut view = View::new(self.game_exe.as_deref());
        view.fresh = fresh(&self.doc);
        self.setup = Some(view);
    }

    /// Writes the game folder, and the flag that says where the configuration stands.
    fn write_setup(&mut self, game: Option<&Game>, done: bool) -> Result<(), String> {
        let dir = game.map(|g| g.setting.display().to_string());
        self.cfg.edit_document(|doc| {
            if let Some(dir) = &dir {
                doc.set("meta", "game_dir", dir.as_str());
            }
            doc.set("launcher", DONE_KEY, if done { "true" } else { "false" });
        });
        self.touched();
        self.save()
            .map_err(|e| format!("Enregistrement impossible : {e:#}"))
    }

    pub fn setup_screen(&mut self, ui: &mut egui::Ui, full: egui::Rect, ctx: &egui::Context) {
        let Some(mut view) = self.setup.take() else {
            return;
        };
        if view.poll() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        let not_ready = match (&self.hw, &self.engine) {
            (None, _) => Some("Détection du matériel en cours…".to_owned()),
            (_, None) => Some("Vérification du moteur en cours…".to_owned()),
            (_, Some(Err(e))) => Some(format!("Le moteur n'est pas vérifié : {e}")),
            _ => None,
        };
        let prepared = matches!(
            play::cache_state(play::engine_stamp(&self.root).as_ref(), self.prepared.as_ref()),
            play::CacheState::Fresh(_)
        );
        let mut action = None;
        let corner = egui::Rect::from_min_max(egui::pos2(full.right() - 130.0, full.top() + 18.0), egui::pos2(full.right() - 28.0, full.top() + 58.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(corner)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                if Self::icon_button(ui, ph::X, "Fermer") {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if Self::icon_button(ui, ph::MINUS, "Réduire") {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            },
        );
        let width = 720.0_f32.min(full.width() - 80.0);
        let height = 560.0_f32.min(full.height() - 60.0);
        let rect = egui::Rect::from_center_size(full.center(), egui::vec2(width, height));
        ui.painter().rect_filled(rect, CornerRadius::same(18), theme::CARD_SOLID);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(18),
            Stroke::new(1.0, theme::CARD_EDGE),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink2(egui::vec2(36.0, 28.0));
        let foot = egui::Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - 48.0), inner.max);
        let body = egui::Rect::from_min_max(inner.min, egui::pos2(inner.right(), foot.top() - 12.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(body)
                .layout(egui::Layout::top_down(egui::Align::Min)),
            |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.assets.logo {
                        ui.add(logo.image().fit_to_exact_size(egui::vec2(52.0, 52.0)));
                        ui.add_space(12.0);
                    }
                    view.steps(ui);
                });
                ui.add_space(16.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match view.step {
                            Step::Game => view.game_step(ui, &mut action),
                            Step::Saves => view.saves_step(ui, &mut action),
                            Step::Shaders => view.shaders_step(ui, not_ready.as_deref(), prepared),
                        }
                        if let Some(e) = &view.error {
                            note(ui, ph::WARNING, e, theme::BAD);
                        }
                    });
            },
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(foot)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| match view.step {
                Step::Game => {
                    if ui.add_enabled(view.game().is_some(), primary("Continuer")).clicked() {
                        action = Some(Action::To(Step::Saves));
                    }
                    if ui.add(secondary("Plus tard".into())).clicked() {
                        action = Some(Action::Later);
                    }
                }
                Step::Saves => {
                    if ui.add_enabled(view.import_rx.is_none(), primary("Continuer")).clicked() {
                        action = Some(Action::To(Step::Shaders));
                    }
                    if ui.add_enabled(view.import_rx.is_none(), secondary("Retour".into())).clicked() {
                        action = Some(Action::To(Step::Game));
                    }
                }
                Step::Shaders => {
                    if ui.add_enabled(not_ready.is_none(), primary("Préparer maintenant")).clicked() {
                        action = Some(Action::Finish { prepare: true });
                    }
                    if ui.add(secondary("Terminer sans préparer".into())).clicked() {
                        action = Some(Action::Finish { prepare: false });
                    }
                    if ui.add(secondary("Retour".into())).clicked() {
                        action = Some(Action::To(Step::Saves));
                    }
                }
            },
        );
        if let Some(action) = action {
            view.error = None;
            if !self.setup_act(&mut view, action, ctx) {
                return;
            }
        }
        self.setup = Some(view);
    }

    /// Runs one action; `false` once the screen is over.
    fn setup_act(&mut self, view: &mut View, action: Action, ctx: &egui::Context) -> bool {
        match action {
            Action::PickFolder | Action::PickExe => {
                let start = view
                    .game()
                    .and_then(|g| g.exe.parent().map(Path::to_path_buf))
                    .unwrap_or_else(|| self.root.clone());
                let dialog = rfd::FileDialog::new().set_directory(start);
                let picked = if action == Action::PickFolder {
                    dialog.pick_folder()
                } else {
                    dialog.add_filter("Exécutable", &["exe"]).pick_file()
                };
                if let Some(path) = picked {
                    view.found = false;
                    view.game = Some(check_game(&path));
                }
            }
            Action::PickSavesFolder | Action::PickSavesZip => {
                let dialog = rfd::FileDialog::new();
                let picked = if action == Action::PickSavesFolder {
                    dialog.pick_folder()
                } else {
                    dialog.add_filter("Archive zip", &["zip"]).pick_file()
                };
                if let Some(path) = picked {
                    if looks_like_saves(&path) {
                        return self.setup_act(view, Action::Import(path), ctx);
                    }
                    view.imported = Some(Err(
                        "pas de sauvegardes dans ce dossier. Choisis le dossier data ou saves de ton ancienne installation.".into(),
                    ));
                }
            }
            Action::Import(source) => {
                let (tx, rx) = mpsc::channel();
                let root = self.root.clone();
                let game = view.game().map(|g| g.exe.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(import(&root, game.as_deref(), &source));
                });
                view.imported = None;
                view.import_rx = Some(rx);
            }
            Action::To(step) => {
                if step == Step::Saves && view.step == Step::Game {
                    let game = view.game().cloned();
                    if let Err(e) = self.write_setup(game.as_ref(), false) {
                        view.error = Some(e);
                        return true;
                    }
                    let (tx, rx) = mpsc::channel();
                    let root = self.root.clone();
                    std::thread::spawn(move || {
                        let id = discover::title_id(&root, game.as_ref().map(|g| g.exe.as_path()));
                        let _ = tx.send(saves::discover_save_sources(&root, &id, &[]).unwrap_or_default());
                    });
                    view.sources = None;
                    view.sources_rx = Some(rx);
                }
                view.step = step;
            }
            Action::Later => {
                self.say("Configuration remise à plus tard", false);
                return false;
            }
            Action::Finish { prepare } => {
                // Before the shaders: what is prepared depends on the preset.
                if view.fresh
                    && let Some(name) = self.advised_preset()
                {
                    self.apply_preset(name);
                }
                if let Err(e) = self.write_setup(None, true) {
                    view.error = Some(e);
                    return true;
                }
                self.tab = Tab::Home;
                if prepare {
                    self.start_prepare(ctx);
                } else {
                    self.say("Configuration terminée", false);
                }
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("7th-setup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_a_new_install_gets_the_preset_of_its_card() {
        let doc = |text: &str| LmbDoc::parse(text);
        assert!(fresh(&doc("")));
        assert!(!fresh(&doc("[meta]\ngame_dir = 'C:/g'\n")), "an install that already plays");
        assert!(!fresh(&doc("[meta]\nlauncher_preset = 'series_x'\n")), "a preset was chosen");
    }

    #[test]
    fn it_is_asked_once_and_never_of_an_install_already_configured() {
        let mut doc = LmbDoc::default();
        assert!(needed(&doc));
        doc.set("meta", "game_dir", r"C:\Jeux\Titre");
        assert!(!needed(&doc), "an install from before this screen");
        doc.set("launcher", DONE_KEY, "false");
        assert!(needed(&doc), "left half-way");
        doc.set("launcher", DONE_KEY, "true");
        assert!(!needed(&doc));
    }

    #[test]
    fn a_game_folder_or_its_executable_is_accepted_and_an_unrelated_one_is_not() {
        let dir = temp("game");
        assert!(check_game(&dir).is_err(), "an empty folder");
        fs::write(dir.join("title.exe"), b"x").unwrap();
        assert!(check_game(&dir).is_err(), "an executable without the game's files");
        fs::write(dir.join("Bink2Scarlett.dll"), b"x").unwrap();
        let game = check_game(&dir).unwrap();
        assert_eq!(game.setting, dir);
        assert!(game.missing.contains(&"MicrosoftGame.Config"));
        assert_eq!(check_game(&dir.join("title.exe")).unwrap().setting, dir);
        // Two executables: the folder does not say which, the file does.
        fs::write(dir.join("other.exe"), b"x").unwrap();
        assert!(check_game(&dir).is_err());
        assert_eq!(
            check_game(&dir.join("title.exe")).unwrap().setting,
            dir.join("title.exe")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saves_are_imported_from_an_old_data_folder_and_other_folders_are_refused() {
        let old = temp("old");
        let root = temp("root");
        let slot = old.join("data/12AB34CD/saves/0009000000000001");
        fs::create_dir_all(&slot).unwrap();
        fs::write(slot.join("slot0"), b"save").unwrap();
        let photos = old.join("photos");
        fs::create_dir_all(&photos).unwrap();
        fs::write(photos.join("a.jpg"), b"x").unwrap();
        assert!(!looks_like_saves(&photos));
        for good in [old.clone(), old.join("data"), old.join("data/12AB34CD/saves"), slot.clone()] {
            assert!(looks_like_saves(&good), "{}", good.display());
        }
        let r = import(&root, None, &old.join("data")).unwrap();
        assert_eq!(r.copied_files, 1);
        assert_eq!(
            fs::read(root.join("data/12AB34CD/saves/0009000000000001/slot0")).unwrap(),
            b"save"
        );
        assert!(slot.join("slot0").is_file(), "the original stays");
        let _ = fs::remove_dir_all(&old);
        let _ = fs::remove_dir_all(&root);
    }
}
