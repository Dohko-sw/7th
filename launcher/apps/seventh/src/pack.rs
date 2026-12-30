//! The online mode's files. The download of 7th is the story mode alone; the
//! player turns the online mode on in its tab, and only then does the launcher
//! fetch them: the engine that has the online client, and its two pages, the
//! phone's and the homes'.
//!
//! They come from this project's release of the installed version, checked
//! against its `SHA256SUMS.txt` and put in place by the updater, with a way
//! back. The story engine is kept aside, so the mode can be turned off without
//! a download. `bin/online.json` says what is installed.
use crate::{theme, update};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Color32, RichText};
use egui_phosphor::regular as ph;
use larp_launcher::{native_beside, updater::{self, CancelToken, HttpClient, ReleaseInfo, UpdateProgress, WinHttpClient}};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, SystemTime},
};

const ENGINE: &str = "bin/7th.exe";
const MANIFEST: &str = "bin/online.json";
/// The native engine's library, the online one while the mode is on (`native_beside.rs`).
const LIBRARY: &str = native_beside::RUNTIME;
const LIBRARY_NAME: &str = "larp_runtime.dll";
const PAGES: [&str; 2] = ["bin/phone", "bin/home"];
/// The story engine, and the version it is of, while the online one is in its place.
const ASIDE: &str = "story-engine";

#[derive(Deserialize)]
struct Manifest {
    version: String,
    engine_sha256: String,
    runtime_sha256: String,
    /// Every file of the pack but the engine and this list.
    files: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The story mode alone.
    Off,
    /// Turned on, for another version than the one installed, or incomplete.
    Stale,
    On,
}

fn manifest(root: &Path) -> Option<Manifest> {
    serde_json::from_slice(&fs::read(root.join(MANIFEST)).ok()?).ok()
}

fn sha256(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn is(root: &Path, file: &str, hash: &str) -> bool {
    sha256(&root.join(file)).is_ok_and(|h| h.eq_ignore_ascii_case(hash))
}

fn bare(version: &str) -> &str {
    version.trim().trim_start_matches('v')
}

/// What is installed, from the files themselves.
pub fn state(root: &Path) -> State {
    // The private build's engine has the online client.
    if crate::PRIVATE {
        return State::On;
    }
    if !root.join(MANIFEST).is_file() {
        return State::Off;
    }
    let whole = manifest(root).is_some_and(|m| {
        bare(&m.version) == bare(&updater::installed_version(root))
            && m.files.iter().all(|f| root.join(f).is_file())
            && is(root, ENGINE, &m.engine_sha256)
            && is(root, LIBRARY, &m.runtime_sha256)
    });
    if whole { State::On } else { State::Stale }
}

/// The pack of `version`. Its name does not start with `7th-`: the updater of
/// the versions already out would take it for the program.
fn release(version: &str) -> ReleaseInfo {
    let version = bare(version);
    let name = format!("online-{}-windows-x64.zip", update::shown(version));
    let tag = version.replace('+', "%2B");
    let url = |file: &str| format!("{}v{tag}/{file}", update::DOWNLOADS);
    ReleaseInfo {
        tag: format!("v{version}"),
        version: version.into(),
        notes: String::new(),
        prerelease: false,
        html_url: None,
        asset_url: Some(url(&name)),
        asset_name: Some(name),
        asset_sha256: None,
        asset_parts: Vec::new(),
        checksums_url: Some(url("SHA256SUMS.txt")),
        total_bytes: None,
        source: None,
    }
}

/// Keeps the engine in place as the story one, unless it is an online one.
fn keep_story(root: &Path) -> Result<()> {
    if manifest(root).is_some_and(|m| is(root, ENGINE, &m.engine_sha256)) {
        return Ok(());
    }
    let aside = root.join(ASIDE);
    fs::create_dir_all(&aside)?;
    for (file, name) in [(ENGINE, "7th.exe"), (LIBRARY, LIBRARY_NAME)] {
        let part = aside.join(format!("{name}.part"));
        fs::copy(root.join(file), &part).context("copie du moteur du mode histoire")?;
        fs::rename(&part, aside.join(name))?;
    }
    fs::write(aside.join("version.txt"), bare(&updater::installed_version(root)))?;
    Ok(())
}

/// Files of earlier pages that the new ones do not have.
fn drop_old_page(root: &Path, keep: &[String]) {
    fn walk(root: &Path, dir: &Path, keep: &[String]) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                walk(root, &path, keep);
                // Goes only when nothing is left in it.
                let _ = fs::remove_dir(&path);
            } else if let Ok(rel) = path.strip_prefix(root) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if !keep.contains(&rel) {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }
    PAGES.iter().for_each(|page| walk(root, &root.join(page), keep));
}

fn install(root: &Path, client: &dyn HttpClient, progress: Option<&Arc<Mutex<UpdateProgress>>>, cancel: &CancelToken) -> Result<()> {
    updater::ensure_idle_for_update(root)?;
    keep_story(root)?;
    let info = release(&updater::installed_version(root));
    updater::download_and_apply_update(root, &info, client, progress, cancel)?;
    if let Some(m) = manifest(root) {
        drop_old_page(root, &m.files);
    }
    ensure!(state(root) == State::On, "les fichiers installés ne sont pas ceux de cette version");
    Ok(())
}

/// The story engine back in its place, the online files gone. The account and
/// the characters are on the server and stay there.
fn remove(root: &Path) -> Result<()> {
    updater::ensure_idle_for_update(root)?;
    let aside = root.join(ASIDE);
    let online = manifest(root).is_some_and(|m| is(root, ENGINE, &m.engine_sha256));
    if online {
        let version = fs::read_to_string(aside.join("version.txt")).unwrap_or_default();
        ensure!(
            bare(&version) == bare(&updater::installed_version(root))
                && ["7th.exe", LIBRARY_NAME].iter().all(|f| aside.join(f).is_file()),
            "le moteur du mode histoire n'a pas été gardé : dézippe de nouveau la version par-dessus"
        );
        for (file, name) in [(LIBRARY, LIBRARY_NAME), (ENGINE, "7th.exe")] {
            fs::rename(aside.join(name), root.join(file)).context("remise en place du moteur du mode histoire")?;
        }
        native_beside::retire(root)?;
    }
    drop_old_page(root, &[]);
    for page in PAGES {
        let _ = fs::remove_dir(root.join(page));
    }
    fs::remove_file(root.join(MANIFEST))?;
    for file in ["7th.exe", LIBRARY_NAME, "version.txt"] {
        let _ = fs::remove_file(aside.join(file));
    }
    let _ = fs::remove_dir(&aside);
    Ok(())
}

struct Job {
    rx: mpsc::Receiver<Result<()>>,
    progress: Arc<Mutex<UpdateProgress>>,
    cancel: CancelToken,
}

type Stamp = Vec<Option<(u64, SystemTime)>>;

#[derive(Default)]
pub struct View {
    seen: Option<(Stamp, State)>,
    job: Option<Job>,
    failed: Option<String>,
    /// The new version's files are fetched once by themselves, not in a loop.
    renewed: bool,
    removing: bool,
}

pub enum Event {
    None,
    /// The engine in place is another one.
    Changed(&'static str),
}

impl View {
    /// [`state`], worked out again only when a file it depends on has changed.
    pub fn state(&mut self, root: &Path) -> State {
        let stamp: Stamp = [ENGINE, LIBRARY, MANIFEST, "bin/version.json", "bin/phone/index.html", "bin/home/index.html"]
            .iter()
            .map(|f| fs::metadata(root.join(f)).ok().and_then(|m| Some((m.len(), m.modified().ok()?))))
            .collect();
        match &self.seen {
            Some((at, state)) if *at == stamp => *state,
            _ => {
                let state = state(root);
                self.seen = Some((stamp, state));
                state
            }
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn start(&mut self, root: &Path) {
        if self.job.is_some() {
            return;
        }
        self.failed = None;
        self.removing = false;
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(Mutex::new(UpdateProgress::default()));
        let cancel = CancelToken::default();
        let (root, shown, token): (PathBuf, _, _) = (root.to_path_buf(), progress.clone(), cancel.clone());
        std::thread::spawn(move || {
            let _ = tx.send(install(&root, &WinHttpClient, Some(&shown), &token));
        });
        self.job = Some(Job { rx, progress, cancel });
    }

    /// Every frame, whatever the tab. After an update of 7th, the files of a
    /// mode that is on follow by themselves; `idle` is false while the game runs.
    pub fn tick(&mut self, ctx: &egui::Context, root: &Path, idle: bool) -> Event {
        if let Some(job) = &self.job {
            ctx.request_repaint_after(Duration::from_millis(100));
            let result = match job.rx.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return Event::None,
                Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!("l'installation s'est arrêtée")),
            };
            let canceled = job.cancel.is_canceled();
            self.job = None;
            self.seen = None;
            return match result {
                Ok(()) => Event::Changed("Mode en ligne installé"),
                Err(_) if canceled => Event::None,
                Err(e) => {
                    self.failed = Some(failure(&e));
                    Event::None
                }
            };
        }
        if idle && !self.renewed && self.state(root) == State::Stale {
            self.renewed = true;
            self.start(root);
        }
        Event::None
    }

    /// The tab while the mode is not ready to play.
    pub fn offer(&mut self, ui: &mut egui::Ui, root: &Path, idle: bool) {
        let state = self.state(root);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                ui.label(theme::icon(ph::GLOBE, 46.0, theme::ACCENT));
                ui.add_space(8.0);
                let title = if state == State::Stale { "Mets à jour le mode en ligne" } else { "Active le mode en ligne" };
                ui.label(RichText::new(title).size(28.0).family(theme::bold()).color(Color32::WHITE));
                ui.add_space(4.0);
                theme::muted(ui, "Le monde ouvert avec d'autres joueurs, sans les missions de l'histoire.");
                theme::muted(ui, "Le launcher télécharge ses fichiers, environ 20 Mo. Tes sauvegardes du mode histoire ne sont pas touchées.");
                ui.add_space(16.0);
                if let Some(job) = &self.job {
                    let p = job.progress.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    ui.add(egui::ProgressBar::new(p.fraction().unwrap_or(0.0)).fill(theme::ACCENT).desired_height(8.0).desired_width(420.0));
                    ui.add_space(4.0);
                    ui.label(update::stage_text(&p));
                    if job.cancel.can_cancel() && ui.button("Annuler").clicked() {
                        job.cancel.cancel();
                    }
                } else {
                    let label = if state == State::Stale { "Mettre à jour" } else { "Activer" };
                    let button = update::main_button(format!("{}   {label}", ph::DOWNLOAD_SIMPLE)).min_size(egui::vec2(260.0, 52.0));
                    if ui.add_enabled(idle, button).on_disabled_hover_text("Ferme le jeu d'abord.").clicked() {
                        self.start(root);
                    }
                    if let Some(error) = &self.failed {
                        ui.add_space(8.0);
                        ui.label(RichText::new(error).color(theme::BAD));
                    }
                }
                ui.add_space(30.0);
            });
        });
        if state == State::Stale && self.job.is_none() {
            ui.add_space(12.0);
            let _ = self.off_card(ui, root, idle);
        }
    }

    /// Turning the mode off, at the foot of its tab.
    pub fn off_card(&mut self, ui: &mut egui::Ui, root: &Path, idle: bool) -> Event {
        if crate::PRIVATE {
            return Event::None;
        }
        let mut event = Event::None;
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::section(ui, "Désactiver le mode en ligne");
            theme::muted(ui, "Retire ses fichiers de ce PC. Ton compte et tes personnages restent sur le serveur.");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if !self.removing {
                    if ui.add_enabled(idle, egui::Button::new("Désactiver")).on_disabled_hover_text("Ferme le jeu d'abord.").clicked() {
                        self.removing = true;
                    }
                    return;
                }
                if ui.add_enabled(idle, update::main_button("Oui, retirer les fichiers".into())).clicked() {
                    self.removing = false;
                    match remove(root) {
                        Ok(()) => {
                            self.failed = None;
                            event = Event::Changed("Mode en ligne désactivé");
                        }
                        Err(e) => self.failed = Some(failure(&e)),
                    }
                    self.seen = None;
                }
                if ui.button("Annuler").clicked() {
                    self.removing = false;
                }
            });
            if let Some(error) = &self.failed {
                ui.label(RichText::new(error).color(theme::BAD));
            }
        });
        event
    }
}

fn failure(e: &anyhow::Error) -> String {
    let text = format!("{e:#}");
    if update::game_open(e, &text) {
        "Ferme le jeu, puis réessaie.".into()
    } else {
        format!("Le mode en ligne n'a pas changé, le mode histoire marche toujours. Détail : {text}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, io::Write};

    struct Fake(HashMap<String, Vec<u8>>);

    impl HttpClient for Fake {
        fn get_bytes(&self, url: &str, _max: usize) -> Result<Vec<u8>> {
            self.0.get(url).cloned().ok_or_else(|| anyhow::anyhow!("404 {url}"))
        }
    }

    fn put(root: &Path, name: &str, text: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn story(version: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), ENGINE, "story engine");
        put(dir.path(), LIBRARY, "story library");
        put(dir.path(), "bin/version.json", &format!("{{\"version\":\"{version}\",\"config_schema\":1}}"));
        put(dir.path(), "data/save.bin", "save");
        dir
    }

    /// The release's pack, as `tools/release/online_pack.py` makes it.
    fn published(version: &str, page: &str, sum_of: Option<&[u8]>) -> Fake {
        let files = ["bin/phone/index.html".to_string(), format!("bin/phone/assets/{page}"), "bin/home/index.html".to_string(), format!("bin/home/assets/{page}")];
        let list = serde_json::json!({"version": version, "engine_sha256": format!("{:x}", Sha256::digest("online engine")), "runtime_sha256": format!("{:x}", Sha256::digest("online library")), "files": files});
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let pages = files.iter().map(|f| (f.as_str(), "page"));
        for (name, text) in [(ENGINE, "online engine"), (LIBRARY, "online library"), (MANIFEST, &list.to_string())].into_iter().chain(pages) {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        let zip = zip.finish().unwrap().into_inner();
        let info = release(version);
        let sums = format!("{:x}  {}\n", Sha256::digest(sum_of.unwrap_or(&zip)), info.asset_name.unwrap());
        Fake(HashMap::from([(info.asset_url.unwrap(), zip), (info.checksums_url.unwrap(), sums.into_bytes())]))
    }

    fn read(root: &Path, name: &str) -> String {
        fs::read_to_string(root.join(name)).unwrap()
    }

    #[cfg(not(feature = "online"))]
    #[test]
    fn the_online_mode_is_added_kept_up_to_date_and_removed() {
        let dir = story("0.9.7");
        let root = dir.path();
        assert_eq!(state(root), State::Off);
        install(root, &published("0.9.7", "a.js", None), None, &CancelToken::default()).unwrap();
        assert_eq!((state(root), read(root, ENGINE).as_str()), (State::On, "online engine"));
        assert_eq!(read(root, LIBRARY), "online library");

        // An update of 7th puts its story engine back: the pack is of another version.
        put(root, ENGINE, "newer story engine");
        put(root, LIBRARY, "newer story library");
        put(root, "bin/version.json", "{\"version\":\"0.9.7+5\",\"config_schema\":1}");
        assert_eq!(state(root), State::Stale);
        install(root, &published("0.9.7+5", "b.js", None), None, &CancelToken::default()).unwrap();
        assert_eq!(state(root), State::On);
        for page in PAGES {
            assert!(root.join(page).join("assets/b.js").is_file() && !root.join(page).join("assets/a.js").exists(), "{page}");
        }

        put(root, "bin/larp-manifest.json", "{}");
        remove(root).unwrap();
        assert_eq!((state(root), read(root, ENGINE).as_str()), (State::Off, "newer story engine"));
        assert_eq!(read(root, LIBRARY), "newer story library");
        assert!(!root.join("bin/larp-manifest.json").exists(), "the online native engine must not go on starting");
        assert!(PAGES.iter().all(|p| !root.join(p).exists()) && !root.join(ASIDE).exists());
        assert_eq!(read(root, "data/save.bin"), "save");
    }

    #[cfg(not(feature = "online"))]
    #[test]
    fn a_damaged_or_missing_pack_leaves_the_story_mode_as_it_was() {
        let dir = story("0.9.7");
        let root = dir.path();
        for client in [published("0.9.7", "a.js", Some(b"another file")), published("0.9.6", "a.js", None)] {
            assert!(install(root, &client, None, &CancelToken::default()).is_err());
            assert_eq!((state(root), read(root, ENGINE).as_str()), (State::Off, "story engine"));
        }
    }

    /// The updater of 0.9.6 takes the first archive whose name starts with `7th-`.
    #[test]
    fn the_pack_is_not_taken_for_the_program() {
        let name = release("v0.9.7").asset_name.unwrap();
        assert_eq!(name, "online-0.9.7-windows-x64.zip");
        assert!(release("0.9.7").asset_url.unwrap().starts_with(update::DOWNLOADS));
        let url = release("0.9.7+5").asset_url.unwrap();
        assert!(url.ends_with("/v0.9.7%2B5/online-0.9.7.5-windows-x64.zip"), "{url}");
    }

    /// The published pack, over the network: `cargo test -p seventh-launcher real_pack -- --ignored`.
    #[cfg(not(feature = "online"))]
    #[test]
    #[ignore = "downloads the published online files"]
    fn the_real_pack_installs_and_leaves() {
        let version = env!("CARGO_PKG_VERSION");
        let dir = story(version);
        install(dir.path(), &WinHttpClient, None, &CancelToken::default()).unwrap();
        assert_eq!(state(dir.path()), State::On);
        assert!(fs::metadata(dir.path().join(ENGINE)).unwrap().len() > 1 << 20);
        remove(dir.path()).unwrap();
        assert_eq!(read(dir.path(), ENGINE), "story engine");
    }
}
