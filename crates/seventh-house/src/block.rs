//! A building where anyone buys a flat: the same door and the same garage for all, and behind them
//! an interior of each player's own. An administrator places the building and says which interiors
//! and which garages are sold there ([`Block`]); what someone buys is a home like any other to the
//! server ([`crate::talk::Home::unit`]), theirs alone, with its storage, its keys and its bell.
//!
//! A garage is an interior too, one of [`BAYS`], the same everywhere: one drives in, and the
//! vehicles kept there stand on its places. Its plan is fetched as any interior's, by a number
//! below zero ([`shell_of`]), which no administrator draws on.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::edit::closed::closed;
use crate::plan::Plan;
use crate::ready::garages;
use crate::talk::{Resident, PRICES};
use crate::uses;

/// Interiors sold in one building.
pub const MOST_KINDS: usize = 8;

/// What is for sale in a building. Without any interior it is no building.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub kinds: Vec<Kind>,
    /// The garages one may have with it, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bays: Vec<BaySold>,
}

/// An interior that was drawn, under the name it has in the list, and its price.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kind {
    pub shell: i64,
    pub price: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaySold {
    /// From 1, a place of [`BAYS`].
    pub bay: u8,
    pub price: i64,
    /// What it is called there, and a word on it; empty: as in [`BAYS`], and none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
}

impl BaySold {
    /// What it is called in this building.
    pub fn called(&self) -> &str {
        match bay(self.bay) {
            Some(b) if self.name.is_empty() => b.name,
            _ => &self.name,
        }
    }
}

/// A kind of garage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bay {
    pub name: &'static str,
    /// How many vehicles it keeps.
    pub places: usize,
}

/// From the most modest to the finest; a garage is known by its place here, from 1.
pub const BAYS: [Bay; 3] = [Bay { name: "Garage simple", places: 3 }, Bay { name: "Garage équipé", places: 1 }, Bay { name: "Garage de luxe", places: 2 }];

/// The garage of this number; None: there is none, 0 included.
pub fn bay(n: u8) -> Option<&'static Bay> {
    BAYS.get(usize::from(n).checked_sub(1)?)
}

/// The number of its interior.
pub fn shell_of(bay: u8) -> i64 {
    -i64::from(bay)
}

/// The garage an interior is, if it is one.
pub fn bay_of(shell: i64) -> Option<u8> {
    u8::try_from(-shell).ok().filter(|n| shell < 0 && bay(*n).is_some())
}

/// The plan of a garage: the server keeps it with the interiors.
pub fn plan_of(n: u8) -> Option<Plan> {
    Some(garages::plan(usize::from(n).checked_sub(1).filter(|i| *i < BAYS.len())?))
}

/// Where the vehicles of a garage stand, in centimetres from the middle of its plan, and their
/// heading in degrees: 0 looks to the north, 90 to the west, as the game counts.
pub fn places(n: u8) -> &'static [[i32; 3]] {
    usize::from(n).checked_sub(1).filter(|i| *i < BAYS.len()).map_or(&[], garages::places)
}

impl Block {
    pub fn is_none(&self) -> bool {
        self.kinds.is_empty()
    }

    /// Why it cannot be kept. `garage`: a garage's point and its way out are placed.
    pub fn check(&self, garage: bool) -> Result<(), String> {
        if self.kinds.len() > MOST_KINDS {
            return Err(format!("{MOST_KINDS} intérieurs au plus par immeuble"));
        }
        let shells: BTreeSet<i64> = self.kinds.iter().map(|k| k.shell).collect();
        if shells.len() != self.kinds.len() || shells.iter().any(|s| *s <= 0) {
            return Err("chaque intérieur ne se vend qu'une fois par immeuble".into());
        }
        let bays: BTreeSet<u8> = self.bays.iter().map(|b| b.bay).collect();
        if bays.len() != self.bays.len() || bays.iter().any(|b| bay(*b).is_none()) {
            return Err("ce garage n'existe pas".into());
        }
        if self.kinds.iter().map(|k| k.price).chain(self.bays.iter().map(|b| b.price)).any(|p| !PRICES.contains(&p)) {
            return Err(format!("prix : de {} à {} $", PRICES.start(), PRICES.end()));
        }
        if !self.bays.is_empty() && !garage {
            return Err("place le garage et sa sortie pour vendre des garages".into());
        }
        Ok(())
    }

    /// Its cheapest flat.
    pub fn from(&self) -> i64 {
        self.kinds.iter().map(|k| k.price).min().unwrap_or(0)
    }
}

/// What an interior looks like from above, to choose between several.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    pub storeys: usize,
    /// What its rooms are, all storeys: "Chambre", "Salle de bain 2".
    pub rooms: Vec<String>,
    /// In square metres, all storeys.
    pub area: i32,
    /// The walls of its ground floor: from, to and how thick, in centimetres, the north to +y.
    pub walls: Vec<[i32; 5]>,
}

impl Look {
    pub fn of(plan: &Plan) -> Look {
        let floors: Vec<Plan> = (0..plan.storeys()).filter_map(|n| plan.storey(n)).collect();
        let cm2: f64 = floors.iter().flat_map(|f| closed(&f.walls)).map(|c| c.area).sum();
        Look {
            storeys: floors.len(),
            rooms: floors.iter().flat_map(uses::names).collect(),
            area: (cm2 / 10_000.0).round() as i32,
            walls: plan.walls.iter().map(|w| [w.a[0], w.a[1], w.b[0], w.b[1], w.thick]).collect(),
        }
    }
}

/// A building as a player sees it at its door, for the page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BlockSays {
    pub id: i64,
    pub name: String,
    pub about: String,
    /// Where it is, in words.
    pub place: String,
    /// The cheapest flat, and whether one may have a garage.
    pub from: i64,
    pub garages: bool,
    /// The player's own flat there, and those they have a double of the keys of.
    pub mine: Option<i64>,
    pub keys: Vec<Resident>,
    /// The others who are at home now: one rings there. None: not known yet.
    pub there: Option<Vec<Resident>>,
    /// An administrator looks.
    pub admin: bool,
}
