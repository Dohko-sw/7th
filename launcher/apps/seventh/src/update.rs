//! New versions: the launcher asks GitHub for the releases of this project,
//! shows the new one and installs it only when the player says so.
//!
//! The library (`larp_launcher::updater`) downloads the archive, checks it
//! against the release's `SHA256SUMS.txt`, swaps the files with a way back,
//! and leaves settings, saves, mods, logs and caches alone.
use crate::theme;
use anyhow::{Result, ensure};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use egui_phosphor::regular as ph;
use larp_launcher::updater::{
    self, CancelToken, HttpClient, ReleaseInfo, UpdateChannel, UpdateCheckOptions, UpdateProgress,
    UpdateStage, UpdateStatus, WinHttpClient,
};
use larp_settings::lmb_config::UpdatesSection;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

const RELEASES: &str = "https://api.github.com/repos/Dohko-sw/7th/releases";
pub const DOWNLOADS: &str = "https://github.com/Dohko-sw/7th/releases/download/";
/// An open launcher asks again this often.
const EVERY: Duration = Duration::from_secs(2 * 3600);

/// A version as people read it. The fourth number is written `0.9.7+5` in the files and in the
/// tag: the launchers already out read three numbers, and take this for a newer 0.9.7.
pub fn shown(version: &str) -> String {
    version.trim().trim_start_matches('v').replace('+', ".")
}

type Applied = Result<Option<PathBuf>>;

struct Job {
    rx: mpsc::Receiver<Applied>,
    progress: Arc<Mutex<UpdateProgress>>,
    cancel: CancelToken,
}

pub enum Event {
    None,
    Install,
    /// Not this version again, on its own; the next one will be shown.
    Skip(String),
    /// The files are in place; the new launcher to start, when it is this one.
    Installed(Option<PathBuf>),
}

#[derive(Default)]
pub struct View {
    checked: Option<Instant>,
    check: Option<mpsc::Receiver<Result<UpdateStatus>>>,
    /// The player asked: the answer is said even when nothing is new.
    asked: bool,
    found: Option<ReleaseInfo>,
    open: bool,
    said: Option<(String, bool)>,
    job: Option<Job>,
    failed: Option<String>,
}

/// The newest release, refused when a file would come from elsewhere than
/// this project's own downloads or has no checksum list.
fn check(current: &str, channel: &str, skipped: Option<&str>, client: &dyn HttpClient) -> Result<UpdateStatus> {
    let options = UpdateCheckOptions {
        channel: UpdateChannel::parse(channel),
        skipped_version: skipped,
        ignore_skipped: skipped.is_none(),
    };
    let status = updater::check_for_updates_with_options(current, RELEASES, None, &options, client)?;
    if let UpdateStatus::UpdateAvailable(info) = &status {
        ensure!(from_this_project(info), "la version {} n'a pas de fichier d'installation vérifiable", shown(&info.version));
    }
    Ok(status)
}

fn from_this_project(info: &ReleaseInfo) -> bool {
    let ours = |url: &str| url.starts_with(DOWNLOADS);
    info.asset_parts.is_empty()
        && info.asset_url.as_deref().is_some_and(ours)
        && info.checksums_url.as_deref().is_some_and(ours)
}

/// Whether `e`, whose text is `text`, only asks to close the game.
pub fn game_open(e: &anyhow::Error, text: &str) -> bool {
    e.chain().any(|c| c.is::<larp_launcher::launch::GameRunning>()) || text.contains("Close ")
}

fn error_text(e: &anyhow::Error) -> String {
    let text = format!("{e:#}");
    if text.contains("INCOMPLETE") {
        format!("La mise à jour s'est arrêtée et l'ancienne version n'a pas pu être remise en entier. Retélécharge le zip sur GitHub ; tes réglages et tes sauvegardes ne sont pas touchés. Détail : {text}")
    } else if game_open(e, &text) {
        "Ferme le jeu, puis réessaie.".into()
    } else {
        format!("Mise à jour impossible, ta version actuelle reste en place. Détail : {text}")
    }
}

pub fn stage_text(p: &UpdateProgress) -> String {
    let done = updater::format_bytes(p.bytes_done);
    match p.stage {
        UpdateStage::Idle | UpdateStage::Checking => "Préparation…".into(),
        UpdateStage::Downloading => match p.bytes_total {
            Some(total) => format!("Téléchargement : {done} sur {}", updater::format_bytes(total)),
            None => format!("Téléchargement : {done}"),
        },
        UpdateStage::Verifying => "Vérification du fichier…".into(),
        UpdateStage::Extracting | UpdateStage::Applying => "Installation…".into(),
        UpdateStage::Restarting => "Redémarrage du launcher…".into(),
    }
}

impl View {
    pub fn tick(&mut self, ctx: &egui::Context, root: &Path, settings: &UpdatesSection) {
        if let Some(rx) = &self.check {
            ctx.request_repaint_after(Duration::from_millis(250));
            if let Ok(result) = rx.try_recv() {
                self.check = None;
                let asked = std::mem::take(&mut self.asked);
                match result {
                    Ok(UpdateStatus::UpdateAvailable(info)) => {
                        self.said = Some((format!("La version {} est disponible.", shown(&info.version)), false));
                        self.found = Some(info);
                        self.open = true;
                    }
                    Ok(UpdateStatus::UpToDate(_)) => self.said = Some(("Tu as la dernière version.".into(), false)),
                    Ok(UpdateStatus::Skipped(_)) => self.said = Some(("Une version que tu as ignorée est disponible.".into(), false)),
                    Err(e) if asked => self.said = Some((format!("Vérification impossible : {e:#}"), true)),
                    Err(_) => self.said = Some(("GitHub n'a pas répondu. Nouvel essai plus tard.".into(), false)),
                }
            }
        }
        let due = self.checked.is_none_or(|at| at.elapsed() > EVERY);
        if due
            && settings.check_on_startup
            && self.job.is_none()
            && updater::startup_check_allowed(std::env::var_os(updater::EXTERNAL_UPDATER_VAR).as_deref())
        {
            self.start_check(root, settings.channel.clone(), Some(settings.skipped_version.clone()));
        }
    }

    fn start_check(&mut self, root: &Path, channel: String, skipped: Option<String>) {
        if self.check.is_some() {
            return;
        }
        self.checked = Some(Instant::now());
        let current = updater::installed_version(root);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(check(&current, &channel, skipped.as_deref(), &WinHttpClient));
        });
        self.check = Some(rx);
    }

    pub fn install(&mut self, root: &Path) {
        let Some(info) = self.found.clone().filter(|_| self.job.is_none() && !crate::PRIVATE) else {
            return;
        };
        self.failed = None;
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(Mutex::new(UpdateProgress::default()));
        let cancel = CancelToken::default();
        let (root, shown, token) = (root.to_path_buf(), progress.clone(), cancel.clone());
        std::thread::spawn(move || {
            let result = updater::download_and_apply_update(&root, &info, &WinHttpClient, Some(&shown), &token);
            let _ = tx.send(result.map(|report| report.relaunch_exe));
        });
        self.job = Some(Job { rx, progress, cancel });
    }

    /// The Outils card: the version, and a check on demand.
    pub fn card(&mut self, ui: &mut egui::Ui, root: &Path) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::icon(ph::DOWNLOAD_SIMPLE, 22.0, theme::ACCENT));
                theme::section(ui, "Mises à jour");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Version installée : {}", shown(&updater::installed_version(root))));
                let busy = self.check.is_some() || self.job.is_some();
                if ui.add_enabled(!busy, egui::Button::new("Vérifier maintenant")).clicked() {
                    self.asked = true;
                    self.start_check(root, String::new(), None);
                }
                if self.check.is_some() {
                    theme::muted(ui, "Vérification…");
                } else if let Some((text, error)) = &self.said {
                    ui.label(RichText::new(text).color(if *error { theme::BAD } else { theme::MUTED }));
                }
                if self.found.is_some() && !busy && ui.button("Voir la nouvelle version").clicked() {
                    self.open = true;
                }
            });
        });
    }

    /// The new version's window, over the current screen.
    pub fn window(&mut self, ctx: &egui::Context) -> Event {
        if let Some(job) = &self.job {
            ctx.request_repaint_after(Duration::from_millis(100));
            let result = match job.rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!("l'installation s'est arrêtée"))),
            };
            if let Some(result) = result {
                let canceled = job.cancel.is_canceled();
                self.job = None;
                match result {
                    Ok(relaunch) => {
                        self.open = false;
                        self.found = None;
                        return Event::Installed(relaunch);
                    }
                    Err(_) if canceled => {}
                    Err(e) => self.failed = Some(error_text(&e)),
                }
            }
        }
        let Some(info) = self.found.clone().filter(|_| self.open) else {
            return Event::None;
        };
        let mut event = Event::None;
        egui::Modal::new(egui::Id::unique("new-version"))
            .frame(egui::Frame::new().fill(theme::CARD_SOLID).stroke(Stroke::new(1.0, theme::CARD_EDGE)).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(26)))
            .backdrop_color(Color32::from_black_alpha(170))
            .show(ctx, |ui| {
                ui.set_width(560.0);
                theme::header(ui, ph::DOWNLOAD_SIMPLE, &format!("7th {} est disponible", shown(&info.version)), "");
                egui::ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).show(ui, |ui| notes(ui, &info.notes));
                ui.add_space(10.0);
                if let Some(job) = &self.job {
                    let progress = job.progress.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    ui.add(egui::ProgressBar::new(progress.fraction().unwrap_or(0.0)).fill(theme::ACCENT).desired_height(8.0));
                    ui.label(stage_text(&progress));
                    if job.cancel.can_cancel() && ui.button("Annuler").clicked() {
                        job.cancel.cancel();
                    }
                    return;
                }
                if let Some(error) = &self.failed {
                    ui.label(RichText::new(error).color(theme::BAD));
                    ui.add_space(6.0);
                }
                theme::muted(
                    ui,
                    if crate::PRIVATE {
                        "Ce launcher est la version privée : la version publique n'est pas installée par-dessus."
                    } else {
                        "Tes réglages, tes touches et tes sauvegardes sont conservés. Le launcher redémarre à la fin."
                    },
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if crate::PRIVATE {
                        if ui.add(main_button("Voir sur GitHub".into())).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(info.release_page_url()));
                            self.open = false;
                        }
                    } else {
                        let size = info.total_bytes.map_or_else(String::new, |b| format!(" ({})", updater::format_bytes(b)));
                        if ui.add(main_button(format!("Installer{size}"))).clicked() {
                            event = Event::Install;
                        }
                    }
                    if ui.button("Plus tard").clicked() {
                        self.open = false;
                    }
                    if ui.button("Ignorer cette version").clicked() {
                        self.open = false;
                        event = Event::Skip(info.version.clone());
                    }
                });
            });
        event
    }
}

pub fn main_button(text: String) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).family(theme::semibold()).color(Color32::WHITE)).fill(theme::ACCENT).stroke(Stroke::NONE)
}

/// The release notes: headings, bullets and lines, without their markup.
fn notes(ui: &mut egui::Ui, text: &str) {
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("```")).take(60) {
        let plain = line.replace(['`', '*'], "");
        if line.starts_with('#') {
            ui.add_space(4.0);
            theme::section(ui, plain.trim_start_matches('#').trim());
        } else if let Some(item) = plain.strip_prefix("- ") {
            ui.label(format!("•  {item}"));
        } else {
            ui.label(plain);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{collections::HashMap, fs, io::Write};

    struct Fake(HashMap<String, Vec<u8>>);

    impl HttpClient for Fake {
        fn get_bytes(&self, url: &str, _max: usize) -> Result<Vec<u8>> {
            self.0.get(url).cloned().ok_or_else(|| anyhow::anyhow!("404 {url}"))
        }
    }

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(format!("7th/{name}"), zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// The releases as GitHub lists them for this project: the source archive
    /// comes before the one to install.
    fn github(version: &str, base: &str, zip: &[u8], sum_of: &[u8]) -> Fake {
        let name = format!("7th-{version}-windows-x64.zip");
        let url = |file: &str| format!("{base}v{version}/{file}");
        let asset = |file: &str, size: usize| serde_json::json!({"name": file, "browser_download_url": url(file), "size": size});
        let releases = serde_json::json!([{
            "tag_name": format!("v{version}"), "draft": false, "prerelease": false, "body": "# Nouveautés\n- Touches",
            "html_url": format!("https://github.com/Dohko-sw/7th/releases/tag/v{version}"),
            "assets": [asset(&format!("7th-{version}-source.zip"), 9), asset(&name, zip.len()), asset("SHA256SUMS.txt", 90)],
        }]);
        Fake(HashMap::from([
            (RELEASES.to_owned(), serde_json::to_vec(&releases).unwrap()),
            (url(&name), zip.to_vec()),
            (url("SHA256SUMS.txt"), format!("{:x}  {name}\n", Sha256::digest(sum_of)).into_bytes()),
        ]))
    }

    fn install(version: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("7th-launcher.exe", "old launcher"),
            ("bin/7th.exe", "old engine"),
            ("bin/version.json", &format!("{{\"version\":\"{version}\",\"config_schema\":1}}")),
            ("lmb.toml", "[controls]\npreset = \"custom\"\n"),
            ("data/save.bin", "save"),
            ("benchmarks/run/run.json", "run"),
        ] {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        dir
    }

    fn found(status: UpdateStatus) -> ReleaseInfo {
        match status {
            UpdateStatus::UpdateAvailable(info) => info,
            UpdateStatus::UpToDate(v) | UpdateStatus::Skipped(v) => panic!("no update: {v}"),
        }
    }

    #[test]
    fn a_new_release_replaces_the_program_and_nothing_of_the_player() {
        let dir = install("0.9.5");
        let zip = archive(&[
            ("7th-launcher.exe", "new launcher"),
            ("bin/7th.exe", "new engine"),
            ("bin/D3D12/D3D12Core.dll", "agility"),
            ("bin/version.json", "{\"version\":\"0.9.6\",\"config_schema\":1}"),
        ]);
        // The native engine of the version before must not go on starting.
        fs::write(dir.path().join("bin/larp-manifest.json"), "{}").unwrap();
        let client = github("0.9.6", DOWNLOADS, &zip, &zip);
        let info = found(check(&updater::installed_version(dir.path()), "auto", None, &client).unwrap());
        assert_eq!(info.asset_name.as_deref(), Some("7th-0.9.6-windows-x64.zip"));
        updater::download_and_apply_update(dir.path(), &info, &client, None, &CancelToken::default()).unwrap();
        let read = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!((read("7th-launcher.exe").as_str(), read("bin/7th.exe").as_str()), ("new launcher", "new engine"));
        assert_eq!(read("bin/D3D12/D3D12Core.dll"), "agility");
        assert!(!dir.path().join("bin/larp-manifest.json").exists());
        assert_eq!(read("lmb.toml"), "[controls]\npreset = \"custom\"\n");
        assert_eq!((read("data/save.bin").as_str(), read("benchmarks/run/run.json").as_str()), ("save", "run"));
        assert_eq!(updater::installed_version(dir.path()), "0.9.6");
        assert!(matches!(check("0.9.6", "auto", None, &client).unwrap(), UpdateStatus::UpToDate(_)));
        assert!(matches!(check("0.9.5", "auto", Some("0.9.6"), &client).unwrap(), UpdateStatus::Skipped(_)));
    }

    #[test]
    fn a_fourth_number_is_newer_and_older_than_the_next_version() {
        let zip = archive(&[("7th-launcher.exe", "new launcher")]);
        let client = github("0.9.7+5", DOWNLOADS, &zip, &zip);
        let info = found(check("0.9.7", "auto", None, &client).unwrap());
        assert_eq!((shown(&info.version).as_str(), shown("v0.9.7").as_str()), ("0.9.7.5", "0.9.7"));
        assert!(matches!(check("0.9.7+5", "auto", None, &client).unwrap(), UpdateStatus::UpToDate(_)));
        assert!(matches!(check("0.9.7", "auto", Some("0.9.7+5"), &client).unwrap(), UpdateStatus::Skipped(_)));
        let next = github("0.9.8", DOWNLOADS, &zip, &zip);
        assert_eq!(found(check("0.9.7+5", "auto", None, &next).unwrap()).version, "0.9.8");
    }

    #[test]
    fn a_damaged_archive_or_a_foreign_address_changes_nothing() {
        let dir = install("0.9.5");
        let zip = archive(&[("7th-launcher.exe", "new launcher"), ("bin/7th.exe", "new engine")]);
        let client = github("0.9.6", DOWNLOADS, &zip, b"another file");
        let info = found(check("0.9.5", "auto", None, &client).unwrap());
        assert!(updater::download_and_apply_update(dir.path(), &info, &client, None, &CancelToken::default()).is_err());
        assert_eq!(fs::read_to_string(dir.path().join("bin/7th.exe")).unwrap(), "old engine");
        let client = github("0.9.6", "https://example.net/", &zip, &zip);
        assert!(check("0.9.5", "auto", None, &client).is_err());
    }

    /// The published release, over the network: `cargo test -p seventh-launcher real_release -- --ignored`.
    #[test]
    #[ignore = "downloads the published release"]
    fn the_real_release_installs_over_an_older_one() {
        let dir = install("0.9.4");
        let info = found(check("0.9.4", "auto", None, &WinHttpClient).unwrap());
        updater::download_and_apply_update(dir.path(), &info, &WinHttpClient, None, &CancelToken::default()).unwrap();
        assert_eq!(updater::installed_version(dir.path()), info.version);
        assert!(fs::metadata(dir.path().join("bin/7th.exe")).unwrap().len() > 1 << 20);
        assert_eq!(fs::read_to_string(dir.path().join("data/save.bin")).unwrap(), "save");
    }
}
