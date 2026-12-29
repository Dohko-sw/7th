//! The photo of each character, for the launcher's online screen: taken in the character menu, once
//! somebody stands there dressed and still, by whoever the engine lends its camera
//! ([`set_camera`]). It stays on this machine (`LARP_ONLINE_PHOTOS`), one file for each character:
//! `<id>-<look>.png`, so that another look means another photo.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use seventh_proto::Look;

/// How long the person must have been there, dressed and still.
/// The game's eye gets used to a room's light in about a second.
const STILL_MS: u64 = 1_500;

/// Where the person is in the picture ([`crate::stage`]'s whole view), clear of the panel and of
/// the line under them: in heights of the picture, across from its middle and down from its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub centre: f32,
    pub width: f32,
    pub top: f32,
    pub bottom: f32,
}

/// How wide a character's photo is saved.
const WIDE: usize = 512;

pub const FRAME: Frame = Frame { centre: crate::stage::ASIDE * 16.0 / 9.0 * 0.5, width: 0.56, top: 0.09, bottom: 0.93 };

/// Asks for the photo; false: not now.
/// The number is the widest it may be, in pixels. A path in `.rgb` gets the bare picture: its
/// width and height, then three bytes a pixel.
pub type Camera = fn(&Path, Frame, usize) -> bool;
static CAMERA: OnceLock<Camera> = OnceLock::new();

pub fn set_camera(camera: Camera) {
    let _ = CAMERA.set(camera);
}

pub(crate) fn take(path: &Path) -> bool {
    take_as(path, FRAME, WIDE)
}

pub(crate) fn take_as(path: &Path, frame: Frame, most: usize) -> bool {
    CAMERA.get().is_some_and(|c| c(path, frame, most))
}

/// The same for the same look, on every machine.
fn key(look: &Look) -> u64 {
    // The 2: those taken outside, before there was a room for it, are taken again.
    look.encode().iter().chain(&[2]).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

#[derive(Debug, Default)]
pub struct Booth {
    dir: Option<PathBuf>,
    /// Who stands there, and since when nothing moved.
    posing: Option<((i64, u64), u64)>,
    done: Option<(i64, u64)>,
}

impl Booth {
    pub fn new(dir: Option<PathBuf>) -> Booth {
        Booth { dir, ..Booth::default() }
    }

    /// Every frame of the menu: `who` stands there to be photographed, or nobody (`None`: on the
    /// way, being dressed, turned, or looked at closely).
    pub fn step(&mut self, now: u64, who: Option<(i64, &Look)>, take: impl FnOnce(&Path) -> bool) {
        let Some(dir) = &self.dir else { return };
        let Some((id, look)) = who else {
            self.posing = None;
            return;
        };
        let what = (id, key(look));
        if self.done == Some(what) {
            return;
        }
        match self.posing {
            Some((w, since)) if w == what => {
                if now.saturating_sub(since) < STILL_MS {
                    return;
                }
            }
            _ => {
                self.posing = Some((what, now));
                return;
            }
        }
        let path = dir.join(format!("{id}-{:016x}.png", what.1));
        if path.exists() {
            self.done = Some(what);
        } else if take(&path) {
            tracing::info!("online: photo of character {id} taken");
            self.done = Some(what);
            forget(dir, id, &path);
        }
    }
}

/// The photos of `id` in another look.
fn forget(dir: &Path, id: i64, but: &Path) {
    let mine = format!("{id}-");
    for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = file.path();
        if path != but && file.file_name().to_string_lossy().starts_with(&mine) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_photo_for_each_look_of_a_character_once_still() {
        let dir = std::env::temp_dir().join(format!("7th-booth-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("12-0.png"), "another character").unwrap();
        let (a, b) = (Look::plain(5), Look::plain(6));
        let mut booth = Booth::new(Some(dir.clone()));
        let shoot = |booth: &mut Booth, at: u64, who| {
            let mut taken = false;
            booth.step(at, who, |p| {
                std::fs::write(p, "photo").unwrap();
                taken = true;
                true
            });
            taken
        };
        assert!(!shoot(&mut booth, 0, Some((1, &a))));
        assert!(!shoot(&mut booth, STILL_MS - 1, Some((1, &a))));
        assert!(!shoot(&mut booth, STILL_MS, None), "turned away: from the start again");
        assert!(!shoot(&mut booth, STILL_MS + 10, Some((1, &a))));
        assert!(shoot(&mut booth, 2 * STILL_MS + 10, Some((1, &a))));
        assert!(!shoot(&mut booth, 9 * STILL_MS, Some((1, &a))));
        // Another look takes the place of the first; the other character's stays.
        assert!(!shoot(&mut booth, 10 * STILL_MS, Some((1, &b))));
        assert!(shoot(&mut booth, 11 * STILL_MS, Some((1, &b))));
        let files = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(files, 2);
        // What is there already is not taken again by the next game.
        let mut booth = Booth::new(Some(dir.clone()));
        assert!(!shoot(&mut booth, 0, Some((1, &b))) && !shoot(&mut booth, STILL_MS, Some((1, &b))));
        // Without a folder, nothing.
        let mut booth = Booth::new(None);
        assert!(!shoot(&mut booth, 0, Some((1, &a))) && !shoot(&mut booth, STILL_MS, Some((1, &a))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_frame_holds_the_person_and_neither_the_panel_nor_the_line_under_them() {
        // On a 16:9 picture whose interface is 1080 high: the panel is 620 wide, the line under
        // the person starts 61 from the bottom.
        let left = 16.0 / 18.0 + FRAME.centre - FRAME.width * 0.5;
        assert!(left > 622.0 / 1080.0 && FRAME.bottom < 1.0 - 61.0 / 1080.0);
        assert!(16.0 / 18.0 + FRAME.centre + FRAME.width * 0.5 < 16.0 / 9.0);
    }
}
