//! Homes: the circles in front of the doors, going in and out, buying, and for administrators the
//! drawing of interiors and what is for sale. `docs/online-housing.md`.
//!
//! The server decides who is where ([`seventh_house::talk`]); the walls are [`crate::house`]'s,
//! the drawing [`seventh_house::edit`]'s, the windows over the picture the page's ([`page`]).

mod calls;
mod draw;
mod faces;
mod jpeg;
pub mod page;
pub mod studio;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use serde_json::Value;
use seventh_house::base64;
use seventh_house::edit::{Editor, Held, Pointer, Size};
use seventh_house::finish;
use seventh_house::page::{Card, Finish, FromPage, HomeForm, Mode, Push as Tells, Said, Saved, Stock, View};
use seventh_house::talk::{self, As, Hello, Home, HomeEdit, Id, Owner, Push, SetAdmin, ShellCard, What, MOST_PHOTO, VOID};
use seventh_house::Plan;
use seventh_proto::phone::Call;

use crate::house::scene::{self, Scene, State};
use crate::natives::{Entity, Game, Shot};
use crate::net::{Outgoing, Shared};
use calls::{Calls, For, Got};
use page::{desk, Desk, Point};

pub(crate) use draw::paint;
#[cfg(test)]
pub(crate) use draw::rings;

/// Feet to the middle of a body.
const BODY_M: f32 = 1.0;
/// In front of a door, or at the way out.
const AT_DOOR_M: f32 = 1.5;
const RING_M: f32 = 1.1;
const SHOW_M: f32 = 45.0;
const KEEP_M: f32 = 60.0;
const MARKS: usize = 8;
const LOOK_EVERY_MS: u64 = 400;
/// How often the body of someone who draws is told again to be unseen and unhurt.
const GUARD_EVERY_MS: u64 = 250;
/// The walls must stand by then; the server waits a minute.
const BUILT_MS: u64 = 45_000;
const RETRY_MS: u64 = 500;
const TRIES: u8 = 8;
const NEAR_M: f32 = 3.0;
/// Held still that long once there: the title takes a moment to know the floor.
const HELD_MS: u64 = 1_500;
/// Under the floor by this much, one fell through it.
const FELL_M: f32 = 4.0;
const FALLS: u8 = 3;
const LEAVE_AGAIN_MS: u64 = 5_000;
const EDITS: u8 = 5;
const EDIT_AGAIN_MS: u64 = 1_500;
/// The prompt has left the picture.
const CLEAR_MS: u64 = 250;
const PHOTO_MS: u64 = 8_000;
const PHOTO_W: usize = 960;
/// Sixteen by nine, between the game's map and the top of the picture.
const PHOTO: crate::photo::Frame = crate::photo::Frame { centre: 0.0, width: 0.72 * 16.0 / 9.0, top: 0.05, bottom: 0.77 };
/// The calls to the bank for the balance: neither the page's of the phone nor the shops'.
const CALL_BALANCE: u32 = 0x7000_0000;
const SIZES_A_FRAME: usize = 3;
const SIZE_AGAIN_MS: u64 = 4_000;

static WISH: AtomicU8 = AtomicU8::new(0);
static ADMIN: AtomicBool = AtomicBool::new(false);
/// A photo is being taken: nothing of ours is drawn.
static SHOOTING: AtomicBool = AtomicBool::new(false);

/// What an administrator asks for from the panel or the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Wish {
    Shells = 1,
    Admins = 2,
}

pub fn wish(w: Wish) {
    WISH.store(w as u8, Ordering::Relaxed);
}

pub fn is_admin() -> bool {
    ADMIN.load(Ordering::Relaxed)
}

pub(crate) fn is_shooting() -> bool {
    SHOOTING.load(Ordering::Relaxed)
}

#[derive(Clone, Debug)]
struct Stay {
    shell: i64,
    rev: i64,
    as_: As,
    plan: Option<Plan>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Out,
    /// The walls are on their way; the player still stands outside.
    Coming { since: u64 },
    Entering { tries: u8, next: u64 },
    Settling { since: u64 },
    In,
}

/// The interior being drawn.
struct Draft {
    id: i64,
    name: String,
    editor: Editor,
    /// What was last sent to be kept.
    sent: Option<Plan>,
}

struct Form {
    home: HomeForm,
    /// Where the administrator stood when it opened, and where its door is.
    here: [f32; 4],
    door: [f32; 4],
    photo: Option<Vec<u8>>,
}

enum Shoot {
    Framing,
    Clearing { at: u64 },
    Waiting { until: u64 },
    Drawing(Receiver<Option<Vec<u8>>>),
}

#[derive(Default)]
pub(crate) struct Homes {
    /// The only one there is: the title's keys go with it.
    pub scene: Option<Scene>,
    calls: Calls,
    /// The last of the server's words that was read.
    heard: u64,
    hello: bool,
    all: Vec<Home>,
    shells: Vec<ShellCard>,
    admins: Vec<talk::Admin>,
    me: String,
    stay: Option<Stay>,
    step: Step,
    falls: u8,
    leave_at: u64,
    /// The last plan fetched, by interior and version.
    kept: Option<(i64, i64, Plan)>,
    draft: Option<Draft>,
    /// The door's circle of each home close by, and the way out's (0).
    marks: HashMap<i64, ([f32; 3], Option<i32>)>,
    look_at: u64,
    card: Option<i64>,
    photos: HashMap<i64, (i64, String)>,
    form: Option<Form>,
    shoot: Option<Shoot>,
    balance: (u32, Option<i64>),
    last: u64,
    point: Option<Point>,
    shown: Option<(u32, usize, Vec<bool>, Option<usize>, Option<usize>)>,
    said: Option<(String, Box<View>)>,
    asked: HashMap<u64, u64>,
    /// Asked for the place to draw in, again when it was too soon.
    edit: (u8, u64),
    held: Option<Entity>,
    guard_at: u64,
    /// The photos of the catalogue's objects.
    studio: studio::Studio,
    /// Who rings where the player is, and until when.
    bells: Vec<(u16, String, u64)>,
    /// The players close by when the card was opened.
    near: Vec<String>,
}

fn near(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

fn xyz(at: [f32; 4]) -> [f32; 3] {
    [at[0], at[1], at[2]]
}

/// Whether the server's place is that of the interiors.
fn is_void(at: [f32; 4]) -> bool {
    near(xyz(at), VOID) < 200.0
}

fn tell(text: &str) {
    crate::shops::tell_player(text);
}

fn url(jpeg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", base64::encode(jpeg))
}

/// Where a door is, in words.
fn whereabouts(at: [f32; 3]) -> String {
    let far = |p: &[f32; 3]| (p[0] - at[0]).hypot(p[1] - at[1]);
    let all = crate::atlas_places::PLACES.iter().flat_map(|(kind, all)| all.iter().map(move |p| (*kind, far(p))));
    match all.min_by(|a, b| a.1.total_cmp(&b.1)) {
        Some((kind, m)) if m < 1_000.0 => format!("{} à {:.0} m", kind.label(), (m / 10.0).ceil() * 10.0),
        _ => "à l'écart de la ville".into(),
    }
}

fn stock() -> Tells {
    let one = |f: &finish::Finish| {
        let p = f.picture();
        Finish::new(f.name, f.kinds, p.side, &p.rgba)
    };
    Tells::Stock(Stock::new(finish::LIST.iter().map(one).collect()))
}

/// The page's message, once it is known to be refused; without one, the chat.
fn refuse(d: &mut Desk, n: u32, why: String) {
    if n != 0 {
        d.answer(n, Err(why));
    } else {
        let mut c = why.chars();
        tell(&format!("{}{}.", c.next().map(char::to_uppercase).into_iter().flatten().collect::<String>(), c.as_str()));
    }
}

impl Homes {
    /// In an interior, as far as the rest of the client can tell.
    #[cfg(test)]
    pub(crate) fn stand_inside(&mut self) {
        self.stay = Some(Stay { shell: 1, rev: 1, as_: As::Visitor, plan: None });
        self.step = Step::In;
    }

    /// The player is where the interiors are: nothing of the world is around them.
    pub fn away(&self) -> bool {
        !matches!(self.step, Step::Out | Step::Coming { .. })
    }

    /// Whether the server's new place for the player is an interior: this goes there, not a trip.
    pub fn takes(&mut self, to: [f32; 4], now: u64) -> bool {
        if !is_void(to) || self.stay.is_none() {
            return false;
        }
        // Said again: the server does not see them there.
        if self.step == Step::In {
            self.step = Step::Entering { tries: 0, next: now };
        }
        true
    }

    /// Where a trip out goes: the doors are given at their ground.
    pub fn outside(&self, to: [f32; 4]) -> [f32; 4] {
        let door = self.all.iter().any(|h| near(xyz(h.door), xyz(to)) < 0.05);
        [to[0], to[1], to[2] + if door { BODY_M } else { 0.0 }, to[3]]
    }

    /// The player no longer is in an interior, or on the way to one. What is being drawn is kept.
    pub fn go_out(&mut self, g: &mut impl Game, ped: Option<Entity>) {
        if self.stay.take().is_none() {
            return;
        }
        self.studio.off(g);
        let was = std::mem::take(&mut self.step);
        // Held still, too, when it was given up half way.
        if self.held.is_some() || was != Step::Out && !matches!(was, Step::Coming { .. }) {
            g.film(None);
            if let Some(ped) = ped.or(self.held) {
                g.freeze(ped, false);
                g.hide_body(ped, false);
                g.spare(ped, false);
            }
        }
        self.held = None;
        self.unmark(g);
        if let Some(s) = &mut self.scene {
            s.clear();
        }
        (self.shown, self.said, self.point, self.falls) = (None, None, None, 0);
        self.bells.clear();
        let mut d = desk();
        (d.overlay, d.busy, d.offer, d.bell) = (None, None, None, None);
        if d.mode() == Mode::Editor {
            d.show(Mode::None);
        }
    }

    fn unmark(&mut self, g: &mut impl Game) {
        for (_, (_, mark)) in self.marks.drain() {
            if let Some(m) = mark {
                g.unmark(m);
            }
        }
    }

    /// The connection is gone, or the character: the server starts again from nothing.
    pub fn lost(&mut self) {
        if !std::mem::take(&mut self.hello) {
            return;
        }
        ADMIN.store(false, Ordering::Relaxed);
        self.all.clear();
        crate::atlas::set_homes(Vec::new());
        let mut d = desk();
        self.studio.lost();
        for then in self.calls.drop_all() {
            if let Some(n) = then.page() {
                d.answer(n, Err("connexion perdue, réessaie dans un instant".into()));
            }
        }
        d.offer = None;
        if d.mode() != Mode::Editor {
            self.shoot = None;
            SHOOTING.store(false, Ordering::Relaxed);
            d.set_aside(false);
            d.show(Mode::None);
        }
    }

    /// To the character menu, or the world went: nobody is anywhere.
    pub fn leave(&mut self, g: &mut impl Game, ped: Option<Entity>) {
        self.go_out(g, ped);
        self.unmark(g);
        self.lost();
    }

    /// The world went away with all that was in it.
    pub fn world_gone(&mut self, g: &mut impl Game) {
        self.marks.clear();
        if self.stay.is_some() {
            self.go_out(g, None);
            self.leave_at = 1;
        }
    }

    /// What the server said since, before its new places for the player are looked at.
    pub fn hear(&mut self, g: &mut impl Game, now: u64, net: &Shared) {
        if net.homes.back().is_none_or(|s| s.0 <= self.heard) {
            return;
        }
        let new: Vec<_> = net.homes.iter().filter(|s| s.0 > self.heard).cloned().collect();
        let mut d = desk();
        for (seq, says) in new {
            self.heard = seq;
            if says.number != 0 {
                if let Some((then, got)) = self.calls.answer(says.number, says.ok, &says.body, now) {
                    self.done(g, now, then, got, &mut d);
                }
            } else if let Ok(push) = serde_json::from_str::<Push>(&says.body) {
                self.pushed(now, push, &mut d);
            }
        }
    }

    fn pushed(&mut self, now: u64, push: Push, d: &mut Desk) {
        match push {
            Push::Homes(all) => {
                self.all = all;
                let icon = |h: &Home| {
                    let whose = match h.owner {
                        Owner::Free => format!("{} (à vendre)", h.name),
                        Owner::Me => format!("{} (chez toi)", h.name),
                        _ if h.key => format!("{} (tu as les clés)", h.name),
                        _ => h.name.clone(),
                    };
                    (xyz(h.door), whose)
                };
                crate::atlas::set_homes(self.all.iter().filter(|h| h.owner != Owner::Other).map(icon).collect());
                if let Some(id) = self.card {
                    self.show_card(id, now, d);
                }
            }
            Push::Admin(on) => {
                ADMIN.store(on, Ordering::Relaxed);
                tell(if on { "Tu es maintenant administrateur : le menu F5 a deux lignes de plus." } else { "Tu n'es plus administrateur." });
                if !on && matches!(d.mode(), Mode::Shells | Mode::HomeEdit | Mode::Admins) {
                    d.show(Mode::None);
                }
            }
            Push::Inside { home, shell, rev, as_ } => {
                tracing::info!("online: homes: going in home {home} as {as_:?}");
                let plan = match (as_, &self.kept, &self.draft) {
                    (As::Editor, _, Some(draft)) => Some(draft.editor.plan().clone()),
                    (As::Editor, _, None) => Some(Plan::default()),
                    (_, Some((id, r, plan)), _) if (*id, *r) == (shell, rev) => Some(plan.clone()),
                    _ => None,
                };
                if plan.is_none() {
                    self.calls.fetch(talk::SHELL_GET, shell, For::Inside { shell }, now);
                }
                self.stay = Some(Stay { shell, rev, as_, plan });
                self.step = Step::Coming { since: now };
                self.falls = 0;
                self.shut(d);
                d.busy = Some(if as_ == As::Editor { "L'atelier se prépare…" } else { "On t'ouvre la porte…" }.into());
            }
            // The place that follows does it.
            Push::Outside { .. } => {}
            Push::Rings { who, name } => {
                self.bells.retain(|b| b.0 != who);
                self.bells.push((who, name, now + talk::RINGS_MS));
            }
            Push::RangOff { who } => self.bells.retain(|b| b.0 != who),
        }
    }

    /// Nothing of the page's is shown any more.
    fn shut(&mut self, d: &mut Desk) {
        (self.card, self.form, self.shoot) = (None, None, None);
        SHOOTING.store(false, Ordering::Relaxed);
        d.set_aside(false);
        d.show(Mode::None);
    }

    fn done(&mut self, g: &mut impl Game, now: u64, then: For, got: Result<Got, String>, d: &mut Desk) {
        if self.studio.got(now, &then, &got) {
            return;
        }
        let got = match got {
            Ok(got) => got,
            Err(why) => return self.failed(now, then, why, d),
        };
        match (then, got) {
            (For::Hello, Got::Said(v)) => {
                let admin = serde_json::from_value::<Hello>(v).is_ok_and(|h| h.admin);
                ADMIN.store(admin, Ordering::Relaxed);
                tracing::info!("online: homes: known{}", if admin { ", as an administrator" } else { "" });
                // Drawing when the connection was lost: back to it.
                if admin && self.draft.is_some() {
                    self.edit = (0, now + 1);
                }
            }
            (For::Shells, Got::Said(v)) => {
                self.shells = serde_json::from_value(v).unwrap_or_default();
                d.push(&Tells::Shells { shells: self.shells.clone() });
                if let Some(f) = &mut self.form {
                    f.home.shells.clone_from(&self.shells);
                    d.push(&Tells::Home { home: f.home.clone() });
                }
            }
            (For::Admins { n }, Got::Said(v)) => {
                self.admins = serde_json::from_value(v).unwrap_or_default();
                d.push(&self.say_admins());
                d.answer(n, Ok(Value::Null));
            }
            (For::Page { n }, Got::Said(_)) => d.answer(n, Ok(Value::Null)),
            (For::Bought { n, home }, Got::Said(_)) => {
                d.answer(n, Ok(Value::Null));
                self.balance.1 = None;
                let name = self.home(home).map_or(String::new(), |h| h.name.clone());
                tell(&format!("{name} est à toi. Reviens devant sa porte quand tu veux."));
            }
            (For::Rang { n }, Got::Said(_)) => {
                d.answer(n, Ok(Value::Null));
                self.shut(d);
                tell("Tu as sonné. Reste devant la porte : on t'ouvre, ou pas.");
            }
            (For::HomeKept { n }, Got::Said(v)) => {
                d.answer(n, Ok(Value::Null));
                let id = serde_json::from_value::<Id>(v).map_or(0, |i| i.id);
                let photo = self.form.take().and_then(|f| f.photo);
                if let Some(photo) = photo.filter(|_| id != 0) {
                    self.calls.put(What::Photo { home: id }, photo, For::PhotoKept { n: 0 }, now);
                }
                d.show(Mode::None);
                tell("Logement enregistré : son cercle est devant la porte.");
            }
            (For::HomeGone { n }, Got::Said(_)) => {
                d.answer(n, Ok(Value::Null));
                self.shut(d);
                tell("Logement supprimé.");
            }
            (For::ShellGone { n }, Got::Said(_)) => {
                d.answer(n, Ok(Value::Null));
                self.calls.ask(talk::SHELLS, &(), For::Shells, now);
            }
            (For::Edit | For::Leave, _) => self.edit = (0, 0),
            (For::Inside { shell }, Got::File { id, rev, data }) => match Plan::read(&data) {
                Ok(plan) => {
                    self.kept = Some((id, rev, plan.clone()));
                    if let Some(s) = self.stay.as_mut().filter(|s| s.shell == shell && s.as_ != As::Editor) {
                        (s.rev, s.plan) = (rev, Some(plan));
                    }
                }
                Err(why) => self.failed(now, For::Inside { shell }, why, d),
            },
            (For::Open { n }, Got::File { id, data, .. }) => match Plan::read(&data) {
                Ok(plan) => {
                    let name = self.shells.iter().find(|s| s.id == id).map_or(String::new(), |s| s.name.clone());
                    self.draw(g, now, id, name, plan);
                    d.answer(n, Ok(Value::Null));
                }
                Err(why) => d.answer(n, Err(why)),
            },
            (For::Rename { n, name }, Got::File { id, data, .. }) => {
                self.calls.put(What::Shell { id, name }, data, For::Renamed { n }, now);
            }
            (For::Renamed { n }, Got::Kept(_)) => {
                d.answer(n, Ok(Value::Null));
                self.calls.ask(talk::SHELLS, &(), For::Shells, now);
            }
            (For::Photo { home }, Got::File { rev, data, .. }) => {
                let photo = url(&data);
                self.photos.insert(home, (rev, photo.clone()));
                d.push(&Tells::Photo { home, photo: Some(photo) });
            }
            (For::Saved { n, name }, Got::Kept(id)) => {
                if let Some(draft) = &mut self.draft {
                    (draft.id, draft.name) = (id, name.clone());
                    if let Some(plan) = draft.sent.take() {
                        draft.editor.kept(plan);
                    }
                }
                self.said = None;
                d.answer(n, serde_json::to_value(Saved { id, name }).map_err(|e| e.to_string()));
            }
            (For::PhotoKept { .. }, Got::Kept(_)) => tell("La photo du logement est en ligne."),
            (then, _) => self.failed(now, then, "réponse illisible du serveur".into(), d),
        }
    }

    fn failed(&mut self, now: u64, then: For, why: String, d: &mut Desk) {
        tracing::warn!("online: homes: {then:?}: {why}");
        match then {
            For::Hello => self.hello = false,
            For::Inside { .. } => {
                tell(&format!("Impossible d'entrer : {why}."));
                self.leave_at = now;
            }
            For::Leave => self.leave_at = now + LEAVE_AGAIN_MS,
            For::Photo { .. } => {}
            // Just arrived, the server may not know yet where they are.
            For::Edit if self.edit.0 < EDITS => self.edit = (self.edit.0 + 1, now + EDIT_AGAIN_MS),
            For::Edit => {
                self.edit = (0, 0);
                refuse(d, 0, why);
            }
            For::Shells => d.push(&Tells::Told { text: why, good: false }),
            then => refuse(d, then.page().unwrap_or(0), why),
        }
    }

    fn home(&self, id: i64) -> Option<&Home> {
        self.all.iter().find(|h| h.id == id)
    }

    fn say_admins(&self) -> Tells {
        let me = self.admins.iter().find(|a| a.playing.as_ref() == Some(&self.me)).map_or(String::new(), |a| a.login.clone());
        Tells::Admins { me, admins: self.admins.clone() }
    }

    /// Goes to draw this one.
    fn draw(&mut self, g: &mut impl Game, now: u64, id: i64, name: String, plan: Plan) {
        self.draft = Some(Draft { id, name, editor: Editor::new(plan), sent: None });
        (self.shown, self.said, self.point) = (None, None, None);
        let drawing = self.stay.as_ref().is_some_and(|s| s.as_ == As::Editor);
        if drawing {
            g.film(None);
        } else {
            self.edit = (0, now);
        }
    }

    fn show_card(&mut self, id: i64, now: u64, d: &mut Desk) {
        let Some(h) = self.home(id).cloned() else {
            self.card = None;
            return d.show(Mode::None);
        };
        self.card = Some(id);
        d.push(&Tells::Card {
            card: Card {
                id,
                name: h.name,
                about: h.about,
                price: h.price,
                place: whereabouts(xyz(h.door)),
                owner: h.owner,
                bank: self.balance.1.unwrap_or(0),
                cash: d.cash,
                admin: is_admin(),
                key: h.key,
                near: if h.owner == Owner::Me { self.near.clone() } else { Vec::new() },
                keys: h.keys,
            },
        });
        self.show_photo(id, h.photo, now, d);
        if d.mode() != Mode::HomeEdit {
            d.show(Mode::Card);
        }
    }

    fn show_photo(&mut self, home: i64, rev: i64, now: u64, d: &mut Desk) {
        match self.photos.get(&home) {
            Some((r, photo)) if *r == rev => d.push(&Tells::Photo { home, photo: Some(photo.clone()) }),
            _ if rev != 0 => self.calls.fetch(talk::PHOTO_GET, home, For::Photo { home }, now),
            _ => {}
        }
    }

    // ---- one frame -----------------------------------------------------------------------------

    /// One frame. `online`: in the world with the server there; else only what stands goes on.
    pub fn frame(&mut self, g: &mut impl Game, now: u64, ped: Entity, net: &Shared, online: bool, out: &mut Vec<Outgoing>) {
        let seconds = now.saturating_sub(std::mem::replace(&mut self.last, now)).min(100) as f32 / 1_000.0;
        let guard = &mut desk();
        let d: &mut Desk = guard;
        if online {
            if !std::mem::replace(&mut self.hello, true) {
                self.me = net.playing.as_ref().map_or(String::new(), |c| c.name.clone());
                self.calls.ask(talk::HELLO, &(), For::Hello, now);
            }
            for (then, got) in self.calls.step(now) {
                self.done(g, now, then, got, d);
            }
        }
        for said in d.take_said() {
            self.page_said(g, now, ped, said, d);
        }
        self.studio.hear(d);
        let acted = d.take_act();
        if let Some(s) = &mut self.scene {
            s.tick(now, g);
        }
        match self.step {
            Step::Out if online => {
                self.wishes(now, d);
                self.doors(g, now, ped, acted, net, d);
            }
            Step::Out => {}
            _ => self.inside(g, now, ped, seconds, acted, d),
        }
        if self.away() {
            crate::house::stay_in();
        }
        self.at_bell(now, online, d);
        if online && is_admin() {
            self.studio.share(now, &mut self.calls);
        }
        if self.leave_at != 0 && now >= self.leave_at && online {
            self.leave_at = 0;
            if !self.calls.waits(&For::Leave) {
                self.calls.ask(talk::LEAVE, &(), For::Leave, now);
            }
        }
        if online {
            out.extend(self.calls.take().into_iter().map(Outgoing::Home));
        }
        if self.edit.1 != 0 && now >= self.edit.1 && online && !self.calls.waits(&For::Edit) {
            self.edit.1 = 0;
            self.calls.ask(talk::EDIT, &(), For::Edit, now);
            out.extend(self.calls.take().into_iter().map(Outgoing::Home));
        }
        if d.want_balance && online {
            d.want_balance = false;
            self.balance.0 = self.balance.0.wrapping_add(1) % 0x1000_0000;
            out.push(Outgoing::Call(Call { number: CALL_BALANCE + self.balance.0, route: "bank".into(), body: "{}".into() }));
        }
    }

    /// Who rings, one after the other, and what the player answers.
    fn at_bell(&mut self, now: u64, online: bool, d: &mut Desk) {
        let answer = d.take_answer();
        self.bells.retain(|b| now < b.2);
        if let (Some(open), true, Some(&(who, ..))) = (answer, online, self.bells.first()) {
            self.bells.remove(0);
            self.calls.ask(talk::ANSWER, &talk::Answer { who, open }, For::Page { n: 0 }, now);
        }
        d.bell = self.bells.first().map(|b| b.1.clone());
    }

    fn wishes(&mut self, now: u64, d: &mut Desk) {
        let asked = WISH.swap(0, Ordering::Relaxed);
        let Some(w) = [Wish::Shells, Wish::Admins].into_iter().find(|w| *w as u8 == asked) else { return };
        if !is_admin() {
            return tell("Réservé aux administrateurs.");
        }
        if d.dead {
            return tell("L'éditeur ne peut pas s'ouvrir : sa page manque ou n'a pas démarré.");
        }
        match w {
            Wish::Shells => self.list(now, d),
            Wish::Admins => self.list_admins(0, now, d),
        }
    }

    fn list(&mut self, now: u64, d: &mut Desk) {
        self.calls.ask(talk::SHELLS, &(), For::Shells, now);
        d.push(&Tells::Shells { shells: self.shells.clone() });
        d.show(Mode::Shells);
    }

    fn list_admins(&mut self, n: u32, now: u64, d: &mut Desk) {
        self.calls.ask(talk::ADMINS, &(), For::Admins { n }, now);
        d.show(Mode::Admins);
    }

    /// Outside: the circles in front of the doors, and what the key does in one.
    fn doors(&mut self, g: &mut impl Game, now: u64, ped: Entity, acted: bool, net: &Shared, d: &mut Desk) {
        if self.balance.1.is_none() || d.mode() == Mode::Card {
            let mine = net.teller.iter().rfind(|s| s.number == CALL_BALANCE + self.balance.0 && s.ok);
            let has = mine.and_then(|s| serde_json::from_str::<Value>(&s.body).ok()).and_then(|b| b["money"].as_i64());
            if has.is_some() && has != self.balance.1 {
                self.balance.1 = has;
                if let Some(id) = self.card {
                    self.show_card(id, now, d);
                }
            }
        }
        if self.shoot.is_some() {
            return self.photograph(now, acted, d);
        }
        if self.all.is_empty() && self.marks.is_empty() {
            d.offer = None;
            return;
        }
        let Some(pos) = g.coords(ped) else { return };
        if now >= self.look_at {
            self.look_at = now + LOOK_EVERY_MS;
            let doors: Vec<(i64, [f32; 3])> = self.all.iter().map(|h| (h.id, xyz(h.door))).collect();
            self.circles(g, pos, &doors);
        }
        let feet = [pos[0], pos[1], pos[2] - BODY_M];
        let at = |h: &&Home| (h.door[0] - feet[0]).hypot(h.door[1] - feet[1]) < AT_DOOR_M && (h.door[2] - feet[2]).abs() < 2.0;
        let here = self.all.iter().find(at).map(|h| (h.id, h.name.clone(), h.owner));
        let Some((id, name, owner)) = here.filter(|_| d.mode() == Mode::None && g.vehicle_of(ped).is_none()) else {
            d.offer = None;
            return;
        };
        d.offer = Some(if owner == Owner::Free { format!("{name}, à vendre") } else { name });
        // It is there when the key is pressed.
        d.wanted = true;
        if !acted {
            return;
        }
        if d.dead {
            // Without the page one can still go home.
            return match owner {
                Owner::Me | Owner::Friend => self.calls.ask(talk::ENTER, &Id { id }, For::Page { n: 0 }, now),
                Owner::Other => self.calls.ask(talk::RING, &Id { id }, For::Rang { n: 0 }, now),
                _ => tell("La fiche du logement ne peut pas s'ouvrir : sa page manque ou n'a pas démarré."),
            };
        }
        d.offer = None;
        d.cash = g.money().unwrap_or(0);
        d.want_balance = true;
        self.near = crate::hub::near_by(net, Some(pos)).into_iter().map(|n| n.1).collect();
        self.show_card(id, now, d);
    }

    fn circles(&mut self, g: &mut impl Game, pos: [f32; 3], doors: &[(i64, [f32; 3])]) {
        let gone: Vec<i64> = self
            .marks
            .iter()
            .filter(|(id, (at, _))| near(*at, pos) > KEEP_M || !doors.iter().any(|(i, a)| i == *id && a == at))
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            if let Some((_, Some(mark))) = self.marks.remove(&id) {
                g.unmark(mark);
            }
        }
        let new = doors.iter().find(|(id, at)| near(*at, pos) < SHOW_M && !self.marks.contains_key(id));
        if let Some((id, at)) = new.filter(|_| self.marks.len() < MARKS) {
            let mark = g.mark(*at, RING_M);
            self.marks.insert(*id, (*at, mark));
        }
    }

    /// The photo of a home: the player frames it, the picture is taken without anything of ours.
    fn photograph(&mut self, now: u64, acted: bool, d: &mut Desk) {
        let path = || -> PathBuf { std::env::temp_dir().join(format!("7th-home-{}.rgb", std::process::id())) };
        let next = match self.shoot.take() {
            Some(Shoot::Framing) if acted => {
                d.offer = None;
                SHOOTING.store(true, Ordering::Relaxed);
                Some(Shoot::Clearing { at: now + CLEAR_MS })
            }
            Some(Shoot::Framing) => {
                d.offer = Some("Prendre la photo".into());
                Some(Shoot::Framing)
            }
            Some(Shoot::Clearing { at }) if now >= at => {
                let _ = std::fs::remove_file(path());
                if crate::photo::take_as(&path(), PHOTO, PHOTO_W) {
                    Some(Shoot::Waiting { until: now + PHOTO_MS })
                } else if now >= at + PHOTO_MS {
                    None
                } else {
                    Some(Shoot::Clearing { at })
                }
            }
            Some(Shoot::Waiting { until }) => match std::fs::read(path()) {
                Ok(raw) => {
                    SHOOTING.store(false, Ordering::Relaxed);
                    let _ = std::fs::remove_file(path());
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(developed(&raw));
                    });
                    Some(Shoot::Drawing(rx))
                }
                Err(_) if now >= until => None,
                Err(_) => Some(Shoot::Waiting { until }),
            },
            Some(Shoot::Drawing(rx)) => match rx.try_recv() {
                Ok(photo) => {
                    let home = self.form.as_ref().map_or(0, |f| f.home.id);
                    d.push(&Tells::Photo { home, photo: photo.as_deref().map(url) });
                    d.set_aside(false);
                    if let (Some(f), Some(photo)) = (&mut self.form, photo) {
                        f.photo = Some(photo);
                    }
                    return;
                }
                Err(TryRecvError::Empty) => Some(Shoot::Drawing(rx)),
                Err(TryRecvError::Disconnected) => None,
            },
            other => other,
        };
        if next.is_none() {
            tracing::warn!("online: homes: the photo did not come");
            SHOOTING.store(false, Ordering::Relaxed);
            d.offer = None;
            d.push(&Tells::Photo { home: 0, photo: None });
            d.set_aside(false);
        }
        self.shoot = next;
    }

    /// In an interior, or on the way there.
    #[allow(clippy::too_many_arguments)]
    fn inside(&mut self, g: &mut impl Game, now: u64, ped: Entity, seconds: f32, acted: bool, d: &mut Desk) {
        let Some(stay) = &self.stay else { return };
        let drawing = stay.as_ == As::Editor;
        let Some(plan) = stay.plan.clone() else {
            if let Step::Coming { since } = self.step
                && now.saturating_sub(since) >= BUILT_MS
            {
                self.give_up("son intérieur n'arrive pas", now, d);
            }
            return;
        };
        let (floor, facing) = scene::entry(&plan, VOID);
        let spot = [floor[0], floor[1], floor[2] + BODY_M];
        let pos = g.coords(ped);
        match self.step {
            Step::Out => {}
            Step::Coming { since } => {
                let scene = self.scene.get_or_insert_with(Scene::new);
                if let Err(why) = scene.supported() {
                    return self.give_up(&why, now, d);
                }
                if !drawing {
                    scene.show(&plan, VOID);
                } else if let Some(draft) = &self.draft {
                    let e = &draft.editor;
                    let open = scene::View { storey: Some(e.storey()), down: e.down().to_vec(), open: true, ..Default::default() };
                    scene.show_as(draft.editor.plan(), VOID, &open);
                }
                match scene.state() {
                    // It says so only once it has tried enough.
                    State::Failed(why) => self.give_up(&format!("les murs n'ont pas pu être faits ({why})"), now, d),
                    State::Ready => {
                        tracing::info!("online: homes: built in {} ms: the player goes in", now.saturating_sub(since));
                        // What is around the door stays there.
                        self.unmark(g);
                        self.step = Step::Entering { tries: 0, next: now };
                    }
                    _ if now.saturating_sub(since) >= BUILT_MS => self.give_up("les murs n'arrivent pas", now, d),
                    _ => {}
                }
            }
            Step::Entering { tries, next } => {
                self.hold(g, now, ped, drawing);
                if tries > 0 && pos.is_some_and(|p| near(p, spot) <= NEAR_M) {
                    self.step = if drawing { Step::In } else { Step::Settling { since: now } };
                    if drawing {
                        self.begin_drawing(d);
                    }
                } else if now >= next && tries >= TRIES {
                    self.give_up("impossible de t'y déplacer", now, d);
                } else if now >= next {
                    g.set_coords_no_offset(ped, spot);
                    g.set_heading(ped, facing);
                    self.step = Step::Entering { tries: tries + 1, next: now + RETRY_MS };
                }
            }
            Step::Settling { since } => {
                self.hold(g, now, ped, false);
                let stands = self.scene.as_ref().is_some_and(Scene::stands);
                if now.saturating_sub(since) >= HELD_MS && stands {
                    g.freeze(ped, false);
                    self.held = None;
                    d.busy = None;
                    self.step = Step::In;
                } else if now.saturating_sub(since) >= 10 * HELD_MS {
                    self.give_up("les murs n'ont pas tenu", now, d);
                }
            }
            Step::In if drawing => {
                self.hold(g, now, ped, true);
                self.drawing(g, now, seconds, d);
            }
            Step::In => {
                let Some(pos) = pos else { return };
                let fell = pos[2] < VOID[2] - FELL_M && (pos[0] - spot[0]).hypot(pos[1] - spot[1]) < 60.0;
                if fell {
                    self.falls += 1;
                    tracing::warn!("online: homes: the player fell through the floor ({} of {FALLS})", self.falls);
                    if self.falls >= FALLS {
                        return self.give_up("le sol ne tient pas", now, d);
                    }
                    self.step = Step::Entering { tries: 0, next: now };
                    return;
                }
                if now >= self.look_at {
                    self.look_at = now + LOOK_EVERY_MS;
                    self.circles(g, pos, &[(0, floor)]);
                }
                let out = (pos[0] - floor[0]).hypot(pos[1] - floor[1]) < AT_DOOR_M && (pos[2] - spot[2]).abs() < 1.5;
                d.offer = (out && !self.calls.waits(&For::Leave)).then(|| "Sortir".to_string());
                if acted && out {
                    self.leave_at = now;
                }
            }
        }
    }

    /// Still, and while drawing unseen and out of harm's way: said again now and then, for other
    /// parts of the client and the game itself undo it, and at once when the body is another one.
    fn hold(&mut self, g: &mut impl Game, now: u64, ped: Entity, hide: bool) {
        if self.held == Some(ped) && (!hide || now < self.guard_at) {
            return;
        }
        self.held = Some(ped);
        self.guard_at = now + GUARD_EVERY_MS;
        g.freeze(ped, true);
        if hide {
            g.hide_body(ped, true);
            g.spare(ped, true);
        }
    }

    fn give_up(&mut self, why: &str, now: u64, d: &mut Desk) {
        tracing::warn!("online: homes: the interior is left: {why}");
        tell(&format!("Retour devant la porte : {why}."));
        d.busy = None;
        if self.leave_at == 0 && !self.calls.waits(&For::Leave) {
            self.leave_at = now;
        }
        // Nothing more until the server brings them back.
        if let Some(s) = &mut self.stay {
            s.plan = None;
        }
        if self.stay.as_ref().is_some_and(|s| s.as_ == As::Editor) {
            self.draft = None;
        }
        self.step = Step::Coming { since: now };
    }

    // ---- drawing -------------------------------------------------------------------------------

    fn begin_drawing(&mut self, d: &mut Desk) {
        d.busy = None;
        let draft = self.draft.get_or_insert_with(|| Draft { id: 0, name: String::new(), editor: Editor::new(Plan::default()), sent: None });
        self.said = None;
        d.push(&Tells::Editor { name: draft.name.clone(), view: Box::new(draft.editor.view()) });
        self.studio.open(d);
        d.show(Mode::Editor);
    }

    fn drawing(&mut self, g: &mut impl Game, now: u64, seconds: f32, d: &mut Desk) {
        if d.dead {
            self.studio.off(g);
            return self.give_up("la page de l'éditeur s'est arrêtée", now, d);
        }
        let Some(draft) = &mut self.draft else { return };
        if d.mode() != Mode::Editor {
            d.show(Mode::Editor);
        }
        let Some(scene) = &mut self.scene else { return };
        let photographs = self.studio.frame(g, now, page::aspect(), scene, d);
        if photographs == studio::Has::All {
            self.shown = None;
            return;
        }
        let e = &mut draft.editor;
        let hands = d.take_hands();
        for (key, mods) in hands.keys {
            if !e.key(key, mods) && key == crate::menu::vk::ESCAPE {
                d.push(&Tells::Leaving {});
            }
        }
        e.step(seconds, &hands.held, hands.mods);
        let aspect = page::aspect();
        // Where the pointer rests is under another thing once the camera moved.
        let points = if hands.points.is_empty() { self.point.into_iter().collect() } else { hands.points };
        for (i, p) in points.iter().enumerate() {
            let last = i + 1 == points.len();
            e.pointer(Pointer {
                ray: (!p.off).then(|| e.camera.ray(p.at.0, p.at.1, aspect)),
                at: [p.at.0 * aspect, p.at.1],
                left: p.left,
                right: p.right,
                middle: p.middle,
                wheel: if last { hands.wheel } else { 0 },
                mods: hands.mods,
            });
        }
        self.point = points.last().copied().or(self.point);

        let pose = e.camera.pose();
        let own = Shot { pos: pose.at, pitch: pose.pitch, yaw: pose.yaw };
        g.film(Some(if let studio::Has::Picture(from) = photographs { from } else { own }));
        let mut overlay = e.overlay();

        // What is in hand is of the storey one is on, and its height is from that floor.
        let on = e.storey();
        let base = [0, 0, e.plan().base(on)];
        let (mut item, mut lamp) = (None, None);
        match e.in_hand().map(|h| h.what) {
            Some(Held::Item { index, item: i }) => {
                item = index;
                let at = std::array::from_fn(|k| VOID[k] + (i.at[k] + base[k]) as f32 / 100.0);
                scene.ghost(i.model, at, i.turn as f32);
                scene.ghost_light(None);
            }
            Some(Held::Light { index, light }) => {
                lamp = index;
                scene.ghost(0, VOID, 0.0);
                scene.ghost_light(Some(light));
            }
            _ => {
                scene.ghost(0, VOID, 0.0);
                scene.ghost_light(None);
            }
        }
        let shown = (e.rev(), on, e.down().to_vec(), item, lamp);
        if self.shown.as_ref() != Some(&shown) {
            let mut plan = e.plan().clone();
            if let (Some(l), Some(mut floor)) = (lamp, plan.storey(on))
                && l < floor.lights.len()
            {
                floor.lights.remove(l);
                plan.put(on, floor);
            }
            scene.show_as(&plan, VOID, &scene::View { storey: Some(on), down: shown.2.clone(), open: true, hidden: item, ..Default::default() });
            self.shown = Some(shown);
        }
        // What is pulled is seen as if it were let go now, by the walls themselves or over them.
        scene.work_light(e.is_lit());
        let pulled = e.draft();
        scene.live(pulled, VOID, &scene::View { storey: Some(on), down: e.down().to_vec(), open: true, hidden: item, ..Default::default() });
        if let Some(new) = pulled.filter(|_| !scene.follows())
            && let (Some(floor), Some(new)) = (e.plan().storey(on), new.storey(on))
        {
            faces::moving(&floor, e.down(), &new, f64::from(base[2]), e.camera.eye(), &mut overlay);
        }
        d.overlay = (photographs == studio::Has::Nothing).then(|| Arc::new(overlay));

        let due: Vec<u64> = e.unknown().into_iter().filter(|m| self.asked.get(m).is_none_or(|at| now >= *at)).take(SIZES_A_FRAME).collect();
        for model in due {
            self.asked.insert(model, now + SIZE_AGAIN_MS);
            if let Some((low, high)) = scene.item_size(g, model) {
                let cm = |v: f32| (v * 100.0).round() as i32;
                e.learn(model, Size { min: low.map(cm), max: high.map(cm) });
            }
        }

        let view = Box::new(e.view());
        if self.said.as_ref().is_none_or(|(n, v)| *n != draft.name || *v != view) {
            d.push(&Tells::Editor { name: draft.name.clone(), view: view.clone() });
            self.said = Some((draft.name.clone(), view));
        }
    }

    // ---- the page ------------------------------------------------------------------------------

    fn page_said(&mut self, g: &mut impl Game, now: u64, ped: Entity, said: Said, d: &mut Desk) {
        let n = said.n;
        match said.what {
            FromPage::Ready {} => self.say_all(now, d),
            FromPage::Areas { .. } | FromPage::Wrong { .. } => {}
            FromPage::Close {} => {
                if d.mode() != Mode::Editor {
                    self.shut(d);
                }
            }
            FromPage::Do(what) => {
                if let Some(draft) = self.draft.as_mut().filter(|_| !self.studio.is_on()) {
                    draft.editor.command(what);
                }
            }
            FromPage::Save { name } => {
                let Some(draft) = &mut self.draft else { return d.answer(n, Err("rien à enregistrer".into())) };
                if !self.hello {
                    return d.answer(n, Err("le serveur ne répond pas : ton dessin reste ici, réessaie dans un instant".into()));
                }
                let plan = draft.editor.plan().clone();
                if let Some(why) = draft.editor.unfinished().or_else(|| plan.check().err()) {
                    return d.answer(n, Err(why));
                }
                let name = name.trim().to_string();
                self.calls.put(What::Shell { id: draft.id, name: name.clone() }, plan.write(), For::Saved { n, name }, now);
                draft.sent = Some(plan);
            }
            FromPage::Pictures { keys } => self.studio.ask(keys, d),
            FromPage::Studio { on: false } => self.studio.stop(g, now),
            FromPage::Studio { on: true } => {
                if let (Step::In, Mode::Editor, Some(scene)) = (self.step, d.mode(), &mut self.scene) {
                    self.studio.start(now, scene, d);
                }
            }
            FromPage::Leave {} => {
                self.studio.off(g);
                self.draft = None;
                d.overlay = None;
                d.show(Mode::None);
                self.leave_at = now;
                // Nothing to draw on until the server brings them back.
                if let Some(s) = &mut self.stay {
                    s.plan = None;
                }
            }
            FromPage::Shells {} => self.list(now, d),
            FromPage::Admins {} => self.list_admins(n, now, d),
            FromPage::ShellNew {} => {
                self.draw(g, now, 0, String::new(), Plan::default());
                d.answer(n, Ok(Value::Null));
            }
            FromPage::ShellOpen { id } => self.calls.fetch(talk::SHELL_GET, id, For::Open { n }, now),
            FromPage::ShellRename { id, name } => self.calls.fetch(talk::SHELL_GET, id, For::Rename { n, name }, now),
            FromPage::ShellDelete { id } => self.calls.ask(talk::SHELL_DELETE, &Id { id }, For::ShellGone { n }, now),
            FromPage::ShellPlace { id } => match self.here(g, ped) {
                Ok(here) => {
                    let place = whereabouts(xyz(here));
                    let shells = self.shells.clone();
                    let home = HomeForm { id: 0, shell: id, name: String::new(), about: String::new(), price: 0, place, owned: false, shells };
                    self.show_form(Form { home, here, door: here, photo: None }, d);
                    d.answer(n, Ok(Value::Null));
                }
                Err(why) => d.answer(n, Err(why)),
            },
            FromPage::HomeEdit { id } => {
                let Some(h) = self.home(id).cloned() else { return };
                let here = self.here(g, ped).unwrap_or(h.door);
                let home = HomeForm {
                    id,
                    shell: h.shell,
                    name: h.name,
                    about: h.about,
                    price: h.price,
                    place: whereabouts(xyz(h.door)),
                    owned: h.owner != Owner::Free,
                    shells: self.shells.clone(),
                };
                self.show_form(Form { home, here, door: h.door, photo: None }, d);
                self.show_photo(id, h.photo, now, d);
                self.calls.ask(talk::SHELLS, &(), For::Shells, now);
            }
            FromPage::HomePhoto {} => {
                self.shoot = Some(Shoot::Framing);
                d.set_aside(true);
                d.answer(n, Ok(Value::Null));
            }
            FromPage::HomeSave { id, shell, name, about, price, here } => {
                let Some(f) = &self.form else { return d.answer(n, Err("ouvre le formulaire de nouveau".into())) };
                let door = if here || id == 0 { f.here } else { f.door };
                let edit = HomeEdit { id, shell, door, name, about, price };
                self.calls.ask(talk::HOME_PUT, &edit, For::HomeKept { n }, now);
            }
            FromPage::HomeDelete { id } => self.calls.ask(talk::HOME_DELETE, &Id { id }, For::HomeGone { n }, now),
            FromPage::HomeVisit { id } => self.calls.ask(talk::VISIT, &Id { id }, For::Page { n }, now),
            FromPage::HomeEnter { id } => self.calls.ask(talk::ENTER, &Id { id }, For::Page { n }, now),
            FromPage::HomeBuy { id, card } => {
                self.calls.ask(talk::BUY, &talk::Buy { home: id, card }, For::Bought { n, home: id }, now);
            }
            FromPage::HomeRing { id } => self.calls.ask(talk::RING, &Id { id }, For::Rang { n }, now),
            FromPage::HomeKey { id, who, give } => {
                let route = if give { talk::KEY_GIVE } else { talk::KEY_TAKE };
                self.calls.ask(route, &talk::Key { home: id, who }, For::Page { n }, now);
            }
            FromPage::AdminSet { who, on } => self.calls.ask(talk::ADMIN_SET, &SetAdmin { who, on }, For::Admins { n }, now),
        }
    }

    fn show_form(&mut self, form: Form, d: &mut Desk) {
        d.push(&Tells::Home { home: form.home.clone() });
        self.card = None;
        self.form = Some(form);
        d.show(Mode::HomeEdit);
    }

    /// Where the player stands, on the ground, and the way one comes out: facing them.
    fn here(&self, g: &mut impl Game, ped: Entity) -> Result<[f32; 4], String> {
        if self.stay.is_some() {
            return Err("sors d'abord de l'intérieur".into());
        }
        if g.vehicle_of(ped).is_some() {
            return Err("descends d'abord de ton véhicule".into());
        }
        let at = g.coords(ped).ok_or("attends d'être arrivé")?;
        let ground = g.ground(at).filter(|z| (at[2] - z - BODY_M).abs() < 1.5).unwrap_or(at[2] - BODY_M);
        // One looks at the door while placing it, and leaves with one's back to it.
        let away = g.heading(ped).unwrap_or(0.0) + std::f32::consts::PI;
        Ok([at[0], at[1], ground, (away + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI])
    }

    /// The page is there, for the first time or again: all it needs.
    fn say_all(&mut self, now: u64, d: &mut Desk) {
        d.push(&stock());
        d.push(&Tells::Shells { shells: self.shells.clone() });
        if d.mode() == Mode::Admins {
            d.push(&self.say_admins());
        }
        if let Some(f) = &self.form {
            d.push(&Tells::Home { home: f.home.clone() });
        }
        self.studio.say_all(d);
        self.said = None;
        let mode = d.mode();
        d.push(&Tells::Mode { mode });
        if let Some(id) = self.card {
            self.show_card(id, now, d);
        }
    }
}

/// The picture the engine left: its width and height, then three bytes a pixel.
fn developed(raw: &[u8]) -> Option<Vec<u8>> {
    let n = |at: usize| Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?) as usize);
    jpeg::within(raw.get(8..)?, n(0)?, n(4)?, MOST_PHOTO)
}

#[cfg(test)]
mod tests;
