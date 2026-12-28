//! Dressing one ped in a [`Look`]: what was chosen for each slot is put on, and once it shows,
//! what it replaces comes off. In that order, nobody is ever undressed for a piece that does not
//! come. One change every few frames; every change is asynchronous and proved by reading what the
//! ped is drawn with.

use std::sync::LazyLock;

use seventh_proto::look::{
    BAG, BEARD, BOTTOM, DRESS, GLASSES, GLOVES, HAIR, HAIR_COLOUR, HAT, JACKET, MASK, SHIRT, SHOES, SLOTS, TATTOO,
    TATTOOS, TOP, UNDERWEAR, WATCH, is_tattoo,
};
use seventh_proto::Look;
use seventh_proto::look::Worn;

use crate::clothes::{Drawn, has_body, joaat};
use crate::natives::{Entity, Game};

/// Frames between two looks at a ped being dressed.
const EVERY: u32 = 4;
/// A piece not on after this many frames does not go on this person.
const LANDS_WITHIN: u32 = 90;
/// A ped whose pieces cannot be read for this many frames is left as it is.
const READ_WITHIN: u32 = 600;

/// The category a duffel bag is in, whose name is not known.
const DUFFEL: u32 = 0x9EE0_C21A;

struct Groups {
    slots: [Vec<u32>; SLOTS],
    dress: Vec<u32>,
    uppers: Vec<u32>,
    lowers: Vec<u32>,
}

/// The categories of what each slot holds, each with its "alt" and "proxy" versions.
static GROUPS: LazyLock<Groups> = LazyLock::new(|| {
    let of = |names: &[&str]| -> Vec<u32> {
        names.iter().flat_map(|n| ["", "alt", "proxy"].map(|p| joaat(p, n))).collect()
    };
    let mut slots: [Vec<u32>; SLOTS] = Default::default();
    let mut set = |slot: u8, names: &[&str]| slots[slot as usize] = of(names);
    set(HAIR, &["hair"]);
    set(BEARD, &["beard", "mustache", "stubble"]);
    set(HAT, &["hats", "helmets", "haircaps", "bandanas"]);
    set(GLASSES, &["shades", "goggles"]);
    set(MASK, &["masks"]);
    set(JACKET, &["jackets", "hoodies", "vests", "coats", "gilets"]);
    set(SHOES, &["shoes", "boots"]);
    set(GLOVES, &["gloves"]);
    set(WATCH, &["watches"]);
    set(BAG, &["backpacks", "handbags", "dufflebags", "slings"]);
    slots[BAG as usize].push(DUFFEL);
    Groups {
        slots,
        dress: of(&["dress", "costume"]),
        uppers: of(&["tshirts", "tanktops", "shirts", "sweatshirts"]),
        lowers: of(&["pants", "shorts", "skirts"]),
    }
});

/// Clothes the body is seen without: only changed on someone who has a body under them.
pub const fn covers_body(slot: u8) -> bool {
    matches!(slot, TOP | SHIRT | JACKET | DRESS | BOTTOM | SHOES | GLOVES)
}

/// Whether going from `now` to `want` takes a new ped: another person, or something chosen that
/// goes back to how the person came. A tattoo not chosen any more comes off by itself.
pub fn needs_new(now: &Look, want: &Look) -> bool {
    now.body() != want.body()
        || now.model != want.model
        || (want.preset != 0 && now.preset != want.preset)
        || (0..SLOTS).any(|s| now.worn[s].is_some() && want.worn[s].is_none() && !is_tattoo(s as u8))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Todo,
    Asked { at: u32 },
    Worn,
    /// Not for this person.
    Refused,
}

/// One ped being dressed.
#[derive(Clone, Debug)]
pub struct Dresser {
    look: Look,
    slots: [State; SLOTS],
    tick: u32,
    unread: u32,
    /// Nothing left to do.
    done: bool,
    /// Pieces put on again after their category was emptied, once each.
    again: [bool; SLOTS],
    /// Tattoos to take off, and how often that is still asked for.
    off: Vec<(u32, u8)>,
}

/// Times a tattoo still there is asked off.
const OFF_ASKS: u8 = 10;

impl Dresser {
    pub fn new(look: Look) -> Dresser {
        Dresser { look, slots: [State::Todo; SLOTS], tick: 0, unread: 0, done: false, again: [false; SLOTS], off: Vec::new() }
    }

    pub fn look(&self) -> &Look {
        &self.look
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// The slots whose choice does not go on this person.
    pub fn refused(&self) -> impl Iterator<Item = u8> + '_ {
        (0..SLOTS as u8).filter(|&s| self.slots[s as usize] == State::Refused)
    }

    /// Other choices for the same person ([`needs_new`] is false).
    pub fn change(&mut self, look: Look) {
        for s in 0..SLOTS {
            if self.look.worn[s] != look.worn[s] {
                self.slots[s] = State::Todo;
                self.again[s] = false;
                self.done = false;
            }
        }
        let tattoos = TATTOO as usize..(TATTOO + TATTOOS) as usize;
        for w in self.look.worn[tattoos].iter().flatten() {
            if !self.off.iter().any(|o| o.0 == w.item) {
                self.off.push((w.item, OFF_ASKS));
            }
        }
        self.look = look;
        self.unread = 0;
    }

    /// The person already wears this: nothing to do for it.
    pub fn accept(&mut self, look: Look) {
        *self = Dresser { slots: [State::Worn; SLOTS], done: true, ..Dresser::new(look) };
    }

    /// Once a frame.
    pub fn step(&mut self, g: &mut impl Game, ped: Entity) {
        if self.done {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        if self.tick % EVERY != 1 {
            return;
        }
        let look = self.look;
        self.off.retain(|o| o.1 > 0 && !look.worn.iter().flatten().any(|w| w.item == o.0));
        if self.off.is_empty() && self.look.worn.iter().all(Option::is_none) {
            self.done = true;
            return;
        }
        let Some(drawn) = g.drawn(ped) else {
            self.unread += EVERY;
            self.done = self.unread >= READ_WITHIN;
            return;
        };
        self.unread = 0;
        self.off.retain(|o| drawn.iter().any(|d| d.item == o.0));
        if let Some((item, asks)) = self.off.first_mut() {
            *asks -= 1;
            return g.take_piece_off(ped, *item);
        }
        for slot in 0..SLOTS as u8 {
            if let Some(w) = self.look.worn[slot as usize]
                && self.slot(g, ped, &drawn, slot, w)
            {
                return;
            }
        }
        self.done = !(0..SLOTS).any(|s| self.look.worn[s].is_some() && !matches!(self.slots[s], State::Worn | State::Refused));
    }

    /// One slot; whether something was asked of the game.
    fn slot(&mut self, g: &mut impl Game, ped: Entity, drawn: &[Drawn], slot: u8, w: Worn) -> bool {
        let i = slot as usize;
        let on = |exact: bool| {
            drawn.iter().any(|d| d.item == w.item && (!exact || w.variant == 0 || d.state == 0 || d.state == w.variant))
        };
        match self.slots[i] {
            State::Worn | State::Refused => false,
            State::Todo if w.item == 0 => {
                self.slots[i] = State::Worn;
                g.take_off(ped, &GROUPS.slots[i], covers_body(slot))
            }
            State::Todo if on(true) => self.landed(g, ped, drawn, slot, w),
            State::Todo => {
                let goes = (!covers_body(slot) || has_body(drawn)) && g.put_on(ped, w.item, w.variant);
                self.slots[i] = if goes { State::Asked { at: self.tick } } else { State::Refused };
                goes
            }
            State::Asked { .. } if on(true) => self.landed(g, ped, drawn, slot, w),
            State::Asked { at } => {
                if self.tick.wrapping_sub(at) >= LANDS_WITHIN {
                    // On in another colour: that one does not exist here.
                    if on(false) {
                        return self.landed(g, ped, drawn, slot, w);
                    }
                    self.slots[i] = State::Refused;
                }
                false
            }
        }
    }

    /// The piece shows: what it replaces comes off.
    fn landed(&mut self, g: &mut impl Game, ped: Entity, drawn: &[Drawn], slot: u8, w: Worn) -> bool {
        let i = slot as usize;
        self.slots[i] = State::Worn;
        let own = drawn.iter().find(|d| d.item == w.item).map_or(0, |d| d.category);
        // Something else in the very category the piece is in: emptied, then the piece again.
        let doubled = own != 0
            && !matches!(slot, UNDERWEAR | HAIR_COLOUR)
            && !is_tattoo(slot)
            && !self.again[i]
            && drawn.iter().any(|d| d.category == own && d.item != w.item && !self.chosen(d.item));
        if doubled {
            self.again[i] = true;
            if g.take_off(ped, &[own], covers_body(slot)) {
                self.slots[i] = State::Todo;
                return true;
            }
        }
        let chosen: Vec<u32> = drawn.iter().filter(|d| self.chosen(d.item)).map(|d| d.category).collect();
        let off: Vec<u32> = self.replaced(slot, drawn).into_iter().filter(|c| !chosen.contains(c)).collect();
        drawn.iter().any(|d| off.contains(&d.category)) && g.take_off(ped, &off, covers_body(slot))
    }

    fn chosen(&self, item: u32) -> bool {
        self.look.worn.iter().flatten().any(|w| w.item == item && item != 0)
    }

    /// What comes off for a slot's piece. Someone who came in a dress keeps it until both halves
    /// that replace it show.
    fn replaced(&self, slot: u8, drawn: &[Drawn]) -> Vec<u32> {
        let g = &*GROUPS;
        let shows = |s: u8| {
            self.look.worn[s as usize].is_some_and(|w| w.item != 0 && drawn.iter().any(|d| d.item == w.item))
        };
        let mut off = match slot {
            DRESS => [&g.uppers[..], &g.lowers, &g.dress].concat(),
            TOP | SHIRT => g.uppers.clone(),
            BOTTOM => g.lowers.clone(),
            _ => g.slots[slot as usize].clone(),
        };
        if matches!(slot, TOP | SHIRT | BOTTOM) && shows(BOTTOM) && (shows(TOP) || shows(SHIRT)) {
            off.extend(&g.dress);
        }
        off
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const PED: Entity = [9, 9];

    fn d(item: u32, category: &str) -> Drawn {
        Drawn { item, category: joaat("", category), state: 0 }
    }

    /// Someone in `clothes`, with a body under them.
    fn someone(clothes: &[Drawn]) -> FakeGame {
        let mut g = FakeGame::in_world();
        let mut all = vec![d(1, "bodyuppers"), d(2, "bodylowers"), d(3, "undies")];
        all.extend(clothes);
        g.drawn.insert(PED, all);
        g
    }

    fn worn(g: &FakeGame) -> Vec<u32> {
        let mut v: Vec<u32> = g.drawn[&PED].iter().map(|d| d.item).filter(|&i| i > 3).collect();
        v.sort_unstable();
        v
    }

    fn look(choices: &[(u8, u32, u32)]) -> Look {
        let mut l = Look::default();
        for &(slot, item, variant) in choices {
            l.wear(slot, Some(Worn { item, variant }));
        }
        l
    }

    fn run(dr: &mut Dresser, g: &mut FakeGame) {
        for _ in 0..2_000 {
            dr.step(g, PED);
        }
        assert!(dr.done());
    }

    #[test]
    fn a_piece_goes_on_before_what_it_replaces_comes_off() {
        let mut g = someone(&[d(10, "tshirts"), d(11, "pants"), d(12, "jackets")]);
        g.wearable.insert(20, joaat("", "shirts"));
        let mut dr = Dresser::new(look(&[(SHIRT, 20, 0)]));
        for _ in 0..200 {
            dr.step(&mut g, PED);
            assert!(worn(&g).contains(&10) || worn(&g).contains(&20), "never bare");
        }
        assert_eq!(worn(&g), vec![11, 12, 20]);
        assert_eq!(dr.refused().count(), 0);
        // Nothing over it.
        let mut bare = *dr.look();
        bare.wear(JACKET, Some(Worn::default()));
        assert!(!needs_new(dr.look(), &bare));
        dr.change(bare);
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![11, 20]);
    }

    #[test]
    fn a_piece_that_does_not_come_leaves_everything_on() {
        let mut g = someone(&[d(10, "tshirts"), d(11, "pants")]);
        // 21 is known to the game and never shows; 22 it does not know.
        g.never_lands.insert(21);
        g.wearable.insert(21, joaat("", "tshirts"));
        let mut dr = Dresser::new(look(&[(TOP, 21, 0), (BOTTOM, 22, 0)]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10, 11]);
        assert_eq!(dr.refused().collect::<Vec<_>>(), vec![TOP, BOTTOM]);
    }

    #[test]
    fn a_dress_the_person_came_in_stays_until_both_halves_show() {
        let mut g = someone(&[d(10, "dress")]);
        g.wearable.extend([(20, joaat("", "pants")), (21, joaat("", "tshirts"))]);
        let mut dr = Dresser::new(look(&[(BOTTOM, 20, 0)]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10, 20]);
        dr.change(look(&[(BOTTOM, 20, 0), (TOP, 21, 0)]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![20, 21]);
        // And a dress takes both off.
        g.wearable.insert(30, joaat("", "dress"));
        dr.change(look(&[(DRESS, 30, 0)]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![30]);
    }

    #[test]
    fn someone_whose_clothes_are_their_body_keeps_them_but_can_change_their_hair() {
        let mut g = FakeGame::in_world();
        g.drawn.insert(PED, vec![d(10, "tshirts"), d(11, "hair")]);
        g.wearable.extend([(20, joaat("", "tshirts")), (21, joaat("", "hair"))]);
        let mut dr = Dresser::new(look(&[(TOP, 20, 0), (HAIR, 21, 0)]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10, 21], "the old hair is off, in the same category");
        assert_eq!(dr.refused().collect::<Vec<_>>(), vec![TOP]);
    }

    #[test]
    fn a_colour_is_another_state_of_the_same_piece() {
        let mut g = someone(&[]);
        g.wearable.insert(20, joaat("", "hats"));
        let mut dr = Dresser::new(look(&[(HAT, 20, 7)]));
        run(&mut dr, &mut g);
        dr.change(look(&[(HAT, 20, 8)]));
        assert!(!dr.done());
        run(&mut dr, &mut g);
        assert_eq!(g.drawn[&PED].iter().filter(|d| d.item == 20).map(|d| d.state).collect::<Vec<_>>(), vec![8]);
    }

    #[test]
    fn tattoos_add_up_and_come_off_one_by_one() {
        let mut g = someone(&[d(10, "tshirts")]);
        let arm = joaat("", "arm");
        g.wearable.extend([(20, arm), (21, 0), (22, arm)]);
        let mut dr = Dresser::new(look(&[(TATTOO, 20, 0), (TATTOO + 1, 21, 0)]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10, 20, 21]);
        // Another one in the place of the first, and the second gone: the same person.
        let next = look(&[(TATTOO, 22, 0)]);
        assert!(!needs_new(dr.look(), &next));
        dr.change(next);
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10, 22]);
        dr.change(look(&[]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10]);
        // One that is only moved to another place stays.
        dr.change(look(&[(TATTOO, 20, 0)]));
        run(&mut dr, &mut g);
        dr.change(look(&[(TATTOO + 2, 20, 0)]));
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10, 20]);
    }

    #[test]
    fn going_back_to_how_the_person_came_takes_a_new_one() {
        let a = look(&[(HAT, 20, 0)]);
        assert!(needs_new(&a, &look(&[])) && !needs_new(&look(&[]), &a));
        assert!(!needs_new(&a, &look(&[(HAT, 0, 0)])), "no hat is a choice");
        assert!(needs_new(&a, &Look { model: 5, ..a }) && needs_new(&a, &Look { preset: 5, ..a }));
        assert!(!needs_new(&Look { preset: 5, ..a }, &a), "any look: the one there is");
    }
}
