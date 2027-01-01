//! The character's money, which is the money the game's own shops take. The server keeps one
//! amount for each character; the game keeps cash in hand and in the bank as stacks in the
//! player's inventory, which goes with the body. So each body that comes in is given the
//! character's money, and what the player earns or spends from there is read back and saved.
//!
//! All of it is the character's cash: their bank account is on the server alone ([`crate::shops`]).
//!
//! Money moves through the game's own bookings, never by writing an amount. The functions, their
//! layouts and the order of the calls: FasterMP (GPL-3.0, `mods/sixm/src/wallet.rs`, `bank.rs`)
//! after VISE (MIT, `core/src/cash.cpp`). Build 1.0.2.1 only, compared byte for byte first.

use larp_weather::game::read;
use seventh_proto::roster::MOST_MONEY;

use crate::clothes::Held;
use crate::engine::{Site, guarded, same};
use crate::natives::{Entity, Game};

/// `()` -> the player's inventory
const LOCAL_INVENTORY: usize = 0x2ED_E700;
/// `(money place)` -> its definition
const ITEM_DEFINITION: usize = 0x333_8D40;
/// `(inventory, definition, function)`
const FOR_EACH: usize = 0x2EB_7360;
const CALLBACK_COPY: usize = 0x8D_04C0;
const CALLBACK_DESTROY: usize = 0x4380;
/// `(query, transaction, item, amount, reason, flags)`
const PAY_CREDIT: usize = 0x11F_C930;
/// `(query, transaction, item id, amount, reason)`
const REMOVE: usize = 0x114_A4C0;
const NO_TRANSACTION: usize = 0xAB3_CD80;
const BANK_TOTAL: usize = 0xB7_C910;
const STASH_TOTAL: usize = 0xB7_C990;
const CASH_TOTAL: usize = 0xB7_C9E0;
const ALL_TOTAL: usize = 0xB7_CA30;
/// `(all, cash, stash, bank)`
const HUD_UPDATED: usize = 0xB7_CA60;

const SITES: [Site; 12] = [
    Site { name: "LOCAL_INVENTORY", rva: LOCAL_INVENTORY, bytes: &[0x48, 0x8B, 0x05, 0x31, 0x87, 0xC7, 0x07, 0x48] },
    Site { name: "ITEM_DEFINITION", rva: ITEM_DEFINITION, bytes: &[0x56, 0x48, 0x8B, 0x05, 0x58, 0xE8, 0x87, 0x07] },
    Site { name: "FOR_EACH", rva: FOR_EACH, bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC] },
    Site { name: "CALLBACK_COPY", rva: CALLBACK_COPY, bytes: &[0x48, 0x85, 0xC9, 0x74, 0x08, 0xC5, 0xF8, 0x10] },
    Site { name: "CALLBACK_DESTROY", rva: CALLBACK_DESTROY, bytes: &[0xC3, 0xCC, 0xCC, 0xCC] },
    Site { name: "PAY_CREDIT", rva: PAY_CREDIT, bytes: &[0x4D, 0x85, 0xC9, 0x0F, 0x8F, 0xA7, 0x7E, 0xCC] },
    Site {
        name: "REMOVE",
        rva: REMOVE,
        bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x58, 0x48, 0x89, 0xCF],
    },
    Site { name: "BANK_TOTAL", rva: BANK_TOTAL, bytes: &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x1D] },
    Site { name: "STASH_TOTAL", rva: STASH_TOTAL, bytes: &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x9D] },
    Site { name: "CASH_TOTAL", rva: CASH_TOTAL, bytes: &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x4D] },
    Site { name: "ALL_TOTAL", rva: ALL_TOTAL, bytes: &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0xFD] },
    Site { name: "HUD_UPDATED", rva: HUD_UPDATED, bytes: &[0x48, 0x83, 0xEC, 0x48, 0x48, 0x8D, 0x44, 0x24] },
];

const CASH: u32 = 0x7C40_7083;
const IN_HAND: u32 = 0x96F2_DE61;
const IN_BANK: [u32; 2] = [0x545A_A73A, 0x3CC9_BCDC];
const REASON: u64 = 0xBC94_03C8;
/// In the inventory.
const QUERY: usize = 0x198;
/// In a stack.
const QUANTITY: usize = 0x18;
const ITEM_ID: usize = 0x20;
/// More removals than this at once made the game stop, in FasterMP's tests.
const REMOVALS: usize = 32;
const MOST_STACKS: usize = 4096;

/// The game's function object: what it carries, then how to call, copy and end it.
#[repr(C, align(16))]
struct Each {
    out: *mut Vec<usize>,
    filter: u32,
    name: u32,
    pad: [u8; 0x40],
    call: usize,
    copy: usize,
    destroy: usize,
    tail: u64,
}
const _: () = assert!(size_of::<Each>() == 0x70 && std::mem::offset_of!(Each, call) == 0x50);

/// Every stack of a group: `entry` holds a list of pointers and how many.
extern "system" fn each_group(this: *mut Each, entry: usize, _key: u32) -> u8 {
    let (Some(list), Some(count)) = (read::<usize>(entry + 8), read::<u16>(entry + 0x10)) else { return 1 };
    // SAFETY: the game copies the object bit for bit; its first word is the caller's list, which
    // outlives the call.
    let out = unsafe { &mut *(*this).out };
    for i in 0..count as usize {
        if let Some(stack) = read::<usize>(list + i * 8).filter(|&s| s >= 0x1_0000)
            && out.len() < MOST_STACKS
        {
            out.push(stack);
        }
    }
    1
}

/// Which stacks give how much of `n`: each at most what it holds, in order.
fn split(quantities: &[i64], mut n: i64) -> Vec<(usize, i64)> {
    let mut out = Vec::new();
    for (i, &q) in quantities.iter().enumerate() {
        let part = q.min(n);
        if out.len() == REMOVALS || n <= 0 {
            break;
        }
        if part > 0 {
            out.push((i, part));
            n -= part;
        }
    }
    out
}

pub struct Wallet {
    base: usize,
    on: bool,
}

impl Wallet {
    pub fn at(base: usize) -> Wallet {
        let bad = SITES.iter().find(|s| !same(base + s.rva, s.bytes));
        if let Some(s) = bad {
            tracing::warn!("online: {} is not what build 1.0.2.1 has there: money off", s.name);
        }
        Wallet { base, on: bad.is_none() }
    }

    fn call(&mut self, rva: usize, args: &[u64]) -> Option<u64> {
        let r = guarded(self.base, rva, args);
        if r.is_none() && std::mem::replace(&mut self.on, false) {
            tracing::warn!("online: money off for good after that fault");
        }
        r
    }

    /// The stacks of cash in one place, with what each holds.
    fn stacks(&mut self, inventory: usize, place: u32) -> Option<Vec<(usize, i64)>> {
        let definition = self.call(ITEM_DEFINITION, &[place as u64])?;
        if definition < 0x1_0000 {
            return Some(Vec::new());
        }
        let mut found: Vec<usize> = Vec::new();
        let mut each = Each {
            out: &mut found,
            filter: 0,
            name: CASH,
            pad: [0; 0x40],
            call: each_group as *const () as usize,
            copy: self.base + CALLBACK_COPY,
            destroy: self.base + CALLBACK_DESTROY,
            tail: 0,
        };
        self.call(FOR_EACH, &[inventory as u64, definition, (&raw mut each) as u64])?;
        Some(found.into_iter().filter_map(|s| read::<i64>(s + QUANTITY).map(|q| (s, q.max(0)))).collect())
    }

    /// In hand first, then in the bank.
    fn all(&mut self, inventory: usize) -> Option<Vec<(usize, i64)>> {
        let mut all = self.stacks(inventory, IN_HAND)?;
        for place in IN_BANK {
            all.extend(self.stacks(inventory, place)?);
        }
        Some(all)
    }

    fn inventory<R>(&mut self, f: impl FnOnce(&mut Wallet, usize) -> Option<R>) -> Option<R> {
        if !self.on {
            return None;
        }
        // One hold of the game's lock: it may move or free the stacks once let go.
        let _held = Held::take(self.base)?;
        let inventory = self.call(LOCAL_INVENTORY, &[])? as usize;
        if inventory < 0x1_0000 { None } else { f(self, inventory) }
    }

    /// What the player has, in hand and in the bank.
    pub fn money(&mut self) -> Option<i64> {
        self.inventory(|w, inventory| {
            let all = w.all(inventory)?;
            Some(all.iter().fold(0i64, |t, (_, q)| t.saturating_add(*q)).min(MOST_MONEY))
        })
    }

    /// Asks the game to give the player `by` dollars, or to take them; booked some frames later.
    pub fn change(&mut self, by: i64) -> bool {
        self.inventory(|w, inventory| {
            let query = read::<u64>(inventory + QUERY).filter(|&q| q >= 0x1_0000)?;
            let none = read::<u32>(w.base + NO_TRANSACTION)?;
            let mut done = false;
            if by > 0 {
                let (mut transaction, flags) = (none, 0u64);
                let args =
                    [query, (&raw mut transaction) as u64, CASH as u64, by as u64, REASON, (&raw const flags) as u64];
                w.call(PAY_CREDIT, &args)?;
                done = transaction != none;
            } else if by < 0 {
                // The account is the server's: what the game has in its own bank goes first.
                let mut all = w.all(inventory)?;
                all.reverse();
                let quantities: Vec<i64> = all.iter().map(|s| s.1).collect();
                for (i, part) in split(&quantities, -by) {
                    let id = read::<[u64; 2]>(all[i].0 + ITEM_ID)?;
                    let mut transaction = none;
                    let args = [query, (&raw mut transaction) as u64, id.as_ptr() as u64, part as u64, REASON];
                    w.call(REMOVE, &args)?;
                    done |= transaction != none;
                }
            }
            Some(done)
        })
        .unwrap_or(false)
    }

    /// The amounts on the screen are read again, as the game does after a booking.
    pub fn refresh(&mut self) {
        let _ = self.inventory(|w, _| {
            let mut totals = [0u64; 4];
            for (t, at) in totals.iter_mut().zip([ALL_TOTAL, CASH_TOTAL, STASH_TOTAL, BANK_TOTAL]) {
                *t = w.call(at, &[])?;
            }
            w.call(HUD_UPDATED, &totals)
        });
    }
}

const READ_EVERY_MS: u64 = 1_000;
/// A new body's inventory comes with it, a moment later.
const BODY_MS: u64 = 1_000;
/// The game books a change within this long.
const BOOKED_MS: u64 = 2_000;
const TRIES: u8 = 8;
/// An amount stays this long before it is saved: a purchase is one change.
const STAYS_MS: u64 = 2_000;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Stage {
    /// Given the character's money, `n` tries so far.
    #[default]
    New,
    Giving(u8),
    /// The money is the character's: what changes is theirs.
    Theirs,
    /// Other players' sums are being booked: how much, over what was there before, `tries` so far.
    Booking { by: i64, before: i64, tries: u8 },
    /// It could not be given: this body's money is not the character's, and never saved.
    NotTheirs,
}

/// Gives each body the character's money, then watches it.
#[derive(Debug, Default)]
pub struct Purse {
    who: Option<(i64, Entity)>,
    stage: Stage,
    next: u64,
    /// What the character has, as far as anyone was told.
    has: i64,
    /// The latest sum from or to another player that is in it.
    due: i64,
    seen: Option<(i64, u64)>,
    /// What comes in hand now is given back: out of a till, with no bag to put it in.
    pub barred: bool,
    given_back: u8,
}

impl Purse {
    /// Once a frame while the player is in the character's body; `saved` is what the character
    /// has, and which sums from other players are in it; `dues` those the server knows of. The
    /// new amount, once it changed and stayed, with the latest sum in it.
    pub fn step(
        &mut self,
        g: &mut impl Game,
        now: u64,
        id: i64,
        ped: Entity,
        saved: (i64, i64),
        dues: &[(i64, i64)],
    ) -> Option<(i64, i64)> {
        if self.who != Some((id, ped)) {
            *self = Purse { who: Some((id, ped)), next: now + BODY_MS, has: saved.0, due: saved.1, barred: self.barred, ..Purse::default() };
        }
        if now < self.next || self.stage == Stage::NotTheirs {
            return None;
        }
        self.next = now + READ_EVERY_MS;
        if g.is_dead(ped) {
            self.seen = None;
            return None;
        }
        let money = g.money()?;
        match self.stage {
            Stage::New | Stage::Giving(_) if money == self.has => {
                tracing::info!("online: the character's money is in the game: {money} dollars");
                self.stage = Stage::Theirs;
                g.show_money();
            }
            Stage::New | Stage::Giving(_) => {
                let tries = if let Stage::Giving(n) = self.stage { n } else { 0 };
                if tries >= TRIES {
                    tracing::warn!("online: the character's money could not be given: {money} dollars instead of {}, not saved", self.has);
                    self.stage = Stage::NotTheirs;
                    return None;
                }
                self.stage = Stage::Giving(tries + 1);
                self.next = now + BOOKED_MS;
                g.change_money(self.has - money);
            }
            Stage::Theirs => {
                let new = dues.iter().filter(|d| d.0 > self.due);
                let (last, by) = new.fold((self.due, 0), |(last, by), d| (last.max(d.0), by + d.1));
                if last != self.due {
                    self.due = last;
                    self.book(g, now, money, by, 1);
                    return None;
                }
                if !self.barred || money <= self.has {
                    self.given_back = 0;
                } else if self.given_back < TRIES {
                    self.given_back += 1;
                    (self.seen, self.next) = (None, now + BOOKED_MS);
                    tracing::info!("online: {} dollars out of a till are given back: no bag", money - self.has);
                    g.change_money(self.has - money);
                    if self.given_back == 1 {
                        crate::rob::hand().say(seventh_house::rob::NO_BAG, false, now);
                    }
                    return None;
                }
                match self.seen {
                    Some((m, since)) if m == money => {
                        if money != self.has && now.saturating_sub(since) >= STAYS_MS {
                            self.has = money;
                            return Some((money, self.due));
                        }
                    }
                    _ => self.seen = Some((money, now)),
                }
            }
            // Something bought meanwhile hides the sum, never the fact that it was booked.
            Stage::Booking { by, before, .. } if money != before || by == 0 || (by < 0 && money == 0) => {
                tracing::info!("online: {by} dollars from other players booked: {money} dollars");
                (self.stage, self.seen, self.has) = (Stage::Theirs, None, money);
                g.show_money();
                return Some((money, self.due));
            }
            Stage::Booking { by, before, tries } if tries < TRIES => self.book(g, now, before, by, tries + 1),
            Stage::Booking { by, .. } => {
                tracing::warn!("online: {by} dollars from other players could not be booked: this body's money is not saved");
                self.stage = Stage::NotTheirs;
            }
            Stage::NotTheirs => {}
        }
        None
    }

    fn book(&mut self, g: &mut impl Game, now: u64, before: i64, by: i64, tries: u8) {
        self.stage = Stage::Booking { by, before, tries };
        self.next = now + BOOKED_MS;
        if by != 0 {
            g.change_money(by);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const PED: Entity = [9, 9];

    struct Run {
        g: FakeGame,
        p: Purse,
        now: u64,
        saved: Vec<i64>,
        has: (i64, i64),
        dues: Vec<(i64, i64)>,
    }

    impl Run {
        fn new(in_game: Option<i64>, has: i64) -> Run {
            let mut g = FakeGame::in_world();
            g.money = in_game;
            Run { g, p: Purse::default(), now: 0, saved: Vec::new(), has: (has, 0), dues: Vec::new() }
        }

        fn pass(&mut self, ms: u64, ped: Entity) {
            for _ in 0..ms / 16 {
                self.now += 16;
                if let Some(m) = self.p.step(&mut self.g, self.now, 4, ped, self.has, &self.dues) {
                    self.has = m;
                    self.saved.push(m.0);
                }
            }
        }
    }

    #[test]
    fn a_body_gets_the_characters_money_and_what_changes_is_saved() {
        // What a fresh story has in the pocket is nobody's.
        let mut r = Run::new(Some(350), 2_000);
        r.pass(8_000, PED);
        assert_eq!((r.g.money, r.saved.len()), (Some(2_000), 0));
        // Two things bought in a row: one saving.
        r.g.money = Some(1_900);
        r.pass(1_500, PED);
        r.g.money = Some(1_750);
        r.pass(8_000, PED);
        assert_eq!(r.saved, [1_750]);
        // Another body after a death, with an inventory of its own.
        r.g.money = Some(0);
        r.pass(8_000, [10, 9]);
        assert_eq!((r.g.money, r.saved.len()), (Some(1_750), 1));
    }

    #[test]
    fn what_comes_out_of_a_till_without_a_bag_is_given_back() {
        let mut r = Run::new(Some(0), 500);
        r.pass(6_000, PED);
        r.p.barred = true;
        r.g.money = Some(740);
        r.pass(6_000, PED);
        assert_eq!((r.g.money, r.saved.as_slice()), (Some(500), &[][..]));
        // What is paid there is paid.
        r.g.money = Some(450);
        r.pass(6_000, PED);
        r.p.barred = false;
        r.g.money = Some(700);
        r.pass(6_000, PED);
        assert_eq!((r.g.money, r.saved.as_slice()), (Some(700), &[450, 700][..]));
    }

    #[test]
    fn money_that_cannot_be_given_or_read_is_never_saved() {
        let mut r = Run::new(Some(350), 2_000);
        r.g.money_stuck = true;
        r.pass(60_000, PED);
        assert_eq!(r.p.stage, Stage::NotTheirs);
        r.g.money = Some(90_000);
        r.pass(10_000, PED);
        assert!(r.saved.is_empty());
        let mut r = Run::new(None, 2_000);
        r.pass(60_000, PED);
        assert!(r.saved.is_empty() && r.p.stage == Stage::New, "asked again, no more");
    }

    #[test]
    fn a_sum_from_another_player_is_booked_once() {
        let mut r = Run::new(Some(350), 2_000);
        // Those up to 5 were in what the server said the character has.
        (r.has.1, r.dues) = (5, vec![(5, 900)]);
        r.pass(8_000, PED);
        assert_eq!((r.g.money, r.saved.len()), (Some(2_000), 0));
        r.dues = vec![(5, 900), (8, 500), (9, -200)];
        r.pass(6_000, PED);
        assert_eq!((r.g.money, r.has, r.saved.clone()), (Some(2_300), (2_300, 9), vec![2_300]));
        // The server forgot them, then more comes; what is bought then is one more change.
        r.dues = vec![(12, -2_300)];
        r.pass(6_000, PED);
        assert_eq!((r.g.money, r.has), (Some(0), (0, 12)));
        // Another body before one was booked: with it, not twice.
        r.dues = vec![(12, -2_300), (13, 40)];
        r.pass(8_000, [10, 9]);
        assert_eq!((r.g.money, r.has), (Some(40), (40, 13)));
        r.pass(8_000, [11, 9]);
        assert_eq!(r.g.money, Some(40));
    }

    #[test]
    fn a_sum_that_cannot_be_booked_saves_nothing() {
        let mut r = Run::new(Some(2_000), 2_000);
        r.pass(3_000, PED);
        r.g.money_stuck = true;
        r.dues = vec![(1, 500)];
        r.pass(60_000, PED);
        assert!(r.saved.is_empty() && r.p.stage == Stage::NotTheirs, "the server still has them");
    }

    #[test]
    fn a_sum_comes_from_as_many_stacks_as_it_takes() {
        assert_eq!(split(&[100, 0, 50, 70], 160), [(0, 100), (2, 50), (3, 10)]);
        assert_eq!(split(&[100], 500), [(0, 100)]);
        assert_eq!(split(&[1; 100], 100).len(), REMOVALS);
        assert!(split(&[5], 0).is_empty());
    }

    #[test]
    fn another_build_has_no_money() {
        let image = vec![0u8; NO_TRANSACTION + 64];
        let mut w = Wallet::at(image.as_ptr() as usize);
        assert!(!w.on && w.money().is_none() && !w.change(5));
        w.refresh();
    }
}
