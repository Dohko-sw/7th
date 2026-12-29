//! What the character owns stays theirs. The game keeps weapons and the like on the body, and the
//! body is made again at each arrival and after a respawn, with nothing on it: the server's list
//! is given back to each new body ([`Keeper`]), and what changes from there goes to the server
//! ([`Sender`]).
//!
//! In that order, always. A thing leaves the list only if this body was seen with it and then
//! went without it for a while, alive: never because a body is new, dead, or not there. What could
//! not be given back stays on the list.
//!
//! The order (weapons, then rounds, then the rest; a few tries for each; restored before anything
//! is said) is that of FasterMP's belongings (GPL-3.0, see CREDITS.md).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use seventh_proto::names;
use seventh_proto::things::{MOST_ROUNDS, Report, Stack, Things, weapon, weapons};

use crate::bag::Bag;
use crate::natives::{Entity, Game, UNARMED};

pub const PASS_MS: u64 = 500;
/// A body just made is left alone for so long.
const NEW_MS: u64 = 1_000;
/// Between two tries at giving: the game does it some frames later.
const GIVE_MS: u64 = 1_000;
const TRIES: u8 = 5;
const GIVEN_AT_ONCE: usize = 12;
/// Gone this long is gone: thrown away, sold, used up.
const GONE_MS: u64 = 5_000;
/// How often all the weapons that vanish together are given back to one body.
const BACK_MOST: u8 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    New,
    Giving,
    /// All given back: from here on, what the body has is what the character owns.
    Theirs,
}

/// In the character's body, with each reading of the inventory.
#[derive(Debug, Default)]
pub struct Keeper {
    id: i64,
    ped: Option<Entity>,
    stage: Stage,
    next: u64,
    /// What the character owns, whatever the body has of it yet.
    kept: Things,
    tries: BTreeMap<u32, u8>,
    /// Had on this body.
    seen: BTreeSet<u32>,
    /// Since when each is missing from it.
    gone: BTreeMap<u32, u64>,
    /// Rounds and things that could not be given back: still owned.
    short: BTreeMap<u32, u32>,
    /// What the body came with that is not the character's.
    foreign: BTreeMap<u32, i64>,
    /// Dead, or the screen black, since the last pass: something may have been taken away.
    cut: bool,
    /// Laid in a chest and still on the body: taken off it until it is gone.
    laid: BTreeSet<u32>,
    /// The rounds left without their weapon by that: nobody's.
    spent: BTreeSet<u32>,
    /// Things laid in a chest and still in the inventory: how many are to stay there, and the
    /// passes since.
    lowered: BTreeMap<u32, (i64, u8)>,
    /// Weapons out of a chest whose rounds are still to be added to those of the same kind.
    came: BTreeMap<u32, u16>,
    /// What is owned is counted otherwise than the server does: said, though nothing changed.
    tell: bool,
    /// The server's list was taken over what this very body had: what of it was not the
    /// character's then.
    again: Option<BTreeMap<u32, i64>>,
    back: u8,
    held: Option<u32>,
}

impl Keeper {
    /// Not in the character's body: the next one starts anew, even under the same handle.
    pub fn off(&mut self) {
        self.ped = None;
    }

    /// Whether all of it is on the body, and what is said of it true.
    pub fn is_settled(&self, id: i64) -> bool {
        self.id == id && self.stage == Stage::Theirs
    }

    /// From the server's list alone, with the body as it is: what the body has more goes.
    pub fn restart(&mut self) {
        *self = Keeper { again: Some(std::mem::take(&mut self.foreign)), ..Keeper::default() };
    }

    /// What the character owns, as far as it is known here.
    pub fn owned(&self, id: i64) -> Option<&Things> {
        Some(&self.kept).filter(|_| self.id == id)
    }

    /// Whether another of the character's weapons takes the same rounds.
    pub fn shares_rounds(&self, g: &mut impl Game, ped: Entity, w: u32) -> bool {
        let kind = g.ammo_kind(ped, w);
        kind.is_some() && self.kept.weapons.keys().any(|&o| o != w && g.ammo_kind(ped, o) == kind)
    }

    /// The server put it in a chest: it is no longer theirs.
    pub fn lay(&mut self, g: &mut impl Game, ped: Entity, w: u32) {
        if !self.shares_rounds(g, ped, w)
            && let Some(kind) = g.ammo_kind(ped, w)
        {
            g.raise_rounds(ped, w, 0);
            self.spent.insert(kind);
        }
        self.forget(w);
        self.laid.insert(w);
        g.take_weapon(ped, w);
        tracing::info!("online: things: {} is in the chest", weapon(w).unwrap_or("?"));
    }

    /// How many more of an item can be told of: the rounds of a weapon one has are its own.
    pub fn takes(&self, g: &mut impl Game, ped: Entity, item: u32) -> Option<u32> {
        let has = self.fed(g, ped, item).iter().filter_map(|w| self.kept.weapons[w]).max()?;
        Some((MOST_ROUNDS - has.min(MOST_ROUNDS)) as u32)
    }

    /// The character's weapons that take these rounds.
    fn fed(&self, g: &mut impl Game, ped: Entity, item: u32) -> Vec<u32> {
        self.kept.weapons.iter().filter(|(w, n)| n.is_some() && g.ammo_kind(ped, **w) == Some(item)).map(|(w, _)| *w).collect()
    }

    /// The server put some of an item in a chest: so many are left to the character.
    pub fn lay_stack(&mut self, g: &mut impl Game, item: u32, left: u32) {
        let Some(s) = self.kept.stacks.get_mut(&item) else { return };
        let mut laid = s.n.saturating_sub(left);
        s.n = left;
        let slot = s.slot;
        if left == 0 {
            self.kept.stacks.remove(&item);
        }
        // Those the game never gave back first, then those in the inventory: by how much, for one
        // may have been used since it was asked.
        let short = self.short.remove(&item).unwrap_or(0);
        if short > laid {
            self.short.insert(item, short - laid);
        }
        laid = laid.saturating_sub(short);
        let has = self.lowered.get(&item).map(|l| l.0).or_else(|| g.belongings().map(|b| count(&b, item)));
        let stay = has.map_or(left as i64, |n| (n - laid as i64).max(0));
        self.lowered.insert(item, (stay, 0));
        if laid > 0 {
            g.set_stack(item, slot, stay as u32);
        }
        tracing::info!("online: things: {laid} of {} are in the chest, {left} stay owned", called(item));
    }

    /// The server gave some of an item to the character: so many in all.
    pub fn take_stack(&mut self, g: &mut impl Game, ped: Entity, item: u32, s: Stack) {
        let had = self.kept.stacks.get(&item).map_or(0, |k| k.n as i64);
        let more = s.n as i64 - had;
        let fed = self.fed(g, ped, item);
        if fed.is_empty() {
            // Used since it was asked: that is not given back.
            let owed = self.short.get(&item).copied().unwrap_or(0) as i64 - self.foreign.get(&item).copied().unwrap_or(0);
            let has = g.belongings().map(|b| count(&b, item)).filter(|n| *n > 0 && !self.lowered.contains_key(&item));
            let used = has.map_or(0, |n| (had - (n + owed).max(0)).max(0));
            self.kept.stacks.insert(item, Stack { n: s.n - used as u32, ..s });
            self.tell |= used > 0;
        } else {
            // Rounds are counted with their weapons.
            self.kept.stacks.remove(&item);
            for w in &fed {
                if let Some(Some(n)) = self.kept.weapons.get_mut(w) {
                    *n = (*n as u32).saturating_add(s.n).min(MOST_ROUNDS as u32) as u16;
                }
                self.tries.remove(&!w);
            }
            self.tell = true;
        }
        if let Some((stay, _)) = self.lowered.remove(&item) {
            let has = g.belongings().map_or(0, |b| count(&b, item));
            if has > stay + more {
                self.lowered.insert(item, (stay + more, 0));
            }
        }
        self.spent.remove(&item);
        self.tries.remove(&item);
        self.gone.remove(&item);
        if self.stage == Stage::Theirs {
            self.stage = Stage::Giving;
        }
        tracing::info!("online: things: {more} of {} come out of the chest", called(item));
    }

    /// The server gave it to the character, with so many rounds in all.
    pub fn take(&mut self, w: u32, rounds: Option<u16>) {
        let had = self.kept.weapons.get(&w).copied().flatten().unwrap_or(0);
        if let Some(n) = rounds {
            self.came.insert(w, n.saturating_sub(had));
        }
        self.forget(w);
        self.laid.remove(&w);
        self.kept.weapons.insert(w, rounds);
        if self.stage == Stage::Theirs {
            self.stage = Stage::Giving;
        }
        tracing::info!("online: things: {} comes out of the chest", weapon(w).unwrap_or("?"));
    }

    fn forget(&mut self, w: u32) {
        self.kept.weapons.remove(&w);
        self.short.remove(&w);
        self.seen.remove(&w);
        self.gone.remove(&w);
        self.tries.remove(&w);
        self.tries.remove(&!w);
    }

    /// The rounds of a weapon out of a chest go with those of the others that take the same.
    fn pool(&mut self, g: &mut impl Game, ped: Entity) {
        let there: Vec<(u32, u16)> = self.came.iter().filter(|(w, _)| g.has_weapon(ped, **w)).map(|(w, n)| (*w, *n)).collect();
        for (w, more) in there {
            self.came.remove(&w);
            let Some(kind) = g.ammo_kind(ped, w) else { continue };
            let fed = self.fed(g, ped, kind);
            let loose = self.kept.stacks.remove(&kind).map_or(0, |s| s.n);
            if fed.len() < 2 && loose == 0 {
                continue;
            }
            let of = |o: &u32| self.kept.weapons[o].unwrap_or(0).saturating_sub(if *o == w { more } else { 0 }) as u32;
            let all = fed.iter().map(of).max().unwrap_or(0).saturating_add(loose).saturating_add(more as u32);
            for o in fed {
                self.kept.weapons.insert(o, Some(all.min(MOST_ROUNDS as u32) as u16));
            }
            self.tell = true;
        }
    }

    /// `has`: what the character owned as it came in. What it owns now, once that changed.
    pub fn step(&mut self, g: &mut impl Game, now: u64, id: i64, ped: Entity, has: &Things, bag: Option<&Bag>) -> Option<Things> {
        if self.id != id {
            *self = Keeper { id, kept: has.fair(), again: self.again.take(), ..Keeper::default() };
        }
        if self.ped != Some(ped) {
            let (kept, came) = (std::mem::take(&mut self.kept), std::mem::take(&mut self.came));
            *self = Keeper { id, ped: Some(ped), kept, came, next: now + NEW_MS, again: self.again.take(), tell: self.tell, ..Keeper::default() };
            return None;
        }
        if g.is_dead(ped) || g.screen_faded_out() {
            self.cut = true;
            return None;
        }
        if std::mem::take(&mut self.cut) {
            // Taken by a death or the police: given back, as after a new body.
            self.gone.clear();
            self.tries.clear();
            self.next = now + NEW_MS;
            if self.stage == Stage::Theirs {
                self.stage = Stage::Giving;
            }
        }
        if now < self.next {
            return None;
        }
        if self.stage == Stage::New {
            self.first_look(g, ped, bag);
            self.stage = Stage::Giving;
        }
        if self.stage == Stage::Giving {
            if self.give(g, ped, bag) {
                self.next = now + GIVE_MS;
                return None;
            }
            self.given(g, ped, bag);
        }
        let owns = self.look(g, now, ped, bag)?;
        if !std::mem::take(&mut self.tell) && owns == self.kept {
            return None;
        }
        self.say(&owns);
        self.kept = owns;
        Some(self.kept.clone())
    }

    /// A new body has nothing of its own: what the game put on it is not the character's.
    fn first_look(&mut self, g: &mut impl Game, ped: Entity, bag: Option<&Bag>) {
        self.held = g.held_weapon(ped);
        let theirs = |w: &u32| self.kept.weapons.contains_key(w);
        let others: Vec<u32> = weapons().filter(|w| !theirs(w) && g.has_weapon(ped, *w)).collect();
        for &w in &others {
            tracing::info!("online: things: the body came with {}, not the character's: taken away", weapon(w).unwrap_or("?"));
            g.take_weapon(ped, w);
        }
        if let Some(before) = self.again.take() {
            let rounds: BTreeSet<u32> = self.kept.weapons.keys().filter_map(|w| g.ammo_kind(ped, *w)).collect();
            let there: BTreeSet<u32> = bag.iter().flat_map(|b| &b.stacks).map(|s| s.0).filter(|i| !rounds.contains(i)).collect();
            for item in there {
                let has = bag.map_or(0, |b| count(b, item));
                let foreign = before.get(&item).map_or(0, |n| *n.min(&has));
                self.foreign.insert(item, foreign);
                let stay = self.kept.stacks.get(&item).map_or(0, |s| s.n as i64) + foreign;
                if has > stay {
                    self.lowered.insert(item, (stay, 0));
                }
            }
        } else {
            for &(item, _, n) in bag.iter().flat_map(|b| &b.stacks) {
                if !self.kept.stacks.contains_key(&item) {
                    *self.foreign.entry(item).or_default() += n;
                }
            }
        }
        tracing::info!(
            "online: things: the character owns {} weapon(s) and {} other thing(s); the body has {}",
            self.kept.weapons.len(),
            self.kept.stacks.len(),
            match bag {
                Some(b) => format!("{} gun(s) with {} part(s), {} other thing(s), {} piece(s) of clothing", b.guns.len(), b.parts, b.stacks.len(), b.pieces.len()),
                None => "an inventory that cannot be read".into(),
            }
        );
    }

    /// Asks the game for what is missing; false: nothing more to ask.
    fn give(&mut self, g: &mut impl Game, ped: Entity, bag: Option<&Bag>) -> bool {
        self.pool(g, ped);
        let asked = Cell::new(0);
        let tries = &mut self.tries;
        let mut may = |key: u32| {
            let n = tries.entry(key).or_default();
            let may = *n < TRIES && asked.get() < GIVEN_AT_ONCE;
            *n += may as u8;
            asked.set(asked.get() + may as usize);
            may
        };
        for (&w, rounds) in &self.kept.weapons {
            if !g.has_weapon(ped, w) && may(w) {
                g.give_weapon(ped, w, rounds.is_some() as u32);
            }
        }
        // The rounds only once the weapons are there; the game raises them, never adds.
        if asked.get() == 0 {
            for (&w, rounds) in &self.kept.weapons {
                let Some(want) = rounds.map(i32::from).filter(|_| g.has_weapon(ped, w)) else { continue };
                // Its own tries: not those of the weapon.
                if let Some((has, most)) = g.rounds(ped, w)
                    && has < want.min(most)
                    && may(!w)
                {
                    g.raise_rounds(ped, w, want.min(most));
                }
            }
        }
        if let Some(bag) = bag.filter(|_| asked.get() == 0) {
            for (&item, s) in &self.kept.stacks {
                let want = s.n as i64 + self.foreign.get(&item).copied().unwrap_or(0);
                if count(bag, item) < want && may(item) {
                    g.set_stack(item, s.slot, want.min(u32::MAX as i64) as u32);
                }
            }
        }
        asked.get() > 0
    }

    /// The end of the giving: what is not there is owed, and said.
    fn given(&mut self, g: &mut impl Game, ped: Entity, bag: Option<&Bag>) {
        self.stage = Stage::Theirs;
        self.short.clear();
        let mut there = 0;
        for (&w, rounds) in &self.kept.weapons {
            if !g.has_weapon(ped, w) {
                tracing::warn!("online: things: the game did not give back {}: kept for next time", weapon(w).unwrap_or("?"));
                continue;
            }
            there += 1;
            if let (Some(want), Some((has, _))) = (rounds, g.rounds(ped, w))
                && has < *want as i32
            {
                self.short.insert(w, (*want as i32 - has) as u32);
            }
        }
        let mut others = 0;
        for (&item, s) in bag.iter().flat_map(|_| &self.kept.stacks) {
            let has = bag.map_or(0, |b| count(b, item) - self.foreign.get(&item).copied().unwrap_or(0)).max(0);
            others += (has > 0) as usize;
            if has < s.n as i64 {
                self.short.insert(item, (s.n as i64 - has) as u32);
                tracing::warn!("online: things: {has} of {} of {item:08x} came back: the rest is kept for next time", s.n);
            }
        }
        if !self.kept.is_empty() {
            tracing::info!(
                "online: things: {there} of {} weapon(s) and {others} of {} other thing(s) are on the character",
                self.kept.weapons.len(),
                self.kept.stacks.len()
            );
        }
        // Nobody arrives with a weapon drawn, unless it was.
        if self.held.is_none() && g.held_weapon(ped).is_some_and(|w| self.kept.weapons.contains_key(&w)) {
            g.hold_weapon(ped, UNARMED);
        }
    }

    /// What the character owns by what the body has now; `None`: some of it is being given back.
    fn look(&mut self, g: &mut impl Game, now: u64, ped: Entity, bag: Option<&Bag>) -> Option<Things> {
        let mut owns = Things::default();
        let mut ammo = BTreeSet::new();
        let mut lost = BTreeSet::new();
        // Asked one by one, not read off the inventory: where that has a bat or a grenade is not known.
        for w in weapons() {
            let kept = self.kept.weapons.get(&w);
            let on = g.has_weapon(ped, w);
            if self.laid.contains(&w) {
                if on {
                    g.take_weapon(ped, w);
                    continue;
                }
                self.laid.remove(&w);
            }
            // One laid away somewhere is still theirs, but only one they had is.
            if on || (kept.is_some() && bag.is_some_and(|b| b.guns.contains(&w))) {
                let rounds = g.rounds(ped, w).filter(|_| on).map(|(has, _)| (has.max(0) as u32 + self.short.get(&w).copied().unwrap_or(0)).min(9_999) as u16);
                owns.weapons.insert(w, rounds.or(kept.copied().flatten()));
                ammo.extend(g.ammo_kind(ped, w));
                self.seen.insert(w);
                self.gone.remove(&w);
            } else if let Some(&rounds) = kept {
                if !self.seen.contains(&w) || now.saturating_sub(*self.gone.entry(w).or_insert(now)) < GONE_MS {
                    owns.weapons.insert(w, rounds);
                }
                if self.seen.contains(&w) {
                    lost.insert(w);
                }
            }
        }
        // One throws away one at a time. All of them at once: something took them.
        if lost.len() > 1 && lost.len() == self.kept.weapons.keys().filter(|w| self.seen.contains(w)).count() && self.back < BACK_MOST {
            self.back += 1;
            tracing::info!("online: things: {} weapons went at once: given back", lost.len());
            (self.stage, self.gone) = (Stage::Giving, BTreeMap::new());
            self.tries.clear();
            return None;
        }
        let Some(bag) = bag else {
            owns.stacks = self.kept.stacks.clone();
            return Some(owns.fair());
        };
        self.lower(g, bag);
        let mut stacks: BTreeMap<u32, Stack> = BTreeMap::new();
        for &(item, slot, n) in &bag.stacks {
            // The rounds of their weapons go with the weapons.
            if !ammo.contains(&item) && !self.spent.contains(&item) {
                let s = stacks.entry(item).or_insert(Stack { slot, n: 0 });
                s.n = s.n.saturating_add(n.clamp(0, u32::MAX as i64) as u32);
            }
        }
        self.spent.retain(|item| !ammo.contains(item) && bag.stacks.iter().any(|s| s.0 == *item));
        for (item, s) in &mut stacks {
            if let Some((stay, _)) = self.lowered.get(item) {
                s.n = s.n.min(*stay as u32);
            }
            s.n = s.n.saturating_sub(self.foreign.get(item).copied().unwrap_or(0).clamp(0, u32::MAX as i64) as u32);
            s.n = s.n.saturating_add(self.short.get(item).copied().unwrap_or(0));
            self.seen.insert(*item);
            self.gone.remove(item);
        }
        for (&item, &s) in self.kept.stacks.iter().filter(|(i, _)| !ammo.contains(i)) {
            if !stacks.contains_key(&item) && (!self.seen.contains(&item) || now.saturating_sub(*self.gone.entry(item).or_insert(now)) < GONE_MS) {
                stacks.insert(item, s);
            }
        }
        owns.stacks = stacks;
        Some(owns.fair())
    }

    /// What was laid in a chest and is still in the inventory is taken out of it, some tries long.
    /// Then it is only there: not the character's.
    fn lower(&mut self, g: &mut impl Game, bag: &Bag) {
        for (item, (stay, passes)) in std::mem::take(&mut self.lowered) {
            let has = count(bag, item);
            if has <= stay {
                continue;
            }
            if passes >= 2 * TRIES {
                tracing::warn!("online: things: the game keeps {} of {} that are in the chest: not counted", has - stay, called(item));
                *self.foreign.entry(item).or_default() += has - stay;
                continue;
            }
            if passes % 2 == 1 {
                let slot = bag.stacks.iter().find(|s| s.0 == item).map_or(0, |s| s.1);
                g.set_stack(item, slot, stay as u32);
            }
            self.lowered.insert(item, (stay, passes + 1));
        }
    }

    fn say(&self, owns: &Things) {
        for (&w, rounds) in &owns.weapons {
            if !self.kept.weapons.contains_key(&w) {
                let ammo = rounds.map_or("no rounds".into(), |n| format!("{n} round(s)"));
                tracing::info!("online: things: now has {} ({w:08x}), {ammo}", weapon(w).unwrap_or("?"));
            }
        }
        for w in self.kept.weapons.keys().filter(|w| !owns.weapons.contains_key(w)) {
            tracing::info!("online: things: no more {} ({w:08x})", weapon(*w).unwrap_or("?"));
        }
        for (item, s) in &owns.stacks {
            if self.kept.stacks.get(item).is_none_or(|k| k.n != s.n) {
                tracing::info!("online: things: {} of {} ({item:08x}, slot {:08x})", s.n, called(*item), s.slot);
            }
        }
        for item in self.kept.stacks.keys().filter(|i| !owns.stacks.contains_key(i)) {
            tracing::info!("online: things: no more {} ({item:08x})", called(*item));
        }
    }
}

fn called(item: u32) -> String {
    names::item(item).map_or_else(|| format!("{item:08x}"), |n| n.name.to_string())
}

fn count(bag: &Bag, item: u32) -> i64 {
    bag.stacks.iter().filter(|s| s.0 == item).map(|s| s.2).sum()
}

const SEND_EVERY_MS: u64 = 1_000;
const REFUSED_MS: u64 = 2_000;
const SILENCE_MS: u64 = 15_000;
const REFUSALS: u8 = 20;

/// Sends each character's list until the server says it has it, one at a time. A list not taken
/// yet is truer than the server's.
#[derive(Debug, Default)]
pub struct Sender {
    pending: BTreeMap<i64, Pending>,
    /// Its number, the character, what was sent, and until when an answer may come.
    under_way: Option<(u32, i64, Things, u64)>,
    session: u32,
    next: u64,
    count: u32,
}

#[derive(Debug)]
struct Pending {
    things: Things,
    refused: u8,
}

impl Sender {
    pub fn keep(&mut self, id: i64, things: Things) {
        self.pending.insert(id, Pending { things, refused: 0 });
    }

    /// The server knows better.
    pub fn forget(&mut self, id: i64) {
        self.pending.remove(&id);
    }

    /// What the character owns, if the server does not know it yet.
    pub fn of(&self, id: i64) -> Option<&Things> {
        self.pending.get(&id).map(|p| &p.things)
    }

    /// Once a frame while connected; `answer`: the last one of the server.
    pub fn step(&mut self, now: u64, session: u32, answer: Option<(u32, bool)>) -> Option<Report> {
        if self.session != session {
            // What was under way may never have come.
            (self.session, self.under_way) = (session, None);
            self.pending.values_mut().for_each(|p| p.refused = 0);
        }
        if let Some((number, id, sent, until)) = &self.under_way {
            match answer.filter(|a| a.0 == *number) {
                None if now < *until => return None,
                None => {}
                Some((_, true)) => {
                    if self.pending.get(id).is_some_and(|p| p.things == *sent) {
                        self.pending.remove(id);
                    }
                }
                Some((_, false)) => {
                    self.next = now + REFUSED_MS;
                    if let Some(p) = self.pending.get_mut(id) {
                        p.refused += 1;
                        if p.refused == REFUSALS {
                            tracing::warn!("online: things: the server does not take what character {id} owns: kept here");
                        }
                    }
                }
            }
            self.under_way = None;
        }
        if now < self.next {
            return None;
        }
        // The least refused first: one the server does not want now holds up no other.
        let (&id, p) = self.pending.iter().filter(|p| p.1.refused < REFUSALS).min_by_key(|p| p.1.refused)?;
        self.count += 1;
        self.next = now + SEND_EVERY_MS;
        self.under_way = Some((self.count, id, p.things.clone(), now + SILENCE_MS));
        Some(Report { number: self.count, character: id, things: p.things.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const PISTOL: u32 = 0x362C_337E;
    const RIFLE: u32 = 0x13A8_DC79;
    const BAT: u32 = 0x29E4_8687;
    const KIT: u32 = 0xF00D_0001;
    const AMMO: u32 = 0xA330_0001;

    fn owns(weapons: &[(u32, Option<u16>)], stacks: &[(u32, u32)]) -> Things {
        Things {
            weapons: weapons.iter().copied().collect(),
            stacks: stacks.iter().map(|&(i, n)| (i, Stack { slot: 7, n })).collect(),
        }
    }

    struct Run {
        g: FakeGame,
        k: Keeper,
        now: u64,
        id: i64,
        has: Things,
        ped: Entity,
        said: Vec<Things>,
    }

    impl Run {
        fn new(has: Things) -> Run {
            let mut g = FakeGame::in_world();
            g.bag = Some(Bag::default());
            let ped = g.player.unwrap();
            Run { g, k: Keeper::default(), now: 0, id: 4, has, ped, said: vec![] }
        }

        fn pass(&mut self, ms: u64) {
            for _ in 0..ms / 100 {
                self.now += 100;
                let bag = self.g.belongings();
                self.said.extend(self.k.step(&mut self.g, self.now, self.id, self.ped, &self.has, bag.as_ref()));
            }
        }

        /// As the game makes one: with nothing on it.
        fn new_body(&mut self) {
            self.ped = [self.ped[0] + 1, 0];
            self.g.player = Some(self.ped);
            self.g.weapons.clear();
            self.g.bag = Some(Bag::default());
        }
    }

    #[test]
    fn what_the_server_kept_is_given_back_and_nothing_is_said_of_it() {
        let has = owns(&[(PISTOL, Some(48)), (BAT, None)], &[(KIT, 2)]);
        let mut r = Run::new(has);
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(PISTOL, 48), (BAT, 0)].into());
        assert_eq!(r.g.bag.as_ref().unwrap().stacks, [(KIT, 7, 2)]);
        assert!(r.said.is_empty(), "{:?}", r.said);
    }

    #[test]
    fn a_weapon_laid_in_a_chest_leaves_the_body_and_one_taken_comes_to_it() {
        let mut r = Run::new(owns(&[(PISTOL, Some(48)), (BAT, None)], &[]));
        r.pass(8_000);
        assert!(r.k.is_settled(4));
        r.k.lay(&mut r.g, r.ped, PISTOL);
        r.has.weapons.remove(&PISTOL);
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(BAT, 0)].into());
        assert!(r.said.iter().all(|t| !t.weapons.contains_key(&PISTOL)), "{:?}", r.said);
        r.k.take(PISTOL, Some(20));
        assert!(!r.k.is_settled(4), "nothing is laid in while it comes");
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(PISTOL, 20), (BAT, 0)].into());
        assert!(r.k.is_settled(4));
        // A new body has what is owned now, and not what was laid in.
        r.k.lay(&mut r.g, r.ped, BAT);
        r.has.weapons.remove(&BAT);
        r.new_body();
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(PISTOL, 20)].into());
        // Bought again, it is theirs again.
        r.g.weapons.insert(BAT, 0);
        r.pass(1_000);
        assert!(r.said.last().unwrap().weapons.contains_key(&BAT));
    }

    fn has(r: &Run, item: u32) -> i64 {
        count(r.g.bag.as_ref().unwrap(), item)
    }

    #[test]
    fn some_of_an_item_goes_in_a_storage_and_comes_back() {
        let mut r = Run::new(owns(&[], &[(KIT, 5)]));
        r.pass(8_000);
        r.k.lay_stack(&mut r.g, KIT, 3);
        assert_eq!((has(&r, KIT), r.k.owned(4)), (3, Some(&owns(&[], &[(KIT, 3)]))));
        r.pass(8_000);
        assert_eq!((has(&r, KIT), r.said.len()), (3, 0), "the server has it already");
        r.k.lay_stack(&mut r.g, KIT, 0);
        r.pass(8_000);
        assert!(r.g.bag.as_ref().unwrap().stacks.is_empty() && r.k.owned(4).unwrap().is_empty());
        r.k.take_stack(&mut r.g, r.ped, KIT, Stack { slot: 7, n: 4 });
        assert!(!r.k.is_settled(4), "nothing is laid in while it comes");
        r.pass(8_000);
        assert!(has(&r, KIT) == 4 && r.k.is_settled(4) && r.said.is_empty(), "{:?}", r.said);
        // A new body has what is owned now.
        r.k.lay_stack(&mut r.g, KIT, 1);
        r.new_body();
        r.pass(8_000);
        assert_eq!((has(&r, KIT), r.said.len()), (1, 0));
    }

    #[test]
    fn what_is_used_while_the_server_answers_is_used_once() {
        for (now, after) in [(3, 2), (7, 6)] {
            let mut r = Run::new(owns(&[], &[(KIT, 5)]));
            r.pass(8_000);
            r.g.bag.as_mut().unwrap().stacks[0].2 = 4;
            if now < 5 {
                r.k.lay_stack(&mut r.g, KIT, now);
            } else {
                r.k.take_stack(&mut r.g, r.ped, KIT, Stack { slot: 7, n: now });
            }
            r.pass(8_000);
            assert_eq!((has(&r, KIT), r.said.last()), (after as i64, Some(&owns(&[], &[(KIT, after)]))));
        }
    }

    #[test]
    fn what_the_game_does_not_let_go_is_not_counted_twice() {
        let mut r = Run::new(owns(&[], &[(KIT, 5)]));
        r.pass(8_000);
        r.g.nothing_comes = true;
        r.k.lay_stack(&mut r.g, KIT, 2);
        r.pass(30_000);
        assert_eq!((has(&r, KIT), r.said.len(), r.k.owned(4)), (5, 0, Some(&owns(&[], &[(KIT, 2)]))));
        // One more of it is one more.
        r.g.bag.as_mut().unwrap().stacks[0].2 = 6;
        r.pass(1_000);
        assert_eq!(r.said.last(), Some(&owns(&[], &[(KIT, 3)])));
        // Let go in the end.
        r.g.nothing_comes = false;
        r.k.lay_stack(&mut r.g, KIT, 0);
        r.pass(8_000);
        assert!(r.k.owned(4).unwrap().is_empty(), "{:?}", r.k.owned(4));
    }

    #[test]
    fn rounds_out_of_a_storage_go_with_the_weapon_that_takes_them() {
        let mut r = Run::new(owns(&[(PISTOL, Some(30))], &[]));
        r.g.ammo.insert(PISTOL, AMMO);
        r.pass(8_000);
        assert_eq!(r.k.takes(&mut r.g, r.ped, AMMO), Some(MOST_ROUNDS as u32 - 30));
        assert_eq!(r.k.takes(&mut r.g, r.ped, KIT), None);
        r.k.take_stack(&mut r.g, r.ped, AMMO, Stack { slot: 7, n: 12 });
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(PISTOL, 42)].into());
        assert_eq!(r.said.last(), Some(&owns(&[(PISTOL, Some(42))], &[])), "the server had them apart");
    }

    #[test]
    fn a_weapon_out_of_a_storage_adds_its_rounds_to_those_of_its_kind() {
        let mut r = Run::new(owns(&[(PISTOL, Some(30))], &[]));
        r.g.ammo.extend([(PISTOL, AMMO), (RIFLE, AMMO)]);
        r.pass(8_000);
        r.k.take(RIFLE, Some(20));
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(PISTOL, 50), (RIFLE, 50)].into());
        assert_eq!(r.said.last(), Some(&owns(&[(PISTOL, Some(50)), (RIFLE, Some(50))], &[])));
    }

    #[test]
    fn after_a_cut_the_servers_list_is_the_bodys() {
        // Laid in: the body still has it. Taken: it does not yet.
        for (server, body) in [(owns(&[], &[(KIT, 2)]), 5), (owns(&[(BAT, None)], &[(KIT, 9)]), 5), (Things::default(), 5)] {
            let mut r = Run::new(owns(&[(PISTOL, Some(30))], &[(KIT, body)]));
            r.pass(8_000);
            r.k.restart();
            r.has = server.clone();
            r.pass(20_000);
            assert_eq!(r.g.weapons.keys().collect::<Vec<_>>(), server.weapons.keys().collect::<Vec<_>>());
            assert_eq!(has(&r, KIT), server.stacks.get(&KIT).map_or(0, |s| s.n as i64));
            assert!(r.said.is_empty(), "{:?}", r.said);
        }
    }

    #[test]
    fn what_is_bought_picked_up_or_used_is_said() {
        let mut r = Run::new(Things::default());
        r.pass(3_000);
        assert!(r.said.is_empty());
        r.g.weapons.insert(PISTOL, 24);
        r.pass(600);
        assert_eq!(r.said, [owns(&[(PISTOL, Some(24))], &[])]);
        r.g.weapons.insert(PISTOL, 20);
        r.g.bag.as_mut().unwrap().stacks.push((KIT, 7, 1));
        r.pass(600);
        assert_eq!(r.said.last(), Some(&owns(&[(PISTOL, Some(20))], &[(KIT, 1)])));
        // The kit is used, the weapon thrown away: believed after a while.
        r.g.bag.as_mut().unwrap().stacks.clear();
        r.g.weapons.clear();
        r.pass(4_000);
        assert_eq!(r.said.len(), 2);
        r.pass(3_000);
        assert_eq!(r.said.last(), Some(&Things::default()));
    }

    #[test]
    fn a_new_body_gets_everything_back_and_is_never_taken_for_an_empty_one() {
        let mut r = Run::new(Things::default());
        r.pass(2_000);
        (r.g.weapons, r.g.bag.as_mut().unwrap().stacks) = ([(PISTOL, 24)].into(), vec![(KIT, 7, 1)]);
        r.pass(1_000);
        let n = r.said.len();
        r.new_body();
        r.pass(6_000);
        assert_eq!((r.g.weapons.get(&PISTOL), count(r.g.bag.as_ref().unwrap(), KIT)), (Some(&24), 1));
        // The same handle, after a while in no body of ours.
        r.g.weapons.clear();
        r.k.off();
        r.pass(6_000);
        assert_eq!(r.g.weapons.get(&PISTOL), Some(&24));
        assert_eq!(r.said.len(), n);
    }

    #[test]
    fn a_death_or_a_black_screen_takes_nothing_away() {
        for dead in [true, false] {
            let mut r = Run::new(owns(&[(PISTOL, Some(30)), (BAT, None)], &[]));
            r.pass(6_000);
            (r.g.dead, r.g.faded) = (dead, !dead);
            r.g.weapons.clear();
            r.pass(20_000);
            assert!(r.g.weapons.is_empty());
            (r.g.dead, r.g.faded) = (false, false);
            r.pass(6_000);
            assert_eq!(r.g.weapons, [(PISTOL, 30), (BAT, 0)].into());
            assert!(r.said.is_empty());
        }
    }

    #[test]
    fn all_the_weapons_gone_at_once_come_back_one_put_down_does_not() {
        let mut r = Run::new(owns(&[(PISTOL, Some(30)), (BAT, None)], &[]));
        r.pass(6_000);
        r.g.weapons.clear();
        r.pass(6_000);
        assert_eq!(r.g.weapons.len(), 2);
        assert!(r.said.is_empty());
        r.g.weapons.remove(&BAT);
        r.pass(7_000);
        assert_eq!(r.said, [owns(&[(PISTOL, Some(30))], &[])]);
        assert_eq!(r.g.weapons.len(), 1);
        // Something that takes them again and again is believed in the end.
        r.g.weapons.insert(BAT, 0);
        r.pass(1_000);
        for _ in 0..5 {
            r.g.weapons.clear();
            r.pass(8_000);
        }
        assert_eq!(r.said.last(), Some(&Things::default()));
    }

    #[test]
    fn what_the_game_does_not_give_stays_owned() {
        let has = owns(&[(PISTOL, Some(30))], &[(KIT, 3)]);
        let mut r = Run::new(has.clone());
        r.g.nothing_comes = true;
        r.pass(30_000);
        assert!(r.g.weapons.is_empty() && r.said.is_empty(), "{:?}", r.said);
        // Something else bought meanwhile does not make them forgotten.
        r.g.weapons.insert(BAT, 0);
        r.pass(1_000);
        assert_eq!(r.said, [owns(&[(PISTOL, Some(30)), (BAT, None)], &[(KIT, 3)])]);
        r.g.nothing_comes = false;
        r.new_body();
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(PISTOL, 30), (BAT, 0)].into());
        assert_eq!(r.said.len(), 1);
    }

    #[test]
    fn an_inventory_that_cannot_be_read_keeps_the_weapons_all_the_same() {
        let mut r = Run::new(owns(&[(PISTOL, Some(30))], &[(KIT, 3)]));
        r.g.bag = None;
        r.pass(6_000);
        assert_eq!(r.g.weapons, [(PISTOL, 30)].into());
        r.g.weapons.insert(RIFLE, 60);
        r.pass(1_000);
        assert_eq!(r.said, [owns(&[(PISTOL, Some(30)), (RIFLE, Some(60))], &[(KIT, 3)])]);
    }

    #[test]
    fn what_the_body_came_with_is_not_the_characters() {
        let mut r = Run::new(owns(&[(PISTOL, Some(30))], &[]));
        r.g.weapons.insert(RIFLE, 60);
        r.g.bag = Some(Bag { guns: vec![RIFLE], stacks: vec![(KIT, 7, 4)], ..Bag::default() });
        r.pass(8_000);
        assert_eq!(r.g.weapons, [(PISTOL, 30)].into());
        assert!(r.said.is_empty(), "{:?}", r.said);
        r.g.bag.as_mut().unwrap().stacks[0].2 = 5;
        r.pass(1_000);
        assert_eq!(r.said, [owns(&[(PISTOL, Some(30))], &[(KIT, 1)])]);
    }

    #[test]
    fn the_rounds_of_a_weapon_are_not_kept_twice() {
        let mut r = Run::new(Things::default());
        r.g.ammo.insert(PISTOL, AMMO);
        r.pass(2_000);
        r.g.weapons.insert(PISTOL, 24);
        r.g.bag.as_mut().unwrap().stacks.push((AMMO, 7, 24));
        r.pass(1_000);
        assert_eq!(r.said, [owns(&[(PISTOL, Some(24))], &[])]);
    }

    #[test]
    fn two_characters_have_each_their_own() {
        let mut r = Run::new(owns(&[(PISTOL, Some(30))], &[]));
        r.pass(6_000);
        (r.id, r.has) = (5, owns(&[(BAT, None)], &[]));
        r.new_body();
        r.pass(6_000);
        assert_eq!(r.g.weapons, [(BAT, 0)].into());
        assert!(r.said.is_empty());
    }

    #[test]
    fn a_report_goes_until_the_server_has_it() {
        let mut s = Sender::default();
        let one = owns(&[(PISTOL, Some(30))], &[]);
        assert_eq!(s.step(0, 1, None), None);
        s.keep(4, one.clone());
        let first = s.step(10, 1, None).unwrap();
        assert_eq!((first.character, &first.things), (4, &one));
        // Changed while it was under way: told again, no faster than once a second.
        let two = owns(&[(PISTOL, Some(12))], &[]);
        s.keep(4, two.clone());
        assert_eq!(s.step(200, 1, Some((first.number, true))), None);
        assert_eq!(s.of(4), Some(&two));
        let second = s.step(1_100, 1, Some((first.number, true))).unwrap();
        assert_eq!(second.things, two);
        // Refused, then lost, then the connection too.
        assert_eq!(s.step(1_200, 1, Some((second.number, false))), None);
        let third = s.step(3_300, 1, Some((second.number, false))).unwrap();
        assert_eq!(s.step(9_000, 1, Some((second.number, false))), None);
        let fourth = s.step(19_000, 1, None).unwrap();
        assert!(fourth.number > third.number);
        let fifth = s.step(21_000, 2, None).unwrap();
        assert_eq!(s.step(21_100, 2, Some((fifth.number, true))), None);
        assert_eq!(s.step(40_000, 2, None), None);
        assert_eq!(s.of(4), None);
    }

    #[test]
    fn a_character_the_server_does_not_want_now_holds_up_no_other() {
        let mut s = Sender::default();
        s.keep(4, owns(&[(PISTOL, Some(30))], &[]));
        let first = s.step(10, 1, None).unwrap();
        s.keep(5, owns(&[(BAT, None)], &[]));
        assert_eq!(s.step(20, 1, Some((first.number, false))), None);
        assert_eq!(s.step(3_000, 1, None).unwrap().character, 5);
        let (mut now, mut asked, mut answer) = (4_000, 0, Some((2, true)));
        while now < 200_000 {
            if let Some(r) = s.step(now, 1, answer) {
                (asked, answer) = (asked + 1, Some((r.number, false)));
            }
            now += 100;
        }
        assert_eq!(asked, REFUSALS as u32 - 1);
        assert!(s.of(4).is_some(), "still known here");
    }
}
