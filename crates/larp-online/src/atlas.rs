//! The map of a world without a story: its shops, banks and activities are shown, the story's
//! places (its missions, its characters' businesses and houses) are not, the world's systems (cash
//! machines, shops, activities) run, and the kinds of place the game gives no icon get ours.
//!
//! The game keeps one table of the places of its map; the story shows them one by one as it goes.
//! Online those of the categories known to be shops or activities ([`OPEN`]) are asked for through
//! the game's own command, a few a frame, and those known to be the story's ([`STORY`]) are hidden
//! whenever the game shows one ([`crate::engine`] also takes the missions off). Categories whose
//! name is not known are left as the game has them. The commands and the systems' names were found by FasterMP (GPL-3.0, `mods/sixm`), whose way of naming an icon this
//! is too. See CREDITS.md.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::ffi::{CString, c_char};

use larp_weather::game::read;

use crate::atlas_places::PLACES;
use crate::engine::Command;
use crate::letter::{self, Letter};
use crate::natives::{id, vector_cells, vector_from};

unsafe extern "C" {
    fn larp_online_places(size_at: usize, groups_at: usize, out: *mut Place, max: i32) -> i32;
    fn larp_online_icon_is(pool_at: usize, id: u32, out: *mut [u32; 8]) -> i32;
    fn larp_online_icon_spots(pool_at: usize, xy: *mut [f32; 2], max: i32) -> i32;
}

/// One line of the game's table of places.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Place {
    name: u32,
    category: u32,
    flags: u32,
    /// A mission or a side job.
    story: u32,
}

/// Shown on the map.
const SHOWN: u32 = 1;
/// The game refuses to show it: some of its shops are so until the story unlocks them.
const LOCKED: u32 = 2;
const MAX_PLACES: usize = 16_384;
const MAX_ICONS: usize = 3_300;

const PLACES_AFTER_MS: u64 = 3_000;
/// The places are looked at again (the game may add some, or take one back).
const PLACES_EVERY_MS: u64 = 30_000;
const PLACES_PER_FRAME: usize = 4;
/// What the game's scripts say of a place, by bit: the shops check the three first, and one that
/// has any of them is closed; the last is set with the unlocking of a shop.
const CLOSED: [u32; 3] = [12, 13, 17];
const UNLOCKED: u32 = 8;
/// A place the game does not show after this many asks is left alone.
const ASKS: u8 = 3;
const SYSTEMS_EVERY_MS: u64 = 1_000;
/// Our icons come once the game had time to make its own.
const ICONS_AFTER_MS: u64 = 12_000;
const ICONS_PER_FRAME: usize = 2;
/// How many places are asked what shop they are, a frame: a look in a table each.
const SURVEY_PER_FRAME: usize = 40;
/// The attribute of a place that says which shop it is: the shop script picks its counter by it.
const SHOP_TYPE: u32 = 0x0F22_D5C9;
/// The shops the scripts know by [`SHOP_TYPE`] and that are not all filed under their own name:
/// one gun shop only is under "ammunation".
const TYPES: [u32; 28] = [
    joaat("ammunation"), joaat("pawnweapon"), joaat("pawn"), joaat("jewelry"), joaat("jewelrypawn"), joaat("electronics"),
    joaat("electronicspawn"), joaat("loan"), joaat("bank"), joaat("clothing"), joaat("clothesformal"), joaat("clothessports"),
    joaat("clothesthrift"), joaat("standaloneclothing"), joaat("shoe"), joaat("barber"), joaat("tattoo"), joaat("convenience"),
    joaat("liquor"), joaat("deli"), joaat("kiosk"), joaat("bargainstore"), joaat("souvenir"), joaat("gasstation"),
    joaat("carwash"), joaat("payandspray"), joaat("modshop"), joaat("shootingrange"),
];
/// The game shows an icon there already.
const NEAR: f32 = 25.0;

/// `blip_style_store_priority`, the game's own style for its clothes shops and barbers.
const STYLE_SHOP: u32 = 0xB10E_6543;
/// Styles of the game's that change only an icon's colour, put on it after its sprite: of the pin
/// behind it, or of the icon itself where there is no pin, which is black without one. Found by
/// FasterMP (GPL-3.0). The colour of an icon on a pin hides it.
const GREEN: [u32; 2] = [0x7CB7_69AB, 0x8ED5_9B22];
const BLUE: [u32; 2] = [0xC277_C3A0, 0x7674_3D16];
const PINK: [u32; 2] = [0x589C_BAB2, 0x20D2_D6CA];
const WHITE: u32 = 0x2F8D_C236;
/// All its colours white, which leaves a picture of ours its own.
const OWN: u32 = 0x3D9C_88B0;

/// The game's hash of a name.
pub(crate) const fn joaat(name: &str) -> u32 {
    let b = name.as_bytes();
    let (mut h, mut i) = (0u32, 0);
    while i < b.len() {
        h = h.wrapping_add(b[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The categories of places there is something to do or to buy in.
const OPEN: [u32; 37] = [
    joaat("bank"), joaat("atms_interior"), joaat("loan"), joaat("pawn"), joaat("pawnweapon"), joaat("jewelry"),
    joaat("jewelrypawn"), joaat("ammunation"), joaat("ammunationhunting"), joaat("shootingrange"), joaat("gasstation"),
    joaat("carwash"), joaat("convenience"), joaat("deli"), joaat("kiosk"), joaat("liquor"), joaat("clothing"),
    joaat("clothessports"), joaat("clothesthrift"), joaat("shoe"), joaat("barber"), joaat("tattoo"), joaat("souvenir"),
    joaat("souvenirambient"), joaat("electronics"), joaat("electronicsambient"), joaat("electronicspawn"),
    joaat("arcademachines"), joaat("fastfood"), joaat("fastfoodambient"), joaat("foodtruck"), joaat("bar"),
    joaat("barambient"), joaat("nightclub"), joaat("stripclub"), joaat("gym"), joaat("gymambient"),
];

/// The story's: its contacts, the businesses it hands over, its characters' houses, garages and
/// cars, its gangs, and what its makers tried things in.
const STORY: [u32; 11] = [
    joaat("fencecontact"), joaat("fronts"), joaat("realestategarage"), joaat("realestatesafehouse"), joaat("realestatestash"),
    joaat("keyssafehouse"), joaat("safehousevehicles"), joaat("garagevehicles"), joaat("santino"), joaat("kingfishers"),
    joaat("debug"),
];

/// The world's systems a world without a story needs. The story's own (its contacts, its
/// businesses, its houses for sale) are not here, nor one whose name is not known.
const SYSTEMS: [(u32, &str); 14] = [
    (0x1C7A_8485, "cash machines"),
    (0x3BCF_3E4C, "shops"),
    (0x2C71_251F, "rentals"),
    (0x9559_B6BD, "activity place"),
    (0xBD25_851A, "activity places"),
    (0x602F_31AB, "basketball"),
    (0x84ED_18E1, "stunts"),
    (0xACEB_78B8, "photo spots"),
    (0x9E20_C73C, "collectibles"),
    (0x47D1_9306, "small ambient things"),
    (0xC7C9_27AF, "the player's vehicles"),
    (0x5566_7D39, "things to use"),
    // The prologue switches the first off; the game's main script has both on in its free play.
    (0x255E_422A, "bus stops and stations"),
    (0x676E_B230, "one of free play"),
];

/// Whose a home is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Whose {
    /// Nobody's: to buy or to rent.
    Sale,
    /// The player's, their group's, or one they have the keys of.
    Ours,
    Other,
}

/// What a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Bank,
    /// A cash machine.
    Machine,
    Loan,
    Jeweller,
    Pawn,
    Guns,
    Range,
    Fuel,
    Grocery,
    Liquor,
    Clothes,
    Barber,
    Tattoo,
    Electronics,
    Paint,
    Garage,
    Cars,
    Food,
    Bar,
    Gym,
    Golf,
    Bowling,
    Casino,
    Psychic,
    Races,
    Hospital,
    Police,
    /// A home of ours ([`crate::homes`]).
    Home(Whose),
    /// Where the player's vehicles are put away.
    Parking(Whose),
    /// The way out of a heist ([`crate::heist`]).
    Exit,
    /// A delivery on its way, and what fell of one ([`crate::haul`]).
    Convoy,
    Heap,
    /// Who buys what was taken ([`crate::yas`]).
    Fence,
}

impl Kind {
    /// What the map says when it is pointed at.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Kind::Bank => "Banque",
            Kind::Machine => "Distributeur",
            Kind::Loan => "Crédit rapide",
            Kind::Jeweller => "Bijouterie",
            Kind::Pawn => "Prêteur sur gages",
            Kind::Guns => "Armurerie",
            Kind::Range => "Stand de tir",
            Kind::Fuel => "Station-service",
            Kind::Grocery => "Supérette",
            Kind::Liquor => "Alcools",
            Kind::Clothes => "Vêtements",
            Kind::Barber => "Coiffeur",
            Kind::Tattoo => "Tatoueur",
            Kind::Electronics => "Électronique",
            Kind::Paint => "Garage et peinture",
            Kind::Garage => "Garage",
            Kind::Cars => "Concession auto",
            Kind::Food => "Restaurant",
            Kind::Bar => "Bar et club",
            Kind::Gym => "Salle de sport",
            Kind::Golf => "Mini-golf",
            Kind::Bowling => "Bowling",
            Kind::Casino => "Casino",
            Kind::Psychic => "Voyance",
            Kind::Races => "Circuit",
            Kind::Hospital => "Hôpital",
            Kind::Police => "Police",
            Kind::Home(_) => "Logement",
            Kind::Exit => "Sortie",
            Kind::Convoy => "Livraison",
            Kind::Heap => "Butin au sol",
            Kind::Parking(_) => "Garage",
            Kind::Fence => "Yasmani",
        }
    }

    /// Its colour, with a pin and without; `None`: the game's own.
    fn colour(self) -> Option<[u32; 2]> {
        match self {
            // What one robs, and what one can buy.
            Kind::Bank | Kind::Jeweller | Kind::Pawn | Kind::Home(Whose::Sale) | Kind::Parking(Whose::Sale) => Some(GREEN),
            Kind::Home(Whose::Ours) | Kind::Parking(Whose::Ours) => Some(BLUE),
            Kind::Fence => Some(PINK),
            _ => None,
        }
    }

    /// The icons that would suit it, best first: the first one the game has is used. The last of
    /// each is one the game is known to have.
    fn sprites(self) -> &'static [&'static str] {
        match self {
            Kind::Bank => &["blip_store_bank", "blip_bank", "blip_ambient_bank", "blip_cash"],
            Kind::Machine => &["blip_cash"],
            Kind::Loan => &["blip_store_loan", "blip_cash"],
            Kind::Jeweller => &["blip_store_jewelry", "blip_store_jewellery", "blip_store_jeweler", "blip_store_pawn"],
            Kind::Pawn => &["blip_store_pawn"],
            // The game has "blip_store_gun" in its table and it was never seen on the map.
            Kind::Guns => &["blip_activity_shooting_range", "blip_store_gun"],
            Kind::Range => &["blip_activity_shooting_range", "blip_shooting_range", "blip_store_gun"],
            Kind::Fuel => &["blip_store_gas_station"],
            Kind::Grocery | Kind::Liquor => &["blip_store_convenience"],
            Kind::Clothes => &["blip_store_clothes"],
            Kind::Barber => &["blip_store_barber"],
            Kind::Tattoo => &["blip_store_tattoo"],
            Kind::Electronics => &["blip_store_electronics"],
            Kind::Paint => &["blip_store_paint", "blip_store_mod_shop", "blip_store_garage", "blip_garage"],
            Kind::Garage => &["blip_store_mechanic", "blip_garage"],
            Kind::Cars => &["blip_store_vehicle", "blip_store_car_dealer", "blip_car"],
            Kind::Food => &["blip_store_food"],
            Kind::Bar => &["blip_store_bar"],
            Kind::Gym => &["blip_activity_gym", "blip_gym", "blip_store_clothes"],
            Kind::Golf => &["blip_activity_golf", "blip_golf", "blip_activity_minigolf", "blip_race"],
            Kind::Bowling => &["blip_activity_bowling", "blip_bowling", "blip_store_bar"],
            Kind::Casino => &["blip_casino", "blip_activity_casino", "blip_cash"],
            Kind::Psychic => &["blip_psychic", "blip_activity_psychic", "blip_store_tattoo"],
            Kind::Races => &["blip_race"],
            Kind::Hospital => &["blip_hospital", "blip_ambient_hospital", "blip_store_convenience"],
            Kind::Police => &["blip_police_station", "blip_police", "blip_ambient_police", "blip_car"],
            Kind::Parking(_) => &["blip_garage", "blip_store_garage", "blip_car"],
            Kind::Convoy => &["blip_truck", "blip_delivery", "blip_ambient_delivery", "blip_store_vehicle", "blip_car"],
            Kind::Heap => &["blip_loot", "blip_bag", "blip_ambient_loot", "blip_cash"],
            Kind::Fence => &["blip_store_pawn"],
            Kind::Exit => &["blip_race", "blip_activity_race", "blip_waypoint", "blip_store_bank"],
            Kind::Home(_) => &["blip_safehouse", "blip_ambient_safehouse", "blip_home", "blip_house", "blip_property", "blip_real_estate", "blip_motel", "blip_garage"],
        }
    }
}

/// What the game's own categories are of ours.
const KINDS: [(u32, Kind); 29] = [
    (joaat("bank"), Kind::Bank),
    (joaat("atms_interior"), Kind::Machine),
    (joaat("loan"), Kind::Loan),
    (joaat("pawn"), Kind::Pawn),
    (joaat("pawnweapon"), Kind::Pawn),
    (joaat("jewelry"), Kind::Jeweller),
    (joaat("jewelrypawn"), Kind::Jeweller),
    (joaat("ammunation"), Kind::Guns),
    (joaat("ammunationhunting"), Kind::Guns),
    (joaat("shootingrange"), Kind::Range),
    (joaat("gasstation"), Kind::Fuel),
    (joaat("convenience"), Kind::Grocery),
    (joaat("deli"), Kind::Grocery),
    (joaat("kiosk"), Kind::Grocery),
    (joaat("liquor"), Kind::Liquor),
    (joaat("clothing"), Kind::Clothes),
    (joaat("clothessports"), Kind::Clothes),
    (joaat("clothesthrift"), Kind::Clothes),
    (joaat("shoe"), Kind::Clothes),
    (joaat("barber"), Kind::Barber),
    (joaat("tattoo"), Kind::Tattoo),
    (joaat("electronics"), Kind::Electronics),
    (joaat("electronicspawn"), Kind::Electronics),
    (joaat("fastfood"), Kind::Food),
    (joaat("foodtruck"), Kind::Food),
    (joaat("bar"), Kind::Bar),
    (joaat("nightclub"), Kind::Bar),
    (joaat("stripclub"), Kind::Bar),
    (joaat("gym"), Kind::Gym),
];

/// One of the game's own places with a service, and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub name: u32,
    pub kind: Kind,
    pub at: [f32; 3],
}

/// The text object the naming command reads: at its fourth word a provider, whose fourth method
/// gives the C string; the game copies it.
#[repr(C)]
struct Provider {
    methods: *const [usize; 4],
    text: *const c_char,
}

extern "system" fn provided(this: *const Provider, _: u64) -> *const c_char {
    // SAFETY: the game calls it, during the command, with the provider `named` gave it.
    unsafe { (*this).text }
}

pub(crate) fn named(command: Command, icon: u32, text: &str) {
    let Ok(text) = CString::new(text) else { return };
    let methods = [0, 0, 0, provided as *const () as usize];
    let provider = Provider { methods: &methods, text: text.as_ptr() };
    let object = [0u64, 0, 0, &raw const provider as u64];
    let _ = command(id::SET_BLIP_LABEL.hash, &[icon as u64, object.as_ptr() as u64]);
}

/// A place that was opened, and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub name: u32,
    pub category: u32,
    pub at: [f32; 3],
}

/// Whether the shops' own programs are switched on (`LARP_ONLINE_SHOP_PROGRAMS=0`: left as they are).
fn programs_wanted() -> bool {
    std::env::var("LARP_ONLINE_SHOP_PROGRAMS").map_or(true, |v| v.trim() != "0")
}

impl Place {
    fn storys(&self) -> bool {
        self.story != 0 || STORY.contains(&self.category)
    }

    /// Whether the map is to show it; `None`: as the game has it.
    fn wanted(&self) -> Option<bool> {
        if self.storys() {
            Some(false)
        } else {
            (OPEN.contains(&self.category) || TYPES.contains(&self.category)).then_some(true)
        }
    }
}

/// What is still to be shown (`true`) or hidden: not what is so already, or was asked for too
/// often. What is locked is shown too: nothing online unlocks it.
fn to_change(places: &[Place], asked: &HashMap<u32, u8>) -> VecDeque<(u32, bool)> {
    let due = |p: &Place, show: bool| {
        (p.flags & SHOWN != 0) != show && asked.get(&p.name).is_none_or(|&n| n < ASKS)
    };
    places.iter().filter_map(|p| p.wanted().filter(|&show| due(p, show)).map(|show| (p.name, show))).collect()
}

/// Our own icons: every known place the game shows none within [`NEAR`] of. The gun shops always:
/// the game has icons it does not draw.
fn wanted(shown: &[[f32; 2]]) -> VecDeque<(Kind, [f32; 3])> {
    let free = |p: &[f32; 3]| !shown.iter().any(|s| (s[0] - p[0]).powi(2) + (s[1] - p[1]).powi(2) < NEAR * NEAR);
    PLACES.iter().flat_map(|(kind, at)| at.iter().filter(|p| *kind == Kind::Guns || free(p)).map(move |&p| (*kind, p))).collect()
}

/// The record the sorted table has for `hash`: `entry(i)` is the i-th entry (hash, record).
fn sprite_record(count: usize, hash: u32, entry: impl Fn(usize) -> Option<[u64; 2]>) -> Option<u64> {
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let [key, record] = entry(mid)?;
        match (key as u32).cmp(&hash) {
            std::cmp::Ordering::Equal => return (record != 0).then_some(record),
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
        }
    }
    None
}

/// Where the game keeps what this reads; `None`: not the build known.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tables {
    pub base: usize,
    pub places: Option<(usize, usize)>,
    pub icons: Option<usize>,
}

/// A home's icon: its way in or its garage, where, and what the map says of it.
pub(crate) type Sign = (Kind, [f32; 3], String);

/// The signs of the homes, and whether they changed since they were looked at.
static HOMES: Mutex<(bool, Vec<Sign>)> = Mutex::new((false, Vec::new()));
/// The fence's and his people's, in the city with them.
static FENCE: Mutex<Vec<Sign>> = Mutex::new(Vec::new());
/// What a raid shows ([`crate::raid`]): they blink, and everything else stays.
static RAID: Mutex<Vec<Sign>> = Mutex::new(Vec::new());
/// Shown and hidden for so long each.
const BLINK_MS: u64 = 600;
/// Those of the heist the player is in, shown instead.
static HEIST: Mutex<Vec<Sign>> = Mutex::new(Vec::new());

pub(crate) fn set_homes(all: Vec<Sign>) {
    let mut homes = HOMES.lock().unwrap_or_else(|e| e.into_inner());
    if homes.1 != all {
        *homes = (true, all);
    }
}

pub(crate) fn set_raid(all: Vec<Sign>) {
    *RAID.lock().unwrap_or_else(|e| e.into_inner()) = all;
}

pub(crate) fn set_heist(all: Vec<Sign>) {
    let changed = {
        let mut heist = HEIST.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *heist != all;
        *heist = all;
        changed
    };
    if changed {
        HOMES.lock().unwrap_or_else(|e| e.into_inner()).0 = true;
    }
}

/// Something of a delivery: its icon moves, and is not made again each time.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub id: i64,
    pub sign: Sign,
}

static HAULS: Mutex<(bool, Vec<Mark>)> = Mutex::new((false, Vec::new()));

pub(crate) fn set_hauls(all: Vec<Mark>) {
    *HAULS.lock().unwrap_or_else(|e| e.into_inner()) = (true, all);
}

pub(crate) fn set_fence(him: Option<[f32; 3]>, people: impl Iterator<Item = [f32; 3]>) {
    let him = him.map(|at| (Kind::Fence, at, Kind::Fence.label().to_string()));
    let all: Vec<Sign> = him.into_iter().chain(people.map(|at| (Kind::Fence, at, "Contact de Yasmani".to_string()))).collect();
    let was = std::mem::replace(&mut *FENCE.lock().unwrap_or_else(|e| e.into_inner()), all.clone());
    if was != all {
        HOMES.lock().unwrap_or_else(|e| e.into_inner()).0 = true;
    }
}

pub(crate) struct Atlas {
    hauls_made: Vec<(Mark, u32)>,
    /// The signs of homes still to put on the map, and those that are.
    homes: VecDeque<Sign>,
    homes_made: Vec<u32>,
    raid_made: Vec<u32>,
    /// The kinds an icon of was described in the log.
    said_of: HashSet<Kind>,
    tables: Tables,
    places_at: u64,
    queue: VecDeque<(u32, bool)>,
    asked: HashMap<u32, u8>,
    /// The locked ones among the shops.
    locked: HashSet<u32>,
    /// The places with something to do, whose closing is still to be looked at, and what of.
    checks: VecDeque<(u32, u32)>,
    closed: u32,
    /// The places not asked yet which shop they are, and what each answered.
    survey: VecDeque<(u32, u32)>,
    types: HashMap<u32, u32>,
    /// Those filed under something else than what they are.
    misfiled: HashSet<u32>,
    known: Vec<Known>,
    /// Of the shops' programs: how many there are, were off, and stayed off.
    programs: [u32; 3],
    programs_said: [u32; 3],
    spots: Vec<Spot>,
    placeless: u32,
    places_said: usize,
    systems_at: u64,
    systems_said: bool,
    /// Ours still to make; `None`: not looked yet.
    icons: Option<VecDeque<(Kind, [f32; 3])>>,
    made: Vec<u32>,
    sprites: HashMap<Kind, Option<Sprite>>,
    letter: Letter,
}

/// An icon the game has, and whether there is a pin behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sprite {
    hash: u32,
    pin: bool,
}

impl Atlas {
    pub(crate) fn new(tables: Tables) -> Atlas {
        Atlas {
            tables,
            places_at: 0,
            queue: VecDeque::new(),
            asked: HashMap::new(),
            locked: HashSet::new(),
            checks: VecDeque::new(),
            closed: 0,
            survey: VecDeque::new(),
            types: HashMap::new(),
            misfiled: HashSet::new(),
            known: Vec::new(),
            programs: [0; 3],
            programs_said: [0; 3],
            spots: Vec::new(),
            placeless: 0,
            places_said: 0,
            systems_at: 0,
            systems_said: false,
            icons: None,
            made: Vec::new(),
            homes: VecDeque::new(),
            homes_made: Vec::new(),
            hauls_made: Vec::new(),
            raid_made: Vec::new(),
            said_of: HashSet::new(),
            sprites: HashMap::new(),
            letter: Letter::default(),
        }
    }

    /// The world went away: the next one is opened again.
    pub(crate) fn world_gone(&mut self) {
        self.places_at = 0;
        self.queue.clear();
        self.asked.clear();
        self.locked.clear();
        self.checks.clear();
        self.survey.clear();
        self.programs = [0; 3];
        self.systems_at = 0;
        self.icons = None;
        HOMES.lock().unwrap_or_else(|e| e.into_inner()).0 = true;
        // None of these is one of the next world's.
        self.hauls_made.iter_mut().for_each(|m| m.0.id = -1);
        HAULS.lock().unwrap_or_else(|e| e.into_inner()).0 = true;
    }

    /// Once a frame in freeroam, `up` ms after the arrival.
    pub(crate) fn step(&mut self, now: u64, up: u64, command: Command) {
        if up < PLACES_AFTER_MS {
            return;
        }
        if now >= self.systems_at {
            self.systems_at = now + SYSTEMS_EVERY_MS;
            self.systems(command);
        }
        self.survey(now, command);
        if now >= self.places_at && self.queue.is_empty() {
            self.places_at = now + PLACES_EVERY_MS;
            self.look();
        }
        for _ in 0..PLACES_PER_FRAME {
            let Some((name, show)) = self.queue.pop_front() else { break };
            *self.asked.entry(name).or_default() += 1;
            let locked = show && self.locked.remove(&name);
            if locked {
                let _ = command(id::LOCK_PLACE.hash, &[name as u64, 0]);
            }
            let _ = command(id::SHOW_PLACE.hash, &[name as u64, show as u64]);
            if locked {
                // As the game's main script does it when the story gets there.
                let _ = command(id::SET_PLACE_FLAG.hash, &[name as u64, UNLOCKED as u64]);
            }
        }
        if self.queue.is_empty() {
            self.open_places(command);
        }
        if up >= ICONS_AFTER_MS && self.queue.is_empty() && self.survey.is_empty() && now < self.places_at {
            self.own_icons(command);
            self.home_icons(command);
            self.haul_icons(command);
            self.raid_icons(now, command);
        }
    }

    /// The systems are switched on, and back on when something switched one off.
    fn systems(&mut self, command: Command) {
        let mut off = Vec::new();
        for (name, what) in SYSTEMS {
            let on = command(id::IS_WORLD_SYSTEM_ON.hash, &[name as u64]).is_none_or(|r| r[0] & 0xFF != 0);
            if !on {
                let _ = command(id::SET_WORLD_SYSTEM.hash, &[name as u64, 1]);
                off.push(what);
            }
        }
        if !std::mem::replace(&mut self.systems_said, true) {
            tracing::info!("online: the world's systems: {} were off, switched on ({})", off.len(), off.join(", "));
        }
    }

    /// Asks each place which shop it is. Once all are known, the map is looked at again.
    fn survey(&mut self, now: u64, command: Command) {
        if self.survey.is_empty() {
            return;
        }
        for _ in 0..SURVEY_PER_FRAME {
            let Some((name, category)) = self.survey.pop_front() else { break };
            let is = command(id::GET_PLACE_ATTRIBUTE.hash, &[name as u64, SHOP_TYPE as u64]).map_or(0, |r| r[0] as u32);
            self.types.insert(name, is);
            if TYPES.contains(&is) && !OPEN.contains(&category) && !STORY.contains(&category) {
                self.misfiled.insert(name);
            }
        }
        if self.survey.is_empty() {
            self.places_at = now;
            let mut by: BTreeMap<u32, u32> = BTreeMap::new();
            self.types.values().filter(|t| TYPES.contains(t)).for_each(|t| *by.entry(*t).or_default() += 1);
            let list: Vec<String> = by.iter().map(|(t, n)| format!("{t:08x} {n}")).collect();
            tracing::info!(
                "online: {} places asked which shop they are: {} filed elsewhere; [{}]",
                self.types.len(),
                self.misfiled.len(),
                list.join(", ")
            );
        }
    }

    /// A shop's own program has a switch the story turns on as it goes; off, the game starts no
    /// shop there, whatever else is open.
    fn program(&mut self, command: Command, name: u32) {
        let Some([a, b, ..]) = command(id::PLACE_PROGRAM.hash, &[name as u64]).filter(|r| r[0] != 0 || r[1] != 0) else { return };
        self.programs[0] += 1;
        let mut on = || command(id::IS_PROGRAM_ON.hash, &[a, b]).is_none_or(|r| r[0] & 0xFF != 0);
        if on() {
            return;
        }
        self.programs[1] += 1;
        if programs_wanted() {
            let _ = command(id::SET_PROGRAM_ON.hash, &[a, b, 1]);
        }
        let off = command(id::IS_PROGRAM_ON.hash, &[a, b]).is_some_and(|r| r[0] & 0xFF == 0);
        self.programs[2] += u32::from(off);
    }

    /// The shops the story left closed are opened, and where each place is gets known.
    fn open_places(&mut self, command: Command) {
        for _ in 0..PLACES_PER_FRAME {
            let Some((name, category)) = self.checks.pop_front() else { return };
            if let Some(flags) = command(id::GET_PLACE_FLAGS.hash, &[name as u64]).map(|r| r[0] as u32) {
                let shut: Vec<u32> = CLOSED.into_iter().filter(|b| flags & (1 << b) != 0).collect();
                self.closed += u32::from(!shut.is_empty());
                for bit in shut {
                    let _ = command(id::CLEAR_PLACE_FLAG.hash, &[name as u64, bit as u64]);
                }
            }
            self.program(command, name);
            let kind = KINDS.iter().find(|k| k.0 == category).map(|k| k.1);
            if (kind.is_some() || TYPES.contains(&category)) && !self.known.iter().any(|s| s.name == name) {
                let at = command(id::GET_PLACE_COORDS.hash, &[name as u64]).map(|r| vector_from(&r));
                match at.filter(|at| at.iter().all(|c| c.is_finite() && c.abs() < 20_000.0) && (at[0] != 0.0 || at[1] != 0.0)) {
                    Some(at) => {
                        self.known.push(Known { name, category, at });
                        // Where the misfiled ones are is not where their seller stands: ours are.
                        if let Some(kind) = kind.filter(|_| !self.misfiled.contains(&name)) {
                            self.spots.push(Spot { name, kind, at });
                        }
                    }
                    None => self.placeless += 1,
                }
            }
            if self.checks.is_empty() && (self.closed > 0 || self.placeless > 0 || self.places_said != self.spots.len()) {
                self.places_said = self.spots.len();
                tracing::info!(
                    "online: the shops and services: {} places known, {} without a position, {} were closed, opened",
                    self.spots.len(),
                    self.placeless,
                    self.closed
                );
                (self.closed, self.placeless) = (0, 0);
            }
            if self.checks.is_empty() {
                let is = std::mem::take(&mut self.programs);
                if is != std::mem::replace(&mut self.programs_said, is) {
                    tracing::info!("online: the shops' own programs: {} of them, {} were off, {} still are", is[0], is[1], is[2]);
                }
            }
        }
    }

    /// The game's own places with a service, as far as they are known.
    pub(crate) fn spots(&self) -> &[Spot] {
        &self.spots
    }

    /// The opened place nearest to `at`, within 60 m.
    pub(crate) fn place_near(&self, at: [f32; 3]) -> Option<(Known, f32)> {
        let far = |k: &Known| (k.at[0] - at[0]).hypot(k.at[1] - at[1]);
        self.known.iter().map(|k| (*k, far(k))).filter(|k| k.1 < 60.0).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    fn look(&mut self) {
        let Some((size_at, groups_at)) = self.tables.places else { return };
        let mut places = vec![Place::default(); MAX_PLACES];
        // SAFETY: guarded walk of the table the checked sites read; the buffer holds MAX_PLACES.
        let n = unsafe { larp_online_places(size_at, groups_at, places.as_mut_ptr(), MAX_PLACES as i32) };
        if n < 0 {
            self.tables.places = None;
            tracing::warn!("online: the map's places could not be read: they stay as they are");
            return;
        }
        places.truncate(n as usize);
        self.survey = places.iter().filter(|p| !self.types.contains_key(&p.name)).map(|p| (p.name, p.category)).collect();
        for p in places.iter_mut().filter(|p| !p.storys() && self.misfiled.contains(&p.name)) {
            p.category = self.types[&p.name];
        }
        self.queue = to_change(&places, &self.asked);
        let open = || places.iter().filter(|p| p.wanted() == Some(true));
        self.locked = open().filter(|p| p.flags & LOCKED != 0).map(|p| p.name).collect();
        self.checks = open().map(|p| (p.name, p.category)).collect();
        if !self.locked.is_empty() {
            tracing::info!("online: {} of the shops and services are locked by the story: unlocked", self.locked.len());
        }
        if n > 0 && (!self.queue.is_empty() || self.asked.is_empty()) {
            tracing::info!("online: the map's places: {}", census(&places, &self.queue));
        }
    }

    fn own_icons(&mut self, command: Command) {
        if self.icons.is_none() {
            let Some(pool) = self.tables.icons else { return };
            let mut xy = vec![[0f32; 2]; MAX_ICONS];
            // SAFETY: guarded walk of the pool the checked site reads; the buffer holds MAX_ICONS.
            let n = unsafe { larp_online_icon_spots(pool, xy.as_mut_ptr(), MAX_ICONS as i32) };
            if n < 0 {
                self.tables.icons = None;
                tracing::warn!("online: the map's icons could not be read: none of ours");
                return;
            }
            xy.truncate(n as usize);
            for old in std::mem::take(&mut self.made) {
                remove(command, old);
            }
            let list = wanted(&xy);
            tracing::info!("online: the map shows {n} icons; {} of ours to add", list.len());
            self.icons = Some(list);
        }
        for _ in 0..ICONS_PER_FRAME {
            let Some((kind, at)) = self.icons.as_mut().and_then(VecDeque::pop_front) else { return };
            if let Some(icon) = self.icon(command, kind, at) {
                self.made.push(icon);
                self.show_one(kind, icon);
            }
            if self.icons.as_ref().is_some_and(VecDeque::is_empty) {
                tracing::info!("online: {} icons of ours on the map", self.made.len());
            }
        }
    }

    /// Says how the game has one icon of a kind: that of the gun shops was not seen, whatever was
    /// asked for, and nothing said why.
    fn show_one(&mut self, kind: Kind, icon: u32) {
        let Some(pool) = self.tables.icons.filter(|_| matches!(kind, Kind::Guns | Kind::Barber) && self.said_of.insert(kind)) else { return };
        let mut is = [0u32; 8];
        // SAFETY: guarded read of the pool the checked site reads; the buffer is as long as it says.
        let known = unsafe { larp_online_icon_is(pool, icon, &mut is) };
        let [style, sprite, shows, many, on @ ..] = is;
        tracing::info!(
            "online: icon {} is {known}: style {style:08x}, sprite {sprite:08x}, shown as {shows:x}, {many} more styles {on:08x?}",
            kind.label()
        );
    }

    /// The icons of the homes, made again when one changed.
    fn home_icons(&mut self, command: Command) {
        {
            let mut homes = HOMES.lock().unwrap_or_else(|e| e.into_inner());
            if std::mem::take(&mut homes.0) {
                let heist = HEIST.lock().unwrap_or_else(|e| e.into_inner());
                let fence = FENCE.lock().unwrap_or_else(|e| e.into_inner()).clone();
                self.homes = if heist.is_empty() { homes.1.iter().cloned().chain(fence).collect() } else { heist.iter().cloned().collect() };
                for old in std::mem::take(&mut self.homes_made) {
                    remove(command, old);
                }
            }
        }
        for _ in 0..ICONS_PER_FRAME {
            let Some((kind, at, name)) = self.homes.pop_front() else { return };
            if kind == Kind::Fence && self.letter.waits(self.tables.base) {
                self.homes.push_back((kind, at, name));
                return;
            }
            if let Some(icon) = self.icon(command, kind, at) {
                named(command, icon, &name);
                self.homes_made.push(icon);
            }
        }
    }

    fn haul_icons(&mut self, command: Command) {
        let all = {
            let mut hauls = HAULS.lock().unwrap_or_else(|e| e.into_inner());
            if !std::mem::take(&mut hauls.0) {
                return;
            }
            hauls.1.clone()
        };
        let made = std::mem::take(&mut self.hauls_made);
        let (stay, go): (Vec<_>, Vec<_>) = made.into_iter().partition(|(m, _)| all.iter().any(|n| (n.id, n.sign.0) == (m.id, m.sign.0)));
        go.into_iter().for_each(|(_, icon)| remove(command, icon));
        self.hauls_made = stay;
        for mark in all {
            let (kind, at, name) = &mark.sign;
            if let Some((was, icon)) = self.hauls_made.iter_mut().find(|m| m.0.id == mark.id) {
                let v = vector_cells(*at);
                let _ = command(id::SET_BLIP_COORDS.hash, &[*icon as u64, v[0], v[1]]);
                if was.sign.2 != *name {
                    named(command, *icon, name);
                }
                *was = mark;
            } else if let Some(icon) = self.icon(command, *kind, *at) {
                named(command, icon, name);
                self.hauls_made.push((mark, icon));
            }
        }
    }

    /// Those of a raid: there, then not, again and again.
    fn raid_icons(&mut self, now: u64, command: Command) {
        let shows = now / BLINK_MS % 2 == 0;
        if shows != self.raid_made.is_empty() {
            return;
        }
        for old in std::mem::take(&mut self.raid_made) {
            remove(command, old);
        }
        let all = if shows { RAID.lock().unwrap_or_else(|e| e.into_inner()).clone() } else { Vec::new() };
        for (kind, at, name) in all {
            if let Some(icon) = self.icon(command, kind, at) {
                named(command, icon, &name);
                self.raid_made.push(icon);
            }
        }
    }

    fn icon(&mut self, command: Command, kind: Kind, at: [f32; 3]) -> Option<u32> {
        let v = vector_cells(at);
        let icon = command(id::BLIP_ADD_FOR_COORDS.hash, &[STYLE_SHOP as u64, v[0], v[1]])?[0] as u32;
        if icon == 0 || !command(id::DOES_BLIP_EXIST.hash, &[icon as u64]).is_some_and(|r| r[0] & 0xFF != 0) {
            return None;
        }
        let tables = self.tables;
        let letter = if kind == Kind::Fence { self.letter.sprite(tables.base) } else { None };
        let sprite = letter.map(|hash| Sprite { hash, pin: false }).or_else(|| *self.sprites.entry(kind).or_insert_with(|| tables.sprite(kind)));
        if let Some(sprite) = sprite {
            let _ = command(id::SET_BLIP_SPRITE.hash, &[icon as u64, sprite.hash as u64, 1]);
            if let Some(style) = if letter.is_some() { Some(OWN) } else { style(kind, sprite.pin) } {
                let _ = command(id::BLIP_ADD_MODIFIER.hash, &[icon as u64, style as u64]);
            }
        }
        named(command, icon, kind.label());
        Some(icon)
    }
}

/// The style that gives an icon its colour: without a pin it is never left black.
fn style(kind: Kind, pin: bool) -> Option<u32> {
    match kind.colour() {
        Some([on_a_pin, alone]) => Some(if pin { on_a_pin } else { alone }),
        None => (!pin).then_some(WHITE),
    }
}

impl Tables {
    /// The first icon that suits `kind` and that the game has.
    fn sprite(&self, kind: Kind) -> Option<Sprite> {
        let at = self.base + letter::LIST;
        let list = read::<usize>(at)?;
        let count = read::<u16>(at + 8)? as usize;
        let found = kind
            .sprites()
            .iter()
            .find_map(|name| sprite_record(count, joaat(name), |i| read::<[u64; 2]>(list + i * 16)).map(|r| (*name, r)));
        let sprite = found.map(|(name, record)| Sprite { hash: joaat(name), pin: read::<u32>(record as usize + letter::PLATE) != Some(0) });
        tracing::info!("online: icon for {}: {}, {}", kind.label(), found.map_or("none known", |f| f.0), if sprite.is_some_and(|s| s.pin) { "on a pin" } else { "alone" });
        sprite
    }
}

pub(crate) fn remove(command: Command, icon: u32) {
    if command(id::DOES_BLIP_EXIST.hash, &[icon as u64]).is_some_and(|r| r[0] & 0xFF != 0) {
        // The game clears the handle it is given the address of.
        let mut cell = icon as u64;
        let _ = command(id::REMOVE_BLIP.hash, &[&raw mut cell as u64]);
    }
}

/// For the log: how many places, what is asked of them, how many of each category are shown.
fn census(places: &[Place], asked: &VecDeque<(u32, bool)>) -> String {
    let mut by: BTreeMap<u32, [u32; 3]> = BTreeMap::new();
    for p in places {
        let c = by.entry(p.category).or_default();
        c[0] += 1;
        c[1] += u32::from(p.flags & SHOWN != 0);
        c[2] += u32::from(p.story != 0);
    }
    let list: Vec<String> = by
        .iter()
        .map(|(c, [all, shown, story])| {
            let whose = if *story > 0 || STORY.contains(c) { " story" } else { "" };
            format!("{c:08x} {shown}/{all}{whose}")
        })
        .collect();
    let show = asked.iter().filter(|a| a.1).count();
    format!(
        "{} in {} categories, {show} to show, {} to hide [{}]",
        places.len(),
        by.len(),
        asked.len() - show,
        list.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_names_hash_as_the_game_does() {
        assert_eq!(joaat("ATMs"), 0x1C7A_8485);
        assert_eq!(joaat("worldshops"), 0x9866_AF61);
        assert_eq!(joaat("blip_style_store_priority"), STYLE_SHOP);
        let story = [joaat("FenceContact"), joaat("Enterprises"), joaat("RealEstate")];
        assert!(SYSTEMS.iter().all(|(h, _)| !story.contains(h)), "the story's own systems stay off");
    }

    #[test]
    fn shops_are_shown_the_storys_places_hidden_and_the_rest_left_alone() {
        let p = |name, category, flags, story| Place { name, category, flags, story };
        let (bank, contact) = (joaat("bank"), joaat("fencecontact"));
        let all = [
            p(1, bank, 0, 0),
            p(2, bank, SHOWN, 0),
            p(3, bank, LOCKED, 0),
            p(4, bank, 0, 0),
            p(5, contact, SHOWN, 0),
            p(6, contact, 0, 0),
            p(7, 9, SHOWN, 1),
            p(8, 10, 0, 0),
            p(9, 10, SHOWN, 0),
        ];
        let asked = HashMap::from([(4, ASKS)]);
        let todo = to_change(&all, &asked);
        assert_eq!(todo, [(1, true), (3, true), (5, false), (7, false)]);
        let said = census(&all[4..7], &todo);
        assert_eq!(said, "3 in 2 categories, 2 to show, 2 to hide [00000009 1/1 story, c8d95c91 1/2 story]");
    }

    #[test]
    fn no_place_is_both_open_and_the_storys() {
        assert!(OPEN.iter().all(|c| !STORY.contains(c)));
        // As the game's own table names them.
        assert_eq!([joaat("bank"), joaat("gasstation"), joaat("realestatestash")], [0x3A15_DB98, 0x6A0B_F12F, 0xEF3B_D34D]);
    }

    #[test]
    fn our_icons_leave_the_games_alone() {
        let all: usize = PLACES.iter().map(|(_, at)| at.len()).sum();
        assert_eq!(wanted(&[]).len(), all);
        let [x, y, _] = PLACES[0].1[0];
        let rest = wanted(&[[x + 10.0, y]]);
        assert!(rest.len() < all && !rest.contains(&(PLACES[0].0, PLACES[0].1[0])));
        assert!(all < 400, "the game's pool holds a few thousand: {all}");
    }

    #[test]
    fn a_sprite_is_found_in_the_sorted_table_only() {
        let table = [[3u64, 1], [7, 1], [9, 0], [0xFFFF_FFF0, 1]];
        let has = |h| sprite_record(table.len(), h, |i| table.get(i).copied()).is_some();
        assert!(has(3) && has(7) && has(0xFFFF_FFF0));
        assert!(!has(9) && !has(4) && !has(0));
        assert!(sprite_record(4, 3, |_| None).is_none(), "unreadable");
    }

    /// What the game would hold: the commands asked, and the systems that are off.
    #[test]
    fn the_map_opens_in_order_and_again_after_a_loading() {
        let mut a = Atlas::new(Tables { base: 0, places: None, icons: None });
        a.queue = (1..=10).map(|n| (n, true)).collect();
        a.places_at = u64::MAX;
        let mut log: Vec<(u64, Vec<u64>)> = Vec::new();
        let mut on = false;
        let mut run = |a: &mut Atlas, now, up| {
            let mut asked = Vec::new();
            a.step(now, up, &mut |hash, args| {
                asked.push((hash, args.to_vec()));
                if hash == id::SET_WORLD_SYSTEM.hash {
                    on = true;
                }
                Some([on as u64, 0, 0, 0])
            });
            log = asked;
            log.clone()
        };
        assert!(run(&mut a, 100, 100).is_empty(), "the world settles first");
        let first = run(&mut a, 3_000, 3_000);
        let shown = |l: &[(u64, Vec<u64>)]| l.iter().filter(|(h, _)| *h == id::SHOW_PLACE.hash).count();
        assert_eq!(shown(&first), PLACES_PER_FRAME);
        assert!(first.iter().any(|(h, a)| *h == id::SET_WORLD_SYSTEM.hash && a[1] == 1));
        assert_eq!(shown(&run(&mut a, 3_016, 3_016)), PLACES_PER_FRAME);
        assert_eq!(shown(&run(&mut a, 3_032, 3_032)), 2);
        assert_eq!(a.asked.len(), 10);
        a.world_gone();
        assert!(a.asked.is_empty() && a.icons.is_none());
    }

    #[test]
    fn a_locked_or_closed_shop_is_opened_and_its_position_known() {
        let mut a = Atlas::new(Tables { base: 0, places: None, icons: None });
        a.places_at = u64::MAX;
        a.queue = [(5, true)].into();
        a.locked.insert(5);
        let guns = joaat("ammunation");
        a.checks = [(5, guns), (6, guns), (7, 9)].into();
        let mut asked = Vec::new();
        for i in 0..3 {
            a.step(3_000 + i, 3_000 + i, &mut |hash, args| {
                asked.push((hash, args.to_vec()));
                let at = vector_cells([10.0, -20.0, 3.0]);
                Some(match hash {
                    // Shut by a mission, and shown.
                    h if h == id::GET_PLACE_FLAGS.hash && args[0] == 5 => [1 << 13 | 1, 0, 0, 0],
                    h if h == id::GET_PLACE_COORDS.hash && args[0] == 5 => [at[0], at[1], 0, 0],
                    h if h == id::IS_WORLD_SYSTEM_ON.hash => [1, 0, 0, 0],
                    _ => [0; 4],
                })
            });
        }
        let about: Vec<_> = asked.into_iter().filter(|(_, a)| a[0] == 5).collect();
        let flags = |bit: u64| vec![5, bit];
        assert_eq!(about, [
            (id::LOCK_PLACE.hash, flags(0)),
            (id::SHOW_PLACE.hash, flags(1)),
            (id::SET_PLACE_FLAG.hash, flags(8)),
            (id::GET_PLACE_FLAGS.hash, vec![5]),
            (id::CLEAR_PLACE_FLAG.hash, flags(13)),
            (id::PLACE_PROGRAM.hash, vec![5]),
            (id::GET_PLACE_COORDS.hash, vec![5]),
        ]);
        assert_eq!(a.spots(), [Spot { name: 5, kind: Kind::Guns, at: [10.0, -20.0, 3.0] }], "6 has no position, 7 no service");
        assert!(KINDS.iter().all(|(c, _)| OPEN.contains(c)));
    }

    #[test]
    fn a_shops_program_is_switched_on_once() {
        let mut a = Atlas::new(Tables { base: 0, places: None, icons: None });
        let mut on = false;
        let mut set = Vec::new();
        for _ in 0..2 {
            a.program(
                &mut |hash, args| {
                    Some(match hash {
                        h if h == id::PLACE_PROGRAM.hash => [0x11, 0x22, 0, 0],
                        h if h == id::IS_PROGRAM_ON.hash => {
                            assert_eq!(args, [0x11, 0x22]);
                            [on as u64, 0, 0, 0]
                        }
                        h if h == id::SET_PROGRAM_ON.hash => {
                            set.push(args.to_vec());
                            on = true;
                            [0; 4]
                        }
                        _ => unreachable!(),
                    })
                },
                5,
            );
        }
        assert_eq!(set, [[0x11, 0x22, 1]]);
        assert_eq!(a.programs, [2, 1, 0]);
        a.program(&mut |_, _| Some([0; 4]), 6);
        assert_eq!(a.programs, [2, 1, 0], "a place with none");
    }

    #[test]
    fn a_gun_shop_filed_elsewhere_is_found_by_what_it_is() {
        let mut a = Atlas::new(Tables { base: 0, places: None, icons: None });
        a.places_at = u64::MAX;
        let (guns, contact) = (joaat("ammunation"), joaat("fencecontact"));
        a.survey = [(5, 9), (6, guns), (7, contact), (8, 9)].into();
        let mut command = |hash, args: &[u64]| {
            assert_eq!((hash, args[1]), (id::GET_PLACE_ATTRIBUTE.hash, SHOP_TYPE as u64));
            Some([if args[0] == 8 { 0 } else { guns as u64 }, 0, 0, 0])
        };
        a.survey(4_000, &mut command);
        assert!(a.misfiled.contains(&5) && a.misfiled.len() == 1, "under its name, the story's, no shop: {:?}", a.misfiled);
        assert_eq!(a.places_at, 4_000, "looked at again at once");
        a.checks = [(5, guns)].into();
        let at = vector_cells([100.0, 50.0, 3.0]);
        a.open_places(&mut |hash, _| Some(if hash == id::GET_PLACE_COORDS.hash { [at[0], at[1], 0, 0] } else { [0; 4] }));
        assert!(a.spots().is_empty(), "no circle of ours at its door");
        assert_eq!(a.place_near([103.0, 54.0, 9.0]).map(|(k, m)| (k.name, m)), Some((5, 5.0)));
        assert_eq!(a.place_near([200.0, 54.0, 9.0]), None);
    }

    #[test]
    fn what_is_robbed_or_for_sale_is_green_ours_blue_and_nothing_is_left_black() {
        for k in [Kind::Bank, Kind::Jeweller, Kind::Pawn, Kind::Home(Whose::Sale), Kind::Parking(Whose::Sale)] {
            assert_eq!([style(k, true), style(k, false)], GREEN.map(Some), "{k:?}");
        }
        for k in [Kind::Home(Whose::Ours), Kind::Parking(Whose::Ours)] {
            assert_eq!([style(k, true), style(k, false)], BLUE.map(Some));
        }
        assert_eq!([style(Kind::Fence, true), style(Kind::Fence, false)], PINK.map(Some));
        for k in [Kind::Guns, Kind::Cars, Kind::Police, Kind::Clothes, Kind::Home(Whose::Other)] {
            assert_eq!([style(k, true), style(k, false)], [None, Some(WHITE)], "a shop keeps the game's colour");
        }
    }

    #[test]
    fn an_icon_is_made_named_and_taken_off() {
        let mut a = Atlas::new(Tables { base: 0, places: None, icons: None });
        let mut name = String::new();
        let mut command = |hash, args: &[u64]| {
            if hash == id::SET_BLIP_LABEL.hash {
                // As the game reads it: the provider at the fourth word, its fourth method.
                // SAFETY: `named` built both; the types are the ones it wrote.
                unsafe {
                    let object = &*(args[1] as *const [u64; 4]);
                    let provider = object[3] as *const Provider;
                    let f: extern "system" fn(*const Provider, u64) -> *const c_char =
                        std::mem::transmute((*(*provider).methods)[3]);
                    name = std::ffi::CStr::from_ptr(f(provider, 0)).to_str().unwrap().into();
                }
            }
            if hash == id::REMOVE_BLIP.hash {
                // SAFETY: `remove` passes the address of its own cell.
                assert_eq!(unsafe { *(args[0] as *const u32) }, 7);
            }
            Some([7, 0, 0, 0])
        };
        assert_eq!(a.icon(&mut command, Kind::Jeweller, [1.0, 2.0, 3.0]), Some(7));
        remove(&mut command, 7);
        assert_eq!(name, "Bijouterie");
        assert_eq!(a.icon(&mut |_, _| Some([0; 4]), Kind::Bank, [0.0; 3]), None, "refused");
    }
}
