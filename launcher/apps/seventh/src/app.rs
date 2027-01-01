//! The window: state, background jobs, the frosted backdrop, the sidebar and
//! the top bar. The screens live in `home.rs`, `online.rs`, `settings.rs`,
//! `perf.rs`, `bench.rs`, `logs.rs` and `tools.rs`.
use crate::{assets::Assets, bench, keys, logs, mods, online, pack, perf, play, settings, setup, theme, tools, update};
use anyhow::{Context, Result};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Sense, Stroke};
use egui_phosphor::regular as ph;
use larp_launcher::{
    discover::{self, Hardware},
    launch::{self, OnlineLaunch},
    preset_library, store,
};
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::{presets, toml::LmbDoc};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

pub const SIDEBAR_W: f32 = 250.0;
pub const TOPBAR_H: f32 = 76.0;
const EDGE: f32 = 7.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Online,
    Settings,
    Perf,
    Bench,
    Logs,
    Tools,
    Mods,
    Keys,
}

impl Tab {
    /// The sidebar's groups, each under a small heading and parted from the
    /// next by a line: play, configure, measure, maintain.
    pub const GROUPS: [(&'static str, &'static [Tab]); 4] = [
        ("Jouer", &[Tab::Home, Tab::Online]),
        ("Configurer", &[Tab::Settings, Tab::Keys, Tab::Mods]),
        ("Mesurer", &[Tab::Perf, Tab::Bench]),
        ("Entretenir", &[Tab::Logs, Tab::Tools]),
    ];

    fn entry(self) -> (&'static str, &'static str) {
        Self::ALL
            .iter()
            .find(|(t, _, _)| *t == self)
            .map(|(_, icon, label)| (*icon, *label))
            .unwrap_or((ph::CIRCLE, "?"))
    }

    pub const ALL: [(Tab, &'static str, &'static str); 9] = [
        (Tab::Home, ph::HOUSE, "Accueil"),
        (Tab::Online, ph::GLOBE, "En ligne"),
        (Tab::Settings, ph::SLIDERS_HORIZONTAL, "Réglages"),
        (Tab::Perf, ph::GAUGE, "Performance"),
        (Tab::Bench, ph::CHART_LINE, "Benchmark"),
        (Tab::Logs, ph::FILE_TEXT, "Logs"),
        (Tab::Tools, ph::WRENCH, "Outils"),
        (Tab::Mods, ph::PUZZLE_PIECE, "Mods"),
        (Tab::Keys, ph::KEYBOARD, "Touches"),
    ];
}

/// What `discover::verify` found, without the file handles it also holds.
#[derive(Clone, Debug)]
pub struct Engine {
    pub version: String,
    pub cpu_variant: String,
}

pub struct Status {
    pub text: String,
    pub error: bool,
    at: Instant,
}

pub struct App {
    pub root: PathBuf,
    pub tab: Tab,
    pub cfg: LmbConfig,
    pub doc: LmbDoc,
    pub dirty: bool,
    pub status: Option<Status>,
    pub hw: Option<Hardware>,
    hw_rx: Option<mpsc::Receiver<Hardware>>,
    pub engine: Option<Result<Engine, String>>,
    engine_rx: Option<mpsc::Receiver<Result<Engine, String>>>,
    pub game_exe: Option<PathBuf>,
    pub game_title: String,
    pub presets: Vec<presets::Preset>,
    pub launch: Option<play::Launch>,
    presence: crate::presence::Presence,
    pub outcome: Option<play::Outcome>,
    /// What to change on this PC (`advice.rs`), once the hardware is known.
    pub pc_notes: Option<Vec<crate::advice::Note>>,
    /// The last cache preparation run (`logs/cache-prepare.json`).
    pub prepared: Option<play::Prepared>,
    pub assets: Assets,
    pub search: String,
    pub online: online::View,
    pub settings: settings::View,
    pub perf: perf::View,
    pub bench: bench::View,
    pub logs: logs::View,
    pub tools: tools::View,
    pub mods: mods::View,
    pub keys: keys::View,
    pub update: update::View,
    pub pack: pack::View,
    /// The first-launch configuration, over every screen until it is done.
    pub setup: Option<setup::View>,
}

fn verify(root: &Path) -> Result<Engine, String> {
    discover::verify(root)
        .map(|r| Engine {
            version: r.version,
            cpu_variant: r.cpu_variant,
        })
        .map_err(|e| format!("{e:#}"))
}

/// The title's display name: `title.txt` next to the launcher, else the
/// `DefaultDisplayName` of its `MicrosoftGame.config`, else the executable.
pub fn game_title(root: &Path, exe: Option<&Path>) -> String {
    if let Ok(text) = std::fs::read_to_string(root.join("title.txt"))
        && !text.trim().is_empty()
    {
        return text.trim().chars().take(60).collect();
    }
    let Some(exe) = exe else {
        return "Aucun jeu".into();
    };
    let dir = exe.parent().unwrap_or(exe);
    if let Ok(text) = std::fs::read_to_string(dir.join("MicrosoftGame.config")) {
        for key in ["DefaultDisplayName=\"", "<DisplayName>"] {
            if let Some(at) = text.find(key) {
                let rest = &text[at + key.len()..];
                let end = rest.find(['"', '<']).unwrap_or(rest.len());
                let name = rest[..end].trim();
                if !name.is_empty() && !name.starts_with("ms-resource") {
                    return name.chars().take(60).collect();
                }
            }
        }
    }
    let stem = exe.file_stem().and_then(|s| s.to_str()).unwrap_or("Jeu");
    stem.replace(['_', '-'], " ")
}

impl App {
    pub fn new(root: PathBuf, ctx: &egui::Context) -> Result<Self> {
        let cfg = store::load_lmb(&root).context("lecture de lmb.toml")?;
        let doc = cfg.document();
        let presets = preset_library::discover(&root);
        let assets = Assets::load(ctx, &root);
        let prepared = play::prepared_state(&root);
        let mut app = Self {
            game_exe: None,
            game_title: String::new(),
            root,
            tab: Tab::Home,
            cfg,
            doc,
            dirty: false,
            status: None,
            hw: None,
            hw_rx: None,
            engine: None,
            engine_rx: None,
            presets,
            launch: None,
            presence: crate::presence::Presence::start(),
            outcome: None,
            pc_notes: None,
            prepared,
            assets,
            search: String::new(),
            online: Default::default(),
            mods: Default::default(),
            keys: Default::default(),
            update: Default::default(),
            pack: Default::default(),
            settings: Default::default(),
            perf: Default::default(),
            bench: Default::default(),
            logs: Default::default(),
            tools: Default::default(),
            setup: None,
        };
        app.probe_hardware();
        app.probe_engine();
        app.find_game();
        let new_install = setup::needed(&app.doc);
        if new_install && keys::restore_into_new(&mut app.cfg) {
            app.touched();
            match app.save() {
                Ok(()) => app.say("Tes touches ont été reprises de ta dernière installation", false),
                Err(e) => app.say(format!("Tes touches n'ont pas pu être reprises : {e:#}"), true),
            }
        }
        keys::remember(&app.doc);
        if new_install {
            app.open_setup();
        }
        Ok(app)
    }

    fn probe_hardware(&mut self) {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(discover::hardware());
        });
        self.hw_rx = Some(rx);
    }

    pub fn probe_engine(&mut self) {
        let (tx, rx) = mpsc::channel();
        let root = self.root.clone();
        std::thread::spawn(move || {
            let _ = tx.send(verify(&root));
        });
        self.engine_rx = Some(rx);
        self.engine = None;
    }

    fn find_game(&mut self) {
        self.game_exe = discover::game(
            &self.root,
            &discover::steam_roots(),
            &discover::xbox_roots(),
        );
        self.game_title = game_title(&self.root, self.game_exe.as_deref());
    }

    pub fn game_dir(&self) -> Option<PathBuf> {
        self.game_exe
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
    }

    fn pump(&mut self) {
        if let Some(rx) = &self.hw_rx
            && let Ok(hw) = rx.try_recv()
        {
            self.hw = Some(hw);
            self.hw_rx = None;
        }
        if let Some(rx) = &self.engine_rx
            && let Ok(engine) = rx.try_recv()
        {
            self.engine = Some(engine);
            self.engine_rx = None;
        }
    }

    pub fn say(&mut self, text: impl Into<String>, error: bool) {
        self.status = Some(Status {
            text: text.into(),
            error,
            at: Instant::now(),
        });
    }

    pub fn touched(&mut self) {
        self.doc = self.cfg.document();
        self.dirty = true;
    }

    pub fn reload(&mut self, after_game: bool) {
        let loaded = if after_game {
            store::reload_after_game(&self.root).or_else(|_| store::load_lmb(&self.root))
        } else {
            store::load_lmb(&self.root)
        };
        match loaded {
            Ok(cfg) => {
                self.cfg = cfg;
                self.doc = self.cfg.document();
                self.dirty = false;
                keys::remember(&self.doc);
                self.find_game();
            }
            Err(e) => self.say(format!("Relecture de lmb.toml impossible: {e:#}"), true),
        }
    }

    pub fn save(&mut self) -> Result<()> {
        store::save_lmb(&self.root, &self.cfg, "")?;
        self.reload(false);
        self.tools.reload_snapshots(&self.root);
        Ok(())
    }

    pub fn save_and_tell(&mut self) {
        match self.save() {
            Ok(()) => self.say("Réglages enregistrés", false),
            Err(e) => self.say(format!("Enregistrement impossible: {e:#}"), true),
        }
    }

    pub fn pick_game_dir(&mut self) {
        let start = self.game_dir().unwrap_or_else(|| self.root.clone());
        if let Some(dir) = rfd::FileDialog::new().set_directory(start).pick_folder() {
            let text = dir.display().to_string();
            self.cfg
                .edit_document(|doc| doc.set("meta", "game_dir", text.as_str()));
            self.touched();
            match self.save() {
                Ok(()) if self.game_exe.is_none() => {
                    self.say("Aucun exécutable de jeu reconnu dans ce dossier", true);
                }
                Ok(()) => self.say("Dossier du jeu enregistré", false),
                Err(e) => self.say(format!("{e:#}"), true),
            }
        }
    }

    pub fn ready_to_play(&self) -> bool {
        self.launch.is_none()
            && self.hw.is_some()
            && self.game_exe.is_some()
            && matches!(self.engine, Some(Ok(_)))
    }

    pub fn start_game(&mut self, ctx: &egui::Context) {
        let Some(hw) = self.hw.clone() else {
            self.say("Le matériel n'est pas encore détecté", true);
            return;
        };
        if self.dirty
            && let Err(e) = self.save()
        {
            self.say(format!("Enregistrement impossible: {e:#}"), true);
            return;
        }
        self.spawn_game(ctx, &hw, None, false, false);
    }

    /// A benchmark launch (`docs/benchmark.md`, section 6): the story mode
    /// with `LARP_BENCH_START=1`, so the engine flies its built-in route once
    /// the player is in the world and writes the run under `benchmarks\`.
    pub fn start_bench(&mut self, ctx: &egui::Context) {
        let Some(hw) = self.hw.clone() else {
            self.say("Le matériel n'est pas encore détecté", true);
            return;
        };
        if self.dirty
            && let Err(e) = self.save()
        {
            self.say(format!("Enregistrement impossible: {e:#}"), true);
            return;
        }
        self.spawn_game(ctx, &hw, None, false, true);
    }

    /// A cache preparation run: the engine, with the current settings, makes
    /// every pipeline earlier runs listed and leaves before the title takes
    /// input, so the next launch has nothing left to translate or compile.
    pub fn start_prepare(&mut self, ctx: &egui::Context) {
        let Some(hw) = self.hw.clone() else {
            self.say("Le matériel n'est pas encore détecté", true);
            return;
        };
        if self.dirty
            && let Err(e) = self.save()
        {
            self.say(format!("Enregistrement impossible: {e:#}"), true);
            return;
        }
        self.spawn_game(ctx, &hw, None, true, false);
    }

    /// The online launch (`docs/online.md`, "Launcher"): the server's
    /// ticket goes to the play child as `--online`,
    /// which seeds `data-online` and adds the `LARP_ONLINE_*` variables.
    pub fn start_online(&mut self, ctx: &egui::Context, ticket: String) {
        if self.pack.state(&self.root) != pack::State::On {
            return;
        }
        let s = online::Settings::read(&self.doc);
        if !s.logged_in() {
            self.say("Connecte-toi au serveur d'abord", true);
            return;
        }
        let Some(hw) = self.hw.clone() else {
            self.say("Le matériel n'est pas encore détecté", true);
            return;
        };
        if self.dirty
            && let Err(e) = self.save()
        {
            self.say(format!("Enregistrement impossible: {e:#}"), true);
            return;
        }
        // Always the empty world: a new game, its prologue and every other game script ended
        // by the client, no story and no saves, as VI:MP's freeroam (the story-save world the
        // library also offers is not exposed).
        let fresh = true;
        let online = OnlineLaunch {
            server: s.server,
            token_hex: ticket,
            data_dir: launch::online_data_dir(&self.root),
            fresh,
            character: self.online.shown().map_or(0, |c| c.id),
        };
        self.spawn_game(ctx, &hw, Some(&online), false, false);
    }

    /// The new version's window: nothing is downloaded before the player says so.
    fn update_window(&mut self, ctx: &egui::Context) {
        match self.update.window(ctx) {
            update::Event::None => {}
            update::Event::Install => {
                if self.dirty
                    && let Err(e) = self.save()
                {
                    self.say(format!("Enregistrement impossible: {e:#}"), true);
                    return;
                }
                self.update.install(&self.root);
            }
            update::Event::Skip(version) => {
                self.cfg.updates.skipped_version = version;
                self.touched();
                self.save_and_tell();
            }
            update::Event::Installed(relaunch) => match relaunch.map(|exe| larp_launcher::updater::relaunch_launcher(&exe)) {
                Some(Ok(())) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Some(Err(e)) => self.say(format!("Mise à jour installée. Rouvre le launcher : {e:#}"), true),
                None => self.say("Mise à jour installée. Ferme et rouvre 7th-launcher.exe", false),
            },
        }
    }

    fn spawn_game(
        &mut self,
        ctx: &egui::Context,
        hw: &Hardware,
        online: Option<&OnlineLaunch>,
        preload: bool,
        bench: bool,
    ) {
        match play::start(&self.root, hw, online, preload, bench) {
            Ok(launch) => {
                self.launch = Some(launch);
                self.outcome = None;
                self.logs.refresh(&self.root, true);
                ctx.request_repaint();
            }
            Err(e) => self.say(format!("{e:#}"), true),
        }
    }

    fn poll_game(&mut self, ctx: &egui::Context) {
        let Some(launch) = &mut self.launch else {
            return;
        };
        match launch.poll(&self.root) {
            Ok(play::Poll::Running) => {
                ctx.request_repaint_after(Duration::from_millis(125));
            }
            Ok(play::Poll::WindowReady) => {
                // A preparation run shows the engine's counter in its own window and
                // leaves on its own: the launcher stays where it is.
                if !launch.preload {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                ctx.request_repaint_after(Duration::from_millis(500));
            }
            Ok(play::Poll::Exited(code)) => {
                let launch = self.launch.take().unwrap();
                let vendor = self.hw.as_ref().map_or("unknown", Hardware::vendor_name);
                let outcome = play::outcome(
                    &self.root,
                    code,
                    launch.started_unix,
                    launch.canceled,
                    vendor,
                );
                self.outcome = Some(if launch.preload && outcome == play::Outcome::Clean {
                    match play::record_prepared(&self.root, launch.started_unix, launch.listed) {
                        Ok(p) => {
                            let seconds = p.seconds;
                            self.prepared = Some(p);
                            play::Outcome::Prepared {
                                listed: launch.listed,
                                seconds,
                            }
                        }
                        Err(e) => play::Outcome::Failed(format!(
                            "cache préparé, mais son état n'a pas pu être noté : {e:#}"
                        )),
                    }
                } else {
                    outcome
                });
                if !launch.preload {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.reload(true);
                self.logs.refresh(&self.root, true);
                self.tools.reload_snapshots(&self.root);
            }
            Err(e) => {
                self.launch = None;
                self.say(format!("Suivi du jeu perdu: {e:#}"), true);
            }
        }
    }

    /// The frosted picture behind everything: a night photo, blurred,
    /// stretched over the whole window, under a dark veil.
    fn backdrop(&self, ui: &egui::Ui, rect: egui::Rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(14), theme::BG);
        if let Some(tex) = self.assets.backdrop.as_ref() {
            crate::assets::cover(ui, tex, rect, 14, Color32::WHITE);
        }
        painter.rect_filled(rect, CornerRadius::same(14), Color32::from_black_alpha(96));
    }

    /// Window chrome for the undecorated viewport: drag from the bars,
    /// resize from the edges.
    fn chrome(&self, ui: &egui::Ui, rect: egui::Rect) {
        let ctx = ui.ctx();
        let Some(pos) = ctx.pointer_latest_pos() else {
            return;
        };
        if ctx.egui_is_using_pointer() {
            return;
        }
        use egui::{CursorIcon, ResizeDirection as D};
        let w = pos.x - rect.left() < EDGE;
        let e = rect.right() - pos.x < EDGE;
        let n = pos.y - rect.top() < EDGE;
        let s = rect.bottom() - pos.y < EDGE;
        let dir = match (n, s, w, e) {
            (true, _, true, _) => Some((D::NorthWest, CursorIcon::ResizeNwSe)),
            (true, _, _, true) => Some((D::NorthEast, CursorIcon::ResizeNeSw)),
            (_, true, true, _) => Some((D::SouthWest, CursorIcon::ResizeNeSw)),
            (_, true, _, true) => Some((D::SouthEast, CursorIcon::ResizeNwSe)),
            (true, _, _, _) => Some((D::North, CursorIcon::ResizeVertical)),
            (_, true, _, _) => Some((D::South, CursorIcon::ResizeVertical)),
            (_, _, true, _) => Some((D::West, CursorIcon::ResizeHorizontal)),
            (_, _, _, true) => Some((D::East, CursorIcon::ResizeHorizontal)),
            _ => None,
        };
        if let Some((dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
            }
        }
    }

    fn drag_zone(ui: &egui::Ui, rect: egui::Rect, id: &str) {
        let response = ui.interact(rect, ui.scope_id().with(id), Sense::click_and_drag());
        if response.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if response.double_clicked() {
            let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        Self::drag_zone(ui, rect, "sidebar-drag");
        let p = ui.painter();
        p.rect_filled(
            rect,
            CornerRadius {
                nw: 14,
                sw: 14,
                ne: 0,
                se: 0,
            },
            theme::PANEL,
        );
        let x = rect.left() + 28.0;
        match &self.assets.logo {
            Some(logo) => {
                // The logo alone stands where the word stood: 60 px high,
                // its left edge on the rows' left edge.
                let at = egui::Rect::from_min_size(egui::pos2(x - 4.0, rect.top() + 16.0), egui::vec2(60.0, 60.0));
                logo.image().paint_at(ui, at);
            }
            None => {
                p.text(
                    egui::pos2(x, rect.top() + 46.0),
                    Align2::LEFT_CENTER,
                    "7th",
                    FontId::new(30.0, theme::bold()),
                    Color32::WHITE,
                );
            }
        }
        let line = |p: &egui::Painter, y: f32| {
            p.line_segment(
                [
                    egui::pos2(rect.left() + 28.0, y),
                    egui::pos2(rect.right() - 28.0, y),
                ],
                Stroke::new(1.0, Color32::from_white_alpha(28)),
            );
        };
        line(p, rect.top() + 96.0);
        let mut y = rect.top() + 108.0;
        let mut clicked = None;
        for (g, (heading, tabs)) in Tab::GROUPS.iter().enumerate() {
            if g > 0 {
                // A line parts the groups, inset like the header's.
                y += 6.0;
                line(ui.painter(), y);
                y += 8.0;
            }
            ui.painter().text(
                egui::pos2(x, y + 10.0),
                Align2::LEFT_CENTER,
                heading.to_uppercase(),
                FontId::new(11.0, theme::semibold()),
                Color32::from_white_alpha(90),
            );
            y += 24.0;
        for &tab in tabs.iter() {
            let (icon, label) = tab.entry();
            let row = egui::Rect::from_min_size(
                egui::pos2(rect.left(), y),
                egui::vec2(rect.width(), 38.0),
            );
            let response = ui.interact(row, ui.scope_id().with(("nav", label)), Sense::click());
            let selected = self.tab == tab;
            let color = if selected || response.hovered() {
                Color32::WHITE
            } else {
                theme::MUTED
            };
            if response.hovered() && !selected {
                ui.painter().rect_filled(
                    row.shrink2(egui::vec2(14.0, 2.0)),
                    CornerRadius::same(10),
                    Color32::from_white_alpha(10),
                );
            }
            if selected {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(rect.left(), y + 7.0),
                        egui::vec2(4.0, 28.0),
                    ),
                    CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: 4,
                        se: 4,
                    },
                    theme::ACCENT,
                );
            }
            ui.painter().text(
                egui::pos2(x + 12.0, row.center().y),
                Align2::CENTER_CENTER,
                icon,
                FontId::new(22.0, egui::FontFamily::Proportional),
                if selected { theme::ACCENT } else { color },
            );
            ui.painter().text(
                egui::pos2(x + 42.0, row.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::new(
                    17.0,
                    if selected {
                        theme::semibold()
                    } else {
                        egui::FontFamily::Proportional
                    },
                ),
                color,
            );
            if response.clicked() {
                clicked = Some(tab);
            }
            y += 40.0;
        }
        }
        if let Some(tab) = clicked {
            self.keys.leave();
            self.tab = tab;
        }
        let _ = y;
        // Bottom: the engine line and a status dot.
        let (dot, text) = match &self.engine {
            None => (theme::WARN, "Vérification du moteur…".to_string()),
            // The product line: "7th 0.9.5"; it becomes "7th 1.0" when
            // that build ships, by hand.
            Some(Ok(e)) => (theme::OK, format!("7th {}", crate::update::shown(&e.version))),
            Some(Err(_)) => (theme::BAD, "Moteur non vérifié".to_string()),
        };
        let by = rect.bottom() - 36.0;
        ui.painter()
            .circle_filled(egui::pos2(x + 12.0, by), 5.0, dot);
        ui.painter().text(
            egui::pos2(x + 42.0, by),
            Align2::LEFT_CENTER,
            text,
            FontId::new(13.5, egui::FontFamily::Proportional),
            theme::MUTED,
        );
    }

    pub fn icon_button(ui: &mut egui::Ui, icon: &str, tip: &str) -> bool {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::click());
        let hovered = response.hovered();
        if hovered {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(20), Color32::from_white_alpha(18));
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::new(22.0, egui::FontFamily::Proportional),
            if hovered { Color32::WHITE } else { theme::TEXT },
        );
        response.on_hover_text(tip).clicked()
    }

    fn topbar(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        Self::drag_zone(ui, rect, "topbar-drag");
        let inner = rect.shrink2(egui::vec2(28.0, 0.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                // The window controls sit at the right.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Self::icon_button(ui, ph::X, "Fermer") {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if Self::icon_button(ui, ph::MINUS, "Réduire") {
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    ui.add_space(6.0);
                    if Self::icon_button(
                        ui,
                        ph::ARROWS_CLOCKWISE,
                        "Relire lmb.toml et revérifier le moteur",
                    ) {
                        self.reload(false);
                        self.probe_engine();
                        self.say("Relu", false);
                    }
                    if self.dirty {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!(
                                        "{}  Enregistrer",
                                        ph::FLOPPY_DISK
                                    ))
                                    .family(theme::semibold())
                                    .color(Color32::WHITE),
                                )
                                .fill(theme::ACCENT)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(10)),
                            )
                            .clicked()
                        {
                            self.save_and_tell();
                        }
                        if ui
                            .add(egui::Button::new("Annuler").corner_radius(CornerRadius::same(10)))
                            .clicked()
                        {
                            self.reload(false);
                            self.say("Modifications annulées", false);
                        }
                    }
                    if let Some(s) = &self.status {
                        let color = if s.error { theme::BAD } else { theme::OK };
                        let icon = if s.error { ph::WARNING } else { ph::CHECK };
                        ui.label(egui::RichText::new(format!("{icon} {}", s.text)).color(color));
                    }
                    // The search field takes what is left, centred like the store's.
                    let left = ui.available_width();
                    let width = (left - 40.0).clamp(240.0, 640.0);
                    ui.add_space((left - width).max(0.0) / 2.0);
                    let field = egui::Frame::new()
                        .fill(Color32::from_white_alpha(22))
                        .corner_radius(CornerRadius::same(22))
                        .inner_margin(egui::Margin::symmetric(16, 8));
                    let mut jump = false;
                    field.show(ui, |ui| {
                        ui.set_width(width - 32.0);
                        ui.horizontal(|ui| {
                            ui.label(theme::icon(ph::MAGNIFYING_GLASS, 20.0, theme::MUTED));
                            let edit = egui::TextEdit::singleline(&mut self.search)
                                .hint_text(
                                    egui::RichText::new("Rechercher un réglage…")
                                        .color(theme::MUTED),
                                )
                                .frame(egui::Frame::NONE)
                                .desired_width(f32::INFINITY)
                                .font(FontId::new(16.0, egui::FontFamily::Proportional));
                            let r = ui.add(edit);
                            if r.changed() && !self.search.trim().is_empty() {
                                jump = true;
                            }
                            if !self.search.is_empty()
                                && ui
                                    .add(
                                        egui::Button::new(theme::icon(ph::X, 16.0, theme::MUTED))
                                            .frame(false),
                                    )
                                    .clicked()
                            {
                                self.search.clear();
                                self.settings.filter.clear();
                            }
                        });
                    });
                    if jump {
                        self.settings.filter = self.search.clone();
                        self.tab = Tab::Settings;
                    }
                });
            },
        );
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        self.keys.filter_input(input);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        self.pump();
        self.poll_game(ctx);
        self.presence.set(&self.doc, self.launch.as_ref().map(|l| l.preload));
        #[cfg(debug_assertions)]
        crate::shot::step(self, ctx);
        if self.hw_rx.is_some() || self.engine_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if let Some(s) = &self.status
            && s.at.elapsed() > Duration::from_secs(6)
        {
            self.status = None;
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        // The benchmarks folder is watched whatever the tab: a run that
        // appears while the game runs shows up by itself. The repaint keeps
        // `tick` running at its poll interval while the window is in the
        // background, without any input.
        self.bench.tick(&self.root, &self.doc);
        ctx.request_repaint_after(self.bench.wakeup());

        let full = ui.max_rect();
        self.backdrop(ui, full);
        let side = egui::Rect::from_min_size(full.min, egui::vec2(SIDEBAR_W, full.height()));
        let top = egui::Rect::from_min_size(
            egui::pos2(full.left() + SIDEBAR_W, full.top()),
            egui::vec2(full.width() - SIDEBAR_W, TOPBAR_H),
        );
        let content = egui::Rect::from_min_max(
            egui::pos2(full.left() + SIDEBAR_W + 28.0, full.top() + TOPBAR_H),
            egui::pos2(full.right() - 28.0, full.bottom() - 24.0),
        );
        self.update.tick(ctx, &self.root, &self.cfg.updates);
        if let pack::Event::Changed(said) = self.pack.tick(ctx, &self.root, self.launch.is_none()) {
            self.probe_engine();
            self.say(said, false);
        }
        if self.launch.is_none() {
            self.update_window(ctx);
        }
        if self.setup.is_some() {
            // Nothing behind the configuration takes a click until it is done.
            Self::drag_zone(ui, egui::Rect::from_min_size(full.min, egui::vec2(full.width(), TOPBAR_H)), "setup-drag");
            self.setup_screen(ui, full, ctx);
            self.chrome(ui, full);
            return;
        }
        self.sidebar(ui, side);
        self.topbar(ui, top);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(content)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let ui = &mut child;
        if self.tab != Tab::Online {
            self.online.form.leave(ctx);
        }
        match self.tab {
            Tab::Home => self.home_tab(ui, ctx),
            Tab::Online => online::online_panel(self, ui, ctx),
            Tab::Settings => {
                let doc = self.doc.clone();
                if self.settings.ui(ui, &self.root, &mut self.cfg, &doc) {
                    self.touched();
                }
            }
            Tab::Perf => {
                if self.perf.ui(ui, &mut self.cfg) {
                    self.touched();
                }
            }
            Tab::Bench => {
                let ready = self.ready_to_play();
                let running = self.launch.is_some();
                match self
                    .bench
                    .ui(ui, &self.root, &mut self.cfg, &self.doc, ready, running)
                {
                    bench::Event::None => {}
                    bench::Event::Start => self.start_bench(ctx),
                    bench::Event::Touched => self.touched(),
                }
            }
            Tab::Logs => {
                self.logs.ui(ui, &self.root);
            }
            Tab::Mods => {
                if let mods::Event::Touched = self.mods.ui(ui, &self.root, &mut self.cfg) {
                    self.touched();
                }
            }
            Tab::Keys => {
                let playing = self.launch.is_some();
                if let keys::Event::Save(said) = self.keys.ui(ui, &mut self.cfg, playing) {
                    self.touched();
                    match self.save() {
                        Ok(()) => self.say(said, false),
                        Err(e) => self.say(format!("Touches non enregistrées : {e:#}"), true),
                    }
                }
            }
            Tab::Tools => {
                let game = self.game_dir();
                match self.tools.ui(ui, &self.root, game.as_deref(), &mut self.update) {
                    tools::Event::None => {}
                    tools::Event::Restored => {
                        self.reload(false);
                        self.say("Réglages restaurés", false);
                    }
                    tools::Event::Setup => self.open_setup(),
                    tools::Event::Error(e) => self.say(e, true),
                }
            }
        }
        self.chrome(ui, full);
    }
}

pub fn run(root: PathBuf) -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(crate::single::WINDOW_TITLE)
            .with_decorations(false)
            .with_transparent(true)
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([980.0, 640.0])
            .with_icon(std::sync::Arc::new(theme::window_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "7th",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let app = App::new(root, &cc.egui_ctx)?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("fenêtre: {e}"))
}
