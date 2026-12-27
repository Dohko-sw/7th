//! The Mods screen: what is installed in the engine's plugin folders, on/off
//! per entry, add a file, open the folder, and the "lancement propre" switch
//! (`[mods] clean_launch`, which sets `LARP_NO_MODS=1`).
use crate::theme;
use anyhow::{Context, Result};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use egui_phosphor::regular as ph;
use larp_launcher::{
    mods::{self, ModEntry, ModInventory, ViseReleaseInfo, ViseStatus, inventory, vise},
    updater::WinHttpClient,
};
use larp_settings::lmb_config::LmbConfig;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};

/// What the VISE card knows of the GitHub release, fetched in the background.
pub enum Latest {
    Checking,
    Found(ViseReleaseInfo),
    Failed(String),
}

#[derive(Default)]
pub struct View {
    inv: Option<ModInventory>,
    confirm_remove: Option<String>,
    error: Option<String>,
    notice: Option<String>,
    latest: Option<Latest>,
    latest_rx: Option<mpsc::Receiver<Result<ViseReleaseInfo>>>,
    install_rx: Option<mpsc::Receiver<Result<String>>>,
    install_progress: Option<Arc<AtomicUsize>>,
}

fn vise_label(status: &ViseStatus) -> (String, Color32) {
    match status {
        ViseStatus::NotInstalled => ("Non installé".to_string(), theme::MUTED),
        ViseStatus::Active { version } => (format!("Actif · v{version}"), theme::OK),
        ViseStatus::Paused { version } => (format!("Désactivé · v{version}"), theme::WARN),
        ViseStatus::ForeignProxy => (
            "Un autre xinput1_4.dll occupe bin\\ (pas VISE)".to_string(),
            theme::BAD,
        ),
    }
}

/// Is the GitHub release newer than what is installed? (Plain semver compare; unknown = false.)
fn newer(latest: &str, installed: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u64>> {
        v.trim_start_matches('v')
            .split(['-', '+'])
            .next()?
            .split('.')
            .map(|p| p.parse().ok())
            .collect()
    };
    match (parse(latest), parse(installed)) {
        (Some(l), Some(i)) => l > i,
        _ => false,
    }
}

pub enum Event {
    None,
    /// `clean_launch` changed: the config is dirty.
    Touched,
}

fn size_label(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        format!("{:.1} Mio", bytes as f64 / (1u64 << 20) as f64)
    } else {
        format!("{} Kio", (bytes + 1023) / 1024)
    }
}

/// Copy a picked `.dll`/`.asi` into `<root>\mods`, never over an existing file.
fn add_file(root: &Path, from: &Path) -> Result<String> {
    let name = from
        .file_name()
        .and_then(|n| n.to_str())
        .context("nom de fichier illisible")?;
    let ext = from
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    anyhow::ensure!(
        matches!(ext.as_str(), "dll" | "asi"),
        "Seuls les fichiers .dll et .asi sont acceptés"
    );
    let dir = mods::ensure_mods_dirs(root)?;
    let dest = dir.join(name);
    anyhow::ensure!(!dest.exists(), "{name} est déjà dans le dossier mods");
    fs::copy(from, &dest).with_context(|| format!("copie de {name}"))?;
    Ok(name.to_string())
}

impl View {
    fn scan(&mut self, root: &Path, cfg: &LmbConfig) {
        self.inv = Some(inventory::scan(root, cfg, None));
    }

    fn check_latest(&mut self, cfg: &LmbConfig) {
        let url = cfg.mods.vise_release_url.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(vise::check_latest_vise(&url, &WinHttpClient));
        });
        self.latest_rx = Some(rx);
        self.latest = Some(Latest::Checking);
    }

    fn install(&mut self, root: &Path, cfg: &LmbConfig) {
        let root: PathBuf = root.to_path_buf();
        let cfg = cfg.clone();
        let progress = Arc::new(AtomicUsize::new(0));
        let p2 = progress.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let r = vise::install_vise_online(&root, &cfg, &WinHttpClient, Some(&p2)).map(|r| {
                format!(
                    "VISE v{} installé ({} fichiers)",
                    r.version, r.files_installed
                )
            });
            let _ = tx.send(r);
        });
        self.install_rx = Some(rx);
        self.install_progress = Some(progress);
        self.error = None;
        self.notice = None;
    }

    fn pump(&mut self, ctx: &egui::Context, rescan: &mut bool) {
        if let Some(rx) = &self.latest_rx {
            match rx.try_recv() {
                Ok(Ok(info)) => {
                    self.latest = Some(Latest::Found(info));
                    self.latest_rx = None;
                }
                Ok(Err(e)) => {
                    self.latest = Some(Latest::Failed(format!("{e:#}")));
                    self.latest_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.latest_rx = None,
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200))
                }
            }
        }
        if let Some(rx) = &self.install_rx {
            match rx.try_recv() {
                Ok(Ok(msg)) => {
                    self.notice = Some(msg);
                    self.install_rx = None;
                    self.install_progress = None;
                    *rescan = true;
                }
                Ok(Err(e)) => {
                    self.error = Some(format!("{e:#}"));
                    self.install_rx = None;
                    self.install_progress = None;
                    *rescan = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.install_rx = None;
                    self.install_progress = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100))
                }
            }
        }
    }

    fn vise_card(&mut self, ui: &mut egui::Ui, root: &Path, cfg: &LmbConfig, rescan: &mut bool) {
        if self.latest.is_none() {
            self.check_latest(cfg);
        }
        let status = self
            .inv
            .as_ref()
            .map(|i| i.vise.clone())
            .unwrap_or_default();
        let installed = match &status {
            ViseStatus::Active { version } | ViseStatus::Paused { version } => {
                Some(version.clone())
            }
            _ => None,
        };
        let installing = self.install_rx.is_some();
        theme::card().show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::section(ui, "VISE");
                let (text, color) = vise_label(&status);
                ui.label(RichText::new(text).color(color));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(!installing, egui::Button::new(format!("{}  Vérifier", ph::ARROWS_CLOCKWISE))).clicked() {
                        self.check_latest(cfg);
                    }
                    if ui.button(format!("{}  Releases GitHub", ph::ARROW_SQUARE_OUT)).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(vise::DEFAULT_VISE_RELEASES_HTML));
                    }
                });
            });
            theme::muted(ui, "VISE héberge les mods du jeu (ViceHook, menu, scripts Luau, textures). Il est installé dans bin\\ depuis les releases officielles de letilav0/VISE, somme SHA-256 vérifiée.");
            ui.add_space(8.0);
            let latest_line = match &self.latest {
                Some(Latest::Checking) | None => ("Recherche de la dernière version…".to_string(), theme::MUTED),
                Some(Latest::Failed(e)) => (format!("GitHub injoignable : {e}"), theme::BAD),
                Some(Latest::Found(i)) => (format!("Dernière release : v{} · {}", i.version, i.asset_name), theme::MUTED),
            };
            ui.label(RichText::new(latest_line.0).color(latest_line.1).size(13.5));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let latest = match &self.latest {
                    Some(Latest::Found(i)) => Some(i.version.clone()),
                    _ => None,
                };
                let action = match (&installed, &latest) {
                    (None, Some(v)) => Some(format!("{}  Installer VISE v{v}", ph::DOWNLOAD_SIMPLE)),
                    (Some(cur), Some(v)) if newer(v, cur) => Some(format!("{}  Mettre à jour vers v{v}", ph::DOWNLOAD_SIMPLE)),
                    (Some(_), Some(_)) => None,
                    _ => None,
                };
                if let Some(label) = action {
                    let button = egui::Button::new(RichText::new(label).color(Color32::WHITE).family(theme::semibold()))
                        .fill(theme::ACCENT)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(10))
                        .min_size(egui::vec2(0.0, 36.0));
                    if ui.add_enabled(!installing, button).clicked() {
                        self.install(root, cfg);
                    }
                } else if installed.is_some() && latest.is_some() {
                    ui.label(RichText::new(format!("{}  À jour", ph::CHECK)).color(theme::OK));
                }
                if let Some(p) = &self.install_progress {
                    let v = p.load(Ordering::Relaxed) as f32 / 100.0;
                    ui.add(egui::ProgressBar::new(v).desired_width(220.0).text("téléchargement et installation…"));
                }
                if installed.is_some() {
                    let mut on = matches!(status, ViseStatus::Active { .. });
                    if ui.add_enabled(!installing, egui::Checkbox::new(&mut on, RichText::new("Activer VISE au lancement").family(theme::semibold()))).changed() {
                        match vise::toggle_vise_master(root, on) {
                            Ok(now_on) => {
                                self.notice = Some(if now_on { "VISE activé".into() } else { "VISE désactivé (bin\\xinput1_4.dll mis en pause)".into() });
                                self.error = None;
                            }
                            Err(e) => self.error = Some(format!("{e:#}")),
                        }
                        *rescan = true;
                    }
                    if let Some(prev) = vise::rollback_available(root)
                        && ui.add_enabled(!installing, egui::Button::new(format!("{}  Revenir à v{prev}", ph::CLOCK_COUNTER_CLOCKWISE))).clicked()
                    {
                        match vise::rollback_vise(root, cfg) {
                            Ok(v) => self.notice = Some(format!("VISE v{v} restauré")),
                            Err(e) => self.error = Some(format!("{e:#}")),
                        }
                        *rescan = true;
                    }
                }
            });
            if cfg.mods.clean_launch && matches!(status, ViseStatus::Active { .. }) {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("{}  Le lancement propre est coché : VISE ne sera pas chargé.", ph::WARNING)).color(theme::WARN).size(13.0));
            }
        });
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, root: &Path, cfg: &mut LmbConfig) -> Event {
        if self.inv.is_none() {
            self.scan(root, cfg);
        }
        let mut event = Event::None;
        let mut pumped = false;
        self.pump(ui.ctx(), &mut pumped);
        theme::header(
            ui,
            ph::PUZZLE_PIECE,
            "Mods",
            "VISE et les plugins chargés par le moteur au lancement.",
        );

        let mut rescan = false;
        // The page grows with the plugin list: it scrolls like the other tabs.
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        theme::card().show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut clean = cfg.mods.clean_launch;
                if ui.checkbox(&mut clean, RichText::new("Lancement propre").family(theme::semibold())).changed() {
                    cfg.mods.clean_launch = clean;
                    cfg.edit_document(|doc| doc.set("mods", "clean_launch", if clean { "true" } else { "false" }));
                    event = Event::Touched;
                }
                theme::muted(ui, "aucun mod n'est chargé, même activé (LARP_NO_MODS=1). Le mode en ligne l'impose toujours.");
            });
        });
        ui.add_space(14.0);

        self.vise_card(ui, root, cfg, &mut rescan);
        ui.add_space(14.0);
        theme::card().show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::section(ui, "Installés");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(format!("{}  Actualiser", ph::ARROWS_CLOCKWISE)).clicked() {
                        rescan = true;
                    }
                    if ui.button(format!("{}  Ouvrir le dossier", ph::FOLDER_OPEN)).clicked() {
                        match mods::ensure_mods_dirs(root).and_then(|d| crate::tools::open(&d)) {
                            Ok(()) => {}
                            Err(e) => self.error = Some(format!("{e:#}")),
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new(format!("{}  Ajouter un mod", ph::PLUS)).color(Color32::WHITE)).fill(theme::ACCENT).stroke(Stroke::NONE).corner_radius(CornerRadius::same(10))).clicked() {
                        let picked = rfd::FileDialog::new().add_filter("Plugins", &["dll", "asi"]).pick_file();
                        if let Some(p) = picked {
                            match add_file(root, &p) {
                                Ok(name) => {
                                    self.notice = Some(format!("{name} ajouté"));
                                    self.error = None;
                                    rescan = true;
                                }
                                Err(e) => self.error = Some(format!("{e:#}")),
                            }
                        }
                    }
                });
            });
            ui.add_space(8.0);
            let Some(inv) = &self.inv else { return };
            if inv.mods.is_empty() {
                theme::muted(ui, "Aucun mod dans les dossiers du moteur (mods\\, bin\\mods\\, bin\\plugins\\, bin\\scripts\\).");
            }
            let entries: Vec<ModEntry> = inv.mods.clone();
            for m in &entries {
                let row = egui::Frame::NONE.fill(theme::FIELD).corner_radius(CornerRadius::same(10)).inner_margin(egui::Margin::symmetric(12, 8));
                row.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let dot = if m.enabled { theme::OK } else { theme::MUTED };
                        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.0, dot);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&m.name).family(theme::semibold()).color(if m.enabled { Color32::WHITE } else { theme::MUTED }));
                                ui.label(RichText::new(m.kind.pill()).size(12.0).color(theme::ACCENT));
                                if m.protected {
                                    ui.label(RichText::new("protégé").size(12.0).color(theme::WARN));
                                }
                            });
                            theme::muted(ui, &format!("{}  ·  {}  ·  {}", m.display_dir, size_label(m.size_bytes), m.loader));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if m.protected {
                                return;
                            }
                            let confirming = self.confirm_remove.as_deref() == Some(m.id.as_str());
                            let remove = egui::Button::new(RichText::new(if confirming { "Confirmer la suppression" } else { "Supprimer" }).color(if confirming { Color32::WHITE } else { theme::BAD }))
                                .fill(if confirming { theme::BAD } else { Color32::TRANSPARENT })
                                .stroke(Stroke::new(1.0, theme::BAD))
                                .corner_radius(CornerRadius::same(8));
                            if ui.add(remove).clicked() {
                                if confirming {
                                    match inventory::remove_mod(root, m) {
                                        Ok(()) => {
                                            self.notice = Some(format!("{} supprimé", m.name));
                                            self.error = None;
                                        }
                                        Err(e) => self.error = Some(format!("{e:#}")),
                                    }
                                    self.confirm_remove = None;
                                    rescan = true;
                                } else {
                                    self.confirm_remove = Some(m.id.clone());
                                }
                            }
                            let label = if m.enabled { "Désactiver" } else { "Activer" };
                            if ui.add(egui::Button::new(label).corner_radius(CornerRadius::same(8))).clicked() {
                                match inventory::toggle_mod(root, m) {
                                    Ok(on) => {
                                        self.notice = Some(format!("{} {}", m.name, if on { "activé" } else { "désactivé" }));
                                        self.error = None;
                                    }
                                    Err(e) => self.error = Some(format!("{e:#}")),
                                }
                                rescan = true;
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
            if !inv.conflicts.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("{} conflit(s) détecté(s) entre mods : vérifie les doublons.", inv.conflicts.len())).color(theme::WARN));
            }
        });
        if let Some(e) = &self.error {
            ui.add_space(8.0);
            ui.label(RichText::new(format!("{} {e}", ph::WARNING)).color(theme::BAD));
        } else if let Some(n) = &self.notice {
            ui.add_space(8.0);
            ui.label(RichText::new(format!("{} {n}", ph::CHECK)).color(theme::OK));
        }
        });
        if rescan || pumped {
            self.scan(root, cfg);
        }
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_compares_versions_not_strings() {
        assert!(newer("1.0.1", "0.9.9"));
        assert!(newer("v1.10.0", "1.9.0"));
        assert!(!newer("1.0.1", "1.0.1"));
        assert!(!newer("1.0.1-beta.2", "1.0.1"));
        assert!(!newer("garbage", "1.0.0"));
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!(size_label(1), "1 Kio");
        assert_eq!(size_label(3 * 1024 * 1024), "3.0 Mio");
    }

    #[test]
    fn only_plugins_are_added_and_never_over_an_existing_one() {
        let dir = std::env::temp_dir().join(format!("7th-mods-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/readme.txt"), b"x").unwrap();
        fs::write(dir.join("src/plugin.asi"), b"MZ").unwrap();
        assert!(add_file(&dir, &dir.join("src/readme.txt")).is_err());
        assert_eq!(
            add_file(&dir, &dir.join("src/plugin.asi")).unwrap(),
            "plugin.asi"
        );
        assert!(dir.join("mods/plugin.asi").is_file());
        assert!(add_file(&dir, &dir.join("src/plugin.asi")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
