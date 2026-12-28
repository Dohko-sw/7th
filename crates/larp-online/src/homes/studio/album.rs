//! The photos on this machine: a file for each object in a folder of the online data, and an empty
//! one for what the game does not have. A thread of its own reads, cuts and writes them.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::OnceLock;

use seventh_house::catalogue;
use seventh_house::page::Picture;

use super::set::{self, Cut, Seen};
use crate::photo::Frame;

/// The folder, under the online data, with [`set::MADE`] after it: photos taken another way go in one
/// of another number, and those before are taken again.
const FOLDER: &str = "home-pictures-";
const PHOTO: &str = "jpg";
const NONE: &str = "none";

static DATA: OnceLock<PathBuf> = OnceLock::new();

/// The online data's folder, before the client is installed. Without it no photo is taken.
pub fn keep_in(data: &Path) {
    let _ = DATA.set(data.join(format!("{FOLDER}{}", set::MADE)));
}

pub(super) fn folder() -> Option<PathBuf> {
    DATA.get().cloned()
}

pub(super) enum Errand {
    /// What there is.
    List,
    Read(Vec<u64>),
    /// Cuts the engine's picture and keeps the photos. The picture goes.
    /// `strict`: one too bright is to be taken again.
    Develop { picture: PathBuf, frame: Frame, cuts: Vec<Cut>, strict: bool },
    /// One for the server.
    Bytes(u64),
    /// One of the server's.
    Keep { key: u64, jpeg: Vec<u8> },
    /// The game does not have these.
    Missing(Vec<u64>),
}

pub(super) enum Word {
    Listed { have: HashSet<u64>, none: HashSet<u64> },
    Read(Vec<Picture>),
    /// Kept: what is new in the folder, and those of the picture that were not to be seen in it or
    /// were too bright.
    Kept { new: Vec<Picture>, unseen: Vec<u64>, burnt: Vec<u64> },
    /// Nothing of this picture is to be seen, and why.
    Blank { keys: Vec<u64>, why: &'static str },
    Bytes { key: u64, jpeg: Option<Vec<u8>> },
    Came(Picture),
    Failed(String),
}

pub(super) struct Album {
    to: Sender<Errand>,
    from: Receiver<Word>,
}

impl Album {
    /// `None`: its thread did not start.
    pub fn open(dir: PathBuf) -> Option<Album> {
        let (to, errands) = channel();
        let (say, from) = channel();
        let work = move || {
            for e in errands {
                let word = match e {
                    Errand::List => list(&dir),
                    Errand::Read(keys) => Word::Read(keys.into_iter().filter_map(|k| read(&dir, k)).collect()),
                    Errand::Develop { picture, frame, cuts, strict } => develop(&dir, &picture, frame, &cuts, strict),
                    Errand::Bytes(key) => Word::Bytes { key, jpeg: whole(&dir, key) },
                    Errand::Keep { key, jpeg } => match keep(&dir, key, &jpeg) {
                        Ok(p) => Word::Came(p),
                        Err(why) => {
                            tracing::warn!("online: homes: {why}");
                            continue;
                        }
                    },
                    Errand::Missing(keys) => missing(&dir, keys),
                };
                if say.send(word).is_err() {
                    return;
                }
            }
        };
        std::thread::Builder::new().name("home-pictures".into()).spawn(work).ok()?;
        Some(Album { to, from })
    }

    pub fn ask(&self, e: Errand) {
        let _ = self.to.send(e);
    }

    pub fn word(&self) -> Option<Word> {
        self.from.try_recv().ok()
    }
}

fn file(dir: &Path, key: u64, kind: &str) -> PathBuf {
    dir.join(format!("{key:016x}.{kind}"))
}

fn list(dir: &Path) -> Word {
    let (mut have, mut none) = (HashSet::new(), HashSet::new());
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = f.path();
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        if kind == "part" {
            // The game was closed while it was written.
            let _ = std::fs::remove_file(&path);
            continue;
        }
        let key = path.file_stem().and_then(|s| s.to_str()).and_then(|s| u64::from_str_radix(s, 16).ok());
        let Some(key) = key.filter(|k| catalogue::find(*k).is_some()) else { continue };
        match kind {
            // The machine may have stopped before its bytes were on the disk: taken again.
            PHOTO => f.metadata().is_ok_and(|m| m.len() > 200) && have.insert(key),
            NONE => none.insert(key),
            _ => false,
        };
    }
    none.retain(|k| !have.contains(k));
    Word::Listed { have, none }
}

fn whole(dir: &Path, key: u64) -> Option<Vec<u8>> {
    std::fs::read(file(dir, key, PHOTO)).ok().filter(|j| j.starts_with(&[0xFF, 0xD8]))
}

fn read(dir: &Path, key: u64) -> Option<Picture> {
    Some(Picture { key, picture: Some(super::super::url(&whole(dir, key)?)) })
}

fn keep(dir: &Path, key: u64, jpeg: &[u8]) -> Result<Picture, String> {
    std::fs::create_dir_all(dir)
        .and_then(|()| write(&file(dir, key, PHOTO), jpeg))
        .map_err(|e| format!("les photos ne peuvent pas être gardées ({e})"))?;
    let _ = std::fs::remove_file(file(dir, key, NONE));
    Ok(Picture { key, picture: Some(super::super::url(jpeg)) })
}

/// Whole or not at all, whatever happens meanwhile.
fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    let mut f = std::fs::File::create(&part)?;
    f.write_all(bytes)?;
    drop(f);
    std::fs::rename(&part, path)
}

fn develop(dir: &Path, picture: &Path, frame: Frame, cuts: &[Cut], strict: bool) -> Word {
    let raw = std::fs::read(picture);
    let _ = std::fs::remove_file(picture);
    let cut = match raw.map_err(|e| e.to_string()).and_then(|raw| set::develop(&raw, frame, cuts, strict).map_err(String::from)) {
        Ok(c) => c,
        Err(why) => return Word::Failed(why),
    };
    tracing::info!("online: homes: a picture of {} objects: {}", cuts.len(), cut.says);
    if let Some(why) = cut.blank {
        return Word::Blank { keys: cuts.iter().map(|c| c.key).collect(), why };
    }
    let (mut new, mut unseen, mut burnt) = (Vec::new(), Vec::new(), Vec::new());
    for (key, photo) in cut.photos {
        match photo {
            Seen::Photo(jpeg) => match keep(dir, key, &jpeg) {
                Ok(p) => new.push(p),
                Err(why) => return Word::Failed(why),
            },
            Seen::Nothing => unseen.push(key),
            Seen::Burnt => burnt.push(key),
        }
    }
    Word::Kept { new, unseen, burnt }
}

fn missing(dir: &Path, keys: Vec<u64>) -> Word {
    for key in &keys {
        if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| write(&file(dir, *key, NONE), &[])) {
            return Word::Failed(format!("les photos ne peuvent pas être gardées ({e})"));
        }
    }
    Word::Kept { new: keys.into_iter().map(|key| Picture { key, picture: None }).collect(), unseen: Vec::new(), burnt: Vec::new() }
}
