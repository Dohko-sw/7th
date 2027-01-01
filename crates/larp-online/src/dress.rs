//! Dressing one ped in a [`Look`]: what was chosen for each slot is put on, and once it shows,
//! what it replaces comes off. In that order, nobody is ever undressed for a piece that does not
//! come. One change every few frames; every change is asynchronous and proved by reading what the
//! ped is drawn with.
//!
//! Clothes can come off with nothing in their place ([`seventh_proto::look::comes_off`]): then the
//! plain underwear of the body goes on first, if none is seen, and only once it shows does the piece
//! come off. Who cannot wear it stays dressed: nobody is ever shown nude.

use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex};

use seventh_proto::look::{
    BAG, BEARD, BOTTOM, DRESS, GLASSES, GLOVES, HAIR, HAIR_COLOUR, HAT, JACKET, MASK, SHIRT, SHOES, SLOTS, TATTOO,
    TATTOOS, TOP, UNDERWEAR, WATCH, comes_off, is_tattoo,
};
use seventh_proto::wardrobe;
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

/// Frames a look made again as a whole takes to land, stays still for, and has at most.
const BUILD_LANDS: u32 = 60;
const BUILD_STILL: u32 = 48;
const BUILD_WITHIN: u32 = 300;

/// People a whole build lost pieces of: theirs is not made again.
static UNBUILDABLE: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());

fn unbuildable() -> std::sync::MutexGuard<'static, BTreeSet<u64>> {
    UNBUILDABLE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The category a duffel bag is in, whose name is not known.
const DUFFEL: u32 = 0x9EE0_C21A;

struct Groups {
    slots: [Vec<u32>; SLOTS],
    dress: Vec<u32>,
    uppers: Vec<u32>,
    lowers: Vec<u32>,
    bras: Vec<u32>,
    undies: Vec<u32>,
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
    set(TOP, &["tshirts", "tanktops"]);
    set(SHIRT, &["shirts", "sweatshirts"]);
    set(DRESS, &["dress", "costume"]);
    set(BOTTOM, &["pants", "shorts", "skirts"]);
    set(JACKET, &["jackets", "hoodies", "vests", "coats", "gilets"]);
    set(SHOES, &["shoes", "boots"]);
    set(GLOVES, &["gloves"]);
    set(WATCH, &["watches"]);
    set(BAG, &["backpacks", "handbags", "dufflebags", "slings"]);
    slots[BAG as usize].push(DUFFEL);
    Groups {
        dress: slots[DRESS as usize].clone(),
        uppers: [&slots[TOP as usize][..], &slots[SHIRT as usize]].concat(),
        lowers: slots[BOTTOM as usize].clone(),
        bras: of(&["bras"]),
        undies: of(&["undies"]),
        slots,
    }
});

/// The slot of a drawn piece: the wardrobe's, else its category's.
pub(crate) fn slot_of(d: &Drawn) -> Option<u8> {
    let known = wardrobe::piece(d.item).map(|p| p.slot);
    known.or_else(|| (0..SLOTS as u8).find(|&s| GROUPS.slots[s as usize].contains(&d.category)))
}

#[cfg(test)]
pub(crate) fn category_of(slot: u8) -> u32 {
    GROUPS.slots[slot as usize][0]
}

/// Clothes the body is seen without: only changed on someone who has a body under them.
pub const fn covers_body(slot: u8) -> bool {
    matches!(slot, TOP | SHIRT | JACKET | DRESS | BOTTOM | SHOES | GLOVES)
}

/// Whether going from `now` to `want` takes a new ped: another person, or something chosen that
/// goes back to how the person came. A tattoo not chosen any more comes off by itself, and so does
/// the bag of someone who no longer has one.
pub fn needs_new(now: &Look, want: &Look) -> bool {
    now.body() != want.body()
        || now.model != want.model
        || (want.preset != 0 && now.preset != want.preset)
        || (0..SLOTS).any(|s| now.worn[s].is_some_and(|w| !wardrobe::is_sack(w.item)) && want.worn[s].is_none() && !is_tattoo(s as u8))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Todo,
    Asked { at: u32 },
    Worn,
    /// Not for this person.
    Refused,
}

/// The whole look being made again, for the hair to take its colour ([`Game::build_look`]).
#[derive(Clone, Debug, PartialEq)]
enum Build {
    No,
    /// What the ped had on, what it was last seen with, and since when.
    Landing { at: u32, had: Vec<Drawn>, last: Vec<Drawn>, still: u32 },
    /// Pieces the build dropped, being put back.
    Back { at: u32, lost: Vec<Drawn> },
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
    build: Build,
    /// The hair, its colour and the beard the look was last made whole with.
    built: Option<[Option<Worn>; 3]>,
    broken: bool,
    /// The plain underwear being put on, since when, and what does not go on this person.
    plain: Option<(u32, u32)>,
    unfit: Vec<u32>,
    /// What of it is on because of us.
    under: Vec<u32>,
}

/// Times a tattoo still there is asked off.
const OFF_ASKS: u8 = 10;

impl Dresser {
    pub fn new(look: Look) -> Dresser {
        Dresser {
            look,
            slots: [State::Todo; SLOTS],
            tick: 0,
            unread: 0,
            done: false,
            again: [false; SLOTS],
            off: Vec::new(),
            build: Build::No,
            built: None,
            broken: false,
            plain: None,
            unfit: Vec::new(),
            under: Vec::new(),
        }
    }

    pub fn look(&self) -> &Look {
        &self.look
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// Pieces of the person themself were lost: another ped has to take the place.
    pub fn broken(&self) -> bool {
        self.broken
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
        let sack = self.look.worn[BAG as usize].filter(|w| wardrobe::is_sack(w.item) && look.worn[BAG as usize].is_none());
        for w in self.look.worn[tattoos].iter().flatten().chain(&sack) {
            if !self.off.iter().any(|o| o.0 == w.item) {
                self.off.push((w.item, OFF_ASKS));
            }
        }
        self.look = look;
        self.unread = 0;
    }

    /// The person already wears this: nothing to do for it.
    pub fn accept(&mut self, look: Look) {
        let under = std::mem::take(&mut self.under);
        *self = Dresser { slots: [State::Worn; SLOTS], done: true, built: Some(hair(&look)), under, ..Dresser::new(look) };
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
        if self.build != Build::No {
            return self.building(g, ped);
        }
        let look = self.look;
        self.off.retain(|o| o.1 > 0 && !look.worn.iter().flatten().any(|w| w.item == o.0));
        if self.off.is_empty() && self.under.is_empty() && self.look.worn.iter().all(Option::is_none) {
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
        self.no_longer_under(&drawn);
        let settled = !(0..SLOTS).any(|s| self.look.worn[s].is_some() && !matches!(self.slots[s], State::Worn | State::Refused));
        self.done = settled && self.off.is_empty() && !self.build(g, ped, drawn);
    }

    /// A colour is put on beside the hair, which only takes it when the look is made as a whole:
    /// whether that was started.
    fn build(&mut self, g: &mut impl Game, ped: Entity, drawn: Vec<Drawn>) -> bool {
        let want = hair(&self.look);
        let coloured = want[1].is_some_and(|w| w.item != 0) && self.slots[HAIR_COLOUR as usize] == State::Worn;
        if !coloured || self.built == Some(want) || unbuildable().contains(&self.look.model) {
            return false;
        }
        self.built = Some(want);
        if !g.build_look(ped) {
            tracing::info!("online: hair colour: the game would not make the look again");
            return false;
        }
        self.build = Build::Landing { at: self.tick, last: drawn.clone(), had: drawn, still: self.tick };
        true
    }

    fn building(&mut self, g: &mut impl Game, ped: Entity) {
        let now = self.tick;
        let Some(drawn) = g.drawn(ped) else {
            self.unread += EVERY;
            if self.unread >= READ_WITHIN {
                (self.build, self.done) = (Build::No, true);
            }
            return;
        };
        self.unread = 0;
        let on = |d: &Drawn| drawn.iter().any(|o| o.item == d.item);
        match &mut self.build {
            Build::No => {}
            Build::Landing { at, had, last, still } => {
                if *last != drawn {
                    (*last, *still) = (drawn, now);
                    return;
                }
                let (since, calm) = (now.wrapping_sub(*at), now.wrapping_sub(*still));
                if since < BUILD_WITHIN && (since < BUILD_LANDS || calm < BUILD_STILL) {
                    return;
                }
                let lost: Vec<Drawn> = had.iter().filter(|d| d.item != 0 && !on(d)).copied().collect();
                tracing::info!(
                    "online: hair colour: the look was made again in {since} frames: {} pieces before, {} after, {} to put back",
                    had.len(),
                    drawn.len(),
                    lost.len()
                );
                for d in &lost {
                    g.put_on(ped, d.item, d.state);
                }
                self.build = if lost.is_empty() { Build::No } else { Build::Back { at: now, lost } };
            }
            Build::Back { at, lost } => {
                lost.retain(|d| !on(d));
                if !lost.is_empty() && now.wrapping_sub(*at) < LANDS_WITHIN {
                    return;
                }
                if let Some(d) = lost.first() {
                    tracing::warn!(
                        "online: hair colour: {} pieces did not come back ({:08x} in {:08x}): not made again for {:#018x}",
                        lost.len(),
                        d.item,
                        d.category,
                        self.look.model
                    );
                    unbuildable().insert(self.look.model);
                    self.broken = true;
                }
                self.build = Build::No;
            }
        }
    }

    /// One slot; whether something was asked of the game.
    fn slot(&mut self, g: &mut impl Game, ped: Entity, drawn: &[Drawn], slot: u8, w: Worn) -> bool {
        let i = slot as usize;
        let on = |exact: bool| {
            drawn.iter().any(|d| d.item == w.item && (!exact || w.variant == 0 || d.state == 0 || d.state == w.variant))
        };
        if w.item == 0 && (comes_off(slot) || slot == JACKET) {
            return self.undress(g, ped, drawn, slot);
        }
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

    /// A piece with nothing in its place: once what stays covers the body.
    fn undress(&mut self, g: &mut impl Game, ped: Entity, drawn: &[Drawn], slot: u8) -> bool {
        let i = slot as usize;
        if matches!(self.slots[i], State::Worn | State::Refused) {
            return false;
        }
        if self.plain.is_some_and(|(item, _)| drawn.iter().any(|d| d.item == item)) {
            self.plain = None;
        }
        let cats = &GROUPS.slots[i];
        let goes = |d: &Drawn| cats.contains(&d.category) && !self.chosen(d.item);
        let stays: Vec<Drawn> = drawn.iter().filter(|d| !goes(d)).copied().collect();
        if let Some(upper) = uncovered(self.look.man, &stays) {
            return match self.plain {
                Some((item, at)) => {
                    if self.tick.wrapping_sub(at) >= LANDS_WITHIN {
                        self.unfit.push(item);
                        self.plain = None;
                    }
                    false
                }
                None => {
                    let next = wardrobe::plain(self.look.man, upper).iter().find(|i| !self.unfit.contains(i)).filter(|_| has_body(drawn));
                    let Some(&item) = next else {
                        self.slots[i] = State::Refused;
                        return false;
                    };
                    if !g.put_on(ped, item, 0) {
                        self.unfit.push(item);
                        return false;
                    }
                    (self.plain, self.under) = (Some((item, self.tick)), self.under.iter().copied().chain([item]).collect());
                    true
                }
            };
        }
        if stays.len() == drawn.len() {
            self.slots[i] = State::Worn;
            return false;
        }
        match self.slots[i] {
            State::Asked { at } => {
                if self.tick.wrapping_sub(at) >= LANDS_WITHIN {
                    self.slots[i] = State::Refused;
                }
                false
            }
            _ => {
                let asked = g.take_off(ped, cats, true);
                self.slots[i] = if asked { State::Asked { at: self.tick } } else { State::Refused };
                asked
            }
        }
    }

    /// Dressed again: the underwear we put on comes off, unless it was chosen since.
    fn no_longer_under(&mut self, drawn: &[Drawn]) {
        let bare = [TOP, SHIRT, JACKET, DRESS, BOTTOM].iter().any(|&s| self.look.is_bare(s) && self.slots[s as usize] != State::Refused);
        let (man, look) = (self.look.man, self.look);
        let off = &mut self.off;
        self.under.retain(|&item| {
            let chosen = look.worn.iter().flatten().any(|w| w.item == item);
            let others: Vec<Drawn> = drawn.iter().filter(|d| d.item != item).copied().collect();
            let needed = bare && uncovered(man, &others).is_some();
            if !chosen && !needed {
                off.push((item, OFF_ASKS));
            }
            needed
        });
    }

    /// The piece shows: what it replaces comes off.
    fn landed(&mut self, g: &mut impl Game, ped: Entity, drawn: &[Drawn], slot: u8, w: Worn) -> bool {
        let i = slot as usize;
        self.slots[i] = State::Worn;
        let own = drawn.iter().find(|d| d.item == w.item).map_or(0, |d| d.category);
        // Colours add up, and the first one shows: the others come off one by one.
        if slot == HAIR_COLOUR && own != 0 {
            let others = drawn.iter().filter(|d| d.category == own && d.item != w.item && d.item != 0);
            self.off = others.map(|d| (d.item, OFF_ASKS)).chain(self.off.drain(..)).collect();
        }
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

/// What of a body nothing covers: true for the upper part. A jacket alone covers nobody.
fn uncovered(man: bool, drawn: &[Drawn]) -> Option<bool> {
    let g = &*GROUPS;
    let any = |cats: [&[u32]; 3], upper: bool| {
        let plain = wardrobe::plain(man, upper);
        drawn.iter().any(|d| plain.contains(&d.item) || cats.iter().any(|c| c.contains(&d.category)))
    };
    if !man && !any([&g.uppers, &g.dress, &g.bras], true) {
        return Some(true);
    }
    (!any([&g.lowers, &g.dress, &g.undies], false)).then_some(false)
}

/// What a whole build is for.
fn hair(look: &Look) -> [Option<Worn>; 3] {
    [HAIR, HAIR_COLOUR, BEARD].map(|s| look.worn[s as usize])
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

    /// What the wardrobe's plain pieces are to the game.
    fn underwear(g: &mut FakeGame) {
        for man in [false, true] {
            g.wearable.extend(wardrobe::plain(man, true).iter().map(|&i| (i, joaat("", "bras"))));
            g.wearable.extend(wardrobe::plain(man, false).iter().map(|&i| (i, joaat("", "undies"))));
        }
    }

    fn off(l: &Look, slots: &[u8]) -> Look {
        let mut l = *l;
        slots.iter().for_each(|&s| l.wear(s, Some(Worn::default())));
        l
    }

    /// Runs, and never once sees them without something above and below.
    fn decently(dr: &mut Dresser, g: &mut FakeGame, man: bool) {
        for _ in 0..3_000 {
            dr.step(g, PED);
            assert_eq!(uncovered(man, &g.drawn[&PED]), None, "{:?}", g.drawn[&PED]);
        }
        assert!(dr.done());
    }

    #[test]
    fn with_everything_off_the_plain_underwear_shows_and_goes_when_dressed_again() {
        for man in [false, true] {
            let mut g = someone(&[d(10, "shirts"), d(11, "pants"), d(12, "jackets"), d(13, "shoes")]);
            g.drawn.get_mut(&PED).unwrap().retain(|d| d.item != 3);
            underwear(&mut g);
            g.wearable.extend([(20, joaat("", "shirts")), (21, joaat("", "pants"))]);
            let came = Look { man, ..Look::default() };
            let mut dr = Dresser::new(came);
            dr.change(off(&came, &[TOP, SHIRT, JACKET, DRESS, BOTTOM, SHOES]));
            decently(&mut dr, &mut g, man);
            let mut plain: Vec<u32> = [true, false].iter().filter_map(|&u| wardrobe::plain(man, u).first()).copied().collect();
            plain.sort_unstable();
            assert_eq!((worn(&g), dr.refused().count()), (plain, 0));
            let mut back = *dr.look();
            back.wear(SHIRT, Some(Worn { item: 20, variant: 0 }));
            back.wear(BOTTOM, Some(Worn { item: 21, variant: 0 }));
            assert!(!needs_new(dr.look(), &back));
            dr.change(back);
            decently(&mut dr, &mut g, man);
            assert_eq!(worn(&g), vec![20, 21]);
        }
    }

    #[test]
    fn who_cannot_wear_underwear_stays_dressed() {
        // None of the plain pieces shows on this one.
        let mut g = someone(&[d(10, "dress")]);
        g.drawn.get_mut(&PED).unwrap().retain(|d| d.item != 3);
        underwear(&mut g);
        g.never_lands.extend(wardrobe::plain(false, false));
        let mut dr = Dresser::new(off(&Look::default(), &[DRESS]));
        decently(&mut dr, &mut g, false);
        assert!(worn(&g).contains(&10) && dr.refused().eq([DRESS]));
        // And this one's clothes are their body.
        let mut g = FakeGame::in_world();
        g.drawn.insert(PED, vec![d(10, "tshirts"), d(11, "pants")]);
        underwear(&mut g);
        let mut dr = Dresser::new(off(&Look::default(), &[TOP]));
        decently(&mut dr, &mut g, false);
        assert_eq!((worn(&g), dr.refused().collect::<Vec<_>>()), (vec![10, 11], vec![TOP]));
    }

    #[test]
    fn a_sack_is_put_down_without_another_person() {
        let item = wardrobe::sack(2, false).unwrap();
        let mut g = someone(&[d(10, "shirts"), d(11, "pants")]);
        g.wearable.insert(item, DUFFEL);
        let came = Look::default();
        let mut dr = Dresser::new(came.with_sack(Some(item)));
        run(&mut dr, &mut g);
        assert!(worn(&g).contains(&item) && !needs_new(dr.look(), &came));
        dr.change(came);
        run(&mut dr, &mut g);
        assert_eq!(worn(&g), vec![10, 11]);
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
    fn a_hair_colour_takes_the_place_of_the_one_before_and_the_look_is_made_again() {
        let mut g = someone(&[d(10, "hair"), d(11, "haircolor")]);
        g.wearable.extend([(20, joaat("", "hair")), (30, joaat("", "haircolor")), (31, joaat("", "haircolor"))]);
        let mut dr = Dresser::new(look(&[(HAIR, 20, 0)]));
        run(&mut dr, &mut g);
        assert_eq!((worn(&g), g.builds), (vec![11, 20], 0), "a cut alone needs none");
        dr.change(look(&[(HAIR, 20, 0), (HAIR_COLOUR, 30, 0)]));
        run(&mut dr, &mut g);
        assert_eq!((worn(&g), g.builds), (vec![20, 30], 1), "the same cut, in the new colour only");
        // What the build drops goes back on.
        g.build_drops.insert(20);
        dr.change(look(&[(HAIR, 20, 0), (HAIR_COLOUR, 31, 0)]));
        run(&mut dr, &mut g);
        assert_eq!((worn(&g), g.builds, dr.broken()), (vec![20, 31], 2, false));
        dr.accept(*dr.look());
        run(&mut dr, &mut g);
        assert_eq!(g.builds, 2, "already so");
    }

    #[test]
    fn someone_a_build_takes_apart_is_replaced_and_not_built_again() {
        let mut g = someone(&[d(9, "heads"), d(10, "hair")]);
        g.wearable.insert(30, joaat("", "haircolor"));
        g.build_drops.insert(9);
        let want = Look { model: 0xB0B, ..look(&[(HAIR_COLOUR, 30, 0)]) };
        let mut dr = Dresser::new(want);
        run(&mut dr, &mut g);
        assert!(dr.broken() && !worn(&g).contains(&9));
        let mut g = someone(&[d(9, "heads"), d(10, "hair")]);
        g.wearable.insert(30, joaat("", "haircolor"));
        let mut dr = Dresser::new(want);
        run(&mut dr, &mut g);
        assert_eq!((dr.broken(), g.builds, worn(&g)), (false, 0, vec![9, 10, 30]));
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
