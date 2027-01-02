//! The character menu: the account's characters (up to five), and the making of one in four steps
//! (a woman or a man, who of the game's people, what is changed on them, the name). Pure state:
//! the tick feeds it what it knows and takes what it wants ([`tick`]), the keys, the pad and the
//! pointer move it ([`input`]), [`crate::menu_paint`] draws it.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use larp_ui::primitives::Rect;
use seventh_proto::look::{
    ARMS, BACK, BAG, BEARD, BELLY, BOTTOM, BUTT, CALVES, CHEST, DRESS, FAT, FIGURE_MOST, FIGURES, GLASSES, GLOVES, HAIR,
    HAIR_COLOUR, HAT, HIPS, JACKET, MASK, MUSCLE, NECK, SHIRT, SHOES, SHOULDERS, SIZE, TATTOO, THIGHS, TOP, UNDERWEAR, WATCH, Worn,
    can_be_bare, is_tattoo,
};
use seventh_proto::roster::{Answer, Ask, Entry, Roster};
use seventh_proto::starts::Starts;
use seventh_proto::wardrobe::{self, MAN, WOMAN};
use seventh_proto::{Look, MAX_NAME};

use crate::stage::{Part, Seen, View};

/// The character chosen when the menu first opens ([`crate::Config::character`]).
pub static FIRST: AtomicI64 = AtomicI64::new(0);

/// What the tick knows, every frame the menu is open.
#[derive(Clone, Debug, PartialEq)]
pub enum Feed {
    Choosing(Known),
    /// A character is on the way into the world: the picture is covered.
    Entering,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub roster: Option<Arc<Roster>>,
    pub starts: Arc<Starts>,
    pub relief: Arc<crate::relief::Drawing>,
    pub answer: Option<Answer>,
    /// Why the server is not there, for the player.
    pub trouble: Option<String>,
    pub seen: Seen,
    /// The colours asked for with [`Wish::colours_of`].
    pub colours: Option<(u32, Vec<u32>)>,
}

/// What the menu wants of the tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    pub look: Option<Look>,
    pub view: View,
    pub colours_of: Option<u32>,
    pub ask: Option<(u32, Ask)>,
    /// The character looked at, as the server has them: to be photographed.
    pub photo_of: Option<(i64, Look)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    List,
    /// Where one who never played begins, on the map.
    Start,
    /// The four steps of making someone.
    Sex,
    Person,
    Edit,
    Name,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// Another person.
    Random,
    /// Back to choosing the person, what was chosen on them kept.
    Base,
    /// The body part by part, or not.
    Parts,
    /// The body as it was.
    Reset,
    Next,
    Save,
    Create,
    Back,
    Delete,
}

/// A line of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// One of the characters, with its three buttons when it is the line chosen.
    Character(usize),
    New,
    /// One of the places to begin at.
    Place(usize),
    /// A woman, or (true) a man.
    Sex(bool),
    /// Who of the game's people.
    Person,
    /// One of the body's sliders.
    Figure(u8),
    /// The switch between the tiles and the numbers.
    Tiles,
    /// The slots of the tab, whose tiles are shown one slot at a time.
    Slots,
    /// The tiles of a slot.
    Grid(u8),
    Slot(u8),
    Colour(u8),
    Name,
    Button(Do),
}

/// What a character can be asked: the buttons on its line.
pub const CHARACTER_BUTTONS: [&str; 3] = ["Jouer", "Modifier", "Supprimer"];

pub const TABS: [&str; 5] = ["Cheveux", "Tatouages", "Corps", "Vêtements", "Accessoires"];
const BODY_TAB: usize = 2;
const TAB_SLOTS: [&[u8]; 5] = [
    &[HAIR, HAIR_COLOUR, BEARD],
    &[TATTOO, TATTOO + 1, TATTOO + 2],
    &[],
    &[TOP, SHIRT, JACKET, DRESS, BOTTOM, UNDERWEAR, SHOES],
    &[HAT, GLASSES, MASK, GLOVES, WATCH, BAG],
];

/// The tiles of a page.
pub const COLUMNS: usize = 4;
pub const LINES: usize = 4;
pub const PAGE: usize = COLUMNS * LINES;

/// Whether the states of a slot's pieces are its colours: another state of a cut or a beard is
/// another shape of it.
fn has_colours(slot: u8) -> bool {
    !matches!(slot, HAIR | HAIR_COLOUR | BEARD)
}

/// What comes before the pieces of a slot: how they came and, where that can be, nothing at all.
pub(crate) fn before(slot: u8) -> usize {
    1 + can_be_bare(slot) as usize
}

pub fn slot_name(slot: u8) -> &'static str {
    match slot {
        HAIR => "Coiffure",
        HAIR_COLOUR => "Couleur",
        BEARD => "Barbe et moustache",
        HAT => "Chapeau",
        GLASSES => "Lunettes",
        MASK => "Masque",
        TOP => "Haut",
        SHIRT => "Chemise",
        JACKET => "Veste",
        DRESS => "Tenue entière",
        BOTTOM => "Bas",
        UNDERWEAR => "Sous-vêtements",
        SHOES => "Chaussures",
        GLOVES => "Gants",
        WATCH => "Montre",
        BAG => "Sac",
        TATTOO => "Premier tatouage",
        17 => "Deuxième tatouage",
        18 => "Troisième tatouage",
        _ => "",
    }
}

pub fn figure_name(i: u8) -> &'static str {
    match i {
        SIZE => "Taille",
        FAT => "Poids",
        MUSCLE => "Muscles",
        NECK => "Cou",
        SHOULDERS => "Épaules",
        CHEST => "Poitrine",
        ARMS => "Bras",
        BELLY => "Ventre",
        BACK => "Dos",
        HIPS => "Hanches",
        BUTT => "Fesses",
        THIGHS => "Cuisses",
        CALVES => "Mollets",
        _ => "",
    }
}

fn part_of_figure(i: u8) -> Part {
    match i {
        NECK | SHOULDERS | CHEST | ARMS | BELLY | BACK => Part::Torso,
        HIPS | BUTT | THIGHS | CALVES => Part::Legs,
        _ => Part::Whole,
    }
}

fn part_of(slot: u8) -> Part {
    match slot {
        HAIR | HAIR_COLOUR | BEARD | HAT | GLASSES | MASK => Part::Face,
        TOP | SHIRT | JACKET => Part::Torso,
        BOTTOM | UNDERWEAR => Part::Legs,
        SHOES => Part::Feet,
        _ => Part::Whole,
    }
}

const WOMEN: [&str; 10] = ["Ana", "Camille", "Dina", "Elena", "Jade", "Lola", "Maya", "Nora", "Rosa", "Zoé"];
const MEN: [&str; 10] = ["Adam", "Diego", "Enzo", "Hugo", "Leo", "Marco", "Nino", "Rafael", "Sacha", "Tony"];

/// Where a click lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The panel itself: nothing, but not the person behind it.
    Panel,
    Row(usize),
    Before(usize),
    After(usize),
    Button(usize, usize),
    Tab(usize),
    /// The bar of a slider: held, it follows the pointer.
    Bar(usize),
    /// A slot of the tab, a tile, the page before or (true) after, a colour of the piece chosen.
    Chip(usize),
    Tile(usize),
    Page(bool),
    Shade(usize),
    /// A place on the map.
    Pin(usize),
}

/// The keys held, the pad already turned into keys, and the pointer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input<'a> {
    pub keys: &'a [u8],
    pub pointer: Option<Pointer>,
    /// Wheel notches since the last time, away from the player positive.
    pub wheel: i8,
    /// The right stick, sideways.
    pub turn: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    /// From the top left, 0 to 1.
    pub x: f32,
    pub y: f32,
    pub left: bool,
}

pub mod vk {
    pub const BACK: u8 = 0x08;
    pub const TAB: u8 = 0x09;
    pub const ENTER: u8 = 0x0D;
    pub const ESCAPE: u8 = 0x1B;
    pub const PAGE_UP: u8 = 0x21;
    pub const PAGE_DOWN: u8 = 0x22;
    pub const LEFT: u8 = 0x25;
    pub const UP: u8 = 0x26;
    pub const RIGHT: u8 = 0x27;
    pub const DOWN: u8 = 0x28;
    pub const A: u8 = 0x41;
    pub const D: u8 = 0x44;
    pub const Q: u8 = 0x51;
    pub const S: u8 = 0x53;
    pub const W: u8 = 0x57;
    pub const Z: u8 = 0x5A;
    /// The number pad's + and -.
    pub const ADD: u8 = 0x6B;
    pub const SUBTRACT: u8 = 0x6D;
}

const REPEAT_AFTER_MS: u64 = 350;
const REPEAT_EVERY_MS: u64 = 70;
/// Held longer, a list is run through faster.
const FASTER_AFTER_MS: u64 = 1_500;
const FASTEST_AFTER_MS: u64 = 4_000;
const TURN_PER_MS: f32 = 0.0025;
const DRAG_TURN: f32 = 6.0;
/// A notch of the wheel, of the way from the usual distance to the nearest or the furthest. A
/// power of two: as many notches back are exactly where it started, where the photo is taken.
const ZOOM_NOTCH: f32 = 0.125;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Key(u8),
    Click(Hit),
}

#[derive(Debug, Default)]
struct Held {
    /// Read once since the menu opened: what was held then is not a press.
    known: bool,
    keys: Vec<u8>,
    left: bool,
    /// Pressed, since when, and when it counts again.
    press: Option<(Press, u64, u64)>,
    drag: Option<f32>,
    /// The slider held, and where its bar is.
    bar: Option<(u8, Rect)>,
    last: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Draft {
    /// The character being changed; none: a new one.
    pub id: Option<i64>,
    pub look: Look,
    pub name: String,
    named: bool,
}

#[derive(Debug, Default)]
pub struct Menu {
    pub(crate) entering: bool,
    pub(crate) known: Known,
    pub(crate) screen: Screen,
    pub(crate) focus: usize,
    /// The button of the character's line.
    pub(crate) button: usize,
    pub(crate) tab: usize,
    pub(crate) draft: Draft,
    /// The body's parts are listed one by one.
    pub(crate) parts: bool,
    /// The pieces are gone through by their number, not shown as tiles.
    pub(crate) numbers: bool,
    /// Which slot of each tab has its tiles shown.
    chips: [usize; TABS.len()],
    /// The tile pointed at.
    pub(crate) tile: usize,
    /// What the pointer is over.
    pub(crate) hover: Option<Hit>,
    /// What was tried and does not go on someone: the person, the slot, the piece.
    wrong: HashSet<(u64, u8, u32)>,
    colours: HashMap<u32, Vec<u32>>,
    turn: f32,
    zoom: f32,
    waiting: Option<(u32, Ask)>,
    send: Option<(u32, Ask)>,
    number: u32,
    /// What went wrong, for the player.
    pub(crate) note: Option<&'static str>,
    held: Held,
    dice: u64,
    /// Painted last: what is where (design units), the last on top, and the size of the screen.
    pub(crate) zones: Vec<(Rect, Hit)>,
    pub(crate) size: (f32, f32),
    pub(crate) scroll: f32,
}

static OPEN: AtomicBool = AtomicBool::new(false);
static MENU: Mutex<Option<Menu>> = Mutex::new(None);

fn menu() -> MutexGuard<'static, Option<Menu>> {
    MENU.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the menu has the screen, the keys and the pointer.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

pub fn close() {
    tick(None);
}

/// From the tick, once a frame ([`crate::natives::Game::menu`]).
pub(crate) fn tick(feed: Option<Feed>) -> Wish {
    let mut guard = menu();
    OPEN.store(feed.is_some(), Ordering::Relaxed);
    let Some(feed) = feed else {
        *guard = None;
        return Wish::default();
    };
    let now = crate::now_ms();
    guard.get_or_insert_with(|| Menu::new(now)).feed(feed)
}

pub fn input(i: Input) {
    if let Some(m) = menu().as_mut() {
        m.input(i, crate::now_ms());
    }
}

/// A typed character; whether the menu took it (it takes them all while open).
pub fn char(c: u32) -> bool {
    let mut guard = menu();
    let Some(m) = guard.as_mut() else { return false };
    if let Some(ch) = char::from_u32(c) {
        m.typed(ch);
    }
    true
}

/// Runs `f` on the menu, if it is open (the painter).
pub(crate) fn with<R>(f: impl FnOnce(&mut Menu) -> R) -> Option<R> {
    menu().as_mut().map(f)
}

fn wrap(i: usize, by: i32, n: usize) -> usize {
    (i as i64 + by as i64).rem_euclid(n.max(1) as i64) as usize
}

/// How many pages at once, by how fast a list is run through.
fn pages(fast: i32) -> i32 {
    (fast / 5).max(1)
}

/// The server's no, for the player.
fn refusal(why: &str) -> &'static str {
    match why {
        "name taken" => "Ce nom est déjà pris.",
        "at most 5 characters" => "Tu as déjà 5 personnages.",
        "look not allowed" => "Le serveur refuse cette apparence.",
        "not found" => "Ce personnage n'existe plus.",
        "already in the world" => "Ce personnage est déjà en jeu.",
        "home: storage not empty" => "Vide d'abord le stockage de ses logements : ce qu'il contient serait perdu.",
        "group: chest not empty" => "Vide d'abord le coffre de la base de son groupe : ce qu'il contient serait perdu.",
        _ if why.starts_with("name: ") => "Le nom doit faire entre 2 et 32 caractères.",
        _ => "Le serveur n'a pas pu le faire. Réessaie.",
    }
}

impl Menu {
    /// `seed` also starts the numbers of the asks, so that an answer to an earlier menu is not
    /// taken for one to this one.
    pub fn new(seed: u64) -> Menu {
        Menu { dice: seed | 1, number: (seed as u32 & 0x3FFF_FFFF) + 1, ..Menu::default() }
    }

    pub(crate) fn characters(&self) -> &[Entry] {
        self.known.roster.as_ref().map_or(&[], |r| &r.characters)
    }

    pub(crate) fn most(&self) -> usize {
        self.known.roster.as_ref().map_or(0, |r| r.max as usize)
    }

    pub(crate) fn waits(&self) -> bool {
        self.waiting.is_some()
    }

    /// The character the list or the question is about.
    pub(crate) fn chosen(&self) -> Option<&Entry> {
        match self.screen {
            Screen::List => self.characters().get(self.focus),
            _ => self.characters().iter().find(|c| Some(c.id) == self.draft.id),
        }
    }

    pub(crate) fn rows(&self) -> Vec<Row> {
        match self.screen {
            Screen::List => {
                let n = self.characters().len();
                let mut v: Vec<Row> = (0..n).map(Row::Character).collect();
                if self.known.roster.is_some() && n < self.most() {
                    v.push(Row::New);
                }
                v
            }
            Screen::Start => {
                let mut v: Vec<Row> = (0..self.known.starts.places.len()).map(Row::Place).collect();
                v.push(Row::Button(Do::Back));
                v
            }
            Screen::Sex => vec![Row::Sex(false), Row::Sex(true)],
            Screen::Person => vec![Row::Person, Row::Button(Do::Random), Row::Button(Do::Next)],
            Screen::Edit => {
                let mut v = Vec::new();
                if self.tab == BODY_TAB {
                    v.extend([SIZE, FAT, MUSCLE].map(Row::Figure));
                    v.push(Row::Button(Do::Parts));
                    if self.parts {
                        v.extend((NECK..FIGURES as u8).map(Row::Figure));
                    }
                    if self.draft.look.figure != [0; FIGURES] {
                        v.push(Row::Button(Do::Reset));
                    }
                    v.push(Row::Button(Do::Base));
                }
                let shown = if self.numbers { self.slots() } else { self.slot().into_iter().collect() };
                if !shown.is_empty() {
                    v.push(Row::Tiles);
                }
                for slot in shown {
                    if self.numbers {
                        v.push(Row::Slot(slot));
                    } else {
                        v.extend([Row::Slots, Row::Grid(slot)]);
                    }
                    if has_colours(slot) && self.colours_on(slot).len() > 1 {
                        v.push(Row::Colour(slot));
                    }
                }
                v.push(Row::Button(if self.draft.id.is_some() { Do::Save } else { Do::Next }));
                v
            }
            Screen::Name => vec![Row::Name, Row::Button(Do::Create), Row::Button(Do::Back)],
            Screen::Delete => vec![Row::Button(Do::Back), Row::Button(Do::Delete)],
        }
    }

    fn worn(&self, slot: u8) -> Option<Worn> {
        self.draft.look.worn[slot as usize]
    }

    /// The slots of the tab that have something for this person.
    pub(crate) fn slots(&self) -> Vec<u8> {
        let man = self.draft.look.man;
        TAB_SLOTS[self.tab].iter().copied().filter(|&s| wardrobe::pieces(s, man).next().is_some()).collect()
    }

    /// The one whose tiles are shown.
    pub(crate) fn slot(&self) -> Option<u8> {
        let all = self.slots();
        all.get(self.chips[self.tab]).or(all.last()).copied()
    }

    /// The hair takes a colour only when its cut is one of the list.
    pub(crate) fn off(&self, slot: u8) -> bool {
        slot == HAIR_COLOUR && !self.is_chosen(HAIR)
    }

    /// Whether a piece was chosen for a slot.
    pub(crate) fn is_chosen(&self, slot: u8) -> bool {
        self.worn(slot).is_some_and(|w| w.item != 0)
    }

    /// How many tiles a slot has.
    pub(crate) fn tiles(&self, slot: u8) -> usize {
        before(slot) + wardrobe::pieces(slot, self.draft.look.man).count()
    }

    /// The tile of what is chosen on a slot.
    pub(crate) fn chosen_tile(&self, slot: u8) -> usize {
        match self.worn(slot) {
            None => 0,
            Some(Worn { item: 0, .. }) => before(slot) - 1,
            Some(w) => wardrobe::pieces(slot, self.draft.look.man).position(|p| p.item == w.item).map_or(0, |n| n + before(slot)),
        }
    }

    /// Puts on what a tile stands for.
    fn put(&mut self, slot: u8, tile: usize) {
        if self.off(slot) || tile >= self.tiles(slot) {
            return;
        }
        let what = match tile.checked_sub(before(slot)) {
            None => (tile > 0).then(Worn::default),
            Some(n) => wardrobe::pieces(slot, self.draft.look.man).nth(n).map(|p| Worn { item: p.item, variant: 0 }),
        };
        // The same again keeps its colour.
        if what.map(|w| w.item) != self.worn(slot).map(|w| w.item) {
            self.draft.look.wear(slot, what);
        }
        if slot == HAIR {
            // A colour is refused by a cut, not by the person.
            self.wrong.retain(|w| w.1 != HAIR_COLOUR);
        }
    }

    /// The colours of the piece on a slot, once known.
    pub(crate) fn colours_on(&self, slot: u8) -> &[u32] {
        self.worn(slot).filter(|w| w.item != 0).and_then(|w| self.colours.get(&w.item)).map_or(&[], |v| v)
    }

    /// Which of how many (from 1) a line shows, where it is one of a list.
    pub(crate) fn position(&self, row: Row) -> Option<(usize, usize)> {
        let look = &self.draft.look;
        let (at, of) = match row {
            Row::Person => (wardrobe::people(look.man).position(|p| p.model == look.model)?, wardrobe::people(look.man).count()),
            Row::Slot(slot) => {
                let item = self.worn(slot).filter(|w| w.item != 0)?.item;
                (wardrobe::pieces(slot, look.man).position(|p| p.item == item)?, wardrobe::pieces(slot, look.man).count())
            }
            Row::Colour(slot) => {
                let all = self.colours_on(slot);
                (all.iter().position(|&c| Some(c) == self.worn(slot).map(|w| w.variant)).unwrap_or(0), all.len())
            }
            _ => return None,
        };
        Some((at + 1, of))
    }

    /// What a line says is chosen.
    pub(crate) fn value(&self, row: Row) -> String {
        let look = &self.draft.look;
        match row {
            Row::Person => wardrobe::person(look.model).map_or("?", |p| p.name).into(),
            Row::Figure(i) => match look.figure[i as usize] {
                0 => "Normal".into(),
                v => format!("{v:+}"),
            },
            Row::Slot(slot) | Row::Grid(slot) => match self.worn(slot) {
                None if is_tattoo(slot) => "Aucun".into(),
                None => "D'origine".into(),
                Some(Worn { item: 0, .. }) => "Rien".into(),
                Some(w) => wardrobe::piece(w.item).map_or("?", |p| p.name).into(),
            },
            Row::Colour(_) => self.position(row).map_or("…".into(), |(at, _)| format!("Couleur {at}")),
            Row::Name => self.draft.name.clone(),
            _ => String::new(),
        }
    }

    /// Whether a piece was tried on this person and does not go on them.
    pub(crate) fn is_wrong(&self, slot: u8, item: u32) -> bool {
        self.wrong.contains(&(self.draft.look.model, slot, item))
    }

    /// The same of what is chosen on a slot.
    pub(crate) fn refused(&self, slot: u8) -> bool {
        self.worn(slot).is_some_and(|w| self.is_wrong(slot, w.item))
    }

    // ---- the tick ------------------------------------------------------------------------------

    pub fn feed(&mut self, feed: Feed) -> Wish {
        let known = match feed {
            Feed::Entering => {
                self.entering = true;
                return Wish::default();
            }
            Feed::Choosing(known) => known,
        };
        self.entering = false;
        let first = self.known.roster.is_none();
        self.known = known;
        if let Some((item, colours)) = self.known.colours.take() {
            self.colours.insert(item, colours);
        }
        let Some(roster) = self.known.roster.clone() else {
            // The connection went: what was asked is lost, the character being made is not.
            (self.waiting, self.send) = (None, None);
            return self.wish();
        };
        if first && self.screen == Screen::List {
            let find = |id: i64| roster.characters.iter().position(|c| c.id == id);
            self.focus = find(FIRST.swap(0, Ordering::Relaxed)).or_else(|| find(roster.last)).unwrap_or(0);
        }
        if let Some(answer) = self.known.answer.clone()
            && self.waiting.as_ref().is_some_and(|w| w.0 == answer.ask)
            && let Some((_, ask)) = self.waiting.take()
        {
            self.answered(ask, answer.result, &roster);
        }
        // Whichever look the game gave them is theirs from then on.
        let seen = &self.known.seen;
        if self.draft.look.preset == 0 && seen.look != 0 && seen.model == self.draft.look.model {
            self.draft.look.preset = seen.look;
        }
        if seen.ready && !seen.busy {
            for (slot, w) in seen.on.worn.iter().enumerate().filter_map(|(s, w)| Some((s as u8, (*w)?))) {
                let what = (seen.on.model, slot, w.item);
                if seen.refused & 1 << slot != 0 {
                    self.wrong.insert(what);
                } else {
                    self.wrong.remove(&what);
                }
            }
        }
        self.focus = self.focus.min(self.rows().len().saturating_sub(1));
        self.wish()
    }

    fn answered(&mut self, ask: Ask, result: Result<i64, String>, roster: &Roster) {
        match (ask, result) {
            (_, Err(why)) => self.note = Some(refusal(&why)),
            (Ask::Create { .. } | Ask::Change { .. }, Ok(id)) => {
                self.show(Screen::List);
                self.focus = roster.characters.iter().position(|c| c.id == id).unwrap_or(0);
            }
            (Ask::Delete { .. }, Ok(_)) => self.show(Screen::List),
            _ => {}
        }
    }

    fn wish(&mut self) -> Wish {
        let look = match self.screen {
            Screen::Sex => Some(self.of_sex(self.focus == 1)),
            Screen::Start | Screen::Person | Screen::Edit | Screen::Name => Some(self.draft.look),
            Screen::List | Screen::Delete => {
                self.chosen().map(|c| c.look).or(self.known.roster.is_some().then(|| Look::plain(WOMAN)))
            }
        };
        let part = match (self.screen, self.rows().get(self.focus)) {
            (Screen::Edit, Some(Row::Slot(s) | Row::Grid(s) | Row::Colour(s))) => part_of(*s),
            (Screen::Edit, Some(Row::Slots | Row::Tiles)) if !self.numbers => self.slot().map_or(Part::Whole, part_of),
            (Screen::Edit, Some(Row::Figure(i))) => part_of_figure(*i),
            _ => Part::Whole,
        };
        let colours_of = match self.screen {
            Screen::Person | Screen::Edit => {
                let worn = self.draft.look.worn.iter().enumerate().filter(|(s, _)| has_colours(*s as u8));
                worn.filter_map(|(_, w)| Some((*w)?.item)).find(|i| *i != 0 && !self.colours.contains_key(i))
            }
            _ => None,
        };
        let photo_of = self.chosen().filter(|_| self.screen == Screen::List).map(|c| (c.id, c.look));
        Wish { look, view: View { part, turn: self.turn, zoom: self.zoom }, colours_of, ask: self.send.take(), photo_of }
    }

    // ---- what the player does ------------------------------------------------------------------

    fn show(&mut self, screen: Screen) {
        (self.screen, self.button, self.scroll, self.note) = (screen, 0, 0.0, None);
        self.zones.clear();
        self.home();
        if screen == Screen::List {
            // Facing the camera again, for their photo.
            (self.turn, self.zoom) = (0.0, 0.0);
        }
    }

    /// The first line that sets something of the person, and the tile of what is chosen.
    fn home(&mut self) {
        self.focus = self.rows().iter().position(|r| *r != Row::Tiles).unwrap_or(0);
        self.land();
    }

    fn land(&mut self) {
        self.tile = self.slot().map_or(0, |s| self.chosen_tile(s));
    }

    fn choose_slot(&mut self, i: usize) {
        self.chips[self.tab] = i;
        self.land();
    }

    fn closer(&mut self, notches: i8) {
        self.zoom = (self.zoom - notches as f32 * ZOOM_NOTCH).clamp(-1.0, 1.0);
    }

    fn ask(&mut self, ask: Ask) {
        self.number += 1;
        self.note = None;
        self.waiting = Some((self.number, ask.clone()));
        self.send = Some((self.number, ask));
    }

    fn roll(&mut self, n: usize) -> usize {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 16) as usize % n.max(1)
    }

    /// Where the making of a woman or a man starts: what was chosen already, or the first of them.
    fn of_sex(&self, man: bool) -> Look {
        match self.draft.look {
            l if l.model != 0 && l.man == man => l,
            _ => Look::plain(wardrobe::people(man).next().map_or(if man { MAN } else { WOMAN }, |p| p.model)),
        }
    }

    fn suggest_name(&mut self) {
        if !self.draft.named {
            let names = if self.draft.look.man { &MEN } else { &WOMEN };
            let i = self.roll(names.len());
            self.draft.name = names[i].into();
        }
    }

    fn change(&mut self, row: Row, by: i32) {
        self.note = None;
        let man = self.draft.look.man;
        match row {
            Row::Character(_) => self.button = (self.button as i32 + by.signum()).clamp(0, 2) as usize,
            Row::Person => {
                let all: Vec<u64> = wardrobe::people(man).map(|p| p.model).collect();
                let at = all.iter().position(|&m| m == self.draft.look.model);
                let to = at.map_or(0, |at| wrap(at, by, all.len()));
                (self.draft.look.model, self.draft.look.preset) = (all[to], 0);
            }
            Row::Figure(i) => {
                let v = &mut self.draft.look.figure[i as usize];
                *v = (*v + by.signum() as i8).clamp(-FIGURE_MOST, FIGURE_MOST);
            }
            Row::Tiles => {
                self.numbers = by < 0;
                self.land();
            }
            Row::Slots => {
                let all = self.slots();
                let at = all.iter().position(|&s| Some(s) == self.slot()).unwrap_or(0);
                self.choose_slot(wrap(at, by.signum(), all.len()));
            }
            // How they came, bare where that can be, then every piece.
            Row::Slot(slot) => self.put(slot, wrap(self.chosen_tile(slot), by, self.tiles(slot))),
            Row::Colour(slot) => {
                let all = self.colours_on(slot);
                if let Some(w) = self.worn(slot)
                    && !all.is_empty()
                {
                    let at = all.iter().position(|&c| c == w.variant).unwrap_or(0);
                    let variant = all[wrap(at, by, all.len())];
                    self.draft.look.wear(slot, Some(Worn { variant, ..w }));
                }
            }
            Row::New | Row::Place(_) | Row::Sex(_) | Row::Name | Row::Grid(_) | Row::Button(_) => {}
        }
    }

    /// Turns the pages of the tiles, round and round but for a held key; whether one was turned.
    fn turn_page(&mut self, slot: u8, by: i32, held: bool) -> bool {
        let of = self.tiles(slot);
        let (page, pages) = (self.tile / PAGE, of.div_ceil(PAGE));
        let to = if held { (page as i64 + by as i64).clamp(0, pages as i64 - 1) as usize } else { wrap(page, by, pages) };
        self.tile = (to * PAGE + self.tile % PAGE).min(of - 1);
        !held || to != page
    }

    /// The arrows on the tiles: up and down within the page, sideways also to the next one, a page
    /// or more at a time when held for long. False: the key leaves the tiles.
    fn walk(&mut self, slot: u8, key: u8, held: bool, fast: i32) -> bool {
        let last = self.tiles(slot) - 1;
        let (column, line) = (self.tile % COLUMNS, self.tile % PAGE / COLUMNS);
        match key {
            vk::UP if line > 0 => self.tile -= COLUMNS,
            vk::DOWN if line + 1 < LINES && self.tile / COLUMNS < last / COLUMNS => self.tile = (self.tile + COLUMNS).min(last),
            vk::UP | vk::DOWN => return held,
            vk::LEFT if fast == 1 && column > 0 => self.tile -= 1,
            vk::RIGHT if fast == 1 && column + 1 < COLUMNS && self.tile < last => self.tile += 1,
            vk::LEFT | vk::RIGHT => {
                let left = key == vk::LEFT;
                if self.turn_page(slot, if left { -pages(fast) } else { pages(fast) }, held) && fast == 1 {
                    let edge = if left { COLUMNS - 1 } else { 0 };
                    self.tile = (self.tile - self.tile % COLUMNS + edge).min(last);
                }
            }
            _ => return false,
        }
        true
    }

    fn enter(&mut self, row: Row) {
        self.note = None;
        match row {
            Row::Tiles => self.change(row, if self.numbers { 1 } else { -1 }),
            Row::Slots => self.focus += 1,
            Row::Grid(slot) => self.put(slot, self.tile),
            Row::Character(i) => {
                let Some(c) = self.characters().get(i).cloned() else { return };
                match self.button {
                    0 if self.known.starts.fresh.contains(&c.id) && !self.known.starts.places.is_empty() => {
                        self.draft = Draft { id: Some(c.id), look: c.look, name: c.name, named: true };
                        self.show(Screen::Start);
                    }
                    0 => self.ask(Ask::Play { id: c.id }),
                    1 => {
                        self.draft = Draft { id: Some(c.id), look: c.look, name: c.name, named: true };
                        (self.tab, self.chips) = Default::default();
                        self.show(Screen::Edit);
                    }
                    _ => {
                        self.draft = Draft { id: Some(c.id), look: c.look, name: c.name, named: true };
                        self.show(Screen::Delete);
                    }
                }
            }
            Row::Place(at) => {
                if let Some(id) = self.draft.id {
                    self.ask(Ask::PlayAt { id, at: at as u8 });
                }
            }
            Row::New => {
                self.draft = Draft::default();
                (self.tab, self.chips) = Default::default();
                self.show(Screen::Sex);
            }
            Row::Sex(man) => {
                self.draft.look = self.of_sex(man);
                self.suggest_name();
                self.show(Screen::Person);
            }
            Row::Name | Row::Button(Do::Create) => {
                let name = self.draft.name.trim().to_string();
                if name.chars().count() < 2 {
                    self.note = Some(refusal("name: "));
                } else {
                    self.ask(Ask::Create { name, look: self.draft.look });
                }
            }
            Row::Button(Do::Random) => {
                let man = self.draft.look.man;
                let n = self.roll(wardrobe::people(man).count());
                if let Some(p) = wardrobe::people(man).nth(n) {
                    (self.draft.look.model, self.draft.look.preset) = (p.model, 0);
                }
            }
            Row::Button(Do::Parts) => self.parts = !self.parts,
            Row::Button(Do::Reset) => {
                self.draft.look.figure = [0; FIGURES];
                self.focus = 0;
            }
            Row::Button(Do::Base) => self.show(Screen::Person),
            Row::Button(Do::Next) if self.screen == Screen::Person => self.show(Screen::Edit),
            Row::Button(Do::Next) => self.show(Screen::Name),
            Row::Button(Do::Save) => {
                if let Some(id) = self.draft.id {
                    self.ask(Ask::Change { id, look: self.draft.look });
                }
            }
            Row::Button(Do::Back) => self.back(),
            Row::Button(Do::Delete) => {
                if let Some(id) = self.draft.id {
                    self.ask(Ask::Delete { id });
                }
            }
            _ => self.change(row, 1),
        }
    }

    fn back(&mut self) {
        match self.screen {
            Screen::List => {}
            Screen::Person if self.draft.id.is_some() => self.show(Screen::Edit),
            Screen::Person => {
                self.show(Screen::Sex);
                self.focus = self.draft.look.man as usize;
            }
            Screen::Edit if self.draft.id.is_none() => self.show(Screen::Person),
            Screen::Start | Screen::Sex | Screen::Edit | Screen::Delete => {
                let id = self.draft.id;
                self.show(Screen::List);
                let new = self.characters().len();
                self.focus = self.characters().iter().position(|c| Some(c.id) == id).unwrap_or(new);
            }
            Screen::Name => {
                self.show(Screen::Edit);
                self.focus = self.rows().len() - 1;
            }
        }
    }

    fn go_tab(&mut self, tab: usize) {
        if self.screen == Screen::Edit {
            (self.tab, self.scroll) = (tab, 0.0);
            self.home();
        }
    }

    /// One press, or one more of a held one after `held` ms.
    fn press(&mut self, press: Press, held: u64) {
        let rows = self.rows();
        let fast = if held >= FASTEST_AFTER_MS {
            20
        } else if held >= FASTER_AFTER_MS {
            5
        } else {
            1
        };
        let row = rows.get(self.focus).copied();
        let line_of = |f: fn(&Row) -> bool| rows.iter().position(f).unwrap_or(0);
        if let (Press::Key(key), Some(Row::Grid(slot))) = (press, row)
            && !self.off(slot)
            && self.walk(slot, key, held > 0, fast)
        {
            return;
        }
        match press {
            Press::Key(vk::UP) if held == 0 || self.focus > 0 => self.focus = wrap(self.focus, -1, rows.len()),
            Press::Key(vk::DOWN) if held == 0 || self.focus + 1 < rows.len() => self.focus = wrap(self.focus, 1, rows.len()),
            Press::Key(k @ (vk::LEFT | vk::RIGHT)) => {
                if let Some(row) = row {
                    self.change(row, if k == vk::LEFT { -fast } else { fast });
                }
            }
            Press::Key(vk::BACK) if self.screen == Screen::Name => {
                self.draft.name.pop();
                self.draft.named = true;
            }
            Press::Click(hit @ (Hit::Before(i) | Hit::After(i))) => {
                self.focus = i;
                if let Some(&row) = rows.get(i) {
                    self.change(row, if matches!(hit, Hit::Before(_)) { -fast } else { fast });
                }
            }
            Press::Click(Hit::Page(after)) => {
                self.focus = line_of(|r| matches!(r, Row::Grid(_)));
                if let Some(slot) = self.slot() {
                    self.turn_page(slot, if after { pages(fast) } else { -pages(fast) }, held > 0);
                }
            }
            Press::Key(vk::W | vk::Z | vk::ADD) if self.screen != Screen::Name => self.closer(1),
            Press::Key(vk::S | vk::SUBTRACT) if self.screen != Screen::Name => self.closer(-1),
            // The rest counts once however long it is held.
            _ if held > 0 => {}
            Press::Key(vk::ENTER) => {
                if let Some(row) = row {
                    self.enter(row);
                }
            }
            Press::Key(vk::ESCAPE) => self.back(),
            Press::Key(vk::PAGE_UP) => self.go_tab(wrap(self.tab, -1, TABS.len())),
            Press::Key(vk::PAGE_DOWN | vk::TAB) => self.go_tab(wrap(self.tab, 1, TABS.len())),
            Press::Click(Hit::Tab(t)) => self.go_tab(t),
            Press::Click(Hit::Bar(i)) => self.focus = i,
            Press::Click(Hit::Chip(i)) => {
                self.focus = line_of(|r| *r == Row::Slots);
                self.choose_slot(i);
            }
            Press::Click(Hit::Tile(i)) => {
                self.focus = line_of(|r| matches!(r, Row::Grid(_)));
                self.tile = i;
                if let Some(slot) = self.slot() {
                    self.note = None;
                    self.put(slot, i);
                }
            }
            Press::Click(Hit::Shade(i)) => {
                self.focus = line_of(|r| matches!(r, Row::Colour(_)));
                if let Some(Row::Colour(slot)) = rows.get(self.focus)
                    && let (Some(w), Some(&variant)) = (self.worn(*slot), self.colours_on(*slot).get(i))
                {
                    self.draft.look.wear(*slot, Some(Worn { variant, ..w }));
                }
            }
            Press::Click(Hit::Row(i)) => {
                self.focus = i;
                match rows.get(i) {
                    Some(&row @ (Row::New | Row::Place(_) | Row::Sex(_) | Row::Tiles | Row::Button(_))) => self.enter(row),
                    Some(Row::Character(_)) => self.button = 0,
                    _ => {}
                }
            }
            Press::Click(Hit::Pin(i)) if self.screen == Screen::Start => {
                self.focus = i;
                self.enter(Row::Place(i));
            }
            Press::Click(Hit::Button(i, b)) => {
                (self.focus, self.button) = (i, b);
                if let Some(&row) = rows.get(i) {
                    self.enter(row);
                }
            }
            _ => {}
        }
        if self.focus != 0 && matches!(press, Press::Key(vk::UP | vk::DOWN)) {
            self.button = 0;
        }
    }

    pub fn input(&mut self, i: Input, now: u64) {
        let since = now.saturating_sub(self.held.last).min(100);
        self.held.last = now;
        let left = i.pointer.is_some_and(|p| p.left);
        let before = std::mem::replace(&mut self.held.keys, i.keys.to_vec());
        let was_left = std::mem::replace(&mut self.held.left, left);
        if !std::mem::replace(&mut self.held.known, true) || self.entering || self.waits() || self.known.roster.is_none() {
            self.held.press = None;
            self.hover = None;
            return;
        }
        // The person: turned with the pointer beside the panel, the stick or two keys, and nearer
        // or further with the wheel wherever the pointer is.
        let at = i.pointer.map(|p| (p.x * self.size.0, p.y * self.size.1));
        let hit = at.and_then(|(x, y)| self.zones.iter().rev().find(|z| z.0.contains(x, y)).map(|z| z.1));
        // The place pointed at is the one lit, on the map and in the list.
        if self.screen == Screen::Start && hit != self.hover
            && let Some(Hit::Pin(i) | Hit::Row(i)) = hit
        {
            self.focus = i;
        }
        self.hover = hit;
        if let Some(p) = i.pointer.filter(|p| p.left) {
            if let Some(x) = &mut self.held.drag {
                self.turn += (p.x - *x) * DRAG_TURN;
                *x = p.x;
            } else if !was_left && hit.is_none() {
                self.held.drag = Some(p.x);
            }
        } else {
            self.held.drag = None;
        }
        // A slider's bar: its value is where the pointer is, until it is let go.
        if left
            && !was_left
            && let Some(Hit::Bar(n)) = hit
            && let Some(Row::Figure(f)) = self.rows().get(n)
        {
            self.held.bar = self.zones.iter().find(|z| z.1 == Hit::Bar(n)).map(|z| (*f, z.0));
        }
        self.held.bar = self.held.bar.filter(|_| left);
        if let (Some((f, r)), Some((x, _))) = (self.held.bar, at) {
            let v = ((x - r.x) / r.w.max(1.0) * 2.0 - 1.0).clamp(-1.0, 1.0);
            self.draft.look.figure[f as usize] = (v * FIGURE_MOST as f32).round() as i8;
        }
        let key = |vk: u8| i.keys.contains(&vk);
        if self.screen != Screen::Name {
            let sideways = (key(vk::D) as i32 - (key(vk::A) || key(vk::Q)) as i32) as f32;
            let stick = if i.turn.abs() > 0.2 { i.turn } else { 0.0 };
            self.turn += (sideways + stick) * TURN_PER_MS * since as f32;
        }
        self.turn = self.turn.rem_euclid(std::f32::consts::TAU);
        self.closer(i.wheel);
        // Presses, then the one held on to.
        let pressed: Vec<Press> = i
            .keys
            .iter()
            .filter(|k| !before.contains(k))
            .map(|&k| Press::Key(k))
            .chain(hit.filter(|_| left && !was_left).map(Press::Click))
            .collect();
        for p in pressed {
            self.held.press = Some((p, now, now + REPEAT_AFTER_MS));
            self.press(p, 0);
            if self.waits() {
                return;
            }
        }
        let Some((p, from, next)) = self.held.press else { return };
        let still = match p {
            Press::Key(k) => key(k),
            Press::Click(h) => left && hit == Some(h),
        };
        if !still {
            self.held.press = None;
        } else if now >= next {
            self.held.press = Some((p, from, now + REPEAT_EVERY_MS));
            self.press(p, now - from);
        }
    }

    pub fn typed(&mut self, c: char) {
        if self.screen != Screen::Name || self.waits() || c.is_control() {
            return;
        }
        if self.draft.name.len() + c.len_utf8() <= MAX_NAME {
            self.draft.name.push(c);
            self.draft.named = true;
            self.note = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Run {
        m: Menu,
        roster: Roster,
        answer: Option<Answer>,
        seen: Seen,
        starts: Arc<Starts>,
        now: u64,
        /// What was asked last.
        asked: Option<(u32, Ask)>,
        look: Option<Look>,
        colours: Option<(u32, Vec<u32>)>,
    }

    impl Run {
        fn new(characters: &[(i64, &str, u64)]) -> Run {
            let characters: Vec<Entry> =
                characters.iter().map(|&(id, name, m)| Entry { id, name: name.into(), look: Look::plain(m), money: 0, xp: 0, manner: Default::default() }).collect();
            let last = characters.last().map_or(0, |c| c.id);
            let mut r = Run {
                m: Menu::new(9),
                roster: Roster { max: 5, last, characters },
                answer: None,
                seen: Seen::default(),
                starts: Arc::default(),
                now: 1_000,
                asked: None,
                look: None,
                colours: None,
            };
            r.frame();
            r.keys(&[]);
            r
        }

        fn frame(&mut self) {
            let known = Known {
                roster: Some(Arc::new(self.roster.clone())),
                starts: self.starts.clone(),
                relief: Default::default(),
                answer: self.answer.clone(),
                trouble: None,
                seen: self.seen.clone(),
                colours: self.colours.take(),
            };
            let wish = self.m.feed(Feed::Choosing(known));
            self.colours = wish.colours_of.map(|i| (i, vec![0, 11, 12]));
            self.look = wish.look;
            if wish.ask.is_some() {
                self.asked = wish.ask;
            }
        }

        fn keys(&mut self, keys: &[u8]) {
            self.now += 8;
            self.m.input(Input { keys, ..Input::default() }, self.now);
        }

        fn tap(&mut self, key: u8) {
            self.keys(&[key]);
            self.keys(&[]);
            self.frame();
        }

        fn go(&mut self, row: Row) {
            for _ in 0..40 {
                if self.m.rows()[self.m.focus] == row {
                    return;
                }
                self.tap(vk::DOWN);
            }
            panic!("{row:?} is not in {:?}", self.m.rows());
        }

        /// The editor by numbers, on the first line of the tab.
        fn numbers(&mut self) {
            assert!(!self.m.numbers, "tiles first");
            self.tap(vk::UP);
            self.tap(vk::LEFT);
            self.tap(vk::DOWN);
        }

        /// The pointer pressed and let go on what is painted as `hit`.
        fn click(&mut self, hit: Hit) {
            self.m.size = (100.0, 100.0);
            self.m.zones = vec![(Rect::new(0.0, 0.0, 50.0, 100.0), Hit::Panel), (Rect::new(10.0, 10.0, 10.0, 10.0), hit)];
            for left in [false, true, false] {
                self.now += 8;
                let pointer = Some(Pointer { x: 0.15, y: 0.15, left });
                self.m.input(Input { pointer, ..Input::default() }, self.now);
            }
            self.frame();
        }

        fn item(&self, slot: u8) -> Option<u32> {
            self.m.worn(slot).map(|w| w.item)
        }

        fn say(&mut self, result: Result<i64, &str>) {
            let ask = self.asked.take().unwrap().0;
            self.answer = Some(Answer { ask, result: result.map_err(Into::into) });
            self.frame();
        }
    }

    #[test]
    fn a_character_is_made_named_and_played() {
        let mut r = Run::new(&[]);
        assert_eq!(r.m.rows(), vec![Row::New]);
        r.tap(vk::ENTER);
        // First a woman or a man: whichever is pointed at is shown.
        let first = |man| Some(Look::plain(wardrobe::people(man).next().unwrap().model));
        assert_eq!((r.m.screen, r.look), (Screen::Sex, first(false)));
        r.go(Row::Sex(true));
        assert_eq!(r.look, first(true));
        r.tap(vk::ENTER);
        // Then who of the men.
        assert_eq!((r.m.screen, r.m.position(Row::Person).unwrap().0), (Screen::Person, 1));
        r.tap(vk::RIGHT);
        let person = wardrobe::people(true).nth(1).unwrap();
        let model = person.model;
        assert_eq!((r.m.value(Row::Person), r.look.unwrap().body()), (person.name.into(), model));
        // Nothing else to choose there; the look the game gave him is his.
        assert_eq!(r.m.rows(), vec![Row::Person, Row::Button(Do::Random), Row::Button(Do::Next)]);
        r.seen = Seen { ready: true, model, look: 8, ..Seen::default() };
        r.frame();
        assert_eq!(r.m.draft.look.preset, 8);
        r.frame();
        assert_eq!(r.look.unwrap().preset, 8);
        // Then what is changed on him, here by numbers. Back and forth loses nothing.
        r.go(Row::Button(Do::Next));
        r.tap(vk::ENTER);
        r.numbers();
        assert!(r.m.screen == Screen::Edit && r.m.rows().contains(&Row::Slot(BEARD)));
        let him = r.look;
        r.tap(vk::ESCAPE);
        r.tap(vk::ESCAPE);
        assert_eq!((r.m.screen, r.m.focus, r.look), (Screen::Sex, 1, him));
        r.tap(vk::ENTER);
        r.go(Row::Button(Do::Next));
        r.tap(vk::ENTER);
        assert_eq!((r.m.screen, r.look), (Screen::Edit, him));
        // A tattoo, and none again.
        r.tap(vk::TAB);
        assert_eq!(r.m.value(Row::Slot(TATTOO)), "Aucun");
        r.tap(vk::RIGHT);
        assert_eq!(r.look.unwrap().worn[TATTOO as usize].unwrap().item, wardrobe::pieces(TATTOO, true).next().unwrap().item);
        r.tap(vk::LEFT);
        assert_eq!(r.look, him);
        r.tap(vk::PAGE_UP);
        // A hat (after "how they came" and "none"), in its second colour.
        r.tap(vk::PAGE_UP);
        r.go(Row::Slot(HAT));
        r.tap(vk::RIGHT);
        assert_eq!(r.m.value(Row::Slot(HAT)), "Rien");
        r.tap(vk::RIGHT);
        r.frame();
        r.go(Row::Colour(HAT));
        r.tap(vk::RIGHT);
        let hat = r.look.unwrap().worn[HAT as usize].unwrap();
        assert_eq!((hat.item, hat.variant), (wardrobe::pieces(HAT, true).next().unwrap().item, 11));
        assert!(r.look.unwrap().allowed());
        // The name: one is proposed, another typed.
        r.go(Row::Button(Do::Next));
        r.tap(vk::ENTER);
        assert!(r.m.screen == Screen::Name && MEN.contains(&r.m.draft.name.as_str()));
        for _ in 0..10 {
            r.tap(vk::BACK);
        }
        r.tap(vk::ENTER);
        assert!(r.asked.is_none() && r.m.note.is_some(), "no name");
        for c in "Zoë\r".chars() {
            r.m.typed(c);
        }
        r.tap(vk::ENTER);
        let (_, ask) = r.asked.clone().unwrap();
        assert_eq!(ask, Ask::Create { name: "Zoë".into(), look: r.look.unwrap() });
        // Nothing happens while the server thinks; a no is said, and it can be asked again.
        r.tap(vk::ESCAPE);
        assert_eq!(r.m.screen, Screen::Name);
        r.say(Err("name taken"));
        assert_eq!((r.m.screen, r.m.note), (Screen::Name, Some("Ce nom est déjà pris.")));
        r.tap(vk::ENTER);
        r.roster.characters.push(Entry { id: 4, name: "Zoë".into(), look: r.look.unwrap(), money: 0, xp: 0, manner: Default::default() });
        r.say(Ok(4));
        assert_eq!((r.m.screen, r.m.rows().len()), (Screen::List, 2), "there at once");
        r.tap(vk::ENTER);
        assert_eq!(r.asked.unwrap().1, Ask::Play { id: 4 });
    }

    #[test]
    fn one_who_never_played_chooses_where_to_begin_the_others_do_not() {
        use seventh_proto::starts::Start;
        let mut r = Run::new(&[(1, "Ana", WOMAN), (2, "Bob", MAN)]);
        let place = |name: &str| Start { name: name.into(), ..Start::default() };
        r.starts = Arc::new(Starts { fresh: vec![2], places: vec![place("La plage"), place("Le centre"), place("Le nord")] });
        r.frame();
        r.go(Row::Character(1));
        r.tap(vk::ENTER);
        assert_eq!((r.m.screen, r.asked.is_none(), r.look.unwrap().model), (Screen::Start, true, MAN));
        assert_eq!(r.m.rows().len(), 4);
        // Back, and in again.
        r.tap(vk::ESCAPE);
        assert_eq!((r.m.screen, r.m.focus), (Screen::List, 1));
        r.tap(vk::ENTER);
        r.go(Row::Place(1));
        r.tap(vk::ENTER);
        assert_eq!(r.asked.as_ref().unwrap().1, Ask::PlayAt { id: 2, at: 1 });
        r.say(Err("server busy"));
        assert!(r.m.screen == Screen::Start && r.m.note.is_some());
        // Or with a click on the map, which lights the place first.
        r.click(Hit::Pin(2));
        assert_eq!((r.m.focus, &r.asked.as_ref().unwrap().1), (2, &Ask::PlayAt { id: 2, at: 2 }));
        r.say(Ok(2));
        // One that played goes where it was left, and so does everyone of an older server.
        r.m.back();
        r.go(Row::Character(0));
        r.tap(vk::ENTER);
        assert_eq!(r.asked.as_ref().unwrap().1, Ask::Play { id: 1 });
        r.say(Ok(1));
        r.starts = Arc::default();
        r.frame();
        r.go(Row::Character(1));
        r.tap(vk::ENTER);
        assert_eq!(r.asked.unwrap().1, Ask::Play { id: 2 });
    }

    #[test]
    fn a_character_is_changed_or_deleted_after_a_question() {
        let mut r = Run::new(&[(1, "Ana", WOMAN), (2, "Bob", MAN)]);
        assert_eq!(r.m.focus, 1, "the last one played");
        r.tap(vk::RIGHT);
        r.tap(vk::ENTER);
        assert_eq!((r.m.screen, r.m.draft.id), (Screen::Edit, Some(2)));
        r.go(Row::Button(Do::Save));
        r.tap(vk::ENTER);
        assert_eq!(r.asked.as_ref().unwrap().1, Ask::Change { id: 2, look: Look::plain(MAN) });
        r.say(Ok(2));
        assert_eq!((r.m.screen, r.m.focus, r.m.button), (Screen::List, 1, 0));
        for _ in 0..3 {
            r.tap(vk::RIGHT);
        }
        r.tap(vk::ENTER);
        assert_eq!(r.m.screen, Screen::Delete);
        r.tap(vk::ENTER);
        assert!(r.m.screen == Screen::List && r.asked.is_none(), "the first answer is no");
        assert_eq!(r.m.focus, 1);
        r.tap(vk::RIGHT);
        r.tap(vk::RIGHT);
        r.tap(vk::ENTER);
        r.tap(vk::DOWN);
        r.tap(vk::ENTER);
        assert_eq!(r.asked.as_ref().unwrap().1, Ask::Delete { id: 2 });
        r.roster.characters.pop();
        r.say(Ok(2));
        assert_eq!((r.m.screen, r.m.rows()), (Screen::List, vec![Row::Character(0), Row::New]));
        // Five: no sixth.
        r.roster.characters = Run::new(&[(1, "a", WOMAN), (2, "b", WOMAN), (3, "c", WOMAN), (4, "d", WOMAN), (5, "e", WOMAN)]).roster.characters;
        r.frame();
        assert!(!r.m.rows().contains(&Row::New));
    }

    #[test]
    fn a_held_key_runs_through_the_list_and_one_held_at_the_opening_does_nothing() {
        let mut r = Run::new(&[]);
        r.m.held.known = false;
        r.keys(&[vk::ENTER]);
        r.keys(&[vk::ENTER]);
        assert_eq!(r.m.screen, Screen::List);
        r.keys(&[]);
        r.tap(vk::ENTER);
        r.tap(vk::ENTER);
        r.go(Row::Person);
        let at = |r: &Run| r.m.position(Row::Person).unwrap().0;
        assert_eq!(at(&r), 1);
        r.keys(&[vk::RIGHT]);
        assert_eq!(at(&r), 2);
        for _ in 0..40 {
            r.keys(&[vk::RIGHT]);
        }
        assert_eq!(at(&r), 2, "320 ms");
        for _ in 0..85 {
            r.keys(&[vk::RIGHT]);
        }
        let slow = at(&r);
        assert!((10..=13).contains(&slow), "{slow}");
        for _ in 0..125 {
            r.keys(&[vk::RIGHT]);
        }
        assert!(at(&r) > slow + 25, "faster after a while");
    }

    #[test]
    fn the_pointer_turns_the_person_and_presses_what_is_painted() {
        let mut r = Run::new(&[(1, "Ana", WOMAN)]);
        r.m.size = (1000.0, 500.0);
        r.m.zones = vec![
            (Rect::new(0.0, 0.0, 300.0, 500.0), Hit::Panel),
            (Rect::new(10.0, 10.0, 200.0, 50.0), Hit::Row(1)),
        ];
        let point = |r: &mut Run, x: f32, y: f32, left: bool| {
            r.now += 8;
            let pointer = Some(Pointer { x: x / 1000.0, y: y / 500.0, left });
            r.m.input(Input { pointer, ..Input::default() }, r.now);
        };
        point(&mut r, 700.0, 100.0, false);
        point(&mut r, 700.0, 100.0, true);
        assert_eq!(r.m.turn, 0.0);
        point(&mut r, 800.0, 100.0, true);
        assert!((r.m.turn - 0.6).abs() < 1e-4, "{}", r.m.turn);
        // Dragged over the panel: still the person, no press.
        point(&mut r, 100.0, 30.0, true);
        assert_eq!(r.m.screen, Screen::List);
        point(&mut r, 100.0, 30.0, false);
        let turn = r.m.turn;
        point(&mut r, 100.0, 200.0, true);
        point(&mut r, 150.0, 200.0, true);
        assert_eq!(r.m.turn, turn, "a drag from the panel turns nobody");
        point(&mut r, 100.0, 30.0, false);
        point(&mut r, 100.0, 30.0, true);
        assert_eq!(r.m.screen, Screen::Sex, "a new character");
    }

    #[test]
    fn the_body_is_shaped_and_what_was_chosen_stays_on_another_person() {
        let mut r = Run::new(&[(1, "Ana", WOMAN)]);
        r.tap(vk::RIGHT);
        r.tap(vk::ENTER);
        r.tap(vk::TAB);
        r.tap(vk::TAB);
        let short = r.m.rows();
        assert_eq!(short[..4], [Row::Figure(SIZE), Row::Figure(FAT), Row::Figure(MUSCLE), Row::Button(Do::Parts)]);
        assert_eq!(short[4..], [Row::Button(Do::Base), Row::Button(Do::Save)]);
        r.tap(vk::LEFT);
        assert_eq!((r.m.value(Row::Figure(SIZE)), r.look.unwrap().figure[SIZE as usize]), ("-1".into(), -1));
        r.go(Row::Button(Do::Parts));
        r.tap(vk::ENTER);
        r.go(Row::Figure(CALVES));
        for _ in 0..30 {
            r.tap(vk::RIGHT);
        }
        assert_eq!(r.look.unwrap().figure[CALVES as usize], FIGURE_MOST);
        // A bar follows the pointer, also when it leaves the bar.
        let i = r.m.rows().iter().position(|&x| x == Row::Figure(FAT)).unwrap();
        r.m.size = (1000.0, 500.0);
        r.m.zones = vec![(Rect::new(0.0, 0.0, 300.0, 500.0), Hit::Panel), (Rect::new(100.0, 10.0, 100.0, 20.0), Hit::Bar(i))];
        for (x, y, left, fat) in [(125.0, 15.0, false, 0), (125.0, 15.0, true, -5), (180.0, 300.0, true, 6), (900.0, 300.0, true, 10), (110.0, 15.0, false, 10)] {
            r.now += 8;
            let pointer = Some(Pointer { x: x / 1000.0, y: y / 500.0, left });
            r.m.input(Input { pointer, ..Input::default() }, r.now);
            assert_eq!(r.m.draft.look.figure[FAT as usize], fat, "{x} {left}");
        }
        assert_eq!((r.m.focus, r.m.turn), (i, 0.0));
        // Another person: the same build. Back from there is the editor, for one that exists.
        let figure = r.m.draft.look.figure;
        r.go(Row::Button(Do::Base));
        r.tap(vk::ENTER);
        assert_eq!(r.m.screen, Screen::Person);
        r.go(Row::Button(Do::Random));
        r.tap(vk::ENTER);
        let look = r.look.unwrap();
        assert!(look.figure == figure && look.model != WOMAN && !look.man && look.allowed());
        r.tap(vk::ESCAPE);
        assert_eq!((r.m.screen, r.m.tab), (Screen::Edit, BODY_TAB));
        r.go(Row::Button(Do::Reset));
        r.tap(vk::ENTER);
        assert_eq!(r.look.unwrap().figure, [0; FIGURES]);
    }

    /// The editor of a character there is, on a tab.
    fn editing(man: bool, tab: usize) -> Run {
        let mut r = Run::new(&[(1, "Ana", if man { MAN } else { WOMAN })]);
        r.tap(vk::RIGHT);
        r.tap(vk::ENTER);
        for _ in 0..tab {
            r.tap(vk::TAB);
        }
        assert_eq!((r.m.screen, r.m.tab), (Screen::Edit, tab));
        r
    }

    #[test]
    fn a_hair_colour_never_changes_the_cut_and_waits_for_one() {
        for numbers in [true, false] {
            let mut r = editing(true, 0);
            if numbers {
                r.numbers();
                assert_eq!(r.m.rows()[..4], [Row::Tiles, Row::Slot(HAIR), Row::Slot(HAIR_COLOUR), Row::Slot(BEARD)]);
            } else {
                assert_eq!(r.m.slots(), [HAIR, HAIR_COLOUR, BEARD]);
            }
            let colour = |r: &mut Run| {
                if numbers {
                    r.go(Row::Slot(HAIR_COLOUR));
                    r.tap(vk::RIGHT);
                } else {
                    r.click(Hit::Chip(1));
                    r.click(Hit::Tile(3));
                }
            };
            // The cut they came with, then a shaved head: no colour.
            colour(&mut r);
            assert!(r.m.off(HAIR_COLOUR) && r.look.unwrap() == Look::plain(MAN));
            r.m.draft.look.wear(HAIR, Some(Worn::default()));
            colour(&mut r);
            assert!(r.m.off(HAIR_COLOUR) && r.item(HAIR_COLOUR).is_none());
            // A cut of the list: the colour changes, and only it.
            let cut = Worn { item: wardrobe::pieces(HAIR, true).nth(4).unwrap().item, variant: 0 };
            r.m.draft.look.wear(HAIR, Some(cut));
            for _ in 0..3 {
                r.frame();
            }
            colour(&mut r);
            let first = r.item(HAIR_COLOUR);
            assert!(first.is_some() && r.m.worn(HAIR) == Some(cut));
            // The states of a cut or a beard are offered as no colours.
            r.m.draft.look.wear(BEARD, wardrobe::pieces(BEARD, true).next().map(|p| Worn { item: p.item, variant: 0 }));
            for _ in 0..3 {
                r.frame();
            }
            assert!(!r.m.rows().iter().any(|row| matches!(row, Row::Colour(_))), "{:?}", r.m.rows());
            // The colour stays through another cut, and through none.
            r.m.put(HAIR, 0);
            colour(&mut r);
            assert_eq!((r.item(HAIR), r.item(HAIR_COLOUR)), (None, first));
        }
    }

    #[test]
    fn the_switch_goes_from_tiles_to_numbers_and_stays() {
        let mut r = editing(false, 3);
        assert_eq!(r.m.rows(), [Row::Tiles, Row::Slots, Row::Grid(TOP), Row::Button(Do::Save)]);
        assert_eq!(r.m.focus, 1, "on what is changed, not on the switch");
        r.go(Row::Tiles);
        r.tap(vk::ENTER);
        assert!(r.m.numbers && r.m.rows().contains(&Row::Slot(SHOES)));
        r.tap(vk::RIGHT);
        assert!(!r.m.numbers);
        r.tap(vk::RIGHT);
        assert!(!r.m.numbers, "right is on");
        r.click(Hit::Row(0));
        assert!(r.m.numbers);
        r.tap(vk::TAB);
        assert!(r.m.rows().contains(&Row::Slot(HAT)));
        r.tap(vk::ESCAPE);
        r.tap(vk::RIGHT);
        r.tap(vk::ENTER);
        assert!(r.m.numbers && r.m.rows()[1] == Row::Slot(HAIR), "also for another character");
        // The body has no pieces.
        r.tap(vk::TAB);
        r.tap(vk::TAB);
        assert!(!r.m.rows().contains(&Row::Tiles));
    }

    #[test]
    fn a_tile_is_pointed_at_with_the_arrows_and_put_on_with_enter() {
        let mut r = editing(false, 4);
        let hats: Vec<u32> = wardrobe::pieces(HAT, false).map(|p| p.item).collect();
        let of = hats.len() + 2;
        assert_eq!((r.m.slot(), r.m.tiles(HAT)), (Some(HAT), of));
        r.tap(vk::DOWN);
        assert_eq!((r.m.rows()[r.m.focus], r.m.tile), (Row::Grid(HAT), 0));
        // As they came, nothing, then the pieces: pointed at, nothing is put on yet.
        r.tap(vk::RIGHT);
        r.tap(vk::DOWN);
        assert_eq!((r.m.tile, r.item(HAT)), (COLUMNS + 1, None));
        r.tap(vk::ENTER);
        assert_eq!((r.item(HAT), r.look.unwrap().allowed()), (Some(hats[COLUMNS - 1]), true));
        // Sideways to the next page, on the same line, and back.
        for _ in 0..3 {
            r.tap(vk::RIGHT);
        }
        assert_eq!(r.m.tile, PAGE + COLUMNS);
        r.tap(vk::LEFT);
        assert_eq!(r.m.tile, 2 * COLUMNS - 1);
        // Up leaves the page for the slots, and down for what is under it.
        r.tap(vk::UP);
        r.tap(vk::UP);
        assert_eq!(r.m.rows()[r.m.focus], Row::Slots);
        for _ in 0..LINES {
            r.tap(vk::DOWN);
        }
        assert_eq!((r.m.rows()[r.m.focus], r.m.tile), (Row::Grid(HAT), PAGE - 1));
        r.tap(vk::DOWN);
        assert_eq!(r.m.rows()[r.m.focus], Row::Colour(HAT));
        // Its colours, and the same piece again keeps the one it has.
        r.tap(vk::RIGHT);
        assert_eq!(r.m.worn(HAT).unwrap().variant, 11);
        r.click(Hit::Shade(2));
        r.click(Hit::Tile(COLUMNS + 1));
        assert_eq!(r.m.worn(HAT), Some(Worn { item: hats[COLUMNS - 1], variant: 12 }));
        // Another slot starts on what it has, and so does this one when it is back.
        r.click(Hit::Chip(1));
        assert_eq!((r.m.rows()[r.m.focus], r.m.slot(), r.m.tile), (Row::Slots, Some(GLASSES), 0));
        r.tap(vk::LEFT);
        assert_eq!((r.m.slot(), r.m.tile), (Some(HAT), COLUMNS + 1));
        // The first page and the last one follow each other; a tile past the end is none.
        r.tap(vk::ENTER);
        r.click(Hit::Page(false));
        assert_eq!(r.m.tile / PAGE, (of - 1) / PAGE);
        r.click(Hit::Page(true));
        assert_eq!(r.m.tile / PAGE, 0);
        let look = r.look;
        r.click(Hit::Tile(of));
        assert_eq!(r.look, look);
        r.click(Hit::Tile(1));
        assert_eq!(r.item(HAT), Some(0), "nothing on the head");
        r.click(Hit::Tile(0));
        assert_eq!(r.item(HAT), None);
    }

    #[test]
    fn a_held_arrow_runs_through_the_pages_and_stops_at_the_end() {
        let mut r = editing(true, 3);
        r.tap(vk::DOWN);
        let of = r.m.tiles(TOP);
        assert!(of > 800);
        let hold = |r: &mut Run, key: u8, ms: u64| {
            for _ in 0..ms / 8 {
                r.keys(&[key]);
            }
            r.keys(&[]);
        };
        hold(&mut r, vk::RIGHT, 300);
        assert_eq!(r.m.tile, 1);
        hold(&mut r, vk::RIGHT, 12_000);
        assert_eq!(r.m.tile / PAGE, (of - 1) / PAGE, "the last page, and not round again");
        hold(&mut r, vk::LEFT, 12_000);
        assert_eq!(r.m.tile / PAGE, 0);
        // Held down, the tiles are not left.
        hold(&mut r, vk::DOWN, 2_000);
        assert_eq!((r.m.rows()[r.m.focus], r.m.tile / COLUMNS), (Row::Grid(TOP), LINES - 1));
        assert_eq!(r.item(TOP), None);
    }

    #[test]
    fn a_piece_that_does_not_go_on_is_remembered_for_that_person() {
        let mut r = editing(false, 4);
        r.click(Hit::Tile(2));
        let on = r.look.unwrap();
        r.seen = Seen { ready: true, model: WOMAN, look: 3, on, refused: 1 << HAT, ..Seen::default() };
        r.frame();
        assert!(r.m.refused(HAT));
        // The next one is not marked by the answer to the one before.
        r.click(Hit::Tile(3));
        let (first, second) = (on.worn[HAT as usize].unwrap().item, r.item(HAT).unwrap());
        assert!(!r.m.refused(HAT) && r.m.is_wrong(HAT, first) && !r.m.is_wrong(HAT, second));
        r.seen = Seen { on: r.look.unwrap(), refused: 0, ..r.seen.clone() };
        r.frame();
        assert!(!r.m.refused(HAT) && r.m.is_wrong(HAT, first));
    }

    #[test]
    fn the_wheel_zooms_wherever_the_pointer_is() {
        let mut r = editing(false, 3);
        r.m.size = (100.0, 100.0);
        r.m.zones = vec![(Rect::new(0.0, 0.0, 50.0, 100.0), Hit::Panel), (Rect::new(10.0, 10.0, 10.0, 10.0), Hit::Row(3))];
        let wheel = |r: &mut Run, x: f32, wheel: i8| {
            r.now += 8;
            r.m.input(Input { pointer: Some(Pointer { x, y: 0.15, left: false }), wheel, ..Input::default() }, r.now);
        };
        let focus = r.m.focus;
        wheel(&mut r, 0.15, 2);
        wheel(&mut r, 0.9, 1);
        assert_eq!((r.m.zoom, r.m.focus), (-0.375, focus), "over the panel as beside it");
        // The keys do the same, and another tab or slot keeps it.
        r.tap(vk::W);
        r.tap(vk::S);
        r.tap(vk::Z);
        assert_eq!(r.m.zoom, -0.5);
        r.tap(vk::TAB);
        r.tap(vk::RIGHT);
        assert_eq!((r.m.zoom, r.m.slot()), (-0.5, Some(GLASSES)));
        wheel(&mut r, 0.15, 100);
        assert_eq!(r.m.zoom, -1.0);
        wheel(&mut r, 0.15, -100);
        assert_eq!(r.m.zoom, 1.0);
        // Back in the list they stand as for the photo.
        r.tap(vk::ESCAPE);
        assert_eq!((r.m.screen, r.m.wish().view), (Screen::List, View::default()));
        // The letters are the name's while it is typed.
        r.m.screen = Screen::Name;
        r.tap(vk::W);
        assert_eq!(r.m.zoom, 0.0);
        wheel(&mut r, 0.15, 1);
        assert_eq!(r.m.zoom, -0.125);
    }

    #[test]
    fn a_lost_connection_keeps_the_character_being_made() {
        let mut r = Run::new(&[]);
        r.tap(vk::ENTER);
        r.tap(vk::ENTER);
        r.tap(vk::RIGHT);
        let look = r.look;
        for _ in 0..2 {
            r.go(Row::Button(Do::Next));
            r.tap(vk::ENTER);
        }
        r.tap(vk::ENTER);
        assert!(r.m.waits());
        r.m.feed(Feed::Choosing(Known { trouble: Some("x".into()), ..Known::default() }));
        assert!(!r.m.waits());
        r.frame();
        assert_eq!((r.m.screen, r.look), (Screen::Name, look));
    }
}
