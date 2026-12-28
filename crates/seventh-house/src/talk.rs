//! What the game and the server say about homes. As on the phone, a call is a route's name with a
//! JSON body and gets one answer ([`seventh_proto::phone::Call`] and `Says`, under their own two
//! kinds of blob), so a game that knows nothing of homes is never told of them and still plays.
//!
//! A game says [`HELLO`] once it is in the world; only then does the server push ([`Push`], call
//! number 0). What is large (a plan, a photo) goes in pieces both ways, each asked for or
//! answered before the next, so that it never fills the lane the rest of the game uses.
//!
//! A route that names no answer gets `null`, or why not, in French, for the player to read. In
//! the same lane [`Push::Inside`] and [`Push::Outside`] come just before the `Item::Spawn` that
//! moves the player, so the game knows what that one is for.

use serde::{Deserialize, Serialize};

/// Nothing asked; answers [`Hello`]. The homes follow as a push.
pub const HELLO: &str = "hello";
/// Administrators. Nothing asked; answers a list of [`ShellCard`].
pub const SHELLS: &str = "shells";
/// [`Get`] a shell's plan; answers a [`Piece`]. Administrators, and whoever is in a home of it.
pub const SHELL_GET: &str = "shell.get";
/// Administrators. [`Id`]; refused while a home has it.
pub const SHELL_DELETE: &str = "shell.delete";
/// Administrators. [`Put`]; answers [`Stored`].
pub const PUT: &str = "put";
/// Administrators. [`HomeEdit`]; answers [`Id`].
pub const HOME_PUT: &str = "home.put";
/// Administrators. [`Id`]; refused while someone owns it.
pub const HOME_DELETE: &str = "home.delete";
/// [`Get`] a home's photo; answers a [`Piece`].
pub const PHOTO_GET: &str = "photo.get";
/// Administrators. [`Get`], its id being how the photos were made ([`What::Picture`]); answers a
/// [`Piece`] of the keys of the catalogue's objects that have one, 8 bytes each, in the order they came.
pub const PICTURES: &str = "pictures";
/// Administrators. [`Get`], its id an object's key; answers a [`Piece`] of its photo.
pub const PICTURE_GET: &str = "picture.get";
/// Administrators. Nothing asked; answers a list of [`Admin`].
pub const ADMINS: &str = "admins";
/// Administrators. [`SetAdmin`]; answers the new list. Nobody takes their own right away.
pub const ADMIN_SET: &str = "admin.set";
/// Administrators. Nothing asked: alone in an instance, to draw. Answered by [`Push::Inside`].
pub const EDIT: &str = "edit";
/// [`Buy`].
pub const BUY: &str = "buy";
/// [`Id`] of a home for sale: a look around it, alone.
pub const VISIT: &str = "visit";
/// [`Id`] of a home one has the keys of, or where someone of the group who has them is now.
pub const ENTER: &str = "enter";
/// Nothing asked: back in front of the door.
pub const LEAVE: &str = "leave";
/// The owner's. [`Key`]: a double of the keys for a character. Theirs from then on, like the
/// owner's, but for giving others.
pub const KEY_GIVE: &str = "key.give";
/// The owner's. [`Key`]: the double is taken back; who is inside with it goes out.
pub const KEY_TAKE: &str = "key.take";
/// [`Id`] of a home one stands in front of and has no keys of. Those inside who have them are told
/// by [`Push::Rings`].
pub const RING: &str = "ring";
/// [`Answer`] to someone who rings where one is.
pub const ANSWER: &str = "answer";

/// The most bytes of a plan or a photo in one piece, before base64.
pub const PIECE: usize = 1_500;
pub const MOST_PHOTO: usize = 160 << 10;
/// The photo of an object of the catalogue.
pub const MOST_PICTURE: usize = 32 << 10;
pub const MOST_NAME: usize = 40;
pub const MOST_ABOUT: usize = 400;
pub const PRICES: std::ops::RangeInclusive<i64> = 0..=50_000_000;
/// Where every interior is, clear of the game's map: the middle of its plan, on the floor.
pub const VOID: [f32; 3] = [22_000.0, 0.0, 300.0];
/// Doubles of one home's keys.
pub const MOST_KEYS: usize = 10;
/// Whoever rings is answered within this, or nobody opens.
pub const RINGS_MS: u64 = 30_000;
/// How near its door one must be to buy, visit, enter or ring.
pub const DOOR_M: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub admin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Id {
    pub id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellCard {
    pub id: i64,
    pub name: String,
    /// Goes up each time it is saved.
    pub rev: i64,
    /// Homes that have it.
    pub homes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Get {
    pub id: i64,
    /// From this byte on.
    pub at: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub at: usize,
    /// How long all of it is.
    pub of: usize,
    /// In base64.
    pub data: String,
    /// Of the shell or the photo: another one than the last piece's, start again.
    pub rev: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// A plan, as JSON; `id` 0 is a new shell.
    Shell { id: i64, name: String },
    /// A JPEG of a home.
    Photo { home: i64 },
    /// A JPEG of an object of the catalogue. `made`: a number for the way they are taken; one made
    /// a later way takes the place of one made before, never the other way round.
    Picture { key: u64, made: i64 },
}

/// A piece of what is being sent. The first is at 0, and drops one left unfinished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Put {
    pub what: What,
    pub at: usize,
    pub of: usize,
    pub data: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    /// How much of it the server has.
    pub at: usize,
    /// The shell's or the home's, once all of it is there and kept.
    pub id: Option<i64>,
}

/// A home as an administrator sets it; `id` 0 is a new one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeEdit {
    pub id: i64,
    pub shell: i64,
    /// x, y, z of the point on the ground, and the heading in radians one leaves with.
    pub door: [f32; 4],
    pub name: String,
    pub about: String,
    pub price: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buy {
    pub home: i64,
    /// By card, else in cash.
    pub card: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    pub home: i64,
    /// A character's name.
    pub who: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// As in [`Push::Rings`].
    pub who: u16,
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Admin {
    pub login: String,
    /// The character they play now.
    pub playing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetAdmin {
    /// A login, or the name of a character in the world.
    pub who: String,
    pub on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    /// For sale.
    Free,
    Me,
    /// One may go in: with a double of the keys ([`Home::key`]), or someone of the group is in it.
    Friend,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Home {
    pub id: i64,
    pub shell: i64,
    pub door: [f32; 4],
    pub name: String,
    pub about: String,
    pub price: i64,
    pub owner: Owner,
    /// Of its photo; 0: none.
    pub photo: i64,
    /// One has a double of its keys.
    #[serde(default)]
    pub key: bool,
    /// Who has one, for the owner alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum As {
    /// Drawing: the plan is the game's own.
    Editor,
    Visitor,
    Owner,
    Guest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Push {
    /// All of them, when one changed.
    Homes(Vec<Home>),
    /// The player goes in: `shell` 0 while drawing.
    Inside { home: i64, shell: i64, rev: i64, as_: As },
    /// The player is back outside, at `at`.
    Outside { at: [f32; 4] },
    /// Whether the player is an administrator changed.
    Admin(bool),
    /// Someone rings at the home the player is in, and may be let in by [`ANSWER`].
    Rings { who: u16, name: String },
    /// They no longer wait: let in, refused, or gone.
    RangOff { who: u16 },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_fits_a_call() {
        let data = "A".repeat(PIECE.div_ceil(3) * 4);
        let what = What::Shell { id: i64::MIN, name: "é".repeat(MOST_NAME) };
        let put = Put { what, at: usize::MAX, of: usize::MAX, data };
        // `seventh_proto::phone::MOST_CALL`.
        assert!(serde_json::to_vec(&put).unwrap().len() < 3_000);
    }

    #[test]
    fn a_home_from_before_keys_is_read() {
        let old = r#"{"id":1,"shell":2,"door":[0,0,0,0],"name":"a","about":"","price":3,"owner":"me","photo":0}"#;
        let h: Home = serde_json::from_str(old).unwrap();
        assert!(!h.key && h.keys.is_empty());
        assert!(!serde_json::to_string(&h).unwrap().contains("keys"));
    }

    #[test]
    fn a_push_is_read_as_it_was_written() {
        for p in [
            Push::Homes(vec![]),
            Push::Inside { home: 3, shell: 1, rev: 2, as_: As::Visitor },
            Push::Outside { at: [1.0, 2.0, 3.0, 0.5] },
            Push::Admin(true),
            Push::Rings { who: 7, name: "Zoé".into() },
            Push::RangOff { who: 7 },
        ] {
            assert_eq!(serde_json::from_str::<Push>(&serde_json::to_string(&p).unwrap()).unwrap(), p);
        }
    }
}
