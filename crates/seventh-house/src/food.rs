//! What a fridge holds: the game's own food, under its own numbers, so what is in a bag goes in a
//! fridge and back; and a few things the game has none of, which are bought for the fridge, or
//! cooked, and eaten at home.
//!
//! The server keeps the content, one for each home whatever the number of its fridges. Who has the
//! home's keys, or the group's right, puts in, takes, orders and cooks; whoever was let in may eat.
//! The body follows the answers, as it does those of a storage ([`crate::talk::Moved`]).

use serde::{Deserialize, Serialize};

use crate::talk::HasNow;

/// Nothing asked: the fridge of the home one is in; answers a [`Fridge`]. From then on its changes
/// come as [`crate::talk::Push::Fridge`].
pub const GET: &str = "fridge";
/// [`Some`]: food out of one's bag; answers [`Done`].
pub const PUT: &str = "fridge.put";
/// [`Some`]: into one's bag; answers [`Done`].
pub const TAKE: &str = "fridge.take";
/// [`Some`], one of it: eaten or drunk there; answers [`Done`].
pub const EAT: &str = "fridge.eat";
/// [`Order`]; answers [`Done`].
pub const BUY: &str = "fridge.buy";
/// [`Cook`]; answers [`Done`].
pub const COOK: &str = "fridge.cook";

/// Pieces in one fridge.
pub const MOST_IN: u32 = 60;
/// Sorts of food in one dish.
pub const COOKED: [usize; 2] = [2, 3];
/// How long cooking takes: the player's game waits, and the server takes no more than one a while.
pub const COOK_MS: u64 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Food {
    /// As the game numbers it, or one of [`OURS`].
    pub id: u32,
    pub name: &'static str,
    /// Of a piece that is ordered; 0: it is not sold.
    pub price: i64,
    /// Given back, in hundredths of the most one may have.
    pub health: u8,
    pub drink: bool,
    pub look: Look,
}

/// How it looks on a shelf, and which picture the page has of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    Water,
    Soda,
    Juice,
    Milk,
    Apple,
    Sandwich,
    Pizza,
    Salad,
    Yoghurt,
    Eggs,
    Cheese,
    Ready,
    Dish,
    /// What else the game has.
    Can,
    Pack,
}

/// The numbers the game uses are hashes: none is this small.
pub const OURS: std::ops::Range<u32> = 1..64;
pub const DISH: u32 = 6;

const fn food(id: u32, name: &'static str, price: i64, health: u8, look: Look) -> Food {
    Food { id, name, price, health, drink: matches!(look, Look::Water | Look::Soda | Look::Juice | Look::Milk), look }
}

/// What can be ordered, and the dish one cooks. The prices and the health are those of the shops
/// where they sell the same.
pub static FOODS: [Food; 13] = [
    food(0x69BC_5388, "Eau", 2, 5, Look::Water),
    food(0xC16E_C68A, "Soda", 3, 8, Look::Soda),
    food(0x258B_0101, "Jus de fruits", 4, 10, Look::Juice),
    food(1, "Lait", 3, 8, Look::Milk),
    food(0xF768_0B7A, "Pomme", 1, 5, Look::Apple),
    food(0xB34B_51F9, "Sandwich", 8, 25, Look::Sandwich),
    food(0xCC30_7E0F, "Pizza", 12, 35, Look::Pizza),
    food(2, "Salade", 7, 18, Look::Salad),
    food(3, "Yaourt", 2, 8, Look::Yoghurt),
    food(4, "Œufs", 4, 10, Look::Eggs),
    food(5, "Fromage", 5, 12, Look::Cheese),
    food(0x084E_4017, "Plat préparé", 12, 40, Look::Ready),
    food(DISH, "Plat maison", 0, 75, Look::Dish),
];

/// One of ours; another food of the game's is [`other`]'s.
pub fn find(id: u32) -> Option<Food> {
    FOODS.iter().find(|f| f.id == id).copied()
}

/// Anything else the game calls food, by its name there.
pub fn other(id: u32, name: &'static str) -> Food {
    let drinks = ["Eau", "Soda", "Bière", "Café", "Cappuccino", "Vin", "Canette", "Champagne", "Rhum", "Whisky", "Smoothie", "Boisson", "Chocolat au lait"];
    let drink = drinks.iter().any(|d| name.starts_with(d));
    let meal = ["Empanada", "Hot-dog", "Taco", "Soupe", "Nouilles", "Macaronis", "Sandwich", "Gaufres"].iter().any(|d| name.starts_with(d));
    let health = if meal { 20 } else { 8 };
    Food { id, name, price: 0, health, drink, look: if drink { Look::Can } else { Look::Pack } }
}

/// So many of a food.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub item: u32,
    pub n: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub basket: Vec<Lot>,
    /// From the account, not from the pocket.
    pub card: bool,
}

/// What goes in the dish, one of each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cook {
    pub foods: Vec<u32>,
}

/// As it is now: said whole, so that twice is once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fridge {
    pub home: i64,
    /// One may put in, order and cook.
    #[serde(default)]
    pub fills: bool,
    /// One may take for one's bag.
    #[serde(default)]
    pub takes: bool,
    pub foods: Vec<Lot>,
}

impl Fridge {
    pub fn of(&self, item: u32) -> u32 {
        self.foods.iter().find(|l| l.item == item).map_or(0, |l| l.n)
    }

    pub fn full(&self) -> u32 {
        self.foods.iter().map(|l| l.n).sum()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    /// What the character has of it now, for the body to follow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<HasNow>,
    pub now: Fridge,
}

/// What a basket costs, or why it cannot be had. `room`: how many pieces still go in.
pub fn price(basket: &[Lot], room: u32) -> Result<i64, &'static str> {
    if basket.is_empty() || basket.len() > FOODS.len() || basket.iter().any(|l| l.n == 0 || l.n > MOST_IN) {
        return Err("ton panier est vide");
    }
    if (1..basket.len()).any(|i| basket[..i].iter().any(|l| l.item == basket[i].item)) {
        return Err("ton panier est illisible");
    }
    if basket.iter().map(|l| l.n).sum::<u32>() > room {
        return Err("il n'y a pas assez de place dans le frigo");
    }
    let of = |l: &Lot| find(l.item).filter(|f| f.price > 0).map(|f| f.price * i64::from(l.n));
    basket.iter().map(of).sum::<Option<i64>>().ok_or("un de ces aliments ne se vend pas")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_basket_is_paid_as_it_is_and_what_is_not_sold_is_refused() {
        let lot = |item, n| Lot { item, n };
        assert_eq!(price(&[lot(1, 2), lot(0x69BC_5388, 3)], 5), Ok(12));
        for (bad, room) in [
            (vec![], 60),
            (vec![lot(1, 0)], 60),
            (vec![lot(1, 6)], 5),
            (vec![lot(1, u32::MAX), lot(2, u32::MAX)], 60),
            (vec![lot(1, 1), lot(1, 1)], 60),
            (vec![lot(DISH, 1)], 60),
            (vec![lot(0x342C_6FB4, 1)], 60),
        ] {
            assert!(price(&bad, room).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn every_food_is_told_from_the_others_and_ours_are_no_hash() {
        for (i, f) in FOODS.iter().enumerate() {
            assert!(FOODS[..i].iter().all(|o| o.id != f.id && o.name != f.name));
            assert!((1..=100).contains(&f.health) && (f.price > 0) == (f.id != DISH));
            assert!(OURS.contains(&f.id) || f.id > 0xFFFF);
        }
        // What one cooks is worth more than what goes in it is, and than what is bought ready.
        assert!(FOODS.iter().all(|f| f.id == DISH || f.health < find(DISH).unwrap().health));
        assert!(other(5, "Bière Patriot").drink && !other(5, "Chips Phat").drink && other(5, "Hot-dog").health > other(5, "Pain").health);
    }
}
