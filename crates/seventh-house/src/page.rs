//! What the homes' page (`home/`, shown full window by `larp_phone`) and the client say. The same
//! types in TypeScript are in `home/src/messages.ts`: change both together.
//!
//! The page: `{"n": 3, "route": "save", "data": {..}}` ([`Said`]), `n` from 1 when it waits for an
//! answer, else 0. The client: `{"n": 3, "answer": ..}` or `{"n": 3, "error": "why"}` ([`Answer`]),
//! and `{"push": "editor", ..}` ([`Push`]) when there is something new to show. What an error says
//! is for the player, in French. Every length is in centimetres and every angle in degrees, as in
//! the plan; a model's key is 16 hexadecimal digits; a finish is its number in the plan.
//!
//! What waits for an answer: `save` ([`Saved`]), and with `null` for an answer `shell.open`,
//! `shell.new`, `shell.rename`, `shell.delete`, `shell.place`, `home.photo`, `home.save`,
//! `home.delete`, `home.visit`, `home.enter`, `home.buy`, `home.ring`, `home.key`, `stash.put`,
//! `stash.take`, `admin.set`, `site.new`, `site.open`, `garage.out`, `garage.drop`, `arena.new`,
//! `arena.open`, `arena.save`, `arena.delete`, `track.new`, `track.open`, `track.save`, `track.delete`,
//! `drops.save`. The lists that change are pushed again.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalogue::{Category, Place};
use crate::hollow::Layer;
use crate::edit::body::Size;
use crate::food::{Look, Lot};
use crate::plan::{key, Flight, Hole};
use crate::block::{Block, BlockSays, BAYS};
use crate::ready::{Kind, Model, MODELS};
use crate::edit::{ArenaView, DropsView, ThingsView, TrackView, YardDo, YardView};
use crate::heist::Arena;
use crate::manage;
use crate::race::Track;
use crate::talk::{Admin, Owner, ShellCard};
use crate::uses::{LOOKS, USES, Use};

/// A message of the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Said {
    #[serde(default)]
    pub n: u32,
    #[serde(flatten)]
    pub what: FromPage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "route", content = "data")]
pub enum FromPage {
    /// It is there: say again all it needs.
    #[serde(rename = "ui.ready")]
    Ready {},
    /// Which parts of the window are the page's (left, top, width, height, in pixels), and whether
    /// what is typed is for one of its fields. `larp_phone::Phone` keeps them (`wants`, `typing`).
    #[serde(rename = "ui.areas")]
    Areas { areas: Vec<[i32; 4]>, typing: bool },
    /// Something went wrong in the page, for the log.
    #[serde(rename = "ui.error")]
    Wrong { text: String },
    /// The player shuts what is shown (all but the editor, which says [`FromPage::Leave`]).
    #[serde(rename = "ui.close")]
    Close {},

    /// For the editor: [`crate::edit::Editor::command`].
    #[serde(rename = "do")]
    Do(Do),
    /// Keep the interior under this name.
    #[serde(rename = "save")]
    Save { name: String },
    /// The photos of these objects of the catalogue, those the page shows now: [`Push::Pictures`]
    /// brings the ones there are.
    #[serde(rename = "pictures")]
    Pictures {
        #[serde(with = "keys")]
        keys: Vec<u64>,
    },
    /// Starts photographing the objects that have no photo yet, or stops ([`Push::Studio`]).
    #[serde(rename = "studio")]
    Studio { on: bool },
    /// Out of the editor; what is not saved is lost, and the player was told so.
    #[serde(rename = "leave")]
    Leave {},

    /// To the list of interiors, or of administrators.
    #[serde(rename = "shells")]
    Shells {},
    #[serde(rename = "admins")]
    Admins {},
    /// Draws a new interior; `ready`: on this ready-made one ([`crate::ready::MODELS`]).
    #[serde(rename = "shell.new")]
    ShellNew { #[serde(default)] ready: Option<String> },
    /// Draws on this one.
    #[serde(rename = "shell.open")]
    ShellOpen { id: i64 },
    #[serde(rename = "shell.rename")]
    ShellRename { id: i64, name: String },
    #[serde(rename = "shell.delete")]
    ShellDelete { id: i64 },
    /// A new home with this interior, its door where the administrator stands: the client answers
    /// and shows `home_edit`.
    #[serde(rename = "shell.place")]
    ShellPlace { id: i64 },

    /// Takes the photo of the home being set: the page hides itself, the client films, then pushes
    /// [`Push::Photo`].
    #[serde(rename = "home.photo")]
    HomePhoto {},
    /// The home as the form says; `id` 0 is a new one. The client adds the door: where the
    /// administrator stands when `here` (always for a new one), else the one it has.
    #[serde(rename = "home.save")]
    HomeSave { id: i64, shell: i64, name: String, about: String, price: i64, here: bool, #[serde(default)] base: bool, #[serde(default)] tier: Option<u8>, #[serde(default)] rent: Option<i64>, #[serde(default)] sale: Option<bool>, #[serde(default)] block: Option<Block> },
    #[serde(rename = "home.delete")]
    HomeDelete { id: i64 },
    /// From a home's card, by an administrator: shows `home_edit`.
    #[serde(rename = "home.edit")]
    HomeEdit { id: i64 },
    #[serde(rename = "home.visit")]
    HomeVisit { id: i64 },
    #[serde(rename = "home.enter")]
    HomeEnter { id: i64 },
    /// The player confirmed.
    #[serde(rename = "home.buy")]
    HomeBuy { id: i64, card: bool },
    #[serde(rename = "home.rent")]
    HomeRent { id: i64, days: i64, card: bool },
    #[serde(rename = "home.ring")]
    HomeRing { id: i64 },
    /// A double of the keys given to a character, or taken back.
    #[serde(rename = "home.key")]
    HomeKey { id: i64, who: String, give: bool },
    /// The door locked, or left open to everyone.
    #[serde(rename = "home.lock")]
    HomeLock { id: i64, on: bool },

    /// From a building's card: that of the player's own flat there, with its keys.
    #[serde(rename = "home.card")]
    HomeCard { id: i64 },
    /// From a building's card: the phone opens on its offers.
    #[serde(rename = "block.phone")]
    BlockPhone { id: i64 },

    /// To the list of all that is placed.
    #[serde(rename = "bases")]
    Bases {},
    /// The homes whose photo there is room for now.
    #[serde(rename = "place.photos")]
    PlacePhotos { ids: Vec<i64> },
    /// Takes one from where the administrator stands; it is sent with the card.
    #[serde(rename = "place.photo")]
    PlacePhoto { id: i64 },
    /// `ready`: the key of an interior that is there at once, to be its own; `photo`: with the one
    /// just taken.
    #[serde(rename = "place.save")]
    PlaceSave { change: manage::Change, #[serde(default)] ready: Option<String>, #[serde(default)] photo: bool },
    /// An interior seen from above: answered with a [`crate::manage::Room`].
    #[serde(rename = "place.room")]
    PlaceRoom { id: i64 },
    /// In it, as a visitor ([`crate::manage::See`]); or to its door.
    #[serde(rename = "place.see")]
    PlaceSee { id: i64, #[serde(default)] shell: Option<i64> },
    #[serde(rename = "place.go")]
    PlaceGo { id: i64 },
    /// Draws a new base around where the administrator stands, or one there is.
    #[serde(rename = "site.new")]
    SiteNew { #[serde(default)] shell: Option<i64>, #[serde(default)] house: bool, #[serde(default)] block: bool },
    #[serde(rename = "site.open")]
    SiteOpen { id: i64 },
    /// For what is drawn outside: [`crate::edit::Yard::command`]. `home.save` keeps it, `home.photo`
    /// takes the picture as the camera is.
    #[serde(rename = "site.do")]
    SiteDo(YardDo),
    #[serde(rename = "site.leave")]
    SiteLeave {},

    /// To the list of the maps of the activities.
    #[serde(rename = "arenas")]
    Arenas {},
    /// Draws a new map around where the administrator stands, or one there is: with `site.do` and
    /// `site.leave`, as the outside of a base.
    #[serde(rename = "arena.new")]
    ArenaNew {},
    #[serde(rename = "arena.open")]
    ArenaOpen { id: i64 },
    /// Keeps the map being drawn; `lasts` in seconds. The list is shown again.
    #[serde(rename = "arena.save")]
    ArenaSave { name: String, money: i64, lasts: u32 },
    #[serde(rename = "arena.delete")]
    ArenaDelete { id: i64 },

    /// To the list of the tracks; and one drawn, kept or deleted, as the maps.
    #[serde(rename = "tracks")]
    Tracks {},
    #[serde(rename = "track.new")]
    TrackNew {},
    #[serde(rename = "track.open")]
    TrackOpen { id: i64 },
    #[serde(rename = "track.save")]
    TrackSave { name: String, laps: u8, prize: i64 },
    #[serde(rename = "track.delete")]
    TrackDelete { id: i64 },

    /// To place the drop points of the deliveries over the world, with `site.do` and `site.leave`.
    /// They are kept as they are placed; now, for an answer; and the view goes there, in metres.
    #[serde(rename = "drops")]
    Drops {},
    #[serde(rename = "drops.save")]
    DropsSave {},
    #[serde(rename = "drops.go")]
    DropsGo { x: f32, y: f32 },

    /// Keeps what was laid around Jason and Lucia.
    #[serde(rename = "things.save")]
    ThingsSave {},

    /// From the tablet of a group: a question of the phone's lane, answered as the phone is.
    #[serde(rename = "tab")]
    Tab { route: String, #[serde(default)] data: Value },

    /// A vehicle of the garage shown, by its number there.
    #[serde(rename = "garage.out")]
    GarageOut { id: i64 },
    #[serde(rename = "garage.drop")]
    GarageDrop { id: i64 },
    /// Lays something in the storage: a weapon by its hash, or a number of an item
    /// ([`crate::talk::StashPut`]).
    #[serde(rename = "stash.put")]
    StashPut {
        #[serde(flatten)]
        what: Value,
    },
    /// Takes something from it ([`crate::talk::StashTake`]).
    #[serde(rename = "stash.take")]
    StashTake {
        #[serde(flatten)]
        what: Value,
    },
    /// At the fridge that is open ([`crate::food`]): out of the bag, and into it.
    #[serde(rename = "fridge.put")]
    FridgePut { item: u32, n: u32 },
    #[serde(rename = "fridge.take")]
    FridgeTake { item: u32, n: u32 },
    /// One of it, eaten or drunk at once.
    #[serde(rename = "fridge.eat")]
    FridgeEat { item: u32 },
    #[serde(rename = "fridge.buy")]
    FridgeBuy { basket: Vec<Lot>, card: bool },
    /// Answered once it is cooked.
    #[serde(rename = "fridge.cook")]
    FridgeCook { foods: Vec<u32> },
    /// Loot laid in the storage or the boot that is open, or taken: so many of a kind, or all that fits.
    #[serde(rename = "loot.move")]
    LootMove { what: crate::loot::Loot, n: u32, take: bool },
    #[serde(rename = "loot.pour")]
    LootPour { take: bool },
    /// The bag off one's back into what is open; one of those there on one's back; what is in one
    /// of those, loose there ([`crate::sack`]).
    #[serde(rename = "loot.lay")]
    LootLay {},
    #[serde(rename = "loot.wear")]
    LootWear { id: i64 },
    #[serde(rename = "loot.empty")]
    LootEmpty { id: i64 },

    /// A login, or the name of a character in the world.
    #[serde(rename = "admin.set")]
    AdminSet { who: String, on: bool },
}

/// The client's word on a message that waited for one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    Done { n: u32, answer: Value },
    Refused { n: u32, error: String },
}

/// What `save` is answered with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Nothing on the screen.
    None,
    Editor,
    Shells,
    HomeEdit,
    Card,
    /// The door of a building where flats are sold.
    Block,
    Admins,
    Bases,
    /// The outside of a base, drawn over the world: the pointer is the editor's as for [`Mode::Editor`].
    Site,
    Garage,
    Stash,
    /// The fridge of the home, or its oven.
    Fridge,
    /// The maps of the activities, and one drawn over the world.
    Arenas,
    Arena,
    /// The tracks of the races, and one drawn over the world.
    Tracks,
    Track,
    /// The drop points of the deliveries.
    Drops,
    /// What lies around Jason and Lucia.
    Things,
    /// The tablet of a group that has a base.
    Tablet,
}

impl Mode {
    /// The player draws on the picture.
    pub fn draws(self) -> bool {
        matches!(self, Mode::Editor | Mode::Site | Mode::Arena | Mode::Track | Mode::Drops | Mode::Things)
    }
}

/// An object that can lie around Jason and Lucia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThingSays {
    pub name: String,
    pub sort: crate::deal::Sort,
}

impl ThingSays {
    pub fn all() -> Vec<ThingSays> {
        crate::deal::OBJECTS.iter().map(|o| ThingSays { name: o.name.into(), sort: o.sort }).collect()
    }
}

/// The storage of the home one is in, and what is on the player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StashView {
    /// The home's.
    pub name: String,
    /// One may take, not only lay in.
    pub take: bool,
    /// All of it is there; else more comes.
    pub whole: bool,
    pub me: Vec<Good>,
    pub there: Vec<Good>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Good {
    /// Of a stored weapon, else 0.
    pub id: i64,
    pub hash: u32,
    pub weapon: bool,
    /// `seventh_proto::names::Named::kind`.
    pub kind: String,
    pub name: String,
    pub n: i64,
    /// For each; none: it takes none, or is no weapon.
    pub rounds: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<Photo>,
}

/// The fridge of the home one is in, and the food on the player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FridgeView {
    /// Opened at the oven.
    pub cooks: bool,
    /// One may put in, order and cook; take for one's bag. Else one may only eat.
    pub fills: bool,
    pub takes: bool,
    /// Pieces that still go in, of so many.
    pub room: u32,
    pub most: u32,
    pub cook_ms: u64,
    pub foods: Vec<FoodSays>,
    pub me: Vec<FoodSays>,
    /// What can be ordered.
    pub sold: Vec<FoodSays>,
    pub cash: i64,
    /// None: the bank did not say yet.
    pub bank: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoodSays {
    pub id: u32,
    pub name: String,
    pub look: Look,
    pub n: u32,
    pub price: i64,
    /// Given back, in hundredths.
    pub health: u8,
    pub drink: bool,
    /// It can go in the bag.
    pub bag: bool,
}

/// The loot of a storage or of a boot, beside the player's bag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootView {
    pub name: String,
    /// Of a vehicle: there is nothing but loot in it.
    pub boot: bool,
    pub take: bool,
    pub bag: LootSide,
    pub there: LootSide,
    /// The player's own bag; none: nothing on their back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wears: Option<Photo>,
    /// The bags put there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sacks: Vec<LootSack>,
    /// How to carry away what is there, when one vehicle does not take it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootSide {
    pub name: String,
    pub load: Vec<LootGood>,
    /// In grams; 0: there is no bag.
    pub room: i64,
}

/// A bag put there, with what is in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootSack {
    pub id: i64,
    pub name: String,
    pub photo: Option<Photo>,
    pub load: Vec<LootGood>,
}

/// `grams`, `price`: of one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootGood {
    pub what: crate::loot::Loot,
    pub kind: String,
    pub name: String,
    pub n: u32,
    pub grams: i64,
    pub price: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<Photo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "push", rename_all = "snake_case")]
pub enum Push {
    /// What to show. What it shows is pushed before, or just after.
    Mode { mode: Mode },
    /// Once, after `ui.ready`: what one builds and furnishes with ([`Stock::new`]).
    Stock(Stock),
    /// The editor's state, each time it is not the one said last. `name`: of the interior, empty
    /// for a new one; `stores`: what a storage point takes there, in words.
    Editor { name: String, view: Box<View>, #[serde(default)] stores: String },
    /// For the tablet: the group and its members as the phone is told, and that something of the
    /// group changed.
    Party { party: Value },
    Stirs {},
    /// Photos of the catalogue's objects.
    Pictures { pictures: Vec<Picture> },
    /// Of the objects of the catalogue, how many were photographed; `on`: it is at it.
    Studio { on: bool, done: usize, of: usize },
    /// The player wants out (Escape with nothing to let go of): the page shuts its question or its
    /// list, and asks before it leaves an editor with something not saved.
    Leaving {},
    /// The player pressed on the picture: no field keeps the keyboard.
    Blur {},
    Shells { shells: Vec<ShellCard> },
    Home { home: HomeForm },
    /// A photo as a `data:image/jpeg;base64,` address, for `home` or the form; `None`: it failed.
    Photo { home: i64, photo: Option<String> },
    Card { card: Card },
    Block { block: BlockSays },
    /// `me`: the login of the one who looks.
    Admins { me: String, admins: Vec<Admin> },
    /// All that is placed; `None`: not known yet. `old`: the server cannot change them from here.
    /// With them what a garage, a tier and the storage of a base that asks for it are.
    Places { places: Option<Vec<PlaceSays>>, old: bool, bays: Vec<BaySays>, tiers: Vec<String>, stores: Vec<i64> },
    Site { view: YardView },
    Arenas { arenas: Vec<ArenaSays> },
    /// The map to be drawn, then what is drawn of it each time it changes.
    Arena { arena: ArenaSays },
    Drawn { view: ArenaView },
    Tracks { tracks: Vec<TrackSays> },
    /// The track to be drawn, then what is drawn of it each time it changes.
    Track { track: TrackSays },
    Traced { view: TrackView },
    /// The drop points as they are placed, and whether the server has them so.
    Placed { view: DropsView, saved: bool },
    /// The shore of the whole map, in metres, from `[x, y]` to `[x, y]`.
    Chart { coast: Vec<[i32; 4]> },
    /// What can lie around Jason and Lucia, in the order of its numbers; then what does.
    Objects { objects: Vec<ThingSays> },
    Things { view: ThingsView },
    Garage { garage: GarageSays },
    /// What is in the storage and on the player, each time one of them changed.
    Stash { stash: StashView },
    /// What is in the fridge and on the player, each time one of them changed.
    Fridge { fridge: FridgeView },
    /// The loot of what is open, each time it or the bag changed; `None`: none is known of it.
    Loot { loot: Option<LootView> },
    /// A word that goes by itself.
    Told { text: String, good: bool },
}

/// The photo of an object, or that the game does not have the object: it is not to be offered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    #[serde(with = "key")]
    pub key: u64,
    /// A `data:` address; `None`: the game does not have it.
    pub picture: Option<String>,
}

/// The photo of a thing one owns, by its key: [`FromPage::Pictures`] asks for it as for the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Photo(#[serde(with = "key")] pub u64);

mod keys {
    use serde::{Deserialize, Deserializer, Serializer};

    #[derive(serde::Serialize, Deserialize)]
    struct One(#[serde(with = "crate::plan::key")] u64);

    pub fn serialize<S: Serializer>(all: &[u64], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(all.iter().map(|k| One(*k)))
    }

    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Vec<u64>, D::Error> {
        Ok(Vec::<One>::deserialize(d)?.into_iter().map(|k| k.0).collect())
    }
}

/// The form of a home.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeForm {
    pub id: i64,
    pub shell: i64,
    pub name: String,
    pub about: String,
    pub price: i64,
    /// Where its door is, in words ("Ocean Drive").
    pub place: String,
    /// Someone lives there: it is not for deleting.
    pub owned: bool,
    /// For groups to buy.
    pub base: bool,
    /// The tier of reputation it takes, from 1, and what each is called.
    pub tier: u8,
    pub tiers: Vec<String>,
    /// What the storage of a base that asks for each takes, in kilos ([`stores`]).
    #[serde(default)]
    pub stores: Vec<i64>,
    /// For a day, 0 when it is not for rent; and whether it is for sale.
    pub rent: i64,
    pub sale: bool,
    /// Those it can have.
    pub shells: Vec<ShellCard>,
    /// A building where flats are sold, and the garages there are to sell; None: it is none.
    #[serde(default)]
    pub block: Option<Block>,
    #[serde(default)]
    pub bays: Vec<BaySays>,
}

/// What the storage of a base takes at first, in kilos, for each tier it can ask for.
pub fn stores() -> Vec<i64> {
    (1..=crate::talk::TIERS.len() as u8).map(|t| crate::perks::storage(t, 0) / crate::loot::KG).collect()
}

/// A kind of garage ([`crate::block::BAYS`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaySays {
    pub bay: u8,
    pub name: String,
    pub places: usize,
}

impl BaySays {
    pub fn all() -> Vec<BaySays> {
        BAYS.iter().zip(1..).map(|(b, bay)| BaySays { bay, name: b.name.into(), places: b.places }).collect()
    }
}

/// A home as a player sees it at its door.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub id: i64,
    pub name: String,
    pub about: String,
    pub price: i64,
    pub place: String,
    /// For a day; 0: it is not for rent.
    pub rent: i64,
    pub rent_only: bool,
    /// Whoever lives there rents it.
    pub rented: bool,
    /// A house of the map: one walks in.
    pub world: bool,
    pub owner: Owner,
    /// What the player has, on the account and on them.
    pub bank: i64,
    pub cash: i64,
    /// An administrator looks.
    pub admin: bool,
    /// The player has a double of the keys.
    pub key: bool,
    /// For the owner: who has one, and the players close by.
    pub keys: Vec<String>,
    pub near: Vec<String>,
    /// As [`crate::talk::Home`] has them.
    pub base: bool,
    pub group: Option<String>,
    pub mine: bool,
    pub unlocked: bool,
    /// The building it is a flat of; 0: it is not one.
    pub of: i64,
}

/// A line of the list of all that is placed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaceSays {
    #[serde(flatten)]
    pub is: manage::Place,
    /// Where its door is, in words, and how many metres from the administrator.
    pub place: String,
    pub far: i64,
}

/// A map of an activity; `id` 0 is a new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaSays {
    pub id: i64,
    pub name: String,
    pub money: i64,
    /// In seconds.
    pub lasts: u32,
    /// Where it is, in words.
    pub place: String,
    pub loot: usize,
    pub outs: usize,
    /// The names of the activities played on it.
    pub plays: Vec<String>,
}

impl ArenaSays {
    pub fn new(a: &Arena, place: String) -> ArenaSays {
        ArenaSays { id: a.id, name: a.name.clone(), money: a.money, lasts: a.lasts, place, loot: a.loot.len(), outs: a.outs.len(), plays: a.playable().into_iter().filter(|p| p.teams > 0).map(|p| p.name).collect() }
    }
}

/// A track of the races; `id` 0 is a new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackSays {
    pub id: i64,
    pub name: String,
    pub laps: u8,
    pub prize: i64,
    /// Where it starts, in words.
    pub place: String,
    pub closed: bool,
    /// Of a lap, in metres.
    pub long: i32,
    pub gates: usize,
    /// Its way from above: [`Track::shape`].
    pub shape: Vec<[i32; 2]>,
}

impl TrackSays {
    pub fn new(t: &Track, place: String) -> TrackSays {
        let drawn = !t.gates.is_empty();
        TrackSays {
            id: t.id,
            name: t.name.clone(),
            laps: t.laps,
            prize: t.prize,
            place,
            closed: t.closed,
            long: if drawn { t.long().round() as i32 } else { 0 },
            gates: t.gates.len(),
            shape: if drawn { t.shape() } else { vec![] },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GarageSays {
    pub home: i64,
    pub name: String,
    pub cars: Vec<CarSays>,
    pub most: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarSays {
    pub id: i64,
    pub name: String,
    /// Who put it there.
    pub by: String,
    /// In the world now.
    pub out: bool,
}

/// What one builds and furnishes with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    pub categories: Vec<CategorySays>,
    pub objects: Vec<ObjectSays>,
    pub openings: Vec<Style>,
    pub finishes: Vec<Finish>,
    pub uses: Vec<UseSays>,
    pub looks: Vec<LookSays>,
    pub ready: Vec<ReadySays>,
}

/// An interior that is there at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadySays {
    pub key: String,
    pub name: String,
    pub about: String,
    pub kind: Kind,
    pub storeys: usize,
    pub rooms: usize,
    /// How many points open its storage.
    pub stores: usize,
    /// The walls of its ground floor, seen from above: from, to, and how thick.
    pub walls: Vec<[i32; 5]>,
}

/// What a room can be for. `look`: the place of the finishes a new one starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UseSays {
    pub is: Use,
    pub name: String,
    pub look: usize,
}

/// Finishes that go together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookSays {
    pub name: String,
    pub walls: u8,
    pub floor: u8,
    pub ceiling: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CategorySays {
    pub id: Category,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObjectSays {
    #[serde(with = "key")]
    pub key: u64,
    /// The game's name of it, which the page picks a drawing by.
    pub model: String,
    pub name: String,
    pub category: Category,
    pub place: Place,
    /// Wide, deep and high, about, in centimetres.
    pub size: [i32; 3],
    /// What a player can do at it, in one line ([`crate::act::says`]); `None`: nothing.
    pub good_for: Option<String>,
}

/// A door, a window or an arch of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub hole: Hole,
    pub style: u8,
    pub name: String,
    pub wide: i32,
    pub high: i32,
    pub sill: i32,
}

/// A finish, its number the place in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    pub name: String,
    /// Where it is offered.
    pub wall: bool,
    pub floor: bool,
    pub ceiling: bool,
    pub door: bool,
    /// A small picture of it, as a `data:` address.
    pub picture: String,
}

/// The side of a finish's small picture.
const SWATCH: usize = 80;

impl Finish {
    /// From the finish the game shows: where it goes (walls 1, floors 2, ceilings 4, doors 8) and its
    /// picture, `side` rows from the top, four bytes a pixel.
    pub fn new(name: &str, kinds: u8, side: usize, rgba: &[u8]) -> Finish {
        let bytes = SWATCH * SWATCH * 3;
        let mut bmp = b"BM".to_vec();
        for n in [54 + bytes as u32, 0, 54, 40, SWATCH as u32, SWATCH as u32, 1 | 24 << 16, 0, bytes as u32, 0, 0, 0, 0] {
            bmp.extend(n.to_le_bytes());
        }
        // Rows from the bottom, blue first; each pixel is the middle colour of what it covers.
        let part = |i: usize| i * side / SWATCH..((i + 1) * side).div_ceil(SWATCH);
        for y in (0..SWATCH).rev() {
            for x in 0..SWATCH {
                for c in [2, 1, 0] {
                    let all = part(y).flat_map(|v| part(x).map(move |u| (v * side + u) * 4 + c));
                    let (sum, n) = all.filter_map(|i| rgba.get(i)).fold((0u32, 0u32), |(s, n), v| (s + u32::from(*v), n + 1));
                    bmp.push((sum / n.max(1)) as u8);
                }
            }
        }
        let picture = format!("data:image/bmp;base64,{}", crate::base64::encode(&bmp));
        Finish { name: name.into(), wall: kinds & 1 != 0, floor: kinds & 2 != 0, ceiling: kinds & 4 != 0, door: kinds & 8 != 0, picture }
    }
}

/// The styles are those `shape` draws.
const OPENINGS: [(Hole, u8, &str, i32, i32, i32); 18] = [
    (Hole::Door, 0, "Porte simple", 90, 210, 0),
    (Hole::Door, 1, "Porte à panneaux", 90, 210, 0),
    (Hole::Door, 2, "Porte vitrée", 90, 210, 0),
    (Hole::Door, 4, "Porte moderne", 90, 210, 0),
    (Hole::Door, 5, "Porte à six panneaux", 90, 210, 0),
    (Hole::Door, 6, "Porte d'atelier", 90, 215, 0),
    (Hole::Door, 8, "Porte de ferme", 100, 210, 0),
    (Hole::Door, 9, "Porte à jour vertical", 90, 210, 0),
    (Hole::Door, 3, "Double porte", 160, 210, 0),
    (Hole::Door, 7, "Double porte vitrée", 160, 215, 0),
    (Hole::Window, 0, "Fenêtre simple", 120, 120, 90),
    (Hole::Window, 1, "Fenêtre à deux battants", 140, 120, 90),
    (Hole::Window, 2, "Fenêtre à carreaux", 120, 120, 90),
    (Hole::Window, 3, "Fenêtre à petits carreaux", 120, 120, 90),
    (Hole::Window, 1, "Baie vitrée", 240, 200, 10),
    (Hole::Window, 0, "Fenêtre haute", 100, 50, 160),
    (Hole::Arch, 0, "Passage", 120, 210, 0),
    (Hole::Arch, 0, "Grand passage", 240, 210, 0),
];

/// The doors, windows and arches there are.
pub fn openings() -> Vec<Style> {
    let one = |&(hole, style, name, wide, high, sill): &(Hole, u8, &str, i32, i32, i32)| Style { hole, style, name: name.into(), wide, high, sill };
    OPENINGS.iter().map(one).collect()
}

fn ready(m: &Model) -> ReadySays {
    let ground = m.plan(Size::guess_of);
    let walls = ground.walls.iter().map(|w| [w.a[0], w.a[1], w.b[0], w.b[1], w.thick]).collect();
    ReadySays { key: m.key.into(), name: m.name.into(), about: m.about.into(), kind: m.kind, storeys: m.storeys(), rooms: m.rooms(), stores: ground.storages().len(), walls }
}

impl Stock {
    /// `finishes`: each of the plan's, in their order.
    pub fn new(finishes: Vec<Finish>) -> Stock {
        let objects = crate::catalogue::all().iter();
        Stock {
            categories: crate::catalogue::CATEGORIES.iter().map(|c| CategorySays { id: c.0, title: c.2.into() }).collect(),
            objects: objects
                .map(|o| ObjectSays { key: o.key, model: o.model.into(), name: o.name.into(), category: o.category, place: o.place, size: o.size, good_for: crate::act::says(o.key) })
                .collect(),
            openings: openings(),
            finishes,
            uses: USES.iter().map(|u| UseSays { is: u.is, name: u.name.into(), look: u.look }).collect(),
            looks: LOOKS.iter().map(|l| LookSays { name: l.name.into(), walls: l.walls, floor: l.floor, ceiling: l.ceiling }).collect(),
            ready: MODELS.iter().map(|m| ready(m)).collect(),
        }
    }
}

/// What the player has in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Tool {
    Select,
    Wall,
    /// What a room drawn is for; one clicked becomes that.
    Room {
        #[serde(default)]
        is: Use,
    },
    /// The sledgehammer.
    Remove,
    /// Cuts a wall in two where it is clicked: each half and the new corner move by themselves.
    Cut,
    /// `ladder`: a ladder instead, `flight` and `wide` being what an older game shows there.
    Stair {
        flight: Flight,
        wide: i32,
        #[serde(default)]
        ladder: bool,
    },
    /// Where the home's storage is opened.
    Stash,
    /// `leaf`, `frame`: the finishes it comes with; its usual ones without.
    Opening {
        hole: Hole,
        style: u8,
        wide: i32,
        high: i32,
        sill: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        leaf: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        frame: Option<u8>,
    },
    /// `turn`: degrees to the left, for who looks at it.
    Paint {
        on: Face,
        finish: u8,
        #[serde(default)]
        turn: i32,
    },
    /// A hole in the floor one is on, for it to be a mezzanine; a part of that floor in another
    /// finish, turned so much; or a ceiling so much higher.
    Hollow {
        layer: Layer,
        cut: Cut,
        #[serde(default)]
        up: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finish: Option<u8>,
        #[serde(default)]
        turn: i32,
    },
    Item {
        #[serde(with = "key")]
        model: u64,
    },
    /// `power`: 1 to 100.
    Light { colour: [u8; 3], power: u8, reach: i32 },
    Entry,
    /// The eyedropper.
    Pick,
}

/// The form of what is cut out, drawn from a corner to the one across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cut {
    Square,
    /// Its corners are cut.
    Corners,
    /// Its corners are a little round.
    Soft,
    /// As round as it can be.
    Round,
    /// It goes around a corner.
    Bent,
}

/// What is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    /// One side of one wall.
    Wall,
    /// All the walls of a room.
    Walls,
    Floor,
    Ceiling,
    /// A door.
    Leaf,
    /// What goes around a door or a window.
    Frame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Walls {
    Up,
    /// Those that hide the inside are down.
    Cut,
    Down,
}

/// What the page asks of the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Do {
    Tool { tool: Tool },
    Undo,
    Redo,
    /// Of what is selected.
    Delete,
    Duplicate,
    /// Degrees to the left, of what is selected or in hand.
    Turn { by: i32 },
    /// `live`: a slide still held; all of it is one step back.
    Set { set: Set, live: bool },
    /// Of the grid, in centimetres: 50, 25, 10, or 0 for none.
    Grid { step: i32 },
    Walls { walls: Walls },
    Top { on: bool },
    /// To look at the ceiling, from under it.
    Under { on: bool },
    /// The editor's own light over the storey; without it, what its lamps alone give.
    Lit { on: bool },
    /// Selects a room of the storey one is on, and looks at it.
    Room { room: usize },
    /// The camera back over the middle.
    Centre,
    /// To another storey, 0 the ground's.
    Storey { to: usize },
    /// A storey over the last one, and to it. Refused without stairs on the last one.
    StoreyAdd,
    /// The same with its way up, made with it where it fits: stairs, or a ladder. `mezzanine`: it has
    /// a floor over a part of the room under it only. All of it is one step back.
    Up { ladder: bool, mezzanine: bool },
    /// Takes away the last storey and all that is in it.
    StoreyRemove,
}

/// A property of what is selected (the light in hand too; `height` is the whole interior's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Set {
    /// To the ceiling, of the storey one is on.
    Height { to: i32 },
    /// Of the stairs; their width is `Wide`, their finish `Floor`.
    Flight {
        flight: Flight,
        #[serde(default)]
        ladder: bool,
    },
    Thick { to: i32 },
    /// The finish of the side selected, or of all the walls of the room.
    Wall { finish: u8 },
    Floor { finish: u8 },
    Ceiling { finish: u8 },
    /// Which way the picture of a finish goes: degrees to the left.
    Way { on: Face, to: i32 },
    /// What the room is for.
    Use { is: Use },
    /// Walls, floor and ceiling of the room at once: one of [`LOOKS`].
    Look { look: usize },
    Style { style: u8, wide: i32, high: i32, sill: i32 },
    /// The finish of a door, and of what goes around it or a window.
    Leaf { finish: u8 },
    Frame { finish: u8 },
    /// How a door between two rooms stands open; `None`: only its frame is there.
    Swing { to: Option<u8> },
    /// Whether such a door is closed when one comes in.
    Shut { on: bool },
    /// How round the corner picked is, or all of them.
    Round { to: i32 },
    /// How much higher than the ceiling around it, below 0 lower.
    Rise { to: i32 },
    Wide { to: i32 },
    High { to: i32 },
    Sill { to: i32 },
    /// Which way it looks.
    Turn { to: i32 },
    /// How high it is.
    Lift { to: i32 },
    Colour { to: [u8; 3] },
    Power { to: u8 },
    Reach { to: i32 },
}

/// What is selected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Chosen {
    Wall { long: i32, thick: i32, finish: u8, way: i32 },
    Room { room: usize, #[serde(flatten)] says: RoomSays },
    /// `inner`: between two rooms, where a door can stand open as `swing` says.
    Opening { hole: Hole, style: u8, wide: i32, high: i32, sill: i32, leaf: u8, frame: u8, inner: bool, swing: Option<u8>, shut: bool },
    Item {
        #[serde(with = "key")]
        model: u64,
        name: String,
        turn: i32,
        lift: i32,
    },
    Light { colour: [u8; 3], power: u8, reach: i32, lift: i32 },
    Entry { turn: i32 },
    Stair { flight: Flight, wide: i32, finish: u8, turn: i32, ladder: bool },
    Stash,
    /// `round`: of the corner picked (`corner`), else the most round one's. `least`, `most`: of `up`.
    /// `way`: how much its finish is turned.
    Hollow { layer: Layer, up: i32, least: i32, most: i32, finish: u8, way: i32, round: i32, corner: Option<usize>, corners: usize, area: f32 },
}

/// A closed room. `walls`: their finish when they all have the same; `ways`: how much the finishes
/// of its floor, its ceiling and its walls are turned. The area in square metres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSays {
    /// What it is for, numbered when there are several.
    pub name: String,
    pub is: Use,
    pub area: f32,
    pub floor: u8,
    pub ceiling: u8,
    pub walls: Option<u8>,
    pub ways: [i32; 3],
}

/// A key and what it does now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hint {
    pub key: String,
    pub what: String,
}

/// How many there are, of how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Count {
    pub is: usize,
    pub most: usize,
}

/// All the page shows of the editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub tool: Tool,
    pub chosen: Option<Chosen>,
    pub undo: bool,
    pub redo: bool,
    /// Something changed since it was saved.
    pub dirty: bool,
    pub grid: i32,
    pub walls: Walls,
    pub top: bool,
    /// The ceiling is looked at.
    pub under: bool,
    pub lit: bool,
    /// Those of the storey one is on.
    pub rooms: Vec<RoomSays>,
    /// The storey one is on, 0 the ground's, and how many there are.
    pub storey: usize,
    pub storeys: usize,
    /// Why there cannot be one more now ("place d'abord un escalier"); `None`: there can.
    pub no_storey: Option<String>,
    /// It is only for want of stairs or of a ladder: [`Do::Up`] makes one with the storey.
    pub no_way_up: bool,
    pub height: i32,
    /// Of what is being drawn or pulled ("4,50 m").
    pub measure: Option<String>,
    /// Why what is being done cannot be, or the last thing refused.
    pub refused: Option<String>,
    /// Why it cannot be saved as it is.
    pub unfinished: Option<String>,
    pub hints: Vec<Hint>,
    pub items: Count,
    pub lights: Count,
    /// In square metres, of all its rooms.
    pub area: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_of_the_page_is_read() {
        let read = |s: &str| serde_json::from_str::<Said>(s).unwrap();
        assert_eq!(read(r#"{"n":0,"route":"ui.ready","data":{}}"#), Said { n: 0, what: FromPage::Ready {} });
        assert_eq!(
            read(r#"{"n":4,"route":"do","data":{"do":"tool","tool":{"kind":"item","model":"4983ba20859b4b6c"}}}"#).what,
            FromPage::Do(Do::Tool { tool: Tool::Item { model: 0x4983_BA20_859B_4B6C } })
        );
        assert_eq!(
            read(r#"{"route":"do","data":{"do":"set","set":{"what":"height","to":300},"live":true}}"#).what,
            FromPage::Do(Do::Set { set: Set::Height { to: 300 }, live: true })
        );
        assert_eq!(read(r#"{"n":2,"route":"home.buy","data":{"id":7,"card":true}}"#).what, FromPage::HomeBuy { id: 7, card: true });
        assert!(serde_json::from_str::<Said>(r#"{"n":1,"route":"shell.format","data":{}}"#).is_err());
        let put = FromPage::StashPut { what: serde_json::json!({ "item": 7, "n": 2 }) };
        assert_eq!(read(r#"{"n":2,"route":"stash.put","data":{"item":7,"n":2}}"#).what, put);
        assert_eq!(serde_json::to_value(put).unwrap()["data"], serde_json::json!({ "item": 7, "n": 2 }));
    }

    #[test]
    fn each_ready_made_interior_is_offered_and_found_again() {
        let ready = Stock::new(vec![]).ready;
        let of = |kind| ready.iter().filter(|r| r.kind == kind).count();
        assert_eq!((of(Kind::House), of(Kind::Base)), (9, 4));
        for r in &ready {
            assert!(crate::ready::find(&r.key).is_some() && !r.about.is_empty() && r.walls.len() >= 4, "{r:?}");
        }
        assert!(ready.iter().any(|r| r.storeys == 3));
        if let Some(to) = std::env::var_os("LARP_READY") {
            std::fs::write(std::path::Path::new(&to).join("ready.json"), serde_json::to_string(&ready).unwrap()).unwrap();
        }
    }

    #[test]
    fn a_push_says_its_name_and_the_stock_is_whole() {
        let push = Push::Stock(Stock::new(vec![]));
        let v = serde_json::to_value(&push).unwrap();
        assert_eq!((v["push"].as_str(), v["categories"].as_array().unwrap().len()), (Some("stock"), 14));
        assert_eq!(v["objects"][0]["key"].as_str().unwrap().len(), 16);
        assert_eq!(v["objects"][0]["good_for"], "On peut s'y asseoir : 3 places");
        assert_eq!(serde_json::from_value::<Push>(v).unwrap(), push);
        let v = serde_json::to_value(Push::Mode { mode: Mode::HomeEdit }).unwrap();
        assert_eq!(v, serde_json::json!({ "push": "mode", "mode": "home_edit" }));
        let refused = serde_json::to_value(Answer::Refused { n: 3, error: "non".into() }).unwrap();
        assert_eq!(refused, serde_json::json!({ "n": 3, "error": "non" }));
    }

    #[test]
    fn a_finish_shows_its_own_colours() {
        // The left half red, the right one blue.
        let rgba: Vec<u8> = (0..160 * 160).flat_map(|i| if i % 160 < 80 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        let f = Finish::new("Deux", 1 | 4, 160, &rgba);
        assert!(f.wall && !f.floor && f.ceiling && !f.door);
        let bmp = crate::base64::decode(f.picture.strip_prefix("data:image/bmp;base64,").unwrap()).unwrap();
        assert_eq!((bmp.len(), &bmp[..2]), (54 + 80 * 80 * 3, &b"BM"[..]));
        assert_eq!((&bmp[54..57], &bmp[54 + 79 * 3..54 + 80 * 3]), (&[0, 0, 255][..], &[255, 0, 0][..]));
        assert!(Finish::new("Vide", 0, 0, &[]).picture.len() > 1_000);
    }

    /// What the page starts from, for its screens to be looked at without the game:
    /// `STOCK_JSON=<file> cargo test -p seventh-house the_stock -- --ignored`.
    #[test]
    #[ignore = "writes a file"]
    fn the_stock_for_the_screens() {
        let one = |f: &crate::finish::Finish| {
            let p = f.small();
            Finish::new(f.name, f.kinds, p.side, &p.rgba)
        };
        let all = Stock::new(crate::finish::LIST.iter().map(one).collect());
        assert!(all.finishes.iter().filter(|f| f.door).count() >= 16);
        std::fs::write(std::env::var("STOCK_JSON").unwrap(), serde_json::to_vec(&all).unwrap()).unwrap();
    }

    #[test]
    fn every_opening_of_the_catalogue_fits_the_lowest_ceiling() {
        for o in openings() {
            assert!(o.sill + o.high <= *crate::plan::HEIGHTS.start(), "{}", o.name);
            assert!((40..=600).contains(&o.wide) && (40..=600).contains(&o.high));
        }
    }
}
