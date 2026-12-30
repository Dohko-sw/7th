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
/// [`Lease`]: rented at its door, or for longer.
pub const RENT: &str = "rent";
/// [`Id`] of a home one has the keys of, or where someone of the group who has them is now.
pub const ENTER: &str = "enter";
/// Nothing asked: back in front of the door.
pub const LEAVE: &str = "leave";
/// [`Lock`]: for who has the keys, at the door or inside. Not locked, anyone goes in.
pub const LOCK: &str = "lock";
/// [`Bolt`]: doors of the world on the grounds of a home, for who lives there or is of the group
/// whose base it is.
pub const BOLT: &str = "door.lock";
/// The owner's. [`Key`]: a double of the keys for a character. Theirs from then on, like the
/// owner's, but for giving others.
pub const KEY_GIVE: &str = "key.give";
/// The owner's. [`Key`]: the double is taken back; who is inside with it goes out.
pub const KEY_TAKE: &str = "key.take";
/// Nothing asked: this game makes guards and wants to be told of them ([`Push::Guards`]).
pub const GUARDS: &str = "guards";
/// [`Post`]: one of the guards this game makes is there, as this entity.
pub const GUARD_IS: &str = "guard.is";
/// [`Post`]: one of them died.
pub const GUARD_DOWN: &str = "guard.down";
/// [`Id`] of a base whose guards have a reason to fight the player.
pub const ALARM: &str = "alarm";
/// [`Id`] of a home one stands in front of and has no keys of. Those inside who have them are told
/// by [`Push::Rings`].
pub const RING: &str = "ring";
/// [`Answer`] to someone who rings where one is.
pub const ANSWER: &str = "answer";
/// [`StashGet`]: what is in the storage of the home one is in; answers a [`StashPage`]. The storage
/// is the home's, whatever the number of its points; in a group's base it is the group's chest. For
/// who has the keys, or the group's right. From then on its changes come as [`Push::Stash`].
pub const STASH: &str = "stash";
/// [`StashPut`]; answers [`Moved`].
pub const STASH_PUT: &str = "stash.put";
/// [`StashTake`]; answers [`Moved`].
pub const STASH_TAKE: &str = "stash.take";

/// [`Id`] of a home with a garage one has the keys of; answers a list of [`Parked`].
pub const GARAGE: &str = "garage";
/// [`ParkIn`]: the vehicle one drives, on the garage's circle, is put away. The game takes it out
/// of the world once it is answered.
pub const GARAGE_IN: &str = "garage.in";
/// [`Pick`]: taken out of the garage, or from the place it stands on; answers [`Fetched`], for the
/// game to make it on the way out or on that place.
pub const GARAGE_OUT: &str = "garage.out";
/// [`Drives`]: the vehicle the game made for it.
pub const GARAGE_IS: &str = "garage.is";
/// Nothing asked: this game shows what stands on the parking places and wants to be told of it
/// ([`Push::Stands`]).
pub const STANDS: &str = "stands";
/// [`Pick`]: given up for good.
pub const GARAGE_DROP: &str = "garage.drop";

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
/// The same for the garage's two places.
pub const GARAGE_M: f32 = 10.0;
/// Corners of a home's grounds, and how far from its door all of it may be.
pub const CORNERS: std::ops::RangeInclusive<usize> = 3..=40;
pub const SITE_M: f32 = 300.0;
/// A door this near to the line of the grounds is on them.
const BY_ZONE_M: f32 = 2.5;
/// How near to a door of the world its key is turned: the server is a little behind.
pub const BOLT_M: f32 = 8.0;
/// The doors of one home whose lock is remembered, and those of one turn of the key.
pub const BOLTS: usize = 64;
pub const LEAVES: std::ops::RangeInclusive<usize> = 1..=4;
/// Those an administrator picks for a home or a base.
pub const MOST_DOORS: usize = 24;
/// The interior of a home that has none of ours: it is a house of the game's own map.
pub const NO_SHELL: i64 = 0;
/// Parking places of one home.
pub const MOST_SPOTS: usize = 8;
/// Vehicles in one garage.
pub const MOST_PARKED: usize = 50;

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

/// What the reputation of a group is called, from the lowest up.
pub const TIERS: [&str; 7] = ["Inconnus", "Remarqués", "Connus", "Respectés", "Redoutés", "Influents", "Légendes"];

fn first() -> u8 {
    1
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
    /// For groups to buy; None, as from a game that knows no bases: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<bool>,
    /// The tier of [`TIERS`] a group must have reached to buy it, from 1. None: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<u8>,
    /// None: as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<Site>,
    /// What a day of rent is, 0 when it is not for rent; and whether it is for sale too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rent: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sale: Option<bool>,
}

/// What a home has outside, in the world: all of it on the ground, each heading in radians.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Site {
    /// The corners of its grounds, one after the other; empty: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zone: Vec<[f32; 3]>,
    /// Where one drives to put a vehicle away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garage: Option<[f32; 4]>,
    /// The middle of where one comes out, and which way it points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<[f32; 4]>,
    /// The middle of each parking place, and which way a vehicle on it points. What is left there
    /// stays in the world, locked, for everyone to see ([`Push::Stands`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spots: Vec<[f32; 4]>,
    /// The doors of the world that are locked as long as it is somebody's, until they are opened.
    /// Every other one on the grounds is as they leave it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<Leaf>,
}

impl Site {
    /// Why it cannot be that of a home with this door.
    pub fn check(&self, door: [f32; 4]) -> Result<(), String> {
        let places: Vec<[f32; 4]> = [self.garage, self.exit].into_iter().flatten().chain(self.spots.iter().copied()).collect();
        let all = self.zone.iter().copied().chain(places.iter().map(|p| [p[0], p[1], p[2]]));
        let far = |p: [f32; 3]| !((p[0] - door[0]).hypot(p[1] - door[1]) <= SITE_M && (p[2] - door[2]).abs() <= SITE_M);
        if all.into_iter().any(far) || places.iter().any(|p| !p[3].is_finite()) {
            return Err(format!("tout doit être à moins de {SITE_M} m de la porte"));
        }
        if !self.zone.is_empty() && !CORNERS.contains(&self.zone.len()) {
            return Err(format!("la zone a de {} à {} points", CORNERS.start(), CORNERS.end()));
        }
        if self.garage.is_some() != self.exit.is_some() {
            return Err("il faut le garage et sa sortie, ou aucun des deux".into());
        }
        if self.spots.len() > MOST_SPOTS {
            return Err(format!("{MOST_SPOTS} places de parking au plus"));
        }
        if self.doors.len() > MOST_DOORS {
            return Err(format!("{MOST_DOORS} portes à clé au plus"));
        }
        if self.doors.iter().any(|d| !self.has_door(d.at)) {
            return Err("une porte à clé n'est plus dans la zone".into());
        }
        Ok(())
    }

    /// Whether a door of the world is on these grounds: their line is drawn along the walls the
    /// doors are in.
    pub fn has_door(&self, at: [f32; 3]) -> bool {
        let n = self.zone.len();
        let by = (0..n).any(|i| {
            let (a, b) = (self.zone[i], self.zone[(i + 1) % n]);
            let (d, q) = ([b[0] - a[0], b[1] - a[1]], [at[0] - a[0], at[1] - a[1]]);
            let along = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(0.01)).clamp(0.0, 1.0);
            (q[0] - d[0] * along).hypot(q[1] - d[1] * along) < BY_ZONE_M
        });
        n > 2 && (self.holds(at) || by)
    }

    /// Whether a place is over its grounds.
    pub fn holds(&self, at: [f32; 3]) -> bool {
        let mut inside = false;
        for (i, a) in self.zone.iter().enumerate() {
            let b = self.zone[(i + 1) % self.zone.len()];
            if (a[1] > at[1]) != (b[1] > at[1]) && at[0] < a[0] + (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) {
                inside = !inside;
            }
        }
        inside
    }
}

/// A vehicle put away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parked {
    pub id: i64,
    #[serde(with = "crate::plan::key")]
    pub model: u64,
    /// The character who put it there.
    pub by: String,
    /// In the world now.
    pub out: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkIn {
    pub home: i64,
    /// As the server numbers it.
    pub net: u16,
    /// On this one of [`Site::spots`], to stay there; else in the garage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot: Option<u8>,
}

/// A vehicle that stands on a parking place, for every game to show: still, locked and unharmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stand {
    pub home: i64,
    pub spot: u8,
    /// [`Parked::id`].
    pub car: i64,
    #[serde(with = "crate::plan::key")]
    pub model: u64,
    pub look: u32,
    /// As in [`Fetched`].
    pub state: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub home: i64,
    /// [`Parked::id`].
    pub car: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fetched {
    pub car: i64,
    #[serde(with = "crate::plan::key")]
    pub model: u64,
    /// As in `seventh_proto::Model`.
    pub look: u32,
    /// `seventh_proto::condition::Condition`, in base64.
    pub state: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drives {
    pub car: i64,
    pub net: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buy {
    pub home: i64,
    /// By card, else in cash.
    pub card: bool,
}

/// [`crate::estate::TERMS`] says how many days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    pub home: i64,
    pub days: i64,
    pub card: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    pub home: i64,
    pub on: bool,
}

/// One turn of the key: a door, or the two leaves of one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bolt {
    pub home: i64,
    pub doors: Vec<Leaf>,
    pub on: bool,
}

/// A door of the world, by the game's own name for it: the same for every player.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Leaf {
    pub id: u64,
    pub at: [f32; 3],
}

/// One whose lock was turned: the others are as the game has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bolted {
    pub id: u64,
    pub on: bool,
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

/// Entries of a storage in one answer: as large as a [`Piece`].
pub const STASH_PAGE: usize = 60;
/// Of one thing in one storage: nobody gets there, and sums stay whole numbers.
pub const MOST_PILED: i64 = 1_000_000_000;

/// The next [`STASH_PAGE`] entries, after these: the items by their hash, then the weapons by id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashGet {
    pub item: i64,
    pub weapon: i64,
}

impl StashGet {
    pub const START: StashGet = StashGet { item: -1, weapon: 0 };
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashPage {
    pub home: i64,
    /// One may take, not only lay in.
    pub take: bool,
    /// An item and how many.
    pub items: Vec<(u32, i64)>,
    pub weapons: Vec<Laid>,
    /// There may be others after these.
    pub more: bool,
}

/// A weapon in a storage: its id there, which one, its rounds.
pub type Laid = (i64, u32, Option<u16>);

/// Out of what the server knows the character has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StashPut {
    /// `bare`: its rounds stay with another weapon that takes the same.
    Weapon {
        weapon: u32,
        #[serde(default)]
        bare: bool,
    },
    Item { item: u32, n: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StashTake {
    /// By its id there. One the character has already: its rounds alone.
    Weapon { id: i64 },
    Item { item: u32, n: u32 },
}

/// What an exchange did. The first three are for the body to follow, under the names the phone's
/// chest gives them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// The weapon laid in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub got: Option<GotWeapon>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<HasNow>,
    pub now: StashNow,
}

/// With its rounds in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GotWeapon {
    pub weapon: u32,
    pub rounds: Option<u16>,
}

/// What the character has of an item now, 0 for none, and the place it had in the inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HasNow {
    pub item: u32,
    pub slot: u32,
    pub n: u32,
}

/// What changed in a storage: said as it is now, never by how much, so that twice is once.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StashNow {
    /// 0: none left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<(u32, i64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapons: Vec<Laid>,
    /// Weapons that are no longer there, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<i64>,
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
    /// A group's to buy, from the phone; and the group it is the base of.
    #[serde(default)]
    pub base: bool,
    /// The tier of [`TIERS`] it takes, from 1.
    #[serde(default = "first")]
    pub tier: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// That group is the player's, and lets them in.
    #[serde(default)]
    pub mine: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<Site>,
    /// Its door is not locked: anyone goes in.
    #[serde(default)]
    pub unlocked: bool,
    /// The doors of the world on its grounds that were locked, or opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<Bolted>,
    /// The player locks and opens those.
    #[serde(default)]
    pub bolts: bool,
    /// What a day of rent is; 0: it is not for rent.
    #[serde(default)]
    pub rent: i64,
    /// It is not for sale: rented, or nothing.
    #[serde(default)]
    pub rent_only: bool,
    /// Whoever lives there rents it.
    #[serde(default)]
    pub rented: bool,
}

impl Home {
    /// A house of the game's own map: one walks in.
    pub fn is_world(&self) -> bool {
        self.shell == NO_SHELL
    }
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
    /// Someone else changed the storage of the home one is in, for who asked for it ([`STASH`]).
    Stash { home: i64, now: StashNow },
    /// The guards of the bases close by, all of them, when something of it changed; for who asked
    /// for them ([`GUARDS`]).
    Guards(Vec<Watch>),
    /// What stands on the parking places, all of it, when something changed; for who asked for it
    /// ([`STANDS`]).
    Stands(Vec<Stand>),
}

/// The guards of one base ([`crate::guards`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watch {
    pub home: i64,
    /// The group's, from 1.
    pub tier: u8,
    /// The player has no business there.
    pub foe: bool,
    /// They fight whom they do not know.
    pub alarm: bool,
    pub men: Vec<Man>,
}

/// One of them, as many as there are posts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Man {
    /// This game makes them.
    pub mine: bool,
    /// As the server numbers them; 0: not here, or not shared.
    pub net: u16,
    pub dead: bool,
}

/// One of the guards this game makes: which entity it is ([`GUARD_IS`]), or that it died
/// ([`GUARD_DOWN`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub home: i64,
    pub slot: u8,
    pub net: u16,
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
    fn a_page_of_a_storage_is_no_larger_than_a_piece() {
        let half = STASH_PAGE / 2;
        let page = StashPage {
            home: i64::MAX,
            take: false,
            items: vec![(u32::MAX, MOST_PILED); half],
            weapons: vec![(9_999_999_999, u32::MAX, Some(u16::MAX)); half],
            more: false,
        };
        assert!(json_len(&page) < PIECE.div_ceil(3) * 4, "{}", json_len(&page));
    }

    fn json_len(v: &impl Serialize) -> usize {
        serde_json::to_vec(v).unwrap().len()
    }

    #[test]
    fn what_goes_in_and_out_is_told_apart() {
        for (said, meant) in [
            (r#"{"weapon":5}"#, StashPut::Weapon { weapon: 5, bare: false }),
            (r#"{"weapon":5,"bare":true}"#, StashPut::Weapon { weapon: 5, bare: true }),
            (r#"{"item":5,"n":2}"#, StashPut::Item { item: 5, n: 2 }),
        ] {
            assert_eq!(serde_json::from_str::<StashPut>(said).unwrap(), meant);
        }
        assert_eq!(serde_json::from_str::<StashTake>(r#"{"id":4}"#).unwrap(), StashTake::Weapon { id: 4 });
        assert_eq!(serde_json::from_str::<StashTake>(r#"{"item":4,"n":1}"#).unwrap(), StashTake::Item { item: 4, n: 1 });
        for bad in [r#"{"item":4,"n":-1}"#, r#"{"item":4}"#, r#"{"item":4,"n":1.5}"#, r#"{}"#] {
            assert!(serde_json::from_str::<StashTake>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_home_from_before_keys_is_read() {
        let old = r#"{"id":1,"shell":2,"door":[0,0,0,0],"name":"a","about":"","price":3,"owner":"me","photo":0}"#;
        let h: Home = serde_json::from_str(old).unwrap();
        assert!(!h.key && h.keys.is_empty());
        let again = serde_json::to_string(&h).unwrap();
        assert!(h.site.is_none() && !again.contains("keys") && !again.contains("site"));
    }

    #[test]
    fn a_site_is_near_its_door_and_whole() {
        let door = [100.0, 50.0, 5.0, 0.0];
        let square = vec![[90.0, 40.0, 5.0], [130.0, 40.0, 5.0], [130.0, 80.0, 5.0], [90.0, 80.0, 5.0]];
        let s = Site { zone: square.clone(), garage: Some([120.0, 60.0, 5.0, 0.0]), exit: Some([125.0, 60.0, 5.0, 1.0]), spots: vec![], doors: vec![] };
        assert_eq!((s.check(door), Site::default().check(door)), (Ok(()), Ok(())));
        assert!(s.holds([100.0, 50.0, 9.0]) && !s.holds([80.0, 50.0, 5.0]) && !Site::default().holds([0.0; 3]));
        assert!(s.has_door([100.0, 50.0, 9.0]) && s.has_door([88.5, 50.0, 5.0]) && s.has_door([110.0, 81.5, 5.0]));
        assert!(!s.has_door([80.0, 50.0, 5.0]) && !s.has_door([131.0, 95.0, 5.0]) && !Site::default().has_door([0.0; 3]));
        assert!(Site { exit: None, ..s.clone() }.check(door).is_err(), "no way out");
        assert!(Site { zone: square[..2].to_vec(), ..s.clone() }.check(door).is_err());
        for bad in [f32::NAN, 9_000.0] {
            assert!(Site { zone: vec![[bad, 0.0, 0.0]; 4], ..s.clone() }.check(door).is_err());
            assert!(Site { garage: Some([bad, 0.0, 0.0, 0.0]), ..s.clone() }.check(door).is_err());
        }
        assert!(Site { garage: Some([120.0, 60.0, 5.0, f32::INFINITY]), ..s.clone() }.check(door).is_err());
        // Parking places: as near, and not too many.
        let spots = |n: usize, at: [f32; 4]| Site { spots: vec![at; n], ..s.clone() }.check(door);
        assert!(spots(MOST_SPOTS, [118.0, 62.0, 5.0, 1.0]).is_ok() && spots(MOST_SPOTS + 1, [118.0, 62.0, 5.0, 1.0]).is_err());
        assert!(spots(1, [f32::NAN, 0.0, 0.0, 0.0]).is_err() && spots(1, [118.0, 62.0, 5.0, f32::NAN]).is_err());
        assert!(!serde_json::to_string(&s).unwrap().contains("spots"), "as it was for a game from before");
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
            Push::Stash { home: 3, now: StashNow { items: vec![(5, 0)], weapons: vec![(1, 2, None)], gone: vec![9] } },
        ] {
            assert_eq!(serde_json::from_str::<Push>(&serde_json::to_string(&p).unwrap()).unwrap(), p);
        }
    }
}
