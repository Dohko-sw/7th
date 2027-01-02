//! The storage of a home: where it is opened, and the screen with what is on the player on one
//! side and what is stored on the other. In a group's base it is the group's chest. It opens from
//! inside, and from the points an administrator placed for it in the world.
//!
//! The server has the content and does the exchanges; from the asking to the body it is
//! [`crate::chest`]'s. What the screen shows is made here again from the server's pages and from
//! what it says of each change, as things are and never by how much.

use std::collections::BTreeMap;

use seventh_house::page::{Good, Photo, StashView};
use seventh_house::sack::Where;
use seventh_house::talk::{Laid, Moved, StashGet, StashNow, StashPage};
use seventh_proto::goods::Good as Shown;
use seventh_proto::names;
use seventh_proto::things::Things;

use super::*;
use crate::chest::{self, Lane};

/// Furniture that opens the storage as a point does.
pub(super) const CHESTS: [&str; 2] = ["prop_am_tool_topchest_01a", "prop_am_locker_02b"];
/// From its middle.
const AT_CHEST_M: f32 = 1.6;
/// No faster than this while a long list comes.
const SAY_EVERY_MS: u64 = 250;
/// The place in the inventory where the game has rounds.
const ROUNDS_SLOT: u32 = 0xB011_7842;

#[derive(Default)]
pub(super) struct Stash {
    home: i64,
    name: String,
    /// Opened in the world, not from inside.
    outside: bool,
    take: bool,
    items: BTreeMap<u32, i64>,
    weapons: BTreeMap<i64, (u32, Option<u16>)>,
    /// All of it came.
    whole: bool,
    /// Which asking for the list the pages are of: another one began since, they are dropped.
    round: u32,
    /// What the character owns, as [`crate::things::Keeper`] has it.
    me: Things,
    /// Something is not shown yet, or not since this moment.
    stale: bool,
    said_at: u64,
}

impl Stash {
    fn apply(&mut self, now: StashNow) {
        for (item, n) in now.items {
            if n > 0 {
                self.items.insert(item, n);
            } else {
                self.items.remove(&item);
            }
        }
        self.weapons.extend(now.weapons.into_iter().map(|(id, w, rounds)| (id, (w, rounds))));
        for id in now.gone {
            self.weapons.remove(&id);
        }
        self.stale = true;
    }

    fn view(&self, name: String) -> StashView {
        let gun = |id: i64, hash: u32, n: i64, rounds: Option<u16>| {
            let w = names::weapon(hash);
            Good { id, hash, weapon: true, kind: w.kind.into(), name: w.name.into(), n, rounds, photo: crate::shops::arms().any(|a| a == hash).then(|| Photo(Shown::Weapon(hash).key())) }
        };
        let item = |hash: u32, slot: u32, n: i64| {
            let known = names::item(hash).map(|i| (i.kind, i.name));
            let (kind, name) = known.unwrap_or(if slot == ROUNDS_SLOT { ("ammo", "Munitions") } else { ("thing", "Objet inconnu") });
            Good { id: 0, hash, weapon: false, kind: kind.into(), name: name.into(), n, rounds: None, photo: Shown::like(kind, name).map(|g| Photo(g.key())) }
        };
        // The same weapons with the same rounds are one tile; the first of them is the one taken.
        let mut alike: BTreeMap<(u32, Option<u16>), (i64, i64)> = BTreeMap::new();
        for (&id, &same) in &self.weapons {
            alike.entry(same).or_insert((id, 0)).1 += 1;
        }
        let mut there: Vec<Good> = alike.into_iter().map(|((hash, rounds), (id, n))| gun(id, hash, n, rounds)).collect();
        there.extend(self.items.iter().map(|(&hash, &n)| item(hash, 0, n)));
        let mut me: Vec<Good> = self.me.weapons.iter().map(|(&hash, &rounds)| gun(0, hash, 1, rounds)).collect();
        me.extend(self.me.stacks.iter().map(|(&hash, s)| item(hash, s.slot, s.n as i64)));
        StashView { name, take: self.take, whole: self.whole, me, there }
    }
}

/// Whether one stands at such a piece of furniture: on its storey, and close.
pub(super) fn at_chest(plan: &Plan, floor: [f32; 3], pos: [f32; 3]) -> bool {
    static KEYS: std::sync::OnceLock<[u64; 2]> = std::sync::OnceLock::new();
    let keys = KEYS.get_or_init(|| CHESTS.map(seventh_house::catalogue::key));
    let near = |i: &seventh_house::plan::Item, up: i32| {
        let to = |a: usize, more: i32| pos[a] - floor_of(floor, plan)[a] - (i.at[a] + more) as f32 / 100.0;
        keys.contains(&i.model) && to(0, 0).hypot(to(1, 0)) < AT_CHEST_M && (-0.5..2.0).contains(&to(2, up))
    };
    let storeys = std::iter::once(&plan.items).chain(plan.above.iter().map(|s| &s.items));
    storeys.enumerate().any(|(n, items)| items.iter().any(|i| near(i, plan.base(n))))
}

/// The place the plan is laid from, by where its entry came to be.
pub(super) fn floor_of(entry: [f32; 3], plan: &Plan) -> [f32; 3] {
    [entry[0] - plan.entry[0] as f32 / 100.0, entry[1] - plan.entry[1] as f32 / 100.0, entry[2]]
}

/// The storage points of a plan, on the floor of their storey.
fn points(plan: &Plan, floor: [f32; 3]) -> Vec<[f32; 3]> {
    let from = floor_of(floor, plan);
    let storeys = std::iter::once(&plan.stashes).chain(plan.above.iter().map(|s| &s.stashes));
    let at = |n: usize, s: &seventh_house::plan::Stash| {
        [from[0] + s.at[0] as f32 / 100.0, from[1] + s.at[1] as f32 / 100.0, from[2] + plan.base(n) as f32 / 100.0]
    };
    storeys.enumerate().flat_map(|(n, all)| all.iter().map(move |s| at(n, s))).collect()
}

/// The circles of an interior: the way out's (0), and those of the nearest storage points.
pub(super) fn circles(plan: &Plan, floor: [f32; 3], pos: [f32; 3]) -> Vec<(i64, [f32; 3])> {
    let mut all: Vec<_> = points(plan, floor).into_iter().enumerate().map(|(i, at)| (-1 - i as i64, at)).collect();
    all.sort_by(|a, b| near(a.1, pos).total_cmp(&near(b.1, pos)));
    all.truncate(MARKS - 1);
    all.insert(0, (0, floor));
    all
}

/// Whether one stands in the circle of a storage point, or beside furniture that is one.
pub(super) fn is_here(plan: &Plan, floor: [f32; 3], pos: [f32; 3]) -> bool {
    let inside = |at: &[f32; 3]| (at[0] - pos[0]).hypot(at[1] - pos[1]) < RING_M && (pos[2] - BODY_M - at[2]).abs() < 1.0;
    points(plan, floor).iter().any(inside) || at_chest(plan, floor, pos)
}

impl Homes {
    /// The storage of the home one is in, if one may open it: the server looks again.
    pub(super) fn storage(&self) -> Option<i64> {
        self.home(self.stay.as_ref()?.home).filter(|h| turns(h)).map(|h| h.id)
    }

    /// The points of the world where the player opens a storage: whose it is, and what that is
    /// called. The one everyone with the keys shares, and those of the flats that are theirs.
    pub(super) fn chests(&self) -> impl Iterator<Item = (i64, [f32; 3], String)> + '_ {
        self.all.iter().filter_map(|h| Some((h, h.site.as_ref()?))).flat_map(|(h, site)| {
            let shared = site.chests.iter().filter(|_| turns(h)).map(|at| (h.id, *at, h.name.clone()));
            let own = h.flats.iter().filter(|l| l.mine).filter_map(|l| {
                let at = site.flats.iter().find(|f| f.n == l.n)?.chest?;
                Some((l.home, at, talk::flat_name(&h.name, l.n)))
            });
            shared.chain(own)
        })
    }

    /// On foot in the world: the storage in whose circle the player is.
    pub(super) fn at_storage(&mut self, now: u64, feet: [f32; 3], acted: bool, d: &mut Desk) -> Option<String> {
        if d.mode() != Mode::None || crate::phone::is_open() {
            return None;
        }
        let here = |at: [f32; 3]| (at[0] - feet[0]).hypot(at[1] - feet[1]) < RING_M && (at[2] - feet[2]).abs() < 1.5;
        let (home, _, name) = self.chests().find(|c| here(c.1))?;
        // It is there when the key is pressed.
        d.wanted = true;
        if acted {
            self.open_stash(home, name, true, now, d);
            return None;
        }
        Some("Ouvrir le stockage".into())
    }

    /// From the tick: what the character owns now.
    pub fn owns(&mut self, things: Option<&Things>) {
        if let Some(things) = things {
            self.kitchen_owns(things);
        }
        if let (Some(things), true) = (things, self.stash.home != 0)
            && self.stash.me != *things
        {
            self.stash.me = things.clone();
            self.stash.stale = true;
        }
    }

    pub(super) fn open_stash(&mut self, home: i64, name: String, outside: bool, now: u64, d: &mut Desk) {
        if d.dead {
            return tell("Le stockage ne peut pas s'ouvrir : sa page manque ou n'a pas démarré.");
        }
        d.offer = None;
        // The last one's content is not shown for this one's.
        self.open_loot(Where::Home(home), name.clone(), now, d);
        self.stash = Stash { home, name, outside, round: self.stash.round, ..Stash::default() };
        self.list_stash(now);
    }

    /// The whole content, from its first page.
    fn list_stash(&mut self, now: u64) {
        let s = &mut self.stash;
        s.round = s.round.wrapping_add(1);
        self.calls.ask(talk::STASH, &StashGet { home: s.outside.then_some(s.home), ..StashGet::START }, For::Stash { round: s.round, first: true }, now);
    }

    pub(super) fn shut_stash(&mut self) {
        self.shut_loot();
        self.stash = Stash { round: self.stash.round.wrapping_add(1), ..Stash::default() };
    }

    pub(super) fn stash_came(&mut self, round: u32, first: bool, page: StashPage, now: u64, d: &mut Desk) {
        let s = &mut self.stash;
        if round != s.round || page.home != s.home {
            return;
        }
        if first {
            (s.items, s.weapons) = Default::default();
        }
        let after = StashGet { item: page.items.last().map_or(-1, |i| i.0 as i64), weapon: page.weapons.last().map_or(0, |w: &Laid| w.0), home: s.outside.then_some(s.home) };
        s.take = page.take;
        s.apply(StashNow { items: page.items, weapons: page.weapons, gone: vec![] });
        s.whole = !page.more;
        if page.more {
            // Once the weapons began, the items are over.
            let item = if after.item < 0 { i64::from(u32::MAX) } else { after.item };
            self.calls.ask(talk::STASH, &StashGet { item, ..after }, For::Stash { round, first: false }, now);
        }
        if first {
            self.show_stash(now, d);
            d.show(Mode::Stash);
        }
    }

    fn show_stash(&mut self, now: u64, d: &mut Desk) {
        (self.stash.stale, self.stash.said_at) = (false, now);
        d.push(&Tells::Stash { stash: self.stash.view(self.stash.name.clone()) });
    }

    /// Every frame, inside as in the world.
    pub(super) fn step_stash(&mut self, now: u64, d: &mut Desk) {
        if self.stash.home == 0 || d.mode() != Mode::Stash {
            return;
        }
        if self.stash.stale && (self.stash.whole || now >= self.stash.said_at + SAY_EVERY_MS) {
            self.show_stash(now, d);
        }
    }

    /// The page moves something: one at a time, and only once what the server knows is true.
    pub(super) fn exchange(&mut self, n: u32, route: &'static str, what: Value, now: u64, d: &mut Desk) {
        if self.stash.home == 0 {
            return d.answer(n, Err("ouvre d'abord le stockage".into()));
        }
        let number = self.calls.expect(For::Moved { n }, now);
        if !chest::ask(Lane::Home, number, route, &what, now) {
            self.calls.forget(number);
            d.answer(n, Err("attends que l'échange d'avant soit fini".into()));
        }
    }

    pub(super) fn stash_moved(&mut self, n: u32, moved: Moved, d: &mut Desk) {
        self.stash.apply(moved.now);
        d.answer(n, Ok(Value::Null));
    }

    pub(super) fn stash_changed(&mut self, home: i64, now: StashNow) {
        if self.stash.home == home {
            self.stash.apply(now);
        }
    }

    /// The list, or an exchange, was refused.
    pub(super) fn stash_failed(&mut self, then: For, why: String, now: u64, d: &mut Desk) {
        match then {
            For::Stash { round, .. } if round == self.stash.round => {
                self.shut_stash();
                if d.mode() == Mode::Stash {
                    d.show(Mode::None);
                }
                refuse(d, 0, why);
            }
            For::Moved { n } => {
                refuse(d, n, why);
                // Someone else was first, or no answer came: what there is may not be what is shown.
                if self.stash.home != 0 {
                    self.list_stash(now);
                }
            }
            _ => {}
        }
    }
}
