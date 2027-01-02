//! The shops and services of the world, and the cash machines: a circle on the ground at each
//! ([`crate::circle`]), a key to press in it, and our own list of what is sold there. Out of the
//! circle nothing is offered.
//!
//! A sale is asked of the game, seen done, then paid: nothing is taken for what did not come. It is
//! paid as the player chooses. In cash, through the same booking as the game's own shops', so the
//! server learns of it the same way ([`crate::wallet`]). By card, from the character's bank
//! account, which is on the server alone: the bank is called as the phone calls it, and answers
//! with what is left. The machines give and take cash the same way; the server then has the game
//! book it.
//!
//! The commands and the weapons they were tried with: FasterMP (GPL-3.0, `mods/sixm/src/world.rs`);
//! the weapons' names: ViceLink (GPL-3.0). See CREDITS.md.

use std::sync::atomic::{AtomicBool, Ordering};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use seventh_house::dealer;
use seventh_house::loot::{Bag, Kit, Tool};
use seventh_house::deal;
use seventh_house::loot::{Load, Loot};
use seventh_house::yas::{self, Buy, Seen, Ware};
use seventh_proto::Look;
use seventh_proto::phone::{Call, Says};
use serde_json::{Value, json};
use seventh_proto::look::{
    BAG, BEARD, BOTTOM, DRESS, GLASSES, GLOVES, HAIR, HAIR_COLOUR, HAT, JACKET, SHIRT, SHOES, TATTOO, TATTOOS, TOP, WATCH,
    Worn,
};
use seventh_proto::wardrobe;

use crate::atlas::{Kind, joaat};
use crate::atlas_places::PLACES;
use crate::body::Body;
use crate::circle::{Circles, Point, points};
use crate::sellers::{Sellers, has_seller};
use crate::deeds::Facts;
use crate::gunshop::GunShops;
use crate::menu::vk;
use crate::natives::{Entity, Game};
use crate::net::CALL_TELLER;

const LOOK_EVERY_MS: u64 = 250;
const SCRIPTS_EVERY_MS: u64 = 1_000;
const MACHINES_EVERY_MS: u64 = 2_000;
const SPOTS_EVERY_MS: u64 = 5_000;
/// The second line of the log about a place: what became of it.
const SAID_AGAIN_MS: u64 = 12_000;
const PLACES_SAID: u32 = 60;
/// How near a place one is served: indoors, outdoors, at a cash machine; and how much further one
/// may go before it is left.
const INSIDE_M: f32 = 20.0;
const OUTSIDE_M: f32 = 10.0;
const MACHINE_M: f32 = 2.5;
const LEFT_M: f32 = 3.0;
const HEIGHT_M: f32 = 6.0;
/// The people around are looked at for a seller this often, and this far.
const SELLERS_EVERY_MS: u64 = 1_000;
const SELLERS_M: f32 = 45.0;
/// Someone this near a shop for so long, and no seller seen: the log says who is there.
const DOOR_M: f32 = 25.0;
const DOOR_MS: u64 = 8_000;
/// The game's table and ours put one shop at two points this near.
const SAME_M: f32 = 40.0;
/// What was asked of the game shows within this long; clothes take longer.
const DONE_MS: u64 = 3_000;
const PUT_ON_MS: u64 = 20_000;
const BOOKED_MS: u64 = 2_500;
/// The bank answers within this long, and what it said is asked again this often at the counter.
const BANK_MS: u64 = 10_000;
const BALANCE_EVERY_MS: u64 = 10_000;
/// What the server takes as the words of a payment.
const MOST_WORDS: usize = 60;
const NOTE_MS: u64 = 5_000;
const REPEAT_AFTER_MS: u64 = 380;
const REPEAT_EVERY_MS: u64 = 80;
const FASTER_AFTER_MS: u64 = 1_500;

pub(crate) const WORLD_SHOPS: u32 = joaat("worldshops");
const BANK_SCRIPT: u32 = 0xF226_8CED;

/// What the game says of a place, for the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceFacts {
    /// The place, 0 for none known near, and what it is filed under.
    pub name: u32,
    pub category: Option<u32>,
    /// The other attribute the game wants of a shop.
    pub second: Option<u32>,
    /// Its own program ([`crate::natives::id::PLACE_PROGRAM`]): there is one, it is on, it is there.
    pub own: bool,
    pub own_on: Option<bool>,
    pub own_live: Option<bool>,
    /// Which of the game's two its scripts take the player for.
    pub character: Option<u32>,
    pub kind: Option<u32>,
    pub flags: Option<u32>,
    /// The script that runs in it.
    pub program: Option<u32>,
    pub shops_on: Option<bool>,
    pub machines_on: Option<bool>,
}

/// What a line gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Give {
    Weapon { item: u32, rounds: u32 },
    /// Rounds for the weapon in hand.
    Rounds(i32),
    /// Health, in hundredths of the most one may have.
    Heal(u8),
    /// The vehicle the player is in.
    Repair,
    Piece { slot: u8, item: u32 },
    /// Cash out of the account, or into it.
    Withdraw(i64),
    Deposit(i64),
    /// The vehicle the player drives is in their name from then on: the server does it.
    Register,
    /// What the fence sells: the server does it. He buys nothing here ([`crate::haul`]).
    Ware(Ware),
    /// So many of a drug of Jason and Lucia's, in the player's bag: the server does it.
    Drug(Loot, u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub name: &'static str,
    pub price: i64,
    pub give: Give,
}

const fn weapon(item: u32, name: &'static str, price: i64, rounds: u32) -> Line {
    Line { name, price, give: Give::Weapon { item, rounds } }
}

const fn food(name: &'static str, price: i64, health: u8) -> Line {
    Line { name, price, give: Give::Heal(health) }
}

const HANDGUNS: &[Line] = &[
    weapon(0xA0F6_D6A7, "Scorpio Nipper .38", 350, 36),
    weapon(0x362C_337E, "Girardi ES9", 500, 48),
    weapon(0x5875_B5DC, "Klose K17", 600, 48),
    weapon(0x6370_1876, "Duke 1922", 750, 48),
    weapon(0x9FCA_D864, "Schlamm DRX", 900, 48),
    weapon(0x29EB_8AE0, "Fairview Kalinga .50", 1_600, 42),
    weapon(0xB094_2FB7, "Hawk & Little .38", 450, 36),
    weapon(0x6390_0E61, "Duke Mustang .357", 1_100, 36),
    weapon(0xA96D_4140, "Scorpio Akulus", 1_300, 36),
    weapon(0x40C2_BFB8, "Wortham WCR1", 1_400, 36),
];
const SMGS: &[Line] = &[
    weapon(0x241C_85A2, "Wortham W-10", 1_800, 90),
    weapon(0x817F_229B, "Zhang Wu Type 9", 2_000, 90),
    weapon(0x42A2_194A, "Schlamm DW-9", 2_300, 90),
    weapon(0x9B87_7501, "Vom Feuer VF5", 2_800, 90),
    weapon(0x3B20_9582, "Deever Tech DSG", 3_000, 90),
    weapon(0x5EA6_E528, "BZI Vatra", 3_200, 90),
    weapon(0x78F7_8BAD, "AdB PD-90", 3_600, 100),
];
const SHOTGUNS: &[Line] = &[
    weapon(0xF238_661C, "Fortune & Son Moreland 850", 1_200, 24),
    weapon(0x3A7F_4DE1, "Shrewsbury Drifter", 1_300, 24),
    weapon(0x6EE1_85AC, "Mason & Keen Longshot", 1_500, 24),
    weapon(0xA4C5_1AAE, "Girardi Super400", 2_200, 24),
    weapon(0x8A47_693C, "Goodwin Comshot 12", 2_600, 24),
    weapon(0x2E40_179C, "Girardi AZ1200", 3_000, 24),
    weapon(0x6231_5124, "Kozlov KVGA-12", 3_400, 24),
];
const RIFLES: &[Line] = &[
    weapon(0x5694_B416, "Wortham W-22", 1_500, 60),
    weapon(0x7708_0F3E, "Wortham W-14", 3_200, 60),
    weapon(0x5DD5_E66D, "Kozlov KZ-59", 3_800, 90),
    weapon(0x298D_4E30, "Duke 556", 4_200, 90),
    weapon(0x1CDD_313E, "Hillinger Heathen", 4_500, 90),
    weapon(0xD20C_3144, "AdB FRA", 4_900, 90),
    weapon(0xB371_B958, "Vom Feuer VF-G1", 5_200, 90),
];
const SNIPERS: &[Line] = &[
    weapon(0x13A8_DC79, "Fortune & Son Laird 350", 3_500, 20),
    weapon(0x3DB0_3763, "Shrewsbury SM-69", 5_500, 20),
    weapon(0x2F82_4957, "Fairview FF-SR", 6_500, 20),
];
const BLADES: &[Line] = &[
    weapon(0xEBA4_BBDE, "Lampe torche", 25, 0),
    weapon(0x9B1C_613C, "Jumelles", 90, 0),
    weapon(0x6B99_2EEE, "Couteau de chasse", 60, 0),
    weapon(0xED6E_6008, "Machette", 80, 0),
    weapon(0x29E4_8687, "Batte de baseball", 45, 0),
    weapon(0xD39B_ACD9, "Pied-de-biche", 40, 0),
    weapon(0x027D_F103, "Masse", 70, 0),
    weapon(0x0208_AC5F, "Club de golf", 55, 0),
];
const ROUNDS: &[Line] = &[
    Line { name: "30 balles pour l'arme en main", price: 45, give: Give::Rounds(30) },
    Line { name: "90 balles pour l'arme en main", price: 120, give: Give::Rounds(90) },
];
const GROCERIES: &[Line] = &[
    food("Eau", 2, 5),
    food("Soda", 3, 8),
    food("Barre chocolatée", 2, 6),
    food("Chips", 4, 8),
    food("Sandwich", 8, 25),
    food("Plat préparé", 12, 40),
    food("Trousse de soins", 60, 100),
];
const MEALS: &[Line] = &[
    food("Frites", 5, 15),
    food("Hot-dog", 7, 25),
    food("Burger", 11, 40),
    food("Menu complet", 18, 70),
    food("Soda", 3, 8),
];
const DRINKS: &[Line] =
    &[food("Eau", 2, 5), food("Bière", 6, 8), food("Verre de rhum", 9, 10), food("Cocktail", 14, 15), food("Assiette à partager", 22, 60)];
const BOTTLES: &[Line] = &[food("Bière", 3, 8), food("Bouteille de rhum", 18, 15), food("Cacahuètes", 3, 8), food("Eau", 2, 5)];
const REPAIRS: &[Line] = &[Line { name: "Réparer et nettoyer le véhicule", price: 250, give: Give::Repair }];
const PAINT: &[Line] = &[
    REPAIRS[0],
    Line { name: "Mettre ce véhicule à mon nom", price: dealer::REGISTER_PRICE, give: Give::Register },
];
const fn ware(w: Ware) -> Line {
    let sold = w.sold();
    Line { name: sold.name, price: sold.price, give: Give::Ware(w) }
}

const BAGS: &[Line] = &[ware(Ware::Bag(Bag::Small)), ware(Ware::Bag(Bag::Sport)), ware(Ware::Bag(Bag::Large))];
const TOOLS: &[Line] = &[
    ware(Ware::Tool(Tool::Crowbar)),
    ware(Ware::Tool(Tool::KeyCloner)),
];

const fn drug(what: Loot) -> Line {
    Line { name: what.info().name, price: deal::asks(what), give: Give::Drug(what, 1) }
}

const WEEDS: &[Line] = &[drug(Loot::Weed), drug(Loot::Joint), drug(Loot::VapeOil)];
const COKES: &[Line] = &[drug(Loot::Coke), drug(Loot::CutCoke), drug(Loot::HalfCoke), drug(Loot::CokeBag)];
const PILLS: &[Line] = &[drug(Loot::Pills), drug(Loot::Ecstasy), drug(Loot::Molly), drug(Loot::Steroids)];
const OTHERS: &[Line] = &[drug(Loot::Crystal), drug(Loot::Acid), drug(Loot::AcidBag), drug(Loot::Shrooms), drug(Loot::Drank)];
/// How many one may take at once, before as many as one can.
const AMOUNTS: [u32; 3] = [1, 5, 10];

const fn cash(name: &'static str, give: Give) -> Line {
    Line { name, price: 0, give }
}

/// All there is.
const ALL: i64 = i64::MAX;
const WITHDRAWALS: &[Line] = &[
    cash("20 $", Give::Withdraw(20)),
    cash("50 $", Give::Withdraw(50)),
    cash("100 $", Give::Withdraw(100)),
    cash("500 $", Give::Withdraw(500)),
    cash("1 000 $", Give::Withdraw(1_000)),
    cash("5 000 $", Give::Withdraw(5_000)),
    cash("Tout retirer", Give::Withdraw(ALL)),
];
const DEPOSITS: &[Line] = &[
    cash("Tout déposer", Give::Deposit(ALL)),
    cash("20 $", Give::Deposit(20)),
    cash("50 $", Give::Deposit(50)),
    cash("100 $", Give::Deposit(100)),
    cash("500 $", Give::Deposit(500)),
    cash("1 000 $", Give::Deposit(1_000)),
    cash("5 000 $", Give::Deposit(5_000)),
];

/// How a sale is paid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pay {
    #[default]
    Cash,
    Card,
    /// By the group, from its account: the only way for what one alone is not sold.
    Crew,
}

/// What a page of a list is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stock {
    Lines(&'static [Line]),
    /// The pieces of a slot, at one price.
    Pieces(u8, i64),
}

pub type Page = (&'static str, Stock);

/// What is sold there; empty: nothing whose effect is known to work.
fn sold(kind: Kind, man: bool) -> Vec<Page> {
    use Stock::{Lines, Pieces};
    match kind {
        Kind::Bank | Kind::Machine => vec![("Retirer", Lines(WITHDRAWALS)), ("Déposer", Lines(DEPOSITS))],
        Kind::Guns => vec![
            ("Munitions", Lines(ROUNDS)),
            ("Armes de poing", Lines(HANDGUNS)),
            ("Mitraillettes", Lines(SMGS)),
            ("Fusils à pompe", Lines(SHOTGUNS)),
            ("Fusils", Lines(RIFLES)),
            ("Fusils de précision", Lines(SNIPERS)),
            ("Outils et armes blanches", Lines(BLADES)),
        ],
        Kind::Grocery | Kind::Fuel => vec![("Rayon", Lines(GROCERIES))],
        Kind::Liquor => vec![("Rayon", Lines(BOTTLES))],
        Kind::Food => vec![("Carte", Lines(MEALS))],
        Kind::Bar => vec![("Carte", Lines(DRINKS))],
        Kind::Paint => vec![("Atelier", Lines(PAINT))],
        Kind::Garage => vec![("Atelier", Lines(REPAIRS))],
        Kind::Fence => vec![("Sacs", Lines(BAGS)), ("Outils", Lines(TOOLS))],
        Kind::Deal => vec![("Herbe", Lines(WEEDS)), ("Cocaïne", Lines(COKES)), ("Cachets", Lines(PILLS)), ("Le reste", Lines(OTHERS))],
        Kind::Barber if man => vec![("Coupes", Pieces(HAIR, 40)), ("Couleurs", Pieces(HAIR_COLOUR, 60)), ("Barbes", Pieces(BEARD, 25))],
        Kind::Barber => vec![("Coupes", Pieces(HAIR, 40)), ("Couleurs", Pieces(HAIR_COLOUR, 60))],
        Kind::Tattoo => vec![("Tatouages", Pieces(TATTOO, 150))],
        Kind::Clothes => {
            let mut all = vec![
                ("Hauts", Pieces(TOP, 25)),
                ("Chemises et pulls", Pieces(SHIRT, 45)),
                ("Vestes", Pieces(JACKET, 90)),
                ("Bas", Pieces(BOTTOM, 50)),
                ("Chaussures", Pieces(SHOES, 80)),
                ("Chapeaux", Pieces(HAT, 30)),
                ("Lunettes", Pieces(GLASSES, 35)),
                ("Gants", Pieces(GLOVES, 25)),
                ("Montres", Pieces(WATCH, 220)),
                ("Sacs", Pieces(BAG, 70)),
            ];
            if !man {
                all.push(("Robes", Pieces(DRESS, 85)));
            }
            all.retain(|(_, s)| matches!(s, Pieces(slot, _) if wardrobe::pieces(*slot, man).next().is_some()));
            all
        }
        _ => Vec::new(),
    }
}

/// The weapons that are sold.
pub(crate) fn arms() -> impl Iterator<Item = u32> {
    [HANDGUNS, SMGS, SHOTGUNS, RIFLES, SNIPERS, BLADES].into_iter().flatten().filter_map(|l| match l.give {
        Give::Weapon { item, .. } => Some(item),
        _ => None,
    })
}

/// Served at the wheel, and only there.
fn for_vehicles(kind: Kind) -> bool {
    matches!(kind, Kind::Paint | Kind::Garage)
}

/// Paid in cash and in no other way.
pub(crate) fn in_cash(line: &Line) -> bool {
    matches!(line.give, Give::Drug(..)) || matches!(line.give, Give::Ware(w) if w.sold().tier == 0)
}

/// The game's own scripts that would serve there.
fn title_scripts(kind: Kind) -> &'static [u32] {
    match kind {
        Kind::Bank | Kind::Machine => &[WORLD_SHOPS, BANK_SCRIPT],
        _ => &[WORLD_SHOPS],
    }
}

/// Whether there is enough of what it is paid with.
fn can_pay(line: &Line, pay: Pay, d: &Desk) -> Result<(), String> {
    let (has, wher) = match pay {
        Pay::Cash => (d.money.ok_or("Ton argent n'est pas lisible : rien n'est vendu.")?, "en main"),
        Pay::Card => (d.bank.ok_or("Ta banque ne répond pas : paie en espèces.")?, "sur ton compte"),
        Pay::Crew => (d.crew_bank().ok_or("Le compte du groupe ne répond pas.")?, "sur le compte du groupe"),
    };
    if has < line.price {
        return Err(format!("Il te manque {} {wher}.", dollars(line.price - has)));
    }
    Ok(())
}

/// `look` with the piece on; a tattoo already there comes off.
fn with_piece(look: &Look, slot: u8, item: u32) -> Look {
    let mut new = *look;
    if slot != TATTOO {
        new.wear(slot, Some(Worn { item, variant: 0 }));
        return new;
    }
    let places = TATTOO..TATTOO + TATTOOS;
    let has = |w: Option<Worn>| w.is_some_and(|w| w.item == item);
    if let Some(p) = places.clone().find(|&p| has(look.worn[p as usize])) {
        new.worn[p as usize] = None;
    } else {
        let free = places.clone().find(|&p| look.worn[p as usize].is_none()).unwrap_or(places.end - 1);
        new.worn[free as usize] = Some(Worn { item, variant: 0 });
    }
    new
}

pub(crate) fn dollars(n: i64) -> String {
    format!("{}{} $", if n < 0 { "-" } else { "" }, crate::ui::spaced(n.unsigned_abs()))
}

fn wears(look: &Look, item: u32) -> bool {
    look.worn.iter().flatten().any(|w| w.item == item)
}

// ---- the list on the screen --------------------------------------------------------------------

/// A line under the list, for a while.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub text: String,
    pub good: bool,
    at: u64,
}

/// What the player sees and does: the tick offers it and answers what is asked, the keys move
/// through it.
#[derive(Debug, Default)]
pub struct Desk {
    offered: Option<Kind>,
    pub open: bool,
    pub opened_at: u64,
    /// The key that opens it.
    pub key: u8,
    pub pages: Vec<Page>,
    pub page: usize,
    pub focus: usize,
    pub scroll: usize,
    lines: Vec<Line>,
    /// In hand, and on the account once the bank said it.
    pub money: Option<i64>,
    pub bank: Option<i64>,
    /// What was picked, until it is said how it is paid; `pay` is the one pointed at.
    pub paying: Option<Line>,
    pub pay: Pay,
    look: Look,
    /// The player's bag and tools, and how the fence sees them, once he said it.
    pub(crate) kit: Arc<Kit>,
    pub(crate) fence: Option<Seen>,
    /// What Jason and Lucia have left.
    pub(crate) stock: Option<Load>,
    /// Which of [`Desk::amounts`] of a drug is pointed at.
    pub(crate) many: usize,
    note: Option<Note>,
    pub busy: bool,
    wish: Option<(Line, Pay)>,
    held: Vec<u8>,
    /// For a list whose things are shown in three dimensions ([`crate::showcase`]).
    pub fair: crate::showcase::Showcase,
    /// The key held down: since when, and when it counts again.
    press: Option<(u8, u64, u64)>,
}

/// Which keys are ours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// The one that opens the list.
    pub act: bool,
    /// Those that move through it ([`crate::hub::KEYS`]).
    pub panel: bool,
}

static DESK: Mutex<Option<Desk>> = Mutex::new(None);
static BRING: AtomicBool = AtomicBool::new(false);

pub fn desk() -> MutexGuard<'static, Option<Desk>> {
    DESK.lock().unwrap_or_else(|e| e.into_inner())
}

/// `/boutique`: the circle of the shop the player is at comes to their feet.
pub(crate) fn bring_circle() {
    BRING.store(true, Ordering::Relaxed);
}

pub(crate) fn tell_player(text: &str) {
    let line = crate::net::ChatLine { from: "7th".into(), text: text.into(), at: crate::now_ms() };
    TOLD.lock().unwrap_or_else(|e| e.into_inner()).push(line);
}

/// Said to the player and not in the chat yet: whoever says it may hold the lock the chat is behind.
static TOLD: std::sync::Mutex<Vec<crate::net::ChatLine>> = std::sync::Mutex::new(Vec::new());

/// Puts it there; from the overlay, each time it draws.
pub(crate) fn told(chat: &mut VecDeque<crate::net::ChatLine>) {
    chat.extend(TOLD.lock().unwrap_or_else(|e| e.into_inner()).drain(..));
    while chat.len() > crate::net::CHAT_KEPT {
        chat.pop_front();
    }
}

impl Desk {
    pub fn kind(&self) -> Option<Kind> {
        self.offered
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    pub fn note(&self, now: u64) -> Option<&Note> {
        self.note.as_ref().filter(|n| now.saturating_sub(n.at) < NOTE_MS)
    }

    /// The character with a piece on, to be looked at.
    pub(crate) fn seen_in(&self, slot: u8, item: u32) -> Look {
        let mut look = if wears(&self.look, item) { self.look } else { with_piece(&self.look, slot, item) };
        // Without what would be over it.
        let over: &[u8] = match slot {
            TOP | SHIRT | TATTOO => &[JACKET],
            HAIR | HAIR_COLOUR => &[HAT],
            _ => &[],
        };
        over.iter().for_each(|s| look.wear(*s, Some(Worn::default())));
        look
    }

    /// Whether the character wears what a line sells.
    pub fn worn(&self, line: &Line) -> bool {
        matches!(line.give, Give::Piece { item, .. } if wears(&self.look, item))
    }

    /// What the player's group has, for who may spend it.
    pub(crate) fn crew_bank(&self) -> Option<i64> {
        self.fence.as_ref()?.crew.as_ref()?.bank
    }

    /// Why the fence does not sell them this, whatever they have to pay it with.
    pub(crate) fn refused(&self, line: &Line) -> Option<String> {
        let ware = match line.give {
            Give::Ware(ware) => ware,
            Give::Drug(what, _) => {
                let Some(stock) = &self.stock else { return Some("Un instant…".into()) };
                return deal::refused(what, 1, &self.kit, stock.n(what));
            }
            _ => return None,
        };
        let Some(seen) = &self.fence else { return Some("Un instant…".into()) };
        ware.refused(&self.kit, seen.level, seen.crew.as_ref())
    }

    /// The bag as it is now: what is shown of it follows.
    fn carries(&mut self, kit: &Arc<Kit>, fence: Option<Seen>, stock: Option<Load>) {
        if *self.kit == **kit && self.fence == fence && self.stock == stock {
            return;
        }
        (self.kit, self.fence, self.stock) = (kit.clone(), fence, stock);
    }

    /// How many of a drug one may take: 1, 5, 10, and as many as the bag, the money in hand and what
    /// is left allow.
    pub(crate) fn amounts(&self, line: &Line) -> Vec<u32> {
        let (Give::Drug(what, _), Some(stock)) = (line.give, &self.stock) else { return vec![] };
        let most = deal::most(what, &self.kit, stock.n(what), self.money.unwrap_or(0));
        AMOUNTS.into_iter().filter(|n| *n < most).chain((most > 0).then_some(most)).collect()
    }

    pub(crate) fn say(&mut self, text: impl Into<String>, good: bool, now: u64) {
        self.note = Some(Note { text: text.into(), good, at: now });
    }

    fn offer(&mut self, kind: Option<Kind>, look: Look) {
        if self.offered != kind || kind.is_some() && self.look.man != look.man {
            self.close();
            self.pages = kind.map_or_else(Vec::new, |k| sold(k, look.man));
            self.note = None;
        }
        (self.offered, self.look) = (kind, look);
    }

    fn close(&mut self) {
        if self.open && self.offered.is_some_and(crate::showcase::has) {
            crate::showcase::closed();
        }
        (self.open, self.press, self.wish, self.paying) = (false, None, None, None);
        self.lines = Vec::new();
    }

    pub(crate) fn turn_to(&mut self, page: usize) {
        (self.page, self.focus, self.scroll) = (page, 0, 0);
        self.lines = match self.pages.get(page).map(|p| p.1) {
            Some(Stock::Lines(l)) => l.to_vec(),
            Some(Stock::Pieces(slot, price)) => wardrobe::pieces(slot, self.look.man)
                .map(|p| Line { name: p.name, price, give: Give::Piece { slot, item: p.item } })
                .collect(),
            None => Vec::new(),
        };
    }

    fn press(&mut self, key: u8, by: usize, first: bool, now: u64) {
        if let Some(line @ Line { give: Give::Drug(what, _), .. }) = self.paying {
            let all = self.amounts(&line);
            self.many = self.many.min(all.len().saturating_sub(1));
            match (key, all.get(self.many)) {
                (_, None) => self.paying = None,
                (vk::UP | vk::LEFT, _) if first => self.many = (self.many + all.len() - 1) % all.len(),
                (vk::DOWN | vk::RIGHT, _) if first => self.many = (self.many + 1) % all.len(),
                (vk::ENTER, Some(&n)) if first && !self.busy => {
                    self.wish = Some((Line { price: line.price * i64::from(n), give: Give::Drug(what, n), ..line }, Pay::Cash));
                    self.paying = None;
                }
                (vk::ESCAPE | vk::BACK, _) if first => self.paying = None,
                _ => {}
            }
            return;
        }
        if let Some(line) = self.paying {
            match key {
                vk::UP | vk::DOWN | vk::LEFT | vk::RIGHT if first && self.pay != Pay::Crew && !in_cash(&line) => {
                    self.pay = if self.pay == Pay::Cash { Pay::Card } else { Pay::Cash };
                }
                vk::ENTER if first && !self.busy => (self.wish, self.paying) = (Some((line, self.pay)), None),
                vk::ESCAPE | vk::BACK if first => self.paying = None,
                _ => {}
            }
            return;
        }
        let (n, pages) = (self.lines.len(), self.pages.len());
        if let Some(why) = self.lines.get(self.focus).filter(|_| key == vk::ENTER).and_then(|l| self.refused(l)) {
            return if first { self.say(format!("{why}."), false, now) };
        }
        match key {
            vk::UP if self.focus == 0 && first => self.focus = n.saturating_sub(1),
            vk::UP => self.focus = self.focus.saturating_sub(by),
            vk::DOWN if self.focus + 1 >= n => self.focus = if first { 0 } else { self.focus },
            vk::DOWN => self.focus = (self.focus + by).min(n.saturating_sub(1)),
            vk::LEFT if first && pages > 1 => self.turn_to((self.page + pages - 1) % pages),
            vk::RIGHT if first && pages > 1 => self.turn_to((self.page + 1) % pages),
            vk::ENTER if first && !self.busy && self.wish.is_none() => match self.lines.get(self.focus).copied() {
                Some(line @ Line { give: Give::Drug(..), .. }) => match can_pay(&line, Pay::Cash, self) {
                    Ok(()) => (self.paying, self.pay, self.many, self.note) = (Some(line), Pay::Cash, 0, None),
                    Err(why) => self.say(why, false, now),
                },
                Some(line) if line.price > 0 => {
                    let crew = matches!(line.give, Give::Ware(w) if w.sold().tier > 0);
                    self.pay = match () {
                        _ if crew => Pay::Crew,
                        _ if in_cash(&line) => Pay::Cash,
                        _ => Some(self.pay).filter(|p| *p != Pay::Crew).unwrap_or_default(),
                    };
                    (self.paying, self.note) = (Some(line), None);
                }
                line => self.wish = line.map(|l| (l, Pay::Cash)),
            },
            vk::ESCAPE | vk::BACK if first => self.close(),
            _ => {}
        }
    }

    /// The keys held, and the ones the player bound to "interact".
    pub fn poll(&mut self, down: &[u8], act: &[u8], may: bool, now: u64) -> Taken {
        let before = std::mem::replace(&mut self.held, down.to_vec());
        let was_open = self.open;
        self.key = act.first().copied().unwrap_or(0);
        if self.offered.is_none() || self.pages.is_empty() || !may {
            self.close();
            return Taken { act: false, panel: was_open };
        }
        for &key in down.iter().filter(|k| !before.contains(k)) {
            if !self.open {
                if act.contains(&key) {
                    (self.open, self.opened_at) = (true, now);
                    self.turn_to(0);
                    self.fair.reset();
                }
            } else if crate::hub::KEYS.contains(&key) {
                self.press_first(key, now);
            }
        }
        self.go_on(down, now);
        Taken { act: true, panel: self.open || was_open }
    }

    pub(crate) fn press_first(&mut self, key: u8, now: u64) {
        self.press = Some((key, now, now + REPEAT_AFTER_MS));
        self.press(key, 1, true, now);
    }

    /// The key held on to.
    pub(crate) fn go_on(&mut self, down: &[u8], now: u64) {
        if let Some((key, since, at)) = self.press {
            if !down.contains(&key) || !self.open {
                self.press = None;
            } else if now >= at {
                self.press = Some((key, since, now + REPEAT_EVERY_MS));
                self.press(key, if now.saturating_sub(since) > FASTER_AFTER_MS { 5 } else { 1 }, false, now);
            }
        }
    }
}

/// Whether the list is open.
pub(crate) fn is_open() -> bool {
    desk().as_ref().is_some_and(|d| d.open)
}

// ---- the world's side --------------------------------------------------------------------------

/// The place the player is at.
#[derive(Clone, Copy, Debug)]
struct Here {
    kind: Kind,
    /// The game's name of it; 0: from our own list.
    name: u32,
    at: [f32; 3],
    since: u64,
    /// The game's own shop script runs.
    title: bool,
    was_inside: bool,
    was_offered: bool,
    said_again: bool,
    bought: u32,
    spent: i64,
}

/// What shows that the game did what was asked.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sign {
    Has(u32),
    MoreRounds(u32, i32),
    Healthier(f32),
    Whole(Entity),
    On,
}

#[derive(Clone, Copy, Debug)]
struct Sale {
    line: Line,
    pay: Pay,
    sign: Sign,
    until: u64,
}

/// What the bank was asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Errand {
    Balance,
    Pay(Line),
    Withdraw(i64),
    Deposit(i64),
    Register(Pay),
    /// How the fence sees the player, and what is asked of him.
    See,
    Ware(Line, Pay),
    /// What Jason and Lucia have left, and what is bought from them.
    Stock,
    Drug(Line),
}

/// The calls to the bank, one at a time.
#[derive(Debug, Default)]
struct Teller {
    count: u32,
    asked: Option<(u32, Errand, u64)>,
    balance: Option<i64>,
    /// What the fence said last.
    fence: Option<Seen>,
    /// What Jason and Lucia had left last.
    stock: Option<Load>,
    /// When the balance is asked for again.
    next: u64,
}

impl Teller {
    fn ask(&mut self, errand: Errand, kind: Kind, now: u64) -> Call {
        self.count = (self.count + 1) & 0xFFFF;
        let number = CALL_TELLER + self.count;
        (self.asked, self.next) = (Some((number, errand, now + BANK_MS)), now + BALANCE_EVERY_MS);
        let (route, body) = match errand {
            Errand::Balance => ("bank", json!({})),
            Errand::Withdraw(n) => ("bank.withdraw", json!({ "amount": n })),
            Errand::Deposit(n) => ("bank.deposit", json!({ "amount": n })),
            Errand::Register(pay) => {
                let r = dealer::Register { price: dealer::REGISTER_PRICE, card: pay == Pay::Card };
                (dealer::REGISTER, json!(r))
            }
            Errand::See => (yas::SEE, json!({})),
            Errand::Ware(Line { give: Give::Ware(what), .. }, pay) => (yas::BUY, json!(Buy { what, card: pay == Pay::Card })),
            Errand::Stock => (deal::SEE, json!({})),
            Errand::Drug(Line { give: Give::Drug(what, n), .. }) => (deal::BUY, json!(deal::Buy { what, n, card: false })),
            Errand::Ware(line, _) | Errand::Drug(line) | Errand::Pay(line) => {
                let what: String = format!("{}, {}", kind.label(), line.name).chars().take(MOST_WORDS).collect();
                ("bank.pay", json!({ "amount": line.price, "what": what }))
            }
        };
        Call { number, route: route.into(), body: body.to_string() }
    }

    /// Something of the player's is under way.
    fn busy(&self) -> bool {
        self.asked.is_some_and(|a| !matches!(a.1, Errand::Balance | Errand::See | Errand::Stock))
    }

    /// What became of the call: done, refused and why, or no answer.
    fn answer(&mut self, said: &VecDeque<Says>, now: u64) -> Option<(Errand, Result<(), String>)> {
        let (number, errand, until) = self.asked?;
        let result = match said.iter().find(|s| s.number == number) {
            Some(s) if s.ok => {
                let body: Option<Value> = serde_json::from_str(&s.body).ok();
                self.balance = body.as_ref().and_then(|b| b["money"].as_i64()).or(self.balance);
                match errand {
                    Errand::See | Errand::Ware(..) => self.fence = body.and_then(|b| serde_json::from_value(b).ok()),
                    Errand::Stock | Errand::Drug(_) => self.stock = body.and_then(|b| serde_json::from_value::<deal::Seen>(b).ok()).map(|s| s.stock),
                    _ => {}
                }
                Ok(())
            }
            Some(s) => Err(s.body.clone()),
            None if now < until => return None,
            None => Err("no answer".into()),
        };
        self.asked = None;
        Some((errand, result))
    }
}

#[derive(Debug, Default)]
pub struct Shops {
    next: u64,
    scripts_at: u64,
    spots_at: u64,
    spots: Vec<crate::atlas::Spot>,
    points: Vec<Point>,
    /// The cash machines seen on the way, and when to look again.
    machines: Vec<[f32; 3]>,
    machines_at: u64,
    /// Who stands behind the counters, and when to look at them again.
    sellers: Sellers,
    sellers_at: u64,
    /// The last shop near by whose seller is not known, since when; 0: said.
    bare: Option<([f32; 3], u64)>,
    circles: Circles,
    /// The gun shops, which are the game's.
    guns: GunShops,
    /// The fence's place and his people's, and what the player carries for them.
    fence: crate::yas::Places,
    deal: crate::deal::Told,
    kit: Arc<Kit>,
    teller: Teller,
    /// For the server.
    calls: Vec<Call>,
    here: Option<Here>,
    sale: Option<Sale>,
    /// What was paid: the money before, the price, when it is looked at.
    bill: Option<(i64, i64, u64)>,
    said: u32,
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn reach(kind: Kind, inside: bool) -> f32 {
    match kind {
        Kind::Machine => MACHINE_M,
        _ if inside => INSIDE_M,
        _ => OUTSIDE_M,
    }
}

/// The place that serves at `pos`: a cash machine before the shop it is in, then the nearest with
/// something to sell, then any.
fn nearest(spots: &[crate::atlas::Spot], pos: [f32; 3], inside: bool) -> Option<(Kind, u32, [f32; 3])> {
    let ours = PLACES.iter().flat_map(|(kind, at)| at.iter().map(move |p| (*kind, 0, *p)));
    let order = |(kind, _, at): &(Kind, u32, [f32; 3])| {
        let rank = if *kind == Kind::Machine { 0 } else if sold(*kind, true).is_empty() { 2 } else { 1 };
        (rank, flat(*at, pos))
    };
    spots
        .iter()
        .map(|s| (s.kind, s.name, s.at))
        .chain(ours)
        .filter(|(kind, _, at)| (at[2] - pos[2]).abs() <= HEIGHT_M && flat(*at, pos) <= reach(*kind, inside))
        .min_by(|a, b| {
            let (a, b) = (order(a), order(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
}

impl Shops {
    /// What the game's gun shop does with the weapon in hand.
    pub(crate) fn counter(&self, now: u64) -> crate::gunshop::Counter {
        self.guns.counter(now)
    }

    /// Not in the world any more, or somewhere else in it.
    pub fn forget(&mut self) {
        let mut circles = std::mem::take(&mut self.circles);
        circles.forget();
        self.guns.forget();
        *self = Shops {
            guns: std::mem::take(&mut self.guns),
            spots: std::mem::take(&mut self.spots),
            machines: std::mem::take(&mut self.machines),
            sellers: std::mem::take(&mut self.sellers),
            said: self.said,
            fence: std::mem::take(&mut self.fence),
            deal: std::mem::take(&mut self.deal),
            circles,
            // An answer to an old call is not one to a new one.
            teller: Teller { count: self.teller.count, ..Teller::default() },
            ..Shops::default()
        };
        if let Some(d) = desk().as_mut() {
            d.offer(None, Look::default());
        }
    }

    /// Who stands where for the fence, and what the player has on them.
    pub(crate) fn fence(&mut self, places: &crate::yas::Places, kit: &Arc<Kit>) {
        if self.fence != *places {
            self.fence = places.clone();
            self.set_points();
        }
        if !Arc::ptr_eq(&self.kit, kit) {
            self.kit = kit.clone();
        }
    }

    /// Where Jason and Lucia are, and what they have left once someone else bought.
    pub(crate) fn deal(&mut self, told: &crate::deal::Told) {
        let (moved, sold) = (self.deal.pair != told.pair, self.deal.stock != told.stock);
        if moved || sold {
            self.deal = crate::deal::Told { set: Arc::default(), ..told.clone() };
        }
        if let (true, Some(seen)) = (sold, &told.stock) {
            self.teller.stock = Some(seen.stock.clone());
        }
        if moved {
            self.set_points();
        }
    }

    /// Once a frame in freeroam; `ours`: the player is in the character's body, with their money;
    /// `bank`: what the bank said last. What to ask it comes back.
    pub fn step(
        &mut self,
        g: &mut impl Game,
        now: u64,
        ped: Entity,
        body: &mut Body,
        ours: bool,
        bank: &VecDeque<Says>,
    ) -> Vec<Call> {
        if now < self.next {
            return Vec::new();
        }
        self.next = now + LOOK_EVERY_MS;
        let mut desk = desk();
        self.look(g, now, ped, body, ours, bank, desk.get_or_insert_default());
        std::mem::take(&mut self.calls)
    }

    #[allow(clippy::too_many_arguments)]
    fn look(
        &mut self,
        g: &mut impl Game,
        now: u64,
        ped: Entity,
        body: &mut Body,
        ours: bool,
        bank: &VecDeque<Says>,
        d: &mut Desk,
    ) {
        if now >= self.spots_at {
            self.spots_at = now + SPOTS_EVERY_MS;
            let spots = g.spots();
            if self.points.is_empty() || spots != self.spots {
                self.spots = spots;
                self.set_points();
            }
        }
        let (Some(pos), false) = (g.coords(ped), g.is_dead(ped)) else {
            (self.here, self.sale) = (None, None);
            self.circles.forget();
            return d.offer(None, *body.look());
        };
        if now >= self.machines_at {
            self.machines_at = now + MACHINES_EVERY_MS;
            let known = self.machines.len();
            for at in g.machines(pos) {
                if !self.machines.iter().any(|m| (0..3).all(|i| (m[i] - at[i]).abs() < 1.0)) {
                    self.machines.push(at);
                }
            }
            if self.machines.len() > known {
                tracing::info!("online: {} cash machines seen in the streets, the last at {:?}", self.machines.len(), self.machines.last());
                self.set_points();
            }
        }
        if now >= self.sellers_at {
            self.sellers_at = now + SELLERS_EVERY_MS;
            if let Some(people) = g.streets(pos, SELLERS_M)
                && self.sellers.look(g, now, &people)
            {
                self.set_points();
            }
        }
        let f = g.facts(ped);
        self.banked(g, now, bank, d);
        self.settle(g, now, ped, body, &f, d);
        self.arrive(g, now, ped, pos, &f);
        if self.guns.step(g, now, pos, f.inside, &self.spots, &self.points)
            && let Some(here) = &self.here
        {
            tell(g, ped, here, &f, pos, "no shop of the game's at");
        }
        if BRING.swap(false, Ordering::Relaxed) {
            self.guns.ask_ours();
            match self.circles.bring(&self.points, pos, INSIDE_M) {
                Some(kind) => tell_player(&format!("{} : le cercle est maintenant à tes pieds", kind.label())),
                None => tell_player("aucun commerce ni distributeur près de toi : approche-toi encore"),
            }
        }
        let open = self.open(g, now, pos);
        let circle = self.circles.step(g, now, pos, &open, !crate::ui::map_shows());
        let Some(circle) = circle else {
            d.offer(None, *body.look());
            return self.stay(g, now, ped, pos, &f);
        };
        let kind = circle.kind;
        let served = for_vehicles(kind) == f.vehicle.is_some();
        let calm = f.stars == 0 && !f.threat && !f.arrested;
        // Being dressed is not being "ours": the list stays while what was bought goes on.
        // Where the game's own shop runs, it sells; the account at the banks is on the server alone.
        // At a gun shop its circle being there says that it does not.
        let title = self.here.is_some_and(|h| h.title && h.kind == kind) && !matches!(kind, Kind::Bank | Kind::Machine) && (kind != Kind::Guns || self.guns.off);
        let offered = served && calm && !title && (ours || self.sale.is_some());
        if let Some(here) = self.here.as_mut().filter(|_| offered)
            && !std::mem::replace(&mut here.was_offered, true)
        {
            tracing::info!("online: in the circle of the {kind:?}: our list offered");
        }
        d.offer(offered.then_some(kind), *body.look());
        if matches!(kind, Kind::Fence | Kind::Deal) {
            d.carries(&self.kit, self.teller.fence.clone(), self.teller.stock.clone());
        }
        let (errand, knows) = match kind {
            Kind::Fence => (Errand::See, self.teller.fence.is_some()),
            Kind::Deal => (Errand::Stock, self.teller.stock.is_some()),
            _ => (Errand::Balance, self.teller.balance.is_some()),
        };
        if offered && self.teller.asked.is_none() && (!knows || d.open) && now >= self.teller.next {
            let call = self.teller.ask(errand, kind, now);
            self.calls.push(call);
        }
        if offered && crate::showcase::has(kind) {
            d.fair.at = circle.at;
            d.fair.hand = g.held_weapon(ped);
            if d.open {
                let sold = d.lines().iter().filter_map(|l| if let Give::Weapon { item, .. } = l.give { Some(item) } else { None });
                d.fair.owned = sold.filter(|i| g.has_weapon(ped, *i)).collect();
            }
        }
        (d.money, d.bank) = (g.money(), self.teller.balance);
        d.busy = self.sale.is_some() || self.bill.is_some() || self.teller.busy();
        if let Some((line, pay)) = d.wish.take().filter(|_| offered && !d.busy) {
            let done = match line.give {
                Give::Withdraw(_) | Give::Deposit(_) => self.change_cash(line.give, kind, d, now),
                Give::Register => can_pay(&line, pay, d).map(|()| {
                    tracing::info!("online: asked for this vehicle to be in the player's name");
                    let call = self.teller.ask(Errand::Register(pay), kind, now);
                    self.calls.push(call);
                }),
                Give::Ware(_) => can_pay(&line, pay, d).map(|()| {
                    let call = self.teller.ask(Errand::Ware(line, pay), kind, now);
                    self.calls.push(call);
                }),
                Give::Drug(..) => can_pay(&line, Pay::Cash, d).map(|()| {
                    let call = self.teller.ask(Errand::Drug(line), kind, now);
                    self.calls.push(call);
                }),
                _ => self.sell(g, now, ped, body, &f, (line, pay), d).map(|sale| self.sale = Some(sale)),
            };
            match done {
                Ok(()) => d.busy = true,
                Err(why) => d.say(why, false, now),
            }
        }
        self.stay(g, now, ped, pos, &f);
    }

    fn set_points(&mut self) {
        self.points = points(&self.spots, &self.machines, |k| !sold(k, true).is_empty());
        self.sellers.place(&mut self.points);
        self.points.extend(self.fence.all().map(|[x, y, z, h]| {
            let (sin, cos) = h.sin_cos();
            Point { kind: Kind::Fence, at: [x, y, z], stand: Some([x - sin * yas::FRONT_M, y + cos * yas::FRONT_M, z]) }
        }));
        self.points.extend(crate::deal::fronts(self.deal.pair).into_iter().map(|(at, stand)| Point { kind: Kind::Deal, at, stand: Some(stand) }));
    }

    /// The points that have their circle: never a shop's door. One whose seller is not known yet has
    /// none, unless the player put it somewhere (`/boutique`).
    fn open(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3]) -> Vec<Point> {
        let mut open = Vec::new();
        let mut bare = None;
        for p in self.points.iter().filter(|p| self.guns.is_ours(p)) {
            if p.stand.is_some() || !has_seller(p.kind) || self.circles.is_moved(p) {
                open.push(*p);
            } else if flat(p.at, pos) <= DOOR_M {
                bare = Some(*p);
            }
        }
        // Whoever stands there is said once, for the table of sellers.
        match (bare, self.bare) {
            (Some(p), Some((at, since))) if p.at == at => {
                if since != 0 && now.saturating_sub(since) >= DOOR_MS {
                    self.bare = Some((at, 0));
                    let mut people = g.streets(pos, DOOR_M).unwrap_or_default();
                    people.retain(|n| n.kind == crate::crowd::Kind::Person && !n.player && n.ride.is_none());
                    let people: Vec<String> = people
                        .iter()
                        .take(24)
                        .map(|n| format!("{:#018x} at {:.1?}{}", n.model, n.pos, if n.mission { " (kept)" } else { "" }))
                        .collect();
                    tracing::info!("online: no seller known at the {:?} at {at:?}, no circle; people near: {}", p.kind, people.join(", "));
                }
            }
            (Some(p), _) => self.bare = Some((p.at, now.max(1))),
            (None, _) => {}
        }
        open
    }

    /// What the log says of the place the player stays at.
    fn stay(&mut self, g: &mut impl Game, now: u64, ped: Entity, pos: [f32; 3], f: &Facts) {
        let Some(mut here) = self.here else { return };
        here.was_inside |= f.inside;
        if now >= self.scripts_at {
            self.scripts_at = now + SCRIPTS_EVERY_MS;
            let runs = g.running_scripts().iter().any(|(_, h)| title_scripts(here.kind).contains(h));
            if runs != here.title {
                here.title = runs;
                tracing::info!("online: at the {:?}: the game's own shop script {}", here.kind, if runs { "runs" } else { "ended" });
            }
        }
        if now.saturating_sub(here.since) >= SAID_AGAIN_MS
            && !std::mem::replace(&mut here.said_again, true)
            && self.said <= PLACES_SAID
        {
            tell(g, ped, &here, f, pos, "still at");
        }
        self.here = Some(here);
    }

    /// Cash out of the account or into it: the bank does it, the game then books what is due.
    fn change_cash(&mut self, give: Give, kind: Kind, d: &Desk, now: u64) -> Result<(), String> {
        let bank = d.bank.ok_or("Ta banque ne répond pas. Réessaie dans un instant.")?;
        let money = d.money.ok_or("Ton argent n'est pas lisible pour l'instant.")?;
        let (n, has, wher) = match give {
            Give::Withdraw(n) => (n, bank, "sur ton compte"),
            Give::Deposit(n) => (n, money, "en main"),
            _ => return Err(String::new()),
        };
        let n = if n == ALL { has } else { n };
        if has <= 0 {
            return Err(format!("Tu n'as rien {wher}."));
        }
        if n > has {
            return Err(format!("Tu n'as que {} {wher}.", dollars(has)));
        }
        let errand = if matches!(give, Give::Withdraw(_)) { Errand::Withdraw(n) } else { Errand::Deposit(n) };
        tracing::info!("online: asked the bank: {errand:?}");
        let call = self.teller.ask(errand, kind, now);
        self.calls.push(call);
        Ok(())
    }

    /// What the bank answered.
    fn banked(&mut self, g: &mut impl Game, now: u64, said: &VecDeque<Says>, d: &mut Desk) {
        let Some((errand, result)) = self.teller.answer(said, now) else { return };
        match (errand, result) {
            (Errand::Balance | Errand::See | Errand::Stock, Ok(())) => {}
            (Errand::Drug(line), Ok(())) => {
                let n = if let Give::Drug(_, n) = line.give { n } else { 1 };
                d.say(format!("{} × {n} : {} en espèces", line.name, dollars(line.price)), true, now);
            }
            (Errand::Drug(_), Err(why)) => {
                tracing::warn!("online: Jason and Lucia say no: {why}");
                let text = match why.strip_prefix(deal::WHY) {
                    Some(why) => format!("{why}."),
                    None if why == "no answer" => "Ils ne répondent pas : regarde ton argent et ton sac.".into(),
                    None => "Le serveur a refusé : réessaie dans quelques secondes.".into(),
                };
                d.say(text, false, now);
                // Someone else may have been quicker.
                self.teller.next = now;
            }
            (Errand::Ware(line, _), Ok(())) => d.say(format!("{} : {}", line.name, dollars(line.price)), true, now),
            (Errand::Ware(..), Err(why)) => {
                tracing::warn!("online: the fence says no: {why}");
                let text = match why.strip_prefix(yas::WHY) {
                    Some(why) => format!("{why}."),
                    None if why == "no answer" => "Yasmani ne répond pas : regarde ton argent et ton sac.".into(),
                    None => "Le serveur a refusé : réessaie dans quelques secondes.".into(),
                };
                d.say(text, false, now);
            }
            (Errand::Balance | Errand::See | Errand::Stock, Err(why)) => tracing::warn!("online: the bank did not say the balance: {why}"),
            (Errand::Pay(line), Ok(())) => {
                tracing::info!("online: paid {} dollars by card", line.price);
                d.say(format!("{} : {} par carte", line.name, dollars(line.price)), true, now);
            }
            (Errand::Withdraw(n), Ok(())) => d.say(format!("{} retirés", dollars(n)), true, now),
            (Errand::Deposit(n), Ok(())) => d.say(format!("{} déposés", dollars(n)), true, now),
            (Errand::Register(_), Ok(())) => {
                d.say("Ce véhicule est à ton nom : tu peux le ranger dans ton garage.", true, now);
            }
            (Errand::Register(_), Err(why)) => {
                tracing::warn!("online: the vehicle is not registered: {why}");
                let why = match why.strip_prefix(dealer::WHY) {
                    Some(why) => {
                        let mut c = why.chars();
                        c.next().map(|f| f.to_uppercase().chain(c).collect::<String>() + ".").unwrap_or_default()
                    }
                    None if why == "no answer" => "Le serveur ne répond pas : regarde tes véhicules sur ton téléphone.".into(),
                    None => "Le serveur a refusé : réessaie dans quelques secondes.".into(),
                };
                d.say(why, false, now);
            }
            (errand, Err(why)) => {
                tracing::warn!("online: the bank says no to {errand:?}: {why}");
                match errand {
                    // It may have been paid: the phone tells.
                    _ if why == "no answer" => d.say("La banque ne répond pas : vérifie ton compte sur ton téléphone.", false, now),
                    Errand::Pay(line) if g.money().is_some_and(|m| m >= line.price) => {
                        self.pay_cash(g, now, line.price);
                        d.say(format!("Carte refusée : {} payés en espèces", dollars(line.price)), false, now);
                    }
                    Errand::Pay(_) => d.say("Carte refusée.", false, now),
                    _ => d.say("La banque a refusé. Réessaie dans quelques secondes.", false, now),
                }
            }
        }
    }

    fn pay_cash(&mut self, g: &mut impl Game, now: u64, price: i64) {
        let before = g.money().unwrap_or(0);
        g.change_money(-price);
        self.bill = Some((before, price, now + BOOKED_MS));
    }

    /// Which place the player is at, and a line about each new one.
    fn arrive(&mut self, g: &mut impl Game, now: u64, ped: Entity, pos: [f32; 3], f: &Facts) {
        let same = |h: &Here, kind: Kind, at: [f32; 3]| {
            h.kind == kind && flat(h.at, at) <= if kind == Kind::Machine { MACHINE_M } else { SAME_M }
        };
        let found = nearest(&self.spots, pos, f.inside);
        if let Some(h) = &self.here {
            let machine = found.is_some_and(|n| n.0 == Kind::Machine && h.kind != Kind::Machine);
            let stays = flat(h.at, pos) <= reach(h.kind, f.inside) + LEFT_M && (h.at[2] - pos[2]).abs() <= HEIGHT_M;
            if !machine && (stays || found.is_some_and(|(kind, _, at)| same(h, kind, at))) {
                return;
            }
            if h.was_offered || h.title || h.said_again {
                tracing::info!(
                    "online: left the {:?} after {} s: {}, {}, our list {}, {} bought for {} dollars",
                    h.kind,
                    now.saturating_sub(h.since) / 1000,
                    if h.was_inside { "was inside" } else { "never inside" },
                    if h.title { "the game's shop script ran" } else { "no shop script of the game" },
                    if h.was_offered { "offered" } else { "not offered" },
                    h.bought,
                    h.spent
                );
            }
        }
        self.here = found.map(|(kind, name, at)| Here {
            kind,
            name,
            at,
            since: now,
            title: false,
            was_inside: f.inside,
            was_offered: false,
            said_again: false,
            bought: 0,
            spent: 0,
        });
        self.scripts_at = 0;
        if let Some(h) = &self.here {
            self.said += 1;
            if self.said <= PLACES_SAID {
                tell(g, ped, h, f, pos, "at");
            }
        }
    }

    /// Asks the game for what was picked.
    #[allow(clippy::too_many_arguments)]
    fn sell(
        &mut self,
        g: &mut impl Game,
        now: u64,
        ped: Entity,
        body: &mut Body,
        f: &Facts,
        (line, pay): (Line, Pay),
        d: &Desk,
    ) -> Result<Sale, String> {
        can_pay(&line, pay, d)?;
        let mut wait = DONE_MS;
        let sign = match line.give {
            Give::Withdraw(_) | Give::Deposit(_) | Give::Register | Give::Ware(_) | Give::Drug(..) => return Err(String::new()),
            Give::Weapon { item, rounds } => {
                if g.has_weapon(ped, item) {
                    return Err("Tu l'as déjà.".into());
                }
                g.give_weapon(ped, item, rounds);
                Sign::Has(item)
            }
            Give::Rounds(n) => {
                let held = g.held_weapon(ped).ok_or("Prends en main l'arme à recharger.")?;
                let (has, most) = g.rounds(ped, held).ok_or("Cette arme ne prend pas de munitions.")?;
                if has >= most {
                    return Err("Tu ne peux pas en porter plus.".into());
                }
                g.raise_rounds(ped, held, has.saturating_add(n).min(most));
                Sign::MoreRounds(held, has)
            }
            Give::Heal(part) => {
                let health = f.health.ok_or("Rien à te servir pour l'instant.")?;
                if health >= 0.995 {
                    return Err("Tu es déjà en pleine forme.".into());
                }
                g.heal(ped, part as f32 / 100.0);
                Sign::Healthier(health)
            }
            Give::Repair => {
                let (vehicle, whole) = f.vehicle.ok_or("Viens avec un véhicule.")?;
                if whole >= 0.995 {
                    return Err("Le véhicule est en bon état.".into());
                }
                g.repair(vehicle);
                Sign::Whole(vehicle)
            }
            Give::Piece { slot, item } => {
                let look = with_piece(body.look(), slot, item);
                if look == *body.look() {
                    return Err("Tu le portes déjà.".into());
                }
                if !body.try_on(look) {
                    return Err("Cela ne va pas avec ta tenue : change-la d'abord avec /perso.".into());
                }
                wait = PUT_ON_MS;
                Sign::On
            }
        };
        tracing::info!("online: asked for \"{}\" at {} dollars, {pay:?} ({:?})", line.name, line.price, line.give);
        Ok(Sale { line, pay, sign, until: now + wait })
    }

    /// What was asked came: it is paid. It did not: nothing is.
    fn settle(&mut self, g: &mut impl Game, now: u64, ped: Entity, body: &mut Body, f: &Facts, d: &mut Desk) {
        if let Some((before, price, at)) = self.bill
            && now >= at
        {
            self.bill = None;
            g.show_money();
            match g.money() {
                Some(is) if is > before - price => tracing::warn!("online: {price} dollars to pay: {before} before, {is} after"),
                is => tracing::info!("online: paid {price} dollars: {before} before, {is:?} after"),
            }
        }
        let Some(sale) = self.sale else { return };
        let done = match sale.sign {
            Sign::Has(weapon) => g.has_weapon(ped, weapon).then_some(true),
            Sign::MoreRounds(weapon, had) => g.rounds(ped, weapon).is_some_and(|r| r.0 > had).then_some(true),
            Sign::Healthier(was) => f.health.is_some_and(|h| h > was).then_some(true),
            Sign::Whole(vehicle) => f.vehicle.is_some_and(|(v, whole)| v == vehicle && whole >= 0.995).then_some(true),
            Sign::On => body.tried(),
        };
        let done = done.or((now >= sale.until).then_some(false));
        let Some(done) = done else { return };
        self.sale = None;
        let line = sale.line;
        if !done {
            tracing::warn!("online: \"{}\" did not come ({:?}): not paid", line.name, line.give);
            return d.say("La vente n'a pas pu se faire : rien n'est débité.", false, now);
        }
        match sale.pay {
            Pay::Cash => {
                self.pay_cash(g, now, line.price);
                d.say(format!("{} : {}", line.name, dollars(line.price)), true, now);
            }
            // What the game gives is never the group's to pay.
            Pay::Card | Pay::Crew => {
                let kind = d.kind().or(self.here.map(|h| h.kind)).unwrap_or(Kind::Grocery);
                let call = self.teller.ask(Errand::Pay(line), kind, now);
                self.calls.push(call);
            }
        }
        if let Some(h) = &mut self.here {
            (h.bought, h.spent) = (h.bought + 1, h.spent + line.price);
        }
        tracing::info!("online: bought \"{}\" for {} dollars", line.name, line.price);
    }
}

/// All a shop that does not answer has to go on.
fn tell(g: &mut impl Game, ped: Entity, h: &Here, f: &Facts, pos: [f32; 3], how: &str) {
    let p = g.place_facts(h.name, h.at);
    let hex = |v: Option<u32>| v.map_or("?".to_string(), |v| format!("{v:x}"));
    let yes = |v: Option<bool>| v.map_or("?", |v| if v { "on" } else { "off" });
    let scripts: Vec<String> = g.running_scripts().iter().map(|(_, h)| format!("{h:08x}")).collect();
    tracing::info!(
        "online: {how} a place ({:?}, {}), {:.0} m from it, {}, {}, {} star(s); the game's place {:08x}: under {}, kind {}, flags {}, shop {}, {}, program {} {}; \
         systems: shops {}, cash machines {}; taken for {}, ways {:x?}; scripts {}",
        h.kind,
        if h.name == 0 { "of our list".to_string() } else { format!("{:08x}", h.name) },
        flat(h.at, pos),
        if f.inside { "inside" } else { "outside" },
        if f.vehicle.is_some() { "in a vehicle" } else { "on foot" },
        f.stars,
        p.name,
        hex(p.category),
        hex(p.kind),
        hex(p.flags),
        hex(p.program),
        hex(p.second),
        if p.own { yes(p.own_on) } else { "none" },
        if p.own_live == Some(true) { "there" } else { "not there" },
        yes(p.shops_on),
        yes(p.machines_on),
        hex(p.character),
        g.ways_of(ped),
        scripts.join(" ")
    );
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::atlas::Spot;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::wardrobe::MAN;

    const E: u8 = b'E';
    const SHOP: [f32; 3] = [15_000.0, 15_000.0, 10.0];

    /// One's own list as the screen gets it, after these keys.
    pub(crate) fn shown(kind: Kind, keys: &[&[u8]]) -> Desk {
        let mut d = Desk::default();
        d.offer(Some(kind), Look::plain(MAN));
        (d.money, d.bank) = (Some(345), Some(12_345));
        d.poll(&[], &[E], true, 9_000);
        keys.iter().for_each(|k| _ = d.poll(k, &[E], true, 9_000));
        d
    }

    struct Run {
        g: FakeGame,
        s: Shops,
        d: Desk,
        b: Body,
        now: u64,
        /// The account; `None`: the bank does not answer. What it was asked and has said.
        bank: Option<i64>,
        calls: Vec<Call>,
        said: VecDeque<Says>,
    }

    impl Run {
        /// Someone with 1000 dollars, and 300 on their account, in the circle of a shop.
        fn at(kind: Kind) -> Run {
            let mut g = FakeGame::in_world();
            g.money = Some(1_000);
            g.facts = Facts { health: Some(0.5), inside: true, ..Facts::default() };
            g.spots = vec![Spot { name: 7, kind, at: SHOP }];
            g.coords.insert(g.player.unwrap(), [SHOP[0] + 1.0, SHOP[1], SHOP[2] + 1.0]);
            g.ground = Some(SHOP[2]);
            let (d, b) = (Desk::default(), Body::new(Look::plain(MAN)));
            // Its seller is known.
            let mut s = Shops::default();
            // These are about our own list.
            s.guns.off = true;
            if has_seller(kind) {
                s.sellers = Sellers::with(kind, SHOP);
            }
            Run { g, s, d, b, now: 0, bank: Some(300), calls: Vec::new(), said: VecDeque::new() }
        }

        fn pass(&mut self, ms: u64) {
            for _ in 0..ms / 250 {
                self.now += 250;
                let me = self.g.player.unwrap();
                self.s.look(&mut self.g, self.now, me, &mut self.b, true, &self.said, &mut self.d);
                self.answer();
            }
        }

        /// The bank, as the server does it.
        fn answer(&mut self) {
            for c in std::mem::take(&mut self.s.calls) {
                let n = serde_json::from_str::<Value>(&c.body).unwrap()["amount"].as_i64().unwrap_or(0);
                if let Some(has) = self.bank.as_mut().filter(|_| c.route != dealer::REGISTER) {
                    let by = match c.route.as_str() {
                        "bank" => 0,
                        "bank.deposit" => n,
                        _ => -n,
                    };
                    let ok = *has + by >= 0;
                    if ok {
                        *has += by;
                        let cash = if c.route == "bank.pay" { 0 } else { -by };
                        self.g.money = self.g.money.map(|m| m + cash);
                    }
                    let body = if ok { json!({ "money": *has }).to_string() } else { "not enough money".into() };
                    self.said.push_back(Says { number: c.number, ok, body });
                }
                self.calls.push(c);
            }
        }

        fn stand(&mut self, x: f32) {
            self.g.coords.insert(self.g.player.unwrap(), [SHOP[0] + x, SHOP[1], SHOP[2] + 1.0]);
        }

        fn tap(&mut self, key: u8) -> Taken {
            let t = self.d.poll(&[key], &[E], true, self.now);
            self.d.poll(&[], &[E], true, self.now);
            t
        }

        /// The first line of a name on any page, picked and paid in cash.
        fn pick(&mut self, name: &str) {
            self.pick_and(name, Pay::Cash);
        }

        fn pick_and(&mut self, name: &str, pay: Pay) {
            self.d.close();
            self.tap(E);
            for _ in 0..self.d.pages.len() {
                if let Some(i) = self.d.lines().iter().position(|l| l.name == name) {
                    (0..i).for_each(|_| _ = self.tap(vk::DOWN));
                    self.tap(vk::ENTER);
                    if self.d.paying.is_some() {
                        if self.d.pay != pay {
                            self.tap(vk::DOWN);
                        }
                        self.tap(vk::ENTER);
                    }
                    return;
                }
                self.tap(vk::RIGHT);
            }
            panic!("no {name}");
        }

        fn note(&self) -> &str {
            self.d.note(self.now).map_or("", |n| &n.text)
        }
    }

    #[test]
    fn the_circle_of_a_shop_is_in_front_of_its_seller() {
        let mut r = Run::at(Kind::Grocery);
        r.s.sellers = Sellers::default();
        r.stand(1.0);
        r.pass(30_000);
        assert_eq!((r.d.kind(), r.s.circles.there()), (None, 0), "none at the door, however long");
        let model = 0xDA82_F898_AF0D_7473;
        r.g.street.push(crate::crowd::Near {
            handle: [9, 9],
            id: 9,
            kind: crate::crowd::Kind::Person,
            model,
            pos: [SHOP[0] + 12.0, SHOP[1], SHOP[2] + 1.0],
            heading: 90.0,
            mission: false,
            player: false,
            dead: false,
            train: false,
            ride: None,
        });
        r.pass(5_000);
        assert_eq!((r.d.kind(), r.s.circles.there()), (None, 1), "at the counter, not at the door");
        r.stand(10.0);
        r.pass(500);
        assert_eq!(r.d.kind(), Some(Kind::Grocery));
        // The seller gone, the circle stays.
        r.g.street.clear();
        r.pass(20_000);
        assert_eq!((r.d.kind(), r.s.circles.there()), (Some(Kind::Grocery), 1));
    }

    /// Someone in front of the fence, who sees them like this.
    fn at_fence(kit: Kit, seen: &Seen) -> Run {
        let mut r = Run::at(Kind::Guns);
        r.s.sellers = Sellers::default();
        r.g.spots.clear();
        r.bank = None;
        let [x, y, z] = SHOP;
        // One of his people: the same as he.
        r.s.fence(&crate::yas::Places { him: None, people: vec![[x + 1.0, y - yas::FRONT_M, z, 0.0]] }, &Arc::new(kit));
        r.pass(1_000);
        assert_eq!((r.d.kind(), r.route()), (Some(Kind::Fence), yas::SEE));
        r.says(true, json!(seen));
        r
    }

    impl Run {
        fn route(&self) -> &str {
            &self.calls.last().unwrap().route
        }

        fn says(&mut self, ok: bool, body: Value) {
            let number = self.calls.last().unwrap().number;
            let body = body.as_str().map_or_else(|| body.to_string(), String::from);
            self.said.push_back(Says { number, ok, body });
            self.pass(250);
        }
    }

    #[test]
    fn the_fence_sells_for_cash_to_whom_he_may_and_the_server_takes_it() {
        let crew = |tier, bank| Some(yas::Crew { tier, bank });
        let seen = Seen { money: 9_000, level: 5, pays: 100, crew: crew(1, Some(60_000)) };
        let mut r = at_fence(Kit::default(), &seen);
        r.g.money = Some(2_000);
        r.pick("Pied-de-biche");
        r.pass(250);
        let price = Tool::Crowbar.sold().price;
        assert_eq!(r.calls.last().map(|c| (&*c.route, serde_json::from_str::<Buy>(&c.body).unwrap())), Some((yas::BUY, Buy { what: Ware::Tool(Tool::Crowbar), card: false })));
        // The server takes it from the cash, and the game books that as any due.
        r.says(true, json!(seen));
        assert!(r.note().starts_with("Pied-de-biche") && r.d.bank == Some(9_000), "{}", r.note());
        r.g.money = Some(2_000 - price);
        // Neither asked for nor paid.
        let asked = r.calls.len();
        r.pick("Cloneur de clé");
        assert_eq!(r.note(), "Niveau 35 requis.");
        assert!(r.d.paying.is_none());
        r.pick("Petit sac");
        r.pass(250);
        assert!(r.note().starts_with("Il te manque") && r.calls.len() == asked, "{}", r.note());
    }

    #[test]
    fn the_fence_sells_and_buys_nothing() {
        let mut r = at_fence(Kit { bag: Some(Bag::Small), ..Kit::default() }, &Seen::default());
        r.tap(E);
        let pages: Vec<&str> = r.d.pages.iter().map(|p| p.0).collect();
        assert_eq!(pages, ["Sacs", "Outils"]);
    }

    #[test]
    fn a_drug_is_bought_by_the_dozen_for_cash_and_only_what_one_can_carry() {
        let mut r = Run::at(Kind::Guns);
        r.s.sellers = Sellers::default();
        r.g.spots.clear();
        r.bank = None;
        let [x, y, z] = SHOP;
        let pair = Some([[x + 0.4, y - deal::FRONT_M, z, 0.0], [x + 1.5, y - deal::FRONT_M, z, 0.0]]);
        let mut told = crate::deal::Told { pair, ..Default::default() };
        r.s.deal(&told);
        r.pass(1_000);
        assert_eq!((r.d.kind(), r.route()), (Some(Kind::Deal), deal::SEE));
        let left = |n: u32| json!(deal::Seen { stock: Load([(Loot::Weed, n), (Loot::Joint, 9)].into()) });
        r.says(true, left(25));
        r.g.money = Some(4_000);
        r.pick("Herbe");
        assert_eq!((r.note(), r.d.paying), ("Il te faut un sac.".into(), None));
        r.s.kit = Arc::new(Kit { bag: Some(Bag::Small), ..Kit::default() });
        r.pass(250);
        // 9 is all one can pay: no ten.
        r.tap(vk::ENTER);
        let weed = r.d.paying.unwrap();
        assert_eq!((weed.price, r.d.amounts(&weed)), (425, vec![1, 5, 9]));
        r.tap(vk::RIGHT);
        r.tap(vk::ENTER);
        r.pass(250);
        let asked = r.calls.last().map(|c| (c.route.clone(), serde_json::from_str::<deal::Buy>(&c.body).unwrap())).unwrap();
        assert_eq!(asked, (deal::BUY.into(), deal::Buy { what: Loot::Weed, n: 5, card: false }));
        r.says(true, left(20));
        assert_eq!((&*r.note(), r.d.stock.as_ref().unwrap().n(Loot::Weed)), ("Herbe × 5 : 2 125 $ en espèces", 20));
        // Someone else was quicker: said at once to who stands there.
        told.stock = Some(Arc::new(deal::Seen { stock: Load([(Loot::Joint, 9)].into()) }));
        r.s.deal(&told);
        r.pass(250);
        r.tap(vk::ENTER);
        assert!(r.note().contains("reviens plus tard") && r.d.paying.is_none(), "{}", r.note());
        r.g.money = Some(3);
        r.pick("Joint");
        r.pass(250);
        assert!(r.note().starts_with("Il te manque") && r.d.paying.is_none(), "{}", r.note());
    }

    /// Jason and Lucia's list on one of its pages.
    pub(crate) fn dealt(page: usize, focus: usize, bag: Option<Bag>) -> Desk {
        let mut d = Desk::default();
        d.offer(Some(Kind::Deal), Look::plain(MAN));
        let mut stock = Load::default();
        deal::DRUGS.iter().for_each(|l| stock.add(*l, deal::full(*l)));
        stock.take(Loot::Ecstasy, 99);
        d.carries(&Arc::new(Kit { bag, ..Kit::default() }), None, Some(stock));
        d.money = Some(23_450);
        d.poll(&[], &[E], true, 9_000);
        d.poll(&[E], &[E], true, 9_000);
        d.turn_to(page);
        d.focus = focus;
        d
    }

    /// The list of the fence on one of its pages.
    pub(crate) fn fenced(page: usize, focus: usize, tier: u8, level: u16) -> Desk {
        let mut d = Desk::default();
        d.offer(Some(Kind::Fence), Look::plain(MAN));
        let kit = Kit { bag: Some(Bag::Small), tools: vec![(Tool::Crowbar, 11)], ..Kit::default() };
        d.carries(&Arc::new(kit), Some(Seen { money: 84_000, level, pays: 110, crew: Some(yas::Crew { tier, bank: Some(61_000) }) }), None);
        (d.money, d.bank) = (Some(3_450), Some(84_000));
        d.poll(&[], &[E], true, 9_000);
        d.poll(&[E], &[E], true, 9_000);
        d.turn_to(page);
        d.focus = focus;
        d
    }

    #[test]
    fn a_circle_the_player_puts_down_needs_no_seller() {
        let mut r = Run::at(Kind::Clothes);
        r.s.sellers = Sellers::default();
        r.stand(6.0);
        r.pass(1_000);
        assert!(r.s.circles.there() == 0);
        let me = r.g.coords[&r.g.player.unwrap()];
        assert_eq!(r.s.circles.bring(&r.s.points, me, INSIDE_M), Some(Kind::Clothes));
        r.pass(1_000);
        assert_eq!((r.d.kind(), r.s.circles.there()), (Some(Kind::Clothes), 1));
    }

    #[test]
    fn a_shop_serves_in_its_circle_and_nowhere_else() {
        let mut r = Run::at(Kind::Grocery);
        r.stand(5.0);
        r.pass(20_000);
        assert_eq!((r.d.kind(), r.s.circles.there()), (None, 1), "in the shop, not in the circle");
        assert_eq!(r.tap(E), Taken::default(), "the key is the game's");
        r.stand(1.0);
        r.pass(250);
        assert_eq!(r.d.kind(), Some(Kind::Grocery));
        assert_eq!(r.tap(E), Taken { act: true, panel: true });
        r.stand(3.0);
        r.pass(250);
        assert!(r.d.kind().is_none() && !r.d.open, "out of it, the line and the list go");
        r.stand(0.0);
        r.g.facts.stars = 1;
        r.pass(250);
        assert_eq!(r.d.kind(), None, "not with the police around");
        r.g.facts.stars = 0;
        r.pass(250);
        assert_eq!(r.d.kind(), Some(Kind::Grocery));
        r.stand(90.0);
        r.pass(250);
        assert!(r.s.here.is_none() && r.s.circles.there() == 0);
    }

    #[test]
    fn where_the_games_own_shop_runs_ours_sells_nothing() {
        for (kind, ours) in [(Kind::Grocery, None), (Kind::Guns, None), (Kind::Machine, Some(Kind::Machine))] {
            let mut r = Run::at(kind);
            r.pass(500);
            assert_eq!(r.d.kind(), Some(kind));
            r.g.scripts.push((9, WORLD_SHOPS));
            r.pass(SCRIPTS_EVERY_MS + 500);
            assert_eq!(r.d.kind(), ours, "{kind:?}");
            r.g.scripts.clear();
            r.pass(SCRIPTS_EVERY_MS + 500);
            assert_eq!(r.d.kind(), Some(kind), "{kind:?}: ended, ours again");
        }
    }

    #[test]
    fn a_card_pays_from_the_account_and_leaves_the_cash() {
        let mut r = Run::at(Kind::Guns);
        r.pass(500);
        assert_eq!(r.d.bank, Some(300));
        r.pick_and("Batte de baseball", Pay::Card);
        r.pass(4_000);
        assert_eq!((r.bank, r.g.money, r.note()), (Some(255), Some(1_000), "Batte de baseball : 45 $ par carte"));
        let pay = r.calls.iter().find(|c| c.route == "bank.pay").unwrap();
        assert_eq!(serde_json::from_str::<Value>(&pay.body).unwrap(), json!({ "amount": 45, "what": "Armurerie, Batte de baseball" }));
        r.pick_and("Girardi ES9", Pay::Card);
        r.pass(250);
        assert_eq!((r.note(), r.g.weapons.len()), ("Il te manque 245 $ sur ton compte.", 1));
        // The account was emptied since it was read: what came is paid in cash.
        r.bank = Some(10);
        r.pick_and("Masse", Pay::Card);
        r.pass(4_000);
        assert_eq!((r.bank, r.g.money), (Some(10), Some(930)), "{}", r.note());
        // Nobody answers: it is said, and nothing else is taken.
        r.pass(11_000);
        (r.bank, r.d.bank, r.s.teller.balance) = (None, Some(300), Some(300));
        r.pick_and("Machette", Pay::Card);
        r.pass(3_000);
        assert!(r.d.busy);
        r.pass(12_000);
        assert_eq!((r.g.money, r.d.busy), (Some(930), false));
    }

    #[test]
    fn how_it_is_paid_is_asked_and_can_be_left() {
        let mut r = Run::at(Kind::Grocery);
        r.pass(500);
        r.tap(E);
        r.tap(vk::ENTER);
        assert_eq!((r.d.paying.map(|l| l.name), r.d.pay), (Some("Eau"), Pay::Cash));
        r.tap(vk::ESCAPE);
        assert!(r.d.paying.is_none() && r.d.open, "back to the list");
        r.pass(3_000);
        assert_eq!((r.g.money, r.bank), (Some(1_000), Some(300)));
        r.tap(vk::ENTER);
        r.tap(vk::DOWN);
        r.tap(vk::ENTER);
        r.pass(4_000);
        assert_eq!((r.g.money, r.bank), (Some(1_000), Some(298)));
        r.tap(vk::ENTER);
        assert_eq!(r.d.pay, Pay::Card, "the last one first");
    }

    #[test]
    fn food_heals_and_is_paid_once() {
        let mut r = Run::at(Kind::Grocery);
        r.pass(5_000);
        r.pick("Sandwich");
        r.pass(6_000);
        assert_eq!((r.g.facts.health, r.g.money), (Some(0.75), Some(992)));
        r.pick("Trousse de soins");
        r.pass(6_000);
        assert_eq!((r.g.facts.health, r.g.money), (Some(1.0), Some(932)));
        r.pick("Eau");
        r.pass(250);
        assert_eq!(r.note(), "Tu es déjà en pleine forme.");
        assert_eq!(r.g.money, Some(932));
    }

    #[test]
    fn a_weapon_is_paid_when_it_came_and_only_then() {
        let mut r = Run::at(Kind::Guns);
        r.pass(5_000);
        r.pick("Girardi ES9");
        r.pass(4_000);
        assert_eq!((r.g.weapons.get(&0x362C_337E), r.g.money), (Some(&48), Some(500)));
        r.pick("Girardi ES9");
        r.pass(250);
        assert_eq!((r.note(), r.g.money), ("Tu l'as déjà.", Some(500)));
        r.pick("Kozlov KZ-59");
        r.pass(250);
        assert_eq!(r.note(), "Il te manque 3 300 $ en main.");
        // Rounds, up to what one may carry.
        r.g.in_hand = Some(0x362C_337E);
        r.pick("90 balles pour l'arme en main");
        r.pass(4_000);
        assert_eq!((r.g.weapons[&0x362C_337E], r.g.money), (100, Some(380)));
        r.g.nothing_comes = true;
        r.pick("Machette");
        r.pass(4_000);
        assert_eq!((r.g.money, r.g.weapons.len()), (Some(380), 1), "{}", r.note());
        assert!(r.note().contains("rien n'est débité"));
    }

    #[test]
    fn a_garage_serves_at_the_wheel() {
        let mut r = Run::at(Kind::Garage);
        r.g.facts.inside = false;
        r.pass(6_000);
        assert_eq!(r.d.kind(), None);
        r.g.facts.vehicle = Some(([4, 4], 0.6));
        r.pass(500);
        r.pick("Réparer et nettoyer le véhicule");
        r.pass(4_000);
        assert_eq!((r.g.facts.vehicle, r.g.money), (Some(([4, 4], 1.0)), Some(750)));
    }

    #[test]
    fn a_vehicle_is_put_in_ones_name_at_the_paint_shop() {
        let mut r = Run::at(Kind::Paint);
        r.g.facts.inside = false;
        r.g.facts.vehicle = Some(([4, 4], 0.6));
        r.pass(500);
        let name = "Mettre ce véhicule à mon nom";
        // Too little: the server is not asked.
        r.pick(name);
        r.pass(250);
        assert!(r.note().starts_with("Il te manque 1 000 $") && r.calls.iter().all(|c| c.route == "bank"), "{}", r.note());
        r.g.money = Some(2_500);
        r.s.teller.asked = None;
        r.bank = None;
        r.pick(name);
        r.pass(250);
        let call = r.calls.pop().or_else(|| r.s.calls.pop()).unwrap();
        assert_eq!((&*call.route, &*call.body), (dealer::REGISTER, r#"{"card":false,"price":2000}"#));
        assert!(r.d.busy);
        r.said.push_back(Says { number: call.number, ok: false, body: "car: ce véhicule est déjà à ton nom".into() });
        r.pass(250);
        assert_eq!(r.note(), "Ce véhicule est déjà à ton nom.");
        r.pick_and(name, Pay::Cash);
        r.pass(250);
        let call = r.calls.pop().unwrap();
        r.said.push_back(Says { number: call.number, ok: true, body: r#"{"id":5,"money":300}"#.into() });
        r.pass(250);
        assert!(r.note().starts_with("Ce véhicule est à ton nom"));
        // The server charges: nothing is taken here, it comes as what is due.
        assert_eq!(r.g.money, Some(2_500));
        assert!(sold(Kind::Garage, true)[0].1 == Stock::Lines(REPAIRS), "only there");
    }

    #[test]
    fn a_cash_machine_gives_and_takes_cash() {
        // One of the streets, in no table.
        let mut r = Run::at(Kind::Machine);
        r.g.machines = r.g.spots.drain(..).map(|s| s.at).collect();
        r.pass(500);
        r.pick("100 $");
        r.pass(500);
        assert_eq!((r.note(), r.bank, r.g.money), ("100 $ retirés", Some(200), Some(1_100)));
        r.pick("5 000 $");
        r.pass(250);
        assert_eq!((r.note(), r.bank), ("Tu n'as que 200 $ sur ton compte.", Some(200)));
        r.pick("Tout déposer");
        r.pass(500);
        assert_eq!((r.note(), r.bank, r.g.money), ("1 100 $ déposés", Some(1_300), Some(0)));
        r.pick("Tout déposer");
        r.pass(250);
        assert_eq!(r.note(), "Tu n'as rien en main.");
        r.pick("Tout retirer");
        r.pass(500);
        assert_eq!((r.bank, r.g.money), (Some(0), Some(1_300)));
    }

    #[test]
    fn clothes_go_through_the_characters_look() {
        let mut r = Run::at(Kind::Clothes);
        let hat = wardrobe::pieces(HAT, true).next().unwrap();
        r.g.loaded_models.insert(MAN);
        r.g.wearable.insert(hat.item, crate::clothes::joaat("", "hats"));
        let mut kept = Vec::new();
        let mut both = |r: &mut Run, ms: u64| {
            for _ in 0..ms / 50 {
                r.now += 50;
                let me = r.g.player.unwrap();
                r.b.step(&mut r.g, r.now, me);
                kept.extend(r.b.take_new_look());
                let ours = r.b.settled();
                let me = r.g.player.unwrap();
                if r.now % 250 == 0 {
                    r.s.look(&mut r.g, r.now, me, &mut r.b, ours, &r.said, &mut r.d);
                    r.answer();
                }
            }
        };
        both(&mut r, 8_000);
        assert!(r.b.changed());
        r.pick(hat.name);
        both(&mut r, 6_000);
        assert_eq!(r.g.money, Some(970), "{}", r.note());
        assert!(r.d.worn(&Line { name: "", price: 0, give: Give::Piece { slot: HAT, item: hat.item } }));
        // One the game does not put on: the look stays, nothing is paid.
        let gloves = wardrobe::pieces(GLASSES, true).next().unwrap();
        r.pick(gloves.name);
        both(&mut r, 25_000);
        assert_eq!(r.g.money, Some(970));
        assert!(r.note().is_empty() || r.note().contains("débité"));
        assert!(r.b.look().worn[GLASSES as usize].is_none() && wears(r.b.look(), hat.item));
        assert_eq!(kept.len(), 1);
        assert!(kept[0].allowed() && wears(&kept[0], hat.item));
    }

    #[test]
    fn tattoos_take_the_places_there_are_and_come_off() {
        let item: Vec<u32> = wardrobe::pieces(TATTOO, true).take(4).map(|p| p.item).collect();
        let mut look = Look::plain(MAN);
        for i in &item {
            look = with_piece(&look, TATTOO, *i);
        }
        assert!(look.allowed() && wears(&look, item[0]) && !wears(&look, item[2]) && wears(&look, item[3]), "the last place");
        assert!(!wears(&with_piece(&look, TATTOO, item[1]), item[1]));
    }

    #[test]
    fn everything_sold_is_priced_once_and_the_rest_offers_nothing() {
        let mut seen = std::collections::HashSet::new();
        for page in [HANDGUNS, SMGS, SHOTGUNS, RIFLES, SNIPERS, BLADES] {
            for l in page {
                let Give::Weapon { item, .. } = l.give else { panic!() };
                assert!(l.price > 0 && seen.insert(item), "{}", l.name);
            }
        }
        for kind in [Kind::Clothes, Kind::Barber, Kind::Tattoo] {
            for man in [true, false] {
                for (name, stock) in sold(kind, man) {
                    let Stock::Pieces(slot, price) = stock else { panic!() };
                    assert!(price > 0 && wardrobe::pieces(slot, man).next().is_some(), "{name}");
                }
            }
        }
        assert!(sold(Kind::Casino, true).is_empty() && sold(Kind::Cars, true).is_empty());
    }

    #[test]
    fn the_keys_are_ours_only_while_something_is_offered() {
        let mut d = Desk::default();
        assert_eq!(d.poll(&[E], &[E], true, 0), Taken::default());
        d.poll(&[], &[E], true, 0);
        d.offer(Some(Kind::Bar), Look::plain(MAN));
        assert_eq!(d.poll(&[], &[E], true, 10), Taken { act: true, panel: false });
        assert_eq!(d.poll(&[E], &[E], false, 20), Taken::default(), "the chat is open");
        d.poll(&[], &[E], true, 25);
        assert!(d.poll(&[E], &[E], true, 30).panel && d.open);
        assert_eq!(d.poll(&[vk::ESCAPE], &[E], true, 40), Taken { act: true, panel: true });
        assert!(!d.open);
        assert_eq!(d.poll(&[], &[E], true, 50), Taken { act: true, panel: false });
    }

    /// The tick holds the lock the chat is behind while it steps, and says things from there.
    #[test]
    fn something_can_be_said_while_the_chat_is_locked() {
        let shared = std::sync::Mutex::new(crate::net::Shared::new("Ana"));
        let mut held = shared.lock().unwrap();
        tell_player("Ce véhicule est complet.");
        told(&mut held.chat);
        assert!(held.chat.iter().any(|l| l.text == "Ce véhicule est complet."));
    }
}
