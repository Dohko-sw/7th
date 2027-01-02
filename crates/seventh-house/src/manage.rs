//! All that is placed on the map, for the administrators: every home, base, building and flat, lived
//! in or not, and what can be changed of each at once. On the homes' lane ([`crate::talk`]), under
//! routes an older server does not know ("route inconnue").

use serde::{Deserialize, Serialize};

use crate::block::{Block, Look};

/// [`After`]; answers [`Places`]. From then on [`crate::talk::Push::Places`] says once that something
/// of it changed.
pub const ALL: &str = "homes.all";
/// [`Change`]; answers [`crate::talk::Id`].
pub const CHANGE: &str = "home.change";
/// An interior's [`crate::talk::Id`]; answers [`Room`].
pub const ROOM: &str = "homes.room";
/// [`crate::talk::Get`]; answers pieces as [`crate::talk::PHOTO_GET`], of [`PHOTO_PIECE`] bytes.
pub const PHOTO: &str = "homes.photo";
/// [`See`]: into one of a home's interiors from wherever one stands, alone, whoever lives there; and
/// back where one stood after.
pub const SEE: &str = "home.see";

/// Lines in one answer.
pub const PAGE: usize = 40;
/// Bytes of a photo in one answer: a list shows many.
pub const PHOTO_PIECE: usize = 32 << 10;

/// The lines after this home, by their number; 0: from the first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct After {
    pub after: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Places {
    pub all: Vec<Place>,
    /// Where the rest begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A door, and an interior of ours behind it.
    #[default]
    Home,
    /// A house of the game's own map.
    House,
    /// A group's.
    Base,
    /// A building where flats are sold.
    Block,
    /// A flat someone bought there.
    Unit,
    /// A flat of a base or of a house, given to someone.
    Flat,
}

/// One of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub id: i64,
    pub kind: Kind,
    /// What it is a flat of; 0: of nothing. Its name, its photo and its door are that one's.
    #[serde(default, skip_serializing_if = "is_none")]
    pub of: i64,
    pub name: String,
    pub about: String,
    pub price: i64,
    pub rent: i64,
    /// It is for sale, and not for rent alone.
    pub sale: bool,
    /// The tier of reputation a base asks for.
    pub tier: u8,
    pub shell: i64,
    /// What that interior is called; empty: it has none of ours.
    pub inside: String,
    /// Whoever has it: a character, or a group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    /// Whoever has it only rents it.
    #[serde(default)]
    pub rented: bool,
    pub door: [f32; 4],
    pub photo: i64,
    /// Something is stored there.
    #[serde(default)]
    pub stored: bool,
    /// It has its own garage; the vehicles that were put there, and the parking places outside.
    #[serde(default)]
    pub garage: bool,
    #[serde(default)]
    pub cars: usize,
    #[serde(default)]
    pub spots: usize,
    /// The garage of a flat that was bought ([`crate::block::BAYS`]); 0: none of these.
    #[serde(default)]
    pub bay: u8,
    /// What is sold in a building, and how many live there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<Block>,
    #[serde(default)]
    pub homes: usize,
}

fn is_none(id: &i64) -> bool {
    *id == 0
}

/// What an administrator changes of a home, whoever lives there. What is not said stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rent: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sale: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<u8>,
    /// Another interior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<i64>,
    /// Another garage for a flat that was bought; 0: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bay: Option<u8>,
    /// What a building sells from now on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<Block>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        *self == Change { id: self.id, ..Change::default() }
    }
}

/// An interior to choose: seen from above, and how many points open its storage.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    #[serde(flatten)]
    pub look: Look,
    pub stores: usize,
}

/// `shell`: of a building one of those it sells, or the garage of a flat; None: its own rooms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct See {
    pub home: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BaySold, Kind as Sold};

    /// Answers go out as blobs: a page of the longest lines there can be stays a small one.
    #[test]
    fn the_longest_page_is_a_small_blob_and_the_largest_change_fits_a_call() {
        let long = |n: usize| "é".repeat(n);
        let bay = |bay| BaySold { bay, price: 50_000_000, name: long(crate::talk::MOST_NAME), about: long(crate::talk::MOST_ABOUT) };
        let block = Some(Block { kinds: vec![Sold { shell: i64::MAX, price: 50_000_000 }; crate::block::MOST_KINDS], bays: (1..=3).map(bay).collect() });
        let place = Place { id: i64::MAX, of: i64::MAX, name: long(44), about: long(400), who: Some(long(24)), inside: long(40), door: [-4_321.123_4; 4], block: block.clone(), ..Place::default() };
        let page = Places { all: vec![place; PAGE], next: Some(i64::MAX) };
        let n = serde_json::to_vec(&page).unwrap().len();
        assert!(n < 256 << 10, "{n}");
        let change = Change { id: 1, name: Some(long(40)), about: Some(long(400)), price: Some(1), block, ..Change::default() };
        let n = serde_json::to_vec(&change).unwrap().len();
        assert!(n < 14_000, "{n}");
    }

    #[test]
    fn only_what_changes_is_said() {
        let c = Change { id: 4, price: Some(5), ..Change::default() };
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"id":4,"price":5}"#);
        assert!(!c.is_empty() && Change { id: 4, ..Change::default() }.is_empty());
        // A building kept by an older game says nothing of its garages' names.
        let b: BaySold = serde_json::from_str(r#"{"bay":1,"price":5}"#).unwrap();
        assert_eq!(serde_json::to_string(&b).unwrap(), r#"{"bay":1,"price":5}"#);
    }
}
