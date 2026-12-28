//! The character menu: the account's characters (up to five), and the making of one in four steps
//! (a woman or a man, who of the game's people, what is changed on them, the name). Pure state:
//! the tick feeds it what it knows and takes what it wants ([`tick`]), the keys, the pad and the
//! pointer move it ([`input`]), [`crate::menu_paint`] draws it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use larp_ui::primitives::Rect;
use seventh_proto::look::{
    ARMS, BACK, BAG, BEARD, BELLY, BOTTOM, BUTT, CALVES, CHEST, DRESS, FAT, FIGURE_MOST, FIGURES, GLASSES, GLOVES, HAIR,
    HAIR_COLOUR, HAT, HIPS, JACKET, MASK, MUSCLE, NECK, SHIRT, SHOES, SHOULDERS, SIZE, TATTOO, THIGHS, TOP, UNDERWEAR, WATCH, Worn,
    can_be_bare, is_tattoo,
};
use seventh_proto::roster::{Answer, Ask, Entry, Roster};
use seventh_proto::wardrobe::{self, JASON, LUCIA};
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
    /// A woman, or (true) a man.
    Sex(bool),
    /// Who of the game's people, and in which of their looks.
    Person,
    Look,
    /// One of the body's sliders.
    Figure(u8),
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

pub fn slot_name(slot: u8) -> &'static str {
    match slot {
        HAIR => "Coiffure",
        HAIR_COLOUR => "Couleur des cheveux",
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
}

const REPEAT_AFTER_MS: u64 = 350;
const REPEAT_EVERY_MS: u64 = 70;
/// Held longer, a list is run through faster.
const FASTER_AFTER_MS: u64 = 1_500;
const FASTEST_AFTER_MS: u64 = 4_000;
const TURN_PER_MS: f32 = 0.0025;
const DRAG_TURN: f32 = 6.0;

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

/// The server's no, for the player.
fn refusal(why: &str) -> &'static str {
    match why {
        "name taken" => "Ce nom est déjà pris.",
        "at most 5 characters" => "Tu as déjà 5 personnages.",
        "look not allowed" => "Le serveur refuse cette apparence.",
        "not found" => "Ce personnage n'existe plus.",
        "already in the world" => "Ce personnage est déjà en jeu.",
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
            Screen::Sex => vec![Row::Sex(false), Row::Sex(true)],
            Screen::Person => vec![Row::Person, Row::Look, Row::Button(Do::Random), Row::Button(Do::Next)],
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
                for &slot in TAB_SLOTS[self.tab] {
                    if wardrobe::pieces(slot, self.draft.look.man).next().is_none() {
                        continue;
                    }
                    v.push(Row::Slot(slot));
                    if self.colours_on(slot).len() > 1 {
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

    /// The colours of the piece on a slot, once known.
    fn colours_on(&self, slot: u8) -> &[u32] {
        self.worn(slot).filter(|w| w.item != 0).and_then(|w| self.colours.get(&w.item)).map_or(&[], |v| v)
    }

    /// Which of how many (from 1) a line shows, where it is one of a list.
    pub(crate) fn position(&self, row: Row) -> Option<(usize, usize)> {
        let look = &self.draft.look;
        let (at, of) = match row {
            Row::Person => (wardrobe::people(look.man).position(|p| p.model == look.model)?, wardrobe::people(look.man).count()),
            Row::Look => {
                let seen = &self.known.seen;
                if seen.model != look.model {
                    return None;
                }
                (seen.looks.iter().position(|&l| l == look.preset)?, seen.looks.len())
            }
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
            Row::Look => self.position(row).map_or("…".into(), |(at, _)| format!("Style {at}")),
            Row::Figure(i) => match look.figure[i as usize] {
                0 => "Normal".into(),
                v => format!("{v:+}"),
            },
            Row::Slot(slot) => match self.worn(slot) {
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

    /// Whether what a line chose does not go on this person.
    pub(crate) fn refused(&self, row: Row) -> bool {
        matches!(row, Row::Slot(slot) if self.known.seen.model == self.draft.look.model
            && !self.known.seen.busy
            && self.known.seen.refused & 1 << slot != 0)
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
        self.focus = self.focus.min(self.rows().len().saturating_sub(1));
        self.wish()
    }

    fn answered(&mut self, ask: Ask, result: Result<i64, String>, roster: &Roster) {
        match (ask, result) {
            (_, Err(why)) => self.note = Some(refusal(&why)),
            (Ask::Create { .. } | Ask::Change { .. }, Ok(id)) => {
                self.show(Screen::List);
                // Facing the camera again, for their photo.
                (self.turn, self.zoom) = (0.0, 0.0);
                self.focus = roster.characters.iter().position(|c| c.id == id).unwrap_or(0);
            }
            (Ask::Delete { .. }, Ok(_)) => self.show(Screen::List),
            _ => {}
        }
    }

    fn wish(&mut self) -> Wish {
        let look = match self.screen {
            Screen::Sex => Some(self.of_sex(self.focus == 1)),
            Screen::Person | Screen::Edit | Screen::Name => Some(self.draft.look),
            Screen::List | Screen::Delete => {
                self.chosen().map(|c| c.look).or(self.known.roster.is_some().then(|| Look::plain(LUCIA)))
            }
        };
        let part = match (self.screen, self.rows().get(self.focus)) {
            (Screen::Edit, Some(Row::Slot(s) | Row::Colour(s))) => part_of(*s),
            (Screen::Edit, Some(Row::Figure(i))) => part_of_figure(*i),
            _ => Part::Whole,
        };
        let colours_of = match self.screen {
            Screen::Person | Screen::Edit => {
                self.draft.look.worn.iter().flatten().map(|w| w.item).find(|i| *i != 0 && !self.colours.contains_key(i))
            }
            _ => None,
        };
        let photo_of = self.chosen().filter(|_| self.screen == Screen::List).map(|c| (c.id, c.look));
        Wish { look, view: View { part, turn: self.turn, zoom: self.zoom }, colours_of, ask: self.send.take(), photo_of }
    }

    // ---- what the player does ------------------------------------------------------------------

    fn show(&mut self, screen: Screen) {
        (self.screen, self.focus, self.button, self.scroll, self.note) = (screen, 0, 0, 0.0, None);
        self.zones.clear();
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
            _ => Look::plain(if man { JASON } else { LUCIA }),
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
            Row::Look => {
                let seen = &self.known.seen;
                if seen.model == self.draft.look.model && !seen.looks.is_empty() {
                    let at = seen.looks.iter().position(|&l| l == self.draft.look.preset).unwrap_or(0);
                    self.draft.look.preset = seen.looks[wrap(at, by, seen.looks.len())];
                }
            }
            Row::Figure(i) => {
                let v = &mut self.draft.look.figure[i as usize];
                *v = (*v + by.signum() as i8).clamp(-FIGURE_MOST, FIGURE_MOST);
            }
            Row::Slot(slot) => {
                // How they came, bare where that can be, then every piece.
                let mut all: Vec<Option<Worn>> = vec![None];
                if can_be_bare(slot) {
                    all.push(Some(Worn::default()));
                }
                all.extend(wardrobe::pieces(slot, man).map(|p| Some(Worn { item: p.item, variant: 0 })));
                let item = self.worn(slot).map(|w| w.item);
                let at = all.iter().position(|w| w.map(|w| w.item) == item).unwrap_or(0);
                self.draft.look.wear(slot, all[wrap(at, by, all.len())]);
            }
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
            Row::New | Row::Sex(_) | Row::Name | Row::Button(_) => {}
        }
    }

    fn enter(&mut self, row: Row) {
        self.note = None;
        match row {
            Row::Character(i) => {
                let Some(c) = self.characters().get(i).cloned() else { return };
                match self.button {
                    0 => self.ask(Ask::Play { id: c.id }),
                    1 => {
                        self.draft = Draft { id: Some(c.id), look: c.look, name: c.name, named: true };
                        self.tab = 0;
                        self.show(Screen::Edit);
                    }
                    _ => {
                        self.draft = Draft { id: Some(c.id), look: c.look, name: c.name, named: true };
                        self.show(Screen::Delete);
                    }
                }
            }
            Row::New => {
                self.draft = Draft::default();
                self.tab = 0;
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
            Screen::Sex | Screen::Edit | Screen::Delete => {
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
            (self.tab, self.focus, self.scroll) = (tab, 0, 0.0);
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
            Press::Click(Hit::Row(i)) => {
                self.focus = i;
                match rows.get(i) {
                    Some(&row @ (Row::New | Row::Sex(_) | Row::Button(_))) => self.enter(row),
                    Some(Row::Character(_)) => self.button = 0,
                    _ => {}
                }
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
            return;
        }
        // The person: turned with the pointer beside the panel, the stick or two keys.
        let at = i.pointer.map(|p| (p.x * self.size.0, p.y * self.size.1));
        let hit = at.and_then(|(x, y)| self.zones.iter().rev().find(|z| z.0.contains(x, y)).map(|z| z.1));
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
        if i.wheel != 0 {
            if hit.is_some() {
                let last = self.rows().len().saturating_sub(1) as i64;
                self.focus = (self.focus as i64 - i.wheel as i64).clamp(0, last) as usize;
            } else {
                self.zoom = (self.zoom - i.wheel as f32 * 0.2).clamp(-1.0, 1.0);
            }
        }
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
        assert_eq!((r.m.screen, r.look), (Screen::Sex, Some(Look::plain(LUCIA))));
        r.go(Row::Sex(true));
        assert_eq!(r.look, Some(Look::plain(JASON)));
        r.tap(vk::ENTER);
        // Then who of the men.
        assert_eq!((r.m.screen, r.m.position(Row::Person).unwrap().0), (Screen::Person, 1));
        r.tap(vk::RIGHT);
        let person = wardrobe::people(true).nth(1).unwrap();
        let model = person.model;
        assert_eq!((r.m.value(Row::Person), r.look.unwrap().body()), (person.name.into(), model));
        // The look the game gave, then the next one of that person's.
        r.seen = Seen { ready: true, model, looks: vec![7, 8, 9], look: 8, ..Seen::default() };
        r.frame();
        assert_eq!(r.m.position(Row::Look), Some((2, 3)));
        r.go(Row::Look);
        r.tap(vk::RIGHT);
        assert_eq!(r.look.unwrap().preset, 9);
        // Then what is changed on him. Back and forth loses nothing.
        r.go(Row::Button(Do::Next));
        r.tap(vk::ENTER);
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
    fn a_character_is_changed_or_deleted_after_a_question() {
        let mut r = Run::new(&[(1, "Ana", LUCIA), (2, "Bob", JASON)]);
        assert_eq!(r.m.focus, 1, "the last one played");
        r.tap(vk::RIGHT);
        r.tap(vk::ENTER);
        assert_eq!((r.m.screen, r.m.draft.id), (Screen::Edit, Some(2)));
        r.go(Row::Button(Do::Save));
        r.tap(vk::ENTER);
        assert_eq!(r.asked.as_ref().unwrap().1, Ask::Change { id: 2, look: Look::plain(JASON) });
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
        r.roster.characters = Run::new(&[(1, "a", LUCIA), (2, "b", LUCIA), (3, "c", LUCIA), (4, "d", LUCIA), (5, "e", LUCIA)]).roster.characters;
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
        let mut r = Run::new(&[(1, "Ana", LUCIA)]);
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
        let mut r = Run::new(&[(1, "Ana", LUCIA)]);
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
        assert!(look.figure == figure && look.model != LUCIA && !look.man && look.allowed());
        r.tap(vk::ESCAPE);
        assert_eq!((r.m.screen, r.m.tab), (Screen::Edit, BODY_TAB));
        r.go(Row::Button(Do::Reset));
        r.tap(vk::ENTER);
        assert_eq!(r.look.unwrap().figure, [0; FIGURES]);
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
