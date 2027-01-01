//! The launch state machine: the window never runs the engine itself. It
//! spawns `7th-launcher.exe --play --hardware <json>` (the library's play
//! step), with `--online <json>` for the online mode, and watches that child
//! plus the engine's progress file.
use anyhow::{Context, Result};
use larp_launcher::{
    discover::Hardware,
    launch::{self, OnlineLaunch, PrewarmProgress},
    native_beside,
    preflight::{self, CrashDiagnosis},
};
use std::{
    fs,
    path::Path,
    process::{Child, Command},
    time::{Duration, Instant, SystemTime},
};

pub struct Launch {
    child: Child,
    pub started_unix: i64,
    pub progress: Option<PrewarmProgress>,
    next_read: Instant,
    pub hidden: bool,
    pub canceled: bool,
    /// A cache preparation run (`--preload`): the engine makes every listed
    /// pipeline and leaves before any input; the window stays in front.
    pub preload: bool,
    /// A benchmark launch (`--bench`): the engine runs its built-in route
    /// once the world is up and writes the run under `benchmarks\`.
    pub bench: bool,
    /// The largest `total` the progress file reported, kept after the file
    /// stops changing: what the run prepared.
    pub listed: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Clean,
    Canceled,
    Crash(CrashDiagnosis),
    Failed(String),
    /// A cache preparation run ended cleanly: how many pipelines were
    /// listed and how long it took.
    Prepared {
        listed: u32,
        seconds: u64,
    },
}

pub enum Poll {
    Running,
    WindowReady,
    Exited(i32),
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

/// Validate the launch the way the old window did, then hand off to a child
/// process so a launcher crash never takes the game down. With `online`, the
/// child adds the `LARP_ONLINE_*` variables and the separate data profile;
/// with `bench`, `LARP_BENCH_START=1` (`docs/benchmark.md`, section 6).
pub fn start(
    root: &Path,
    hw: &Hardware,
    online: Option<&OnlineLaunch>,
    preload: bool,
    bench: bool,
) -> Result<Launch> {
    launch::preflight(root, hw)?;
    let progress = root.join("logs/prewarm-progress.json");
    if progress.is_file() {
        fs::remove_file(&progress).context("Cannot reset launch progress")?;
    }
    let exe = std::env::current_exe()?;
    let mut command = Command::new(exe);
    command
        .args(["--play", "--hardware"])
        .arg(serde_json::to_string(hw)?);
    if let Some(online) = online {
        command.arg("--online").arg(serde_json::to_string(online)?);
    }
    if preload {
        command.arg("--preload");
    }
    if bench {
        command.arg("--bench");
    }
    let child = command
        .env("LMB_LAUNCHER_PARENT", "1")
        .current_dir(root)
        .spawn()
        .context("Failed to launch the game process")?;
    Ok(Launch {
        child,
        started_unix: unix_now(),
        progress: None,
        next_read: Instant::now(),
        hidden: false,
        canceled: false,
        preload,
        bench,
        listed: 0,
    })
}

impl Launch {
    pub fn poll(&mut self, root: &Path) -> Result<Poll> {
        let now = Instant::now();
        if now >= self.next_read {
            self.next_read = now + Duration::from_millis(125);
            if let Some(p) = launch::read_prewarm_progress(root) {
                let ready = p.phase == "window_ready";
                if p.phase != native_beside::PHASE {
                    self.listed = self.listed.max(p.total);
                }
                self.progress = Some(p);
                if ready && !self.hidden {
                    self.hidden = true;
                    return Ok(Poll::WindowReady);
                }
            }
        }
        match self.child.try_wait()? {
            Some(status) => Ok(Poll::Exited(status.code().unwrap_or(1))),
            None => Ok(Poll::Running),
        }
    }

    pub fn cancel(&mut self) -> Result<()> {
        self.canceled = true;
        Ok(self.child.kill()?)
    }

    pub fn fraction(&self) -> Option<f32> {
        self.progress
            .as_ref()
            .filter(|p| p.total > 0)
            .map(|p| (p.done as f32 / p.total as f32).clamp(0.0, 1.0))
    }

    pub fn phase(&self) -> String {
        if self.progress.as_ref().is_some_and(|p| p.phase == native_beside::PHASE) {
            return "Fabrication du nouveau moteur à partir de ton jeu : une seule fois, environ 30 secondes".into();
        }
        if self.preload {
            return match self.progress.as_ref().map(|p| p.phase.as_str()) {
                None | Some("") | Some("starting") => {
                    "Préparation du cache : démarrage du moteur".into()
                }
                Some("loading_cache") => "Préparation du cache : lecture du cache".into(),
                Some("prewarm") => "Préparation du cache : traduction et compilation".into(),
                Some(_) => "Préparation du cache : dernières pipelines".into(),
            };
        }
        match self.progress.as_ref().map(|p| p.phase.as_str()) {
            None | Some("") if self.bench => "Benchmark : démarrage du jeu".into(),
            None | Some("") => "Démarrage du jeu".into(),
            Some("window_ready") if self.bench => {
                "Benchmark : chargez une partie, le vol part tout seul".into()
            }
            Some("window_ready") => "Fenêtre du jeu ouverte".into(),
            Some(other) => {
                let words = other.replace(['_', '-'], " ");
                let mut chars = words.chars();
                chars
                    .next()
                    .map(|c| c.to_uppercase().chain(chars).collect())
                    .unwrap_or_default()
            }
        }
    }
}

/// What an exit code means, read the way the old launcher read it: the
/// engine's `logs/session.json` says whether the game itself exited with that
/// code (then it is a crash to decode), otherwise the last error line of
/// `logs/play.log.err` is the reason.
/// `gpu_vendor` is `Hardware::vendor_name()` (`nvidia`, `amd`, `intel` or
/// `unknown`): the device-removed advice names the shader heap on NVIDIA only.
pub fn outcome(root: &Path, code: i32, started: i64, canceled: bool, gpu_vendor: &str) -> Outcome {
    if code == 0 {
        return Outcome::Clean;
    }
    if canceled {
        return Outcome::Canceled;
    }
    let session = fs::read(root.join("logs/session.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let game_exited = session.as_ref().is_some_and(|s| {
        s["start"].as_i64().is_some_and(|t| t >= started - 2)
            && s["exit_code"].as_i64() == Some(code as i64)
            && !s["spawn_failed"].as_bool().unwrap_or(false)
    });
    if game_exited {
        return Outcome::Crash(preflight::decode_crash(code, root, gpu_vendor));
    }
    Outcome::Failed(last_error_line(root).unwrap_or_else(|| format!("Code de sortie {code}")))
}

pub fn last_error_line(root: &Path) -> Option<String> {
    let log = fs::read_to_string(root.join("logs/play.log.err")).ok()?;
    log.lines()
        .rev()
        .find(|l| l.contains(" ERROR ") || l.contains("error:") || l.contains("Error:"))
        .map(|l| l.chars().take(400).collect())
}

/// What the last cache preparation run left (`logs/cache-prepare.json`): when it
/// ran, for which engine binary, and what it prepared. The engine binary is
/// identified by the size and modification time of `bin\7th.exe`: a new
/// build changes them, and a new build is what makes the cache stale.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Prepared {
    pub at_unix: i64,
    pub engine: EngineStamp,
    pub listed: u32,
    pub seconds: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EngineStamp {
    pub len: u64,
    pub modified_unix: i64,
}

const PREPARED_FILE: &str = "logs/cache-prepare.json";

/// The shaders are gone: they are no longer ready.
pub fn forget_prepared(root: &Path) {
    let _ = fs::remove_file(root.join(PREPARED_FILE));
}

/// The installed engine's stamp, `None` when it is not there: `bin\7th.exe`, or
/// the native one beside it when that is what starts (its cache is another).
pub fn engine_stamp(root: &Path) -> Option<EngineStamp> {
    let hosted = root.join("bin/7th.exe");
    let meta = fs::metadata(if native_beside::expected(root) { native_beside::library(root) } else { hosted }).ok()?;
    let modified_unix = meta
        .modified()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    Some(EngineStamp {
        len: meta.len(),
        modified_unix,
    })
}

pub fn prepared_state(root: &Path) -> Option<Prepared> {
    let bytes = fs::read(root.join(PREPARED_FILE)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Records a finished preparation run for the installed engine.
pub fn record_prepared(root: &Path, started_unix: i64, listed: u32) -> Result<Prepared> {
    let engine = engine_stamp(root).context("bin\\7th.exe introuvable")?;
    let now = unix_now();
    let prepared = Prepared {
        at_unix: now,
        engine,
        listed,
        seconds: now.saturating_sub(started_unix).max(0) as u64,
    };
    fs::create_dir_all(root.join("logs"))?;
    fs::write(
        root.join(PREPARED_FILE),
        serde_json::to_vec_pretty(&prepared)?,
    )?;
    Ok(prepared)
}

/// How the cache stands for the installed engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheState {
    /// No engine binary to prepare for.
    NoEngine,
    /// Never prepared through the launcher.
    Never,
    /// Prepared for the engine that is installed.
    Fresh(Prepared),
    /// Prepared for an earlier engine binary: the next launch would translate and compile again.
    Stale(Prepared),
}

pub fn cache_state(engine: Option<&EngineStamp>, prepared: Option<&Prepared>) -> CacheState {
    match (engine, prepared) {
        (None, _) => CacheState::NoEngine,
        (Some(_), None) => CacheState::Never,
        (Some(engine), Some(p)) if p.engine == *engine => CacheState::Fresh(p.clone()),
        (Some(_), Some(p)) => CacheState::Stale(p.clone()),
    }
}

/// "il y a 3 min", "il y a 2 h", "il y a 5 j".
pub fn ago(now_unix: i64, then_unix: i64) -> String {
    let s = now_unix.saturating_sub(then_unix).max(0);
    if s < 60 {
        "à l'instant".into()
    } else if s < 3600 {
        format!("il y a {} min", s / 60)
    } else if s < 86_400 {
        format!("il y a {} h", s / 3600)
    } else {
        format!("il y a {} j", s / 86_400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_is_fresh_only_for_the_engine_it_was_prepared_for() {
        let a = EngineStamp {
            len: 10,
            modified_unix: 100,
        };
        let b = EngineStamp {
            len: 10,
            modified_unix: 200,
        };
        let p = Prepared {
            at_unix: 5,
            engine: a.clone(),
            listed: 7,
            seconds: 60,
        };
        assert_eq!(cache_state(None, Some(&p)), CacheState::NoEngine);
        assert_eq!(cache_state(Some(&a), None), CacheState::Never);
        assert_eq!(
            cache_state(Some(&a), Some(&p)),
            CacheState::Fresh(p.clone())
        );
        assert_eq!(
            cache_state(Some(&b), Some(&p)),
            CacheState::Stale(p.clone())
        );
        assert_eq!(ago(1000, 990), "à l'instant");
        assert_eq!(ago(1000, 1000 - 7 * 60), "il y a 7 min");
        assert_eq!(ago(1000 + 3 * 3600, 1000), "il y a 3 h");
        assert_eq!(ago(10 * 86_400, 0), "il y a 10 j");
    }

    #[test]
    fn a_zero_code_is_clean_and_a_cancel_wins_over_a_reason() {
        let dir = std::env::temp_dir().join(format!("7th-play-{}", std::process::id()));
        fs::create_dir_all(dir.join("logs")).unwrap();
        assert_eq!(outcome(&dir, 0, 0, false, "nvidia"), Outcome::Clean);
        assert_eq!(outcome(&dir, 3, 0, true, "nvidia"), Outcome::Canceled);
        fs::write(
            dir.join("logs/play.log.err"),
            "2026-01-01T00:00:00Z  INFO x\n2026-01-01T00:00:01Z ERROR boom\n",
        )
        .unwrap();
        assert!(
            matches!(outcome(&dir, 3, 0, false, "nvidia"), Outcome::Failed(s) if s.contains("boom"))
        );
        fs::write(
            dir.join("logs/session.json"),
            r#"{"start": 100, "exit_code": 3, "spawn_failed": false}"#,
        )
        .unwrap();
        assert!(matches!(
            outcome(&dir, 3, 90, false, "nvidia"),
            Outcome::Crash(_)
        ));
        let _ = fs::remove_dir_all(&dir);
    }
}
