//! Taking a mask off in the game's own inventory menu. The inventory has the character's clothes
//! with a mark on those that are worn; the body is drawn with pieces of its own. For the story's
//! characters the game keeps the two alike. Ours are made as any passer-by is and dressed piece
//! by piece ([`crate::dress`]), which writes nothing in the inventory, and a mark that changes there
//! was seen to change nothing on such a body (FasterMP and Kerosene, see CREDITS.md).
//!
//! So a mark that changes is read here as what the player wants, and done on the body the way the
//! shops do it: then it is the character's look, which the server keeps and every other game
//! shows. The marks as they are when a body is new are the start, not a wish.
//!
//! Hats, glasses and masks are done here; what is clothing goes to [`crate::wear`], which also
//! knows what to put under it.

use std::collections::{BTreeMap, BTreeSet};

use seventh_proto::look::{GLASSES, HAT, MASK, SLOTS, Worn};
use seventh_proto::wardrobe;

use crate::bag::{Bag, Piece};
use crate::body::Body;
use crate::natives::{Entity, Game};
use crate::wear::{CLOTHES, Wish as Wear};

/// What goes on and off alone.
const LOOSE: [u8; 3] = [HAT, GLASSES, MASK];
/// So many clothes changed at once are the game's own doing, which dresses a story character.
const STORY_CLOTHES: usize = 3;
/// A wish the body has no time for is dropped after so long.
const WISH_MS: u64 = 10_000;
const CHECK_MS: u64 = 2_000;
const SAID_MOST: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Wish {
    slot: u8,
    /// The default: nothing there.
    want: Worn,
    until: u64,
}

#[derive(Debug, Default)]
pub struct Marks {
    ped: Option<Entity>,
    /// The entries at the last reading, by their items.
    last: Option<BTreeMap<u32, Piece>>,
    /// Missing at that reading: gone if they are at the next one too.
    missing: BTreeSet<u32>,
    wishes: Vec<Wish>,
    /// What came off each place, to go back on as it was.
    off: [Option<Worn>; SLOTS],
    /// Taken off: looked at again then, and whether the piece itself was taken off since.
    check: Option<(u8, u64, bool)>,
    said: u32,
    /// What the menu wants of the clothes, for [`crate::wear`].
    clothes: Vec<Wear>,
}

impl Marks {
    pub fn take_clothes(&mut self) -> std::vec::Drain<'_, Wear> {
        self.clothes.drain(..)
    }

    /// Not in the character's body.
    pub fn off(&mut self) {
        *self = Marks { said: self.said, ..Marks::default() };
    }

    fn may_say(&mut self) -> bool {
        self.said += 1;
        self.said <= SAID_MOST
    }

    /// With each reading of the inventory.
    pub fn read(&mut self, g: &mut impl Game, now: u64, ped: Entity, body: &Body, bag: &Bag) {
        if self.ped != Some(ped) {
            self.off();
            self.ped = Some(ped);
        }
        // A helmet goes on for a ride and off after it.
        if g.is_dead(ped) || g.screen_faded_out() || g.gait(ped).in_vehicle {
            (self.last, self.missing) = (None, BTreeSet::new());
            return;
        }
        let mut is: BTreeMap<u32, Piece> = bag.pieces.iter().map(|p| (p.item, *p)).collect();
        let Some(was) = self.last.take() else {
            if self.may_say() {
                let drawn = g.drawn(ped).unwrap_or_default();
                let list: Vec<String> = is.values().map(|p| format!("{:08x}{}", p.item, if p.worn { " worn" } else { "" })).collect();
                let on: Vec<String> = drawn.iter().filter(|d| loose(d.item).is_some()).map(|d| format!("{:08x}", d.item)).collect();
                tracing::info!("online: marks: {} piece(s) of clothing in the inventory ({}); drawn on the body: {}", is.len(), list.join(", "), on.join(", "));
            }
            self.last = Some(is);
            return;
        };
        for p in was.values().filter(|p| !bag.pieces.iter().any(|b| b.item == p.item)) {
            if self.missing.insert(p.item) {
                is.insert(p.item, *p);
            }
        }
        self.missing.retain(|i| is.contains_key(i) && !bag.pieces.iter().any(|b| b.item == *i));
        for item in was.keys().chain(is.keys()).copied().collect::<BTreeSet<u32>>() {
            let worn = |m: &BTreeMap<u32, Piece>| m.get(&item).map(|p| p.worn);
            if worn(&was) != worn(&is) && self.may_say() {
                let word = |w| match w {
                    None => "not there",
                    Some(false) => "not worn",
                    Some(true) => "worn",
                };
                tracing::info!(
                    "online: marks: {item:08x} ({}) was {}, now {}",
                    wardrobe::piece(item).map_or("not in the wardrobe", |p| p.name),
                    word(worn(&was)),
                    word(worn(&is))
                );
            }
        }
        for slot in LOOSE {
            let on = |m: &BTreeMap<u32, Piece>| m.values().find(|p| p.worn && loose(p.item) == Some(slot)).map(|p| p.item);
            let (before, after) = (on(&was), on(&is));
            if before == after {
                continue;
            }
            let there = self.drawn_at(g, ped, slot);
            let want = match after {
                None if there.is_empty() => continue,
                None => {
                    self.off[slot as usize] = body.look().worn[slot as usize].filter(|w| w.item != 0).or(there.first().copied());
                    Worn::default()
                }
                Some(item) if there.iter().any(|w| w.item == item) => continue,
                // Back on: as it was, for the entry may be another than the piece that was drawn.
                Some(item) => match self.off[slot as usize].take().filter(|_| before.is_none()) {
                    Some(_) if !there.is_empty() => continue,
                    Some(w) => w,
                    None => Worn { item, variant: 0 },
                },
            };
            self.wishes.retain(|w| w.slot != slot);
            self.wishes.push(Wish { slot, want, until: now + WISH_MS });
        }
        let on = |m: &BTreeMap<u32, Piece>, slot: u8| m.values().find(|p| p.worn && in_slot(p.item) == Some(slot)).map(|p| p.item);
        let changed = CLOTHES.map(|s| (s, on(&was, s), on(&is, s))).into_iter().filter(|c| c.1 != c.2);
        let wishes: Vec<Wear> = changed
            .filter_map(|(slot, before, after)| match after {
                None => before.map(|item| Wear::Off(slot, item)),
                // The entry may be another than the piece that came off.
                Some(_) if before.is_none() && body.look().is_bare(slot) => Some(Wear::On(slot)),
                Some(item) => Some(Wear::Put(slot, Worn { item, variant: 0 })),
            })
            .collect();
        if !wishes.is_empty() && wishes.len() < STORY_CLOTHES {
            let drawn = g.drawn(ped).unwrap_or_default();
            let shows = |item: u32| drawn.iter().any(|d| d.item == item);
            // What is as the menu says already, or was replaced by something a shop sold, is no wish.
            let wanted = |w: &Wear| match *w {
                Wear::Put(_, p) => !shows(p.item),
                Wear::Off(slot, item) => shows(item) || body.look().worn[slot as usize].is_none_or(|w| w.item == item),
                _ => true,
            };
            self.clothes.extend(wishes.into_iter().filter(wanted));
        }
        self.last = Some(is);
    }

    fn drawn_at(&self, g: &mut impl Game, ped: Entity, slot: u8) -> Vec<Worn> {
        let drawn = g.drawn(ped).unwrap_or_default();
        drawn.iter().filter(|d| loose(d.item) == Some(slot)).map(|d| Worn { item: d.item, variant: d.state }).collect()
    }

    /// Once a frame: does what is wanted as soon as the body can.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, body: &mut Body) {
        if self.ped != Some(ped) {
            return;
        }
        if let Some((slot, at, again)) = self.check.filter(|c| now >= c.1) {
            let left = self.drawn_at(g, ped, slot);
            self.check = None;
            if body.look().worn[slot as usize] != Some(Worn::default()) || left.is_empty() {
                // Off, or put on again since.
            } else if again {
                tracing::warn!("online: marks: {:08x} is still drawn after it was taken off twice", left[0].item);
            } else {
                left.iter().for_each(|w| g.take_piece_off(ped, w.item));
                self.check = Some((slot, at + CHECK_MS, true));
            }
        }
        let Some(&w) = self.wishes.first() else { return };
        let mut look = *body.look();
        look.wear(w.slot, Some(w.want));
        let bare = w.want == Worn::default();
        let done = if look == *body.look() {
            // Bare by choice, and yet something is drawn there: that itself comes off.
            if bare {
                self.drawn_at(g, ped, w.slot).iter().for_each(|w| g.take_piece_off(ped, w.item));
            }
            true
        } else {
            body.try_on(look)
        };
        if done {
            tracing::info!("online: marks: {} in the inventory: {}", if bare { "taken off" } else { "put on" }, if bare { "off the body too".into() } else { format!("{:08x} on the body", w.want.item) });
            if bare {
                self.check = Some((w.slot, now + CHECK_MS, false));
            }
            self.wishes.remove(0);
        } else if now >= w.until || !look.allowed() {
            tracing::info!("online: marks: {:08x} could not go on the body", w.want.item);
            self.wishes.remove(0);
        }
    }
}

fn in_slot(item: u32) -> Option<u8> {
    wardrobe::piece(item).map(|p| p.slot)
}

fn loose(item: u32) -> Option<u8> {
    in_slot(item).filter(|s| LOOSE.contains(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clothes::Drawn;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::Look;

    struct Run {
        g: FakeGame,
        m: Marks,
        body: Body,
        now: u64,
        looks: Vec<Look>,
    }

    fn pieces(slot: u8) -> (u32, u32) {
        let mut all = wardrobe::pieces(slot, true);
        (all.next().unwrap().item, all.next().unwrap().item)
    }

    impl Run {
        /// In a body dressed as `look`.
        fn new(look: Look, entries: &[(u32, bool)]) -> Run {
            let mut g = FakeGame::in_world();
            g.loaded_models.insert(look.model);
            for slot in LOOSE {
                for p in wardrobe::pieces(slot, true) {
                    g.wearable.insert(p.item, crate::dress::category_of(slot));
                }
            }
            g.bag = Some(Bag::default());
            let mut r = Run { g, m: Marks::default(), body: Body::new(look), now: 0, looks: vec![] };
            r.run(2_000);
            r.g.bag = Some(Bag { pieces: entries.iter().map(|&(item, worn)| Piece { item, slot: 1, worn }).collect(), ..Bag::default() });
            r.m.off();
            r.run(6_000);
            assert!(r.body.changed() && r.body.settled() && r.looks.is_empty());
            r
        }

        fn run(&mut self, ms: u64) {
            for _ in 0..ms / 50 {
                self.now += 50;
                let me = self.g.player.unwrap();
                self.body.step(&mut self.g, self.now, me);
                self.looks.extend(self.body.take_new_look());
                if !self.body.changed() {
                    continue;
                }
                if self.now % 500 == 0 {
                    let bag = self.g.belongings().unwrap();
                    self.m.read(&mut self.g, self.now, me, &self.body, &bag);
                }
                self.m.step(&mut self.g, self.now, me, &mut self.body);
            }
        }

        fn mark(&mut self, item: u32, worn: bool) {
            self.g.bag.as_mut().unwrap().pieces.iter_mut().filter(|p| p.item == item).for_each(|p| p.worn = worn);
        }

        fn has(&mut self, item: u32) -> bool {
            let me = self.g.player.unwrap();
            self.g.drawn(me).unwrap_or_default().iter().any(|d| d.item == item)
        }
    }

    fn man(slot: u8, item: u32) -> Look {
        let mut look = Look { model: wardrobe::JASON, man: true, ..Look::default() };
        look.wear(slot, Some(Worn { item, variant: 3 }));
        look
    }

    #[test]
    fn what_the_menu_takes_off_goes_off_the_body_and_back_on() {
        for slot in LOOSE {
            let (item, _) = pieces(slot);
            let mut r = Run::new(man(slot, item), &[(item, true)]);
            assert!(r.has(item), "slot {slot}");
            r.mark(item, false);
            r.run(1_500);
            assert!(!r.has(item), "slot {slot}");
            assert_eq!(r.looks.last().unwrap().worn[slot as usize], Some(Worn::default()), "the server is told it is bare");
            r.run(20_000);
            assert!(!r.has(item) && r.looks.len() == 1, "and it stays off");
            r.mark(item, true);
            r.run(1_500);
            assert!(r.has(item));
            assert_eq!(r.looks.last().unwrap().worn[slot as usize], Some(Worn { item, variant: 3 }), "as it was");
        }
    }

    #[test]
    fn a_mask_the_look_knows_nothing_of_comes_off_too() {
        let (item, other) = pieces(MASK);
        // The person's own, and the inventory calls it something else.
        let mut r = Run::new(Look { model: wardrobe::JASON, man: true, ..Look::default() }, &[(other, true)]);
        let me = r.g.player.unwrap();
        r.g.drawn.entry(me).or_default().push(Drawn { item, category: crate::dress::category_of(MASK), state: 0 });
        r.run(1_000);
        r.mark(other, false);
        r.run(1_500);
        assert!(!r.has(item));
        assert_eq!(r.body.look().worn[MASK as usize], Some(Worn::default()));
    }

    #[test]
    fn the_first_reading_and_one_missing_entry_change_nothing() {
        let (item, other) = pieces(HAT);
        let mut r = Run::new(man(HAT, item), &[(other, false)]);
        r.run(3_000);
        assert!(r.has(item), "not worn from the start: not a wish");
        r.g.bag = Some(Bag { pieces: vec![Piece { item, slot: 1, worn: true }], ..Bag::default() });
        r.run(1_000);
        let bag = r.g.bag.replace(Bag::default());
        r.run(500);
        r.g.bag = bag;
        r.run(3_000);
        assert!(r.has(item) && r.looks.is_empty());
        r.g.bag = Some(Bag::default());
        r.run(3_000);
        assert!(!r.has(item), "thrown away");
    }

    #[test]
    fn another_piece_chosen_there_takes_its_place() {
        let (item, other) = pieces(GLASSES);
        let mut r = Run::new(man(GLASSES, item), &[(item, true), (other, false)]);
        r.mark(item, false);
        r.mark(other, true);
        r.run(1_500);
        assert!(r.has(other) && !r.has(item));
        assert_eq!(r.looks.last().unwrap().worn[GLASSES as usize].unwrap().item, other);
    }
}
