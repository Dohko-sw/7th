//! What the engine's detours ask the client, from any thread, without a lock:
//!
//! - whether a script may start ([`refuses`], from `START_NEW_SCRIPT_WITH_NAME_HASH`): once the
//!   player was given the world, the story's scripts do not start again, so nothing has to be
//!   ended a second time and nothing takes the player back (the way of FasterMP's `roam.rs`,
//!   GPL-3.0). Open during every loading: the prologue is what brings a new game's world up;
//! - whether the game may stop its clock ([`holds_pause`]): the pause menu of one player must not
//!   freeze the world of the others (VI:MP's `pause_block`).

use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::Config;

/// Which scripts run online.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rule {
    pub kill: Vec<u32>,
    pub only_kept: bool,
    pub keep: Vec<u32>,
}

impl Rule {
    pub fn of(cfg: &Config) -> Rule {
        Rule { kill: cfg.kill.clone(), only_kept: cfg.only_kept, keep: cfg.keep.clone() }
    }

    /// The story's, never let run online.
    pub fn is_story(&self, hash: u32) -> bool {
        hash != crate::config::MAIN_SCRIPT && self.kill.contains(&hash)
    }

    /// Whether `hash` may run once the world is ours.
    pub fn allows(&self, hash: u32) -> bool {
        hash == crate::config::MAIN_SCRIPT
            || !self.kill.contains(&hash) && (!self.only_kept || self.keep.contains(&hash))
    }
}

static RULE: OnceLock<Rule> = OnceLock::new();
static CLOSED: AtomicBool = AtomicBool::new(false);
static HOLD_PAUSE: AtomicBool = AtomicBool::new(false);
static REFUSED: AtomicU32 = AtomicU32::new(0);
/// The scripts refused so far, each once: what the log names.
static NAMED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub(crate) fn set_rule(rule: Rule) {
    let _ = RULE.set(rule);
}

pub(crate) fn close(on: bool) {
    CLOSED.store(on, Ordering::Release);
}

/// Whether the world is the player's, the story's scripts kept out.
#[inline]
pub(crate) fn is_closed() -> bool {
    CLOSED.load(Ordering::Acquire)
}

/// Keeps the game's clock running, or lets the game stop it again.
pub fn hold_pause(on: bool) {
    HOLD_PAUSE.store(on, Ordering::Release);
}

/// The shops' starts said so far.
static SHOPS_SAID: AtomicU32 = AtomicU32::new(0);
const SHOPS_SAID_MOST: u32 = 40;

/// Whether `hash` was never named before.
fn first_named(hash: u32) -> bool {
    NAMED.try_lock().is_ok_and(|mut named| {
        let new = named.len() < 400 && !named.contains(&hash);
        if new {
            named.push(hash);
        }
        new
    })
}

/// Whether the script `hash` must not start now.
pub fn refuses(hash: u32) -> bool {
    if !CLOSED.load(Ordering::Acquire) {
        return false;
    }
    if RULE.get().is_none_or(|r| r.allows(hash)) {
        let shop = hash == crate::shops::WORLD_SHOPS && SHOPS_SAID.fetch_add(1, Ordering::Relaxed) < SHOPS_SAID_MOST;
        if first_named(hash) || shop {
            tracing::info!("online: script {hash:08x} started by the game");
        }
        return false;
    }
    let n = REFUSED.fetch_add(1, Ordering::Relaxed);
    // Each script once (a shop or an activity that does not work shows here what it lacks).
    let first = first_named(hash);
    if first || n % 500 == 0 {
        tracing::info!("online: script {hash:08x} not started: no story online ({} so far)", n + 1);
    }
    true
}

/// How many starts were refused.
pub fn refused() -> u32 {
    REFUSED.load(Ordering::Relaxed)
}

/// Whether the game's clock must not be stopped now.
#[inline]
pub fn holds_pause() -> bool {
    HOLD_PAUSE.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{MAIN_SCRIPT, STORY_SCRIPTS};

    fn rule(only: &str) -> Rule {
        Rule::of(&Config::from_values(Some("s:1"), Some("me"), None, None, None, None, Some(only), None).unwrap())
    }

    #[test]
    fn only_the_worlds_scripts_run_in_an_empty_world() {
        let r = rule("only");
        for h in [MAIN_SCRIPT, 0x71BD_9CF7, 0x9866_AF61, 0xE1B6_886F] {
            assert!(r.allows(h) && !r.is_story(h), "{h:08x}");
        }
        for h in STORY_SCRIPTS {
            assert!(!r.allows(h) && r.is_story(h));
        }
        assert!(!r.allows(0xE690_2700) && !r.is_story(0xE690_2700), "a helper of the prologue");
        let r = rule("");
        assert!(r.allows(0xE690_2700) && !r.allows(STORY_SCRIPTS[0]));
        // Whatever the settings say, the main script stays: the world stops without it.
        let r = Rule { kill: vec![MAIN_SCRIPT], ..Rule::default() };
        assert!(r.allows(MAIN_SCRIPT) && !r.is_story(MAIN_SCRIPT));
    }

    #[test]
    fn scripts_start_until_the_gate_closes() {
        set_rule(rule("only"));
        assert!(!refuses(STORY_SCRIPTS[0]), "the prologue brings the world up");
        use crate::solo::Story;
        assert!(!crate::solo::refuses(Story::Switch), "the story may switch its characters");
        close(true);
        assert!(refuses(STORY_SCRIPTS[0]) && refuses(0x1234) && !refuses(MAIN_SCRIPT));
        assert_eq!(refused(), 2);
        assert!([Story::Switch, Story::Profile, Story::Relationship].into_iter().all(crate::solo::refuses));
        // The game's scripts ask who the player is: one of its own two while the character's body
        // has no name, whoever the game names else.
        use crate::solo::{person_off, take_for, taken_for};
        take_for(7);
        assert_eq!((taken_for(0), taken_for(9)), (7, 9));
        person_off(true);
        assert_eq!(taken_for(0), 0, "switched off");
        person_off(false);
        close(false);
        assert_eq!(taken_for(0), 0, "the story asks for itself");
        take_for(0);
        assert!(!refuses(STORY_SCRIPTS[0]), "open again for the next loading");
        assert!(!crate::solo::refuses(Story::Profile));
    }
}
