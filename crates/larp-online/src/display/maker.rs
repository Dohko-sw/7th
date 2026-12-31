//! Makes what a shop shows, one at a time and hidden, and keeps a few.
//!
//! A weapon's model has no name one may ask for: a mannequin high over the shop is given it, the
//! game puts it in its hand, and its model is read off it there. It is never taken out of the hand:
//! the game does that by dropping it. The thing shown is a new one, made from the model.

use std::collections::{BTreeMap, BTreeSet};

use seventh_house::catalogue;
use seventh_proto::Look;
use seventh_proto::goods::{ARTICLES, Good};

use crate::engine::PedTask;
use crate::faces::Cast;
use crate::natives::{Entity, Game};

/// What the mannequin was given is in its hand within this long, and is asked for again this often.
const HELD_MS: u64 = 4_000;
const AGAIN_MS: u64 = 600;
/// The game puts it together after it says it is held.
const WHOLE_MS: u64 = 250;
const MODEL_MS: u64 = 5_000;
const MADE_MS: u64 = 5_000;
/// As many are kept at once, so that going back to one does not wait.
const KEPT: usize = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Hand {
    #[default]
    None,
    Coming(u32),
    Is(Entity),
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Given since, asked for again at, in its hand since.
    Given { since: u64, again: u64, held: Option<u64> },
    Loading { model: u64, since: u64 },
    Making { ticket: u32, since: u64 },
}

#[derive(Clone, Copy, Debug)]
enum Late {
    Body(u32),
    Object(u32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Thing {
    pub is: Entity,
    pub low: [f32; 3],
    pub high: [f32; 3],
    pub(super) used: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Maker {
    hand: Hand,
    making: Option<(Good, Step)>,
    pub(super) things: BTreeMap<Good, Thing>,
    /// Those that do not come.
    none: BTreeSet<Good>,
    /// The weapons' models, once they were seen.
    models: BTreeMap<u32, u64>,
    /// On its way when it was no longer wanted: deleted when it comes.
    late: Vec<Late>,
}

impl Maker {
    /// Every frame, whatever is wanted.
    pub fn sweep(&mut self, g: &mut impl Game) {
        self.late.retain(|&late| {
            let (Late::Body(t) | Late::Object(t)) = late;
            let came = g.poll_ped(t);
            match (came, late) {
                (PedTask::Done(e), Late::Body(_)) => g.delete_ped(e),
                (PedTask::Done(e), Late::Object(_)) => g.delete_object(e),
                _ => {}
            }
            came == PedTask::Waiting
        });
    }

    /// It was tried and does not come.
    pub fn refused(&self, good: Good) -> bool {
        self.none.contains(&good) || matches!(good, Good::Weapon(w) if self.hand == Hand::Refused && !self.models.contains_key(&w))
    }

    pub fn get(&mut self, good: Good, now: u64) -> Option<Thing> {
        let t = self.things.get_mut(&good)?;
        t.used = now;
        Some(*t)
    }

    /// One frame: the first of `goods` that is not there is on its way. `look`: someone the game can
    /// make, for the mannequin, who stands at `above`; the things are made at `at`.
    pub fn step(&mut self, g: &mut impl Game, now: u64, look: &Look, above: [f32; 3], at: [f32; 3], goods: &[Good]) {
        if self.making.is_none() {
            let free = |i: &&Good| !matches!(i, Good::Piece(_)) && !self.things.contains_key(i) && !self.refused(**i);
            match goods.iter().find(free) {
                Some(&good @ Good::Article(i)) => {
                    let model = catalogue::key(ARTICLES[usize::from(i)].1);
                    self.making = Some((good, Step::Loading { model, since: now }));
                }
                Some(&good @ Good::Weapon(w)) => match (self.models.get(&w), self.hand) {
                    (Some(&model), _) => self.making = Some((good, Step::Loading { model, since: now })),
                    (None, Hand::Is(hand)) => {
                        g.give_weapon(hand, w, 1);
                        self.making = Some((good, Step::Given { since: now, again: now, held: None }));
                    }
                    _ => self.call_hand(g, now, look, above),
                },
                _ => {}
            }
        }
        self.make(g, now, at, goods);
    }

    fn call_hand(&mut self, g: &mut impl Game, now: u64, look: &Look, above: [f32; 3]) {
        self.hand = match self.hand {
            Hand::None => match g.cast(now, look, above, 0.0) {
                Cast::Wait => Hand::None,
                Cast::Made { ticket, .. } => Hand::Coming(ticket),
                Cast::Refused => Hand::Refused,
            },
            Hand::Coming(ticket) => match g.poll_ped(ticket) {
                PedTask::Waiting => Hand::Coming(ticket),
                PedTask::Refused => Hand::Refused,
                PedTask::Done(e) => {
                    g.make_passive(e);
                    g.hide_body(e, true);
                    Hand::Is(e)
                }
            },
            hand => hand,
        };
        if self.hand == Hand::Refused {
            tracing::warn!("online: no mannequin to know the weapons' models by: drawings instead");
        }
    }

    fn make(&mut self, g: &mut impl Game, now: u64, at: [f32; 3], goods: &[Good]) {
        let Some((good, step)) = self.making else { return };
        let give_up = |s: &mut Self, why: &str| {
            tracing::warn!("online: {good:x?} is not shown: {why}");
            s.none.insert(good);
            s.making = None;
        };
        let next = match step {
            Step::Given { since, mut again, held } => {
                let (Hand::Is(hand), Good::Weapon(weapon)) = (self.hand, good) else { return give_up(self, "nobody to hold it") };
                let has = g.held_weapon(hand) == Some(weapon);
                let held = has.then(|| held.unwrap_or(now));
                if held.is_some_and(|h| now >= h + WHOLE_MS) {
                    let model = g.weapon_thing(hand).and_then(|e| g.model_of(e)).filter(|m| *m != 0);
                    g.take_weapon(hand, weapon);
                    let Some(model) = model else { return give_up(self, "it is in the hand, and its model is not known") };
                    self.models.insert(weapon, model);
                    Step::Loading { model, since: now }
                } else if now >= since + HELD_MS {
                    return give_up(self, "the mannequin does not get it");
                } else {
                    if !has && now >= again {
                        again = now + AGAIN_MS;
                        g.hold_weapon(hand, weapon);
                    }
                    Step::Given { since, again, held }
                }
            }
            Step::Loading { model, since } => {
                if g.request_model(model) {
                    match g.start_object(model, at) {
                        Some(ticket) => Step::Making { ticket, since: now },
                        None => return give_up(self, "the game makes no object of it"),
                    }
                } else if now >= since + MODEL_MS {
                    return give_up(self, "its model does not come");
                } else {
                    step
                }
            }
            Step::Making { ticket, since } => match g.poll_ped(ticket) {
                PedTask::Waiting if now >= since + MADE_MS => {
                    self.late.push(Late::Object(ticket));
                    return give_up(self, "the object does not come");
                }
                PedTask::Waiting => step,
                PedTask::Refused => return give_up(self, "the game refused the object"),
                PedTask::Done(is) => return self.keep(g, now, good, is, at, goods),
            },
        };
        self.making = Some((good, next));
    }

    fn keep(&mut self, g: &mut impl Game, now: u64, good: Good, is: Entity, at: [f32; 3], goods: &[Good]) {
        self.making = None;
        g.place_object(is, at, 0.0, false);
        g.show_from_afar(is);
        g.show_object(is, false);
        let model = g.model_of(is).unwrap_or(0);
        let size = g.model_size(model);
        tracing::info!("online: {good:x?} is made from its model {model:016x}, from {:.2?}, {}", size, g.about_object(is));
        let (low, high) = size.unwrap_or(([-0.15, -0.03, -0.1], [0.25, 0.03, 0.1]));
        self.things.insert(good, Thing { is, low, high, used: now });
        if self.things.len() > KEPT
            && let Some(old) = self.things.iter().filter(|t| !goods.contains(t.0)).min_by_key(|t| t.1.used).map(|t| *t.0)
            && let Some(t) = self.things.remove(&old)
        {
            g.delete_object(t.is);
        }
    }

    /// Nothing of it stays but what is known of the weapons.
    pub fn off(&mut self, g: &mut impl Game) {
        for t in std::mem::take(&mut self.things).into_values() {
            g.delete_object(t.is);
        }
        if let Some((_, Step::Making { ticket, .. })) = self.making.take() {
            self.late.push(Late::Object(ticket));
        }
        match std::mem::take(&mut self.hand) {
            Hand::Coming(ticket) => self.late.push(Late::Body(ticket)),
            Hand::Is(e) => g.delete_ped(e),
            Hand::None | Hand::Refused => {}
        }
        self.none.clear();
    }

    /// The world went, and all that was in it.
    pub fn world_gone(&mut self) {
        *self = Maker { models: std::mem::take(&mut self.models), ..Maker::default() };
    }

    #[cfg(test)]
    pub fn is_clean(&self) -> bool {
        self.things.is_empty() && self.making.is_none() && self.hand == Hand::None && self.late.is_empty()
    }
}
