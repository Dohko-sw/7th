//! What the player changes on themselves while playing (the shops, the hairdresser, a hat taken
//! off) belongs to the character: what the body is drawn with is read about once a second, and a
//! change that stays becomes part of the character's look, which the server then saves.
//!
//! Only changes count. What the body was drawn with when the character came in is the start:
//! pieces of the body's own, which nobody chose, are not written down as choices.

use std::collections::BTreeSet;

use seventh_proto::Look;
use seventh_proto::look::{BEARD, BOTTOM, DRESS, HAIR, HAIR_COLOUR, HAT, MASK, SHIRT, SLOTS, TATTOO, TATTOOS, TOP, Worn, can_be_bare};
use seventh_proto::roster::{Answer, Ask};
use seventh_proto::wardrobe;

use crate::clothes::Drawn;
use crate::natives::{Entity, Game};
use crate::net::ASK_SAVE;

const READ_EVERY_MS: u64 = 1_000;
/// A change must stay this long: trying something on in a shop is not wearing it.
pub const STAYS_MS: u64 = 4_000;
/// Pieces the wardrobe does not know are said once each, at most this many.
const UNKNOWN_SAID: usize = 40;

type Outfit = [Option<Worn>; SLOTS];

#[derive(Debug, Default)]
pub struct Keeper {
    ped: Option<Entity>,
    /// What the body wears as far as the look goes.
    base: Option<Outfit>,
    /// What was read last, and since when it reads the same.
    seen: Option<(Outfit, u64)>,
    next: u64,
    unknown: BTreeSet<u32>,
    /// The tattoos the person came with, which are nobody's choice.
    own: BTreeSet<u32>,
}

impl Keeper {
    /// The body was dressed by us: what it wears next is where changes start from.
    pub fn restart(&mut self) {
        (self.ped, self.base, self.seen) = (None, None, None);
        self.own.clear();
    }

    /// Once a frame while the player is in a body dressed as `look`; the new look once a change
    /// stayed.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, look: &Look) -> Option<Look> {
        if self.ped != Some(ped) {
            self.restart();
            self.ped = Some(ped);
        }
        if now < self.next {
            return None;
        }
        self.next = now + READ_EVERY_MS;
        // A helmet goes on for a ride and off after it.
        if g.is_dead(ped) || g.gait(ped).in_vehicle {
            self.seen = None;
            return None;
        }
        let drawn = g.drawn(ped)?;
        let first = self.base.is_none();
        if first {
            let chosen = |item: u32| look.worn.iter().flatten().any(|w| w.item == item);
            let tattoos = drawn.iter().filter(|d| wardrobe::piece(d.item).is_some_and(|p| p.slot == TATTOO));
            self.own = tattoos.map(|d| d.item).filter(|&i| !chosen(i)).collect();
        }
        let mut outfit = self.read(&drawn, look, !first);
        // Hair and beard are drawn otherwise, or not at all, under something on the head.
        if let Some(base) = &self.base
            && [HAT, MASK].iter().any(|&s| outfit[s as usize].is_some())
        {
            for s in [HAIR, HAIR_COLOUR, BEARD] {
                outfit[s as usize] = base[s as usize];
            }
        }
        match self.seen {
            Some((o, since)) if o == outfit => {
                if now.saturating_sub(since) < STAYS_MS {
                    return None;
                }
            }
            _ => {
                self.seen = Some((outfit, now));
                return None;
            }
        }
        let Some(base) = self.base.replace(outfit) else {
            return None;
        };
        if base == outfit {
            return None;
        }
        let new = changed(look, &base, &outfit);
        (new != *look && new.allowed()).then_some(new)
    }

    fn read(&mut self, drawn: &[Drawn], look: &Look, say: bool) -> Outfit {
        let mut o = Outfit::default();
        for d in drawn {
            match wardrobe::piece(d.item) {
                Some(p) if p.slot == TATTOO => {
                    if p.fits(look.man) && !self.own.contains(&d.item) {
                        // Where the character has it, or in the first place left.
                        let mut places = (TATTOO..TATTOO + TATTOOS).map(usize::from);
                        let has = |i: &usize| look.worn[*i].is_some_and(|w| w.item == d.item);
                        let place = places.clone().find(has).or_else(|| places.find(|&i| look.worn[i].is_none() && o[i].is_none()));
                        if let Some(i) = place {
                            o[i] = Some(Worn { item: d.item, variant: d.state });
                        }
                    }
                }
                Some(p) if p.fits(look.man) => {
                    o[p.slot as usize].get_or_insert(Worn { item: d.item, variant: d.state });
                }
                _ => {
                    if self.unknown.len() < UNKNOWN_SAID && self.unknown.insert(d.item) && say {
                        tracing::info!(
                            "online: the player wears {:08x} (category {:08x}), not in the wardrobe: not saved",
                            d.item,
                            d.category
                        );
                    }
                }
            }
        }
        o
    }
}

/// `look` with what changed between two readings.
fn changed(look: &Look, before: &Outfit, after: &Outfit) -> Look {
    let mut new = *look;
    let came = |s: u8| after[s as usize].is_some() && after[s as usize] != before[s as usize];
    for slot in 0..SLOTS as u8 {
        let i = slot as usize;
        if before[i].is_none() || after[i].is_some() {
            continue;
        }
        if can_be_bare(slot) {
            new.wear(slot, Some(Worn::default()));
        } else if match slot {
            TOP | SHIRT => came(TOP) || came(SHIRT) || came(DRESS),
            DRESS => came(TOP) || came(SHIRT) || came(BOTTOM),
            BOTTOM => came(DRESS),
            _ => false,
        } {
            new.wear(slot, None);
        }
    }
    for slot in (0..SLOTS as u8).filter(|&s| came(s)) {
        new.wear(slot, after[slot as usize]);
    }
    new
}

/// Sends what changed on the character to the server until it says it has it, one thing at a time
/// (the server answers one question of a player at a time).
#[derive(Debug, Default)]
pub struct Saver {
    /// The character, and the look and the money it has now, whatever the server knows of them yet.
    id: i64,
    look: Kept<Look>,
    /// With which of the sums from other players are in it.
    money: Kept<(i64, i64)>,
    under_way: Option<UnderWay>,
    next: u64,
    tries: u8,
    count: u32,
}

#[derive(Debug)]
struct Kept<T> {
    now: Option<T>,
    to_send: bool,
}

impl<T> Default for Kept<T> {
    fn default() -> Kept<T> {
        Kept { now: None, to_send: false }
    }
}

impl<T: Copy> Kept<T> {
    fn set(&mut self, v: T) {
        *self = Kept { now: Some(v), to_send: true };
    }

    fn take(&mut self) -> Option<T> {
        self.now.filter(|_| std::mem::take(&mut self.to_send))
    }
}

#[derive(Debug)]
struct UnderWay {
    number: u32,
    money: bool,
    until: u64,
}

const SAVE_AGAIN_MS: u64 = 15_000;
const BUSY_AGAIN_MS: u64 = 2_000;
const SAVE_TRIES: u8 = 20;

impl Saver {
    fn of(&mut self, id: i64) -> &mut Saver {
        if self.id != id {
            *self = Saver { id, count: self.count, ..Saver::default() };
        }
        self
    }

    pub fn keep(&mut self, id: i64, look: Look) {
        self.of(id).look.set(look);
        self.tries = 0;
    }

    pub fn keep_money(&mut self, id: i64, money: (i64, i64)) {
        self.of(id).money.set(money);
        self.tries = 0;
    }

    /// The character's look now, if it changed since it came in.
    pub fn look_of(&self, id: i64) -> Option<Look> {
        self.look.now.filter(|_| self.id == id)
    }

    /// The same of its money.
    pub fn money_of(&self, id: i64) -> Option<(i64, i64)> {
        self.money.now.filter(|_| self.id == id)
    }

    /// Another way into the world: the server's word counts again.
    pub fn forget(&mut self) {
        *self = Saver { count: self.count, ..Saver::default() };
    }

    /// Whether something still has to reach the server.
    pub fn busy(&self) -> bool {
        self.under_way.is_some() || self.look.to_send || self.money.to_send
    }

    /// Once a frame while connected.
    pub fn step(&mut self, now: u64, answer: Option<&Answer>) -> Option<(u32, Ask)> {
        if let Some(u) = &self.under_way {
            let answer = answer.filter(|a| a.ask == u.number);
            let again = match answer.map(|a| &a.result) {
                None if now < u.until => return None,
                None => now,
                Some(Ok(_)) => {
                    if !u.money {
                        tracing::info!("online: the character's new look is saved");
                    }
                    self.tries = 0;
                    self.under_way = None;
                    0
                }
                Some(Err(why)) if why.as_str() == "server busy" => now + BUSY_AGAIN_MS,
                Some(Err(why)) => {
                    tracing::warn!("online: the character's {} is not saved: {why}", what(u.money));
                    self.under_way = None;
                    0
                }
            };
            if let Some(u) = self.under_way.take() {
                if self.tries >= SAVE_TRIES {
                    tracing::warn!("online: the character's {} is not saved: no answer", what(u.money));
                } else if u.money {
                    self.money.to_send = true;
                } else {
                    self.look.to_send = true;
                }
                self.next = again;
            }
        }
        if now < self.next {
            return None;
        }
        let id = self.id;
        let (money, ask) = if let Some(look) = self.look.take() {
            (false, Ask::Change { id, look })
        } else {
            let (money, due) = self.money.take()?;
            (true, Ask::Money { id, money, due })
        };
        self.count = (self.count + 1) & 0xFFFF;
        self.tries += 1;
        let number = ASK_SAVE + self.count;
        self.under_way = Some(UnderWay { number, money, until: now + SAVE_AGAIN_MS });
        Some((number, ask))
    }
}

fn what(money: bool) -> &'static str {
    if money { "money" } else { "new look" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clothes::joaat;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::look::{JACKET, SHOES};
    use seventh_proto::wardrobe::LUCIA;

    const PED: Entity = [9, 9];

    fn nth(slot: u8, n: usize) -> u32 {
        wardrobe::pieces(slot, false).nth(n).unwrap().item
    }

    struct Run {
        g: FakeGame,
        k: Keeper,
        look: Look,
        now: u64,
        saved: u32,
    }

    impl Run {
        fn new(clothes: &[u32]) -> Run {
            let g = FakeGame::in_world();
            let mut r = Run { g, k: Keeper::default(), look: Look::plain(LUCIA), now: 0, saved: 0 };
            r.wear(clothes);
            r.pass(10_000);
            assert_eq!(r.saved, 0, "how the body came is not a choice");
            r
        }

        fn wear(&mut self, clothes: &[u32]) {
            let all = clothes.iter().map(|&item| Drawn { item, category: joaat("", "any"), state: 5 });
            self.g.drawn.insert(PED, all.collect());
        }

        fn pass(&mut self, ms: u64) {
            for _ in 0..ms / 16 {
                self.now += 16;
                if let Some(l) = self.k.step(&mut self.g, self.now, PED, &self.look) {
                    self.look = l;
                    self.saved += 1;
                }
            }
        }

        fn on(&self, slot: u8) -> Option<u32> {
            self.look.worn[slot as usize].map(|w| w.item)
        }
    }

    #[test]
    fn a_tattoo_made_in_a_shop_is_kept_beside_the_others() {
        let (own, first, second) = (nth(TATTOO, 0), nth(TATTOO, 1), nth(TATTOO, 2));
        let mut r = Run::new(&[own]);
        r.wear(&[first, own]);
        r.pass(10_000);
        assert_eq!((r.saved, r.on(TATTOO), r.on(TATTOO + 1)), (1, Some(first), None));
        r.wear(&[second, own, first]);
        r.pass(10_000);
        assert_eq!((r.saved, r.on(TATTOO), r.on(TATTOO + 1)), (2, Some(first), Some(second)));
        // Under a sleeve: still theirs.
        r.wear(&[own, second]);
        r.pass(10_000);
        assert_eq!((r.saved, r.on(TATTOO)), (2, Some(first)));
    }

    #[test]
    fn a_change_that_stays_is_kept_and_a_fitting_is_not() {
        let (top, shoes, others) = (nth(TOP, 0), nth(SHOES, 0), nth(SHOES, 1));
        let mut r = Run::new(&[top, shoes]);
        r.wear(&[top, others]);
        r.pass(2_500);
        r.wear(&[top, shoes]);
        r.pass(10_000);
        assert_eq!(r.saved, 0, "tried on and put back");
        r.wear(&[top, others]);
        r.pass(10_000);
        assert_eq!((r.saved, r.on(SHOES), r.on(TOP)), (1, Some(others), None));
        assert_eq!(r.look.worn[SHOES as usize].unwrap().variant, 5, "with its colour");
        // Off, where one may go without.
        r.wear(&[top]);
        r.pass(10_000);
        assert_eq!((r.saved, r.on(SHOES)), (2, Some(0)));
    }

    #[test]
    fn a_dress_for_separates_and_back() {
        let (top, bottom, dress) = (nth(TOP, 0), nth(BOTTOM, 0), nth(DRESS, 0));
        let mut r = Run::new(&[top, bottom]);
        r.wear(&[dress]);
        r.pass(10_000);
        assert_eq!((r.on(DRESS), r.on(TOP), r.on(BOTTOM)), (Some(dress), None, None));
        r.wear(&[nth(SHIRT, 0), bottom]);
        r.pass(10_000);
        assert_eq!((r.on(DRESS), r.on(SHIRT), r.on(BOTTOM)), (None, Some(nth(SHIRT, 0)), Some(bottom)));
        // Nothing read below is no choice: nobody plays undressed.
        r.wear(&[nth(SHIRT, 0)]);
        r.pass(10_000);
        assert_eq!(r.on(BOTTOM), Some(bottom));
        assert!(r.look.allowed());
    }

    #[test]
    fn hair_under_a_hat_is_not_a_haircut() {
        let (hair, cut, hat) = (nth(HAIR, 0), nth(HAIR, 1), nth(HAT, 0));
        let mut r = Run::new(&[hair]);
        r.wear(&[hat]);
        r.pass(10_000);
        assert_eq!((r.on(HAT), r.on(HAIR)), (Some(hat), None));
        r.wear(&[hair]);
        r.pass(10_000);
        assert_eq!((r.on(HAT), r.on(HAIR), r.saved), (Some(0), None, 2));
        r.wear(&[cut]);
        r.pass(10_000);
        assert_eq!(r.on(HAIR), Some(cut));
    }

    #[test]
    fn unknown_pieces_a_ride_and_another_body_change_nothing() {
        let mut r = Run::new(&[nth(TOP, 0)]);
        r.wear(&[nth(TOP, 0), 0xDEAD_BEEF]);
        r.pass(10_000);
        r.g.gait.in_vehicle = true;
        r.wear(&[nth(TOP, 0), nth(HAT, 0)]);
        r.pass(10_000);
        r.g.gait.in_vehicle = false;
        r.wear(&[nth(TOP, 0)]);
        r.pass(10_000);
        // Dressed again by us.
        r.k.restart();
        r.wear(&[nth(TOP, 0), nth(JACKET, 0)]);
        r.pass(10_000);
        assert_eq!(r.saved, 0);
    }

    #[test]
    fn what_changed_is_sent_until_the_server_has_it_one_at_a_time() {
        let look = Look::plain(LUCIA);
        let mut s = Saver::default();
        assert!(s.step(0, None).is_none() && !s.busy());
        s.keep(4, look);
        s.keep_money(4, (900, 0));
        let (first, ask) = s.step(0, None).unwrap();
        assert_eq!(ask, Ask::Change { id: 4, look });
        assert!(s.step(1_000, None).is_none(), "waits for the answer");
        let busy = Answer { ask: first, result: Err("server busy".into()) };
        assert!(s.step(1_100, Some(&busy)).is_none());
        let (second, ask) = s.step(3_200, Some(&busy)).unwrap();
        assert!(first != second && matches!(ask, Ask::Change { .. }));
        let (third, _) = s.step(20_000, Some(&busy)).expect("no answer: again");
        let (fourth, ask) = s.step(20_100, Some(&Answer { ask: third, result: Ok(4) })).expect("then the money");
        assert_eq!(ask, Ask::Money { id: 4, money: 900, due: 0 });
        // Spent while the last amount is on its way: sent after it.
        s.keep_money(4, (700, 0));
        assert!(s.step(20_200, None).is_none());
        let (fifth, ask) = s.step(20_300, Some(&Answer { ask: fourth, result: Ok(4) })).unwrap();
        assert_eq!(ask, Ask::Money { id: 4, money: 700, due: 0 });
        assert!(s.step(20_400, Some(&Answer { ask: fifth, result: Err("money not allowed".into()) })).is_none());
        assert!(s.step(90_000, None).is_none() && !s.busy());
        assert_eq!((s.look_of(4), s.look_of(5), s.money_of(4)), (Some(look), None, Some((700, 0))));
        s.keep_money(5, (1, 0));
        assert_eq!((s.look_of(4), s.look_of(5)), (None, None), "another character");
        s.forget();
        assert_eq!(s.money_of(5), None);
    }

    #[test]
    fn a_server_that_never_answers_is_not_asked_for_ever() {
        let mut s = Saver::default();
        s.keep_money(4, (900, 0));
        let asked = (0..4_000).filter(|i| s.step(i * 1_000, None).is_some()).count();
        assert_eq!(asked, SAVE_TRIES as usize);
        assert!(!s.busy());
    }
}
