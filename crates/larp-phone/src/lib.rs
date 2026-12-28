//! The online phone on the screen: a web page shown over the game's picture, in the game's own
//! window (WebView2 in its windowless mode, a DirectComposition visual above the swap chain). The
//! window keeps the keyboard and the mouse; the client hands the page what the player does.
//!
//! The page is a folder of files beside the engine and reaches nothing else: every request that is
//! not for one of its files is refused, and so are new windows, downloads and permissions. It talks
//! to the client by messages only, JSON both ways.
//!
//! The method comes from FasterMP (GPL-3.0, `crates/sixm-nui-host`). See CREDITS.md.

mod areas;
mod files;
mod keys;
#[cfg(windows)]
mod view;

use std::path::PathBuf;

pub use areas::Areas;
pub use keys::Key;

/// The part of the window the page has, from its bottom right corner, as shares of the height.
pub const WIDE: f32 = 0.40;
pub const HIGH: f32 = 0.74;

/// Where the page is in a window of this size: left, top, width, height.
pub fn place(window: (i32, i32)) -> (i32, i32, i32, i32) {
    let (w, h) = (window.0.max(1), window.1.max(1));
    let wide = ((h as f32 * WIDE).round() as i32).clamp(1, w);
    let high = ((h as f32 * HIGH).round() as i32).clamp(1, h);
    (w - wide, h - high, wide, high)
}

/// Which part of the window a page has. A window takes one page of each kind at a time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Place {
    /// The phone's corner ([`place`]).
    #[default]
    Corner,
    /// All of it, under the phone. The page is only given the pointer where it wants it
    /// ([`Phone::wants`]): it is clear elsewhere, over the game's picture.
    Full,
}

impl Place {
    /// Left, top, width, height, in a window of this size.
    pub fn of(self, window: (i32, i32)) -> (i32, i32, i32, i32) {
        match self {
            Place::Corner => place(window),
            Place::Full => (0, 0, window.0.max(1), window.1.max(1)),
        }
    }
}

/// What the client tells the page's thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Tell {
    /// The window's size.
    Window(i32, i32),
    /// On the screen or not. Off it the page still hears messages.
    Show(bool),
    /// The pointer, in the window's pixels, and its left button.
    Pointer { x: i32, y: i32, down: bool },
    /// The pointer is elsewhere.
    PointerGone,
    /// Wheel notches, away from the player positive.
    Wheel(i32),
    Key(Key, bool),
    Text(String),
    /// JSON for the page.
    Say(String),
    Stop,
}

/// What the page's thread says.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// JSON from the page.
    Said(String),
    /// The page is gone, and why; it does not come back by itself.
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct Setup {
    /// The game's window, of this process.
    pub window: isize,
    /// The page's folder, with its `index.html`.
    pub page: PathBuf,
    /// The browser's own files; each page has a folder of its own.
    pub profile: PathBuf,
    pub place: Place,
}

/// The page's thread.
#[cfg(windows)]
pub use view::Phone;

/// Only Windows has WebView2.
#[cfg(not(windows))]
pub struct Phone;

#[cfg(not(windows))]
impl Phone {
    pub fn start(_setup: Setup) -> Result<Phone, String> {
        Err("no phone page on this system".into())
    }

    pub fn tell(&self, _what: Tell) -> bool {
        false
    }

    pub fn heard(&self) -> Option<Heard> {
        None
    }

    pub fn wants(&self, _x: i32, _y: i32, _down: bool) -> bool {
        false
    }

    pub fn typing(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_stays_inside_the_window() {
        assert_eq!(place((1920, 1080)), (1488, 281, 432, 799));
        for size in [(1, 1), (0, 0), (300, 2160), (5120, 1440), (3840, 2160)] {
            let (x, y, w, h) = place(size);
            assert!(x >= 0 && y >= 0 && w > 0 && h > 0, "{size:?}");
            assert!(x + w <= size.0.max(1) && y + h <= size.1.max(1), "{size:?}");
            assert_eq!((Place::Corner.of(size), Place::Full.of(size)), ((x, y, w, h), (0, 0, size.0.max(1), size.1.max(1))));
        }
    }
}
