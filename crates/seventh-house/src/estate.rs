//! The estate agent on the phone: the homes one buys, rents or looks at, and one's own. Asked and
//! answered by the phone's lane, all of it JSON; what is refused is a sentence for the player, after
//! [`WHY`].
//!
//! A home is behind its door in an interior of ours, or (`world`) it is a house of the game's own
//! map: then there is nothing to be sent into, one walks in, and what is had is the keys to its
//! doors.
//!
//! The page asks its own game too: `ui.way` and `ui.places`, as for the dealer.

use serde::{Deserialize, Serialize};

/// Nothing asked; answers [`Estate`].
pub const HOME: &str = "est.home";
/// [`Buy`]; answers [`Estate`].
pub const BUY: &str = "est.buy";
/// [`Rent`]: a home that is free, or longer in the one they rent; answers [`Estate`].
pub const RENT: &str = "est.rent";
/// [`Which`]: sold back, or given back before its term; answers [`Estate`].
pub const LEAVE: &str = "est.leave";
/// [`Photo`]; answers `{"at","next","of","data"}` as for the bases.
pub const PHOTO: &str = "est.photo";
/// [`Which`]: the player is sent to look at it, and back where they were. The core answers.
pub const VISIT: &str = "est.visit";
/// [`Give`]: a flat of a home of theirs; answers [`Estate`].
pub const FLAT: &str = "est.flat";
/// The same for a flat of the group's base; answers the group's page.
pub const CREW_FLAT: &str = "crew.flat";
/// In front of a refusal that is to be shown as it is.
pub const WHY: &str = "est: ";

/// A rent is for so many days, of the real world.
pub const DAY_S: i64 = 86_400;
/// How many can be paid at once.
pub const TERMS: [i64; 3] = [1, 3, 7];
/// One never has more ahead.
pub const MOST_DAYS: i64 = 30;
/// Rents for a day; 0 is not for rent.
pub const RENTS: std::ops::RangeInclusive<i64> = 0..=1_000_000;
/// Of what a home was bought for, given back when it is sold, in hundredths.
pub const REFUND: i64 = 70;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Estate {
    pub money: i64,
    pub bank: i64,
    /// For sale or for rent, the cheapest first.
    pub ads: Vec<Ad>,
    pub mine: Vec<Mine>,
    /// How many one may have.
    pub most: i64,
}

/// What there is to say of any home.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub id: i64,
    pub name: String,
    pub about: String,
    pub photo: bool,
    pub at: [f32; 2],
    /// A house of the map: one walks in.
    pub world: bool,
    pub garage: bool,
    pub spots: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ad {
    #[serde(flatten)]
    pub is: About,
    /// None: only for rent.
    pub price: Option<i64>,
    /// For a day. None: only for sale.
    pub rent: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mine {
    #[serde(flatten)]
    pub is: About,
    /// Whose it is, when they only have a double of the keys.
    pub of: Option<String>,
    /// Rented: how many seconds are left. None: it is theirs for good.
    pub left: Option<i64>,
    /// For a day.
    pub rent: i64,
    /// What they get for it if they sell it.
    pub back: i64,
    /// It is a flat, given to them by `of`.
    #[serde(default)]
    pub flat: bool,
    /// Those of a home of theirs, to be given.
    #[serde(default)]
    pub flats: Vec<Flat>,
}

/// A flat of a building, for whoever gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flat {
    pub n: u8,
    /// Who has it.
    pub who: Option<String>,
    /// How many doors of the world, whether it has an interior of ours, and a storage in the world.
    pub doors: usize,
    pub inside: bool,
    pub chest: bool,
}

/// A flat to someone, or (None) taken back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Give {
    /// The building.
    pub id: i64,
    pub n: u8,
    /// A character's name.
    pub who: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buy {
    pub id: i64,
    /// As it was shown: another one is refused.
    pub price: i64,
    /// By card, else in cash.
    pub card: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rent {
    pub id: i64,
    /// One of [`TERMS`].
    pub days: i64,
    /// For a day, as it was shown: another one is refused.
    pub rent: i64,
    pub card: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Which {
    pub id: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Photo {
    pub id: i64,
    pub at: usize,
}
