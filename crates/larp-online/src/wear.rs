//! The clothes one wears, put on and taken off one by one: from the menu's own page ([`crate::hub`])
//! or from the game's inventory ([`crate::marks`]). What is off is part of the character's look,
//! which the server keeps and every other game shows; what it was is remembered beside it by the
//! server too ([`sack::OFF`]), so that it goes back on as it was, in another game as well. Who wears
//! nothing is seen in underwear ([`crate::dress`]).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

use seventh_house::sack;
use seventh_proto::Look;
use seventh_proto::look::{BAG, BOTTOM, DRESS, GLOVES, JACKET, SHIRT, SHOES, TOP, WATCH, Worn};
use seventh_proto::phone::{Call, Says};
use seventh_proto::wardrobe;

use crate::body::Body;
use crate::dress::slot_of;
use crate::natives::{Entity, Game};

/// What comes off one by one, from the top down. Hats, glasses and masks are things of the inventory.
pub const CLOTHES: [u8; 9] = [JACKET, SHIRT, TOP, DRESS, BOTTOM, SHOES, GLOVES, WATCH, BAG];
/// A wish the body has no time for is dropped after so long.
const WISH_MS: u64 = 10_000;
const ANSWER_MS: u64 = 8_000;
const READ_MS: u64 = 400;
/// The page is no longer open when nobody asked for it this long.
const WATCHED_MS: u64 = 1_000;
const CALL_WEAR: u32 = 0x7100_0000;

/// One line of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub slot: u8,
    pub name: String,
    pub on: bool,
    /// The person came with it and the wardrobe does not know it: off, it could not go back on.
    pub stays: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    /// This piece, which the game may have taken off already.
    Off(u8, u32),
    /// As it was.
    On(u8),
    Turn(u8),
    AllOn,
    Put(u8, Worn),
}

#[derive(Default)]
struct Board {
    pieces: Vec<Piece>,
    wishes: Vec<Wish>,
    watched: u64,
}

#[cfg(not(test))]
fn board() -> MutexGuard<'static, Board> {
    static BOARD: Mutex<Board> = Mutex::new(Board { pieces: Vec::new(), wishes: Vec::new(), watched: 0 });
    BOARD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Each test has its own.
#[cfg(test)]
fn board() -> MutexGuard<'static, Board> {
    thread_local!(static BOARD: &'static Mutex<Board> = Box::leak(Box::default()));
    BOARD.with(|b| *b).lock().unwrap_or_else(|e| e.into_inner())
}

/// The page is open: it is kept as things are.
pub fn watch(now: u64) {
    board().watched = now;
}

pub fn pieces() -> Vec<Piece> {
    board().pieces.clone()
}

pub fn ask(wish: Wish) {
    board().wishes.push(wish);
}

/// What was asked of the body, until it shows.
#[derive(Debug)]
struct Trying {
    want: Look,
    /// What was remembered before.
    was: BTreeMap<u8, Worn>,
}

#[derive(Debug, Default)]
pub struct Wear {
    id: i64,
    /// What is off, as it was.
    off: BTreeMap<u8, Worn>,
    /// The server said what it remembers.
    known: bool,
    to_tell: bool,
    asked: Option<(u32, u64)>,
    count: u32,
    wishes: VecDeque<(Wish, u64)>,
    trying: Option<Trying>,
    read_at: u64,
}

impl Wear {
    /// Nobody's body, or another way into the world.
    pub fn off(&mut self) {
        *self = Wear { count: self.count, ..Wear::default() };
        let mut b = board();
        (b.pieces, b.wishes) = Default::default();
    }

    /// Once a frame in the character's body: does what is wanted as soon as it can, and says what the
    /// server is to remember, always before the look that goes with it.
    pub fn step(&mut self, g: &mut impl Game, now: u64, id: i64, ped: Entity, body: &mut Body, said: &VecDeque<Says>, from_menu: impl Iterator<Item = Wish>) -> Option<Call> {
        if self.id != id {
            self.off();
            self.id = id;
        }
        let (asked, watched) = {
            let mut b = board();
            (std::mem::take(&mut b.wishes), now.saturating_sub(b.watched) < WATCHED_MS)
        };
        let moved = !asked.is_empty();
        self.wishes.extend(asked.into_iter().chain(from_menu).map(|w| (w, now + WISH_MS)));
        self.hear(said, now);
        if !self.known {
            return self.call(now, None);
        }
        if let Some(t) = self.trying.take_if(|_| !body.is_trying()) {
            if *body.look() != t.want {
                self.off = t.was;
                self.to_tell = true;
                crate::shops::tell_player("Cette pièce ne s'enlève pas et ne se met pas sur ce personnage.");
            }
        } else if self.trying.is_none() {
            // Something else was put on there since.
            let look = *body.look();
            let n = self.off.len();
            self.off.retain(|&s, _| look.is_bare(s));
            self.to_tell |= n != self.off.len();
            if let Some(&(wish, until)) = self.wishes.front()
                && (self.fulfil(g, ped, body, wish) || now >= until)
            {
                self.wishes.pop_front();
            }
        }
        if watched && (moved || now >= self.read_at) {
            self.read_at = now + READ_MS;
            let list = self.list(g, ped, body.look());
            board().pieces = list;
        }
        if !self.to_tell {
            return None;
        }
        let off = self.off.iter().map(|(&slot, w)| (slot, w.item, w.variant)).collect();
        self.call(now, Some(off))
    }

    /// One question at a time: the memory as it is, or what it was.
    fn call(&mut self, now: u64, off: Option<Vec<(u8, u32, u32)>>) -> Option<Call> {
        // A change goes at once: the look that goes with it comes after.
        if off.is_none() && self.asked.is_some_and(|a| now < a.1) {
            return None;
        }
        self.count = (self.count + 1) % 0xFFFF;
        let number = CALL_WEAR + self.count;
        self.asked = Some((number, now + ANSWER_MS));
        self.to_tell = false;
        let body = serde_json::to_string(&sack::Off { off }).unwrap_or_default();
        Some(Call { number, route: sack::OFF.into(), body })
    }

    fn hear(&mut self, said: &VecDeque<Says>, now: u64) {
        let Some((number, until)) = self.asked else { return };
        let Some(says) = said.iter().rfind(|s| s.number == number) else {
            if now >= until {
                // Said again, or asked again.
                (self.asked, self.to_tell) = (None, self.known);
            }
            return;
        };
        if let (false, true, Ok(all)) = (self.known, says.ok, serde_json::from_str::<Vec<(u8, u32, u32)>>(&says.body)) {
            self.off = all.into_iter().map(|(slot, item, variant)| (slot, Worn { item, variant })).collect();
            self.known = true;
        } else if !self.known {
            // An older server remembers nothing: for this time in the world only, then.
            self.known = says.body == "unknown route";
        }
        if self.known && (says.ok || says.body == "unknown route") {
            self.asked = None;
        } else if now >= until {
            (self.asked, self.to_tell) = (None, self.known);
        }
    }

    /// What is worn in a slot: chosen, else what the person came with.
    fn worn(&self, drawn: &[crate::clothes::Drawn], look: &Look, slot: u8) -> Option<Worn> {
        if let Some(w) = look.worn[slot as usize] {
            return Some(w).filter(|w| w.item != 0);
        }
        let here = || drawn.iter().filter(|d| d.item != 0 && slot_of(d) == Some(slot) && !wardrobe::is_sack(d.item));
        let known = here().find(|d| fits(d.item, look)).or_else(|| here().next());
        known.map(|d| Worn { item: d.item, variant: d.state })
    }

    fn list(&self, g: &mut impl Game, ped: Entity, look: &Look) -> Vec<Piece> {
        let drawn = g.drawn(ped).unwrap_or_default();
        let line = |slot: u8| {
            let on = self.worn(&drawn, look, slot);
            let w = on.or_else(|| self.off.get(&slot).copied().filter(|_| look.is_bare(slot)))?;
            let name = wardrobe::piece(w.item).map_or_else(|| "Une pièce du personnage".into(), |p| p.name.to_string());
            Some(Piece { slot, name, on: on.is_some(), stays: !fits(w.item, look) })
        };
        CLOTHES.into_iter().filter_map(line).collect()
    }

    /// Whether there is nothing more to do for it.
    fn fulfil(&mut self, g: &mut impl Game, ped: Entity, body: &mut Body, wish: Wish) -> bool {
        let Some(drawn) = g.drawn(ped) else { return false };
        let (mut look, mut off) = (*body.look(), self.off.clone());
        let wish = match wish {
            Wish::Turn(slot) => self.worn(&drawn, &look, slot).map_or(Wish::On(slot), |w| Wish::Off(slot, w.item)),
            other => other,
        };
        match wish {
            Wish::Off(slot, item) => {
                let w = self.worn(&drawn, &look, slot).unwrap_or(Worn { item, variant: 0 });
                if look.is_bare(slot) || !fits(w.item, &look) {
                    return true;
                }
                take_off(&mut look, &mut off, slot, w);
            }
            Wish::AllOn => {
                let all: Vec<(u8, Worn)> = off.iter().map(|(&s, &w)| (s, w)).collect();
                let halves = |s: u8| matches!(s, TOP | SHIRT | BOTTOM);
                let on = |s: u8| self.worn(&drawn, &look, s).is_some();
                // What one has on goes before what is off, and two halves before a dress.
                let dress = on(DRESS);
                let split = [TOP, SHIRT, BOTTOM].into_iter().any(on) || all.iter().any(|(s, _)| halves(*s));
                for (slot, w) in all.into_iter().filter(|&(s, _)| !(halves(s) && dress || s == DRESS && split)) {
                    self.put(&drawn, &mut look, &mut off, slot, w);
                }
            }
            Wish::On(slot) => match off.get(&slot).copied() {
                Some(w) => self.put(&drawn, &mut look, &mut off, slot, w),
                None => return true,
            },
            // It is on already, in the colour it has.
            Wish::Put(slot, w) if look.worn[slot as usize].is_some_and(|on| on.item == w.item) => return true,
            Wish::Put(slot, w) => self.put(&drawn, &mut look, &mut off, slot, w),
            Wish::Turn(_) => {}
        }
        if look == *body.look() || !look.allowed() {
            return true;
        }
        if !body.try_on(look) {
            return false;
        }
        let was = std::mem::replace(&mut self.off, off);
        self.to_tell = was != self.off;
        self.trying = Some(Trying { want: look, was });
        true
    }

    /// A dress and two halves are not worn together: what gives way is off, as if taken off.
    fn put(&self, drawn: &[crate::clothes::Drawn], look: &mut Look, off: &mut BTreeMap<u8, Worn>, slot: u8, w: Worn) {
        let gives_way: &[u8] = match slot {
            DRESS => &[TOP, SHIRT, BOTTOM],
            TOP | SHIRT | BOTTOM => &[DRESS],
            _ => &[],
        };
        for &s in gives_way {
            if let Some(w) = self.worn(drawn, look, s).filter(|w| fits(w.item, look)) {
                take_off(look, off, s, w);
            }
        }
        look.wear(slot, Some(w));
        off.remove(&slot);
    }
}

fn take_off(look: &mut Look, off: &mut BTreeMap<u8, Worn>, slot: u8, w: Worn) {
    look.wear(slot, Some(Worn::default()));
    off.insert(slot, w);
}

fn fits(item: u32, look: &Look) -> bool {
    wardrobe::piece(item).is_some_and(|p| p.fits(look.man))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bag::{Bag, Piece as Entry};
    use crate::clothes::Drawn;
    use crate::marks::Marks;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::look::HAT;
    use seventh_proto::wardrobe::JASON;

    struct Run {
        g: FakeGame,
        m: Marks,
        w: Wear,
        body: Body,
        now: u64,
        looks: Vec<Look>,
        /// The server's.
        off: Vec<(u8, u32, u32)>,
        said: VecDeque<Says>,
        calls: usize,
    }

    fn piece(slot: u8, n: usize) -> u32 {
        wardrobe::pieces(slot, true).nth(n).unwrap().item
    }

    fn dressed(slots: &[u8]) -> Look {
        let mut look = Look { model: JASON, man: true, ..Look::default() };
        slots.iter().for_each(|&s| look.wear(s, Some(Worn { item: piece(s, 0), variant: 3 })));
        look
    }

    /// A game in which that man has a body, and can wear what the wardrobe has for him.
    pub(crate) fn fitted(g: &mut FakeGame) {
        g.loaded_models.insert(JASON);
        for slot in CLOTHES.into_iter().chain([HAT]) {
            g.wearable.extend(wardrobe::pieces(slot, true).map(|p| (p.item, crate::dress::category_of(slot))));
        }
        g.wearable.extend(wardrobe::plain(true, false).iter().map(|&i| (i, crate::clothes::joaat("", "undies"))));
        let d = |item, category: &str| Drawn { item, category: crate::clothes::joaat("", category), state: 0 };
        g.people.insert(JASON, vec![d(1, "bodyuppers"), d(2, "bodylowers")]);
    }

    impl Run {
        fn new(look: Look, entries: &[(u32, bool)]) -> Run {
            let mut g = FakeGame::in_world();
            fitted(&mut g);
            g.bag = Some(Bag::default());
            let (m, w, body) = (Marks::default(), Wear::default(), Body::new(look));
            let mut r = Run { g, m, w, body, now: 0, looks: vec![], off: vec![], said: VecDeque::new(), calls: 0 };
            r.w.off();
            r.run(2_000);
            // The inventory is another one in another body.
            r.g.bag = Some(Bag { pieces: entries.iter().map(|&(item, worn)| Entry { item, slot: 1, worn }).collect(), ..Bag::default() });
            r.m.off();
            r.run(6_000);
            assert!(r.body.changed() && r.body.settled() && r.w.known && r.looks.is_empty());
            r
        }

        fn run(&mut self, ms: u64) {
            for _ in 0..ms / 50 {
                self.now += 50;
                let me = self.g.player.unwrap();
                self.body.step(&mut self.g, self.now, me);
                self.looks.extend(self.body.take_new_look());
                if !self.body.changed() {
                    self.m.off();
                    self.w.off();
                    continue;
                }
                watch(self.now);
                if self.now.is_multiple_of(500) {
                    let bag = self.g.belongings().unwrap();
                    self.m.read(&mut self.g, self.now, me, &self.body, &bag);
                }
                self.m.step(&mut self.g, self.now, me, &mut self.body);
                let wishes = self.m.take_clothes();
                if let Some(c) = self.w.step(&mut self.g, self.now, 4, me, &mut self.body, &self.said, wishes) {
                    self.calls += 1;
                    assert_eq!(c.route, sack::OFF);
                    if let Some(off) = serde_json::from_str::<sack::Off>(&c.body).unwrap().off {
                        self.off = off;
                    }
                    self.said.push_back(Says { number: c.number, ok: true, body: serde_json::to_string(&self.off).unwrap() });
                }
            }
        }

        fn has(&mut self, item: u32) -> bool {
            let me = self.g.player.unwrap();
            self.g.drawn(me).unwrap_or_default().iter().any(|d| d.item == item)
        }

        fn is_on(&self, slot: u8) -> Option<bool> {
            pieces().iter().find(|p| p.slot == slot).map(|p| p.on)
        }

        fn mark(&mut self, item: u32, worn: bool) {
            self.g.bag.as_mut().unwrap().pieces.iter_mut().filter(|p| p.item == item).for_each(|p| p.worn = worn);
        }
    }

    #[test]
    fn each_piece_goes_off_and_back_on_as_it_was() {
        for slot in [JACKET, SHIRT, BOTTOM, SHOES, GLOVES, WATCH] {
            let look = dressed(&[JACKET, SHIRT, BOTTOM, SHOES, GLOVES, WATCH]);
            let item = piece(slot, 0);
            let mut r = Run::new(look, &[]);
            assert_eq!((r.has(item), r.is_on(slot)), (true, Some(true)), "slot {slot}");
            ask(Wish::Turn(slot));
            r.run(3_000);
            assert_eq!((r.has(item), r.is_on(slot)), (false, Some(false)), "slot {slot}");
            assert!(r.looks.last().unwrap().is_bare(slot) && r.looks.last().unwrap().allowed(), "the server has it so");
            assert_eq!(r.off, [(slot, item, 3)]);
            ask(Wish::Turn(slot));
            r.run(3_000);
            assert_eq!((r.has(item), r.is_on(slot)), (true, Some(true)));
            assert_eq!((*r.looks.last().unwrap(), r.off.len()), (look, 0), "as it was");
            let calls = r.calls;
            r.run(20_000);
            assert!(r.calls == calls && r.looks.len() == 2, "and nothing more is said");
        }
    }

    #[test]
    fn everything_off_is_underwear_and_all_of_it_comes_back() {
        let slots = [JACKET, SHIRT, BOTTOM, SHOES];
        let look = dressed(&slots);
        let mut r = Run::new(look, &[]);
        slots.iter().for_each(|&s| ask(Wish::Turn(s)));
        r.run(8_000);
        assert!(slots.iter().all(|&s| !r.has(piece(s, 0))));
        assert!(wardrobe::plain(true, false).iter().any(|&i| r.has(i)), "never nothing at all");
        // In another game, or after another loading screen: the server remembers.
        r.w.off();
        r.run(1_000);
        ask(Wish::AllOn);
        r.run(8_000);
        assert_eq!((*r.body.look(), r.off.len()), (look, 0));
        assert!(!wardrobe::plain(true, false).iter().any(|&i| r.has(i)));
    }

    #[test]
    fn a_piece_sold_since_is_not_undone_by_what_was_off() {
        let mut r = Run::new(dressed(&[SHOES]), &[]);
        ask(Wish::Turn(SHOES));
        r.run(3_000);
        let mut look = *r.body.look();
        look.wear(SHOES, Some(Worn { item: piece(SHOES, 1), variant: 0 }));
        assert!(r.body.try_on(look));
        r.run(3_000);
        assert_eq!((r.off.len(), r.is_on(SHOES)), (0, Some(true)));
        ask(Wish::AllOn);
        r.run(3_000);
        assert!(r.has(piece(SHOES, 1)) && !r.has(piece(SHOES, 0)));
    }

    #[test]
    fn what_the_person_came_in_and_nobody_knows_stays() {
        let mut r = Run::new(dressed(&[]), &[]);
        let me = r.g.player.unwrap();
        r.g.drawn.get_mut(&me).unwrap().push(Drawn { item: 77, category: crate::dress::category_of(SHOES), state: 0 });
        r.run(1_000);
        assert!(pieces().iter().any(|p| p.slot == SHOES && p.stays && p.on));
        ask(Wish::Turn(SHOES));
        r.run(3_000);
        assert!(r.has(77) && r.looks.is_empty());
    }

    #[test]
    fn the_games_inventory_takes_clothes_off_and_puts_them_on() {
        let (shirt, shoes, other) = (piece(SHIRT, 0), piece(SHOES, 0), piece(SHOES, 1));
        let look = dressed(&[SHIRT, SHOES]);
        let mut r = Run::new(look, &[(shirt, true), (shoes, true), (other, false)]);
        r.mark(shirt, false);
        r.run(3_000);
        assert!(!r.has(shirt) && r.body.look().is_bare(SHIRT));
        r.mark(shirt, true);
        r.run(3_000);
        assert_eq!(*r.body.look(), look, "in its colour");
        // Another pair from the inventory.
        r.mark(shoes, false);
        r.mark(other, true);
        r.run(3_000);
        assert!(r.has(other) && !r.has(shoes));
        assert_eq!(r.body.look().worn[SHOES as usize].unwrap().item, other);
    }

    #[test]
    fn the_game_that_dresses_a_story_character_is_not_listened_to() {
        let slots = [JACKET, SHIRT, BOTTOM, SHOES];
        let look = dressed(&slots);
        let entries: Vec<(u32, bool)> = slots.iter().map(|&s| (piece(s, 0), true)).collect();
        let mut r = Run::new(look, &entries);
        slots.iter().for_each(|&s| r.mark(piece(s, 0), false));
        r.run(5_000);
        assert!(slots.iter().all(|&s| r.has(piece(s, 0))) && *r.body.look() == look);
        // Nor is a shop that put something else on.
        let mut new = look;
        new.wear(SHOES, Some(Worn { item: piece(SHOES, 1), variant: 0 }));
        r.mark(piece(SHOES, 0), true);
        r.run(1_000);
        assert!(r.body.try_on(new));
        r.mark(piece(SHOES, 0), false);
        r.run(3_000);
        assert!(r.has(piece(SHOES, 1)));
    }
}
