//! The photos on this machine: a file for each object in a folder of the online data, and an empty
//! one for what the game does not have. A thread of its own reads, cuts and writes them.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::OnceLock;

use seventh_house::page::Picture;
use seventh_house::{catalogue, vehicles};
use seventh_proto::goods::{self, Good};

use super::super::jpeg;
use super::room::{self, Sight};
use super::set::{self, Cut, Seen};
use crate::photo::Frame;

/// What the photos are of: the catalogue's objects, the dealer's vehicles, or what the shops sell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Pieces,
    Cars,
    Goods,
}

impl Kind {
    /// The way they are made.
    pub fn made(self) -> i64 {
        match self {
            Kind::Pieces => set::MADE,
            Kind::Cars => vehicles::PHOTOS,
            Kind::Goods => goods::PHOTOS,
        }
    }

    /// Whether such a photo has this key: none is of both.
    pub fn knows(self, key: u64) -> bool {
        match self {
            // Of ours the pictures are drawn, without the game and for no one to share.
            Kind::Pieces => catalogue::find(key).is_some() && !seventh_house::made::is_ours(key),
            Kind::Cars => vehicles::photo_of(key).is_some(),
            Kind::Goods => Good::of(key).is_some(),
        }
    }

    /// Whether it comes from the server before anyone looks at it: not the clothes, which are
    /// thousands.
    pub fn comes_first(self, key: u64) -> bool {
        self != Kind::Goods || !matches!(Good::of(key), Some(Good::Piece(_)))
    }

    /// For the log.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pieces => "objects",
            Kind::Cars => "vehicles",
            Kind::Goods => "goods",
        }
    }

    /// The folder, under the online data, with the way they are made after it: photos taken another
    /// way go in one of another number, and those before are taken again.
    fn folder(self) -> String {
        let name = match self {
            Kind::Pieces => "home-pictures",
            Kind::Cars => "vehicle-pictures",
            Kind::Goods => "shop-pictures",
        };
        format!("{name}-{}", self.made())
    }
}

const PHOTO: &str = "jpg";
const NONE: &str = "none";

static DATA: OnceLock<PathBuf> = OnceLock::new();

/// The online data's folder, before the client is installed. Without it no photo is taken.
pub fn keep_in(data: &Path) {
    let _ = DATA.set(data.to_path_buf());
}

pub(super) fn folder(kind: Kind) -> Option<PathBuf> {
    data().map(|data| data.join(kind.folder()))
}

pub(in super::super) fn data() -> Option<&'static Path> {
    DATA.get().map(PathBuf::as_path)
}

/// What is to be seen in a picture.
pub(super) enum Shown {
    Pieces(Vec<Cut>),
    /// One thing alone in the white room.
    One(Sight),
}

pub(super) enum Errand {
    /// What there is.
    List,
    Read(Vec<u64>),
    /// For our own menus ([`larp_ui::pictures`]).
    Show(u64),
    /// Cuts the engine's picture and keeps the photos. The picture goes.
    /// `strict`: one too bright is to be taken again.
    Develop { picture: PathBuf, frame: Frame, shown: Shown, strict: bool },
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
    /// Whether the menus have it.
    Shown { key: u64, there: bool },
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
        Album::of(dir, Kind::Pieces)
    }

    pub fn of(dir: PathBuf, kind: Kind) -> Option<Album> {
        let (to, errands) = channel();
        let (say, from) = channel();
        let work = move || {
            for e in errands {
                let word = match e {
                    Errand::List => list(&dir, kind),
                    Errand::Read(keys) => Word::Read(keys.into_iter().filter_map(|k| read(&dir, k)).collect()),
                    Errand::Show(key) => Word::Shown { key, there: show(&dir, key) },
                    Errand::Develop { picture, frame, shown, strict } => develop(&dir, &picture, frame, &shown, strict),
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

fn list(dir: &Path, kind_of: Kind) -> Word {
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
        let Some(key) = key.filter(|k| kind_of.knows(*k)) else { continue };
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

/// Laid out as the menus' photos are.
fn show(dir: &Path, key: u64) -> bool {
    let Some((rgb, w, h)) = whole(dir, key).and_then(|j| jpeg::decode(&j, room::WIDE * room::TALL)) else { return false };
    larp_ui::pictures::put(key, &fitted(&rgb, w, h, larp_ui::pictures::WIDE, larp_ui::pictures::TALL))
}

/// Stretched to another size, each point the mean of those it covers.
fn fitted(rgb: &[u8], w: usize, h: usize, to_w: usize, to_h: usize) -> Vec<u8> {
    const N: usize = 3;
    let mut out = Vec::with_capacity(to_w * to_h * 4);
    for i in 0..to_w * to_h {
        let mut of = [0usize; 3];
        for s in 0..N * N {
            let at = |v: usize, s: usize, n: usize, to: usize| ((v * N + s) * 2 + 1) * n / (to * N * 2);
            let from = at(i / to_w, s / N, h, to_h) * w + at(i % to_w, s % N, w, to_w);
            (0..3).for_each(|c| of[c] += usize::from(rgb[from * 3 + c]));
        }
        out.extend(of.map(|v| (v / (N * N)) as u8));
        out.push(255);
    }
    out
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

fn develop(dir: &Path, picture: &Path, frame: Frame, shown: &Shown, strict: bool) -> Word {
    let raw = std::fs::read(picture);
    let _ = std::fs::remove_file(picture);
    let done = raw.map_err(|e| e.to_string()).and_then(|raw| {
        let done = match shown {
            Shown::Pieces(cuts) => set::develop(&raw, frame, cuts, strict),
            Shown::One(sight) => room::develop(&raw, frame, sight, strict),
        };
        done.map_err(String::from)
    });
    let cut = match done {
        Ok(c) => c,
        Err(why) => return Word::Failed(why),
    };
    let keys: Vec<u64> = match shown {
        Shown::Pieces(cuts) => cuts.iter().map(|c| c.key).collect(),
        Shown::One(sight) => vec![sight.key],
    };
    match shown {
        Shown::Pieces(cuts) => tracing::info!("online: homes: a picture of {} objects: {}", cuts.len(), cut.says),
        Shown::One(sight) => tracing::info!("online: homes: a picture of {:016x}: {}", sight.key, cut.says),
    }
    if let Some(why) = cut.blank {
        return Word::Blank { keys, why };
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
