//! The gun shops are the game's own: its seller, its counters, its lockers, the parts of a weapon.
//! Our circle and our list are not there, unless the game's shop does not open.
//!
//! What was missing online (see "The gun shops are the game's" in `docs/online.md`): each shop is a
//! program of the world, which the game starts as the player comes near. Its main script, which runs
//! online too, hands a shop that is started to the shops' script. Online these programs stay on and
//! are never started. So the one the player comes to is started here, by the very command the game's
//! scripts start theirs with, and all that follows is the game's.
//!
//! `LARP_ONLINE_GUN_SHOP=0`: our own list, as at the other shops.

use crate::atlas::{Kind, Spot};
use crate::atlas_places::PLACES;
use crate::circle::Point;
use crate::natives::Game;
use crate::shops::WORLD_SHOPS;

/// A shop is come to from here and left from there.
const NEAR_M: f32 = 50.0;
const LEFT_M: f32 = 70.0;
const HIGH_M: f32 = 12.0;
/// The game's table and ours put one shop at two points this near.
const SAME_M: f32 = 40.0;
/// This near its door or its seller, inside, the player is there to buy.
const COUNTER_M: f32 = 20.0;
const LOOK_EVERY_MS: u64 = 1_000;
/// The game has so long to start it by itself, then it is asked to, a few times.
const FIRST_MS: u64 = 1_500;
const AGAIN_MS: u64 = 4_000;
const STARTS: u8 = 5;
/// From here on the game's number for a start says that it is one.
const STARTED: i32 = 5;
/// What is in hand so long after a payment is what was paid for.
const PAID_MS: u64 = 6_000;
/// At the counter for so long without the game's shop: ours.
const WAIT_MS: u64 = 15_000;

/// A program of the world, as the game has it now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// The place it belongs to.
    pub name: u32,
    pub is: [u64; 2],
    /// Its switch; whether it is there; whether it could start, and the game's number for why not.
    pub on: bool,
    pub live: bool,
    pub may: bool,
    pub why: i32,
    pub flags: u32,
}

impl std::fmt::Display for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [a, b] = self.is;
        let (on, live) = (if self.on { "on" } else { "off" }, if self.live { "there" } else { "not there" });
        write!(f, "program {a:016x}{b:016x} of {:08x}: {on}, {live}, ", self.name)?;
        if self.may { write!(f, "may start") } else { write!(f, "may not start ({})", self.why) }?;
        write!(f, ", flags {:x}", self.flags)
    }
}

/// What the game's shop does with the weapon in hand ([`crate::fittings`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Counter {
    /// The player is not in it.
    #[default]
    Away,
    /// Its parts are tried on, and nothing is theirs yet.
    Trying,
    /// Something was just paid.
    Paid,
}

/// The gun shop the player is near.
#[derive(Debug)]
struct Shop {
    at: [f32; 3],
    since: u64,
    program: Option<Program>,
    starts: u8,
    next_start: u64,
    /// The shops' script runs; it ran.
    runs: bool,
    ran: bool,
    seller: bool,
    /// At the counter without it since.
    waits: Option<u64>,
    /// Our list is there instead; asked for by the player, it stays.
    ours: bool,
    asked: bool,
    money: Option<i64>,
    paid: Option<u64>,
    /// The player is at its counter.
    counter: bool,
}

#[derive(Debug)]
pub(crate) struct GunShops {
    /// Our own list everywhere.
    pub(crate) off: bool,
    next: u64,
    shop: Option<Shop>,
}

impl Default for GunShops {
    fn default() -> GunShops {
        let off = std::env::var("LARP_ONLINE_GUN_SHOP").is_ok_and(|v| v.trim() == "0");
        GunShops { off, next: 0, shop: None }
    }
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether a gun shop is nearer than so many metres: what is there is the game's to sell.
pub(crate) fn nearer(pos: [f32; 3], than: f32) -> bool {
    let guns = PLACES.iter().filter(|p| p.0 == Kind::Guns).flat_map(|p| p.1);
    guns.into_iter().any(|at| flat(*at, pos) < than && (at[2] - pos[2]).abs() <= HIGH_M)
}

impl GunShops {
    /// Not in the world any more, or somewhere else in it.
    pub(crate) fn forget(&mut self) {
        *self = GunShops { off: self.off, next: 0, shop: None };
    }

    /// Whether our circle is at this point.
    pub(crate) fn is_ours(&self, p: &Point) -> bool {
        p.kind != Kind::Guns || self.off || self.shop.as_ref().is_some_and(|s| s.ours && flat(s.at, p.at) <= SAME_M)
    }

    /// Whether the game's shop is serving the player.
    pub(crate) fn counter(&self, now: u64) -> Counter {
        match &self.shop {
            Some(s) if s.runs && s.counter => {
                if s.paid.is_some_and(|at| now.saturating_sub(at) <= PAID_MS) { Counter::Paid } else { Counter::Trying }
            }
            _ => Counter::Away,
        }
    }

    /// The player asked for our circle there.
    pub(crate) fn ask_ours(&mut self) {
        if let Some(s) = self.shop.as_mut().filter(|s| !s.asked) {
            tracing::info!("online: gun shop: our own list, asked for by the player");
            (s.ours, s.asked) = (true, true);
        }
    }

    /// Now and then; `points`: where something is sold; `inside`: under a roof. True: the game's
    /// shop did not open, and ours is there from now on.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3], inside: bool, spots: &[Spot], points: &[Point]) -> bool {
        if self.off || now < self.next {
            return false;
        }
        self.next = now + LOOK_EVERY_MS;
        let near = |p: &&Point, m: f32| p.kind == Kind::Guns && flat(p.at, pos) <= m && (p.at[2] - pos[2]).abs() <= HIGH_M;
        if let Some(s) = self.shop.take_if(|s| flat(s.at, pos) > LEFT_M) {
            let what = if s.ran { "the game's shop ran" } else { "the game's shop never ran" };
            tracing::info!("online: gun shop: left after {} s: {what}", now.saturating_sub(s.since) / 1000);
        }
        if self.shop.is_none() {
            let Some(p) = points.iter().filter(|p| near(p, NEAR_M)).min_by(|a, b| flat(a.at, pos).total_cmp(&flat(b.at, pos))) else { return false };
            self.shop = Some(Shop {
                at: p.at,
                since: now,
                program: None,
                starts: 0,
                next_start: now + FIRST_MS,
                runs: false,
                ran: false,
                seller: false,
                waits: None,
                ours: false,
                asked: false,
                money: None,
                paid: None,
                counter: false,
            });
            tracing::info!("online: gun shop: near the one at {:.0?}, {:.0} m", p.at, flat(p.at, pos));
        }
        let Some(s) = &mut self.shop else { return false };
        let stand = points.iter().find(|p| p.kind == Kind::Guns && p.at == s.at).and_then(|p| p.stand);
        s.follow(g, now, spots);
        if stand.is_some() && !std::mem::replace(&mut s.seller, true) {
            tracing::info!("online: gun shop: the seller is there, {:.0} m from the player", stand.map_or(0.0, |at| flat(at, pos)));
        }
        let counter = inside && (flat(s.at, pos) <= COUNTER_M || stand.is_some_and(|at| flat(at, pos) <= COUNTER_M));
        s.counter = counter;
        s.wait(now, counter)
    }
}

impl Shop {
    fn follow(&mut self, g: &mut impl Game, now: u64, spots: &[Spot]) {
        let runs = g.running_scripts().iter().any(|s| s.1 == WORLD_SHOPS);
        if runs != self.runs {
            self.runs = runs;
            self.ran |= runs;
            let after = now.saturating_sub(self.since) / 1000;
            tracing::info!("online: gun shop: the game's shop script {}, {after} s after coming near", if runs { "started" } else { "ended" });
        }
        let money = g.money();
        if let (true, Some(was), Some(is)) = (self.runs, self.money, money)
            && is < was
        {
            self.paid = Some(now);
            tracing::info!("online: gun shop: {} dollars paid to the game's shop, {is} left", was - is);
        }
        self.money = money;
        let name = spots.iter().find(|s| s.kind == Kind::Guns && flat(s.at, self.at) <= SAME_M).map_or(0, |s| s.name);
        let program = g.program(name, self.at);
        if program != self.program {
            self.program = program;
            match program {
                Some(p) => tracing::info!("online: gun shop: {p}"),
                None => tracing::info!("online: gun shop: the game has no program for it"),
            }
        }
        if let Some(p) = program.filter(|p| !p.live && !self.runs)
            && self.starts < STARTS
            && now >= self.next_start
        {
            (self.starts, self.next_start) = (self.starts + 1, now + AGAIN_MS);
            let how = g.start_program(p.is);
            let did = if how.is_some_and(|n| n >= STARTED) { "started" } else { "not started" };
            tracing::info!("online: gun shop: its program is asked to start ({} of {STARTS}): {did} ({how:?})", self.starts);
        }
    }

    /// True once, when the wait is over.
    fn wait(&mut self, now: u64, counter: bool) -> bool {
        if self.runs {
            self.waits = None;
            if self.ours && !self.asked {
                self.ours = false;
                tracing::info!("online: gun shop: the game's shop is open after all: our list goes");
            }
            return false;
        }
        if !counter || self.ours {
            self.waits = None;
            return false;
        }
        let since = *self.waits.get_or_insert(now);
        self.ours = now.saturating_sub(since) >= WAIT_MS;
        if self.ours {
            let program = self.program.map_or_else(|| "no program".to_string(), |p| p.to_string());
            tracing::warn!("online: gun shop: the game's shop did not open in {} s at the counter, ours is there instead; {program}; asked to start {} time(s)", WAIT_MS / 1000, self.starts);
        }
        self.ours
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const AT: [f32; 3] = [15_000.0, 15_000.0, 10.0];
    const DOOR: Point = Point { kind: Kind::Guns, at: AT, stand: None };

    struct Run {
        g: FakeGame,
        s: GunShops,
        now: u64,
        gave_up: u32,
    }

    impl Run {
        fn new() -> Run {
            let mut g = FakeGame::in_world();
            g.money = Some(1_000);
            g.program = Some(Program { name: 7, is: [1, 2], on: true, why: 7, ..Program::default() });
            Run { g, s: GunShops { off: false, next: 0, shop: None }, now: 1_000, gave_up: 0 }
        }

        fn pass(&mut self, ms: u64, x: f32, inside: bool) {
            let spots = [Spot { name: 7, kind: Kind::Guns, at: AT }];
            for _ in 0..ms / 250 {
                self.now += 250;
                let pos = [AT[0] + x, AT[1], AT[2] + 1.0];
                self.gave_up += self.s.step(&mut self.g, self.now, pos, inside, &spots, &[DOOR]) as u32;
            }
        }

        fn starts(&self) -> usize {
            self.g.log.iter().filter(|l| l.starts_with("start program")).count()
        }
    }

    #[test]
    fn the_games_shop_is_started_once_and_ours_is_not_there() {
        let mut r = Run::new();
        r.g.programs_start = true;
        r.pass(5_000, 60.0, false);
        assert_eq!(r.starts(), 0, "too far");
        r.pass(5_000, 40.0, false);
        assert_eq!(r.g.log, ["start program [1, 2]"]);
        r.g.scripts.push((9, WORLD_SHOPS));
        r.pass(60_000, 3.0, true);
        assert!(r.starts() == 1 && r.gave_up == 0 && !r.s.is_ours(&DOOR));
        assert_eq!(r.s.counter(r.now), Counter::Trying);
        r.g.money = r.g.money.map(|m| m - 100);
        r.pass(1_000, 3.0, true);
        assert_eq!((r.s.counter(r.now), r.s.counter(r.now + 9_000)), (Counter::Paid, Counter::Trying));
        r.pass(1_000, 30.0, false);
        assert_eq!(r.s.counter(r.now), Counter::Away);
        // Another shop's circle is none of this.
        assert!(r.s.is_ours(&Point { kind: Kind::Grocery, ..DOOR }));
        // Left and come back to: started again if it is gone.
        r.g.scripts.pop();
        r.g.program.as_mut().unwrap().live = false;
        r.pass(2_000, 90.0, false);
        r.pass(5_000, 3.0, true);
        assert_eq!(r.starts(), 2);
    }

    #[test]
    fn a_shop_that_does_not_open_is_ours_after_a_wait_at_its_counter() {
        let mut r = Run::new();
        r.pass(60_000, 30.0, false);
        assert!(r.starts() == STARTS as usize && !r.s.is_ours(&DOOR), "nobody waits in the street");
        r.pass(WAIT_MS - 2_000, 3.0, true);
        assert_eq!((r.gave_up, r.s.is_ours(&DOOR)), (0, false));
        r.pass(4_000, 3.0, true);
        assert_eq!((r.gave_up, r.s.is_ours(&DOOR)), (1, true));
        // Late is not too late.
        r.g.scripts.push((9, WORLD_SHOPS));
        r.pass(2_000, 3.0, true);
        assert!(!r.s.is_ours(&DOOR));
        // Running and of no use: the player has the last word.
        r.s.ask_ours();
        r.pass(5_000, 3.0, true);
        assert!(r.s.is_ours(&DOOR));
        r.pass(2_000, 90.0, false);
        assert!(!r.s.is_ours(&DOOR), "until they leave");
    }

    #[test]
    fn a_shop_without_a_program_is_ours_too() {
        let mut r = Run::new();
        r.g.program = None;
        r.pass(WAIT_MS + 2_000, 3.0, true);
        assert_eq!((r.starts(), r.gave_up), (0, 1));
    }

    #[test]
    fn switched_off_nothing_is_asked_of_the_game() {
        let mut r = Run::new();
        r.s.off = true;
        r.pass(30_000, 3.0, true);
        assert!(r.s.is_ours(&DOOR) && r.starts() == 0 && r.gave_up == 0);
        r.s.forget();
        assert!(r.s.off);
    }

    #[test]
    fn a_gun_shop_is_known_by_where_it_is() {
        let at = PLACES.iter().find(|p| p.0 == Kind::Guns).unwrap().1[0];
        assert!(nearer([at[0] + 3.0, at[1], at[2]], 5.0) && !nearer([at[0] + 6.0, at[1], at[2]], 5.0));
        assert!(!nearer([at[0], at[1], at[2] + 50.0], 5.0));
    }
}
