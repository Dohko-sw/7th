//! What the game made for one player alone, off while the world is shared:
//!
//! - **slow motion**: seven speeds of time exist side by side (the camera's, the scripts', the quick
//!   menus', the focus's, three more) and the slowest wins. The game has a switch for the fastest to
//!   win instead ([`FASTEST_WINS`]), which its clock reads each frame: online it is on, so one slowed
//!   source slows nothing;
//! - **focus**: the game's own switch of an ability ([`SET_ENABLED`]): off, it cannot start, by any
//!   way. The bar it had is told not to show ([`hides_bar`]);
//! - **the choice of a protagonist**: the commands that start a switch are refused ([`refuses`], from
//!   the engine's detours), its buttons are kept from the game, a switch seen all the same is stopped;
//! - **who the player is**: the game knows its own two people by a name on their bodies, which the
//!   character's has not, and its shops' scripts (among a hundred others) do nothing for a player
//!   without one. Asked for it, the game now says the man or the woman of its own two
//!   ([`taken_for`]); the choice between them stays refused;
//! - **the criminal profile** ("temperament" in the game's files) and the couple's relationship: the
//!   commands that feed them are refused, their notices are off, and the map's page about the two
//!   characters is not shown ([`hides_tab`]).
//!
//! All of it is given back when the world goes. Build 1.0.2.1 only: each place is compared byte for
//! byte before it is used, and a mismatch or a fault turns that one part off.
//!
//! The seven speeds, the page and the bar are FasterMP's finds (GPL-3.0: `slow_time.rs`,
//! `money_hud.rs`, the bar's there after KeepMyHUD, MIT), the settings of the notices VI:MP's
//! (GPL-3.0: `client/gamehud.h`), the temperament's commands ViceLink's (GPL-3.0). See CREDITS.md.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use larp_weather::game::read;

use crate::engine::{Command, Site, guarded, same};
use crate::natives::{Entity, id};

unsafe extern "C" {
    fn larp_online_solo_write(at: *mut c_void, from: *const c_void, n: i32) -> i32;
}

/// Writes game memory; `false` if that faulted.
fn write<T: Copy>(at: usize, v: T) -> bool {
    // SAFETY: guarded; the callers just read a value of this size there.
    unsafe { larp_online_solo_write(at as *mut c_void, (&raw const v).cast(), size_of::<T>() as i32) == 0 }
}

// ---- slow motion ---------------------------------------------------------------------------------

/// 0: the slowest of the seven wins; else the fastest.
const FASTEST_WINS: usize = 0xAB7_78B0;
/// The seven, one after the other.
const SPEEDS: usize = 0x6DD_88F0;
/// What came out of them.
const SPEED: usize = 0x6DF_5B80;
const SOURCES: [&str; 7] =
    ["the camera (a death)", "a script", "a quick menu", "the focus", "the fifth source", "the sixth source", "the seventh source"];
const TIME_SITES: [Site; 2] = [
    Site { name: "the switch of the seven speeds", rva: 0x222_6A90, bytes: &[0x89, 0x0D, 0x1A, 0x0E, 0x95, 0x08, 0xC3, 0xCC] },
    Site { name: "the clock's look at it", rva: 0x222_6615, bytes: &[0x8B, 0x05, 0x95, 0x12, 0x95, 0x08] },
];
const SLOWED: f32 = 0.99;

#[derive(Debug)]
struct Pace {
    flag: usize,
    speeds: usize,
    speed: usize,
    on: bool,
    /// What the switch was before.
    before: Option<u32>,
    said: [bool; 7],
    said_slow: bool,
}

impl Pace {
    fn step(&mut self) {
        if !self.on {
            return;
        }
        let Some(now) = read::<u32>(self.flag) else { return self.fault() };
        if now == 0 {
            if !write(self.flag, 1u32) {
                return self.fault();
            }
            if self.before.is_none() {
                self.before = Some(now);
                tracing::info!("online: no slow motion any more: the fastest of the game's seven speeds wins");
            }
        }
        let Some(speeds) = read::<[f32; 7]>(self.speeds) else { return };
        for (i, v) in speeds.into_iter().enumerate() {
            if v < SLOWED && !self.said[i] {
                self.said[i] = true;
                tracing::info!("online: {} asked for slow motion ({v:.2}): the world keeps its pace", SOURCES[i]);
            }
        }
        if let Some(v) = read::<f32>(self.speed).filter(|v| *v < SLOWED && now != 0 && !self.said_slow) {
            self.said_slow = true;
            tracing::warn!("online: the world runs slowed all the same ({v:.2}; the seven: {speeds:.2?})");
        }
    }

    fn fault(&mut self) {
        self.on = false;
        tracing::warn!("online: the game's speeds cannot be reached: slow motion stays");
    }

    fn give_back(&mut self) {
        if let Some(v) = self.before.take() {
            let _ = write(self.flag, v);
        }
    }
}

// ---- focus ---------------------------------------------------------------------------------------

/// `(address of a handle)` -> the ped's object
const PED_OBJECT: usize = 0x526_E340;
/// `(ped's object)` -> what the game knows of it as a player
const PLAYER_OF: usize = 0x504_FD40;
/// `(ability, on, 0)`: what the game itself switches an ability with. Off ends a running one.
const SET_ENABLED: usize = 0x282_FBD0;
const FOCUS_SITES: [Site; 3] = [
    Site { name: "PED_OBJECT", rva: PED_OBJECT, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F, 0x1C, 0xFB, 0x48, 0x85, 0xC0] },
    Site { name: "PLAYER_OF", rva: PLAYER_OF, bytes: &[0x48, 0x85, 0xC9, 0x74, 0x0B, 0x8B, 0x89, 0x9C, 0, 0, 0, 0xE9, 0x10, 0, 0, 0, 0x31, 0xC0, 0xC3] },
    Site {
        name: "SET_ENABLED",
        rva: SET_ENABLED,
        bytes: &[
            0x8A, 0x81, 0xA9, 0, 0, 0, 0x41, 0x89, 0xC0, 0x41, 0x80, 0xE0, 0x01, 0x41, 0x38, 0xD0, 0x74, 0x1A, 0x41, 0x89, 0xC0, 0x41,
            0x80, 0xE0, 0xFE, 0x41, 0x08, 0xD0, 0xA8, 0x02, 0x0F, 0x94, 0xC0,
        ],
    },
];
/// The player's two abilities, and in one: bit 0 on, bit 1 running.
const ABILITIES: usize = 0x70;
const ABILITY_STATE: usize = 0xA9;
/// `(ped, slot, 1)`: ends a running one, as the game's scripts do.
const END_ABILITY: u64 = 0x10FE_878A_519C_8447;
const SAID_MOST: u32 = 3;

#[derive(Debug)]
struct Focus {
    on: bool,
    /// Whose abilities were switched off, and which of the two.
    ped: Option<Entity>,
    off: [bool; 2],
    said: u32,
}

/// Switches one ability; `None` if that faulted.
type Switch<'a> = &'a mut dyn FnMut(usize, bool) -> Option<()>;

impl Focus {
    /// `abilities`: the player's two, 0 where there is none.
    fn step(&mut self, ped: Entity, abilities: [usize; 2], switch: Switch) {
        if self.ped != Some(ped) {
            (self.ped, self.off) = (Some(ped), [false; 2]);
        }
        for (slot, at) in abilities.into_iter().enumerate().filter(|a| a.1 != 0) {
            if read::<u8>(at + ABILITY_STATE).is_none_or(|s| s & 1 == 0) {
                continue;
            }
            if switch(at, false).is_none() {
                self.on = false;
                tracing::warn!("online: the game's focus could not be switched off: only its button is kept");
                return;
            }
            self.off[slot] = true;
            self.said += 1;
            if self.said <= SAID_MOST {
                tracing::info!("online: the game's focus is off (ability {slot})");
            }
        }
    }

    fn give_back(&mut self, abilities: [usize; 2], switch: Switch) {
        for (slot, at) in abilities.into_iter().enumerate() {
            if self.off[slot] && at != 0 {
                let _ = switch(at, true);
            }
        }
        (self.ped, self.off) = (None, [false; 2]);
    }
}

fn abilities_of(base: usize, ped: Entity) -> Option<[usize; 2]> {
    let object = guarded(base, PED_OBJECT, &[ped.as_ptr() as u64])?;
    let player = guarded(base, PLAYER_OF, &[object])? as usize;
    Some(if player == 0 { [0; 2] } else { read::<[usize; 2]>(player + ABILITIES)? })
}

/// The bar's own rule in the HUD: the 60th thing it shows, its last of three rules.
const HUD: usize = 0x78A_EED0;
const BAR: u32 = 60;
const ANY_OF: usize = 0x61B_0E60;
static BAR_RULE: AtomicUsize = AtomicUsize::new(0);

fn bar_rule(base: usize) -> Option<usize> {
    let far = |at: usize| read::<usize>(at).filter(|&p| p >= 0x1_0000);
    let node = far(far(base + HUD)? + 0x20 + BAR as usize * 8)?;
    if read::<[u32; 2]>(node + 8)? != [8, BAR] || read::<u16>(node + 0x18)? != 3 {
        return None;
    }
    let rule = far(far(node + 0x10)? + 2 * 8)?;
    let any = far(rule + 8)?;
    (read::<u32>(rule)? == 4 && far(any)? == base + ANY_OF && read::<u16>(any + 0x10)? == 9).then_some(any)
}

/// Whether the HUD's rule at `rule` is what shows the focus bar: the engine's detour answers no.
#[inline]
pub fn hides_bar(rule: usize) -> bool {
    rule != 0 && rule == BAR_RULE.load(Ordering::Relaxed)
}

// ---- the choice of a protagonist, the profile ----------------------------------------------------

/// Actions of the game's input table: switch character, its wheel, and what shows it (the partner
/// menu: right on the pad); the focus's three.
const KEPT: [u32; 6] = [0x970E_ED9E, 0x972F_8D1E, 0xF72F_6DE8, 0xCEE1_2B50, 0x52E6_0A8B, 0x1ECA_87D4];
const IS_PLAYER_SWITCH_IN_PROGRESS: u64 = 0xAD68_86E2_12DF_34E0;
const STOP_PLAYER_SWITCH: u64 = 0xF965_36DD_12A0_B022;

/// What the story's scripts are refused online.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Story {
    Switch,
    Profile,
    Relationship,
}

const WHAT: [&str; 3] =
    ["a switch of protagonist", "an event of the criminal profile", "an event of the couple's relationship"];
static REFUSED: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

/// Whether a command that asks for `what` does nothing now.
pub fn refuses(what: Story) -> bool {
    if !crate::gate::is_closed() {
        return false;
    }
    if REFUSED[what as usize].fetch_add(1, Ordering::Relaxed) < SAID_MOST {
        tracing::info!("online: {} refused", WHAT[what as usize]);
    }
    true
}

/// Whom the game's scripts take the player for while the character's body has no name of its own;
/// 0: nobody, as the game says.
static TAKEN_FOR: AtomicU32 = AtomicU32::new(0);
static NAMED: AtomicU32 = AtomicU32::new(0);
/// `LARP_ONLINE_PERSON=0`: the game's answer stays.
static AS_THE_GAME_SAYS: AtomicBool = AtomicBool::new(false);

pub(crate) fn person_off(off: bool) {
    AS_THE_GAME_SAYS.store(off, Ordering::Relaxed);
}

pub(crate) fn take_for(who: u32) {
    TAKEN_FOR.store(who, Ordering::Relaxed);
}

/// What the game's scripts get when they ask who the player is and the game says `is`.
pub fn taken_for(is: u32) -> u32 {
    if is != 0 || !crate::gate::is_closed() || AS_THE_GAME_SAYS.load(Ordering::Relaxed) {
        return is;
    }
    let who = TAKEN_FOR.load(Ordering::Relaxed);
    if who != 0 && NAMED.swap(who, Ordering::Relaxed) != who {
        tracing::info!("online: the game's scripts take the player for {who:08x}");
    }
    who
}

/// The player's settings: whose they are, and how to know they are where build 1.0.2.1 has them.
const SETTINGS_OF: usize = 0xAAD_3CE0;
const SETTINGS_GETTER: usize = 0x507_3A10;
const SETTINGS: usize = 0x848;
/// The HUD's notices of the criminal profile and of the relationship: 0 is off.
const NOTICES: usize = 0x375;
const MOST_NOTICE: u8 = 3;

#[derive(Debug)]
struct Notices {
    on: bool,
    before: Option<[u8; 2]>,
}

impl Notices {
    /// `None`: not there yet. `Some(None)`: not what this build has.
    fn place(base: usize) -> Option<Option<usize>> {
        let holder = read::<usize>(base + SETTINGS_OF).filter(|&p| p != 0)?;
        let settings = read::<usize>(holder + 8).filter(|&p| p != 0)?;
        let getter = read::<usize>(settings).and_then(|table| read::<usize>(table + 9 * 8));
        Some((getter == Some(base + SETTINGS_GETTER)).then_some(settings + SETTINGS + NOTICES))
    }

    fn step(&mut self, base: usize) {
        if !self.on {
            return;
        }
        match Self::place(base) {
            None => {}
            Some(None) => self.fault(),
            Some(Some(at)) => self.hold(at),
        }
    }

    fn hold(&mut self, at: usize) {
        let Some(is) = read::<[u8; 2]>(at).filter(|v| v.iter().all(|&b| b <= MOST_NOTICE)) else { return self.fault() };
        if is != [0; 2] && !write(at, [0u8; 2]) {
            return self.fault();
        }
        if self.before.is_none() {
            self.before = Some(is);
            tracing::info!("online: the notices of the criminal profile and of the relationship are off (they were {is:?})");
        }
    }

    fn fault(&mut self) {
        self.on = false;
        tracing::warn!("online: the game's HUD settings are not where build 1.0.2.1 has them: the profile's notices stay");
    }

    fn give_back(&mut self, at: Option<usize>) {
        if let (Some(v), Some(at)) = (self.before.take(), at) {
            let _ = write(at, v);
        }
    }
}

// ---- the map's page about the two characters -----------------------------------------------------

static BASE: AtomicUsize = AtomicUsize::new(0);
static SAID_TAB: AtomicBool = AtomicBool::new(false);
const TAB: usize = 0x631_4590;
/// In a widget: its app, its name.
const APP: usize = 0x80;
const NAME: usize = 0x134;
const MAP_APP: u32 = 0x8646_B488;
/// `PRE_Tab_Characters` and `PRE_Tab_Map`, the second of the tabs.
const CHARACTERS_TAB: u32 = 0xD2A7_C3CA;
const MAP_TAB: u32 = 0xD156_A1B4;
const MAP_INDEX: i32 = 1;
/// In a tab bar: the tab it opens on, and the one shown (-1: none yet).
const DEFAULT_TAB: usize = 0x338;
const SHOWN_TAB: usize = 0x33C;
/// A tab bar's class, and its list of behaviours.
const TAB_BAR: usize = 0x631_49A0;
const BEHAVIOURS: usize = 0x78;
/// In a widget: enabled, really on screen.
const ENABLED: usize = 0x153;
const ON_SCREEN: usize = 0x155;

// The adding of a tab (title+0x2A2F910) chooses it in one of two ways. The *first* tab on screen of a
// bar that shows none is chosen in silence. The bar's *default* is chosen, then the bar's behaviours
// are sent ENTER: one of them (title+0x2A26C80) asks the bar for the input layer of the tab shown
// (title+0x2A2F4B7) and enters it (title+0x2A26640). A change of tab by hand ends in that same call.
// A map chosen in silence is on screen and takes no input: it must be chosen as the default.
/// The event sent, by its class.
const ENTER: usize = 0x631_7820;
/// `(behaviours, event)`: gives an event to each.
const SEND: usize = 0x530_E210;
const TAB_SITES: [Site; 5] = [
    Site {
        name: "a tab bar's first tab",
        rva: 0x2A2_F968,
        bytes: &[
            0x8B, 0x96, 0x3C, 0x03, 0x00, 0x00, 0x83, 0xFA, 0xFF, 0x74, 0x24, 0x8B, 0x8E, 0x38, 0x03, 0x00, 0x00, 0x85, 0xD2, 0x41,
            0x0F, 0x9F, 0xC0,
        ],
    },
    Site {
        name: "a tab bar's default tab",
        rva: 0x2A2_F9B7,
        bytes: &[
            0x8B, 0x8E, 0x38, 0x03, 0x00, 0x00, 0x39, 0xC1, 0x75, 0x38, 0x48, 0x89, 0xF1, 0x89, 0xC2, 0x89, 0xC5, 0xE8, 0x73, 0xF6,
            0xFF, 0xFF, 0x48, 0x8D, 0x05, 0x4C, 0x7E, 0x8E, 0x03, 0x48, 0x8D, 0x54, 0x24, 0x38, 0x48, 0x89, 0x02, 0x48, 0x8B, 0x4E,
            0x78, 0xE8, 0x2B, 0xE8, 0x8D, 0x02,
        ],
    },
    Site { name: "the input of the tab shown", rva: 0x2A2_F4B7, bytes: &[0x4C, 0x63, 0x87, 0x3C, 0x03, 0x00, 0x00] },
    Site {
        name: "the entering of a tab",
        rva: 0x2A2_6CA8,
        bytes: &[
            0xE8, 0xB3, 0x01, 0x00, 0x00, 0x8B, 0x03, 0x41, 0x3B, 0x06, 0x75, 0x08, 0x48, 0x89, 0xF9, 0xE8, 0x84, 0xF9, 0xFF, 0xFF,
        ],
    },
    Site {
        name: "the sending of an event",
        rva: SEND,
        bytes: &[0x48, 0x85, 0xC9, 0x75, 0x01, 0xC3, 0x49, 0x89, 0xD0, 0x0F, 0xB7, 0x51, 0x08, 0x48, 0x8B, 0x09, 0xE9],
    },
];

/// Whether `widget` is the map's tab named so, in the image at `base`.
///
/// # Safety
/// `widget` is one of the game's, alive.
unsafe fn is_map_tab(base: usize, widget: usize, name: u32) -> bool {
    // SAFETY: every widget has a name; only a tab, by its class, is read further.
    unsafe {
        base != 0
            && ((widget + NAME) as *const u32).read() == name
            && (widget as *const usize).read() == base + TAB
            && ((widget + APP) as *const u32).read() == MAP_APP
    }
}

/// Whether the widget the game is about to show is the page about the two characters.
///
/// # Safety
/// From the engine's detour, with the widget the game gave.
pub unsafe fn hides_tab(widget: usize) -> bool {
    // SAFETY: the caller's promise.
    let hidden = widget != 0
        && crate::gate::is_closed()
        && unsafe { is_map_tab(BASE.load(Ordering::Relaxed), widget, CHARACTERS_TAB) };
    if hidden && !SAID_TAB.swap(true, Ordering::Relaxed) {
        tracing::info!("online: the map's page about the two characters (criminal profile, relationship) is not shown");
    }
    hidden
}

/// `(default, shown)` a tab bar is to have while the game adds `tab` to it: never the hidden page,
/// and the map where the page would have been. `None`: as the game has it.
///
/// The map is always chosen as the story has it when its map opens: the default, in a bar that shows
/// its tab 0 already. A bar that shows none (-1) would choose it in silence, with no input.
fn tab_choice(tab: u32, default: i32, shown: i32, on_screen: bool) -> Option<(i32, i32)> {
    match tab {
        // Neither the default nor "none yet": the game leaves it aside.
        CHARACTERS_TAB => Some((-1, -2)),
        // The page was asked for, also in a bar already on another tab.
        MAP_TAB if default == 0 => Some((MAP_INDEX, shown.max(0))),
        MAP_TAB if default == MAP_INDEX && shown == -1 => Some((MAP_INDEX, 0)),
        // No default: the first tab on screen, which the game looks for again once the bar shows.
        MAP_TAB if default == -1 && (shown == 0 || shown == -1 && on_screen) => Some((MAP_INDEX, 0)),
        _ => None,
    }
}

/// The game adds `item` to the tabs of `bar`, with `add`: the page about the characters is not opened
/// on.
///
/// # Safety
/// From the engine's detour, with what the game gave; `add` is the game's own function.
pub unsafe fn add_tab(bar: usize, item: usize, add: impl FnOnce()) {
    if bar == 0 || item == 0 || !crate::gate::is_closed() {
        return add();
    }
    let base = BASE.load(Ordering::Relaxed);
    // SAFETY: the caller's promise.
    unsafe {
        add_tab_in(base, bar, item, add);
        if is_map_tab(base, item, MAP_TAB) && shows_map(base, bar) {
            opened(bar);
        }
    }
}

/// # Safety
/// As [`add_tab`], in the image at `base`.
unsafe fn add_tab_in(base: usize, bar: usize, item: usize, add: impl FnOnce()) {
    // SAFETY: a tab bar and its item, alive for this call; the two numbers are the bar's own.
    unsafe {
        let (default, shown) = ((bar + DEFAULT_TAB) as *mut i32, (bar + SHOWN_TAB) as *mut i32);
        let had = (default.read(), shown.read());
        let tab = [CHARACTERS_TAB, MAP_TAB].into_iter().find(|&name| is_map_tab(base, item, name));
        let on_screen = ((item + ENABLED) as *const u8).read() == 1 && ((item + ON_SCREEN) as *const u8).read() == 1;
        let Some(now) = tab.and_then(|tab| tab_choice(tab, had.0, had.1, on_screen)) else { return add() };
        default.write(now.0);
        shown.write(now.1);
        add();
        default.write(had.0);
        // Unless the game chose this one.
        if shown.read() == now.1 {
            shown.write(had.1);
        }
    }
}

// The map just opened is followed until it takes the player's input.

/// A map opened: its tab bar, the interface's thread, since when, the times it was entered again, and
/// what the engine saw of its input (`None`: nothing yet).
struct Opening {
    bar: usize,
    thread: usize,
    at: u64,
    again: u32,
    input: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Follow {
    Wait,
    Entered,
    Again,
    Lost,
}

static OPENING: Mutex<Option<Opening>> = Mutex::new(None);
/// Whether [`OPENING`] holds one, for the calls made many times a frame.
static FOLLOWS: AtomicBool = AtomicBool::new(false);
static OPENED: AtomicU32 = AtomicU32::new(0);
/// Openings told in the log.
const TOLD: u32 = 8;
const AGAIN_MS: u64 = 700;
const AGAIN_MAX: u32 = 2;
const LOST_MS: u64 = 5000;

/// What to do of a map opened `age` ms ago. It is entered again only when its input was seen idle: a
/// map still loading may have been entered already.
fn follow(age: u64, again: u32, input: Option<bool>) -> Follow {
    match input {
        Some(true) => Follow::Entered,
        _ if age >= LOST_MS => Follow::Lost,
        Some(false) if again < AGAIN_MAX && age >= AGAIN_MS * u64::from(again + 1) => Follow::Again,
        _ => Follow::Wait,
    }
}

/// This thread, told from the others.
fn thread() -> usize {
    thread_local!(static HERE: u8 = const { 0 });
    HERE.with(|h| std::ptr::from_ref(h) as usize)
}

/// `bar` is a tab bar of the map's, on its map.
fn shows_map(base: usize, bar: usize) -> bool {
    base != 0
        && read::<usize>(bar) == Some(base + TAB_BAR)
        && read::<u32>(bar + APP) == Some(MAP_APP)
        && read::<i32>(bar + SHOWN_TAB) == Some(MAP_INDEX)
}

fn opened(bar: usize) {
    let Ok(mut opening) = OPENING.lock() else { return };
    let n = OPENED.fetch_add(1, Ordering::Relaxed) + 1;
    if n <= TOLD {
        tracing::info!("online: map opening {n}: its map tab is chosen as the game's default, with its input");
    }
    *opening = Some(Opening { bar, thread: thread(), at: crate::now_ms(), again: 0, input: None });
    FOLLOWS.store(true, Ordering::Release);
}

/// Whether a map just opened is not known to take input yet.
pub fn follows_map() -> bool {
    FOLLOWS.load(Ordering::Acquire)
}

/// What the engine sees of the map's input: taken, idle, or nothing known. Any thread, while
/// [`follows_map`].
pub fn map_input(input: Option<bool>) {
    let Ok(mut opening) = OPENING.lock() else { return };
    let Some(o) = opening.as_mut() else { return };
    let (n, age) = (OPENED.load(Ordering::Relaxed), crate::now_ms().saturating_sub(o.at));
    o.input = input;
    let done = match follow(age, o.again, input) {
        // Closed, or on another tab.
        _ if !shows_map(BASE.load(Ordering::Relaxed), o.bar) => true,
        Follow::Entered => {
            if n <= TOLD {
                tracing::info!("online: map opening {n}: the map takes the input after {age} ms, entered again {} time(s)", o.again);
            }
            true
        }
        Follow::Lost => {
            tracing::warn!(
                "online: map opening {n}: the map was not seen to take the input after {age} ms (seen: {input:?}, entered again {} time(s))",
                o.again
            );
            true
        }
        Follow::Wait | Follow::Again => false,
    };
    if done {
        *opening = None;
        FOLLOWS.store(false, Ordering::Release);
    }
}

/// After the game showed a widget: a map left without input is entered by the game's own event, on the
/// interface's thread and from where the game itself adds its tabs.
pub fn enter_map() {
    if !follows_map() {
        return;
    }
    let base = BASE.load(Ordering::Relaxed);
    let bar = {
        let Ok(mut opening) = OPENING.try_lock() else { return };
        let Some(o) = opening.as_mut() else { return };
        let age = crate::now_ms().saturating_sub(o.at);
        if o.thread != thread() || follow(age, o.again, o.input) != Follow::Again || !shows_map(base, o.bar) {
            return;
        }
        (o.again, o.input) = (o.again + 1, None);
        o.bar
    };
    // Not under the lock: the game may show widgets of its own from there.
    let event = [base + ENTER, 0];
    let sent = read::<usize>(bar + BEHAVIOURS).filter(|&b| b != 0).map(|b| guarded(base, SEND, &[b as u64, event.as_ptr() as u64]));
    match sent {
        Some(Some(_)) => tracing::info!("online: the map had no input: the game's own entering was sent again"),
        Some(None) => {
            BASE.store(0, Ordering::Relaxed);
            tracing::warn!("online: the map could not be entered again: its page about the two characters is the game's again");
        }
        None => {}
    }
}

// ---- all of it -----------------------------------------------------------------------------------

#[derive(Debug)]
pub struct Solo {
    base: usize,
    pace: Pace,
    focus: Focus,
    notices: Notices,
    switching: bool,
    switches: u32,
}

impl Solo {
    /// The image at `base`, checked site by site.
    pub fn at(base: usize) -> Solo {
        let good = |sites: &[Site], what: &str| {
            let bad = sites.iter().find(|s| !same(base + s.rva, s.bytes));
            if let Some(s) = bad {
                tracing::warn!("online: {} is not what build 1.0.2.1 has there: {what} stays", s.name);
            }
            bad.is_none()
        };
        if good(&TAB_SITES, "the map's page about the two characters") {
            BASE.store(base, Ordering::Relaxed);
        }
        Solo {
            base,
            pace: Pace {
                flag: base + FASTEST_WINS,
                speeds: base + SPEEDS,
                speed: base + SPEED,
                on: good(&TIME_SITES, "slow motion"),
                before: None,
                said: [false; 7],
                said_slow: false,
            },
            focus: Focus { on: good(&FOCUS_SITES, "the game's focus"), ped: None, off: [false; 2], said: 0 },
            notices: Notices { on: true, before: None },
            switching: false,
            switches: 0,
        }
    }

    /// Once a frame while the world is ours, on a game script thread.
    pub fn step(&mut self, ped: Option<Entity>, command: Command) {
        self.pace.step();
        self.notices.step(self.base);
        for action in KEPT {
            let _ = command(id::DISABLE_CONTROL_ACTION.hash, &[0, action as u64, 0]);
        }
        self.watch_switch(command);
        if self.focus.on {
            let base = self.base;
            if let Some(ped) = ped {
                match abilities_of(base, ped) {
                    Some(a) => {
                        for (slot, at) in a.into_iter().enumerate().filter(|a| a.1 != 0) {
                            if read::<u8>(at + ABILITY_STATE).is_some_and(|s| s & 2 != 0) {
                                tracing::info!("online: the game's focus was running (ability {slot}): ended");
                                let _ = command(END_ABILITY, &[ped[0], ped[1], slot as u64, 1]);
                            }
                        }
                        self.focus.step(ped, a, &mut |at, on| set_enabled(base, at, on));
                    }
                    None => {
                        self.focus.on = false;
                        tracing::warn!("online: the player's abilities cannot be reached: only the focus's button is kept");
                    }
                }
            }
        }
        let rule = if self.focus.on { bar_rule(self.base) } else { None };
        BAR_RULE.store(rule.unwrap_or(0), Ordering::Relaxed);
    }

    fn watch_switch(&mut self, command: Command) {
        let on = command(IS_PLAYER_SWITCH_IN_PROGRESS, &[]).is_some_and(|r| r[0] & 0xFF != 0);
        if on && !self.switching {
            self.switches += 1;
            if self.switches <= SAID_MOST {
                tracing::warn!("online: the game started a switch of protagonist: stopped");
            }
            let _ = command(STOP_PLAYER_SWITCH, &[]);
        }
        self.switching = on;
    }

    /// The world is the game's again.
    pub fn give_back(&mut self) {
        let base = self.base;
        self.pace.give_back();
        if self.notices.before.is_some() {
            self.notices.give_back(Notices::place(base).flatten());
        }
        if self.focus.on
            && self.focus.off != [false; 2]
            && let Some(ped) = self.focus.ped
        {
            let abilities = abilities_of(base, ped).unwrap_or_default();
            self.focus.give_back(abilities, &mut |at, on| set_enabled(base, at, on));
        }
        BAR_RULE.store(0, Ordering::Relaxed);
        self.switching = false;
    }
}

fn set_enabled(base: usize, ability: usize, on: bool) -> Option<()> {
    guarded(base, SET_ENABLED, &[ability as u64, on as u64, 0]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at<T>(v: &T) -> usize {
        std::ptr::from_ref(v) as usize
    }

    #[test]
    fn the_fastest_speed_wins_online_and_the_slowest_again_after() {
        let (flag, speeds, speed) = (Box::new([0u32; 1]), Box::new([1.0f32, 1.0, 0.25, 1.0, 1.0, 1.0, 1.0]), Box::new([1.0f32]));
        let mut p = Pace {
            flag: at(&*flag),
            speeds: at(&*speeds),
            speed: at(&*speed),
            on: true,
            before: None,
            said: [false; 7],
            said_slow: false,
        };
        p.step();
        assert_eq!(read::<u32>(p.flag), Some(1));
        assert_eq!(p.said, [false, false, true, false, false, false, false], "the quick menu asked");
        // The game puts it back: held.
        assert!(write(p.flag, 0u32));
        p.step();
        assert_eq!((read::<u32>(p.flag), p.said_slow), (Some(1), false));
        p.give_back();
        assert_eq!((read::<u32>(p.flag), p.before), (Some(0), None));
        // Held again in the next world.
        p.step();
        assert_eq!(read::<u32>(p.flag), Some(1));
        p.flag = 8;
        p.step();
        assert!(!p.on, "a fault turns it off");
    }

    #[test]
    fn an_ability_is_switched_off_once_and_given_back_to_the_same_body() {
        let first = Box::new([0b11u8; ABILITY_STATE + 1]);
        let second = Box::new([0u8; ABILITY_STATE + 1]);
        let abilities = [at(&*first), at(&*second)];
        let mut told = Vec::new();
        let mut switch = |a: usize, on: bool| {
            told.push((a, on));
            write(a + ABILITY_STATE, on as u8).then_some(())
        };
        let mut f = Focus { on: true, ped: None, off: [false; 2], said: 0 };
        f.step([7, 0], abilities, &mut switch);
        f.step([7, 0], abilities, &mut switch);
        f.step([7, 0], [0; 2], &mut switch);
        assert_eq!(f.off, [true, false], "the second never was on");
        f.give_back(abilities, &mut switch);
        assert_eq!(told, [(abilities[0], false), (abilities[0], true)]);
        // Another body has its own.
        let mut f = Focus { on: true, ped: Some([7, 0]), off: [true, true], said: 0 };
        f.step([8, 0], [0; 2], &mut |_, _| Some(()));
        assert_eq!(f.off, [false; 2]);
        f.step([8, 0], abilities, &mut |_, _| None);
        assert!(!f.on, "a fault turns it off");
    }

    #[test]
    fn the_players_notices_are_kept_and_come_back() {
        let block = Box::new([9u8, 1, 2, 9]);
        let (at, mut n) = (at(&*block) + 1, Notices { on: true, before: None });
        n.hold(at);
        assert!(write(at, [3u8, 0]), "the player's menu");
        n.hold(at);
        assert_eq!(read::<[u8; 4]>(at - 1), Some([9, 0, 0, 9]), "nothing beside them");
        n.give_back(Some(at));
        assert_eq!(read::<[u8; 4]>(at - 1), Some([9, 1, 2, 9]));
        n.hold(at + 1);
        assert!(!n.on, "not a setting's value");
        assert_eq!(read::<[u8; 4]>(at - 1), Some([9, 1, 2, 9]), "left alone");
    }

    #[test]
    fn another_build_is_left_alone_but_for_the_buttons() {
        let image = vec![0u8; FASTEST_WINS + 0x100];
        let mut s = Solo::at(at(&image[0]));
        assert!(!s.pace.on && !s.focus.on);
        let (mut asked, mut switching) = (Vec::new(), 1);
        for _ in 0..3 {
            s.step(Some([7, 0]), &mut |hash, args| {
                asked.push((hash, args.to_vec()));
                Some([if hash == IS_PLAYER_SWITCH_IN_PROGRESS { switching } else { 0 }, 0, 0, 0])
            });
        }
        assert_eq!(asked.iter().filter(|a| a.0 == STOP_PLAYER_SWITCH).count(), 1, "stopped once");
        for action in KEPT {
            assert_eq!(asked.iter().filter(|a| a.1 == [0, action as u64, 0]).count(), 3);
        }
        switching = 0;
        s.step(None, &mut |_, _| Some([switching, 0, 0, 0]));
        assert!(!s.switching);
        s.give_back();
        assert_eq!(read::<u32>(s.pace.flag), Some(0));
    }

    /// What the game's own function does with a tab at `index` of a bar that has `(default, shown)`:
    /// whether it is chosen, and whether its input is entered (title+0x2A2F968 to +0x2A2F9F9).
    fn title_adds(index: i32, (default, shown): (i32, i32), on_screen: bool) -> (bool, bool) {
        if shown == -1 && on_screen || shown > 0 && shown == index && default == -1 {
            (true, false)
        } else {
            (default == index, default == index)
        }
    }

    #[test]
    fn the_map_opens_where_the_characters_page_was() {
        assert_eq!(tab_choice(CHARACTERS_TAB, 0, -1, true), Some((-1, -2)));
        assert_eq!(tab_choice(MAP_TAB, 0, -1, true), Some((MAP_INDEX, 0)), "the bar opens on the page");
        assert_eq!(tab_choice(MAP_TAB, 0, 2, true), Some((MAP_INDEX, 2)), "the page is asked for again");
        assert_eq!(tab_choice(MAP_TAB, 1, 0, true), None, "as the story has it");
        assert_eq!(tab_choice(MAP_TAB, 1, 1, true), None);
        assert_eq!(tab_choice(MAP_TAB, -1, 1, true), None);
        assert_eq!(tab_choice(MAP_TAB, -1, -1, false), None, "the game looks again once it shows");
        assert_eq!(tab_choice(MAP_TAB, 2, -1, true), None, "another tab was asked for");
        assert_eq!(tab_choice(0xA31A_CA91, 0, -1, true), None);
    }

    #[test]
    fn a_map_opened_on_always_has_its_input() {
        // What 0.9.8 wrote: chosen, without its input.
        assert_eq!(title_adds(MAP_INDEX, (MAP_INDEX, -1), true), (true, false));
        for on_screen in [false, true] {
            for shown in -1..=3 {
                let page = tab_choice(CHARACTERS_TAB, 0, shown, on_screen).unwrap();
                assert_eq!(title_adds(0, page, on_screen), (false, false), "the page is never opened on");
                for default in [0, MAP_INDEX] {
                    let bar = tab_choice(MAP_TAB, default, shown, on_screen).unwrap_or((default, shown));
                    assert_eq!(title_adds(MAP_INDEX, bar, on_screen), (true, true), "{default} {shown} {on_screen}");
                }
            }
        }
        let bar = tab_choice(MAP_TAB, -1, -1, true).unwrap();
        assert_eq!(title_adds(MAP_INDEX, bar, true), (true, true));
    }

    #[test]
    fn a_map_without_input_is_entered_again_twice_at_most() {
        assert_eq!(follow(0, 0, None), Follow::Wait);
        assert_eq!(follow(AGAIN_MS - 1, 0, Some(false)), Follow::Wait);
        assert_eq!(follow(AGAIN_MS, 0, Some(false)), Follow::Again);
        assert_eq!(follow(AGAIN_MS, 1, Some(false)), Follow::Wait);
        assert_eq!(follow(2 * AGAIN_MS, 1, Some(false)), Follow::Again);
        assert_eq!(follow(LOST_MS - 1, AGAIN_MAX, Some(false)), Follow::Wait);
        assert_eq!(follow(LOST_MS - 1, 0, None), Follow::Wait, "still loading: it may have been entered");
        assert_eq!(follow(LOST_MS, 0, None), Follow::Lost);
        assert_eq!(follow(LOST_MS, 2, Some(true)), Follow::Entered);
    }

    #[test]
    fn only_the_maps_bar_on_its_map_is_followed() {
        let mut bar = Box::new([0u64; 0x80]);
        let (base, at) = (0x1000, bar.as_mut_ptr() as usize);
        bar[0] = (base + TAB_BAR) as u64;
        assert!(write(at + APP, MAP_APP) && write(at + SHOWN_TAB, MAP_INDEX));
        assert!(shows_map(base, at) && !shows_map(0, at) && !shows_map(base + 8, at));
        assert!(write(at + SHOWN_TAB, 2_i32) && !shows_map(base, at), "another tab");
        assert!(!shows_map(base, 8), "gone");
        let other = std::thread::spawn(thread).join().unwrap();
        assert!(thread() == thread() && other != 0);
    }

    #[test]
    fn a_tab_is_added_with_the_page_left_out_and_the_bar_as_it_was() {
        #[repr(C, align(8))]
        struct Block([u32; 0x100]);
        let base = 0x1000;
        let mut tab = Box::new(Block([0; 0x100]));
        (tab.0[0], tab.0[APP / 4], tab.0[NAME / 4]) = ((base + TAB) as u32, MAP_APP, CHARACTERS_TAB);
        let mut bar = Box::new(Block([0; 0x100]));
        (bar.0[DEFAULT_TAB / 4], bar.0[SHOWN_TAB / 4]) = (0, u32::MAX);
        let (item, at) = (tab.0.as_mut_ptr() as usize, bar.0.as_mut_ptr() as usize);
        // SAFETY: two blocks of ours, larger than what is read of them.
        unsafe {
            let pair = || (((at + DEFAULT_TAB) as *const i32).read(), ((at + SHOWN_TAB) as *const i32).read());
            let mut seen = Vec::new();
            add_tab_in(base, at, item, || seen.push(pair()));
            assert_eq!(pair(), (0, -1));
            ((item + NAME) as *mut u32).write(MAP_TAB);
            add_tab_in(base, at, item, || seen.push(pair()));
            assert_eq!(pair(), (0, -1), "the game chose nothing");
            add_tab_in(base, at, item, || {
                seen.push(pair());
                ((at + SHOWN_TAB) as *mut i32).write(MAP_INDEX);
            });
            assert_eq!((pair(), seen), ((0, MAP_INDEX), vec![(-1, -2), (MAP_INDEX, 0), (MAP_INDEX, 0)]), "the map is chosen");
            // Another app's tabs, and another class of widget.
            ((item + NAME) as *mut u32).write(CHARACTERS_TAB);
            assert!(is_map_tab(base, item, CHARACTERS_TAB) && !is_map_tab(base + 8, item, CHARACTERS_TAB));
            ((item + APP) as *mut u32).write(7);
            assert!(!is_map_tab(base, item, CHARACTERS_TAB));
        }
    }

    #[test]
    fn only_the_focus_bars_rule_is_answered() {
        assert!(!hides_bar(0));
        assert!(!hides_bar(0x1234_5678));
    }

    #[test]
    fn the_names_are_the_games() {
        let names = ["input_switch_character", "input_character_wheel", "input_show_switch_character"];
        let focus = ["input_special_ability", "input_special_ability_pc", "input_special_ability_action"];
        for (hash, name) in KEPT.into_iter().zip(names.into_iter().chain(focus)) {
            assert_eq!(hash, crate::clothes::joaat("", name), "{name}");
        }
    }
}
