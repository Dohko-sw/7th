//! A pad outside the pages: its D-pad's left does what the key that uses things does, and once one
//! of our panels is open the D-pad, A and B move through it as the arrows, Enter and Escape do.
//!
//! What a button did for us stays ours until it is let go: the game sees neither the press that
//! closed a panel nor the one that went through a door.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::menu::vk;

/// The title's bits for a pad's buttons.
pub const A: u32 = 0x4;
pub const B: u32 = 0x8;
pub const UP: u32 = 0x40;
pub const DOWN: u32 = 0x80;
pub const LEFT: u32 = 0x100;
pub const RIGHT: u32 = 0x200;

/// The D-pad as keys, by Windows' own numbers for a pad's buttons: a keyboard has none of them.
/// It uses things, does the other thing offered beside, opens to who rings and does not.
pub(crate) const USE: u8 = 0xCD;
pub(crate) const OTHER: u8 = 0xCE;
pub(crate) const YES: u8 = 0xCB;
pub(crate) const NO: u8 = 0xCC;
const CROSS: [(u32, u8); 4] = [(LEFT, USE), (RIGHT, OTHER), (UP, YES), (DOWN, NO)];
const PANEL: [(u32, u8); 6] =
    [(UP, vk::UP), (DOWN, vk::DOWN), (LEFT, vk::LEFT), (RIGHT, vk::RIGHT), (A, vk::ENTER), (B, vk::ESCAPE)];
const PANEL_BITS: u32 = UP | DOWN | LEFT | RIGHT | A | B;

/// What the player holds, for the names of the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Held {
    #[default]
    Keys,
    Pad,
    PlayStation,
}

/// Another device must have been the last one for this long: a hand laid on the other changes nothing.
const STAYS_MS: u64 = 400;

#[derive(Debug)]
pub(crate) struct Hands {
    held: u32,
    /// Pressed in a panel, and not let go since.
    panel: u32,
    /// Used for something offered, and not let go since.
    used: u32,
    device: Held,
    other_since: Option<u64>,
}

impl Hands {
    pub const fn new() -> Hands {
        Hands { held: 0, panel: 0, used: 0, device: Held::Keys, other_since: None }
    }

    /// The device to show buttons of.
    pub fn device(&mut self, last: Held, now: u64) -> Held {
        if last == self.device {
            self.other_since = None;
        } else if now.saturating_sub(*self.other_since.get_or_insert(now)) >= STAYS_MS {
            (self.device, self.other_since) = (last, None);
        }
        self.device
    }

    /// The buttons held, as keys. `open`: a panel of ours has them.
    pub fn keys(&mut self, held: u32, open: bool) -> Vec<u8> {
        let fresh = held & !std::mem::replace(&mut self.held, held);
        self.panel &= held;
        self.used &= held;
        if open {
            self.panel |= fresh & PANEL_BITS;
        }
        let of = |all: &[(u32, u8)], bits: u32| all.iter().filter(|b| b.0 & bits != 0).map(|b| b.1).collect::<Vec<_>>();
        let mut keys = of(&PANEL, self.panel);
        if !open {
            keys.extend(of(&CROSS, held & !self.panel));
        }
        keys
    }

    /// A page of ours just closed: what is held was pressed there.
    pub fn page_closed(&mut self) {
        self.panel |= self.held & PANEL_BITS;
    }

    /// The buttons the game does not get. `offered`: those that would do something of ours now.
    pub fn ours(&mut self, open: bool, offered: u32) -> u32 {
        self.used |= self.held & offered;
        self.panel | self.used | if open { PANEL_BITS } else { 0 }
    }
}

static DEVICE: AtomicU8 = AtomicU8::new(0);

pub(crate) fn show(device: Held) {
    DEVICE.store(device as u8, Ordering::Relaxed);
}

pub(crate) fn shown() -> Held {
    match DEVICE.load(Ordering::Relaxed) {
        1 => Held::Pad,
        2 => Held::PlayStation,
        _ => Held::Keys,
    }
}

/// The name of a key of our panels on what the player holds.
pub(crate) fn named(key: &str, device: Held) -> &str {
    match (key, device) {
        ("Entrée", Held::Pad) => "A",
        ("Entrée", Held::PlayStation) => "Croix",
        ("Échap" | "Retour", Held::Pad) => "B",
        ("Échap" | "Retour", Held::PlayStation) => "Rond",
        _ => key,
    }
}

/// Which way of the D-pad a key is: right and down, from its middle.
pub(crate) fn way(key: u8) -> Option<[f32; 2]> {
    match key {
        USE => Some([-1.0, 0.0]),
        OTHER => Some([1.0, 0.0]),
        YES => Some([0.0, -1.0]),
        NO => Some([0.0, 1.0]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_uses_things_and_is_the_games_when_nothing_is_offered() {
        let mut h = Hands::new();
        assert_eq!(h.keys(LEFT, false), [USE]);
        assert_eq!(h.ours(false, 0), 0, "nothing offered");
        h.keys(0, false);
        assert_eq!(h.keys(LEFT | A, false), [USE], "A is the game's");
        assert_eq!(h.ours(false, LEFT), LEFT);
        // Through the door: nothing is offered any more, and it is still held.
        assert_eq!(h.keys(LEFT | A, false), [USE]);
        assert_eq!(h.ours(false, 0), LEFT);
        h.keys(A, false);
        assert_eq!(h.ours(false, 0), 0);
        h.keys(LEFT, false);
        assert_eq!(h.ours(false, 0), 0, "a new press");
    }

    #[test]
    fn a_panel_is_moved_through_and_the_press_that_opened_it_moves_nothing() {
        let mut h = Hands::new();
        h.keys(LEFT, false);
        h.ours(false, LEFT);
        assert!(h.keys(LEFT, true).is_empty(), "still held from the opening");
        assert_eq!(h.ours(true, 0), PANEL_BITS);
        assert_eq!(h.keys(DOWN, true), [vk::DOWN]);
        assert_eq!(h.keys(DOWN, true), [vk::DOWN], "held, for what repeats");
        assert_eq!(h.keys(A, true), [vk::ENTER]);
        assert_eq!(h.keys(B, true), [vk::ESCAPE]);
        // It closed on that press.
        assert_eq!(h.keys(B, false), [vk::ESCAPE]);
        assert_eq!(h.ours(false, 0), B, "the game sees no B");
        assert!(h.keys(0, false).is_empty());
        h.keys(B, false);
        assert_eq!(h.ours(false, 0), 0);
    }

    #[test]
    fn a_direction_pressed_in_a_panel_uses_nothing_once_it_closed() {
        let mut h = Hands::new();
        h.keys(0, true);
        h.keys(LEFT, true);
        assert_eq!(h.keys(LEFT, false), [vk::LEFT]);
    }

    #[test]
    fn the_button_that_closed_a_page_is_not_the_games() {
        let mut h = Hands::new();
        h.keys(B, false);
        h.page_closed();
        assert_eq!(h.ours(false, 0), B);
        h.keys(0, false);
        h.keys(B, false);
        assert_eq!(h.ours(false, 0), 0);
    }

    #[test]
    fn the_buttons_shown_follow_the_device_once_it_stays() {
        let mut h = Hands::new();
        assert_eq!(h.device(Held::Pad, 1_000), Held::Keys);
        assert_eq!(h.device(Held::Keys, 1_200), Held::Keys);
        assert_eq!(h.device(Held::Pad, 1_300), Held::Keys);
        assert_eq!(h.device(Held::Pad, 1_600), Held::Keys);
        assert_eq!(h.device(Held::Pad, 1_700), Held::Pad);
        assert_eq!(h.device(Held::Keys, 1_800), Held::Pad);
        assert_eq!(named("Entrée", Held::Pad), "A");
        assert_eq!(named("Échap", Held::PlayStation), "Rond");
        assert_eq!(named("F5", Held::Pad), "F5");
        assert_eq!(named("Entrée", Held::Keys), "Entrée");
    }
}
