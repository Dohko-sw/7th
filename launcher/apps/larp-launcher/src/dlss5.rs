//! The file DLSS 5 Neural Rendering runs on, `nvngx_dlssnr.dll`. NVIDIA offers no download of
//! it: it comes with the games that use it. So it is looked for in the games installed on this
//! PC, and only one still signed by NVIDIA is taken. A copy changed to run on other cards, as
//! some packs have, is not: the engine and NVIDIA's own loader refuse it.
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};

const DLL: &str = "nvngx_dlssnr.dll";
/// Where the engine looks on every card while no build is named: on an RTX 50 nowhere else.
const PLACE: &str = "bin/dlssnr/standard";
/// Folders under a game's: an engine's plugin is some ten deep.
const DEEP: usize = 12;
/// A look through every game ends.
const MOST_ENTRIES: usize = 1_500_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// It was there already.
    Here,
    /// Copied from this game's folder.
    From(PathBuf),
    /// None on this PC that is signed by NVIDIA; how many are there that are not.
    Nowhere { changed: usize },
}

/// Checks the one in place or finds one and copies it. Takes seconds: not on the UI's thread.
pub fn ensure(root: &Path) -> Result<Found> {
    let homes = places();
    ensure_with(root, &homes, crate::nvidia::original, version)
}

/// Copies this one, picked by the player.
pub fn take(root: &Path, from: &Path) -> Result<Found> {
    crate::nvidia::original(from)?;
    put(root, from, crate::nvidia::original)?;
    Ok(Found::From(from.to_path_buf()))
}

fn ensure_with(
    root: &Path,
    homes: &[PathBuf],
    original: impl Fn(&Path) -> Result<()>,
    version: impl Fn(&Path) -> [u32; 4],
) -> Result<Found> {
    let here = root.join(PLACE).join(DLL);
    if here.is_file() && original(&here).is_ok() {
        return Ok(Found::Here);
    }
    let mut all = Vec::new();
    let mut left = MOST_ENTRIES;
    for home in homes {
        look(home, DEEP, &mut left, &mut all);
    }
    all.sort_by_key(|p| std::cmp::Reverse(version(p)));
    let Some(best) = all.iter().find(|p| original(p).is_ok()) else {
        return Ok(Found::Nowhere { changed: all.len() });
    };
    put(root, best, original)?;
    Ok(Found::From(best.clone()))
}

fn put(root: &Path, from: &Path, original: impl Fn(&Path) -> Result<()>) -> Result<()> {
    let dir = root.join(PLACE);
    fs::create_dir_all(&dir)?;
    let part = dir.join(format!("{DLL}.part"));
    let copied = fs::copy(from, &part).context("copy of nvngx_dlssnr.dll").and_then(|_| original(&part));
    if let Err(e) = copied.and_then(|()| Ok(fs::rename(&part, dir.join(DLL))?)) {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    ensure!(dir.join(DLL).is_file());
    Ok(())
}

fn look(dir: &Path, deep: usize, left: &mut usize, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        // A link's kind is neither: none is followed.
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && deep > 0 {
            look(&entry.path(), deep - 1, left, out);
        } else if kind.is_file() && entry.file_name().eq_ignore_ascii_case(DLL) {
            out.push(entry.path());
        }
    }
}

/// Where the shops put their games.
fn places() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = crate::discover::steam_libraries().into_iter().map(|l| l.join("steamapps/common")).collect();
    out.extend(crate::discover::xbox_roots());
    if let Some(data) = std::env::var_os("ProgramData") {
        let list = PathBuf::from(data).join("Epic/EpicGamesLauncher/Data/Manifests");
        for entry in fs::read_dir(list).into_iter().flatten().flatten() {
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            out.extend(epic_folder(&text));
        }
    }
    out.retain(|p| p.is_dir());
    out.sort();
    out.dedup();
    out
}

fn epic_folder(manifest: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(manifest).ok()?;
    let at = PathBuf::from(v.get("InstallLocation")?.as_str()?);
    at.is_absolute().then_some(at)
}

fn version(path: &Path) -> [u32; 4] {
    crate::native_preflight::file_version(path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_file(at: &Path, what: &str) -> PathBuf {
        fs::create_dir_all(at).unwrap();
        fs::write(at.join(DLL), what).unwrap();
        at.join(DLL)
    }

    /// "signed 9": signed, version 9.
    fn signed(p: &Path) -> Result<()> {
        ensure!(fs::read_to_string(p)?.starts_with("signed"));
        Ok(())
    }

    fn number(p: &Path) -> [u32; 4] {
        let text = fs::read_to_string(p).unwrap();
        [text.rsplit(' ').next().unwrap().parse().unwrap(), 0, 0, 0]
    }

    #[test]
    fn the_newest_signed_one_of_the_games_is_taken_and_a_changed_one_never() {
        let d = tempfile::tempdir().unwrap();
        let (root, games) = (d.path().join("7th"), d.path().join("games"));
        put_file(&games.join("old"), "signed 8");
        put_file(&games.join("pack"), "changed 11");
        let best = put_file(&games.join("new/Engine/Plugins/DLSS/Win64"), "signed 9");
        let all = [games.clone(), d.path().join("no such place")];
        assert_eq!(ensure_with(&root, &all, signed, number).unwrap(), Found::From(best));
        assert_eq!(fs::read_to_string(root.join(PLACE).join(DLL)).unwrap(), "signed 9");
        assert!(!root.join(PLACE).join("nvngx_dlssnr.dll.part").exists());
        assert_eq!(ensure_with(&root, &all, signed, number).unwrap(), Found::Here);
    }

    #[test]
    fn a_changed_one_in_place_gives_way_and_with_none_signed_nothing_is_copied() {
        let d = tempfile::tempdir().unwrap();
        let (root, games) = (d.path().join("7th"), d.path().join("games"));
        put_file(&root.join(PLACE), "changed 11");
        put_file(&games.join("pack"), "changed 11");
        let all = [games.clone()];
        assert_eq!(ensure_with(&root, &all, signed, number).unwrap(), Found::Nowhere { changed: 1 });
        assert_eq!(fs::read_to_string(root.join(PLACE).join(DLL)).unwrap(), "changed 11");
        put_file(&games.join("new"), "signed 9");
        assert!(matches!(ensure_with(&root, &all, signed, number).unwrap(), Found::From(_)));
        assert_eq!(fs::read_to_string(root.join(PLACE).join(DLL)).unwrap(), "signed 9");
        assert!(take(&root, &games.join("pack").join(DLL)).is_err(), "the real check");
    }

    #[test]
    fn an_epic_game_says_where_it_is() {
        assert_eq!(epic_folder(r#"{"InstallLocation":"C:\\Games\\One"}"#).is_some(), cfg!(windows));
        assert_eq!(epic_folder(r#"{"InstallLocation":"One"}"#), None);
        assert_eq!(epic_folder("no"), None);
    }

    /// `cargo test -p larp-launcher dlss5 -- --ignored`: the games of this PC.
    #[test]
    #[ignore]
    fn on_this_pc() {
        let d = tempfile::tempdir().unwrap();
        let begin = std::time::Instant::now();
        println!("{:?} in {:?}", ensure(d.path()).unwrap(), begin.elapsed());
        println!("{:?}", ensure(d.path()).unwrap());
    }
}
