//! The heist, in the game of who plays it (`seventh_house::heist`; the rules are the server's,
//! `online/server/src/core/heist.rs`). What the server says is [`Play`]; from it the player is held
//! while everyone comes, sees where the money and the way out are ([`crate::heist_paint`]), and
//! takes money by holding the key that uses things.
//!
//! Meanwhile nothing else of the city is offered: shops, homes and garages have no circle.

use std::sync::{Arc, Mutex, MutexGuard};

use seventh_house::heist::{CARRIES, GRAB, GRAB_M, OUT_M, PLAY, Phase, Play, Team};
use seventh_proto::phone::Call;

use crate::atlas::{Kind, Sign};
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
/// Within this a small circle is lit.
const SMALL_M: f32 = 1.4;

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
}

impl Hand {
    const fn new() -> Hand {
        Hand { offer: false, key: b'E', since: None, held: false, took: false, dead: false }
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

/// The places as the map shows them.
fn signs(p: &Play) -> Vec<Sign> {
    let money = p.loot.iter().filter(|l| l.1 > 0).map(|l| (Kind::Machine, l.0, "Argent".to_string()));
    money.chain(p.out.map(|at| (Kind::Exit, at, "Sortie".into()))).collect()
}

fn circles(p: &Play) -> Vec<rings::Spot> {
    if p.phase != Phase::On {
        return Vec::new();
    }
    let money = p.loot.iter().filter(|l| l.1 > 0).map(|l| (l.0, SMALL_M));
    let bags = p.dropped.iter().map(|d| ([d.at[0], d.at[1], d.at[2] - BODY_M], SMALL_M));
    money.chain(bags).chain(p.out.map(|at| (at, OUT_M))).collect()
}

fn by(at: [f32; 3], to: [f32; 3], within: f32) -> bool {
    (at[0] - to[0]).hypot(at[1] - to[1]) <= within && (at[2] - to[2]).abs() <= HIGH_M
}

/// Whether someone at `at` can take money.
fn can_grab(p: &Play, at: [f32; 3]) -> bool {
    p.phase == Phase::On
        && p.team == Team::Attack
        && p.back.is_none()
        && p.bags < CARRIES
        && p.loot.iter().any(|l| l.1 > 0 && by(at, l.0, GRAB_M))
}

#[derive(Debug, Default)]
pub struct Heist {
    /// The player is held in place.
    held: Option<Entity>,
    is_on: bool,
    count: u32,
    shown: Option<Arc<Play>>,
}

impl Heist {
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    /// Each frame, wherever the player is. True on the frame a game begins.
    pub fn hold(&mut self, g: &mut impl Game, ped: Option<Entity>, dead: bool, free: bool, net: &Shared) -> bool {
        let play = on(net).map(|t| &t.0);
        let began = play.is_some() && !self.is_on;
        if self.is_on != play.is_some() {
            self.is_on = play.is_some();
            tracing::info!("online: heist: {}", play.map_or("over".into(), |p| format!("on {}, {:?}, {} mates, {} against", p.map, p.team, p.mates.len(), p.them)));
        }
        if self.shown.as_ref() != play {
            self.shown = play.cloned();
            rings::set(By::Heist, &play.map_or_else(Vec::new, |p| circles(p)));
            crate::atlas::set_heist(play.map_or_else(Vec::new, |p| signs(p)));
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

    /// Each frame in the world, while a game is on.
    pub fn step(&mut self, g: &mut impl Game, ped: Entity, dead: bool, net: &Shared, out: &mut Vec<Outgoing>) {
        let Some((play, _)) = on(net) else { return };
        let at = g.coords(ped).filter(|_| !dead && g.vehicle_of(ped).is_none());
        let mut hand = hand();
        hand.offer = at.is_some_and(|at| can_grab(play, at));
        if std::mem::take(&mut hand.took) && hand.offer {
            self.count = (self.count + 1) % ASKS;
            out.push(Outgoing::Call(Call { number: PLAY + 1 + self.count, route: GRAB.into(), body: "{}".into() }));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::ConnState;
    use crate::remotes::fake::FakeGame;
    use seventh_house::heist::Mate;

    pub(crate) fn play(team: Team) -> Play {
        Play {
            trial: false,
            phase: Phase::On,
            left: 47_000,
            team,
            mates: vec![Mate { net: 3, name: "Marcus".into() }, Mate { net: 4, name: "Zoë".into() }],
            them: 3,
            map: "Entrepôt du port".into(),
            zone: vec![[-30.0, -10.0, 0.0], [30.0, -10.0, 0.0], [30.0, 60.0, 0.0], [-30.0, 60.0, 0.0]],
            money: 60_000,
            loot: vec![([4.0, 12.0, 0.0], 15_000), ([-9.0, 30.0, 0.0], 0), ([14.0, 40.0, 0.0], 20_000)],
            dropped: vec![],
            carried: 15_000,
            gone: 10_000,
            out: None,
            bags: 0,
            mine: 0,
            back: None,
            away: None,
            result: None,
        }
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
        let net = told(play(Team::Attack));
        *hand() = Hand::default();
        assert!(h.hold(&mut g, Some(me), false, true, &net) && !h.hold(&mut g, Some(me), false, true, &net));
        h.step(&mut g, me, false, &net, &mut out);
        assert!(hand().offer && out.is_empty());
        let mut taken = vec![];
        for t in 0..240u64 {
            assert!(hand().act(true, b'E', true, 1_000 + t * 10));
            h.step(&mut g, me, false, &net, &mut taken);
        }
        assert_eq!(taken.len(), 2, "{taken:?}");
        assert!(matches!(&taken[0], Outgoing::Call(c) if c.route == GRAB && c.number > PLAY));
        // Let go of, it begins again.
        hand().act(false, b'E', true, 4_000);
        assert_eq!(hand().part(4_500), 0.0);
        for p in [play(Team::Defence), Play { bags: CARRIES, ..play(Team::Attack) }, Play { phase: Phase::Ready, ..play(Team::Attack) }] {
            h.step(&mut g, me, false, &told(p), &mut out);
            assert!(!hand().offer && !hand().act(true, b'E', true, 5_000));
        }
        // By what is empty there is nothing.
        g.coords.insert(me, [-9.0, 30.0, 1.0]);
        h.step(&mut g, me, false, &net, &mut out);
        assert!(!hand().offer && out.is_empty());
        rings::set(By::Heist, &[]);
    }

    #[test]
    fn one_is_held_before_it_begins_and_until_the_server_brings_them_back() {
        let (mut g, mut h) = (FakeGame::in_world(), Heist::default());
        let me = g.player.unwrap();
        let ready = told(Play { phase: Phase::Ready, ..play(Team::Defence) });
        h.hold(&mut g, Some(me), false, true, &ready);
        assert!(g.frozen.contains(&me) && rings::of(By::Heist).is_empty());
        let net = told(Play { out: Some([20.0, 60.0, 0.0]), ..play(Team::Defence) });
        h.hold(&mut g, Some(me), false, true, &net);
        assert!(!g.frozen.contains(&me));
        assert_eq!(rings::of(By::Heist).len(), 3, "two places with money and the way out");
        let dead = told(Play { back: Some(9_000), ..play(Team::Defence) });
        h.hold(&mut g, Some(me), true, true, &dead);
        assert!(!g.frozen.contains(&me), "a dead body falls");
        h.hold(&mut g, Some(me), false, true, &dead);
        assert!(g.frozen.contains(&me));
        // The game over, or the server gone, nobody stays held.
        let lost = Shared { state: ConnState::Connecting, ..dead };
        h.hold(&mut g, Some(me), false, true, &lost);
        assert!(!g.frozen.contains(&me) && !h.is_on() && rings::of(By::Heist).is_empty());
    }

    #[test]
    fn only_the_other_side_may_be_hurt_and_only_while_it_goes_on() {
        let p = play(Team::Attack);
        assert!(is_mate(&p, 3) && !is_mate(&p, 9));
        assert!(is_mate(&Play { phase: Phase::Ready, ..p }, 9));
    }
}
