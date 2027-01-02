//! What the hands may do in a place that is robbed, without a bag: nothing of it. Each thing the
//! game offers to do with something near (break a glass case, take what is in it, open a till) is one
//! of its "player actions", in one pool. While the player is in such a place with nothing to put it
//! in, those are paused, so that no case is broken and no jewel leaves it, and the button they are
//! all on is kept from the game too.
//!
//! The pool, where an action has its name, its inputs and its flags, and the two flags that pause
//! one are VI:MP's (GPL-3.0, `client/native_interactions.cpp`), seen there in the game. The button
//! is FasterMP's (GPL-3.0, `mods/sixm/src/control_actions.rs`). Build 1.0.2.1 only: the function
//! that reads the pool there is compared first, and without it only the button is kept.

use std::collections::HashSet;

use larp_weather::game::read;

use crate::clothes::Held;
use crate::engine::{same, write_u32};

/// The button of the game's own actions: pick up, open, take.
pub(crate) const BUTTON: u32 = 0xF2BB_78BB;
const POOL: usize = 0x0A9B_3F48;
/// What puts an action's words, compared for the build.
const WORDS: (usize, &[u8]) = (0x020F_48D0, &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x89, 0xD3]);
const NAME: usize = 0x24;
const FLAGS: usize = 0x8C;
const HANDLE: usize = 0x248;
const INPUTS: usize = 0x2E8;
/// Inhibited, and paused.
const PAUSED: u32 = 1 << 5 | 1 << 28;
const EVERY_MS: u64 = 50;
/// Each sort of action is described once in the log, so many at most.
const SAID_MOST: usize = 60;

/// One we paused: where, which it was, and the flags that were not on before.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stopped {
    at: usize,
    handle: i32,
    bits: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Grasp {
    base: Option<usize>,
    next: u64,
    stopped: Vec<Stopped>,
    said: HashSet<u32>,
}

/// The pool's first action, how far apart they are, and how many there is room for.
fn pool(at: usize) -> Option<(usize, usize, usize)> {
    let pool = read::<usize>(at).filter(|&p| p != 0)?;
    let (first, apart, n) = (read::<usize>(pool)?, read::<u32>(pool + 8)? as usize, read::<u32>(pool + 12)? as usize);
    (first != 0 && (0x300..=0x2000).contains(&apart) && (1..=32_768).contains(&n)).then_some((first, apart, n))
}

impl Grasp {
    pub(crate) fn at(base: usize) -> Grasp {
        let known = same(base + WORDS.0, WORDS.1);
        if !known {
            tracing::warn!("online: the game's own actions are not where they should be: only their button is kept");
        }
        Grasp { base: known.then_some(base), ..Grasp::default() }
    }

    /// Once a frame: `on`, nothing can be taken here.
    pub(crate) fn step(&mut self, now: u64, on: bool) {
        let Some(base) = self.base else { return };
        if !on && self.stopped.is_empty() || on && now < self.next {
            return;
        }
        self.next = now + EVERY_MS;
        let Some(_held) = Held::take(base) else { return };
        if on { self.pause(base + POOL) } else { self.release() }
    }

    fn pause(&mut self, at: usize) {
        let Some((first, apart, n)) = pool(at) else { return };
        for at in (0..n).map(|i| first + i * apart) {
            let (Some(name), Some(flags)) = (read::<u32>(at + NAME).filter(|&n| n != 0), read::<u32>(at + FLAGS)) else { continue };
            let bits = PAUSED & !flags;
            let Some(handle) = read::<i32>(at + HANDLE).filter(|&h| h > 0 && bits != 0) else { continue };
            if !write_u32(at + FLAGS, flags | bits) {
                continue;
            }
            match self.stopped.iter_mut().find(|s| s.at == at) {
                Some(s) if s.handle == handle => s.bits |= bits,
                Some(s) => *s = Stopped { at, handle, bits },
                None => self.stopped.push(Stopped { at, handle, bits }),
            }
            if self.said.len() < SAID_MOST && self.said.insert(name) {
                let inputs = [read::<u16>(at + INPUTS), read::<u16>(at + INPUTS + 2)].map(Option::unwrap_or_default);
                tracing::info!("online: no bag: the game's action {name:08x} is paused (inputs {inputs:?}, flags {flags:08x})");
            }
        }
    }

    /// As they were, those that are still there.
    fn release(&mut self) {
        for s in std::mem::take(&mut self.stopped) {
            if read::<i32>(s.at + HANDLE) == Some(s.handle)
                && let Some(flags) = read::<u32>(s.at + FLAGS)
            {
                write_u32(s.at + FLAGS, flags & !s.bits);
            }
        }
    }

    /// The world went, and its actions with it.
    pub(crate) fn world_gone(&mut self) {
        self.stopped.clear();
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    const APART: usize = 0x300;

    /// A pool of `n` actions as the game has them: name, handle and flags of each.
    fn a_pool(all: &[(u32, i32, u32)]) -> (Vec<u32>, Box<[u64; 2]>, Box<usize>) {
        let mut items = vec![0u32; all.len() * APART / 4];
        for (i, &(name, handle, flags)) in all.iter().enumerate() {
            let at = i * APART / 4;
            (items[at + NAME / 4], items[at + HANDLE / 4], items[at + FLAGS / 4]) = (name, handle as u32, flags);
        }
        let head = Box::new([items.as_ptr() as u64, APART as u64 | (all.len() as u64) << 32]);
        let to = Box::new(&raw const *head as usize);
        (items, head, to)
    }

    fn flags(items: &[u32], i: usize) -> u32 {
        // SAFETY: inside the vector; written through its address meanwhile.
        unsafe { std::ptr::read_volatile(items.as_ptr().add((i * APART + FLAGS) / 4)) }
    }

    #[test]
    fn every_action_is_paused_and_given_back_as_it_was() {
        let (items, _head, to) = a_pool(&[(7, 1, 0x3), (0, 0, 0), (9, 2, 1 << 5), (9, 3, PAUSED)]);
        let at = &raw const *to as usize;
        let mut g = Grasp::default();
        g.pause(at);
        g.pause(at);
        assert_eq!([0, 1, 2, 3].map(|i| flags(&items, i)), [0x3 | PAUSED, 0, PAUSED, PAUSED]);
        g.release();
        // What the game had paused itself stays so.
        assert_eq!([0, 1, 2, 3].map(|i| flags(&items, i)), [0x3, 0, 1 << 5, PAUSED]);
        assert!(g.stopped.is_empty());
    }

    #[test]
    fn a_slot_that_is_another_action_by_now_is_left_alone() {
        let (mut items, _head, to) = a_pool(&[(7, 1, 0)]);
        let mut g = Grasp::default();
        g.pause(&raw const *to as usize);
        items[HANDLE / 4] = 55;
        g.release();
        assert_eq!(flags(&items, 0), PAUSED);
    }

    #[test]
    fn what_is_no_pool_is_not_touched() {
        let none = Box::new(0usize);
        assert_eq!(pool(&raw const *none as usize), None);
        let odd = Box::new([1u64, 0x10 | 5 << 32]);
        let to = Box::new(&raw const *odd as usize);
        assert_eq!(pool(&raw const *to as usize), None);
    }
}
