//! The fridge of a home, and its oven: the screen where food is taken, put in, ordered, eaten and
//! cooked, and the door that opens meanwhile on what is really in it.
//!
//! The server has the content ([`seventh_house::food`]). What goes in the bag or comes out of it is
//! an exchange as a storage's ([`crate::chest`]); what is eaten gives health once the server said
//! that it was there. The door is only this player's: nobody else sees it open.

use seventh_house::food::{self, Done, Food, Fridge, Lot, COOK_MS, FOODS, MOST_IN};
use seventh_house::made::{self, kitchen, stock, uses};
use seventh_house::page::{FoodSays, FridgeView};
use seventh_proto::names;
use seventh_proto::things::Things;

use super::*;
use crate::chest::{self, Lane};

/// What moves of it ([`Scene::mover`]): the door, what stands in it, what is on the shelves.
const DOOR: u64 = 11;
const IN_DOOR: u64 = 12;
const SHELVES: u64 = 13;
/// How far it opens, in degrees, and how fast.
const WIDE: f32 = 112.0;
const SWING: f32 = 190.0;

#[derive(Default)]
pub(super) struct Kitchen {
    /// What the server said of it; nothing is open while it is none.
    has: Option<Fridge>,
    /// Asked for, and for the oven.
    asked: bool,
    cooks: bool,
    me: Things,
    stale: bool,
    /// The page's message, what goes in, and when it is done.
    cooking: Option<(u32, Vec<u32>, u64)>,
    door: Option<Door>,
}

/// The fridge that is open, or on its way.
struct Door {
    item: (usize, usize),
    /// Its hinge in the world and its own point, and how it is turned.
    hinge: [f32; 3],
    at: [f32; 3],
    turn: f32,
    shuts: bool,
    angle: f32,
    since: u64,
    said: bool,
}

/// Whatever food it is, if it is some.
fn known(item: u32) -> Option<Food> {
    food::find(item).or_else(|| names::item(item).filter(|n| n.kind == "food").map(|n| food::other(item, n.name)))
}

fn says(f: Food, n: u32) -> FoodSays {
    FoodSays { id: f.id, name: f.name.into(), look: f.look, n, price: f.price, health: f.health, drink: f.drink, bag: !food::OURS.contains(&f.id) }
}

impl Kitchen {
    pub fn is_open(&self) -> bool {
        self.has.is_some()
    }

    fn view(&self, d: &Desk, bank: Option<i64>) -> Option<FridgeView> {
        let has = self.has.as_ref()?;
        let mut foods: Vec<FoodSays> = has.foods.iter().filter_map(|l| Some(says(known(l.item)?, l.n))).collect();
        let mut me: Vec<FoodSays> = self.me.stacks.iter().filter(|(i, _)| !food::OURS.contains(*i)).filter_map(|(&i, s)| Some(says(known(i)?, s.n))).collect();
        foods.sort_by(|a, b| a.name.cmp(&b.name));
        me.sort_by(|a, b| a.name.cmp(&b.name));
        Some(FridgeView {
            cooks: self.cooks,
            fills: has.fills,
            takes: has.takes,
            room: MOST_IN.saturating_sub(has.full()),
            most: MOST_IN,
            cook_ms: COOK_MS,
            foods,
            me,
            sold: FOODS.iter().filter(|f| f.price > 0).map(|f| says(*f, 0)).collect(),
            cash: d.cash,
            bank,
        })
    }
}

impl Door {
    fn of(plan: &Plan, (storey, item): (usize, usize), now: u64) -> Option<Door> {
        let items = if storey == 0 { &plan.items } else { &plan.above.get(storey - 1)?.items };
        let i = items.get(item).filter(|i| i.model == made::FRIDGE)?;
        let (sin, cos) = (i.turn as f64).to_radians().sin_cos();
        let to = |x: f64, y: f64| {
            let cm = [i.at[0] as f64 + x * cos - y * sin, i.at[1] as f64 + x * sin + y * cos, (plan.base(storey) + i.at[2]) as f64];
            std::array::from_fn(|k| VOID[k] + cm[k] as f32 / 100.0)
        };
        let [x, y] = kitchen::HINGE;
        Some(Door { item: (storey, item), hinge: to(x, y), at: to(0.0, 0.0), turn: i.turn as f32, shuts: false, angle: 0.0, since: now, said: false })
    }

    /// One frame; false: it is shut, and all of it is the walls' again.
    fn step(&mut self, scene: &mut Scene, plan: &Plan, foods: &[Lot], now: u64, seconds: f32) -> bool {
        let all: Vec<(Food, u32)> = foods.iter().filter_map(|l| Some((known(l.item)?, l.n))).collect();
        // No more than three of one are seen.
        let stamp = all.iter().fold(1u64, |h, (f, n)| (h ^ (u64::from(f.id) << 2 | u64::from((*n).min(3)))).wrapping_mul(0x100_0000_01B3));
        let turn = self.turn + self.angle;
        let door = || {
            let mut m = kitchen::fridge_door();
            kitchen::door_shelves(&mut m);
            m
        };
        scene.mover(DOOR, 1, door, self.hinge, turn);
        scene.mover(SHELVES, stamp, || stock::stock(&all)[0].clone(), self.at, self.turn);
        scene.mover(IN_DOOR, stamp, || stock::stock(&all)[1].clone(), self.hinge, turn);
        // The fridge loses its own door only once this one stands at its place, and this one goes
        // only once it has it back.
        let ajar = (!self.shuts || self.angle > 0.0) && scene.moves(DOOR);
        if ajar {
            scene.show_as(plan, VOID, &scene::View { ajar: Some(self.item), ..Default::default() });
        } else if self.angle == 0.0 {
            scene.show(plan, VOID);
        }
        let stands = scene.stands_as_asked();
        if self.shuts {
            self.angle = (self.angle - SWING * seconds).max(0.0);
            if self.angle == 0.0 && !ajar && stands {
                [DOOR, SHELVES, IN_DOOR].into_iter().for_each(|m| scene.still(m));
                return false;
            }
        } else if ajar && stands {
            self.angle = (self.angle + SWING * seconds).min(WIDE);
            if !std::mem::replace(&mut self.said, true) {
                tracing::info!(
                    "online: home: the fridge at {:.2?} opens after {} ms: its hinge at {:.2?}, turned {} degrees, {} to the left from there, {} sorts of food in it",
                    self.at,
                    now.saturating_sub(self.since),
                    self.hinge,
                    self.turn,
                    WIDE,
                    all.len()
                );
            }
        }
        true
    }
}

impl Homes {
    /// The key was pressed at a fridge, or at an oven.
    pub(super) fn open_kitchen(&mut self, does: Does, at: (usize, usize), plan: &Plan, now: u64, d: &mut Desk) {
        if d.dead {
            return tell("Le frigo ne peut pas s'ouvrir : sa page manque ou n'a pas démarré.");
        }
        d.offer = None;
        d.want_balance = true;
        let k = &mut self.kitchen;
        (k.cooks, k.asked, k.cooking) = (does == Does::Cook, true, None);
        if does == Does::Fridge && k.door.as_ref().is_none_or(|o| o.item != at) {
            if let (Some(_), Some(scene)) = (k.door.take(), &mut self.scene) {
                [DOOR, SHELVES, IN_DOOR].into_iter().for_each(|m| scene.still(m));
            }
            k.door = Door::of(plan, at, now);
        }
        if let Some(door) = &mut k.door {
            door.shuts = does == Does::Cook;
        }
        self.calls.ask(food::GET, &(), For::Fridge { n: 0, ate: None }, now);
    }

    pub(super) fn shut_kitchen(&mut self) {
        let k = &mut self.kitchen;
        (k.has, k.asked, k.cooking) = (None, false, None);
        if let Some(door) = &mut k.door {
            door.shuts = true;
        }
    }

    /// Out of the home: the walls are gone already.
    pub(super) fn leave_kitchen(&mut self) {
        self.kitchen = Kitchen::default();
    }

    /// What the character has in their bag now.
    pub(super) fn kitchen_owns(&mut self, things: &Things) {
        let k = &mut self.kitchen;
        if (k.asked || k.is_open()) && k.me != *things {
            k.me = things.clone();
            k.stale = true;
        }
    }

    /// Someone else's hand in it.
    pub(super) fn fridge_changed(&mut self, home: i64, foods: Vec<Lot>) {
        if let Some(has) = self.kitchen.has.as_mut().filter(|h| h.home == home) {
            has.foods = foods;
            self.kitchen.stale = true;
        }
    }

    /// Every frame inside: the door, the pot, the screen.
    pub(super) fn step_kitchen(&mut self, g: &mut impl Game, plan: &Plan, now: u64, seconds: f32, bank: bool, d: &mut Desk) {
        let k = &mut self.kitchen;
        if k.is_open() && d.mode() != Mode::Fridge {
            self.shut_kitchen();
        }
        let k = &mut self.kitchen;
        if let Some((n, foods, _)) = k.cooking.take_if(|c| now >= c.2) {
            self.calls.ask(food::COOK, &food::Cook { foods }, For::Fridge { n, ate: None }, now);
        }
        if let (Some(door), Some(scene)) = (&mut k.door, &mut self.scene) {
            let foods = k.has.as_ref().map_or(&[][..], |h| &h.foods);
            // Empty until the server said, and until it is shut again: nothing falls out of sight.
            if (k.has.is_some() || door.shuts) && !door.step(scene, plan, foods, now, seconds) {
                k.door = None;
            }
        }
        // What was paid leaves the pocket a little later.
        let cash = if k.is_open() { g.money() } else { None }.filter(|c| *c != d.cash);
        d.cash = cash.unwrap_or(d.cash);
        if k.is_open() && (k.stale || bank || cash.is_some()) {
            self.show_kitchen(d);
        }
    }

    fn show_kitchen(&mut self, d: &mut Desk) {
        self.kitchen.stale = false;
        if let Some(fridge) = self.kitchen.view(d, self.balance.1) {
            d.push(&Tells::Fridge { fridge });
        }
    }

    /// An answer: the whole content, or what a step made of it.
    pub(super) fn fridge_said(&mut self, g: &mut impl Game, now: u64, n: u32, ate: Option<u32>, v: Value, d: &mut Desk) {
        if self.kitchen.asked && n == 0 {
            self.kitchen.asked = false;
            match serde_json::from_value::<Fridge>(v) {
                Ok(f) => self.kitchen.has = Some(f),
                Err(e) => return self.fridge_failed(n, e.to_string(), d),
            }
            self.show_kitchen(d);
            return d.show(Mode::Fridge);
        }
        let done: Done = serde_json::from_value(v).unwrap_or_default();
        // The health is theirs even when the screen was shut meanwhile.
        if let (Some(f), Some(ped)) = (ate.and_then(known), g.player_ped()) {
            g.heal(ped, f32::from(f.health) / 100.0);
            let (does, moves) = if f.drink { (Does::Drink, &uses::DRINKS[..]) } else { (Does::Eat, &uses::EATS[..]) };
            self.acts.once(g, now, does, moves);
        }
        if let Some(has) = self.kitchen.has.as_mut().filter(|h| h.home == done.now.home) {
            *has = done.now;
            self.kitchen.stale = true;
        }
        d.answer(n, Ok(Value::Null));
    }

    pub(super) fn fridge_failed(&mut self, n: u32, why: String, d: &mut Desk) {
        if std::mem::take(&mut self.kitchen.asked) {
            self.shut_kitchen();
        }
        refuse(d, n, if why == "route inconnue" { "ce serveur ne connaît pas encore les frigos".into() } else { why });
    }

    /// What the page wants done with it.
    pub(super) fn at_kitchen(&mut self, g: &mut impl Game, n: u32, what: FromPage, now: u64, d: &mut Desk) {
        if !self.kitchen.is_open() {
            return d.answer(n, Err("ouvre d'abord le frigo".into()));
        }
        match what {
            FromPage::FridgePut { item, n: many } => self.fridge_bag(n, food::PUT, item, many, now, d),
            FromPage::FridgeTake { item, n: many } => self.fridge_bag(n, food::TAKE, item, many, now, d),
            FromPage::FridgeEat { item } => self.calls.ask(food::EAT, &Lot { item, n: 1 }, For::Fridge { n, ate: Some(item) }, now),
            FromPage::FridgeBuy { basket, card } => {
                d.want_balance = card;
                self.calls.ask(food::BUY, &food::Order { basket, card }, For::Fridge { n, ate: None }, now);
            }
            FromPage::FridgeCook { foods } => {
                if self.kitchen.cooking.is_some() {
                    return d.answer(n, Err("ça cuit déjà".into()));
                }
                self.kitchen.cooking = Some((n, foods, now + COOK_MS));
                self.acts.once(g, now, Does::Cook, &uses::COOKS);
            }
            _ => {}
        }
    }

    /// One at a time, and only once what the server knows of the bag is true.
    fn fridge_bag(&mut self, n: u32, route: &'static str, item: u32, many: u32, now: u64, d: &mut Desk) {
        let number = self.calls.expect(For::Fridge { n, ate: None }, now);
        if !chest::ask(Lane::Home, number, route, &serde_json::json!({ "item": item, "n": many }), now) {
            self.calls.forget(number);
            d.answer(n, Err("attends que l'échange d'avant soit fini".into()));
        }
    }
}
