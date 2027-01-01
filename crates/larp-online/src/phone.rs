//! The player's phone: a web page shown at the bottom right of the game (`larp_phone`), opened
//! and closed by its key (F2, or what the player bound). What the page asks for goes to the
//! server and the answer back to the page; the group is answered from what the server said last.
//! While it is open the pointer, the keys and what is typed are the page's.
//!
//! The page and this side talk in JSON. The page: `{"n": 3, "route": "send", "data": {..}}`, `n`
//! from 1 when it waits for an answer, else 0; this side: `{"n": 3, "answer": ..}` or
//! `{"n": 3, "error": "why"}`, and `{"push": "text", ..}` when something happened.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use larp_phone::{Heard, Phone, Tell};
use serde_json::{Value, json};
use seventh_house::dealer;
use seventh_proto::MAX_NAME;
use seventh_house::raid::Crew;
use seventh_proto::group::{MOST_MEMBERS, Party};
use seventh_proto::phone::{Call, MOST_CALL};
use seventh_proto::roster::{Ask, GroupAsk};

use crate::menu::vk;
use crate::net::{ASK_PHONE, CALL_TELLER, Outgoing, Shared};
use crate::typist::Typist;

/// Where the page is and what window it goes over.
#[derive(Clone)]
pub struct Setup {
    pub page: PathBuf,
    /// The browser's own files.
    pub profile: PathBuf,
    /// The game's window and the size of its picture, once there is one.
    pub window: fn() -> Option<(isize, (i32, i32))>,
}

/// Where the page asked to be shown the way.
static GO_TO: Mutex<Option<[f32; 2]>> = Mutex::new(None);

/// Taken by the game's own thread, once.
pub(crate) fn way() -> Option<[f32; 2]> {
    GO_TO.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Places one asks the names of at once.
const MOST_PLACES: usize = 200;
/// And photos of vehicles.
const MOST_PHOTOS: usize = 200;
const EVERY: Duration = Duration::from_millis(8);
const BUSY_AGAIN_MS: u64 = 1_200;
const ANSWER_WAIT_MS: u64 = 10_000;
/// A page that failed is started again this much later, so many times.
const AGAIN_MS: u64 = 5_000;
const STARTS: u32 = 4;
/// The page's own errors that go to the log.
const MOST_ERRORS: u32 = 20;

static OPEN: AtomicBool = AtomicBool::new(false);
/// The phone was just closed: the keys that did it are not the game's until they are let go.
static CLOSED: AtomicBool = AtomicBool::new(false);
static HAND: Mutex<Hand> = Mutex::new(Hand::new());
static SETUP: OnceLock<Setup> = OnceLock::new();

fn hand() -> MutexGuard<'static, Hand> {
    HAND.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

pub(crate) fn just_closed() -> bool {
    CLOSED.swap(false, Ordering::Relaxed)
}

/// What the phone needs of the engine, before the client is installed.
pub fn set_up(setup: Setup) {
    let _ = SETUP.set(setup);
}

/// Something asked of the group, until the server answers.
#[derive(Debug)]
struct Waiting {
    n: u32,
    number: u32,
    ask: Ask,
    until: u64,
    again: Option<u64>,
}

/// What the player does with the phone, and what goes between its page and the server.
#[derive(Debug)]
pub(crate) struct Hand {
    /// The page is there and has said so.
    ready: bool,
    open: bool,
    /// Closed, the page has something to show.
    peek: bool,
    shown: bool,
    /// The phone's key was held at the last look.
    key: bool,
    typist: Typist,
    pointer: Option<(f32, f32, bool)>,
    who: Option<i64>,
    group: Option<String>,
    waiting: Vec<Waiting>,
    count: u32,
    errors: u32,
    /// The dealer's vehicles this game does not have, and whether this page was told.
    lacks: Vec<String>,
    lacks_said: bool,
    /// Photos it asked for: which vehicles, and whether from behind.
    photos: Vec<(Vec<u64>, bool)>,
    out: Vec<Tell>,
}

impl Hand {
    const fn new() -> Hand {
        Hand {
            ready: false,
            open: false,
            peek: false,
            shown: false,
            key: false,
            typist: Typist::new(),
            pointer: None,
            who: None,
            group: None,
            waiting: Vec::new(),
            count: 0,
            errors: 0,
            lacks: Vec::new(),
            lacks_said: false,
            photos: Vec::new(),
            out: Vec::new(),
        }
    }

    fn say(&mut self, v: Value) {
        self.out.push(Tell::Say(v.to_string()));
    }

    fn set_open(&mut self, open: bool) {
        if self.open == open || (open && !(self.ready && self.who.is_some())) {
            return;
        }
        self.open = open;
        if !open {
            self.typist.let_go(&mut self.out);
            if let Some((x, y, true)) = self.pointer {
                self.pointer = Some((x, y, false));
                self.out.push(Tell::PointerGone);
            }
            self.pointer = None;
            self.out.push(Tell::PointerGone);
        }
        self.say(json!({ "push": if open { "opened" } else { "closed" } }));
        self.show();
    }

    fn show(&mut self) {
        let show = self.ready && self.who.is_some() && (self.open || self.peek);
        if show != self.shown {
            self.shown = show;
            self.out.push(Tell::Show(show));
        }
    }

    /// The phone's key, closed: whether it opens it now.
    fn closed_key(&mut self, held: bool, may: bool) -> bool {
        let pressed = !std::mem::replace(&mut self.key, held) && held;
        if pressed && may {
            self.set_open(true);
        }
        self.open
    }

    /// Open, everything the player does is given to it.
    fn input(&mut self, keys: &[u8], phone: &[u8], pointer: Option<(f32, f32, bool)>, wheel: i8, size: (i32, i32), now: u64) {
        let key = keys.iter().any(|k| phone.contains(k));
        let pressed = !std::mem::replace(&mut self.key, key) && key;
        if pressed || (keys.contains(&vk::ESCAPE) && self.typist.is_new(vk::ESCAPE)) {
            return self.set_open(false);
        }
        self.typist.keys(keys, vk::ESCAPE, now, &mut self.out);
        if pointer != self.pointer {
            self.pointer = pointer;
            self.out.push(match pointer {
                Some((x, y, down)) => Tell::Pointer { x: (x * size.0 as f32) as i32, y: (y * size.1 as f32) as i32, down },
                None => Tell::PointerGone,
            });
        }
        if wheel != 0 {
            self.out.push(Tell::Wheel(wheel.into()));
        }
    }

    /// A message of the page's.
    fn said(&mut self, text: &str, sh: &Shared, now: u64) -> Option<Outgoing> {
        let v: Value = serde_json::from_str(text).ok()?;
        let n = v["n"].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n < CALL_TELLER).unwrap_or(0);
        let (route, data) = (v["route"].as_str()?, &v["data"]);
        match route {
            "ui.ready" => {
                self.ready = true;
                (self.who, self.group) = (None, None);
                return None;
            }
            "ui.peek" => {
                self.peek = data["on"].as_bool().unwrap_or(false) && !crate::film::hides();
                self.show();
                return None;
            }
            "ui.error" => {
                if self.errors < MOST_ERRORS {
                    self.errors += 1;
                    let text: String = data["text"].as_str().unwrap_or("").chars().take(600).collect();
                    tracing::warn!("online: the phone's page: {}", text.replace(['\r', '\n'], " "));
                }
                return None;
            }
            "ui.close" => {
                self.set_open(false);
                return None;
            }
            "ui.tablet" => {
                self.set_open(false);
                crate::tablet::open();
                return None;
            }
            dealer::WAY => {
                let at = data["at"].as_array().and_then(|a| Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32]));
                if let Some(to) = at.filter(|p| p.iter().all(|c| c.abs() < 20_000.0)) {
                    *GO_TO.lock().unwrap_or_else(|e| e.into_inner()) = Some(to);
                }
                return None;
            }
            "ui.photos" => {
                let id = |v: &Value| u64::from_str_radix(v.as_str()?, 16).ok();
                let ids = data["ids"].as_array().into_iter().flatten().take(MOST_PHOTOS).filter_map(id);
                self.photos.push((ids.collect(), data["back"].as_bool().unwrap_or(false)));
                return None;
            }
            _ if n == 0 => return None,
            _ => {}
        }
        if self.who.is_none() || !sh.state.is_welcomed() {
            self.say(json!({ "n": n, "error": "not in the world" }));
            return None;
        }
        if route == "ui.places" {
            let at = |p: &Value| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32, 0.0]);
            let all: Vec<String> = data["at"].as_array().into_iter().flatten().take(MOST_PLACES).filter_map(at).map(crate::homes::whereabouts).collect();
            self.say(json!({ "n": n, "answer": all }));
            return None;
        }
        if crate::chest::is_exchange(route) {
            if !crate::chest::ask(crate::chest::Lane::Phone, n, route, data, now) {
                self.say(json!({ "n": n, "error": "too fast" }));
            }
            return None;
        }
        let Some(what) = route.strip_prefix("group.") else {
            let body = data.to_string();
            if body.len() > MOST_CALL {
                self.say(json!({ "n": n, "error": "text" }));
                return None;
            }
            return Some(Outgoing::Call(Call { number: n, route: route.into(), body }));
        };
        let Some(ask) = group_ask(what, data).map(Ask::Group) else {
            self.say(json!({ "n": n, "error": "bad request" }));
            return None;
        };
        let number = self.number();
        self.waiting.push(Waiting { n, number, ask: ask.clone(), until: now + ANSWER_WAIT_MS, again: None });
        Some(Outgoing::Ask { number, ask })
    }

    fn number(&mut self) -> u32 {
        self.count = (self.count + 1) & 0xFFFF;
        ASK_PHONE + self.count
    }

    /// What the server said since, and who is playing.
    fn pump(&mut self, sh: &mut Shared, now: u64, map: bool) -> Vec<Outgoing> {
        let mut orders = Vec::new();
        let who = sh.playing.as_ref().filter(|_| sh.state.is_welcomed()).map(|c| (c.id, c.name.clone()));
        if self.ready && who.as_ref().map(|w| w.0) != self.who {
            if who.is_none() {
                self.set_open(false);
            }
            self.who = who.as_ref().map(|w| w.0);
            (self.group, self.peek, self.lacks_said) = (None, false, false);
            self.waiting.clear();
            self.say(json!({ "push": "who", "name": who.map(|w| w.1) }));
            self.show();
        }
        if map {
            self.set_open(false);
        }
        let here = self.who.is_some();
        for (ids, back) in self.photos.drain(..) {
            crate::homes::ask_cars(ids.into_iter(), back);
        }
        if here && !self.lacks.is_empty() && !std::mem::replace(&mut self.lacks_said, true) {
            self.say(json!({ "push": "car.none", "ids": self.lacks }));
        }
        sh.phone.iter().for_each(|s| crate::chest::hear(crate::chest::Lane::Phone, s));
        for s in sh.phone.drain(..).filter(|_| here) {
            let said = if s.ok { serde_json::from_str(&s.body).ok() } else { None };
            match (s.number, said) {
                (0, Some(v)) => self.say(v),
                (0, None) => {}
                (n, Some(v)) => self.say(json!({ "n": n, "answer": v })),
                (n, None) => self.say(json!({ "n": n, "error": if s.ok { "server error" } else { &s.body } })),
            }
        }
        for a in sh.phone_done.drain(..) {
            let Some(i) = self.waiting.iter().position(|w| w.number == a.ask) else { continue };
            match a.result {
                Err(why) if why == "server busy" => self.waiting[i].again = Some(now + BUSY_AGAIN_MS),
                result => {
                    let n = self.waiting.remove(i).n;
                    self.say(match result {
                        Ok(_) => json!({ "n": n, "answer": true }),
                        Err(why) => json!({ "n": n, "error": why }),
                    });
                }
            }
        }
        let mut late = Vec::new();
        self.waiting.retain(|w| now < w.until || (late.push(w.n), false).1);
        for n in late {
            self.say(json!({ "n": n, "error": "no answer" }));
        }
        for i in 0..self.waiting.len() {
            if self.waiting[i].again.is_some_and(|at| now >= at) {
                let number = self.number();
                let w = &mut self.waiting[i];
                (w.number, w.again) = (number, None);
                orders.push(Outgoing::Ask { number, ask: w.ask.clone() });
            }
        }
        if let (Some(me), Some(party)) = (self.who, &sh.party) {
            let group = group_json(me, party, sh.crew).to_string();
            if self.group.as_ref() != Some(&group) {
                self.out.push(Tell::Say(group.clone()));
                self.group = Some(group);
            }
        }
        orders
    }

    /// The page is gone: nothing of it is left.
    fn lost(&mut self) {
        *self = Hand { key: self.key, count: self.count, errors: self.errors, lacks: std::mem::take(&mut self.lacks), ..Hand::new() };
    }
}

pub(crate) fn group_ask(what: &str, data: &Value) -> Option<GroupAsk> {
    let name = || Some(data["name"].as_str()?.trim().to_string()).filter(|n| !n.is_empty() && n.len() <= 4 * MAX_NAME);
    let id = || data["id"].as_i64();
    Some(match what {
        "create" => GroupAsk::Create { name: name()? },
        "rename" => GroupAsk::Rename { name: name()? },
        "invite" => GroupAsk::Invite { name: name()? },
        "reply" => GroupAsk::Reply { group: id()?, yes: data["yes"].as_bool()? },
        "exclude" => GroupAsk::Exclude { id: id()? },
        "promote" => GroupAsk::Promote { id: id()? },
        "leave" => GroupAsk::Leave,
        _ => return None,
    })
}

/// `crew`: what the server says of the group; an older one says nothing.
pub(crate) fn group_json(me: i64, party: &Party, crew: Option<Crew>) -> Value {
    let group = party.group.as_ref().map(|g| {
        let members: Vec<Value> =
            g.members.iter().map(|m| json!({ "id": m.id, "name": m.name, "level": m.level, "online": m.net != 0 })).collect();
        json!({ "id": g.id, "name": g.name, "chief": g.chief, "members": members, "invited": g.invited })
    });
    let invites: Vec<Value> = party.invites.iter().map(|i| json!({ "id": i.group, "name": i.name, "from": i.from })).collect();
    json!({ "push": "group", "me": me, "group": group, "invites": invites, "most": crew.map_or(MOST_MEMBERS, |c| c.most.into()), "tablet": crew.is_some_and(|c| c.base != 0) })
}

/// Something for the page, when somebody plays.
pub(crate) fn push(what: &Value) {
    let mut h = hand();
    if h.who.is_some() {
        h.say(what.clone());
    }
}

/// The dealer's vehicles this game does not have: said to the page now, and to the next one.
pub(crate) fn lacks(ids: Vec<String>) {
    let mut h = hand();
    (h.lacks, h.lacks_said) = (ids, false);
}

pub(crate) fn open() {
    hand().set_open(true);
}

/// On one of its applications.
pub(crate) fn open_on(app: &str) {
    let mut h = hand();
    h.set_open(true);
    h.say(json!({ "push": "goto", "app": app }));
}

pub(crate) fn close() {
    hand().set_open(false);
}

/// The phone's key while the phone is closed; whether it is open now.
pub(crate) fn key(held: bool, may: bool) -> bool {
    let mut h = hand();
    let open = h.closed_key(held, may);
    OPEN.store(open, Ordering::Relaxed);
    open
}

/// What the player does while it is open.
pub fn input(keys: &[u8], phone: &[u8], pointer: Option<(f32, f32, bool)>, wheel: i8) {
    let Some((_, size)) = SETUP.get().and_then(|s| (s.window)()) else { return };
    let mut h = hand();
    h.input(keys, phone, pointer, wheel, size, crate::now_ms());
    settle(&h);
}

/// A typed character; whether the phone took it (it takes them all while open).
pub fn char(c: u32) -> bool {
    if !is_open() {
        return false;
    }
    if let Some(c) = char::from_u32(c).filter(|c| !c.is_control()) {
        hand().out.push(Tell::Text(c.into()));
    }
    true
}

fn settle(h: &Hand) {
    if OPEN.swap(h.open, Ordering::Relaxed) && !h.open {
        CLOSED.store(true, Ordering::Relaxed);
    }
}

/// Starts the phone's thread; the page itself comes with the first character in the world.
pub(crate) fn start(shared: std::sync::Arc<Mutex<Shared>>, tx: std::sync::mpsc::Sender<Outgoing>) {
    let Some(setup) = SETUP.get().cloned() else { return };
    if !setup.page.join("index.html").is_file() {
        tracing::warn!("online: no phone: its page is not in {}", setup.page.display());
        return;
    }
    let run = move || {
        let mut page: Option<Phone> = None;
        let mut size = (0, 0);
        let (mut starts, mut next) = (0, 0u64);
        loop {
            std::thread::sleep(EVERY);
            let now = crate::now_ms();
            let window = (setup.window)();
            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
            if page.is_none() {
                // Nobody hears them, but the body follows what was done.
                sh.phone.iter().for_each(|s| crate::chest::hear(crate::chest::Lane::Phone, s));
                sh.phone.clear();
                let wanted = sh.playing.is_some() && now >= next && starts < STARTS;
                drop(sh);
                let Some((window, _)) = window.filter(|_| wanted) else { continue };
                starts += 1;
                next = now + AGAIN_MS;
                let s = larp_phone::Setup { window, page: setup.page.clone(), profile: setup.profile.clone(), place: larp_phone::Place::Corner };
                match Phone::start(s) {
                    Ok(p) => page = Some(p),
                    Err(e) => tracing::warn!("online: the phone did not start: {e}"),
                }
                size = (0, 0);
                continue;
            }
            let Some(p) = &page else { continue };
            if let Some((_, now_is)) = window.filter(|w| w.1 != size) {
                size = now_is;
                p.tell(Tell::Window(size.0, size.1));
            }
            let mut failed = None;
            let mut h = hand();
            let mut orders = Vec::new();
            while let Some(heard) = p.heard() {
                match heard {
                    Heard::Said(text) => orders.extend(h.said(&text, &sh, now)),
                    Heard::Failed(why) => failed = Some(why),
                }
            }
            orders.extend(h.pump(&mut sh, now, crate::ui::map_shows()));
            drop(sh);
            if failed.is_some() {
                h.lost();
            }
            for what in std::mem::take(&mut h.out) {
                p.tell(what);
            }
            settle(&h);
            drop(h);
            for o in orders {
                if tx.send(o).is_err() {
                    return;
                }
            }
            if let Some(why) = failed {
                tracing::warn!("online: the phone's page is gone: {why}");
                page = None;
                next = now + AGAIN_MS;
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("7th-online-phone".into()).spawn(run) {
        tracing::warn!("online: the phone's thread did not start: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_phone::Key;
    use crate::net::ConnState;
    use seventh_proto::phone::Says;
    use seventh_proto::roster::{Answer, Entry};

    const F2: u8 = 0x71;
    const SIZE: (i32, i32) = (1920, 1080);

    fn world() -> Shared {
        let look = seventh_proto::Look::plain(seventh_proto::wardrobe::JASON);
        Shared {
            state: ConnState::Welcomed { id: 3 },
            playing: Some(Entry { id: 40, name: "Ana".into(), look, money: 0, xp: 0, manner: Default::default() }),
            ..Shared::new("Ana")
        }
    }

    fn told(h: &mut Hand) -> Vec<Value> {
        let says = std::mem::take(&mut h.out).into_iter();
        says.filter_map(|t| if let Tell::Say(s) = t { serde_json::from_str(&s).ok() } else { None }).collect()
    }

    fn ready(sh: &mut Shared) -> Hand {
        let mut h = Hand::new();
        assert!(!h.closed_key(true, true), "there is no page yet");
        h.closed_key(false, true);
        assert!(h.said(r#"{"n":0,"route":"ui.ready"}"#, sh, 0).is_none());
        h.pump(sh, 0, false);
        assert_eq!(told(&mut h), [json!({ "push": "who", "name": "Ana" })]);
        h
    }

    #[test]
    fn the_page_puts_a_point_on_the_map() {
        let (mut h, sh) = (Hand::new(), Shared::new("Ana"));
        assert!(h.said(r#"{"n":0,"route":"ui.way","data":{"at":[120.5,-40]}}"#, &sh, 0).is_none());
        assert_eq!((way(), way()), (Some([120.5, -40.0]), None), "once");
        for wrong in [r#"{"at":[1]}"#, r#"{"at":["a",2]}"#, r#"{"at":[1e9,2]}"#, "null"] {
            assert!(h.said(&format!(r#"{{"n":0,"route":"ui.way","data":{wrong}}}"#), &sh, 0).is_none());
        }
        assert_eq!(way(), None);
    }

    #[test]
    fn the_page_asks_for_photos_and_hears_which_vehicles_there_are_not() {
        let mut sh = world();
        let mut h = ready(&mut sh);
        assert!(h.said(r#"{"n":0,"route":"ui.photos","data":{"ids":["00000000000000fe",7,"zz"],"back":true}}"#, &mut sh, 0).is_none());
        assert_eq!(h.photos, [(vec![0xFE], true)], "no answer is waited for");
        let none = json!({ "push": "car.none", "ids": ["00000000000000ff"] });
        h.lacks = vec!["00000000000000ff".into()];
        h.pump(&mut sh, 0, false);
        h.pump(&mut sh, 10, false);
        assert_eq!(told(&mut h), [none.clone()], "once");
        // The next page hears it too.
        h.lost();
        h.said(r#"{"n":0,"route":"ui.ready"}"#, &mut sh, 0);
        h.pump(&mut sh, 20, false);
        assert!(told(&mut h).contains(&none));
    }

    #[test]
    fn its_key_opens_and_closes_it_and_escape_closes_it() {
        let mut sh = world();
        let mut h = ready(&mut sh);
        assert!(!h.closed_key(true, false), "not now");
        assert!(!h.closed_key(true, true), "held since");
        h.closed_key(false, true);
        assert!(h.closed_key(true, true));
        assert_eq!(h.out[1], Tell::Show(true));
        h.input(&[F2], &[F2], None, 0, SIZE, 10);
        assert!(h.open, "still held from its opening");
        h.input(&[], &[F2], None, 0, SIZE, 20);
        h.input(&[F2], &[F2], None, 0, SIZE, 30);
        assert!(!h.open && h.out.contains(&Tell::Show(false)));
        assert!(!h.closed_key(true, true), "the same press does not open it again");
        h.closed_key(false, true);
        h.closed_key(true, true);
        h.input(&[vk::ESCAPE], &[F2], None, 0, SIZE, 40);
        assert!(!h.open);
        // Out of the world, or over the map: closed.
        h.closed_key(false, true);
        assert!(h.closed_key(true, true));
        h.pump(&mut sh, 50, true);
        assert!(!h.open);
        sh.playing = None;
        h.pump(&mut sh, 60, false);
        h.closed_key(false, true);
        assert!(!h.closed_key(true, true));
    }

    #[test]
    fn keys_repeat_and_the_pointer_is_in_pixels() {
        let mut sh = world();
        let mut h = ready(&mut sh);
        h.closed_key(true, true);
        h.out.clear();
        for now in (0..600).step_by(10) {
            h.input(&[vk::BACK, b'A'], &[F2], Some((0.5, 0.5, true)), 0, SIZE, now);
        }
        let backs = h.out.iter().filter(|t| **t == Tell::Key(Key::Backspace, true)).count();
        assert!((5..=7).contains(&backs), "{backs}");
        assert_eq!(h.out.iter().filter(|t| matches!(t, Tell::Pointer { x: 960, y: 540, down: true })).count(), 1);
        h.out.clear();
        h.input(&[], &[F2], None, -2, SIZE, 700);
        assert_eq!(h.out, [Tell::Key(Key::Backspace, false), Tell::PointerGone, Tell::Wheel(-2)]);
    }

    #[test]
    fn what_the_page_asks_goes_to_the_server_and_back() {
        let mut sh = world();
        let mut h = ready(&mut sh);
        let ask = r#"{"n":4,"route":"send","data":{"number":"5","text":"é"}}"#;
        let Some(Outgoing::Call(c)) = h.said(ask, &sh, 0) else { panic!() };
        assert_eq!((c.number, c.route.as_str()), (4, "send"));
        assert_eq!(serde_json::from_str::<Value>(&c.body).unwrap(), json!({ "number": "5", "text": "é" }));
        sh.phone.extend([
            Says { number: 4, ok: true, body: r#"{"id":1}"#.into() },
            Says { number: 5, ok: false, body: "too fast".into() },
            Says { number: 0, ok: true, body: r#"{"push":"text"}"#.into() },
        ]);
        h.pump(&mut sh, 0, false);
        let told = told(&mut h);
        assert_eq!(told, [json!({ "n": 4, "answer": { "id": 1 } }), json!({ "n": 5, "error": "too fast" }), json!({ "push": "text" })]);
        let long = json!({ "n": 6, "route": "send", "data": "x".repeat(MOST_CALL) }).to_string();
        assert!(h.said(&long, &sh, 0).is_none() && h.said("not json", &sh, 0).is_none());
        sh.state = ConnState::Lost;
        assert!(h.said(ask, &sh, 0).is_none());
        assert!(matches!(h.out.last(), Some(Tell::Say(s)) if s.contains("not in the world")));
    }

    #[test]
    fn the_group_is_told_once_and_asked_again_when_the_server_is_busy() {
        let mut sh = world();
        let mut h = ready(&mut sh);
        sh.party = Some(Party::default());
        h.pump(&mut sh, 0, false);
        h.pump(&mut sh, 0, false);
        let told_now = told(&mut h);
        assert_eq!((told_now.len(), &told_now[0]["group"], &told_now[0]["me"]), (1, &Value::Null, &json!(40)));
        let create = r#"{"n":9,"route":"group.create","data":{"name":" Nord "}}"#;
        let Some(Outgoing::Ask { number, ask }) = h.said(create, &sh, 0) else { panic!() };
        assert_eq!(ask, Ask::Group(GroupAsk::Create { name: "Nord".into() }));
        sh.phone_done.push_back(Answer { ask: number, result: Err("server busy".into()) });
        assert!(h.pump(&mut sh, 0, false).is_empty() && told(&mut h).is_empty());
        let again = h.pump(&mut sh, BUSY_AGAIN_MS, false);
        let [Outgoing::Ask { number: second, .. }] = again[..] else { panic!("{again:?}") };
        assert_ne!(number, second);
        sh.phone_done.push_back(Answer { ask: second, result: Ok(1) });
        h.pump(&mut sh, BUSY_AGAIN_MS, false);
        assert_eq!(told(&mut h), [json!({ "n": 9, "answer": true })]);
        h.said(create, &sh, 0);
        h.pump(&mut sh, ANSWER_WAIT_MS, false);
        assert_eq!(told(&mut h), [json!({ "n": 9, "error": "no answer" })]);
        assert!(h.said(r#"{"n":2,"route":"group.exclude","data":{}}"#, &sh, 0).is_none());
    }
}
