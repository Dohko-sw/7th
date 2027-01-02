//! The homes' page over the whole window, on a thread of its own, and what goes between it, the
//! player's hands and the tick: the desk. The page has the pointer where it wants it and the keys
//! while one of its fields is written in; the editor has the rest.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use larp_phone::{Heard, Phone, Tell};
use serde::Serialize;
use serde_json::Value;
use seventh_house::edit::{Mods, Overlay};
use seventh_house::page::{Answer, FromPage, Mode, Push, Said};

use crate::menu::vk;
use crate::pad;
use crate::phone::Setup;
use crate::typist::Typist;

const EVERY: Duration = Duration::from_millis(8);
const AGAIN_MS: u64 = 3_000;
const STARTS: u32 = 3;
const MOST_ERRORS: u32 = 20;
/// What the page said that the tick has not taken: it stopped.
const MOST_SAID: usize = 512;
const MOST_POINTS: usize = 64;
const PAGE_UP: u8 = 0x21;
const PAGE_DOWN: u8 = 0x22;
const RAISE_AFTER_MS: u64 = 350;
const RAISE_EVERY_MS: u64 = 90;

static OPEN: AtomicBool = AtomicBool::new(false);
static CLOSED: AtomicBool = AtomicBool::new(false);
#[cfg(not(test))]
static DESK: Mutex<Desk> = Mutex::new(Desk::new());
static PAGE: Mutex<Option<Phone>> = Mutex::new(None);
static SETUP: OnceLock<Setup> = OnceLock::new();

/// The mouse as the engine reads it: 0 to 1 from the picture's top left, and its buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouse {
    pub x: f32,
    pub y: f32,
    pub left: bool,
    pub right: bool,
    pub middle: bool,
}

/// Where the pointer is and what it presses, for the editor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    /// 0 to 1 from the picture's top left.
    pub at: (f32, f32),
    /// Over a part of the page, or away.
    pub off: bool,
    pub left: bool,
    pub right: bool,
    pub middle: bool,
}

impl Point {
    fn presses(&self) -> (bool, bool, bool, bool) {
        (self.off, self.left, self.right, self.middle)
    }
}

/// What the player did since the tick looked last.
#[derive(Debug, Default)]
pub(crate) struct Hands {
    pub keys: Vec<(u8, Mods)>,
    pub held: Vec<u8>,
    pub mods: Mods,
    pub points: Vec<Point>,
    pub wheel: i32,
}

/// To open to who rings, and not to: O and N, for "ouvrir" and "non".
pub(crate) const KEY_OPEN: u8 = b'O';
pub(super) const KEY_REFUSE: u8 = b'N';
/// Another position, where one sits or lies.
pub(super) const KEY_CHANGE: u8 = b'X';

#[derive(Debug)]
pub(crate) struct Desk {
    /// The page is to be there, shown or not.
    pub wanted: bool,
    pub ready: bool,
    /// It could not be started.
    pub dead: bool,
    mode: Mode,
    /// Out of sight for a moment: a photo is being framed.
    aside: bool,
    out: Vec<Tell>,
    said: Vec<Said>,
    pub(super) hands: Hands,
    typist: Typist,
    /// The keys at the last look; `None`: just opened, what is held was pressed for something else.
    before: Option<Vec<u8>>,
    raise: Option<(u8, u64)>,
    over: bool,
    /// The right or the middle button went down on the picture and is still held: what it does is
    /// the picture's, wherever the pointer goes.
    turns: bool,
    pub overlay: Option<Arc<Overlay>>,
    /// What the key that uses things would do here.
    pub offer: Option<String>,
    /// What is being waited for.
    pub busy: Option<String>,
    /// How dark the picture is, 0 to 1, and until when if nobody says it again.
    pub dark: (f32, u64),
    /// What the player has on them, and whether the bank is to be asked for the rest.
    pub cash: i64,
    pub want_balance: bool,
    act_held: bool,
    acted: bool,
    pub key: u8,
    /// Who rings at the home the player is in.
    pub bell: Option<String>,
    bell_held: [bool; 2],
    answered: Option<bool>,
    /// Whether [`KEY_CHANGE`] does something now, and was pressed.
    pub change: bool,
    /// What it does.
    pub other: &'static str,
    change_held: bool,
    pub changed: bool,
}

impl Desk {
    pub const fn new() -> Desk {
        Desk {
            wanted: false,
            ready: false,
            dead: false,
            mode: Mode::None,
            aside: false,
            out: Vec::new(),
            said: Vec::new(),
            hands: Hands {
                keys: Vec::new(),
                held: Vec::new(),
                mods: Mods { shift: false, ctrl: false, alt: false },
                points: Vec::new(),
                wheel: 0,
            },
            typist: Typist::new(),
            before: None,
            raise: None,
            over: false,
            turns: false,
            overlay: None,
            offer: None,
            busy: None,
            dark: (0.0, 0),
            cash: 0,
            want_balance: false,
            act_held: true,
            acted: false,
            key: 0,
            bell: None,
            bell_held: [true; 2],
            change: false,
            other: "",
            change_held: true,
            changed: false,
            answered: None,
        }
    }

    fn has_the_hands(&self) -> bool {
        self.mode != Mode::None && !self.aside && !self.dead
    }

    /// The page shows this from now on.
    pub fn show(&mut self, mode: Mode) {
        if mode != Mode::None {
            self.wanted = true;
        }
        if mode != self.mode {
            self.mode = mode;
            self.push(&Push::Mode { mode });
            self.turn();
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_aside(&mut self, aside: bool) {
        if self.aside != aside {
            self.aside = aside;
            self.turn();
        }
    }

    fn turn(&mut self) {
        let has = self.has_the_hands();
        self.typist.let_go(&mut self.out);
        (self.before, self.raise, self.hands, self.turns) = (None, None, Hands::default(), false);
        if std::mem::take(&mut self.over) {
            self.out.push(Tell::PointerGone);
        }
        self.out.push(Tell::Show(has));
        if OPEN.swap(has, Ordering::Relaxed) && !has {
            CLOSED.store(true, Ordering::Relaxed);
        }
    }

    fn tell(&mut self, what: &impl Serialize) {
        // What is said before the page is there is said again when it is.
        if self.ready {
            self.out.extend(serde_json::to_string(what).map(Tell::Say));
        }
    }

    pub fn push(&mut self, what: &Push) {
        self.tell(what);
    }

    /// The answer to the page's message `n`.
    pub fn answer(&mut self, n: u32, result: Result<Value, String>) {
        if n != 0 {
            self.tell(&match result {
                Ok(answer) => Answer::Done { n, answer },
                Err(error) => Answer::Refused { n, error },
            });
        }
    }

    pub fn take_said(&mut self) -> Vec<Said> {
        std::mem::take(&mut self.said)
    }

    pub fn take_hands(&mut self) -> Hands {
        let next = Hands { held: self.hands.held.clone(), mods: self.hands.mods, ..Hands::default() };
        std::mem::replace(&mut self.hands, next)
    }

    /// Whether the player used what is offered.
    pub fn take_act(&mut self) -> bool {
        std::mem::take(&mut self.acted)
    }

    fn input(&mut self, keys: &[u8], pointer: Option<Mouse>, wheel: i8, size: (i32, i32), page: (bool, bool), now: u64) {
        if !self.has_the_hands() {
            return;
        }
        let (over, typing) = page;
        let any = |all: &[u8]| keys.iter().any(|k| all.contains(k));
        let mods = Mods { shift: any(&[0x10, 0xA0, 0xA1]), ctrl: any(&[0x11, 0xA2, 0xA3]), alt: any(&[0x12, 0xA4, 0xA5]) };
        let before = self.before.replace(keys.to_vec()).unwrap_or_else(|| keys.to_vec());
        let new: Vec<u8> = keys.iter().copied().filter(|k| !before.contains(k)).collect();
        let drawing = self.mode.draws();
        self.hands.mods = mods;
        let last = self.hands.points.last().copied();
        let looks = pointer.is_some_and(|p| p.right || p.middle);
        self.turns = looks && (self.turns || !over);
        let over = over && !self.turns;
        if typing {
            self.hands.held.clear();
            if new.contains(&vk::ESCAPE) {
                self.push(&Push::Blur {});
            }
            self.typist.keys(keys, vk::ESCAPE, now, &mut self.out);
            // What was written is done: the keys are the editor's again without a click.
            if drawing && new.contains(&vk::ENTER) {
                self.push(&Push::Blur {});
            }
        } else if drawing {
            self.typist.let_go(&mut self.out);
            self.hands.held = keys.to_vec();
            self.hands.keys.extend(new.iter().map(|k| (*k, mods)));
            if let Some(k) = new.iter().find(|k| [PAGE_UP, PAGE_DOWN].contains(k)) {
                self.raise = Some((*k, now + RAISE_AFTER_MS));
            }
            self.raise = self.raise.filter(|r| keys.contains(&r.0));
            if let Some((k, at)) = self.raise.filter(|r| now >= r.1) {
                self.hands.keys.push((k, mods));
                self.raise = Some((k, at.max(now.saturating_sub(RAISE_EVERY_MS)) + RAISE_EVERY_MS));
            }
        } else {
            if new.contains(&vk::ESCAPE) {
                if !self.ready {
                    // The page is not there to answer.
                    return self.show(Mode::None);
                }
                self.push(&Push::Leaving {});
            }
            self.typist.keys(keys, vk::ESCAPE, now, &mut self.out);
        }

        match pointer.filter(|_| over) {
            Some(p) => {
                self.out.push(Tell::Pointer { x: (p.x * size.0 as f32) as i32, y: (p.y * size.1 as f32) as i32, down: p.left });
                if wheel != 0 {
                    self.out.push(Tell::Wheel(wheel.into()));
                }
            }
            None => {
                if self.over {
                    self.out.push(Tell::PointerGone);
                }
                self.hands.wheel += i32::from(wheel);
            }
        }
        self.over = over && pointer.is_some();
        if !drawing {
            return;
        }
        let point = Point {
            at: pointer.map_or(last.map_or((0.5, 0.5), |l| l.at), |p| (p.x, p.y)),
            off: over || pointer.is_none(),
            left: pointer.is_some_and(|p| p.left),
            right: self.turns && pointer.is_some_and(|p| p.right),
            middle: self.turns && pointer.is_some_and(|p| p.middle),
        };
        if typing && !point.off && (point.left || looks || wheel != 0) {
            self.push(&Push::Blur {});
        }
        // Only where it is changed: where it went through matters to nobody.
        if last.is_some_and(|l| l.presses() == point.presses()) || self.hands.points.len() >= MOST_POINTS {
            self.hands.points.pop();
        }
        self.hands.points.push(point);
    }

    pub fn act(&mut self, held: bool, key: u8, may: bool) -> bool {
        let pressed = !std::mem::replace(&mut self.act_held, held) && held;
        self.key = key;
        if self.offer.is_none() || !may {
            return false;
        }
        self.acted |= pressed;
        true
    }

    /// The two keys that open to who rings, or do not; and the one that changes of position.
    pub fn at_bell(&mut self, keys: &[u8], may: bool) {
        let any = |two: [u8; 2]| two.iter().any(|k| keys.contains(k));
        let change = any([KEY_CHANGE, pad::OTHER]);
        let pressed = !std::mem::replace(&mut self.change_held, change) && change;
        self.changed |= pressed && self.change && may;
        let held = [[KEY_OPEN, pad::YES], [KEY_REFUSE, pad::NO]].map(any);
        let was = std::mem::replace(&mut self.bell_held, held);
        if self.bell.is_none() || !may {
            return;
        }
        let new = |i: usize| held[i] && !was[i];
        if new(0) || new(1) {
            self.answered = Some(new(0));
        }
    }

    /// Whether the player opens to who rings, once.
    pub fn take_answer(&mut self) -> Option<bool> {
        self.answered.take()
    }

    #[cfg(test)]
    pub fn ready_for_test(&mut self) {
        self.ready = true;
    }

    #[cfg(test)]
    pub fn take_out(&mut self) -> Vec<Tell> {
        std::mem::take(&mut self.out)
    }

    pub fn hear(&mut self, text: &str, errors: &mut u32) {
        match serde_json::from_str::<Said>(text) {
            Ok(Said { what: FromPage::Areas { .. }, .. }) => {}
            Ok(Said { what: FromPage::Wrong { text }, .. }) => {
                if *errors < MOST_ERRORS {
                    *errors += 1;
                    let text: String = text.chars().take(600).collect();
                    tracing::warn!("online: the homes' page: {}", text.replace(['\r', '\n'], " "));
                }
            }
            Ok(said) => {
                if matches!(said.what, FromPage::Ready {}) {
                    self.ready = true;
                    self.out.push(Tell::Show(self.has_the_hands()));
                }
                if self.said.len() < MOST_SAID {
                    self.said.push(said);
                }
            }
            Err(e) if *errors < MOST_ERRORS => {
                *errors += 1;
                tracing::warn!("online: the homes' page said something unknown: {e}");
            }
            Err(_) => {}
        }
    }
}

#[cfg(not(test))]
pub(crate) fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Each test has its own.
#[cfg(test)]
pub(crate) fn desk() -> MutexGuard<'static, Desk> {
    thread_local!(static DESK: &'static Mutex<Desk> = Box::leak(Box::new(Mutex::new(Desk::new()))));
    DESK.with(|d| *d).lock().unwrap_or_else(|e| e.into_inner())
}

fn page() -> MutexGuard<'static, Option<Phone>> {
    PAGE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Nothing of ours goes on: the pointer and the keys are the game's again.
pub(crate) fn give_back() {
    let mut d = desk();
    d.show(Mode::None);
    (d.busy, d.overlay) = (None, None);
}

/// Whether the page has the pointer and the keys: the game gets none.
pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

pub(crate) fn just_closed() -> bool {
    CLOSED.swap(false, Ordering::Relaxed)
}

/// Where the page is and what window it goes over, before the client is installed.
pub fn set_up(setup: Setup) {
    let _ = SETUP.set(setup);
}

/// The picture's width in heights.
pub(crate) fn aspect() -> f32 {
    let size = SETUP.get().and_then(|s| (s.window)()).map(|w| w.1).filter(|s| s.0 > 0 && s.1 > 0);
    size.map_or(16.0 / 9.0, |(w, h)| w as f32 / h as f32)
}

/// Everything the player does while it is open.
pub fn input(keys: &[u8], pointer: Option<Mouse>, wheel: i8) {
    let Some((_, size)) = SETUP.get().and_then(|s| (s.window)()) else { return };
    let has = match &*page() {
        Some(p) => (
            pointer.is_some_and(|m| p.wants((m.x * size.0 as f32) as i32, (m.y * size.1 as f32) as i32, m.left)),
            p.typing(),
        ),
        None => (false, false),
    };
    desk().input(keys, pointer, wheel, size, has, crate::now_ms());
}

/// A typed character; whether the page took it (it takes them all while open).
pub fn char(c: u32) -> bool {
    if !is_open() {
        return false;
    }
    let typing = page().as_ref().is_some_and(Phone::typing);
    if let Some(c) = char::from_u32(c).filter(|c| typing && !c.is_control()) {
        desk().out.push(Tell::Text(c.into()));
    }
    true
}

/// The key that uses things, outside the page: whether it is ours now.
pub(crate) fn act(held: bool, key: u8, may: bool) -> bool {
    desk().act(held, key, may)
}

/// The buttons of a pad that answer to what is offered now.
pub(crate) fn pad_offers() -> u32 {
    let d = desk();
    (if d.change { pad::RIGHT } else { 0 }) | if d.bell.is_some() { pad::UP | pad::DOWN } else { 0 }
}

/// The keys held outside the page, for who rings.
pub(crate) fn at_bell(keys: &[u8], may: bool) {
    desk().at_bell(keys, may);
}

/// The page's thread; the page itself comes when it is first wanted.
pub(crate) fn start() {
    let Some(setup) = SETUP.get().cloned() else { return };
    if !setup.page.join("index.html").is_file() {
        tracing::warn!("online: no homes: their page is not in {}", setup.page.display());
        desk().dead = true;
        return;
    }
    let run = move || {
        let (mut size, mut starts, mut next, mut errors) = ((0, 0), 0, 0u64, 0u32);
        loop {
            std::thread::sleep(EVERY);
            let now = crate::now_ms();
            let window = (setup.window)();
            if page().is_none() {
                let wanted = desk().wanted && now >= next && starts < STARTS;
                let Some((window, _)) = window.filter(|_| wanted) else { continue };
                (starts, next, size) = (starts + 1, now + AGAIN_MS, (0, 0));
                let s = larp_phone::Setup { window, page: setup.page.clone(), profile: setup.profile.clone(), place: larp_phone::Place::Full };
                let made = Phone::start(s);
                match made {
                    Ok(p) => *page() = Some(p),
                    Err(e) => {
                        tracing::warn!("online: the homes' page did not start: {e}");
                        desk().dead = starts >= STARTS;
                    }
                }
                continue;
            }
            let mut failed = None;
            // Never both locks at once: the hands take one after the other too.
            let mut heard = Vec::new();
            if let Some(p) = &*page() {
                if let Some((_, is)) = window.filter(|w| w.1 != size) {
                    size = is;
                    p.tell(Tell::Window(is.0, is.1));
                }
                while let Some(h) = p.heard() {
                    match h {
                        Heard::Said(text) => heard.push(text),
                        Heard::Failed(why) => failed = Some(why),
                    }
                }
            }
            let out = {
                let mut d = desk();
                heard.iter().for_each(|t| d.hear(t, &mut errors));
                if failed.is_some() {
                    d.ready = false;
                    d.dead = starts >= STARTS;
                    d.out.clear();
                }
                std::mem::take(&mut d.out)
            };
            if let Some(why) = failed {
                tracing::warn!("online: the homes' page is gone: {why}");
                next = now + AGAIN_MS;
                let gone = page().take();
                drop(gone);
                continue;
            }
            if let Some(p) = &*page() {
                out.into_iter().for_each(|t| {
                    p.tell(t);
                });
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("7th-online-homes".into()).spawn(run) {
        tracing::warn!("online: the homes' thread did not start: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (1920, 1080);
    const PICTURE: (bool, bool) = (false, false);

    fn open(mode: Mode) -> Desk {
        let mut d = Desk { ready: true, ..Desk::new() };
        d.show(mode);
        d.out.clear();
        d
    }

    fn at(x: f32, y: f32, left: bool) -> Option<Mouse> {
        Some(Mouse { x, y, left, ..Mouse::default() })
    }

    fn says(d: &mut Desk) -> String {
        d.out.drain(..).filter_map(|t| if let Tell::Say(s) = t { Some(s) } else { None }).collect()
    }

    #[test]
    fn the_editor_has_the_keys_unless_a_field_is_written_in() {
        let mut d = open(Mode::Editor);
        d.input(b"E", None, 0, SIZE, PICTURE, 0);
        assert!(d.take_hands().keys.is_empty(), "held since before it opened");
        d.input(&[], None, 0, SIZE, PICTURE, 10);
        d.input(&[0x11, b'Z'], None, 0, SIZE, PICTURE, 20);
        let h = d.take_hands();
        assert_eq!(h.keys.last().map(|k| (k.0, k.1.ctrl)), Some((b'Z', true)));
        assert_eq!(d.take_hands().keys, [], "once");
        assert_eq!(d.take_hands().held, [0x11, b'Z'], "still held");
        d.out.clear();
        d.input(&[0x08], None, 0, SIZE, (false, true), 30);
        assert!(d.take_hands().keys.is_empty() && !d.out.is_empty(), "the field's");
        d.input(&[vk::ESCAPE], None, 0, SIZE, (false, true), 40);
        assert!(says(&mut d).contains("blur"));
        // The lists have no keys of their own: Escape is out.
        let mut d = open(Mode::Shells);
        d.input(&[], None, 0, SIZE, PICTURE, 0);
        d.input(&[vk::ESCAPE], None, 0, SIZE, PICTURE, 10);
        assert!(says(&mut d).contains("leaving"));
    }

    #[test]
    fn a_click_between_two_frames_is_not_lost() {
        let mut d = open(Mode::Editor);
        for (x, down) in [(0.1, false), (0.2, false), (0.2, true), (0.3, true), (0.3, false)] {
            d.input(&[], at(x, 0.5, down), 1, SIZE, PICTURE, 0);
        }
        let h = d.take_hands();
        let got: Vec<_> = h.points.iter().map(|p| (p.at.0, p.left)).collect();
        assert_eq!((got, h.wheel), (vec![(0.2, false), (0.3, true), (0.3, false)], 5));
        // Over the page it is the page's, wheel included.
        d.input(&[], at(0.5, 0.9, true), -1, SIZE, (true, false), 0);
        assert_eq!(d.out, [Tell::Pointer { x: 960, y: 972, down: true }, Tell::Wheel(-1)]);
        let h = d.take_hands();
        assert!(h.points[0].off && h.wheel == 0);
        d.out.clear();
        d.input(&[], at(0.5, 0.2, false), 0, SIZE, PICTURE, 0);
        assert_eq!(d.out, [Tell::PointerGone]);
    }

    #[test]
    fn the_right_button_the_wheel_and_the_held_keys_reach_the_editor() {
        const PAGE: (bool, bool) = (true, false);
        let mut d = open(Mode::Editor);
        let right = |x: f32| Some(Mouse { x, y: 0.5, right: true, ..Mouse::default() });
        d.input(&[], at(0.2, 0.5, false), 0, SIZE, PICTURE, 0);
        d.input(b"Z", right(0.2), 2, SIZE, PICTURE, 8);
        d.input(b"Z", right(0.4), 0, SIZE, PICTURE, 16);
        let h = d.take_hands();
        assert_eq!((h.held, h.wheel, h.points.len()), (b"Z".to_vec(), 2, 2));
        assert!(h.points[1].right && !h.points[1].off && h.points[1].at.0 == 0.4);
        // Over the page it goes on, and the page hears nothing of it.
        d.out.clear();
        d.input(b"Z", right(0.9), 0, SIZE, PAGE, 24);
        assert!(d.out.is_empty() && d.take_hands().points[0].right);
        assert_eq!(d.take_hands().held, b"Z", "a key held stays held");
        // Pressed on the page, it is nobody's.
        d.input(&[], at(0.9, 0.5, false), 0, SIZE, PAGE, 32);
        d.input(&[], right(0.9), 0, SIZE, PAGE, 40);
        assert!(d.take_hands().points.iter().all(|p| p.off && !p.right));
    }

    #[test]
    fn a_name_written_and_sent_gives_the_keys_back() {
        let mut d = open(Mode::Editor);
        d.input(&[], None, 0, SIZE, (false, true), 0);
        d.input(&[vk::ENTER], None, 0, SIZE, (false, true), 10);
        assert!(says(&mut d).contains("blur"));
        d.input(&[], None, 0, SIZE, (false, true), 20);
        d.input(&[], at(0.5, 0.5, false), 1, SIZE, (false, true), 30);
        assert!(says(&mut d).contains("blur"), "the wheel on the picture too");
        let mut d = open(Mode::Shells);
        d.input(&[], None, 0, SIZE, (false, true), 0);
        d.input(&[vk::ENTER], None, 0, SIZE, (false, true), 10);
        assert!(!says(&mut d).contains("blur"), "a list's own fields know what to do");
    }

    #[test]
    fn who_rings_is_answered_by_a_new_press_of_one_of_two_keys() {
        let mut d = Desk::new();
        d.at_bell(b"", true);
        d.at_bell(b"O", true);
        assert_eq!(d.take_answer(), None, "nobody rings");
        d.bell = Some("Zoé".into());
        d.at_bell(b"O", true);
        assert_eq!(d.take_answer(), None, "held since before");
        d.at_bell(b"", true);
        d.at_bell(b"N", false);
        assert_eq!(d.take_answer(), None, "something of ours is open");
        d.at_bell(b"", true);
        d.at_bell(b"N", true);
        assert_eq!((d.take_answer(), d.take_answer()), (Some(false), None));
        d.at_bell(b"NO", true);
        assert_eq!(d.take_answer(), Some(true));
    }

    #[test]
    fn what_is_offered_is_used_by_a_new_press() {
        let mut d = Desk::new();
        assert!(!d.act(true, b'E', true), "nothing offered");
        d.offer = Some("Entrer".into());
        assert!(d.act(true, b'E', true) && !d.take_act(), "held since before");
        d.act(false, b'E', true);
        assert!(!d.act(true, b'E', false) && !d.take_act());
        d.act(false, b'E', true);
        assert!(d.act(true, b'E', true) && d.take_act() && !d.take_act());
    }
}
