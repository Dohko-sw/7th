//! The loot of a storage, beside what else is in it ([`super::stash`]), and of the boot of a vehicle,
//! which opens on the same screen with nothing but that. The server has and counts it
//! ([`seventh_house::sack`]): what the screen shows is the last it said.

use std::sync::Arc;

use seventh_house::loot::{Bag, Kit, Load};
use seventh_house::page::{LootGood, LootSack, LootSide, LootView, Photo};
use seventh_house::sack::{self, At, Empty, Lay, Move, Pile, Pour, Wear, Where, BOOT};
use seventh_house::vehicles;
use seventh_proto::goods::Good;

use super::*;
use crate::condition::Change;
use crate::sack::{kind, too_much, Boot, Boots};

#[derive(Default)]
pub(super) struct Looted {
    boots: Boots,
    /// The boot one stands at.
    here: Option<Boot>,
    at: Option<Where>,
    name: String,
    pile: Option<Pile>,
    take: bool,
    /// Which opening the answers are of.
    round: u32,
    kit: Arc<Kit>,
    stale: bool,
    /// The vehicle whose boot stands open for the player.
    lid: Option<Entity>,
}

/// The photo of what is sold under this name.
fn photo(name: &str) -> Option<Photo> {
    Good::article(name).map(|g| Photo(g.key()))
}

fn goods(load: &Load) -> Vec<LootGood> {
    let good = |(&what, &n): (&_, &u32)| {
        let i = seventh_house::loot::Loot::info(what);
        LootGood { what, kind: kind(what).into(), name: i.name.into(), n, grams: i.grams, price: i.price, photo: photo(i.name) }
    };
    load.0.iter().map(good).collect()
}

fn side(name: &str, load: &Load, room: i64) -> LootSide {
    LootSide { name: name.into(), load: goods(load), room }
}

impl Looted {
    fn view(&self, pile: &Pile) -> LootView {
        let boot = matches!(pile.at, Where::Car(_));
        let more = self.boots.drove.filter(|_| !boot).and_then(|car| too_much(pile.grams(), car.1));
        LootView {
            name: self.name.clone(),
            boot,
            take: self.take,
            bag: side(self.kit.bag.map_or("Ton sac", |b| b.sold().name), &self.kit.load, self.kit.bag.map_or(0, Bag::room)),
            there: side(if boot { "Coffre" } else { "Stockage" }, &pile.load, pile.room),
            wears: self.kit.bag.and_then(|b| photo(b.sold().name)),
            sacks: pile.sacks.iter().map(|s| LootSack { id: s.id, name: s.bag.sold().name.into(), photo: photo(s.bag.sold().name), load: goods(&s.load) }).collect(),
            more,
        }
    }
}

impl Homes {
    /// From the tick, on foot or not: the boot the player stands at. `net_of`: the server's number
    /// of a vehicle.
    pub(crate) fn find_boot(&mut self, g: &mut impl Game, now: u64, ped: Entity, net_of: impl Fn(Entity) -> Option<u16>) {
        let Some(pos) = g.coords(ped).filter(|_| self.step == Step::Out) else {
            self.loot.here = None;
            return;
        };
        let uses = self.loot.at.and(self.loot.here);
        self.loot.here = self.loot.boots.step(g, now, ped, pos, uses, net_of);
    }

    /// Something is open, or about to be.
    pub(super) fn loot_opens(&self) -> bool {
        self.loot.at.is_some()
    }

    /// The key behind a vehicle.
    pub(super) fn at_boot(&mut self, now: u64, acted: bool, d: &mut Desk) -> Option<String> {
        let boot = self.loot.here.filter(|_| !self.loot_opens() && d.mode() == Mode::None && !crate::phone::is_open())?;
        // It is there when the key is pressed.
        d.wanted = true;
        if !acted {
            return Some("Ouvrir le coffre".into());
        }
        if d.dead {
            tell("Le coffre ne peut pas s'ouvrir : sa page manque ou n'a pas démarré.");
            return None;
        }
        self.open_loot(Where::Car(boot.net), format!("Coffre · {}", vehicles::name(boot.model)), now, d);
        None
    }

    pub(super) fn open_loot(&mut self, at: Where, name: String, now: u64, d: &mut Desk) {
        self.shut_loot();
        let l = &mut self.loot;
        (l.at, l.name) = (Some(at), name);
        // The last one's is not shown for this one's.
        d.push(&Tells::Loot { loot: None });
        self.calls.ask(sack::GET, &At { at }, For::Loot { round: l.round }, now);
    }

    pub(super) fn shut_loot(&mut self) {
        let l = &mut self.loot;
        l.round = l.round.wrapping_add(1);
        (l.at, l.pile, l.stale) = (None, None, false);
    }

    pub(super) fn loot_came(&mut self, round: u32, pile: Pile, d: &mut Desk) {
        let l = &mut self.loot;
        if round != l.round || l.at != Some(pile.at) {
            return;
        }
        l.take = pile.take.unwrap_or(false);
        let boot = matches!(pile.at, Where::Car(_));
        l.pile = Some(pile);
        l.stale = true;
        if boot {
            self.show_loot(d);
            d.show(Mode::Stash);
        }
    }

    /// Someone laid some there, or took some.
    pub(super) fn loot_changed(&mut self, pile: Pile) {
        let l = &mut self.loot;
        if l.pile.is_some() && l.at == Some(pile.at) {
            (l.pile, l.stale) = (Some(pile), true);
        }
    }

    pub(super) fn loot_moved(&mut self, n: u32, pile: Pile, d: &mut Desk) {
        self.loot_changed(pile);
        d.answer(n, Ok(Value::Null));
    }

    pub(super) fn loot_failed(&mut self, then: For, why: String, d: &mut Desk) {
        match then {
            // An older server has none: the storage is as it was.
            For::Loot { round } if round == self.loot.round => {
                let boot = matches!(self.loot.at, Some(Where::Car(_)));
                self.shut_loot();
                if boot {
                    refuse(d, 0, why);
                }
            }
            For::LootMoved { n } => refuse(d, n, why),
            _ => {}
        }
    }

    fn show_loot(&mut self, d: &mut Desk) {
        self.loot.stale = false;
        let loot = self.loot.pile.as_ref().map(|p| self.loot.view(p));
        d.push(&Tells::Loot { loot });
    }

    /// Every frame, inside as in the world.
    pub(super) fn step_loot(&mut self, g: &mut impl Game, kit: &Arc<Kit>, d: &mut Desk) {
        let l = &mut self.loot;
        if l.kit != *kit {
            (l.kit, l.stale) = (kit.clone(), true);
        }
        if let Some(Where::Car(net)) = l.at {
            if l.here.is_none_or(|b| b.net != net) {
                let shown = l.pile.is_some() && d.mode() == Mode::Stash;
                self.shut_loot();
                if shown {
                    d.show(Mode::None);
                    tell("Ce coffre n'est plus à ta portée.");
                }
            } else if l.pile.is_some() && l.lid.is_none() {
                let car = l.here.map(|b| b.car);
                let shut = |c: &Entity| g.condition(*c, 0, None).is_some_and(|s| (s.open | s.doors_off) & 1 << BOOT == 0);
                l.lid = car.filter(shut);
                if let Some(car) = l.lid {
                    g.change(car, Change::Door { door: BOOT, open: true });
                }
            }
        }
        let l = &mut self.loot;
        if !matches!(l.at, Some(Where::Car(_)))
            && let Some(car) = l.lid.take()
            && g.coords(car).is_some()
        {
            g.change(car, Change::Door { door: BOOT, open: false });
        }
        if l.stale && l.pile.is_some() && d.mode() == Mode::Stash {
            self.show_loot(d);
        }
    }

    pub(super) fn loot_asked(&mut self, n: u32, what: LootAsk, now: u64, d: &mut Desk) {
        let Some(at) = self.loot.at.filter(|_| self.loot.pile.is_some()) else {
            return d.answer(n, Err("ouvre d'abord le coffre".into()));
        };
        match what {
            LootAsk::Move { what, n: many, take } => self.calls.ask(sack::MOVE, &Move { at, what, n: many, take }, For::LootMoved { n }, now),
            LootAsk::Pour { take } => self.calls.ask(sack::POUR, &Pour { at, take }, For::LootMoved { n }, now),
            LootAsk::Lay => self.calls.ask(sack::LAY, &Lay { at: Some(at) }, For::LootMoved { n }, now),
            LootAsk::Wear { id } => self.calls.ask(sack::WEAR, &Wear { sack: id, at: Some(at) }, For::LootMoved { n }, now),
            LootAsk::Empty { id } => self.calls.ask(sack::EMPTY, &Empty { sack: id, at }, For::LootMoved { n }, now),
        }
    }

    pub(super) fn loot_world_gone(&mut self) {
        self.shut_loot();
        (self.loot.here, self.loot.lid, self.loot.boots) = Default::default();
    }
}

/// What the page wants moved.
pub(super) enum LootAsk {
    Move { what: seventh_house::loot::Loot, n: u32, take: bool },
    Pour { take: bool },
    /// The bags themselves ([`seventh_house::sack::LAY`]).
    Lay,
    Wear { id: i64 },
    Empty { id: i64 },
}
