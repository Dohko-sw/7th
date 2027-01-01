//! The Outils screen: folders, `zip-logs`, settings snapshots.
use crate::theme;
use egui_phosphor::regular as ph;
use anyhow::{Context, Result};
use eframe::egui;
use larp_launcher::store::{self, SnapshotInfo};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
};

pub struct View {
    snapshots: Vec<SnapshotInfo>,
    snapshots_loaded: bool,
    zip_rx: Option<mpsc::Receiver<Result<String>>>,
    pub zip_result: Option<Result<String>>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            snapshots: vec![],
            snapshots_loaded: false,
            zip_rx: None,
            zip_result: None,
        }
    }
}

pub fn open(path: &Path) -> Result<()> {
    Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .with_context(|| format!("Impossible d'ouvrir {}", path.display()))?;
    Ok(())
}

/// `bin\7th.exe zip-logs`, run from the install root like the engine expects,
/// its output captured for the screen.
fn zip_logs(root: PathBuf) -> Result<String> {
    let out = Command::new(root.join("bin/7th.exe"))
        .arg("zip-logs")
        .current_dir(&root)
        .output()
        .context("bin\\7th.exe zip-logs")?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    anyhow::ensure!(out.status.success(), "zip-logs a échoué: {}", text.trim());
    Ok(text.trim().to_string())
}

pub enum Event {
    None,
    Restored,
    /// Show the first-launch configuration again.
    Setup,
    Error(String),
}

impl View {
    pub fn reload_snapshots(&mut self, root: &Path) {
        self.snapshots = store::list_snapshots(root).unwrap_or_default();
        self.snapshots_loaded = true;
    }

    pub fn has_snapshots(&mut self, root: &Path) -> bool {
        if !self.snapshots_loaded {
            self.reload_snapshots(root);
        }
        !self.snapshots.is_empty()
    }

    pub fn start_zip(&mut self, root: &Path) {
        if self.zip_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let root = root.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(zip_logs(root));
        });
        self.zip_rx = Some(rx);
        self.zip_result = None;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, root: &Path, game_dir: Option<&Path>, update: &mut crate::update::View) -> Event {
        let mut event = Event::None;
        if !self.snapshots_loaded {
            self.reload_snapshots(root);
        }
        if let Some(rx) = &self.zip_rx
            && let Ok(result) = rx.try_recv()
        {
            self.zip_result = Some(result);
            self.zip_rx = None;
        }
        theme::header(ui, ph::WRENCH, "Outils", "Dossiers, rapport de logs et historique des réglages.");
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            update.card(ui, root);
            ui.add_space(12.0);
            theme::card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ph::FOLDER_OPEN, 22.0, theme::ACCENT));
                    theme::section(ui, "Dossiers");
                });
                ui.horizontal_wrapped(|ui| {
                    let mut target: Option<PathBuf> = None;
                    if ui.button("Installation").clicked() {
                        target = Some(root.to_path_buf());
                    }
                    if ui.button("Logs").clicked() {
                        target = Some(root.join("logs"));
                    }
                    if ui.button("lmb.toml").clicked() {
                        target = Some(root.join("lmb.toml"));
                    }
                    if ui.button("Sauvegardes et caches (data)").clicked() {
                        target = Some(root.join("data"));
                    }
                    if let Some(game) = game_dir
                        && ui.button("Dossier du jeu").clicked()
                    {
                        target = Some(game.to_path_buf());
                    }
                    if let Some(p) = target
                        && let Err(e) = open(&p)
                    {
                        event = Event::Error(format!("{e:#}"));
                    }
                });
            });
            ui.add_space(8.0);
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ph::MAGIC_WAND, 22.0, theme::ACCENT));
                    theme::section(ui, "Configuration de départ");
                });
                theme::muted(ui, "Changer le dossier du jeu, importer des sauvegardes ou préparer les shaders.");
                if ui.button("Refaire la configuration").clicked() {
                    event = Event::Setup;
                }
            });
            ui.add_space(8.0);
            theme::card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ph::ARCHIVE, 22.0, theme::ACCENT));
                    theme::section(ui, "Rapport de logs");
                });
                theme::muted(ui, "Regroupe les derniers logs et les réglages dans un zip (nom d'utilisateur Windows retiré), via bin\\7th.exe zip-logs.");
                ui.horizontal(|ui| {
                    let busy = self.zip_rx.is_some();
                    if ui.add_enabled(!busy, egui::Button::new("Créer le zip")).clicked() {
                        self.start_zip(root);
                    }
                    if busy {
                        ui.spinner();
                    }
                });
                match &self.zip_result {
                    Some(Ok(text)) => {
                        ui.label(egui::RichText::new(text).monospace().size(12.0).color(theme::OK));
                    }
                    Some(Err(e)) => {
                        ui.colored_label(theme::BAD, format!("{e:#}"));
                    }
                    None => {}
                }
            });
            ui.add_space(8.0);
            theme::card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::icon(ph::CLOCK_COUNTER_CLOCKWISE, 22.0, theme::ACCENT));
                    theme::section(ui, "Historique des réglages");
                    if ui.small_button("Recharger").clicked() {
                        self.reload_snapshots(root);
                    }
                });
                theme::muted(ui, "Chaque enregistrement de lmb.toml laisse un instantané. Restaurer en remet le contenu, et laisse lui-même un instantané.");
                if self.snapshots.is_empty() {
                    theme::muted(ui, "Aucun instantané.");
                }
                let mut restore = None;
                egui::Grid::new("snapshots").num_columns(3).striped(true).show(ui, |ui| {
                    for s in self.snapshots.iter().take(40) {
                        ui.label(&s.display_time);
                        ui.label(&s.summary);
                        if ui.small_button("Restaurer").clicked() {
                            restore = Some(s.id.clone());
                        }
                        ui.end_row();
                    }
                });
                if let Some(id) = restore {
                    match store::restore(root, &id, false) {
                        Ok(new) => {
                            self.reload_snapshots(root);
                            let _ = new;
                            event = Event::Restored;
                        }
                        Err(e) => event = Event::Error(format!("{e:#}")),
                    }
                }
            });
        });
        event
    }
}
