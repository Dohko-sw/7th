//! A raid on a group's base, in the games of those it is about (`seventh_house::raid`; the rules
//! are the server's, `online/server/src/core/raid.rs`). Here: the key held before another group's
//! base begins one, the one held by its owners wherever they are takes them back, and the map shows
//! where it is. What one sees of it is [`crate::raid_paint`]'s; the guards fight as
//! [`crate::homes`] has them, and its doors are told open to who raids it.

use std::sync::{Arc, Mutex, MutexGuard};

use seventh_house::raid::{ASKS, CREW, Crew, DEFEND, HOLD_MS, NO, PLAY, Phase, Play, START, Start, TABLET};
use seventh_house::talk::VOID;
use seventh_proto::phone::{Call, Says};

use crate::atlas::{Kind, Sign, Whose};
use crate::natives::{Entity, Game};
use crate::net::{Outgoing, Shared};

/// What the server said last, and when it came.
#[derive(Clone, Debug)]
pub struct Told {
    pub play: Arc<Play>,
    pub at: u64,
}

/// Where the player is is looked at this often.
const LOOK_EVERY_MS: u64 = 250;
/// Nobody asks twice within this.
const AGAIN_MS: u64 = 1_500;

/// What the server says by itself, or answers, about raids and the group; false: something else.
pub(crate) fn hear(raid: &mut Option<Told>, crew: &mut Option<Crew>, says: &Says, now: u64) -> bool {
    match says.number {
        PLAY => *raid = serde_json::from_str::<Option<Play>>(&says.body).ok().flatten().map(|p| Told { play: Arc::new(p), at: now }),
        CREW => *crew = serde_json::from_str(&says.body).ok().or(*crew),
        n if (ASKS..TABLET).contains(&n) => {
            if !says.ok {
                let why = says.body.strip_prefix(NO).unwrap_or("le serveur n'a pas pu le faire.");
                let mut chars = why.chars();
                let first = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                crate::shops::tell_player(&format!("{first}{}", chars.as_str()));
            }
        }
        _ => return false,
    }
    true
}

/// The raid the player is in, or on their base, if any.
pub(crate) fn on(net: &Shared) -> Option<&Told> {
    net.raid.as_ref().filter(|_| net.state.is_welcomed() && net.playing.is_some())
}

/// The base the player raids, whose doors are open to them.
pub(crate) fn raids(net: &Shared) -> Option<i64> {
    on(net).filter(|t| t.play.raids && t.play.phase != Phase::Over && t.play.lives.is_some()).map(|t| t.play.home)
}

/// A key held for something, once for one press.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Hold {
    held: bool,
    since: Option<u64>,
    took: bool,
}

impl Hold {
    /// One look at it; whether it was held long enough just now.
    fn look(&mut self, held: bool, may: bool, now: u64) -> bool {
        let pressed = !std::mem::replace(&mut self.held, held) && held;
        if !held || !may {
            self.since = None;
        } else if pressed {
            self.since = Some(now);
        }
        let done = self.since.is_some_and(|at| now.saturating_sub(at) >= HOLD_MS);
        if done {
            (self.since, self.took) = (None, true);
        }
        done
    }

    fn part(&self, now: u64) -> f32 {
        self.since.map_or(0.0, |at| (now.saturating_sub(at) as f32 / HOLD_MS as f32).min(1.0))
    }
}

/// What the tick, the keys and the picture share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hand {
    /// A raid can be begun here; and one can be taken to the base.
    pub(crate) starts: bool,
    pub(crate) defends: bool,
    pub(crate) key: u8,
    start: Hold,
    defend: Hold,
    /// The press that is on did what it was held for: letting go does nothing more.
    spent: bool,
}

impl Hand {
    const fn new() -> Hand {
        let hold = Hold { held: true, since: None, took: false };
        Hand { starts: false, defends: false, key: b'E', start: hold, defend: hold, spent: false }
    }

    /// One look at the key that uses things: whether it is ours now, and whether the others see it
    /// pressed. What it does when it is not held, the card of a home for one, comes as it is let go.
    pub(crate) fn act(&mut self, held: bool, key: u8, may: bool, now: u64) -> (bool, bool) {
        self.key = key;
        let was = self.start.held && self.start.since.is_some();
        if !self.starts || !may {
            self.start.look(held, false, now);
            self.spent &= held;
            return (false, held && !self.spent);
        }
        self.spent |= self.start.look(held, true, now);
        let tapped = was && !held && !self.spent;
        self.spent &= held;
        (true, tapped)
    }

    /// The key of the owners.
    pub(crate) fn defend(&mut self, held: bool, may: bool, now: u64) {
        let may = may && self.defends;
        self.defend.look(held, may, now);
    }

    pub(crate) fn parts(&self, now: u64) -> [f32; 2] {
        [self.start.part(now), self.defend.part(now)]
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

#[derive(Debug, Default)]
pub struct Raid {
    count: u32,
    asked_at: u64,
    look_at: u64,
    /// Another group's base the player stands at.
    here: Option<i64>,
    /// The raid the map shows.
    shown: bool,
}

/// What blinks on the map: the base, and those who raid it, where the radar sees them outside.
fn signs(p: &Play) -> Vec<Sign> {
    if p.phase != Phase::On {
        return Vec::new();
    }
    let what = if p.raids { "Raid" } else { "Base attaquée" };
    let mut all = vec![(Kind::Home(Whose::Other), [p.door[0], p.door[1], p.door[2]], format!("{what} · {}", p.name))];
    all.extend(p.seen.iter().filter(|at| at[0] < VOID[0] * 0.5).map(|&at| (Kind::Exit, at, "Pilleur".to_string())));
    all
}

impl Raid {
    /// One frame. `to_raid`: the base of another group at this place, if it is one. `busy`: in a
    /// game or a race.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, dead: bool, busy: bool, net: &Shared, to_raid: impl Fn([f32; 3]) -> Option<i64>, out: &mut Vec<Outgoing>) {
        let told = on(net);
        if now >= self.look_at {
            self.look_at = now + LOOK_EVERY_MS;
            let grouped = net.party.as_ref().is_some_and(|p| p.group.is_some());
            let may = grouped && !busy && !dead && told.is_none() && g.vehicle_of(ped).is_none();
            self.here = if may { g.coords(ped).and_then(to_raid) } else { None };
            if told.is_some() || self.shown {
                crate::atlas::set_raid(told.map_or_else(Vec::new, |t| signs(&t.play)));
                self.shown = told.is_some();
            }
        }
        let calm = now >= self.asked_at + AGAIN_MS || self.asked_at == 0;
        let mut h = hand();
        h.starts = self.here.is_some() && calm;
        h.defends = told.is_some_and(|t| t.play.defend) && !busy && !dead && calm;
        let (start, defend) = (std::mem::take(&mut h.start.took), std::mem::take(&mut h.defend.took));
        drop(h);
        if let (true, Some(home)) = (start, self.here) {
            self.ask(START, serde_json::to_string(&Start { home }).unwrap_or_default(), now, out);
        }
        if defend && told.is_some_and(|t| t.play.defend) {
            self.ask(DEFEND, "null".into(), now, out);
        }
    }

    fn ask(&mut self, route: &str, body: String, now: u64, out: &mut Vec<Outgoing>) {
        self.asked_at = now;
        self.count = (self.count + 1) % (TABLET - ASKS);
        out.push(Outgoing::Call(Call { number: ASKS + self.count, route: route.into(), body }));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::ConnState;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::group::{Group, Party};

    pub(crate) fn play(raids: bool) -> Play {
        Play {
            home: 3,
            name: "Le Hangar".into(),
            door: [0.0, 340.0, 5.0, 0.0],
            raids,
            by: "Les Requins".into(),
            of: "Nord".into(),
            phase: Phase::On,
            left: 760_000,
            done: 0,
            need: 90_000,
            holds: false,
            points: vec![[0.0, 352.0, 5.0]],
            raiders: 2,
            owners: 1,
            lives: raids.then_some(2),
            back: None,
            defend: !raids,
            seen: vec![],
            took: vec![],
            mine: vec![],
            won: None,
            why: String::new(),
        }
    }

    fn net() -> Shared {
        let mut net = Shared::new("me");
        net.state = ConnState::Welcomed { id: 7 };
        net.playing = Some(seventh_proto::roster::Entry { id: 4, name: "Ana".into(), look: Default::default(), money: 0, xp: 0, manner: Default::default() });
        net.party = Some(Party { group: Some(Group { id: 1, name: "Nord".into(), chief: 4, members: vec![], invited: vec![] }), ..Party::default() });
        net
    }

    fn routes(out: &[Outgoing]) -> Vec<String> {
        out.iter().filter_map(|o| if let Outgoing::Call(c) = o { Some(c.route.clone()) } else { None }).collect()
    }

    #[test]
    fn the_key_held_before_a_base_begins_a_raid_and_pressed_opens_its_card() {
        let (mut g, mut r, mut net, mut out) = (FakeGame::in_world(), Raid::default(), net(), vec![]);
        let ped = g.player.unwrap();
        r.step(&mut g, 1_000, ped, false, false, &net, |_| Some(3), &mut out);
        let look = |held, now| hand().act(held, b'E', true, now);
        assert_eq!(look(false, 1_000), (true, false));
        assert_eq!([look(true, 1_010), look(true, 1_200), look(false, 1_300), look(false, 1_310)], [(true, false), (true, false), (true, true), (true, false)]);
        look(true, 2_000);
        assert_eq!(look(true, 2_000 + HOLD_MS), (true, false));
        assert_eq!(look(false, 3_300), (true, false), "it did what it was held for");
        r.step(&mut g, 3_300, ped, false, false, &net, |_| Some(3), &mut out);
        r.step(&mut g, 3_350, ped, false, false, &net, |_| Some(3), &mut out);
        assert_eq!(routes(&out), [START]);
        // Of no group, in a race, or in a raid already: the key is everyone's.
        r.step(&mut g, 9_000, ped, false, true, &net, |_| Some(3), &mut out);
        assert_eq!([look(true, 9_010), look(false, 9_020)], [(false, true), (false, false)]);
        net.raid = Some(Told { play: Arc::new(play(true)), at: 9_000 });
        r.step(&mut g, 10_000, ped, false, false, &net, |_| Some(3), &mut out);
        assert!(!hand().starts);
        assert_eq!(raids(&net), Some(3));
        (net.raid, net.party) = (None, None);
        r.step(&mut g, 11_000, ped, false, false, &net, |_| Some(3), &mut out);
        assert!(!hand().starts && out.len() == 1);
    }

    #[test]
    fn an_owner_far_away_is_taken_back_once_asked() {
        let (mut g, mut r, mut net, mut out) = (FakeGame::in_world(), Raid::default(), net(), vec![]);
        let ped = g.player.unwrap();
        net.raid = Some(Told { play: Arc::new(play(false)), at: 0 });
        r.step(&mut g, 1_000, ped, false, false, &net, |_| None, &mut out);
        hand().defend(false, true, 1_000);
        hand().defend(true, true, 1_100);
        hand().defend(true, true, 1_100 + HOLD_MS);
        r.step(&mut g, 2_400, ped, false, false, &net, |_| None, &mut out);
        assert_eq!(routes(&out), [DEFEND]);
        assert!(raids(&net).is_none());
        let seen = Play { seen: vec![[10.0, 20.0, 5.0], [VOID[0], 0.0, 300.0]], ..play(false) };
        assert_eq!(signs(&seen).len(), 2, "the base, and the one of them who is outside");
        assert!(signs(&Play { phase: Phase::Leaves, ..seen }).is_empty());
    }

    #[test]
    fn what_the_server_says_of_it_is_kept_and_a_refusal_is_told() {
        let (mut raid, mut crew) = (None, None);
        let mut say = |number, ok, body: &str| hear(&mut raid, &mut crew, &Says { number, ok, body: body.into() }, 5);
        assert!(say(PLAY, true, &serde_json::to_string(&play(true)).unwrap()));
        assert!(say(CREW, true, r#"{"most":8,"base":3}"#));
        assert!(say(ASKS + 1, false, "est: un raid est déjà en cours ici.") && !say(TABLET + 1, true, "{}") && !say(7, true, "{}"));
        assert_eq!((raid.as_ref().unwrap().at, crew), (5, Some(Crew { most: 8, base: 3 })));
        hear(&mut raid, &mut crew, &Says { number: PLAY, ok: true, body: "null".into() }, 6);
        assert!(raid.is_none());
        let mut chat = Default::default();
        crate::shops::told(&mut chat);
        assert!(chat.iter().any(|l| l.text == "Un raid est déjà en cours ici."));
    }
}
