//! The launcher on the player's Discord profile (`docs/presence.md`). While the game runs it says
//! nothing: the game speaks for itself.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use larp_settings_core::toml::{LmbDoc, LmbValue};
use seventh_presence::Now;

const NOTHING: u8 = 0;
const HERE: u8 = 1;
const PREPARING: u8 = 2;

pub struct Presence(Arc<AtomicU8>);

impl Presence {
    pub fn start() -> Self {
        let state = Arc::new(AtomicU8::new(NOTHING));
        let seen = state.clone();
        seventh_presence::start(move || said(seen.load(Ordering::Relaxed)));
        Presence(state)
    }

    /// `run`: the game was started from here, and only to prepare the cache or not.
    pub fn set(&self, doc: &LmbDoc, run: Option<bool>) {
        self.0.store(state(wanted(doc), run), Ordering::Relaxed);
    }
}

/// The switch of the settings, on unless saved off.
fn wanted(doc: &LmbDoc) -> bool {
    doc.get("ui", "discord_presence").and_then(LmbValue::as_bool) != Some(false)
}

fn state(wanted: bool, run: Option<bool>) -> u8 {
    match run {
        _ if !wanted => NOTHING,
        None => HERE,
        Some(true) => PREPARING,
        Some(false) => NOTHING,
    }
}

fn said(state: u8) -> Option<Now> {
    match state {
        HERE => Some(Now::Launcher { preparing: false }),
        PREPARING => Some(Now::Launcher { preparing: true }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_leaves_the_place_to_the_game_and_obeys_the_switch() {
        assert_eq!(said(state(true, None)), Some(Now::Launcher { preparing: false }));
        assert_eq!(said(state(true, Some(true))), Some(Now::Launcher { preparing: true }));
        assert_eq!(said(state(true, Some(false))), None);
        for run in [None, Some(true), Some(false)] {
            assert_eq!(said(state(false, run)), None);
        }
    }
}
