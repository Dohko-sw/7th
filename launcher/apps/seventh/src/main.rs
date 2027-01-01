//! 7th launcher: the private fork's launcher, a new interface on the
//! `larp-launcher` library. See `docs/7th-launcher.md`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod advice;
mod app;
mod assets;
mod bench;
mod dlss5;
mod emblem;
mod home;
mod keys;
mod logs;
mod mods;
mod online;
mod pack;
mod perf;
mod play;
mod presence;
mod settings;
mod settings_text;
mod setup;
#[cfg(debug_assertions)]
mod shot;
mod signin;
mod single;
mod theme;
mod tools;
mod update;
mod widgets;
mod world;

use anyhow::{Context, Result, bail};
use larp_launcher::{
    discover,
    launch::{self, OnlineLaunch},
};
use std::{env, path::Path, process::ExitCode};

/// The owner's own install (`--features online`): its engine always has the
/// online mode. Elsewhere the player adds its files from the launcher (`pack`).
pub const PRIVATE: bool = cfg!(feature = "online");

#[derive(Debug, PartialEq, Eq)]
enum Cli {
    Window,
    HardwareJson,
    Play {
        hardware: Option<String>,
        profile: Option<String>,
        force_v3: bool,
        /// `--online <json>`: an `OnlineLaunch`, the online panel's handoff.
        online: Option<OnlineLaunch>,
        /// `--preload`: a cache preparation run, the engine leaves before any input.
        preload: bool,
        /// `--bench`: a benchmark launch, `LARP_BENCH_START=1` in the plan.
        bench: bool,
    },
}

fn parse_cli(args: &[&str]) -> Result<Cli> {
    if args.is_empty() {
        return Ok(Cli::Window);
    }
    if args == ["--hardware-json"] {
        return Ok(Cli::HardwareJson);
    }
    let mut play = false;
    let mut hardware = None;
    let mut profile = None;
    let mut force_v3 = false;
    let mut online = None;
    let mut preload = false;
    let mut bench = false;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--play" => play = true,
            "--force-v3" => force_v3 = true,
            "--preload" => preload = true,
            "--bench" => bench = true,
            "--hardware" => {
                i += 1;
                hardware = Some(
                    args.get(i)
                        .context("expected JSON after --hardware")?
                        .to_string(),
                );
            }
            "--profile" => {
                i += 1;
                profile = Some(
                    args.get(i)
                        .context("expected a name after --profile")?
                        .to_string(),
                );
            }
            "--online" => {
                i += 1;
                let json = args.get(i).context("expected JSON after --online")?;
                online = Some(serde_json::from_str::<OnlineLaunch>(json).context("--online JSON")?);
            }
            other => bail!("unexpected argument '{other}'"),
        }
        i += 1;
    }
    if !play {
        bail!(
            "expected --play [--profile NAME] [--hardware JSON] [--force-v3] [--online JSON] [--preload] [--bench], or --hardware-json"
        );
    }
    Ok(Cli::Play {
        hardware,
        profile,
        force_v3,
        online,
        preload,
        bench,
    })
}

fn online_allowed(asked: bool, installed: bool) -> Result<()> {
    if asked && !installed {
        bail!("Active d'abord le mode en ligne, dans l'onglet En ligne du launcher.");
    }
    Ok(())
}

fn run() -> Result<()> {
    let exe = env::current_exe()?;
    let root = exe.parent().context("launcher path")?.to_path_buf();
    let owned: Vec<String> = env::args().skip(1).collect();
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    // The copy of the launcher that finishes an interrupted update.
    #[cfg(windows)]
    if let ["--finish-update", pid] = refs.as_slice() {
        return larp_launcher::updater::finish_after_exit(&root, pid.parse()?);
    }
    match parse_cli(&refs)? {
        Cli::HardwareJson => {
            println!("{}", serde_json::to_string(&discover::hardware())?);
            Ok(())
        }
        Cli::Play {
            hardware,
            profile,
            force_v3,
            online,
            preload,
            bench,
        } => {
            online_allowed(online.is_some(), online.is_some() && pack::state(&root) == pack::State::On)?;
            let code = launch::play_with_flags(
                &root,
                hardware.as_deref(),
                profile.as_deref(),
                force_v3,
                online.as_ref(),
                preload,
                bench,
            )?;
            std::process::exit(code)
        }
        Cli::Window => {
            single::wait_for_replaced();
            // One window at a time: a second launcher brings the first one
            // forward and quits.
            let Some(_slot) = single::claim()? else {
                return Ok(());
            };
            // An update cut short is finished or undone before anything reads the files.
            if larp_launcher::updater::resume_update(&root)? {
                return Ok(());
            }
            app::run(root)
        }
    }
}

fn report(root: &Path, message: &str) {
    let _ = launch::log_failure(root, message);
    #[cfg(windows)]
    if env::var_os("LMB_LAUNCHER_PARENT").is_none() {
        let _ = rfd::MessageDialog::new()
            .set_title("7th")
            .set_level(rfd::MessageLevel::Error)
            .set_description(message)
            .show();
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:#}");
            let playing = env::args_os().nth(1).is_some_and(|a| a == "--play");
            let message = if playing {
                format!("Le jeu n'a pas pu démarrer.\n\n{e:#}\n\nVoir logs\\play.log.err.")
            } else {
                format!("7th launcher n'a pas pu s'ouvrir.\n\n{e:#}")
            };
            if let Ok(path) = env::current_exe()
                && let Some(root) = path.parent()
            {
                report(root, &message);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cli_knows_the_three_entry_points() {
        assert_eq!(parse_cli(&[]).unwrap(), Cli::Window);
        assert_eq!(parse_cli(&["--hardware-json"]).unwrap(), Cli::HardwareJson);
        assert_eq!(
            parse_cli(&["--play", "--hardware", "{}", "--force-v3"]).unwrap(),
            Cli::Play {
                hardware: Some("{}".into()),
                profile: None,
                force_v3: true,
                online: None,
                preload: false,
                bench: false
            }
        );
        assert_eq!(
            parse_cli(&["--profile", "PS5 Pro", "--play"]).unwrap(),
            Cli::Play {
                hardware: None,
                profile: Some("PS5 Pro".into()),
                force_v3: false,
                online: None,
                preload: false,
                bench: false
            }
        );
        let online = OnlineLaunch {
            server: "play.example.net:7790".into(),
            token_hex: "ab".repeat(32),
            data_dir: std::path::PathBuf::from(r"C:\7th\data-online"),
            fresh: true,
            character: 0,
        };
        let json = serde_json::to_string(&online).unwrap();
        assert_eq!(
            parse_cli(&["--play", "--online", &json]).unwrap(),
            Cli::Play {
                hardware: None,
                profile: None,
                force_v3: false,
                online: Some(online),
                preload: false,
                bench: false
            }
        );
        assert_eq!(
            parse_cli(&["--play", "--preload", "--hardware", "{}"]).unwrap(),
            Cli::Play {
                hardware: Some("{}".into()),
                profile: None,
                force_v3: false,
                online: None,
                preload: true,
                bench: false
            }
        );
        assert_eq!(
            parse_cli(&["--play", "--bench", "--hardware", "{}"]).unwrap(),
            Cli::Play {
                hardware: Some("{}".into()),
                profile: None,
                force_v3: false,
                online: None,
                preload: false,
                bench: true
            }
        );
        // A build without the online mode refuses the launch, whatever lmb.toml says.
        assert!(online_allowed(true, false).is_err());
        assert!(online_allowed(true, true).is_ok() && online_allowed(false, false).is_ok());
        assert!(parse_cli(&["--play", "--online"]).is_err());
        assert!(parse_cli(&["--play", "--online", "{not json"]).is_err());
        assert!(parse_cli(&["--hardware", "{}"]).is_err());
        assert!(parse_cli(&["--bogus"]).is_err());
        assert!(parse_cli(&["--play", "--hardware"]).is_err());
    }
}
