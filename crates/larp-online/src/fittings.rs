//! What is fitted on a weapon: a sight, a magazine, a grip, a paint. The gun shop of the game puts it
//! on ([`crate::gunshop`]), and it goes with the body the weapon was on. So what the weapon in hand is
//! made of is read, kept by the server ([`seventh_house::arms`]), put back on the same weapon on a
//! new body, and told to the others, whose games put it on the one their copy holds.
//!
//! A weapon is read only in hand, where it is a thing of the world: it is put together when it is
//! drawn. One that is drawn bare, or with less than it had, is made as it was; one that has
//! something new was changed, and that is kept. In the game's gun shop parts are tried on: nothing
//! counts there but what was just paid for, and the first look at each weapon after it is believed.
//!
//! The parts are read, put on and taken off by three commands the game's own scripts use together.

use std::collections::{BTreeMap, BTreeSet};

use seventh_house::arms::{self, Arms, Fit, Made};
use seventh_proto::phone::{Call, Says};
use seventh_proto::{MOST_PARTS, NODE_PARTS, things};

use crate::gunshop::Counter;
use crate::natives::{Entity, Game};
use crate::net::{Outgoing, Shared};

const LOOK_EVERY_MS: u64 = 400;
/// The game puts a weapon together a moment after it is in hand.
const WHOLE_MS: u64 = 700;
/// A change must stay this long.
const STAYS_MS: u64 = 2_500;
const TRIES: u8 = 3;
const ANSWER_MS: u64 = 10_000;
const ANSWERS_KEPT: usize = 8;
/// A server from before this is not asked again for so long.
const OLD_MS: u64 = 60_000;

/// The server's answers to what is asked here.
pub(crate) fn hear(shared: &mut Shared, says: &Says) -> bool {
    if !(arms::SAYS..=arms::SAYS + arms::ASKS).contains(&says.number) {
        return false;
    }
    shared.arms_said.push_back(says.clone());
    while shared.arms_said.len() > ANSWERS_KEPT {
        shared.arms_said.pop_front();
    }
    true
}

/// What `a` has and `b` has not.
fn less(a: &[u32], b: &[u32]) -> Vec<u32> {
    a.iter().filter(|p| !b.contains(p)).copied().collect()
}

fn same(a: &[u32], b: &[u32]) -> bool {
    less(a, b).is_empty() && less(b, a).is_empty()
}

fn words(parts: &[u32]) -> String {
    parts.iter().map(|p| format!("{p:08x}")).collect::<Vec<_>>().join(" ")
}

/// Takes off what it has more than `wants`, then puts on what it lacks: two parts of one place are
/// never on it together.
fn fit(g: &mut impl Game, thing: Entity, is: &[u32], wants: &[u32]) {
    let (off, on) = (less(is, wants), less(wants, is));
    if !off.is_empty() {
        g.take_parts(thing, &off);
    }
    if !on.is_empty() {
        g.add_parts(thing, &on);
    }
}

/// The weapon in hand, since it is there.
#[derive(Debug)]
struct Held {
    weapon: u32,
    thing: Entity,
    /// When it is looked at next, and how often it was asked to be as it was.
    next: u64,
    tries: u8,
    /// What it is made of, once that is what it should be; `None` before.
    is: Option<Vec<u32>>,
    /// Something else, since when.
    other: Option<(Vec<u32>, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Asked {
    All,
    Of(u32),
}

#[derive(Debug, Default)]
pub(crate) struct Fittings {
    id: i64,
    session: u32,
    next: u64,
    /// By the server's word, then by what is seen; `None` until it answered.
    known: Option<Arms>,
    /// Not looked at since the player was in the game's gun shop, where they may have been changed.
    changed: BTreeSet<u32>,
    /// What it does not know yet.
    to_tell: BTreeSet<u32>,
    asked: Option<(u32, Asked, u64)>,
    ask_at: u64,
    count: u32,
    held: Option<Held>,
    told: Option<(u32, Vec<u32>)>,
}

impl Fittings {
    /// Not in the character's body, or what it has is not theirs.
    pub(crate) fn off(&mut self) {
        self.held = None;
    }

    /// Once a frame in the character's body.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, id: i64, ped: Entity, counter: Counter, net: &Shared, out: &mut Vec<Outgoing>) {
        if self.id != id {
            *self = Fittings { id, count: self.count, ..Fittings::default() };
        }
        if self.session != net.session {
            (self.session, self.told, self.asked, self.ask_at) = (net.session, None, None, 0);
        }
        if now < self.next {
            return;
        }
        self.next = now + LOOK_EVERY_MS;
        self.talk(now, net, out);
        if let (Some(known), true) = (&self.known, counter != Counter::Away) {
            self.changed.extend(known.keys());
        }
        if g.is_dead(ped) {
            self.held = None;
            return;
        }
        let holds = g.held_weapon(ped).filter(|w| things::weapon(*w).is_some()).and_then(|w| Some((w, g.weapon_thing(ped)?)));
        let Some((weapon, thing)) = holds else {
            self.held = None;
            return;
        };
        if self.held.as_ref().is_none_or(|h| (h.weapon, h.thing) != (weapon, thing)) {
            self.held = Some(Held { weapon, thing, next: now + WHOLE_MS, tries: 0, is: None, other: None });
        }
        if let (Some(known), Some(held)) = (&mut self.known, &mut self.held)
            && counter != Counter::Trying
        {
            let changed = counter == Counter::Paid || self.changed.contains(&weapon);
            if held.look(g, now, known, changed) {
                self.to_tell.insert(weapon);
            }
            if counter == Counter::Away && held.is.is_some() && held.other.is_none() {
                self.changed.remove(&weapon);
            }
        }
        if let Some(is) = self.held.as_ref().and_then(|h| h.is.as_ref())
            && self.told.as_ref().is_none_or(|t| t.0 != weapon || t.1 != *is)
        {
            out.push(Outgoing::Node { node: NODE_PARTS, data: seventh_proto::parts(weapon, is) });
            self.told = Some((weapon, is.clone()));
        }
    }

    /// One question at a time: all there is first, then each change.
    fn talk(&mut self, now: u64, net: &Shared, out: &mut Vec<Outgoing>) {
        if let Some((number, what, until)) = self.asked {
            match net.arms_said.iter().rev().find(|s| s.number == number) {
                None if now < until => return,
                Some(s) if s.ok => {
                    if what == Asked::All {
                        let all: Arms = serde_json::from_str(&s.body).unwrap_or_default();
                        if !all.is_empty() {
                            tracing::info!("online: fittings: the server has those of {} weapon(s)", all.len());
                        }
                        self.known = Some(all);
                    }
                }
                said => {
                    tracing::warn!("online: fittings: the server does not answer ({}): asked again later", said.map_or("nothing", |s| &s.body));
                    self.ask_at = now + OLD_MS;
                    if let Asked::Of(w) = what {
                        self.to_tell.insert(w);
                    }
                }
            }
            self.asked = None;
        }
        if now < self.ask_at {
            return;
        }
        let (what, route, body) = match &self.known {
            None => (Asked::All, arms::SEE, "{}".to_string()),
            Some(known) => {
                let Some(weapon) = self.to_tell.pop_first() else { return };
                let Some(made) = known.get(&weapon).cloned() else { return };
                (Asked::Of(weapon), arms::FIT, serde_json::to_string(&Fit { weapon, made }).unwrap_or_default())
            }
        };
        self.count = self.count % arms::ASKS + 1;
        let number = arms::SAYS + self.count;
        self.asked = Some((number, what, now + ANSWER_MS));
        out.push(Outgoing::Call(Call { number, route: route.into(), body }));
    }
}

impl Held {
    /// Whether what is known of this weapon changed; `changed`: it may have been, out of sight.
    fn look(&mut self, g: &mut impl Game, now: u64, known: &mut Arms, changed: bool) -> bool {
        if now < self.next {
            return false;
        }
        let Some(is) = g.weapon_parts(self.thing).filter(|p| !p.is_empty() && p.len() <= MOST_PARTS) else { return false };
        let name = things::weapon(self.weapon).unwrap_or("?");
        let Some(made) = known.get_mut(&self.weapon) else {
            tracing::info!("online: fittings: {name} is made of {} part(s): {}", is.len(), words(&is));
            known.insert(self.weapon, Made { parts: is.clone(), plain: is.clone() });
            self.is = Some(is);
            return true;
        };
        if same(&is, &made.parts) {
            if self.tries > 0 && self.is.is_none() {
                tracing::info!("online: fittings: {name} is as it was");
            }
            (self.is, self.other) = (Some(is), None);
            return false;
        }
        // As the game gives one, or some of what it had.
        let bare = if changed { same(&is, &made.plain) } else { is.iter().all(|p| made.parts.contains(p) || made.plain.contains(p)) };
        if self.is.is_none() && bare && self.tries < TRIES {
            self.tries += 1;
            self.next = now + WHOLE_MS;
            fit(g, self.thing, &is, &made.parts);
            return false;
        }
        if self.is.is_none() && bare {
            // It does not take them: nothing was changed by anyone, and what is known stays.
            if self.tries == TRIES {
                self.tries += 1;
                tracing::warn!("online: fittings: {name} does not take what was on it: {}", words(&less(&made.parts, &is)));
            }
            return false;
        }
        match &self.other {
            Some((o, since)) if same(o, &is) => {
                if now.saturating_sub(*since) < STAYS_MS {
                    return false;
                }
            }
            _ => {
                self.other = Some((is, now));
                return false;
            }
        }
        tracing::info!("online: fittings: {name}: on it now {}; off it {}", words(&less(&is, &made.parts)), words(&less(&made.parts, &is)));
        made.parts = is.clone();
        (self.is, self.other) = (Some(is), None);
        true
    }
}

/// What a copy of someone holds, made as theirs is.
#[derive(Debug, Default)]
pub(crate) struct Copies {
    hands: BTreeMap<u16, Copied>,
}

#[derive(Debug)]
struct Copied {
    thing: Entity,
    wants: Vec<u32>,
    next: u64,
    tries: u8,
}

impl Copies {
    pub(crate) fn keep(&mut self, there: impl Fn(u16) -> bool) {
        self.hands.retain(|id, _| there(*id));
    }

    /// Their copy holds `weapon`.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, id: u16, ped: Entity, weapon: u32, net: &Shared) {
        let Some((_, wants)) = net.parts.get(&id).filter(|p| p.0 == weapon && !p.1.is_empty()) else { return };
        let Some(thing) = g.weapon_thing(ped) else { return };
        if self.hands.get(&id).is_none_or(|c| c.thing != thing || c.wants != *wants) {
            self.hands.insert(id, Copied { thing, wants: wants.clone(), next: now + WHOLE_MS, tries: 0 });
        }
        let Some(c) = self.hands.get_mut(&id).filter(|c| c.tries < TRIES && now >= c.next) else { return };
        let Some(is) = g.weapon_parts(thing) else { return };
        if same(&is, wants) {
            c.tries = TRIES;
            return;
        }
        (c.tries, c.next) = (c.tries + 1, now + WHOLE_MS);
        fit(g, thing, &is, wants);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const PISTOL: u32 = 0x362C_337E;
    const PLAIN: [u32; 3] = [1, 2, 3];
    const SIGHT: u32 = 9;

    struct Run {
        g: FakeGame,
        f: Fittings,
        net: Shared,
        now: u64,
        things: u64,
        /// What the server has, and the routes asked; `None`: one from before this.
        has: Option<Arms>,
        routes: Vec<String>,
        nodes: Vec<(u32, Vec<u32>)>,
        counter: Counter,
    }

    impl Run {
        fn new() -> Run {
            let mut g = FakeGame::in_world();
            g.parts_go_on = true;
            Run { g, f: Fittings::default(), net: Shared::new("me"), now: 1_000, things: 50, has: Some(Arms::new()), routes: vec![], nodes: vec![], counter: Counter::Away }
        }

        /// Drawn, as the game puts it together.
        fn draw(&mut self, parts: &[u32]) {
            self.things += 1;
            let (me, thing) = (self.g.player.unwrap(), [self.things, 0]);
            self.g.in_hand = Some(PISTOL);
            self.g.things.insert(me, thing);
            self.g.made.insert(thing, parts.to_vec());
        }

        fn made(&mut self) -> &mut Vec<u32> {
            let thing = self.g.things[&self.g.player.unwrap()];
            self.g.made.get_mut(&thing).unwrap()
        }

        fn pass(&mut self, ms: u64) {
            for _ in 0..ms / 100 {
                self.now += 100;
                let (me, mut out) = (self.g.player.unwrap(), vec![]);
                self.f.step(&mut self.g, self.now, 4, me, self.counter, &self.net, &mut out);
                for o in out {
                    match o {
                        Outgoing::Node { node: NODE_PARTS, data } => self.nodes.push(seventh_proto::read_parts(&data).unwrap()),
                        Outgoing::Call(c) => {
                            let body = match (&mut self.has, c.route.as_str()) {
                                (Some(has), arms::SEE) => Ok(serde_json::to_string(has).unwrap()),
                                (Some(has), arms::FIT) => {
                                    let fit: Fit = serde_json::from_str(&c.body).unwrap();
                                    has.insert(fit.weapon, fit.made);
                                    Ok("null".into())
                                }
                                _ => Err("unknown route".to_string()),
                            };
                            self.routes.push(c.route);
                            assert!(hear(&mut self.net, &Says { number: c.number, ok: body.is_ok(), body: body.unwrap_or_else(|e| e) }));
                        }
                        o => panic!("{o:?}"),
                    }
                }
            }
        }
    }

    #[test]
    fn what_is_fitted_at_the_shop_is_kept_and_put_back_on_a_bare_one() {
        let mut r = Run::new();
        r.draw(&PLAIN);
        r.pass(3_000);
        assert_eq!(r.has.as_ref().unwrap()[&PISTOL], Made { parts: PLAIN.into(), plain: PLAIN.into() });
        // A sight takes the place of the first part.
        *r.made() = vec![2, 3, SIGHT];
        r.pass(1_000);
        assert_eq!(r.has.as_ref().unwrap()[&PISTOL].parts, PLAIN, "it has to stay");
        r.pass(4_000);
        assert_eq!(r.has.as_ref().unwrap()[&PISTOL], Made { parts: vec![2, 3, SIGHT], plain: PLAIN.into() });
        // Drawn again, bare: as it was, and nothing more is said.
        r.draw(&PLAIN);
        r.pass(6_000);
        assert!(same(r.made(), &[2, 3, SIGHT]), "{:?}", r.made());
        // Another arrival.
        (r.f, r.net.arms_said) = Default::default();
        r.draw(&PLAIN);
        r.pass(6_000);
        assert!(same(r.made(), &[2, 3, SIGHT]));
        assert_eq!(r.routes, [arms::SEE, arms::FIT, arms::FIT, arms::SEE]);
        assert_eq!(r.nodes, [(PISTOL, PLAIN.into()), (PISTOL, vec![2, 3, SIGHT]), (PISTOL, vec![2, 3, SIGHT])]);
    }

    #[test]
    fn one_drawn_with_something_new_was_changed_out_of_sight() {
        let mut r = Run::new();
        r.draw(&PLAIN);
        r.pass(3_000);
        r.draw(&[2, 3, SIGHT]);
        r.pass(5_000);
        assert_eq!(r.has.as_ref().unwrap()[&PISTOL].parts, [2, 3, SIGHT]);
        // A part taken off in hand stays off.
        r.made().pop();
        r.pass(5_000);
        assert_eq!(r.has.as_ref().unwrap()[&PISTOL].parts, [2, 3]);
    }

    #[test]
    fn a_part_tried_on_at_the_counter_is_not_theirs_until_it_is_paid() {
        let mut r = Run::new();
        r.has = Some([(PISTOL, Made { parts: vec![1, 2, 3, 4], plain: PLAIN.into() })].into());
        let has = |r: &Run| r.has.as_ref().unwrap()[&PISTOL].parts.clone();
        r.draw(&[1, 2, 3, 4]);
        r.pass(3_000);
        r.counter = Counter::Trying;
        *r.made() = vec![1, 2, 3, 4, SIGHT];
        r.pass(20_000);
        assert_eq!(has(&r), [1, 2, 3, 4]);
        r.counter = Counter::Paid;
        r.pass(5_000);
        assert_eq!(has(&r), [1, 2, 3, 4, SIGHT]);
        // The fourth taken off there, on a weapon made anew: not put back behind the shop's back.
        r.counter = Counter::Trying;
        r.draw(&[1, 2, 3, SIGHT]);
        r.pass(10_000);
        assert_eq!((has(&r).len(), r.made().len()), (5, 4));
        r.counter = Counter::Away;
        r.pass(6_000);
        assert_eq!(has(&r), [1, 2, 3, SIGHT]);
        // Later on, one that is drawn with less is made whole again.
        r.draw(&[1, 2, 3]);
        r.pass(6_000);
        assert!(same(r.made(), &[1, 2, 3, SIGHT]));
    }

    #[test]
    fn what_does_not_go_on_is_still_theirs() {
        let mut r = Run::new();
        r.has = Some([(PISTOL, Made { parts: vec![2, 3, SIGHT], plain: PLAIN.into() })].into());
        r.g.parts_go_on = false;
        r.draw(&PLAIN);
        r.pass(20_000);
        assert_eq!((r.has.as_ref().unwrap()[&PISTOL].parts.as_slice(), r.nodes.len()), (&[2, 3, SIGHT][..], 0));
    }

    #[test]
    fn a_server_from_before_is_hardly_asked_and_nothing_is_touched() {
        let mut r = Run::new();
        r.has = None;
        r.draw(&PLAIN);
        r.pass(50_000);
        assert_eq!((r.routes.len(), r.made().as_slice()), (1, &PLAIN[..]));
    }

    #[test]
    fn the_weapon_of_a_copy_is_made_as_its_players() {
        let mut r = Run::new();
        let (copy, thing) = ([8, 0], [9, 0]);
        r.g.things.insert(copy, thing);
        r.g.made.insert(thing, PLAIN.into());
        r.net.parts.insert(3, (PISTOL, vec![2, 3, SIGHT]));
        let mut c = Copies::default();
        (0..40).for_each(|i| c.step(&mut r.g, i * 200, 3, copy, 0x1234, &r.net));
        assert_eq!(r.g.made[&thing], PLAIN, "said of another weapon");
        (0..40).for_each(|i| c.step(&mut r.g, i * 200, 3, copy, PISTOL, &r.net));
        assert!(same(&r.g.made[&thing], &[2, 3, SIGHT]));
        // One whose parts do not go on is not tried for ever.
        r.g.parts_go_on = false;
        r.net.parts.insert(3, (PISTOL, vec![2, 3, 77]));
        (0..40).for_each(|i| c.step(&mut r.g, 9_000 + i * 200, 3, copy, PISTOL, &r.net));
        assert_eq!(c.hands[&3].tries, TRIES);
        c.keep(|_| false);
        assert!(c.hands.is_empty());
    }
}
