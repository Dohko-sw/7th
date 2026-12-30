//! The dealer: the vehicles one buys on the phone, and the garage each goes to. Asked and answered
//! by the phone's lane, all of it JSON; what is refused is a sentence for the player, after
//! [`WHY`]. The catalogue is [`crate::vehicles::sold`].
//!
//! The page asks its own game too (`larp-online`, never the server): `ui.way`, `{"at":[x,y]}`, puts
//! the point on the map; `ui.photos`, `{"ids":[..],"back":false}`, asks for photos, that come as
//! `{"push":"car.photo","id":..,"back":..,"url":..}`, the address null when there is none.
//! `{"push":"car.none","ids":[..]}`: what this game does not have, not to be shown.

use serde::{Deserialize, Serialize};

/// Nothing asked; answers a list of [`Class`].
pub const LIST: &str = "car.list";
/// Nothing asked; answers [`Showroom`].
pub const HOME: &str = "car.home";
/// [`Buy`]; answers [`Showroom`].
pub const BUY: &str = "car.buy";
/// [`Give`]: one of theirs given up for good; answers [`Showroom`].
pub const DROP: &str = "car.drop";
/// [`Register`]: the vehicle one drives is in one's name from then on; answers [`Registered`]. Asked
/// by the game, at a paint shop. What is in nobody's name is kept in no garage.
pub const REGISTER: &str = "car.register";
pub const REGISTER_PRICE: i64 = 2_000;
/// The page to its own game: `{"at":[x,y]}`, that point on the map.
pub const WAY: &str = "ui.way";
/// In front of a refusal that is to be shown as it is.
pub const WHY: &str = "car: ";

/// A category, and what it has, the cheapest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Class {
    pub name: String,
    pub cars: Vec<Model>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    #[serde(with = "crate::plan::key")]
    pub id: u64,
    pub name: String,
    pub price: i64,
}

/// What a character has, and where a vehicle may go.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Showroom {
    pub money: i64,
    pub bank: i64,
    /// Theirs, and that of their group's base when they go in it. None: one has to be bought first.
    pub garages: Vec<Garage>,
    /// The homes with a garage that they can buy, at their door, the cheapest first.
    pub sale: Vec<Sale>,
    pub cars: Vec<Owned>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Garage {
    pub home: i64,
    pub name: String,
    /// The group whose base it is: what goes there is the group's.
    pub group: Option<String>,
    pub has: usize,
    pub most: usize,
    pub at: [f32; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sale {
    pub home: i64,
    pub name: String,
    pub price: i64,
    pub at: [f32; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Owned {
    pub id: i64,
    #[serde(with = "crate::plan::key")]
    pub model: u64,
    pub name: String,
    /// The home it is kept at; None: its garage is gone, and it is in whichever they have.
    pub home: Option<String>,
    /// Which one: two may have the same name.
    #[serde(default)]
    pub home_id: Option<i64>,
    /// Where it is, unless it is out.
    pub at: Option<[f32; 2]>,
    /// On a parking place, else in the garage.
    pub spot: bool,
    /// In the world now.
    pub out: bool,
    pub group: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buy {
    #[serde(with = "crate::plan::key")]
    pub id: u64,
    /// As it was shown: another one is refused.
    pub price: i64,
    /// [`Garage::home`].
    pub home: i64,
    /// By card, else in cash.
    pub card: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Register {
    /// As it was shown: another one is refused.
    pub price: i64,
    /// By card, else in cash.
    pub card: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registered {
    /// [`Owned::id`].
    pub id: i64,
    /// What is on the account now.
    pub money: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Give {
    pub id: i64,
}
