//! What a character looks like: one of the game's people, in one of their looks, how the body is
//! built, and what was chosen for each slot. It fits one APPEARANCE node, so everyone who sees the
//! player gets it with the rest.
//!
//! Bytes: version 2, u8 sex (1: a man), u64 model and u32 preset (who they are), u8 count,
//! [`FIGURES`] × i8, then for each slot chosen u8 slot, u32 item, u32 variant. Version 1 had no
//! build: it is read as one left alone.

use crate::wardrobe;

const VERSION: u8 = 2;
const HEAD: usize = 15;
const EACH: usize = 9;

pub const HAIR: u8 = 0;
pub const HAIR_COLOUR: u8 = 1;
pub const BEARD: u8 = 2;
pub const HAT: u8 = 3;
pub const GLASSES: u8 = 4;
pub const MASK: u8 = 5;
/// T-shirts and tank tops.
pub const TOP: u8 = 6;
/// Shirts and sweatshirts.
pub const SHIRT: u8 = 7;
pub const JACKET: u8 = 8;
pub const DRESS: u8 = 9;
/// Trousers, shorts and skirts.
pub const BOTTOM: u8 = 10;
pub const UNDERWEAR: u8 = 11;
pub const SHOES: u8 = 12;
pub const GLOVES: u8 = 13;
pub const WATCH: u8 = 14;
pub const BAG: u8 = 15;
/// Three tattoos, any three: the game says of none where on the body it is.
pub const TATTOO: u8 = 16;
pub const TATTOOS: u8 = 3;
pub const SLOTS: usize = 19;

pub const fn is_tattoo(slot: u8) -> bool {
    slot >= TATTOO && slot < TATTOO + TATTOOS
}

/// The slot a slot's pieces are listed under: the three tattoos share one list.
pub const fn listed(slot: u8) -> u8 {
    if is_tattoo(slot) { TATTOO } else { slot }
}

/// How the body is built: each from -[`FIGURE_MOST`] to [`FIGURE_MOST`], 0 as the body is.
pub const SIZE: u8 = 0;
/// All of the body thinner or bigger, more or less muscular; the rest is one part each.
pub const FAT: u8 = 1;
pub const MUSCLE: u8 = 2;
pub const NECK: u8 = 3;
pub const SHOULDERS: u8 = 4;
pub const CHEST: u8 = 5;
pub const ARMS: u8 = 6;
pub const BELLY: u8 = 7;
pub const BACK: u8 = 8;
pub const HIPS: u8 = 9;
pub const BUTT: u8 = 10;
pub const THIGHS: u8 = 11;
pub const CALVES: u8 = 12;
pub const FIGURES: usize = 13;
pub const FIGURE_MOST: i8 = 10;

/// Whether nothing at all can be chosen there. Not for what someone always keeps on; a tattoo not
/// chosen is none already.
pub const fn can_be_bare(slot: u8) -> bool {
    !matches!(slot, HAIR_COLOUR | TOP | SHIRT | DRESS | BOTTOM | UNDERWEAR) && !is_tattoo(slot)
}

/// The clothes that come off one by one all the same: who is without is seen in the plain underwear
/// of their body, which every game puts on by itself ([`wardrobe::plain`]). A look can therefore not
/// say that someone is nude: [`UNDERWEAR`] is never bare.
pub const fn comes_off(slot: u8) -> bool {
    matches!(slot, TOP | SHIRT | DRESS | BOTTOM)
}

/// One slot's choice. `item` 0: nothing there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Worn {
    pub item: u32,
    /// The item's colour (one of its states); 0: as it is made.
    pub variant: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub man: bool,
    /// Which of the game's people.
    pub model: u64,
    /// Which of that person's looks; 0: any.
    pub preset: u32,
    pub figure: [i8; FIGURES],
    /// None: as the person came.
    pub worn: [Option<Worn>; SLOTS],
}

impl Look {
    /// The person of `model` and nothing else chosen.
    pub fn plain(model: u64) -> Look {
        let man = wardrobe::person(model).map_or(model != wardrobe::LUCIA, |p| p.man);
        Look { man, model, ..Look::default() }
    }

    /// The same clothes and build on somebody else, when it is somebody nobody may be (any more).
    pub fn on_someone(self) -> Look {
        match wardrobe::person(self.model) {
            Some(_) => self,
            None => Look { model: if self.man { wardrobe::MAN } else { wardrobe::WOMAN }, preset: 0, ..self },
        }
    }

    /// Whose body it is: the person's own. (The client can also put a person's face on somebody
    /// else's body; that is paused, seen in the game it did not hold.)
    pub fn body(&self) -> u64 {
        self.model
    }

    /// Chooses something for a slot. A dress and separates are never worn together: the one
    /// chosen last stays. What was taken off stays off.
    pub fn wear(&mut self, slot: u8, what: Option<Worn>) {
        self.worn[slot as usize] = what;
        if what.is_some_and(|w| w.item != 0) {
            let gives_way: &[u8] = match slot {
                DRESS => &[TOP, SHIRT, BOTTOM],
                TOP | SHIRT | BOTTOM => &[DRESS],
                _ => &[],
            };
            for &s in gives_way {
                let w = &mut self.worn[s as usize];
                *w = w.filter(|w| w.item == 0);
            }
        }
    }

    /// Whether nothing is there by choice.
    pub fn is_bare(&self, slot: u8) -> bool {
        self.worn[slot as usize].is_some_and(|w| w.item == 0)
    }

    /// With the bag their loot is in on their back, unless they chose one of their own. For who sees
    /// them: it is never part of the character's look.
    pub fn with_sack(mut self, sack: Option<u32>) -> Look {
        if let Some(item) = sack.filter(|_| self.worn[BAG as usize].is_none_or(|w| w.item == 0)) {
            self.worn[BAG as usize] = Some(Worn { item, variant: 0 });
        }
        self
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut v = vec![VERSION, self.man as u8];
        v.extend_from_slice(&self.model.to_le_bytes());
        v.extend_from_slice(&self.preset.to_le_bytes());
        v.push(self.worn.iter().flatten().count() as u8);
        v.extend(self.figure.map(|f| f as u8));
        for (slot, w) in self.worn.iter().enumerate() {
            if let Some(w) = w {
                v.push(slot as u8);
                v.extend_from_slice(&w.item.to_le_bytes());
                v.extend_from_slice(&w.variant.to_le_bytes());
            }
        }
        v
    }

    /// None for anything `encode` does not write.
    pub fn decode(b: &[u8]) -> Option<Look> {
        let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
        let head = match *b.first()? {
            1 => HEAD,
            VERSION => HEAD + FIGURES,
            _ => return None,
        };
        if b.len() < head || b[1] > 1 || b.len() != head + EACH * b[14] as usize {
            return None;
        }
        let model = u64::from_le_bytes(b[2..10].try_into().ok()?);
        let mut look = Look { man: b[1] == 1, model, preset: u32_at(10)?, ..Look::default() };
        for (f, v) in look.figure.iter_mut().zip(&b[HEAD..head]) {
            *f = *v as i8;
        }
        for at in (head..b.len()).step_by(EACH) {
            let place = look.worn.get_mut(b[at] as usize)?;
            if place.is_some() {
                return None;
            }
            *place = Some(Worn { item: u32_at(at + 1)?, variant: u32_at(at + 5)? });
        }
        Some(look)
    }

    /// Whether a player may look like this: a person, a build and pieces the editor offers, each in its slot.
    /// The other players' games are told to make it, so nothing else goes through the server.
    pub fn allowed(&self) -> bool {
        let Some(p) = wardrobe::person(self.model) else { return false };
        let built = self.figure.iter().all(|f| (-FIGURE_MOST..=FIGURE_MOST).contains(f));
        if !built || p.man != self.man || (self.worn[DRESS as usize].is_some_and(|w| w.item != 0) && self.separates()) {
            return false;
        }
        self.worn.iter().enumerate().all(|(slot, w)| match w {
            None => true,
            Some(w) if w.item == 0 => w.variant == 0 && (can_be_bare(slot as u8) || comes_off(slot as u8)),
            Some(w) => wardrobe::piece(w.item).is_some_and(|p| p.slot == listed(slot as u8) && p.fits(self.man)),
        })
    }

    fn separates(&self) -> bool {
        [TOP, SHIRT, BOTTOM].iter().any(|&s| self.worn[s as usize].is_some_and(|w| w.item != 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::{MAN, WOMAN};
    use crate::{node_ok, MAX_DATA, NODE_APPEARANCE};

    fn first(slot: u8, man: bool) -> Worn {
        Worn { item: wardrobe::pieces(slot, man).next().unwrap().item, variant: 3 }
    }

    #[test]
    fn a_look_comes_back_and_the_fullest_one_fits_a_node() {
        let plain = Look::plain(WOMAN);
        assert!(!plain.man && plain.allowed());
        assert_eq!(Look::decode(&plain.encode()), Some(plain));
        let mut full = Look { preset: 7, ..Look::plain(MAN) };
        full.worn = [Some(Worn { item: 1, variant: 2 }); SLOTS];
        full.figure = std::array::from_fn(|i| i as i8 - 6);
        let b = full.encode();
        assert!(b.len() <= MAX_DATA, "{}", b.len());
        assert_eq!(Look::decode(&b), Some(full));
        assert!(node_ok(NODE_APPEARANCE, &b));
        let other = wardrobe::people(true).nth(40).unwrap().model;
        assert_eq!((plain.body(), full.body(), Look::plain(other).body()), (WOMAN, MAN, other));
    }

    #[test]
    fn a_character_saved_before_there_was_a_build_is_read() {
        let mut look = Look { preset: 7, ..Look::plain(WOMAN) };
        look.wear(HAT, Some(first(HAT, false)));
        let mut old = look.encode();
        old.drain(HEAD..HEAD + FIGURES);
        old[0] = 1;
        assert_eq!(Look::decode(&old), Some(look));
        assert_eq!(Look::decode(&old[..old.len() - 1]), None);
    }

    #[test]
    fn what_was_not_written_by_encode_is_refused() {
        let mut look = Look::plain(WOMAN);
        look.wear(HAT, Some(first(HAT, false)));
        look.wear(SHOES, Some(first(SHOES, false)));
        let b = look.encode();
        for n in 0..b.len() {
            assert_eq!(Look::decode(&b[..n]), None, "cut at {n}");
        }
        let changed = |at: usize, v: u8| {
            let mut b = b.clone();
            b[at] = v;
            Look::decode(&b)
        };
        assert_eq!(changed(0, 3), None, "another version");
        assert_eq!(changed(HEAD + FIGURES, SLOTS as u8), None, "no such slot");
        assert_eq!(changed(HEAD + FIGURES, SHOES), None, "a slot twice");
    }

    #[test]
    fn only_what_the_editor_offers_is_allowed() {
        let base = Look::plain(WOMAN);
        let with = |slot: u8, w: Worn| {
            let mut l = base;
            l.worn[slot as usize] = Some(w);
            l.allowed()
        };
        assert!(with(SHOES, first(SHOES, false)));
        assert!(!with(HAT, first(SHOES, false)), "shoes on the head");
        assert!(!with(HAT, Worn { item: 0xDEAD_BEEF, variant: 0 }), "an unknown item");
        assert!(with(HAT, Worn::default()), "no hat");
        assert!(!with(UNDERWEAR, Worn::default()), "never nude");
        assert!(!with(HAIR_COLOUR, Worn::default()));
        assert!(!with(BEARD, first(BEARD, true)), "a man's piece");
        assert!(!Look { man: true, ..base }.allowed());
        assert!(!Look { model: 0x1234, ..base }.allowed(), "not one of the people");
        let built = |v: i8| {
            let mut l = base;
            l.figure[BELLY as usize] = v;
            l.allowed()
        };
        assert!(built(FIGURE_MOST) && built(-FIGURE_MOST) && !built(FIGURE_MOST + 1) && !built(i8::MIN));
    }

    #[test]
    fn three_tattoos_from_one_list_and_nowhere_else() {
        let mut l = Look::plain(WOMAN);
        let all: Vec<Worn> = wardrobe::pieces(TATTOO, false).take(3).map(|p| Worn { item: p.item, variant: 0 }).collect();
        for (i, w) in all.iter().enumerate() {
            l.wear(TATTOO + i as u8, Some(*w));
        }
        assert!(l.allowed());
        assert_eq!(Look::decode(&l.encode()), Some(l));
        l.worn[TATTOO as usize] = Some(Worn::default());
        assert!(!l.allowed(), "none is not chosen");
        l.worn[TATTOO as usize] = None;
        l.worn[HAT as usize] = Some(all[0]);
        assert!(!l.allowed());
        let man = wardrobe::pieces(TATTOO, true).next().unwrap().item;
        l.worn[HAT as usize] = None;
        l.wear(TATTOO, Some(Worn { item: man, variant: 0 }));
        assert!(!l.allowed(), "a man's");
        assert!(is_tattoo(18) && !is_tattoo(15) && listed(18) == TATTOO && listed(HAT) == HAT);
    }

    #[test]
    fn clothes_come_off_one_by_one_and_what_is_off_stays_off() {
        let mut l = Look::plain(WOMAN);
        for slot in [TOP, SHIRT, JACKET, DRESS, BOTTOM, SHOES, GLOVES] {
            l.wear(slot, Some(Worn::default()));
            assert!(l.allowed() && l.is_bare(slot), "slot {slot}");
        }
        assert_eq!(Look::decode(&l.encode()), Some(l));
        l.wear(DRESS, Some(first(DRESS, false)));
        assert!(l.allowed() && [TOP, SHIRT, BOTTOM].iter().all(|&s| l.is_bare(s)));
        l.wear(BOTTOM, Some(first(BOTTOM, false)));
        assert!(l.allowed() && l.worn[DRESS as usize].is_none() && l.is_bare(TOP));
        l.wear(UNDERWEAR, Some(Worn::default()));
        assert!(!l.allowed());
    }

    #[test]
    fn the_sack_shows_unless_a_bag_was_chosen() {
        let l = Look::plain(MAN);
        let sack = wardrobe::sack(1, true).unwrap();
        assert_eq!(l.with_sack(Some(sack)).worn[BAG as usize], Some(Worn { item: sack, variant: 0 }));
        assert_eq!(l.with_sack(None), l);
        let mut own = l;
        own.wear(BAG, Some(first(BAG, true)));
        assert_eq!(own.with_sack(Some(sack)), own);
        own.wear(BAG, Some(Worn::default()));
        assert!(!own.with_sack(Some(sack)).is_bare(BAG) && own.with_sack(Some(sack)).allowed());
    }

    #[test]
    fn a_dress_and_separates_replace_each_other() {
        let mut l = Look::plain(WOMAN);
        l.wear(TOP, Some(first(TOP, false)));
        l.wear(BOTTOM, Some(first(BOTTOM, false)));
        l.wear(DRESS, Some(first(DRESS, false)));
        assert!(l.worn[TOP as usize].is_none() && l.worn[BOTTOM as usize].is_none() && l.allowed());
        l.wear(BOTTOM, Some(first(BOTTOM, false)));
        assert!(l.worn[DRESS as usize].is_none() && l.allowed());
        l.worn[DRESS as usize] = Some(first(DRESS, false));
        assert!(!l.allowed(), "both at once is not something the editor makes");
    }
}
