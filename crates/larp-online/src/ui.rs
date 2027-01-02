//! The overlay: a connection badge under the game's map and the chat over it, the character's level at the top
//! ([`crate::rank`]), name tags over the other players.
//! Painted through `larp_ui`'s [`Painter`] by the in-game overlay's pass (the engine registers
//! [`paint`] and [`active`] with `larp_ingame_ui::ext`); keys come through [`on_keys`] (the
//! GameInput poll: virtual keys held) and typed characters through [`on_char`] (`WM_CHAR`).
//!
//! Chat: `T` opens the line, Enter sends, Esc cancels, Backspace erases; while the line is open
//! every key is swallowed before the game sees it.
//!
//! The online menu's key (F5) opens the panel on the left ([`crate::hub`]); the key that shows the
//! game's health and money shows the level too. An administrator's key (F6) opens theirs in the same
//! place ([`crate::admin`]): the one closes the other.
//!
//! The phone's key (F2) opens the phone ([`crate::phone`]).
//!
//! The map key (`M`, or what the player bound): once the story is over it opens and closes the
//! full map itself ([`MapKey`]), the pause menu's map being greyed until the prologue was played.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use larp_ui::primitives::Rect;
use larp_ui::theme::{Rgba, TypeToken, vd};
pub use larp_ui::views::Painter;

use crate::net::{ChatLine, ConnState, News};
use crate::pad::{Hands, Held, USE};
use crate::{look, rank};

/// The title's camera, as the engine reads it: rows right, up, back and position (a point of the
/// camera's space times the matrix is the point in the world), vertical field of view in degrees
/// and the aspect of the output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraPose {
    pub matrix: [[f32; 4]; 4],
    pub fov_degrees: f32,
    pub aspect: f32,
}

/// A chat line is shown this long after it arrived.
pub const CHAT_SHOWN_MS: u64 = 20_000;
pub const CHAT_LINES: usize = 8;
/// Name tags beyond this are not drawn.
pub const TAG_RANGE_M: f32 = 150.0;
/// The most characters in one chat line typed.
const INPUT_MAX: usize = 200;
/// The character of the key that opened the line, arriving right after, is not typed.
const OPEN_ECHO_MS: u64 = 250;

const VK_T: u8 = 0x54;
const VK_RETURN: u8 = 0x0D;
const VK_ESCAPE: u8 = 0x1B;
const VK_BACK: u8 = 0x08;

static CAMERA: OnceLock<fn() -> Option<CameraPose>> = OnceLock::new();

/// Sets what reads the title's camera (the engine's `latest_camera`).
pub fn set_camera_source(f: fn() -> Option<CameraPose>) {
    let _ = CAMERA.set(f);
}

#[derive(Debug, Default)]
pub struct Chat {
    pub open: bool,
    pub input: String,
    opened_at: u64,
    held: Vec<u8>,
}

/// What one key edge does.
#[derive(Debug, PartialEq)]
pub enum Act {
    None,
    Open,
    Send(String),
    Cancel,
}

impl Chat {
    /// The keys held now (virtual-key codes). Returns the action of the edges seen, and whether
    /// the keys are to be swallowed (the line is open).
    pub fn keys(&mut self, down: &[u8], now: u64) -> (Act, bool) {
        let mut act = Act::None;
        for &vk in down {
            if self.held.contains(&vk) {
                continue;
            }
            match (self.open, vk) {
                (false, VK_T) => {
                    self.open = true;
                    self.input.clear();
                    self.opened_at = now;
                    act = Act::Open;
                }
                (true, VK_RETURN) => {
                    let text = std::mem::take(&mut self.input);
                    self.open = false;
                    let text = text.trim().to_string();
                    act = if text.is_empty() { Act::Cancel } else { Act::Send(text) };
                }
                (true, VK_ESCAPE) => {
                    self.open = false;
                    self.input.clear();
                    act = Act::Cancel;
                }
                (true, VK_BACK) => {
                    self.input.pop();
                }
                _ => {}
            }
        }
        self.held = down.to_vec();
        (act, self.open)
    }

    /// A typed character (`WM_CHAR`). Returns whether it was taken.
    pub fn char(&mut self, c: u32, now: u64) -> bool {
        if !self.open {
            return false;
        }
        let Some(ch) = char::from_u32(c) else { return true };
        if ch.is_control() {
            return true;
        }
        if (ch == 't' || ch == 'T') && self.input.is_empty() && now.saturating_sub(self.opened_at) < OPEN_ECHO_MS {
            return true;
        }
        if self.input.len() + ch.len_utf8() <= INPUT_MAX {
            self.input.push(ch);
        }
        true
    }
}

/// What the keys held this poll become.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    /// The chat line is open: none is the game's.
    pub all: bool,
    /// The map key is ours: the game is not given it.
    pub map: bool,
    /// The game is to see its "back" button held (it closes the map).
    pub back: bool,
    /// The online menu's key and the phone's are ours.
    pub menu: bool,
    /// The administrators' key is ours.
    pub admin: bool,
    /// The player flies: the game gets nothing but where they look.
    pub fly: bool,
    /// What it is given meanwhile so as not to think them gone ([`crate::powers::Stir`]).
    pub stir: (i8, bool),
    /// The keys that move through the panel ([`crate::hub::KEYS`]) are ours.
    pub panel: bool,
    /// The one that uses things is ours: a shop of ours is offered ([`crate::shops`]).
    pub act: bool,
    /// The buttons of a pad that are ours, in the game's bits.
    pub pad: u32,
}

/// What is held this poll (virtual keys), and the keys the player bound.
#[derive(Clone, Copy, Debug, Default)]
pub struct Down<'a> {
    pub keys: &'a [u8],
    pub map: &'a [u8],
    pub menu: &'a [u8],
    pub admin: &'a [u8],
    /// Where the keys that walk and a pad push: right, ahead, up; and the wheel's notches since
    /// the last poll. Only while the player flies.
    pub go: [f32; 3],
    pub wheel: i8,
    pub phone: &'a [u8],
    pub act: &'a [u8],
    /// The game's own "show health and money", from the keys or a pad.
    pub hud: bool,
    /// A pad's buttons, in the game's bits, and what was last played with.
    pub pad: u32,
    pub device: Held,
}

/// How long "back" is held to close the map.
const BACK_MS: u64 = 150;

static MAP_READY: AtomicBool = AtomicBool::new(false);
static MAP_OPEN: AtomicBool = AtomicBool::new(false);
static MAP_WISH: AtomicBool = AtomicBool::new(false);

/// From the tick: whether the map key is ours, and whether the map shows.
pub(crate) fn set_map(ready: bool, open: bool) {
    MAP_READY.store(ready, Ordering::Relaxed);
    MAP_OPEN.store(open, Ordering::Relaxed);
}

pub(crate) fn map_shows() -> bool {
    MAP_OPEN.load(Ordering::Relaxed)
}

/// From the tick: whether the player asked for the map since the last call.
pub(crate) fn take_map_wish() -> bool {
    MAP_WISH.swap(false, Ordering::Relaxed)
}

/// The map key's edges.
#[derive(Debug, Default)]
pub struct MapKey {
    held: bool,
    back_until: u64,
}

impl MapKey {
    /// One poll. Returns (open the map, the key is ours, "back" held).
    pub fn poll(&mut self, held: bool, ready: bool, open: bool, now: u64) -> (bool, bool, bool) {
        let pressed = held && !self.held;
        self.held = held;
        if !ready {
            self.back_until = 0;
            return (false, false, false);
        }
        if pressed && open {
            self.back_until = now + BACK_MS;
        }
        (pressed && !open, held, now < self.back_until)
    }
}

/// The keys that closed the chat line or the panel, until they are let go: Escape would open the
/// game's pause menu.
static LATCH: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Whether keys taken a poll ago still are.
fn latched(latch: &mut Vec<u8>, down: &[u8], taken: bool) -> bool {
    if taken {
        *latch = down.iter().copied().filter(|k| crate::hub::KEYS.contains(k)).collect();
    } else {
        latch.retain(|k| down.contains(k));
    }
    !latch.is_empty()
}

static PAD: Mutex<Hands> = Mutex::new(Hands::new());

static MAP_KEY: Mutex<MapKey> = Mutex::new(MapKey { held: false, back_until: 0 });

static CHAT: Mutex<Chat> = Mutex::new(Chat { open: false, input: String::new(), opened_at: 0, held: Vec::new() });

fn chat() -> std::sync::MutexGuard<'static, Chat> {
    CHAT.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn reset() {
    *chat() = Chat::default();
    *crate::hub::hub() = None;
    *crate::admin::panel() = None;
    *crate::shops::desk() = None;
}

/// Whether the overlay has something to draw: the client is installed.
pub fn active() -> bool {
    crate::active() || crate::shared().is_some()
}

/// Whether something is typed: the chat line, or a name in the panel.
pub fn chat_open() -> bool {
    chat().open || typing()
}

/// In one of the two panels.
fn typing() -> bool {
    crate::hub::hub().as_ref().is_some_and(|h| h.open && h.typing.is_some()) || crate::admin::is_typing()
}

fn hub_open() -> bool {
    crate::hub::hub().as_ref().is_some_and(|h| h.open)
}

/// The two panels' turn with the keys: they stand in the same place, and the one that opens closes
/// the other. `chatting`: the chat line has the keys.
fn panels(d: &Down, chatting: bool, now: u64) -> crate::hub::Taken {
    let was = (hub_open(), crate::admin::is_open());
    // What is typed in the one is not for the other.
    let ours = panel_keys(d, chatting || crate::admin::is_typing(), now);
    one_at_a_time(was);
    let writing = typing() && !crate::admin::is_typing();
    let down = if chatting || writing { &[][..] } else { d.keys };
    let theirs = crate::admin::keys(down, d.admin, !map_shows(), now);
    one_at_a_time(was);
    crate::hub::Taken { all: ours.all || theirs.all, panel: ours.panel || theirs.panel }
}

/// Of the two panels, the one that was not open before stays. `was`: whether each was.
fn one_at_a_time(was: (bool, bool)) {
    match (hub_open(), crate::admin::is_open()) {
        (true, true) if was.0 => {
            if let Some(h) = crate::hub::hub().as_mut() {
                h.close();
            }
        }
        (true, true) => crate::admin::close(),
        _ => {}
    }
}

/// What the hands ask of the flight, when nothing else has them; whether the player flies.
fn flying(d: &Down, free: bool, now: u64) -> (bool, (i8, bool)) {
    static STIR: Mutex<crate::powers::Stir> = Mutex::new(crate::powers::Stir::new());
    let shown = crate::powers::shown();
    let fly = shown.flying && !map_shows();
    let stir = STIR.lock().unwrap_or_else(|e| e.into_inner()).push(fly, shown.cinema, now);
    if !shown.flying {
        return (false, stir);
    }
    let any = |keys: [u8; 3]| d.keys.iter().any(|k| keys.contains(k));
    if free {
        let up = any([0x20; 3]) as i8 - any([0x11, 0xA2, 0xA3]) as i8;
        let go = [d.go[0], d.go[1], (d.go[2] + up as f32).clamp(-1.0, 1.0)];
        crate::powers::hands(crate::powers::Hands { go, fast: any([0x10, 0xA0, 0xA1]), slow: any([0x12, 0xA4, 0xA5]), wheel: d.wheel as i32 }, now);
    }
    (fly, stir)
}

/// The panel's turn with the keys.
fn panel_keys(d: &Down, chatting: bool, now: u64) -> crate::hub::Taken {
    let Some(shared) = crate::shared() else { return Default::default() };
    let my_pos = crate::my_position();
    let (known, may) = {
        let sh = shared.lock().unwrap_or_else(|e| e.into_inner());
        let may = sh.state.is_welcomed() && sh.playing.is_some() && !MAP_OPEN.load(Ordering::Relaxed);
        (crate::hub::Known::of(&sh, my_pos), may)
    };
    let down = if chatting { &[][..] } else { d.keys };
    let mut hub = crate::hub::hub();
    let (taken, ask) = hub.get_or_insert_default().poll(down, d.menu, may, now, known);
    if let Some((number, ask)) = ask {
        crate::send(crate::net::Outgoing::Ask { number, ask });
    }
    taken
}

fn may_phone() -> bool {
    crate::shared().is_some_and(|sh| {
        let sh = sh.lock().unwrap_or_else(|e| e.into_inner());
        sh.state.is_welcomed() && sh.playing.is_some() && !map_shows() && !crate::homes::page::is_open()
    })
}

/// F7, an administrator's.
fn film_key(down: &[u8], may: bool) {
    static HELD: AtomicBool = AtomicBool::new(false);
    let held = down.contains(&crate::film::KEY);
    if held && !HELD.swap(held, Ordering::Relaxed) && may && crate::homes::is_admin() {
        crate::film::order(crate::film::Cut::Hide);
    } else if !held {
        HELD.store(false, Ordering::Relaxed);
    }
}

/// Our own shops' turn with the keys, when nothing else has them.
fn shop_keys(d: &Down, free: bool, now: u64) -> crate::shops::Taken {
    let may = free && may_phone() && !crate::phone::is_open() && !hub_open() && !crate::admin::is_open();
    // The arrows move through the list: they do not open it.
    let act: Vec<u8> = d.act.iter().copied().filter(|k| !crate::hub::KEYS.contains(k)).collect();
    crate::shops::desk().as_mut().map_or_else(Default::default, |s| s.poll(d.keys, &act, may, now))
}

/// The keys held this poll: what the game gets of them.
pub fn on_keys(d: Down) -> Keys {
    if !active() {
        return Keys::default();
    }
    // The photos of what is sold are being taken: one can only stop them.
    if crate::homes::cars_keys(d.keys) || crate::homes::goods_keys(d.keys) || crate::homes::census_keys(d.keys) {
        latched(&mut LATCH.lock().unwrap_or_else(|e| e.into_inner()), d.keys, true);
        return Keys { all: true, menu: true, admin: true, pad: u32::MAX, ..Keys::default() };
    }
    let now = crate::now_ms();
    let mut hands = PAD.lock().unwrap_or_else(|e| e.into_inner());
    let device = hands.device(d.device, now);
    crate::pad::show(device);
    // A button of a pad is one more key, and the one shown is the first.
    let in_panel = hub_open() || crate::admin::is_open() || crate::shops::is_open();
    let held = [d.keys, &hands.keys(d.pad, in_panel)].concat();
    let act = if device == Held::Keys { [d.act, &[USE]].concat() } else { [&[USE], d.act].concat() };
    let d = Down { keys: &held, act: &act, ..d };
    let (down, map_keys) = (d.keys, d.map);
    let typing = typing();
    film_key(d.keys, !typing && !chat().open);
    // A name being typed has the letters; the chat line then sees none of them.
    let was_open = chat().open;
    let (act, open) = if typing { (Act::None, false) } else { chat().keys(down, now) };
    let panel = panels(&d, open || was_open, now);
    if let Act::Send(text) = act {
        match text.as_str() {
            "/perso" | "/personnages" => crate::send(crate::net::Outgoing::Ask {
                number: crate::net::ASK_LEAVE,
                ask: seventh_proto::roster::Ask::Leave,
            }),
            "/boutique" => crate::shops::bring_circle(),
            "/monter" => crate::cars::ask_in(),
            "/anim" => crate::shops::tell_player(if crate::pose::switch() {
                "Animations des autres joueurs : affichées telles qu'elles sont chez eux."
            } else {
                "Animations des autres joueurs : coupées, ils marchent simplement."
            }),
            "/interieurs" | "/intérieurs" => crate::homes::wish(crate::homes::Wish::Shells),
            "/admins" => crate::homes::wish(crate::homes::Wish::Admins),
            // Walls to try the drawing of ours: not for who plays.
            "/maison" | "/maison autre" if !crate::homes::is_admin() => crate::shops::tell_player("Réservé aux administrateurs."),
            "/maison" => crate::house::probe::ask(),
            "/maison autre" => crate::house::probe::ask_other(),
            "/pnj" => crate::shops::tell_player(if crate::street::switch() {
                "Passants et circulation : les mêmes que les joueurs proches."
            } else {
                "Passants et circulation : ceux de ton jeu seulement."
            }),
            _ => crate::send(crate::net::Outgoing::Say(text)),
        }
    }
    let all = open || panel.all;
    let map_held = !all && down.iter().any(|k| map_keys.contains(k));
    let (wish, map, back) = MAP_KEY.lock().unwrap_or_else(|e| e.into_inner()).poll(
        map_held,
        MAP_READY.load(Ordering::Relaxed) && crate::active(),
        MAP_OPEN.load(Ordering::Relaxed),
        crate::now_ms(),
    );
    if wish {
        MAP_WISH.store(true, Ordering::Relaxed);
    }
    rank::meter().hud_key(d.hud && !all && !panel.panel && !in_panel, now);
    let phoning = !all && down.iter().any(|k| d.phone.contains(k));
    if crate::phone::key(phoning, may_phone()) {
        if let Some(h) = crate::hub::hub().as_mut() {
            h.open = false;
        }
        crate::admin::close();
    }
    let free = !all && !was_open;
    let (fly, stir) = flying(&d, free && may_phone() && !crate::phone::is_open(), now);
    let act: Vec<u8> = d.act.iter().copied().filter(|k| !crate::hub::KEYS.contains(k)).collect();
    let held_act = down.iter().any(|k| act.contains(k));
    // Nor through a door in full flight.
    let nothing_open = may_phone() && !crate::phone::is_open() && !hub_open() && !crate::admin::is_open() && !fly;
    // The money of a heist, when nothing else of the city is there; a door goes before a shop.
    let money = crate::heist::hand().act(held_act, act.first().copied().unwrap_or(b'E'), free && nothing_open, now)
        | crate::race::hand().act(held_act, act.first().copied().unwrap_or(b'E'), free && nothing_open, now)
        | crate::haul::hand().act(held_act, act.first().copied().unwrap_or(b'E'), free && nothing_open, now)
        | crate::rob::hand().act(held_act, act.first().copied().unwrap_or(b'E'), free && nothing_open);
    // Held before another group's base it begins a raid; what a press does there comes after it.
    let (raid, held_act) = crate::raid::hand().act(held_act, act.first().copied().unwrap_or(b'E'), free && nothing_open && !money, now);
    let bell = crate::homes::page::pad_offers() & crate::pad::UP != 0;
    crate::raid::hand().defend(down.iter().any(|k| [crate::homes::page::KEY_OPEN, crate::pad::YES].contains(k)), free && nothing_open && !bell, now);
    let door = money | raid | crate::homes::page::act(held_act, act.first().copied().unwrap_or(b'E'), free && nothing_open);
    crate::homes::page::at_bell(down, free && nothing_open);
    let shop = shop_keys(&d, free && !door, now);
    let closed = crate::phone::just_closed() | crate::homes::page::just_closed() | crate::showcase::just_closed();
    let mut latch = LATCH.lock().unwrap_or_else(|e| e.into_inner());
    let held = latched(&mut latch, down, all || was_open || panel.panel || shop.panel || closed);
    if closed {
        hands.page_closed();
    }
    let may = free && nothing_open;
    let uses = if (shop.act || door) && may { crate::pad::LEFT } else { 0 };
    let offered = uses | if may { crate::homes::page::pad_offers() | if crate::raid::hand().defends { crate::pad::UP } else { 0 } } else { 0 };
    let pad = hands.ours(panel.panel || shop.panel, offered);
    Keys { all, map, back, menu: true, admin: crate::homes::is_admin(), fly, stir, panel: panel.panel || held, act: shop.act || door && held_act, pad }
}

/// A typed character (`WM_CHAR`'s `wParam`). `true`: taken by the chat line.
pub fn on_char(c: u32) -> bool {
    if !active() {
        return false;
    }
    if crate::menu::is_open() {
        return crate::menu::char(c);
    }
    if crate::phone::char(c) || crate::homes::page::char(c) {
        return true;
    }
    if crate::hub::hub().as_mut().is_some_and(|h| h.char(c)) || crate::admin::panel().as_mut().is_some_and(|a| a.char(c)) {
        return true;
    }
    chat().char(c, crate::now_ms())
}

/// World to screen: the normalised position (0..1 from the top left) of `world`, or `None` when it
/// is behind the camera.
pub fn world_to_screen(cam: &CameraPose, world: [f32; 3]) -> Option<(f32, f32)> {
    let m = &cam.matrix;
    let d = [world[0] - m[3][0], world[1] - m[3][1], world[2] - m[3][2]];
    let dot = |r: &[f32; 4]| d[0] * r[0] + d[1] * r[1] + d[2] * r[2];
    let x = dot(&m[0]);
    let y = dot(&m[1]);
    // The camera looks along minus its "back" row.
    let depth = -dot(&m[2]);
    if depth <= 0.05 || !depth.is_finite() {
        return None;
    }
    let f = 1.0 / (cam.fov_degrees.to_radians() * 0.5).tan();
    let aspect = if cam.aspect > 0.1 && cam.aspect.is_finite() { cam.aspect } else { 16.0 / 9.0 };
    let nx = x * f / aspect / depth;
    let ny = y * f / depth;
    if !nx.is_finite() || !ny.is_finite() {
        return None;
    }
    Some((nx * 0.5 + 0.5, 0.5 - ny * 0.5))
}

/// The connection badge's text and colour: `players` are all those on the server, me included,
/// `max` how many it takes, once it said so.
pub fn badge(state: &ConnState, rtt_ms: Option<u64>, players: usize, max: Option<u16>, socket_error: Option<&str>) -> (String, Rgba) {
    match state {
        ConnState::Welcomed { .. } => {
            let ping = rtt_ms.map_or("- ms".to_string(), |r| format!("{r} ms"));
            let count = match max {
                Some(max) => format!("{players} / {max} joueurs"),
                None if players == 1 => "1 joueur".to_string(),
                None => format!("{players} joueurs"),
            };
            (format!("7th · {ping} · {count} en ligne"), vd::STATUS_SUCCESS)
        }
        ConnState::Connecting => match socket_error {
            Some(_) => ("7th · serveur introuvable".to_string(), vd::STATUS_DANGER),
            None => ("7th · connexion…".to_string(), vd::STATUS_WARNING),
        },
        ConnState::Refused(why) => (format!("7th · {}", refusal(why)), vd::STATUS_DANGER),
        ConnState::Lost => ("7th · connexion perdue, nouvel essai".to_string(), vd::STATUS_WARNING),
    }
}

/// What the character menu says while the server is not there.
pub(crate) fn trouble(state: &ConnState, socket_error: Option<&str>) -> Option<String> {
    match state {
        ConnState::Welcomed { .. } => None,
        ConnState::Connecting if socket_error.is_some() => Some("Serveur introuvable, nouvel essai…".into()),
        ConnState::Connecting => Some("Connexion au serveur…".into()),
        ConnState::Lost => Some("Connexion perdue, nouvel essai…".into()),
        ConnState::Refused(why) => {
            let why = refusal(why);
            let mut c = why.chars();
            Some(c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()))
        }
    }
}

/// The server's reason, for the player.
fn refusal(why: &str) -> String {
    match why {
        "bad token" => "session expirée : relance depuis le launcher".into(),
        "no character" => "aucun personnage sélectionné".into(),
        "server full" => "serveur plein".into(),
        "banned" => "tu es banni de ce serveur".into(),
        "kicked" => "expulsé par un administrateur".into(),
        "cheat: moves" => "exclu : déplacements impossibles".into(),
        "cheat: clock" => "exclu : vitesse du jeu modifiée".into(),
        "cheat: check silent" => "exclu : la vérification anti-triche ne répond plus".into(),
        _ if why.starts_with("banned ") => format!("banni jusqu'au {} UTC", &why[7..]),
        _ if why.starts_with("kicked: ") => format!("expulsé : {}", &why[8..]),
        _ if why.starts_with("mod: ") => format!("mod interdit en ligne : {}", &why[5..]),
        _ if why.starts_with("protocol ") => "version du jeu trop ancienne : mets 7th à jour".into(),
        _ if why.starts_with("logged in elsewhere") => "connecté ailleurs avec ce compte".into(),
        other => format!("refusé : {other}"),
    }
}

/// The lines of the chat panel, oldest first: `(name, text, age in ms)`.
pub fn chat_lines(chat: &VecDeque<ChatLine>, now: u64) -> Vec<(String, String)> {
    chat.iter()
        .rev()
        .filter(|l| now.saturating_sub(l.at) < CHAT_SHOWN_MS)
        .take(CHAT_LINES)
        .map(|l| (l.from.clone(), l.text.clone()))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

/// A snapshot of everything the overlay draws, for the log and the tests.
pub fn overlay_lines() -> Vec<(String, Rgba)> {
    let Some(shared) = crate::shared() else { return Vec::new() };
    let now = crate::now_ms();
    let sh = shared.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    for (from, text) in chat_lines(&sh.chat, now) {
        out.push((format!("{from}: {text}"), vd::TEXT_PRIMARY));
    }
    let (text, color) = badge(&sh.state, sh.rtt_ms, sh.players_online(), sh.count.map(|c| c.1), sh.socket_error.as_deref());
    out.push((text, color));
    out
}

/// `12345` as `12 345`.
pub(crate) fn spaced(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

const ROW_H: f32 = 23.0;

/// The badge, under the game's map: a point of its colour and the words.
fn corner(p: &mut Painter, text: &str, color: Rgba) {
    let y = p.full_h() - 9.0;
    let dot = |p: &mut Painter, r: f32, color: Rgba| p.rect(Rect::new(look::LEFT + 5.0 - r, y - 4.6 - r, 2.0 * r, 2.0 * r), color, r);
    dot(p, 5.5, look::INK);
    dot(p, 4.0, color);
    look::outlined(p, text, look::LEFT + 17.0, y, look::HINT, look::PAPER);
}

/// Whether the chat and the badge show. Both are where the settings panel (`behind`) has its own
/// keys written, and this is drawn over it.
fn beside_the_map(behind: bool, bare: bool, typing: bool) -> [bool; 2] {
    [!behind && (!bare || typing), !behind && !bare]
}

/// The chat over the game's map, or beside the panel (`x`); `input`: the line being typed.
fn talk(p: &mut Painter, x: f32, rows: &[(String, String)], input: Option<&str>) {
    let mut y = look::above_map(p) - 14.0;
    if let Some(input) = input {
        let line = format!("{input}_");
        let tw = p.measure(&line, look::TEXT, false).max(300.0);
        look::plate(p, Rect::new(x, y - 23.0, (tw + 60.0) * 1.12, 34.0), look::BLUE);
        p.text(&line, x + 18.0, y, look::TEXT, look::PAPER, false);
        y -= ROW_H + 16.0;
    }
    for (from, text) in rows.iter().rev() {
        let w = look::outlined(p, from, x, y, look::SMALL, look::BLUE);
        look::outlined(p, text, x + w + 8.0, y, SAID, look::PAPER);
        y -= ROW_H;
    }
}

const SAID: TypeToken = TypeToken { size: 15.0, line: 20.0, semibold: false };

/// Paints the character menu, or the badge, the chat and the name tags. Called inside an open slot
/// of the packet, with the screen origin. `behind`: the settings panel is open over the menu.
pub fn paint(p: &mut Painter, behind: bool) {
    let Some(shared) = crate::shared() else { return };
    if crate::menu::is_open() {
        if !behind {
            p.set_screen_origin();
            p.set_opacity(1.0);
            crate::menu::with(|m| crate::menu_paint::paint(p, m));
        }
        return;
    }
    if crate::homes::is_shooting() {
        crate::homes::paint_cars(p);
        crate::homes::paint_census(p);
        return crate::homes::paint_goods(p);
    }
    let now = crate::now_ms();
    let ((text, color), chat_rows, tags, who, news, notices, heist, race, haul, raid) = {
        let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
        crate::shops::told(&mut sh.chat);
        let server_now = sh.server_now(now);
        let mates: Vec<u16> = sh.party.iter().filter_map(|p| p.group.as_ref()).flat_map(|g| &g.members).map(|m| m.net).collect();
        let heist = crate::heist::on(&sh).cloned();
        let race = crate::race::on(&sh).map(|t| (t.clone(), server_now));
        let tags: Vec<(String, [f32; 3], bool)> = sh
            .remotes
            .values()
            .filter(|r| r.kind == seventh_proto::ENTITY_PLAYER)
            .filter_map(|r| {
                let t = server_now?;
                let pose = r.timeline.at(t.wrapping_sub(crate::tick::PEOPLE_DELAY_MS))?;
                Some((r.name.clone(), pose.pos, r.net))
            })
            // The other side of a heist is not told where one is.
            .filter_map(|(name, at, net)| match &heist {
                Some((p, _)) => p.mates.iter().any(|m| m.net == net).then_some((name, at, true)),
                None => Some((name, at, mates.contains(&net))),
            })
            .collect();
        let badge = badge(&sh.state, sh.rtt_ms, sh.players_online(), sh.count.map(|c| c.1), sh.socket_error.as_deref());
        let notices: Vec<(String, u64)> = sh.notices.iter().cloned().collect();
        let news: Vec<News> = sh.news.iter().copied().collect();
        (badge, chat_lines(&sh.chat, now), tags, sh.playing.as_ref().map(|c| (c.id, c.xp)), news, notices, heist, race, sh.haul.now.clone(), crate::raid::on(&sh).cloned())
    };
    let my_pos = crate::my_position();
    p.set_screen_origin();
    p.set_opacity(1.0);
    let (w, h) = (p.full_w(), p.full_h());

    // Name tags.
    let cam = CAMERA.get().and_then(|f| f());
    let bare = crate::film::hides();
    if !behind && !map_shows() && !bare {
        crate::homes::paint(p, cam.as_ref());
    }
    if let Some(cam) = cam.as_ref().filter(|_| !bare) {
        if !behind && !map_shows() {
            crate::rings::paint(p, cam, w, h);
        }
        // With the game's own key for one's health, and gone with it.
        let seen = crate::rank::meter().hud(now);
        for (name, pos, mate) in tags.iter().filter(|_| seen > 0.0) {
            let dist = my_pos.map(|m| ((pos[0] - m[0]).powi(2) + (pos[1] - m[1]).powi(2) + (pos[2] - m[2]).powi(2)).sqrt());
            if dist.is_some_and(|d| d > TAG_RANGE_M) {
                continue;
            }
            let head = [pos[0], pos[1], pos[2] + 1.1];
            let Some((nx, ny)) = world_to_screen(cam, head) else { continue };
            if !(-0.1..=1.1).contains(&nx) || !(-0.1..=1.1).contains(&ny) {
                continue;
            }
            p.set_opacity(seen);
            tag(p, nx * w, ny * h, name, *mate);
        }
        p.set_opacity(1.0);
    }

    // The level, the chat and its input line, the badge.
    let (chat_open, input) = {
        let c = chat();
        (c.open, c.input.clone())
    };
    if bare {
    } else if let Some(told) = &heist {
        if !behind && !map_shows() {
            let dead = crate::heist::hand().dead;
            crate::heist_paint::paint(p, cam.as_ref(), my_pos, dead, told, now);
        }
        p.set_opacity(1.0);
    } else if let Some((told, server_now)) = &race {
        if !behind && !map_shows() {
            crate::race_paint::paint(p, cam.as_ref(), told, *server_now, now);
        }
        p.set_opacity(1.0);
    } else if let Some(told) = &raid {
        if !behind && !map_shows() {
            crate::raid_paint::paint(p, cam.as_ref(), my_pos, false, told, now);
        }
        p.set_opacity(1.0);
    } else if let Some(v) = crate::rank::meter().step(now, who)
        && !behind
    {
        crate::rank::paint(p, &v, &news, now);
    }
    if !bare && !behind && !map_shows() && heist.is_none() && race.is_none() {
        if let Some(n) = &haul {
            crate::haul_paint::paint(p, my_pos, n, now);
        }
        crate::haul_paint::heap(p, now);
    }
    let panel = !behind && (hub_open() || crate::admin::is_open());
    let x = if panel { look::BESIDE } else { look::LEFT };
    let [said, told] = beside_the_map(behind, bare, chat_open);
    if said {
        talk(p, x, &chat_rows, chat_open.then_some(input.as_str()));
    }
    if told {
        corner(p, &text, color);
    }

    if behind {
        return;
    }
    if !bare && !map_shows() && heist.is_none() && race.is_none() {
        crate::raid_paint::offer(p, now);
    }
    if let Some(d) = crate::shops::desk().as_mut().filter(|d| !map_shows() && (!bare || d.open)) {
        crate::shops_paint::paint(p, d, now);
    }
    if !bare && !map_shows() && !crate::shops::is_open() {
        crate::rob_paint::paint(p, now);
    }
    if let Some(a) = crate::admin::panel().as_mut() {
        if !map_shows() && !bare {
            crate::admin_paint::flight(p, &crate::powers::shown(), a.key);
        }
        if a.open {
            crate::admin_paint::paint(p, a, now);
        }
    }
    let mut hub = crate::hub::hub();
    let Some(h) = hub.as_mut() else { return };
    if !bare {
        crate::hub_paint::notices(p, &notices, panel, h.key, now);
    }
    if h.open {
        crate::hub_paint::paint(p, h, now);
    }
}

/// A player's name over their head, and nothing else; blue for one of the group.
fn tag(p: &mut Painter, x: f32, y: f32, name: &str, mate: bool) {
    let w = p.measure(name, TAG, false);
    look::outlined(p, name, x - w * 0.5, y, TAG, if mate { look::BLUE } else { look::PAPER });
}

const TAG: TypeToken = TypeToken { size: 17.0, line: 24.0, semibold: true };

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `LARP_MENU_SHOTS=<dir>`: what `draw` puts on the screen, as a picture.
    pub(crate) fn shot(name: &str, (w, h): (u32, u32), draw: impl FnOnce(&mut Painter)) {
        let Some(dir) = std::env::var_os("LARP_MENU_SHOTS").map(std::path::PathBuf::from) else { return };
        let mut scene = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            // A pale sky over a darker ground.
            let sky = [150, 185, 215].map(|c: u32| if y < h / 2 { c + 40 * y / h } else { c / 2 });
            for _ in 0..w {
                scene.extend([sky[0] as u8, sky[1] as u8, sky[2] as u8, 255]);
            }
        }
        over(&larp_ui::raster::Image { width: w, height: h, rgba: scene }, &dir.join(name), draw);
    }

    /// The same over every picture (PNG) of `LARP_MENU_SCENES`, in 1080 and 2160 lines, with the
    /// place of the game's map marked; over a plain one without it.
    pub(crate) fn shots(name: &str, draw: impl Fn(&mut Painter)) {
        let Some(scenes) = std::env::var_os("LARP_MENU_SCENES") else { return shot(&format!("{name}.png"), (1920, 1080), draw) };
        let Some(dir) = std::env::var_os("LARP_MENU_SHOTS").map(std::path::PathBuf::from) else { return };
        for scene in std::fs::read_dir(scenes).unwrap().map(|f| f.unwrap().path()) {
            let from = larp_ui::soft::decode_png(&std::fs::read(&scene).unwrap()).unwrap();
            for (w, h) in [(1920u32, 1080u32), (3840, 2160)] {
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
                    let i = ((y * from.height / h * from.width + x * from.width / w) * 4) as usize;
                    rgba.extend_from_slice(&from.rgba[i..i + 4]);
                }
                let file = format!("{name}-{}-{h}.png", scene.file_stem().unwrap().to_string_lossy());
                over(&larp_ui::raster::Image { width: w, height: h, rgba }, &dir.join(file), |p| {
                    p.rect(Rect::new(31.5, 883.5, 302.4, 168.0), Rgba::hex(0x808890).with_alpha(150), 14.0);
                    draw(p);
                });
            }
        }
    }

    fn over(scene: &larp_ui::raster::Image, file: &std::path::Path, draw: impl FnOnce(&mut Painter)) {
        use larp_ui::primitives::{FramePacket, OutputSpec};
        let mut text = larp_ui::text::TextSystem::new();
        let mut packet = FramePacket::with_capacity();
        packet.reset(OutputSpec::new(scene.width, scene.height, 1), 1);
        let mut p = Painter::new(&mut packet, &mut text);
        p.begin_slot(larp_ui::primitives::SLOT_MIDDLE);
        p.set_screen_origin();
        draw(&mut p);
        assert!(p.error().is_none(), "{file:?}: {:?}", p.error());
        packet.finish();
        let img = larp_ui::raster::render(&packet, scene, text.atlas().pixels(), larp_ui::text::ATLAS_SIZE, larp_ui::shade::UiParams::default());
        larp_ui::soft::write_png(&img, file).unwrap();
    }

    #[test]
    fn chat_keys_open_type_send_cancel() {
        let mut c = Chat::default();
        assert_eq!(c.keys(&[0x57], 0), (Act::None, false), "W is the game's");
        assert_eq!(c.keys(&[VK_T], 10), (Act::Open, true));
        assert_eq!(c.keys(&[VK_T], 20), (Act::None, true), "held, not a new edge");
        assert!(c.char('t' as u32, 30), "the echo of the opening key is taken");
        assert_eq!(c.input, "");
        assert!(c.char('h' as u32, 40) && c.char('i' as u32, 50) && c.char('!' as u32, 60));
        assert!(c.char(0x08, 61), "control characters are taken, not typed");
        assert_eq!(c.input, "hi!");
        assert_eq!(c.keys(&[VK_BACK], 70), (Act::None, true));
        assert_eq!(c.input, "hi");
        assert_eq!(c.keys(&[], 80), (Act::None, true));
        assert!(c.char('t' as u32, 1000), "a t later is typed");
        assert_eq!(c.input, "hit");
        assert_eq!(c.keys(&[VK_RETURN], 90), (Act::Send("hit".into()), false));
        assert!(!c.char('x' as u32, 100), "closed: not taken");
        assert_eq!(c.keys(&[], 95), (Act::None, false));
        assert_eq!(c.keys(&[VK_T], 100), (Act::Open, true));
        assert_eq!(c.keys(&[VK_ESCAPE], 110), (Act::Cancel, false));
        assert_eq!(c.keys(&[], 115), (Act::None, false));
        assert_eq!(c.keys(&[VK_T], 120), (Act::Open, true));
        assert_eq!(c.keys(&[], 125), (Act::None, true));
        assert_eq!(c.keys(&[VK_RETURN], 130), (Act::Cancel, false), "nothing typed: nothing sent");
    }

    #[test]
    fn a_key_that_closed_something_is_not_the_games_until_let_go() {
        let mut l = Vec::new();
        assert!(!latched(&mut l, &[VK_ESCAPE], false), "pressed for the game");
        assert!(latched(&mut l, &[VK_ESCAPE, 0x57], true));
        assert!(latched(&mut l, &[VK_ESCAPE, 0x57], false), "still held");
        assert!(!latched(&mut l, &[0x57], false));
        assert!(!latched(&mut l, &[VK_ESCAPE], false), "pressed again");
    }

    #[test]
    fn the_panel_that_opens_closes_the_other() {
        let set = |ours: bool, theirs: bool| {
            crate::hub::hub().get_or_insert_default().open = ours;
            crate::admin::panel().get_or_insert_default().open = theirs;
        };
        for (was, stays) in [((true, false), (false, true)), ((false, true), (true, false))] {
            set(true, true);
            one_at_a_time(was);
            assert_eq!((hub_open(), crate::admin::is_open()), stays);
        }
        set(false, false);
    }

    #[test]
    fn amounts_are_written_in_threes() {
        assert_eq!([0, 999, 1_000, 10_000_000].map(spaced), ["0", "999", "1 000", "10 000 000"]);
    }

    #[test]
    fn name_tags_the_chat_and_the_corner_as_pictures() {
        shots("7-tags", |p| {
            for (i, name) in ["Ana", "Zoë", "Marcus", "Invité"].into_iter().enumerate() {
                tag(p, 700.0 + 170.0 * i as f32, 300.0 + 90.0 * i as f32, name, i == 1);
            }
            let said = [("Zoë", "on se retrouve à la plage ?"), ("7th", "Lou est entré dans le monde"), ("Marcus", "j'arrive dans deux minutes")];
            talk(p, look::LEFT, &said.map(|(a, b)| (a.into(), b.into())), Some("j'y suis"));
            corner(p, "7th · 24 ms · 3 / 32 joueurs en ligne", vd::STATUS_SUCCESS);
        });
        shots("8-bell", |p| {
            crate::homes::rings(p, "Enzo Moretti");
            crate::shops_paint::prompt(p, b'E', "Sortir");
        });
        shots("8-pad", |p| crate::shops_paint::prompt(p, USE, "Sortir"));
    }

    #[test]
    fn the_map_key_opens_then_closes_the_map_and_is_the_games_before() {
        let mut m = MapKey::default();
        assert_eq!(m.poll(true, false, false, 0), (false, false, false), "the story still runs: the game's key");
        assert_eq!(m.poll(false, true, false, 10), (false, false, false));
        assert_eq!(m.poll(true, true, false, 20), (true, true, false), "opens");
        assert_eq!(m.poll(true, true, false, 30), (false, true, false), "held: once");
        assert_eq!(m.poll(true, true, true, 40), (false, true, false), "still held as the map comes up: not closed");
        assert_eq!(m.poll(false, true, true, 50), (false, false, false));
        assert_eq!(m.poll(true, true, true, 60), (false, true, true), "closes with back");
        assert_eq!(m.poll(false, true, true, 209), (false, false, true));
        assert_eq!(m.poll(false, true, false, 210), (false, false, false));
    }

    #[test]
    fn world_to_screen_with_a_camera_looking_north() {
        // Camera at the origin, right = +x, up = +z, back = -y (looking along +y).
        let cam = CameraPose {
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
            fov_degrees: 90.0,
            aspect: 2.0,
        };
        let (x, y) = world_to_screen(&cam, [0.0, 10.0, 0.0]).unwrap();
        assert!((x - 0.5).abs() < 1e-5 && (y - 0.5).abs() < 1e-5, "straight ahead is the centre");
        // 10 m ahead and 10 m up fills the vertical half-angle (45 deg): the top edge.
        let (_, y) = world_to_screen(&cam, [0.0, 10.0, 10.0]).unwrap();
        assert!(y.abs() < 1e-5, "{y}");
        // 10 m to the right: half the horizontal half-width (aspect 2): x = 0.75.
        let (x, _) = world_to_screen(&cam, [10.0, 10.0, 0.0]).unwrap();
        assert!((x - 0.75).abs() < 1e-5, "{x}");
        assert!(world_to_screen(&cam, [0.0, -10.0, 0.0]).is_none(), "behind the camera");
    }

    #[test]
    fn nothing_is_written_over_the_settings_panel() {
        for (bare, typing) in [(false, false), (false, true), (true, false), (true, true)] {
            assert_eq!(beside_the_map(true, bare, typing), [false, false], "{bare} {typing}");
        }
        assert_eq!(beside_the_map(false, false, false), [true, true]);
        assert_eq!(beside_the_map(false, true, true), [true, false], "typing with the interface hidden");
        assert_eq!(beside_the_map(false, true, false), [false, false]);
    }

    #[test]
    fn badge_and_chat_lines() {
        let (t, c) = badge(&ConnState::Welcomed { id: 1 }, Some(42), 1, Some(32), None);
        assert_eq!(t, "7th · 42 ms · 1 / 32 joueurs en ligne");
        assert_eq!(c, vd::STATUS_SUCCESS);
        let (t, _) = badge(&ConnState::Welcomed { id: 1 }, None, 3, None, None);
        assert_eq!(t, "7th · - ms · 3 joueurs en ligne");
        let refused = badge(&ConnState::Refused("bad token".into()), None, 1, None, None).0;
        assert_eq!(refused, "7th · session expirée : relance depuis le launcher");
        assert_eq!(refusal("mod: vise-menu.asi"), "mod interdit en ligne : vise-menu.asi");
        assert_eq!(refusal("banned 2026-12-28 14:05"), "banni jusqu'au 2026-12-28 14:05 UTC");
        assert_eq!(refusal("kicked: insultes"), "expulsé : insultes");
        assert_eq!(badge(&ConnState::Connecting, None, 1, None, Some("no address")).1, vd::STATUS_DANGER);
        let mut chat = VecDeque::new();
        for i in 0..12u64 {
            chat.push_back(ChatLine { from: format!("p{i}"), text: "x".into(), at: 1000 + i });
        }
        let lines = chat_lines(&chat, 1100);
        assert_eq!(lines.len(), CHAT_LINES);
        assert_eq!(lines[0].0, "p4");
        assert_eq!(lines[7].0, "p11");
        assert!(chat_lines(&chat, 1000 + CHAT_SHOWN_MS + 20).is_empty(), "old lines fade");
    }
}
