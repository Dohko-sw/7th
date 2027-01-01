//! The activities, in the game of who plays them (`seventh_house::heist`; the rules are the
//! server's, `online/server/src/core/heist.rs`). What the server says is [`Play`]; from it the
//! player is held while everyone comes, kept inside the wall nobody sees, lent the weapons and the
//! vest all have ([`Lent`]), sees the money as it lies there ([`crate::cash`]) and the places that
//! count ([`crate::heist_paint`]), and takes money by holding the key that uses things.
//!
//! Meanwhile nothing else of the city is offered: shops, homes and garages have no circle.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard};

use seventh_house::heist::{self, ARMS, ATTACK, CARRIES, GRAB, GRAB_M, HOLD_M, HOME_M, Kind as Act, OUT_M, PLAY, Phase, Play, VEST};
use seventh_proto::phone::Call;

use crate::atlas::{Kind, Sign};
use crate::cash::{Cash, Money};
use crate::natives::{Entity, Game};
use crate::net::{Outgoing, Shared};
use crate::rings::{self, By};

/// The key is held this long for one bag.
pub(crate) const HOLD_MS: u64 = 1_100;
/// The numbers of what the game asks: this many after [`PLAY`].
pub(crate) const ASKS: u32 = 0x1_0000;
/// The middle of a body over the ground it stands on.
const BODY_M: f32 = 1.0;
const HIGH_M: f32 = 3.0;
/// Further past the wall than this, the server brings one back.
const THROUGH_M: f32 = 6.0;
/// Between two tries at giving the weapons: the game does it some frames later.
const GIVE_MS: u64 = 500;

/// What the server said last of the game the player is in, and when.
pub type Told = (Arc<Play>, u64);

/// The game the player is in, if any.
pub(crate) fn on(net: &Shared) -> Option<&Told> {
    net.heist.as_ref().filter(|_| net.state.is_welcomed() && net.playing.is_some())
}

/// Whether the player may hurt this one.
pub(crate) fn is_mate(play: &Play, id: u16) -> bool {
    play.phase != Phase::On || play.mates.iter().any(|m| m.net == id)
}

/// The key that takes money, between the tick and the keys.
#[derive(Debug, Default)]
pub(crate) struct Hand {
    /// There is money to take here.
    pub(crate) offer: bool,
    pub(crate) key: u8,
    pub(crate) since: Option<u64>,
    held: bool,
    took: bool,
    /// The player is dead.
    pub(crate) dead: bool,
    /// What the lent vest still takes.
    pub(crate) vest: f32,
}

impl Hand {
    const fn new() -> Hand {
        Hand { offer: false, key: b'E', since: None, held: false, took: false, dead: false, vest: 0.0 }
    }
}

#[cfg(not(test))]
pub(crate) fn hand() -> MutexGuard<'static, Hand> {
    static HAND: Mutex<Hand> = Mutex::new(Hand::new());
    HAND.lock().unwrap_or_else(|e| e.into_inner())
}

/// Each test has its own.
#[cfg(test)]
pub(crate) fn hand() -> MutexGuard<'static, Hand> {
    thread_local!(static HAND: &'static Mutex<Hand> = Box::leak(Box::new(Mutex::new(Hand::new()))));
    HAND.with(|h| *h).lock().unwrap_or_else(|e| e.into_inner())
}

impl Hand {
    /// One look at the key; whether it is ours now.
    pub(crate) fn act(&mut self, held: bool, key: u8, may: bool, now: u64) -> bool {
        let pressed = !std::mem::replace(&mut self.held, held) && held;
        self.key = key;
        if !self.offer || !may || !held {
            self.since = None;
            return self.offer && may;
        }
        if pressed {
            self.since = Some(now);
        }
        // Held on, it takes one after the other.
        if self.since.is_some_and(|at| now.saturating_sub(at) >= HOLD_MS) {
            (self.took, self.since) = (true, Some(now));
        }
        true
    }

    /// How far one is with the bag, 0 to 1.
    pub(crate) fn part(&self, now: u64) -> f32 {
        self.since.map_or(0.0, |at| (now.saturating_sub(at) as f32 / HOLD_MS as f32).min(1.0))
    }
}

/// Of a hit, what goes through the lent vest.
pub(crate) fn through(damage: i32) -> i32 {
    let mut h = hand();
    let held = h.vest.min(damage.max(0) as f32);
    h.vest -= held;
    damage - held as i32
}

/// The letter of a place to hold.
pub(crate) fn letter(i: usize) -> char {
    (b'A' + i as u8) as char
}

/// The places as the map shows them.
fn signs(p: &Play) -> Vec<Sign> {
    let money = p.loot.iter().map(|l| {
        let name = match l.team {
            Some(t) if t == p.team => "Ton butin",
            Some(_) => "Butin adverse",
            None => "Argent",
        };
        (Kind::Machine, l.at, name.to_string())
    });
    let crown = p.dropped.iter().filter(|_| p.kind == Act::Crown).map(|d| (Kind::Machine, d.at, "Le magot".to_string()));
    let points = p.points.iter().enumerate().map(|(i, o)| (Kind::Exit, o.at, format!("Point {}", letter(i))));
    money.chain(crown).chain(points).chain(p.out.map(|at| (Kind::Exit, at, "Sortie".into()))).collect()
}

/// Where the player's team brings its money, in the haul.
pub(crate) fn home(p: &Play) -> Option<[f32; 3]> {
    p.home.filter(|_| p.kind == Act::Haul)
}

/// The money itself has none: one sees it.
fn circles(p: &Play) -> Vec<rings::Spot> {
    if p.phase != Phase::On {
        return Vec::new();
    }
    let points = p.points.iter().map(|o| (o.at, HOLD_M));
    points.chain(home(p).map(|at| (at, HOME_M))).chain(p.out.map(|at| (at, OUT_M))).collect()
}

/// The money on the ground.
fn money(p: &Play) -> Vec<Money> {
    // As much as a place of the map had.
    let whole = (p.loot.iter().map(|l| l.money).max().unwrap_or(1)).max(p.pile).max(1);
    let piles = p.loot.iter().map(|l| Money::Pile(l.at, l.money as f32 / whole as f32));
    let bags = p.dropped.iter().map(|d| Money::Bag([d.at[0], d.at[1], d.at[2] - BODY_M]));
    piles.chain(bags).collect()
}

fn by(at: [f32; 3], to: [f32; 3], within: f32) -> bool {
    (at[0] - to[0]).hypot(at[1] - to[1]) <= within && (at[2] - to[2]).abs() <= HIGH_M
}

/// Whether someone at `at` can take money.
fn can_grab(p: &Play, at: [f32; 3]) -> bool {
    p.phase == Phase::On
        && (p.kind == Act::Haul || p.kind == Act::Heist && p.team == ATTACK)
        && p.back.is_none()
        && p.bags < CARRIES
        && p.loot.iter().any(|l| l.team != Some(p.team) && by(at, l.at, GRAB_M))
}

/// The weapons all have, on the player's body for as long as the game lasts. Their own are off it
/// meanwhile: [`crate::things::Keeper`] does not look then, and gives them back after.
#[derive(Debug, Default)]
struct Lent {
    ped: Option<Entity>,
    /// Full since they came, or came back.
    full: BTreeSet<u32>,
    drawn: bool,
    next: u64,
    /// The player's own that were on the body.
    own: BTreeSet<u32>,
}

impl Lent {
    fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, play: &Play, own: impl Iterator<Item = u32>) {
        if self.ped != Some(ped) {
            *self = Lent { ped: Some(ped), ..Lent::default() };
            hand().vest = VEST;
        }
        if now < self.next {
            return;
        }
        self.next = now + GIVE_MS;
        for w in own.filter(|w| ARMS.iter().all(|a| a.0 != *w)) {
            if g.has_weapon(ped, w) {
                g.take_weapon(ped, w);
                self.own.insert(w);
            }
        }
        for (w, rounds) in ARMS {
            if !g.has_weapon(ped, w) {
                g.give_weapon(ped, w, 1);
            } else if self.full.insert(w) {
                g.raise_rounds(ped, w, rounds as i32);
            }
        }
        if !self.drawn && self.full.len() == ARMS.len() && play.phase == Phase::On {
            self.drawn = true;
            g.hold_weapon(ped, ARMS[1].0);
        }
    }

    /// Dead: all of it is new when they are back.
    fn again(&mut self) {
        self.ped = None;
    }

    /// The end: nothing lent stays, not the rounds either.
    fn back(&mut self, g: &mut impl Game, ped: Option<Entity>) {
        hand().vest = 0.0;
        if let Some(ped) = ped.filter(|p| g.entity_exists(*p) && !g.is_dead(*p)) {
            for (w, _) in ARMS {
                if g.has_weapon(ped, w) {
                    g.raise_rounds(ped, w, 0);
                    g.take_weapon(ped, w);
                }
            }
        }
        *self = Lent::default();
    }
}

#[derive(Debug, Default)]
pub struct Heist {
    /// The player is held in place.
    held: Option<Entity>,
    is_on: bool,
    count: u32,
    shown: Option<Arc<Play>>,
    lent: Lent,
    pub(crate) cash: Cash,
}

impl Heist {
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    /// The world went, and what was in it.
    pub fn world_gone(&mut self) {
        self.cash.world_gone();
        self.shown = None;
        self.lent.again();
    }

    /// Each frame, wherever the player is. True on the frame a game begins.
    pub fn hold(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>, dead: bool, free: bool, net: &Shared) -> bool {
        let play = on(net).map(|t| &t.0);
        let began = play.is_some() && !self.is_on;
        if self.is_on != play.is_some() {
            self.is_on = play.is_some();
            tracing::info!("online: activity: {}", play.map_or("over".into(), |p| format!("{:?} on {}, team {} of {}, {} mates", p.kind, p.map, p.team, p.board.len(), p.mates.len())));
            if play.is_none() {
                self.lent.back(g, ped);
            }
        }
        if self.shown.as_ref() != play {
            self.shown = play.cloned();
            rings::set(By::Heist, &play.map_or_else(Vec::new, |p| circles(p)));
            crate::atlas::set_heist(play.map_or_else(Vec::new, |p| signs(p)));
            self.cash.set(now, play.map_or_else(Vec::new, |p| money(p)));
        }
        if free {
            self.cash.step(g, now);
        }
        if !self.is_on {
            *hand() = Hand { held: true, ..Hand::default() };
        }
        hand().dead = dead;
        // Brought back by the game before the server does: they wait where they are.
        let wait = play.is_some_and(|p| p.phase == Phase::Ready || p.phase == Phase::On && p.back.is_some());
        let whom = ped.filter(|_| wait && !dead && free);
        if self.held != whom {
            if let Some(old) = self.held.take().filter(|e| free && g.entity_exists(*e)) {
                g.freeze(old, false);
            }
            if let Some(ped) = whom {
                g.freeze(ped, true);
            }
            self.held = whom;
        }
        began
    }

    /// Each frame in the world, while a game is on. `own`: the weapons of the character.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, dead: bool, own: impl Iterator<Item = u32>, net: &Shared, out: &mut Vec<Outgoing>) {
        let Some((play, _)) = on(net) else { return };
        // Out for good, and back in the city before the end is told.
        let out_of_it = play.phase == Phase::On && play.result.is_some();
        if dead || play.back.is_some() || out_of_it {
            self.lent.again();
        } else if play.kind.is_armed() {
            self.lent.step(g, now, ped, play, own);
        }
        if !dead && !out_of_it && play.back.is_none() && play.phase != Phase::Over {
            wall(g, ped, play);
        }
        let at = g.coords(ped).filter(|_| !dead && g.vehicle_of(ped).is_none());
        let mut hand = hand();
        hand.offer = at.is_some_and(|at| can_grab(play, at));
        if std::mem::take(&mut hand.took) && hand.offer {
            self.count = (self.count + 1) % ASKS;
            out.push(Outgoing::Call(Call { number: PLAY + 1 + self.count, route: GRAB.into(), body: "{}".into() }));
        }
    }
}

/// Keeps the player, and what they drive, on this side of the line.
fn wall(g: &mut impl Game, ped: Entity, p: &Play) {
    let car = g.vehicle_of(ped);
    let who = car.unwrap_or(ped);
    let Some(at) = g.coords(who) else { return };
    let Some(to) = heist::walled(&p.zone, p.out, at) else { return };
    let (x, y) = (to[0] - at[0], to[1] - at[1]);
    let through = x.hypot(y);
    if through > THROUGH_M {
        return;
    }
    if car.is_none() {
        g.hold_at(ped, [to[0], to[1], at[2]]);
        return;
    }
    // What drives on is turned along the wall, and pushed back in.
    let v = g.velocity(who).unwrap_or([0.0; 3]);
    let inward = [x / through.max(1e-4), y / through.max(1e-4)];
    let into = (v[0] * inward[0] + v[1] * inward[1]).min(0.0);
    let push = 1.0 + through * 4.0 - into;
    g.set_velocity(who, [v[0] + inward[0] * push, v[1] + inward[1] * push, v[2]]);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::ConnState;
    use crate::remotes::fake::FakeGame;
    use seventh_house::heist::{Mate, Pile, Point, Stands};

    pub(crate) fn play(team: u8) -> Play {
        let stands = |team, score| Stands { team, name: None, men: 3, lives: Some(7), score };
        Play {
            kind: Act::Heist,
            trial: false,
            phase: Phase::On,
            left: 47_000,
            team,
            mates: vec![Mate { net: 3, name: "Marcus".into() }, Mate { net: 4, name: "Zoë".into() }],
            board: vec![stands(0, 10_000), stands(1, 50_000)],
            map: "Entrepôt du port".into(),
            zone: vec![[-30.0, -10.0, 0.0], [30.0, -10.0, 0.0], [30.0, 60.0, 0.0], [-30.0, 60.0, 0.0]],
            money: 60_000,
            pile: 20_000,
            loot: vec![Pile { at: [4.0, 12.0, 0.0], money: 15_000, team: None }, Pile { at: [14.0, 40.0, 0.0], money: 20_000, team: None }],
            points: vec![],
            home: None,
            dropped: vec![],
            carried: 15_000,
            gone: 10_000,
            out: None,
            holder: None,
            bags: 0,
            mine: 0,
            lives: Some(2),
            kills: 1,
            back: None,
            away: None,
            result: None,
        }
    }

    /// One of the others.
    pub(crate) fn other(kind: Act) -> Play {
        let names = ["Ana", "Marcus", "Zoë", "Dan", "Lena"];
        let n = if kind.alone() { 5 } else { 3 };
        let score = |i: usize| [[8, 5, 3, 2, 0], [84, 41, 17, 9, 0], [20_000, 15_000, 0, 0, 0]][match kind {
            Act::Battle | Act::Last => 0,
            Act::Haul => 2,
            _ => 1,
        }][i];
        let board = (0..n).map(|i| Stands { team: i as u8, name: kind.alone().then(|| names[i].into()), men: 1, lives: kind.lives(), score: score(i) }).collect();
        let base = play(1);
        let points = if kind == Act::Hold {
            vec![Point { at: [4.0, 12.0, 0.0], team: Some(1), by: None, part: 0 }, Point { at: [-9.0, 30.0, 0.0], team: Some(0), by: Some(1), part: 60 }, Point { at: [14.0, 40.0, 0.0], team: None, by: None, part: 0 }]
        } else {
            vec![]
        };
        let mut loot = if kind == Act::Haul { base.loot.clone() } else { vec![] };
        if kind == Act::Haul {
            loot.push(Pile { at: [-8.0, 16.0, 0.0], money: 15_000, team: Some(1) });
        }
        Play { kind, left: 184_000, mates: if kind.alone() { vec![] } else { base.mates.clone() }, board, points, home: (kind == Act::Haul).then_some([-8.0, 16.0, 0.0]), loot, carried: 0, gone: 0, lives: kind.lives(), ..base }
    }

    pub(crate) fn told(p: Play) -> Shared {
        let mut net = Shared::new("me");
        net.state = ConnState::Welcomed { id: 7 };
        let look = seventh_proto::Look::default();
        net.playing = Some(seventh_proto::roster::Entry { id: 4, name: "Ana".into(), look, money: 0, xp: 0, manner: Default::default() });
        net.heist = Some((Arc::new(p), 0));
        net
    }

    #[test]
    fn the_key_held_takes_one_bag_after_the_other_and_only_at_the_money() {
        let (mut g, mut h, mut out) = (FakeGame::in_world(), Heist::default(), vec![]);
        let me = g.player.unwrap();
        g.coords.insert(me, [4.5, 12.0, 1.0]);
        let net = told(play(0));
        *hand() = Hand::default();
        assert!(h.hold(&mut g, 0, Some(me), false, true, &net) && !h.hold(&mut g, 0, Some(me), false, true, &net));
        h.step(&mut g, 0, me, false, std::iter::empty(), &net, &mut out);
        assert!(hand().offer && out.is_empty());
        let mut taken = vec![];
        for t in 0..240u64 {
            assert!(hand().act(true, b'E', true, 1_000 + t * 10));
            h.step(&mut g, 0, me, false, std::iter::empty(), &net, &mut taken);
        }
        assert_eq!(taken.len(), 2, "{taken:?}");
        assert!(matches!(&taken[0], Outgoing::Call(c) if c.route == GRAB && c.number > PLAY));
        // Let go of, it begins again.
        hand().act(false, b'E', true, 4_000);
        assert_eq!(hand().part(4_500), 0.0);
        for p in [play(1), Play { bags: CARRIES, ..play(0) }, Play { phase: Phase::Ready, ..play(0) }] {
            h.step(&mut g, 0, me, false, std::iter::empty(), &told(p), &mut out);
            assert!(!hand().offer && !hand().act(true, b'E', true, 5_000));
        }
        // Away from it there is nothing.
        g.coords.insert(me, [-9.0, 30.0, 1.0]);
        h.step(&mut g, 0, me, false, std::iter::empty(), &net, &mut out);
        assert!(!hand().offer && out.is_empty());
        rings::set(By::Heist, &[]);
    }

    #[test]
    fn one_is_held_before_it_begins_and_until_the_server_brings_them_back() {
        let (mut g, mut h) = (FakeGame::in_world(), Heist::default());
        let me = g.player.unwrap();
        let ready = told(Play { phase: Phase::Ready, ..play(1) });
        h.hold(&mut g, 0, Some(me), false, true, &ready);
        assert!(g.frozen.contains(&me) && rings::of(By::Heist).is_empty());
        let net = told(Play { out: Some([20.0, 60.0, 0.0]), ..play(1) });
        h.hold(&mut g, 0, Some(me), false, true, &net);
        assert!(!g.frozen.contains(&me));
        assert_eq!(rings::of(By::Heist).len(), 1, "the way out: the money has no circle");
        assert_eq!(rings::of(By::Heist)[0].1, OUT_M);
        let dead = told(Play { back: Some(9_000), ..play(1) });
        h.hold(&mut g, 0, Some(me), true, true, &dead);
        assert!(!g.frozen.contains(&me), "a dead body falls");
        h.hold(&mut g, 0, Some(me), false, true, &dead);
        assert!(g.frozen.contains(&me));
        // The game over, or the server gone, nobody stays held.
        let lost = Shared { state: ConnState::Connecting, ..dead };
        h.hold(&mut g, 0, Some(me), false, true, &lost);
        assert!(!g.frozen.contains(&me) && !h.is_on() && rings::of(By::Heist).is_empty());
    }

    #[test]
    fn only_the_other_side_may_be_hurt_and_only_while_it_goes_on() {
        let p = play(0);
        assert!(is_mate(&p, 3) && !is_mate(&p, 9));
        assert!(is_mate(&Play { phase: Phase::Ready, ..p }, 9));
    }

    #[test]
    fn everyone_has_the_same_weapons_and_gets_their_own_back() {
        const OWN: u32 = 0x6390_0E61;
        let (mut g, mut h, mut out) = (FakeGame::in_world(), Heist::default(), vec![]);
        let me = g.player.unwrap();
        g.coords.insert(me, [0.0, 0.0, 1.0]);
        g.weapons.insert(OWN, 40);
        let net = told(play(0));
        h.hold(&mut g, 0, Some(me), false, true, &net);
        for t in 0..6u64 {
            h.step(&mut g, t * 600, me, false, [OWN, ARMS[0].0].into_iter(), &net, &mut out);
        }
        assert!(!g.weapons.contains_key(&OWN));
        assert_eq!(ARMS.map(|a| g.weapons[&a.0]), ARMS.map(|a| a.1 as i32));
        assert_eq!(g.copies_hold[&me], ARMS[1].0, "the rifle is in their hands");
        // The vest takes the first hits whole, then lets the rest through.
        let full = hand().vest;
        assert_eq!((full, through(60), through(60), through(60)), (VEST, 0, 20, 60));
        // Shot empty and back from the dead, they have all of it again.
        g.weapons.insert(ARMS[1].0, 3);
        h.step(&mut g, 9_000, me, true, std::iter::empty(), &net, &mut out);
        h.step(&mut g, 9_600, me, false, std::iter::empty(), &net, &mut out);
        assert_eq!(g.weapons[&ARMS[1].0], ARMS[1].1 as i32);
        assert_eq!(hand().vest, VEST);
        let over = Shared { heist: None, ..net };
        h.hold(&mut g, 10_000, Some(me), false, true, &over);
        assert!(ARMS.iter().all(|a| !g.weapons.contains_key(&a.0)) && hand().vest == 0.0);
    }

    #[test]
    fn the_wall_holds_who_walks_and_turns_who_drives() {
        let mut g = FakeGame::in_world();
        let me = g.player.unwrap();
        let p = play(0);
        g.coords.insert(me, [30.4, 20.0, 1.3]);
        wall(&mut g, me, &p);
        let at = g.coords[&me];
        assert!((29.9..30.0).contains(&at[0]) && at[1..] == [20.0, 1.3], "{at:?}");
        wall(&mut g, me, &p);
        assert_eq!(g.coords[&me], at, "inside, one is left alone");
        // Brought far out by something else: the server sees to that.
        g.coords.insert(me, [90.0, 20.0, 1.3]);
        wall(&mut g, me, &p);
        assert_eq!(g.coords[&me][0], 90.0);
        let car = [77, 0];
        g.add_vehicle(car, 5, [30.5, 20.0, 1.0]);
        g.velocities.insert(car, [12.0, 9.0, 0.0]);
        g.seated.insert(me, (car, -1));
        wall(&mut g, me, &p);
        let v = g.velocities[&car];
        assert!(v[0] < 0.0 && (v[1] - 9.0).abs() < 0.1, "{v:?}");
    }

    #[test]
    fn the_money_is_seen_where_it_lies() {
        let p = Play { dropped: vec![seventh_house::heist::Dropped { at: [3.0, 3.0, 1.0], money: 5_000 }], ..play(0) };
        assert_eq!(money(&p), [Money::Pile([4.0, 12.0, 0.0], 0.75), Money::Pile([14.0, 40.0, 0.0], 1.0), Money::Bag([3.0, 3.0, 0.0])]);
        let haul = other(Act::Haul);
        assert!(circles(&haul).iter().any(|c| c.1 == HOME_M) && circles(&other(Act::Hold)).len() == 3 && circles(&other(Act::Crown)).is_empty());
        // One takes the others', never one's own.
        assert!(can_grab(&haul, [4.0, 12.0, 1.0]) && !can_grab(&haul, [-8.0, 16.0, 1.0]));
        assert!(!can_grab(&other(Act::Battle), [4.0, 12.0, 1.0]));
    }
}
