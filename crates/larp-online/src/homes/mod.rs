//! Homes: the circles in front of the doors, going in and out, buying, and for administrators the
//! drawing of interiors and what is for sale. `docs/online-housing.md`.
//!
//! The server decides who is where ([`seventh_house::talk`]); the walls are [`crate::house`]'s,
//! the drawing [`seventh_house::edit`]'s, the windows over the picture the page's ([`page`]).

mod act;
mod arena;
mod bay;
mod calls;
mod doors;
mod drops;
mod things;
pub(crate) mod draw;
mod faces;
pub(crate) mod garage;
mod locks;
mod ladder;
mod laid;
mod loot;
pub(crate) mod guards;
mod jpeg;
mod manage;
pub mod page;
mod site;
mod stands;
mod stash;
mod fridge;
mod census;
pub mod studio;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use serde_json::Value;
use seventh_house::act::Does;
use seventh_house::base64;
use seventh_house::block::{bay_of, BlockSays};
use seventh_house::edit::{Editor, Held, Pointer, Size};
use seventh_house::finish;
use seventh_house::heist::{self, Arena};
use seventh_house::race::{self, Track};
use seventh_house::page::{BaySays, Card, Finish, FromPage, HomeForm, Mode, Push as Tells, Said, Saved, Stock, View};
use seventh_house::talk::{self, As, Hello, Home, HomeEdit, Id, Knows, Owner, Push, Resident, SetAdmin, ShellCard, What, MOST_PHOTO, VOID};
use seventh_house::Plan;
use seventh_proto::phone::Call;

use crate::house::scene::{self, Scene, State};
use crate::natives::{Entity, Game, Shot};
use crate::atlas::{Kind, Whose};
use crate::net::{Outgoing, Shared};
use crate::rings::{self, By};
use calls::{Calls, For, Got};
use page::{desk, Desk, Point};

pub(crate) use draw::paint;
pub(crate) use laid::wish as lay_bag;
pub(crate) use census::{keys as census_keys, paint as paint_census};
pub(crate) use studio::{Sort, ask_cars, ask_good, cars_keys, cars_left, goods_keys, goods_left, paint_cars, paint_goods};
#[cfg(test)]
pub(crate) use draw::rings;

/// Feet to the middle of a body.
const BODY_M: f32 = 1.0;
/// In front of a door, or at the way out.
const AT_DOOR_M: f32 = 1.5;
const RING_M: f32 = 0.9;
const SHOW_M: f32 = 45.0;
const MARKS: usize = 8;
const LOOK_EVERY_MS: u64 = 400;
/// How often the body of someone who draws is told again to be unseen and unhurt.
const GUARD_EVERY_MS: u64 = 250;
/// The walls must stand by then; the server waits a minute.
const BUILT_MS: u64 = 45_000;
/// Errors of the editor's own mended in one drawing.
const MOST_FALLS: u32 = 10;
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

#[cfg(not(test))]
static WISH: AtomicU8 = AtomicU8::new(0);
// Each test has its own.
#[cfg(test)]
thread_local!(static WISH: AtomicU8 = const { AtomicU8::new(0) });

fn wished(w: u8) -> u8 {
    #[cfg(not(test))]
    return WISH.swap(w, Ordering::Relaxed);
    #[cfg(test)]
    WISH.with(|k| k.swap(w, Ordering::Relaxed))
}
static ADMIN: AtomicBool = AtomicBool::new(false);
/// A photo is being taken: nothing of ours is drawn.
static SHOOTING: AtomicBool = AtomicBool::new(false);

/// What an administrator asks for from the panel or the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Wish {
    Shells = 1,
    Admins = 2,
    /// A base drawn from above, in the world: its grounds, its door and its garage.
    Bases = 3,
    /// The maps of the activities, drawn from above too.
    Arenas = 4,
    /// The photos of the dealer's vehicles, in the white room.
    Cars = 5,
    /// Those of what the shops sell: the weapons and the articles, and the clothes.
    Goods = 6,
    Clothes = 7,
    /// The drop points of the deliveries, all placed in one view.
    Drops = 8,
    /// What lies around Jason and Lucia.
    Things = 9,
    /// The map's own interiors visited one by one, to choose the homes among them.
    Census = 10,
}

pub fn wish(w: Wish) {
    wished(w as u8);
}

pub fn is_admin() -> bool {
    ADMIN.load(Ordering::Relaxed)
}

pub(crate) fn is_shooting() -> bool {
    SHOOTING.load(Ordering::Relaxed)
}

#[derive(Clone, Debug)]
struct Stay {
    home: i64,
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
    /// How often an error of ours was mended in it.
    falls: u32,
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
    tablet: crate::tablet::Tablet,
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
    marks: Vec<rings::Spot>,
    /// The way out of the interior one is in, for its icon.
    way_out: Option<[f32; 3]>,
    look_at: u64,
    card: Option<i64>,
    photos: HashMap<i64, (i64, String)>,
    form: Option<Form>,
    shoot: Option<Shoot>,
    balance: (u32, Option<i64>),
    last: u64,
    point: Option<Point>,
    shown: Option<(u32, usize, Vec<bool>, Option<usize>, Option<usize>, bool)>,
    said: Option<(String, Box<View>)>,
    asked: HashMap<u64, u64>,
    /// Asked for the place to draw in, again when it was too soon.
    edit: (u8, u64),
    held: Option<Entity>,
    guard_at: u64,
    /// The photos of the catalogue's objects.
    studio: studio::Studio,
    /// Those of the dealer's vehicles.
    cars: studio::Cars,
    goods: studio::Goods,
    census: census::Census,
    /// Who rings where the player is, and until when.
    bells: Vec<(u16, String, u64)>,
    /// The players close by when the card was opened.
    near: Vec<String>,
    /// All that is placed, for an administrator.
    listed: manage::Listed,
    /// The outside of a base, or a map, being drawn.
    works: Option<site::Works>,
    /// The money of the map being drawn, as it will lie there.
    cash: crate::cash::Cash,
    /// What is seen around Jason and Lucia while it is laid out.
    laid: Arc<Vec<seventh_house::deal::Prop>>,
    /// The maps of the activities, once the server gave them.
    arenas: Option<Vec<Arena>>,
    tracks: Option<Vec<Track>>,
    /// The drop points of the deliveries, being placed.
    survey: drops::Survey,
    garage: garage::Garage,
    /// What stands on the parking places.
    stands: stands::Stands,
    /// The vehicle the player just left on one: it is no longer theirs to share.
    pub left: Option<Entity>,
    /// The vehicle the player is in, and what the server calls it: the tick says it.
    pub rides: Option<(Entity, Option<u16>)>,
    /// Where the tick is to bring the player, once.
    pub trip: Option<[f32; 4]>,
    /// The furniture, and what the player does at it.
    acts: act::Acts,
    ladders: ladder::Ladders,
    doors: doors::Doors,
    stash: stash::Stash,
    kitchen: fridge::Kitchen,
    loot: loot::Looted,
    bags: laid::Laid,
    guards: guards::Guards,
    /// The garage of a flat, when the player is in it or leaves it.
    bay: bay::Bay,
    /// From one interior straight to another: the streets are not seen in between.
    within: bool,
    /// Who is at home in the building whose card is shown, once the server said.
    there: Option<(i64, Vec<Resident>)>,
    /// The doors of the world.
    locks: locks::Locks,
}

fn near(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

/// Whether the player turns the key of this home's own door.
fn turns(h: &Home) -> bool {
    // A flat is opened by who it was given to, and by who gives it.
    h.owner == Owner::Me || h.key || h.mine || h.of != 0 && h.owner == Owner::Friend
}

fn key_says(unlocked: bool) -> &'static str {
    if unlocked { "Fermer à clé" } else { "Laisser ouvert à tous" }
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

/// What the tiers of a group's reputation are called.
/// What a storage point of this interior takes, in words, for who draws it: the group's that buys a
/// base with it.
fn stores_say(homes: &[Home], shell: i64) -> String {
    let all = seventh_house::page::stores();
    let mut tiers: Vec<usize> = homes.iter().filter(|h| h.base && shell != 0 && h.shell == shell).map(|h| usize::from(h.tier.clamp(1, 7)) - 1).collect();
    tiers.sort_unstable();
    tiers.dedup();
    let kg = |t: usize| seventh_house::perks::kilos(all[t] * seventh_house::loot::KG);
    match tiers[..] {
        [] => format!("Stockage : de {} à {}, selon la réputation demandée par la base", kg(0), kg(all.len() - 1)),
        _ => format!("Stockage : {}", tiers.iter().map(|&t| format!("{} pour une base {}", kg(t), talk::TIERS[t])).collect::<Vec<_>>().join(", ")),
    }
}

fn tiers() -> Vec<String> {
    talk::TIERS.map(String::from).to_vec()
}

/// Where a door is, in words.
pub(crate) fn whereabouts(at: [f32; 3]) -> String {
    let far = |p: &[f32; 3]| (p[0] - at[0]).hypot(p[1] - at[1]);
    let all = crate::atlas_places::PLACES.iter().flat_map(|(kind, all)| all.iter().map(move |p| (*kind, far(p))));
    match all.min_by(|a, b| a.1.total_cmp(&b.1)) {
        Some((kind, m)) if m < 1_000.0 => format!("{} à {:.0} m", kind.label(), (m / 10.0).ceil() * 10.0),
        _ => "à l'écart de la ville".into(),
    }
}

fn stock() -> Tells {
    let one = |f: &finish::Finish| {
        let p = f.small();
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
        self.stay = Some(Stay { home: 1, shell: 1, rev: 1, as_: As::Visitor, plan: None });
        self.step = Step::In;
    }

    /// The player is where the interiors are: nothing of the world is around them.
    pub fn away(&self) -> bool {
        !matches!(self.step, Step::Out | Step::Coming { .. }) || self.within
    }

    /// An administrator draws a home from above: the picture is theirs.
    pub fn draws(&self) -> bool {
        self.draws_outside()
    }

    /// The player sits, lies or washes at some furniture: their body goes nowhere.
    pub fn is_at_rest(&self) -> bool {
        self.acts.is_on() || self.ladders.is_on()
    }

    /// They are on a ladder: their copies hang there, in what older versions know too.
    pub fn climbs(&self) -> bool {
        self.ladders.is_on()
    }

    /// After an error of ours that ends it all: the body is not left held.
    pub fn let_go(&mut self, g: &mut impl Game) {
        self.ladders.stop(g);
        self.acts.stop(g);
    }

    /// Whether another's body that does not move is on a seat, a bed or a ladder.
    pub fn seats(&self, pos: [f32; 3]) -> bool {
        self.acts.holds(pos) || self.ladders.holds(pos)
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
        self.works_end(g, ped);
        self.census_end(g, ped);
        self.garage.clear(g);
        if self.stay.take().is_none() {
            return;
        }
        self.studio.off(g);
        self.cars.off(g, self.last);
        self.goods.off(g);
        self.ladders.stop(g);
        self.acts.stop(g);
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
        (self.held, self.within) = (None, false);
        self.bay.begin(self.last);
        self.unmark();
        if self.way_out.take().is_some() {
            self.signs();
        }
        if let Some(s) = &mut self.scene {
            s.clear();
        }
        (self.shown, self.said, self.point, self.falls) = (None, None, None, 0);
        self.bells.clear();
        self.shut_stash();
        self.leave_kitchen();
        let mut d = desk();
        (d.overlay, d.busy, d.offer, d.bell, d.change) = (None, None, None, None, false);
        if matches!(d.mode(), Mode::Editor | Mode::Stash | Mode::Fridge) {
            d.show(Mode::None);
        }
    }

    fn unmark(&mut self) {
        self.marks.clear();
        rings::set(By::Homes, &[]);
    }

    /// The connection is gone, or the character: the server starts again from nothing.
    pub fn lost(&mut self) {
        if !std::mem::take(&mut self.hello) {
            return;
        }
        self.bay.refused();
        ADMIN.store(false, Ordering::Relaxed);
        self.all.clear();
        (self.arenas, self.tracks) = (None, None);
        self.listed = manage::Listed::default();
        self.guards.set(Vec::new());
        crate::atlas::set_homes(Vec::new());
        let mut d = desk();
        self.studio.lost();
        self.cars.lost();
        self.goods.lost();
        self.census.lost();
        for then in self.calls.drop_all() {
            if let Some(n) = then.page() {
                d.answer(n, Err("connexion perdue, réessaie dans un instant".into()));
            }
        }
        d.offer = None;
        if !d.mode().draws() {
            self.shoot = None;
            SHOOTING.store(false, Ordering::Relaxed);
            d.set_aside(false);
            d.show(Mode::None);
        }
    }

    /// To the character menu, or the world went: nobody is anywhere.
    pub fn leave(&mut self, g: &mut impl Game, ped: Option<Entity>) {
        self.go_out(g, ped);
        self.unmark();
        self.locks.clear(g);
        self.stands.clear(g);
        self.bay.clear(self.last);
        desk().dark = (0.0, 0);
        self.lost();
    }

    /// The world went away with all that was in it.
    pub fn world_gone(&mut self, g: &mut impl Game) {
        self.marks.clear();
        self.works_end(g, None);
        self.census_end(g, None);
        self.cash.world_gone();
        self.garage.clear(g);
        self.cars.world_gone(g);
        self.goods.world_gone(g);
        self.locks = locks::Locks::default();
        self.loot_world_gone();
        self.bags.world_gone();
        self.stands.world_gone();
        self.bay.world_gone();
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
                crate::chest::hear(crate::chest::Lane::Home, &says);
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
                self.locks.changed();
                self.signs();
                if let Some(id) = self.card {
                    self.show_card(id, now, d);
                }
            }
            Push::Admin(on) => {
                ADMIN.store(on, Ordering::Relaxed);
                tell(if on { "Tu es maintenant administrateur : la touche F6 ouvre ton panneau." } else { "Tu n'es plus administrateur." });
                if !on && matches!(d.mode(), Mode::Shells | Mode::HomeEdit | Mode::Admins | Mode::Bases | Mode::Arenas | Mode::Tracks) {
                    d.show(Mode::None);
                }
                if let Some(w) = self.works.as_mut().filter(|_| !on) {
                    w.over = true;
                }
            }
            Push::Door(s) => self.doors.hear(s),
            Push::Doors(moved) => self.doors.told(moved),
            Push::Inside { home, shell, rev, as_ } => {
                tracing::info!("online: homes: going in home {home} as {as_:?}");
                self.doors.come_in();
                let plan = match (as_, &self.kept, &self.draft) {
                    (As::Editor, _, Some(draft)) => Some(draft.editor.plan().clone()),
                    (As::Editor, _, None) => Some(Plan::default()),
                    (_, Some((id, r, plan)), _) if (*id, *r) == (shell, rev) => Some(plan.clone()),
                    _ => None,
                };
                if plan.is_none() {
                    self.calls.fetch(talk::SHELL_GET, shell, For::Inside { shell }, now);
                }
                self.within = self.away();
                self.bay.begin(now);
                self.stay = Some(Stay { home, shell, rev, as_, plan });
                self.step = Step::Coming { since: now };
                self.falls = 0;
                // Somewhere else than in the studio.
                if as_ != As::Editor {
                    self.end_photos();
                }
                if let Some(w) = &mut self.works {
                    w.over = true;
                }
                self.shut(d);
                d.busy = Some(
                    match as_ {
                        As::Editor if self.in_studio() => "Le studio photo se prépare…",
                        As::Editor => "L'atelier se prépare…",
                        _ if bay_of(shell).is_some() => "Ton garage s'ouvre…",
                        _ => "On t'ouvre la porte…",
                    }
                    .into(),
                );
            }
            // The place that follows does it.
            Push::Outside { .. } => {}
            Push::Rings { who, name } => {
                self.bells.retain(|b| b.0 != who);
                self.bells.push((who, name, now + talk::RINGS_MS));
            }
            Push::RangOff { who } => self.bells.retain(|b| b.0 != who),
            Push::Stash { home, now } => self.stash_changed(home, now),
            Push::Fridge { home, foods } => self.fridge_changed(home, foods),
            Push::Loot(pile) => self.loot_changed(pile),
            Push::Lying(all) => self.bags.told(all),
            Push::Places {} => self.listed.changed(now),
            Push::Stands(all) => self.stands.set(all),
            Push::Guards(all) => self.guards.set(all),
            Push::Bay { home, cars, aboard, waiting } => self.bay.told(home, cars, aboard, waiting),
        }
    }

    /// One frame of the guards, once the street's was done. `me`: the player's ped, where it is,
    /// whether it is dead; `None`: they are not in the streets.
    pub(crate) fn guard(&mut self, g: &mut impl Game, now: u64, me: Option<(Entity, [f32; 3], bool)>, around: &mut guards::Around, out: &mut Vec<Outgoing>) {
        match me {
            Some(me) => self.guards.step(g, now, me, &self.all, &mut self.calls, around, out),
            None => self.guards.clear(g, around),
        }
    }

    /// The vehicles that stand on parking places: nobody opens or shares them.
    pub(crate) fn standing(&self) -> std::collections::BTreeSet<Entity> {
        self.stands.cars().into_iter().chain(self.bay.cars()).collect()
    }

    /// The others' guards the player may fight.
    pub(crate) fn foes(&self) -> std::collections::BTreeSet<u16> {
        self.guards.foes()
    }

    /// Nothing of the page's is shown any more.
    fn shut(&mut self, d: &mut Desk) {
        (self.card, self.form, self.shoot) = (None, None, None);
        self.shut_stash();
        self.shut_kitchen();
        SHOOTING.store(false, Ordering::Relaxed);
        d.set_aside(false);
        d.show(Mode::None);
    }

    fn done(&mut self, g: &mut impl Game, now: u64, then: For, got: Result<Got, String>, d: &mut Desk) {
        if self.studio.got(now, &then, &got) || self.cars.got(now, &then, &got) || self.goods.got(now, &then, &got) {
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
                self.calls.ask(talk::GUARDS, &(), For::Page { n: 0 }, now);
                self.calls.ask(talk::STANDS, &(), For::Page { n: 0 }, now);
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
                if let Some(w) = &mut self.works {
                    w.over = true;
                }
                tell("Logement enregistré : son cercle est devant la porte.");
            }
            (For::HomeGone { n }, Got::Said(_)) if d.mode() == Mode::Bases => {
                d.answer(n, Ok(Value::Null));
                self.place_gone(now);
            }
            (For::Places, Got::Said(v)) => self.places_came(v, now, d),
            (For::Changed { n, home }, Got::Said(_)) => self.place_changed(n, home, now, d),
            (For::Room { n }, Got::Said(v)) => d.answer(n, Ok(v)),
            (For::Furnished { n, mut change }, Got::Kept(id)) => {
                self.calls.ask(talk::SHELLS, &(), For::Shells, now);
                change.shell = Some(id);
                self.change_place(n, *change, now, d);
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
            (For::Swing { door }, _) => self.doors.answered(door),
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
                    self.draw(g, now, id, name, Editor::new(plan));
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
            (For::Garage { home }, Got::Said(v)) => self.show_garage(g, now, home, serde_json::from_value(v).unwrap_or_default(), d),
            (For::Parked { car, enters }, Got::Said(v)) => {
                let id = serde_json::from_value::<Id>(v).map_or(0, |i| i.id);
                if enters {
                    self.bay.comes(car);
                    self.left = Some(car);
                }
                self.garage.parked(g, car, id, enters, now);
            }
            (For::Fetched { n }, Got::Said(v)) => {
                let made = serde_json::from_value(v).map_err(|_| "réponse illisible du serveur".to_string());
                let ped = g.player_ped().ok_or_else(|| "réessaie dans un instant".to_string());
                let made = made.and_then(|f| self.taken_out(g, now, ped?, f));
                if made.is_ok() {
                    self.shut(d);
                }
                match made {
                    Err(why) => refuse(d, n, why),
                    Ok(()) if n != 0 => d.answer(n, Ok(Value::Null)),
                    Ok(()) => {}
                }
            }
            (For::Driven { home }, Got::Said(v)) => self.driven_out(now, home, serde_json::from_value(v).ok()),
            (For::Went, Got::Said(_)) => {}
            (For::There { home }, Got::Said(v)) => {
                self.there = Some((home, serde_json::from_value(v).unwrap_or_default()));
                if self.card == Some(home) {
                    self.show_card(home, now, d);
                }
            }
            (For::Scrapped { n, home }, Got::Said(_)) => {
                d.answer(n, Ok(Value::Null));
                self.calls.ask(talk::GARAGE, &Id { id: home }, For::Garage { home }, now);
            }
            (For::Stash { round, first }, Got::Said(v)) => match serde_json::from_value(v) {
                Ok(page) => self.stash_came(round, first, page, now, d),
                Err(e) => self.failed(now, For::Stash { round, first }, e.to_string(), d),
            },
            (then @ (For::Loot { .. } | For::LootMoved { .. }), Got::Said(v)) => match (serde_json::from_value(v), &then) {
                (Ok(pile), For::Loot { round }) => self.loot_came(*round, pile, d),
                (Ok(pile), _) => self.loot_moved(then.page().unwrap_or(0), pile, d),
                (Err(e), _) => self.failed(now, then, e.to_string(), d),
            },
            // What lies there and what one wears are said besides.
            (For::Laid { lays }, Got::Said(_)) => tell(if lays { "Ton sac est posé. Seuls toi et ton groupe pouvez le prendre." } else { "Le sac est sur ton dos." }),
            (For::Fridge { n, ate }, Got::Said(v)) => self.fridge_said(g, now, n, ate, v, d),
            (For::Moved { n }, Got::Said(v)) => self.stash_moved(n, serde_json::from_value(v).unwrap_or_default(), d),
            (then @ (For::Arenas | For::ArenaKept { .. } | For::ArenaGone { .. }), Got::Said(v)) => {
                let Ok(all) = serde_json::from_value(v) else {
                    return self.failed(now, then, "réponse illisible du serveur".into(), d);
                };
                self.arenas_are(all, d);
                d.answer(then.page().unwrap_or(0), Ok(Value::Null));
                // Drawn and kept: back to the list.
                if let (For::ArenaKept { .. }, Some(w)) = (then, &mut self.works) {
                    w.over = true;
                    d.show(Mode::Arenas);
                }
            }
            (then @ (For::Tracks | For::TrackKept { .. } | For::TrackGone { .. }), Got::Said(v)) => {
                let Ok(all) = serde_json::from_value(v) else {
                    return self.failed(now, then, "réponse illisible du serveur".into(), d);
                };
                self.tracks_are(all, d);
                d.answer(then.page().unwrap_or(0), Ok(Value::Null));
                if let (For::TrackKept { .. }, Some(w)) = (then, &mut self.works) {
                    w.over = true;
                    d.show(Mode::Tracks);
                }
            }
            (For::Drops { n }, Got::Said(v)) => {
                let ped = g.player_ped();
                let all = serde_json::from_value(v).map_err(|_| "réponse illisible du serveur".to_string());
                match all.and_then(|all| self.build_drops(g, ped, all, d)) {
                    Ok(()) => d.answer(n, Ok(Value::Null)),
                    Err(why) => refuse(d, n, why),
                }
            }
            (then @ For::DropsKept, Got::Said(v)) => match serde_json::from_value(v) {
                Ok(all) => self.drops_are_kept(all),
                Err(_) => self.failed(now, then, "réponse illisible du serveur".into(), d),
            }
            (For::ThingsKept { n }, Got::Said(_)) => {
                if let Some(w) = self.works.as_mut().filter(|w| matches!(w.of, site::Of::Things)) {
                    w.yard.is_kept();
                }
                d.answer(n, Ok(Value::Null));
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
            For::Swing { door } => {
                tracing::info!("online: home: door {door} does not move: {why}");
                self.doors.answered(door);
            }
            For::Photo { .. } => {}
            For::Driven { home } => {
                self.driven_out(now, home, None);
                refuse(d, 0, why);
            }
            For::There { home } => {
                self.there = Some((home, Vec::new()));
                if self.card == Some(home) {
                    self.show_card(home, now, d);
                }
            }
            For::Parked { car, .. } => {
                self.garage.refused(car);
                refuse(d, 0, why);
            }
            // Just arrived, the server may not know yet where they are.
            For::Edit if self.edit.0 < EDITS => self.edit = (self.edit.0 + 1, now + EDIT_AGAIN_MS),
            For::Edit => {
                self.edit = (0, 0);
                self.end_photos();
                refuse(d, 0, why);
            }
            For::DropsKept => self.drops_failed(now, why, d),
            For::Laid { .. } => tell(&laid::sentence(&why)),
            For::Places => self.places_failed(why, d),
            For::Shells | For::Arenas | For::Tracks => d.push(&Tells::Told { text: why, good: false }),
            then @ (For::Loot { .. } | For::LootMoved { .. }) => self.loot_failed(then, why, d),
            For::Fridge { n, .. } => self.fridge_failed(n, why, d),
            then @ (For::Stash { .. } | For::Moved { .. }) => self.stash_failed(then, why, now, d),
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
    fn draw(&mut self, g: &mut impl Game, now: u64, id: i64, name: String, editor: Editor) {
        self.draft = Some(Draft { id, name, editor, sent: None, falls: 0 });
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
        if h.block.is_some() {
            return self.show_block(h, now, d);
        }
        d.push(&Tells::Card {
            card: Card {
                id,
                name: h.name,
                about: h.about,
                price: h.price,
                rent: h.rent,
                rent_only: h.rent_only,
                rented: h.rented,
                world: h.shell == talk::NO_SHELL,
                place: whereabouts(xyz(h.door)),
                owner: h.owner,
                bank: self.balance.1.unwrap_or(0),
                cash: d.cash,
                // Of one in a building, only what is sold there can be changed.
                admin: is_admin() && h.unit == 0,
                key: h.key,
                near: if h.owner == Owner::Me { self.near.clone() } else { Vec::new() },
                keys: h.keys,
                base: h.base,
                group: h.group,
                mine: h.mine,
                unlocked: h.unlocked,
                of: h.of,
            },
        });
        self.show_photo(id, h.photo, now, d);
        if d.mode() != Mode::HomeEdit {
            d.show(Mode::Card);
        }
    }

    /// The card at the door of a building: one goes home, rings at someone's, or chooses a flat.
    fn show_block(&mut self, h: Home, now: u64, d: &mut Desk) {
        let Some(sold) = &h.block else { return };
        let here = || self.all.iter().filter(|u| u.unit == h.id);
        let keys = here().filter(|u| u.key).map(|u| Resident { home: u.id, who: u.who.clone().unwrap_or_else(|| "un ami".into()) });
        let block = BlockSays {
            id: h.id,
            place: whereabouts(xyz(h.door)),
            from: sold.from(),
            garages: !sold.bays.is_empty(),
            mine: here().find(|u| u.owner == Owner::Me).map(|u| u.id),
            keys: keys.collect(),
            there: self.there.clone().filter(|t| t.0 == h.id).map(|t| t.1),
            admin: is_admin(),
            name: h.name,
            about: h.about,
        };
        d.push(&Tells::Block { block });
        self.show_photo(h.id, h.photo, now, d);
        if d.mode() != Mode::HomeEdit {
            d.show(Mode::Block);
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
                self.calls.ask(talk::HELLO, &Knows { blocks: true, acts: true, drugs: true, doors: true, sacks: true }, For::Hello, now);
            }
            for (then, got) in self.calls.step(now) {
                self.done(g, now, then, got, d);
            }
            self.step_places(now, d);
        }
        for said in d.take_said() {
            self.page_said(g, now, ped, said, d);
        }
        if online && self.works.is_none() {
            self.tablet.step(now, net, d, out);
        }
        self.studio.hear(d);
        studio::say_pictures(d, self.goods.read());
        self.lay_wished(g, ped, online, now);
        self.cars_frame(g, now, online, d);
        let acted = d.take_act();
        if let Some(s) = &mut self.scene {
            s.tick(now, g);
        }
        self.cash.set(now, self.money_drawn());
        self.cash.step(g, now);
        if self.works.as_ref().is_some_and(|w| w.over) {
            self.trip = self.works_end_in(g, Some(ped), d);
        }
        let mut left = None;
        self.garage.step(g, now, ped, self.rides, &mut self.calls, d, &mut left);
        if let Some((car, on)) = left {
            self.stands.adopt(g, now, on.id, car, on.at);
            self.left = Some(car);
        }
        if let Some(pos) = g.coords(ped) {
            self.stands.step(g, now, ped, pos, if online { &self.all } else { &[] });
        }
        self.bay_frame(g, now, ped, seconds, online, d);
        match self.step {
            _ if self.works.is_some() => self.building(g, now, ped, seconds, d),
            _ if self.census.is_on() => self.visit(g, now, ped),
            Step::Out if online => {
                if is_admin() {
                    self.census.quiet(g, now);
                }
                self.wishes(g, now, ped, &net.deal, d);
                self.doors(g, now, ped, acted, net, d);
                self.step_stash(now, d);
                self.step_loot(g, &net.kit, d);
                self.bags.step(g, now);
            }
            Step::Out => {}
            _ => self.inside(g, now, ped, seconds, acted, net, d),
        }
        if self.away() {
            crate::house::stay_in();
        }
        self.at_bell(now, online, d);
        if online && is_admin() {
            self.studio.share(now, &mut self.calls);
        }
        if online {
            self.cars.share(now, &mut self.calls, is_admin());
            self.goods.share(now, &mut self.calls, is_admin());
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

    fn wishes(&mut self, g: &mut impl Game, now: u64, ped: Entity, dealt: &crate::deal::Told, d: &mut Desk) {
        let asked = wished(0);
        let Some(w) = [Wish::Shells, Wish::Admins, Wish::Bases, Wish::Arenas, Wish::Cars, Wish::Goods, Wish::Clothes, Wish::Drops, Wish::Things, Wish::Census].into_iter().find(|w| *w as u8 == asked) else { return };
        if !is_admin() {
            return tell("Réservé aux administrateurs.");
        }
        if matches!(w, Wish::Cars | Wish::Goods | Wish::Clothes) {
            return self.go_to_studio(g, now, ped, w, d);
        }
        if w == Wish::Census {
            self.shut(d);
            if let Err(why) = self.stands(g, ped).and_then(|(_, from)| self.census.start(g, now, from)) {
                tell(&format!("Recensement impossible : {why}."));
            }
            return;
        }
        if d.dead {
            return tell("L'éditeur ne peut pas s'ouvrir : sa page manque ou n'a pas démarré.");
        }
        match w {
            Wish::Shells => self.list(now, d),
            Wish::Admins => self.list_admins(0, now, d),
            Wish::Bases => self.list_bases(g, ped, now, d),
            Wish::Arenas => self.list_arenas(now, d),
            Wish::Drops => self.open_drops(now, 0),
            Wish::Things => {
                if let Err(why) = self.build_things(g, ped, dealt, d) {
                    refuse(d, 0, why);
                }
            }
            Wish::Cars | Wish::Goods | Wish::Clothes | Wish::Census => {}
        }
    }

    /// The survey of the map's interiors goes on.
    fn visit(&mut self, g: &mut impl Game, now: u64, ped: Entity) {
        self.hold(g, now, ped, true);
        if let Some(said) = self.census.frame(g, now, ped) {
            tell(&said);
            self.trip = self.census_end(g, Some(ped));
        }
    }

    /// Where the player was, when it ran.
    fn census_end(&mut self, g: &mut impl Game, ped: Option<Entity>) -> Option<[f32; 4]> {
        let from = self.census.off(g)?;
        if let Some(ped) = ped.or(self.held) {
            g.freeze(ped, false);
            g.hide_body(ped, false);
            g.spare(ped, false);
        }
        self.held = None;
        Some(from)
    }

    /// To the white room, the way one goes to draw an interior: alone, and back where they were.
    fn go_to_studio(&mut self, g: &mut impl Game, now: u64, ped: Entity, w: Wish, d: &mut Desk) {
        if g.vehicle_of(ped).is_some() {
            return tell("Descends d'abord de ton véhicule.");
        }
        if g.is_dead(ped) || self.draft.is_some() || !self.garage.idle() || self.edit.1 != 0 || self.calls.waits(&For::Edit) {
            return tell("Réessaie dans un instant.");
        }
        let some = match w {
            Wish::Goods => self.goods.want(now, Sort::Things),
            Wish::Clothes => self.goods.want(now, Sort::Clothes),
            _ => self.cars.want(now),
        };
        if !some {
            return tell("Il n'y a rien à photographier.");
        }
        self.shut(d);
        self.edit = (0, now);
    }

    /// The photos of what is sold are being taken, or are about to be.
    fn in_studio(&self) -> bool {
        self.cars.is_on() || self.goods.is_on()
    }

    /// At the next frame, which has the game.
    fn end_photos(&mut self) {
        self.cars.over |= self.cars.is_on();
        self.goods.over |= self.goods.is_on();
    }

    /// What goes on with the photos of what is sold wherever the player is.
    fn cars_frame(&mut self, g: &mut impl Game, now: u64, online: bool, d: &mut Desk) {
        self.cars.hear(g, now).iter().for_each(crate::phone::push);
        if online && let Some(ids) = self.cars.look(g) {
            crate::phone::lacks(ids);
        }
        self.goods.hear(g);
        if self.cars.over || self.goods.over || self.step == Step::Out && (self.cars.is_late(now) || self.goods.is_late(now)) {
            self.end_studio(g, now, d);
        }
    }

    /// The studio is over: the player goes back, as from the editor.
    fn end_studio(&mut self, g: &mut impl Game, now: u64, d: &mut Desk) {
        let cut = self.cars.cut || self.goods.cut;
        self.cars.off(g, now);
        self.goods.off(g);
        self.edit = (0, 0);
        let Some(stay) = self.stay.as_mut().filter(|s| s.as_ == As::Editor && self.draft.is_none()) else { return };
        stay.plan = None;
        d.busy = None;
        if !cut && self.leave_at == 0 && !self.calls.waits(&For::Leave) {
            self.leave_at = now;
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

    /// What the bank said last of the account; whether that is another sum than before.
    fn hear_balance(&mut self, net: &Shared) -> bool {
        let mine = net.teller.iter().rfind(|s| s.number == CALL_BALANCE + self.balance.0 && s.ok);
        let has = mine.and_then(|s| serde_json::from_str::<Value>(&s.body).ok()).and_then(|b| b["money"].as_i64());
        let new = has.is_some() && has != self.balance.1;
        if new {
            self.balance.1 = has;
        }
        new
    }

    /// Outside: the circles in front of the doors, and what the key does in one.
    fn doors(&mut self, g: &mut impl Game, now: u64, ped: Entity, acted: bool, net: &Shared, d: &mut Desk) {
        let other = std::mem::take(&mut d.changed) && std::mem::take(&mut d.change);
        d.change = false;
        let Some(pos) = g.coords(ped) else { return };
        self.locks.step(g, now, pos, &self.all);
        if self.balance.1.is_none() || d.mode() == Mode::Card {
            if self.hear_balance(net)
                && let Some(id) = self.card
            {
                self.show_card(id, now, d);
            }
        }
        if self.shoot.is_some() {
            return self.photograph(now, acted, d);
        }
        if self.all.is_empty() && self.marks.is_empty() {
            d.overlay = None;
            d.offer = self.at_laid(pos, now, acted, net, d).or_else(|| self.at_boot(now, acted, d));
            return;
        }
        if now >= self.look_at {
            self.look_at = now + LOOK_EVERY_MS;
            let mut spots: Vec<rings::Spot> = self.all.iter().filter(|h| !h.walks_in() && h.unit == 0).map(|h| (xyz(h.door), RING_M)).collect();
            spots.extend(self.garage_ring());
            spots.extend(self.place_rings());
            spots.extend(self.chests().map(|c| (c.1, RING_M)));
            self.circles(pos, spots);
            self.on_grounds(now, pos);
        }
        let feet = [pos[0], pos[1], pos[2] - BODY_M];
        let by = |p: [f32; 3]| (p[0] - feet[0]).hypot(p[1] - feet[1]) < AT_DOOR_M && (p[2] - feet[2]).abs() < 2.0;
        // A house one walks into is offered at its real doors, as long as it is nobody's.
        let at = |h: &&Home| match h.site.as_ref().filter(|s| s.walk_in) {
            Some(s) => h.owner == Owner::Free && s.doors.iter().any(|d| by(d.at)),
            // The flats of a building are behind its own door.
            None => h.unit == 0 && by(xyz(h.door)),
        };
        let here = self.all.iter().find(at).map(|h| (h.id, h.name.clone(), h.owner, h.unlocked, turns(h) && !h.is_world(), h.is_world() && h.block.is_none(), h.rent_only));
        let Some((id, name, owner, unlocked, turns, world, rent_only)) = here.filter(|_| d.mode() == Mode::None && g.vehicle_of(ped).is_none()) else {
            d.offer = self.at_garage(g, now, ped, feet, acted, d);
            if d.offer.is_none() {
                d.offer = self.at_place(g, now, ped, feet, acted, d);
            }
            if d.offer.is_none() && self.garage.idle() && g.vehicle_of(ped).is_none() {
                d.offer = self.at_storage(now, feet, acted, d);
            }
            if d.offer.is_none() && self.garage.idle() && g.vehicle_of(ped).is_none() {
                d.offer = self.at_laid(pos, now, acted, net, d);
            }
            if d.offer.is_none() && self.garage.idle() {
                d.offer = self.at_boot(now, acted, d);
            }
            // The key opened something already.
            if d.offer.is_none() && self.garage.idle() {
                let acted = acted && !self.loot_opens();
                d.offer = self.at_lock(g, now, ped, pos, acted, d);
            }
            return;
        };
        let flat = self.all.iter().find(|h| h.unit == id && h.owner == Owner::Me).map(|h| h.id);
        let raided = crate::raid::raids(net) == Some(id);
        d.offer = Some(match owner {
            _ if flat.is_some() => format!("{name}, chez toi"),
            Owner::Free if rent_only => format!("{name}, à louer"),
            Owner::Free => format!("{name}, à vendre"),
            _ if raided && !world => format!("Entrer dans « {name} »"),
            _ => name,
        });
        if raided && !world {
            // No card to read in a fight.
            if acted {
                self.calls.ask(talk::ENTER, &Id { id }, For::Page { n: 0 }, now);
            }
            return;
        }
        // It is there when the key is pressed.
        d.wanted = true;
        (d.change, d.other) = (turns, key_says(unlocked));
        if other && turns {
            self.calls.ask(talk::LOCK, &talk::Lock { home: id, on: unlocked }, For::Page { n: 0 }, now);
        }
        if !acted {
            return;
        }
        d.change = false;
        if d.dead {
            // Without the page one can still go home.
            return match owner {
                _ if flat.is_some() => self.calls.ask(talk::ENTER, &Id { id: flat.unwrap_or(id) }, For::Page { n: 0 }, now),
                _ if world => tell("Cette maison est fermée à clé : achète-la ou loue-la pour y entrer."),
                _ if unlocked => self.calls.ask(talk::ENTER, &Id { id }, For::Page { n: 0 }, now),
                Owner::Me | Owner::Friend => self.calls.ask(talk::ENTER, &Id { id }, For::Page { n: 0 }, now),
                Owner::Other => self.calls.ask(talk::RING, &Id { id }, For::Rang { n: 0 }, now),
                _ => tell("La fiche du logement ne peut pas s'ouvrir : sa page manque ou n'a pas démarré."),
            };
        }
        d.offer = None;
        d.cash = g.money().unwrap_or(0);
        d.want_balance = true;
        self.near = crate::hub::near_by(net, Some(pos)).into_iter().map(|n| n.1).collect();
        self.there = None;
        if self.home(id).is_some_and(|h| h.block.is_some()) {
            self.calls.ask(talk::THERE, &Id { id }, For::There { home: id }, now);
        }
        self.show_card(id, now, d);
    }

    /// Another group's base at this place: on its grounds, or by its door.
    pub fn to_raid(&self, pos: [f32; 3]) -> Option<i64> {
        let here = |h: &&Home| {
            let zone = h.site.as_ref().filter(|s| s.zone.len() >= 3).is_some_and(|s| s.holds(pos));
            (pos[2] - h.door[2]).abs() < 10.0 && (zone || near(xyz(h.door), pos) < talk::DOOR_M)
        };
        self.all.iter().filter(|h| h.base && !h.mine && h.group.is_some()).find(here).map(|h| h.id)
    }

    /// Nothing is offered any more, until the next frame online.
    pub fn hush(&mut self) {
        let d = &mut desk();
        (d.offer, d.overlay, d.bell, d.change) = (None, None, None, false);
        self.look_at = 0;
        rings::set(rings::By::Homes, &[]);
    }

    /// What the map and the mini-map show of the homes: the ways in, the player's garages, and the
    /// way out of the one they are in.
    fn signs(&self) {
        let mut all = Vec::new();
        // The building of a flat of theirs that is behind its doors: nothing else shows where it is.
        let lives = |h: &Home| h.flats.iter().find(|l| l.mine && l.who.as_ref() == Some(&self.me) && self.home(l.home).is_none()).map(|l| l.n);
        let shown = |h: &&Home| if h.of != 0 { h.key } else { h.owner != Owner::Other || h.key || h.mine || lives(h).is_some() };
        // A building where they live is shown as their flat.
        let lived = |h: &&Home| h.block.is_none() || !self.all.iter().any(|u| u.unit == h.id && u.owner == Owner::Me);
        for h in self.all.iter().filter(shown).filter(lived) {
            let appart = lives(h).map(|n| format!(" (ton appart : {n})"));
            let whose = match h.owner {
                _ if appart.is_some() => appart.as_deref().unwrap_or(""),
                _ if h.of != 0 => " (ton appart)",
                _ if h.block.is_some() => " (apparts à vendre)",
                Owner::Free if h.mine => " (base de ton groupe)",
                Owner::Free if h.base => " (base à vendre)",
                Owner::Free if h.rent_only => " (à louer)",
                Owner::Free => " (à vendre)",
                _ if h.mine => " (base de ton groupe)",
                Owner::Me => " (chez toi)",
                _ if h.key => " (tu as les clés)",
                _ => "",
            };
            let side = if h.mine || h.key || h.of != 0 || appart.is_some() || h.owner == Owner::Me {
                Whose::Ours
            } else if h.owner == Owner::Free {
                Whose::Sale
            } else {
                Whose::Other
            };
            let what = if h.block.is_some() { "Immeuble" } else if h.walks_in() { if h.base { "Base" } else { "Maison" } } else { "Entrée" };
            all.push((Kind::Home(side), xyz(h.door), format!("{what} · {}{whose}", h.name)));
            let place = h.site.as_ref().filter(|_| turns(h)).and_then(|s| s.spots.first());
            match garage::site_of(h) {
                Some(s) => all.push((Kind::Parking(side), xyz(s.0), format!("Garage · {}", h.name))),
                None => all.extend(place.map(|at| (Kind::Parking(side), xyz(*at), format!("Parking · {}", h.name)))),
            }
        }
        all.extend(self.way_out.map(|at| (Kind::Home(Whose::Other), at, "Sortie".into())));
        crate::atlas::set_homes(all);
    }

    fn circles(&mut self, pos: [f32; 3], mut spots: Vec<rings::Spot>) {
        spots.retain(|s| near(s.0, pos) < SHOW_M);
        spots.sort_by(|a, b| near(a.0, pos).total_cmp(&near(b.0, pos)));
        spots.dedup_by(|a, b| near(a.0, b.0) < 0.05);
        spots.truncate(MARKS);
        if self.marks != spots {
            rings::set(By::Homes, &spots);
            self.marks = spots;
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
                    let home = self.form.as_ref().map_or(self.listed.framed(), |f| f.home.id);
                    d.push(&Tells::Photo { home, photo: photo.as_deref().map(url) });
                    d.set_aside(false);
                    match (&mut self.form, photo) {
                        (Some(f), Some(photo)) => f.photo = Some(photo),
                        (None, Some(photo)) => self.listed.taken(photo),
                        _ => {}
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
    fn inside(&mut self, g: &mut impl Game, now: u64, ped: Entity, seconds: f32, acted: bool, net: &Shared, d: &mut Desk) {
        if self.step != Step::In || self.stay.as_ref().is_none_or(|s| s.plan.is_none()) {
            // Moved, or on the way out.
            self.ladders.stop(g);
            self.acts.stop(g);
            d.change = false;
        }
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
                // The floor they stand on goes.
                if self.within {
                    self.hold(g, now, ped, false);
                }
                let scene = self.scene.get_or_insert_with(Scene::new);
                if let Err(why) = scene.supported() {
                    return self.give_up(&why, now, d);
                }
                if !drawing {
                    scene.show_as(&plan, VOID, &scene::View { hung: self.doors.are_known(), ..Default::default() });
                    scene.swing(self.doors.shown());
                } else if self.cars.is_on() {
                    self.cars.show(scene, false, 1.0);
                } else if self.goods.is_on() {
                    self.goods.show(scene, 1.0);
                } else if let Some(draft) = &self.draft {
                    let e = &draft.editor;
                    let open = scene::View { storey: Some(e.storey()), down: e.down().to_vec(), open: true, under: e.is_under(), ..Default::default() };
                    scene.show_as(draft.editor.plan(), VOID, &open);
                }
                match scene.state() {
                    // It says so only once it has tried enough.
                    State::Failed(why) => self.give_up(&format!("les murs n'ont pas pu être faits ({why})"), now, d),
                    // Still in the vehicle they came with: it stays in the street.
                    State::Ready if g.vehicle_of(ped).is_some() && !drawing => {}
                    State::Ready => {
                        tracing::info!("online: homes: built in {} ms: the player goes in", now.saturating_sub(since));
                        // What is around the door stays there.
                        self.unmark();
                        self.within = false;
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
                    if self.in_studio() {
                        d.busy = None;
                    } else if drawing {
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
                    self.way_out = Some(floor);
                    self.signs();
                } else if now.saturating_sub(since) >= 10 * HELD_MS {
                    self.give_up("les murs n'ont pas tenu", now, d);
                }
            }
            Step::In if drawing => {
                self.hold(g, now, ped, true);
                if !self.in_studio() {
                    return self.guarded(now, d, |h, d| h.drawing(g, now, seconds, d));
                }
                let Some(scene) = &mut self.scene else { return };
                let said = match self.goods.is_on() {
                    true => self.goods.frame(g, now, page::aspect(), scene),
                    false => self.cars.frame(g, now, page::aspect(), scene),
                };
                if let Some(said) = said {
                    tell(&said);
                    self.end_studio(g, now, d);
                }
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
                    let all = if self.storage().is_some() { stash::circles(&plan, floor, pos) } else { vec![(0, floor)] };
                    self.circles(pos, all.into_iter().map(|(_, at)| (at, RING_M)).collect());
                }
                if let Some(scene) = &mut self.scene {
                    scene.swing(self.doors.shown());
                }
                // In one of the vehicles of the garage: nothing else is done from there.
                if g.vehicle_of(ped).is_some() {
                    (d.offer, d.change) = (None, false);
                    return;
                }
                let used = self.is_at_rest();
                let out = !used && (pos[0] - floor[0]).hypot(pos[1] - floor[1]) < AT_DOOR_M && (pos[2] - spot[2]).abs() < 1.5;
                self.step_stash(now, d);
                self.step_loot(g, &net.kit, d);
                let bank = (self.kitchen.is_open() || self.balance.1.is_none()) && self.hear_balance(net);
                self.step_kitchen(g, &plan, now, seconds, bank, d);
                let stash = self.storage().filter(|_| !out && !used && d.mode() == Mode::None && stash::is_here(&plan, floor, pos));
                d.offer = match () {
                    _ if out && !self.calls.waits(&For::Leave) => Some("Sortir".to_string()),
                    _ if stash.is_some() && !crate::phone::is_open() => Some("Ouvrir le stockage".to_string()),
                    _ => None,
                };
                // It is there when the key is pressed.
                d.wanted |= stash.is_some();
                if acted && out {
                    self.leave_at = now;
                } else if let Some(home) = stash.filter(|_| acted) {
                    let name = self.home(home).map_or(String::new(), |h| h.name.clone());
                    self.open_stash(home, name, false, now, d);
                }
                // The furniture, when nothing else is offered.
                let other = std::mem::take(&mut d.changed);
                let key = self.stay.as_ref().and_then(|s| self.home(s.home)).filter(|h| out && turns(h) && h.unit == 0).map(|h| (h.id, h.unlocked));
                if let Some((home, unlocked)) = key.filter(|_| other) {
                    self.calls.ask(talk::LOCK, &talk::Lock { home, on: unlocked }, For::Page { n: 0 }, now);
                }
                let through = self.through().filter(|_| out);
                if let Some((to, _)) = through.filter(|_| other) {
                    bay::go(&mut self.calls, to, now);
                }
                if used || !out && stash.is_none() && d.mode() == Mode::None {
                    let players = net.remotes.iter().filter(|r| r.1.kind == seventh_proto::ENTITY_PLAYER);
                    let at = |r: &crate::net::RemoteView| r.timeline.last_t().and_then(|t| r.timeline.at(t)).map(|p| p.pos);
                    let others = players.filter_map(|r| Some((r.1.net, at(r.1)?))).collect();
                    // One who eats before the open fridge has their keys on its screen.
                    let free = d.mode() == Mode::None;
                    let acted = acted && free;
                    let leaves = self.scene.as_ref().map_or(&[][..], Scene::leaves);
                    let feet = [pos[0], pos[1], pos[2] - BODY_M];
                    let door = g.heading(ped).filter(|_| !used && !g.is_dead(ped)).and_then(|h| self.doors.before(leaves, VOID, feet, h));
                    let over = door.map(|b| b.score);
                    let around = act::Around { now, ped, pos, plan: &plan, floor, others, me: net.my_id, acted, other: other && free, over };
                    let ladder = if self.acts.is_on() { None } else { self.ladders.frame(g, &around) };
                    // Whoever is at a ladder, or on it, is offered nothing else.
                    let door = door.filter(|_| ladder.is_none());
                    let mut offer = ladder.unwrap_or_else(|| self.acts.frame(g, &around));
                    // The furniture that is better looked at comes first.
                    if let Some(b) = door.filter(|_| offer.act.is_none() && !self.acts.is_on()) {
                        offer.act = Some(b.says());
                        if let Some(s) = acted.then(|| self.doors.swing(b, now)).flatten() {
                            self.calls.ask(talk::SWING, &s, For::Swing { door: s.door }, now);
                        }
                    }
                    let seen = free && !crate::phone::is_open();
                    if let Some((does, storey, item)) = offer.opens {
                        d.cash = g.money().unwrap_or(0);
                        self.open_kitchen(does, (storey, item), &plan, now, d);
                    }
                    // It is there when the key is pressed.
                    d.wanted |= offer.act.is_some_and(|a| [Does::Fridge, Does::Cook].map(Does::verb).contains(&a));
                    (d.offer, d.change, d.other) = (offer.act.filter(|_| seen).map(String::from), offer.change && seen, offer.also.unwrap_or("Changer de position"));
                } else {
                    let says = through.map_or(key_says(key.is_some_and(|k| k.1)), |t| t.1);
                    (d.change, d.other) = ((key.is_some() || through.is_some()) && d.offer.is_some(), says);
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
        self.end_photos();
        self.step = Step::Coming { since: now };
    }

    // ---- drawing -------------------------------------------------------------------------------

    fn begin_drawing(&mut self, d: &mut Desk) {
        d.busy = None;
        let draft = self.draft.get_or_insert_with(|| Draft { id: 0, name: String::new(), editor: Editor::new(Plan::default()), sent: None, falls: 0 });
        self.said = None;
        let stores = stores_say(&self.all, draft.id);
        d.push(&Tells::Editor { name: draft.name.clone(), view: Box::new(draft.editor.view()), stores });
        self.studio.open(d);
        d.show(Mode::Editor);
    }

    /// An error of ours while one draws costs neither the drawing nor the game: what was kept is
    /// taken up again. Where it comes back at once, the player goes out.
    fn guarded(&mut self, now: u64, d: &mut Desk, what: impl FnOnce(&mut Homes, &mut Desk)) {
        if catch_unwind(AssertUnwindSafe(|| what(self, d))).is_ok() {
            return;
        }
        let Some(draft) = &mut self.draft else { return };
        draft.falls += 1;
        let falls = draft.falls;
        let mended = (falls < MOST_FALLS).then(|| catch_unwind(AssertUnwindSafe(|| draft.editor.mended())).ok()).flatten();
        tracing::error!("online: homes: an error in the editor ({falls} of {MOST_FALLS}): {}", if mended.is_some() { "the drawing goes on" } else { "it is left" });
        let Some(editor) = mended else { return self.give_up("l'éditeur a eu une erreur", now, d) };
        draft.editor = editor;
        (self.shown, self.said) = (None, None);
        tell("L'éditeur a eu une erreur : ton dessin est gardé, tu peux continuer.");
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
        let own = Shot { pos: pose.at, pitch: pose.pitch, yaw: pose.yaw, fov: None };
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
        let shown = (e.rev(), on, e.down().to_vec(), item, lamp, e.is_under());
        if self.shown.as_ref() != Some(&shown) {
            let mut plan = e.plan().clone();
            if let (Some(l), Some(mut floor)) = (lamp, plan.storey(on))
                && l < floor.lights.len()
            {
                floor.lights.remove(l);
                plan.put(on, floor);
            }
            scene.show_as(&plan, VOID, &scene::View { storey: Some(on), down: shown.2.clone(), open: true, under: e.is_under(), hidden: item, ..Default::default() });
            self.shown = Some(shown);
        }
        // What is pulled is seen as if it were let go now, by the walls themselves or over them.
        scene.work_light(e.is_lit());
        let pulled = e.draft();
        scene.live(pulled, VOID, &scene::View { storey: Some(on), down: e.down().to_vec(), open: true, under: e.is_under(), hidden: item, ..Default::default() });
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
            d.push(&Tells::Editor { name: draft.name.clone(), view: view.clone(), stores: stores_say(&self.all, draft.id) });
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
                if !d.mode().draws() {
                    self.shut(d);
                }
            }
            FromPage::Do(what) => {
                if self.draft.is_some() && !self.studio.is_on() {
                    self.guarded(now, d, |h, _| {
                        if let Some(draft) = &mut h.draft {
                            draft.editor.command(what);
                        }
                    });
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
            FromPage::Pictures { keys } => {
                let (goods, rest) = keys.into_iter().partition(|k| seventh_proto::goods::Good::of(*k).is_some());
                self.goods.ask_for_page(goods);
                self.studio.ask(rest, d);
            }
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
            FromPage::ShellNew { ready } => {
                let model = ready.as_deref().and_then(seventh_house::ready::find);
                let (name, editor) = model.map_or_else(|| (String::new(), Editor::new(Plan::default())), |m| (m.name.into(), Editor::ready(m)));
                self.draw(g, now, 0, name, editor);
                d.answer(n, Ok(Value::Null));
            }
            FromPage::ShellOpen { id } => self.calls.fetch(talk::SHELL_GET, id, For::Open { n }, now),
            FromPage::ShellRename { id, name } => self.calls.fetch(talk::SHELL_GET, id, For::Rename { n, name }, now),
            FromPage::ShellDelete { id } => self.calls.ask(talk::SHELL_DELETE, &Id { id }, For::ShellGone { n }, now),
            FromPage::ShellPlace { id } => match self.here(g, ped) {
                Ok(here) => {
                    let place = whereabouts(xyz(here));
                    let shells = self.shells.clone();
                    let home = HomeForm { id: 0, shell: id, name: String::new(), about: String::new(), price: 0, place, owned: false, base: false, tier: 1, tiers: tiers(), stores: seventh_house::page::stores(), rent: 0, sale: true, shells, block: None, bays: BaySays::all() };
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
                    base: h.base,
                    tier: h.tier,
                    tiers: tiers(),
                    stores: seventh_house::page::stores(),
                    rent: h.rent,
                    sale: !h.rent_only,
                    shells: self.shells.clone(),
                    block: h.block,
                    bays: BaySays::all(),
                };
                self.show_form(Form { home, here, door: h.door, photo: None }, d);
                self.show_photo(id, h.photo, now, d);
                self.calls.ask(talk::SHELLS, &(), For::Shells, now);
            }
            FromPage::HomePhoto {} => {
                // From above it is taken as it is seen.
                self.shoot = Some(if self.works.is_some() { Shoot::Clearing { at: now + CLEAR_MS } } else { Shoot::Framing });
                SHOOTING.store(self.works.is_some(), Ordering::Relaxed);
                d.set_aside(true);
                d.answer(n, Ok(Value::Null));
            }
            FromPage::HomeSave { id, shell, name, about, price, here, base, tier, rent, sale, block } => {
                let Some(f) = &self.form else { return d.answer(n, Err("ouvre le formulaire de nouveau".into())) };
                let mut door = if here || id == 0 { f.here } else { f.door };
                let mut site = None;
                if let Some(w) = &self.works {
                    match (w.yard.refused(), w.yard.stands()) {
                        (None, Some(at)) => (door, site) = (at, Some(w.yard.site())),
                        (why, _) => return d.answer(n, Err(why.unwrap_or_else(|| "il manque l'entrée".into()))),
                    }
                    if (shell != talk::NO_SHELL || block.is_some()) && w.yard.door().is_none() {
                        let what = if block.is_some() { "cet immeuble" } else { "cet intérieur" };
                        return d.answer(n, Err(format!("place l'entrée : {what} a besoin d'une porte")));
                    }
                }
                let edit = HomeEdit { id, shell, door, name, about, price, base: Some(base), tier, site, rent, sale, block };
                self.calls.ask(talk::HOME_PUT, &edit, For::HomeKept { n }, now);
            }
            FromPage::HomeDelete { id } => self.calls.ask(talk::HOME_DELETE, &Id { id }, For::HomeGone { n }, now),
            FromPage::HomeVisit { id } => self.calls.ask(talk::VISIT, &Id { id }, For::Page { n }, now),
            FromPage::HomeEnter { id } => self.calls.ask(talk::ENTER, &Id { id }, For::Page { n }, now),
            FromPage::HomeBuy { id, card } => {
                self.calls.ask(talk::BUY, &talk::Buy { home: id, card }, For::Bought { n, home: id }, now);
            }
            FromPage::HomeRent { id, days, card } => {
                self.calls.ask(talk::RENT, &talk::Lease { home: id, days, card }, For::Bought { n, home: id }, now);
            }
            FromPage::HomeRing { id } => self.calls.ask(talk::RING, &Id { id }, For::Rang { n }, now),
            FromPage::HomeKey { id, who, give } => {
                let route = if give { talk::KEY_GIVE } else { talk::KEY_TAKE };
                self.calls.ask(route, &talk::Key { home: id, who }, For::Page { n }, now);
            }
            FromPage::HomeLock { id, on } => self.calls.ask(talk::LOCK, &talk::Lock { home: id, on }, For::Page { n }, now),
            FromPage::Bases {} => self.list_bases(g, ped, now, d),
            FromPage::PlacePhotos { ids } => self.want_photos(ids),
            FromPage::PlacePhoto { id } => {
                self.shoot_place(id, d);
                d.answer(n, Ok(Value::Null));
            }
            FromPage::PlaceSave { change, ready, photo } => self.save_place(n, change, ready, photo, now, d),
            FromPage::PlaceRoom { id } => self.look_at_room(n, id, now),
            FromPage::PlaceSee { id, shell } => self.see_place(n, id, shell, now),
            FromPage::PlaceGo { id } => match self.go_to_place(g, ped, id) {
                Ok(()) => {
                    d.answer(n, Ok(Value::Null));
                    self.shut(d);
                }
                Err(why) => d.answer(n, Err(why)),
            },
            FromPage::HomeCard { id } => self.show_card(id, now, d),
            FromPage::BlockPhone { id } => {
                self.shut(d);
                crate::phone::push(&serde_json::json!({ "push": "goto", "app": "estate", "page": format!("block:{id}") }));
                crate::phone::open();
            }
            FromPage::SiteNew { shell, house, block } => {
                let shell = shell.or((house || block).then_some(talk::NO_SHELL));
                let done = self.build(g, now, ped, None, shell, block, d);
                d.answer(n, done.map(|()| Value::Null));
            }
            FromPage::SiteOpen { id } => {
                let done = self.build(g, now, ped, Some(id), None, false, d);
                d.answer(n, done.map(|()| Value::Null));
            }
            FromPage::SiteDo(what) => {
                if let Some(w) = &mut self.works {
                    w.yard.command(what);
                }
            }
            FromPage::SiteLeave {} => {
                if let Some(w) = &mut self.works {
                    w.over = true;
                }
            }
            FromPage::Arenas {} => self.list_arenas(now, d),
            FromPage::ArenaNew {} => {
                let done = self.build_arena(g, ped, None, d);
                d.answer(n, done.map(|()| Value::Null));
            }
            FromPage::ArenaOpen { id } => {
                let done = self.build_arena(g, ped, Some(id), d);
                d.answer(n, done.map(|()| Value::Null));
            }
            FromPage::ArenaSave { name, money, lasts } => self.keep_arena(now, n, name, money, lasts, d),
            FromPage::ArenaDelete { id } => self.calls.ask(heist::ARENA_DROP, &Id { id }, For::ArenaGone { n }, now),
            FromPage::Tracks {} => self.list_tracks(now, d),
            FromPage::TrackNew {} => {
                let done = self.build_track(g, ped, None, d);
                d.answer(n, done.map(|()| Value::Null));
            }
            FromPage::TrackOpen { id } => {
                let done = self.build_track(g, ped, Some(id), d);
                d.answer(n, done.map(|()| Value::Null));
            }
            FromPage::TrackSave { name, laps, prize } => self.keep_track(now, n, name, laps, prize, d),
            FromPage::TrackDelete { id } => self.calls.ask(race::TRACK_DROP, &Id { id }, For::TrackGone { n }, now),
            FromPage::Drops {} => self.open_drops(now, n),
            FromPage::DropsSave {} => self.keep_drops(n, d),
            FromPage::DropsGo { x, y } => self.survey_at(g, x, y),
            FromPage::ThingsSave {} => self.keep_things(now, n, d),
            FromPage::Tab { route, data } => {
                if let Err(why) = self.tablet.ask(n, route, &data, now) {
                    d.answer(n, Err(why));
                }
            }
            FromPage::GarageOut { id } => self.take_out(g, now, n, id, d),
            FromPage::GarageDrop { id } => {
                let home = self.garage.home;
                self.calls.ask(talk::GARAGE_DROP, &talk::Pick { home, car: id }, For::Scrapped { n, home }, now);
            }
            what @ (FromPage::FridgePut { .. } | FromPage::FridgeTake { .. } | FromPage::FridgeEat { .. } | FromPage::FridgeBuy { .. } | FromPage::FridgeCook { .. }) => self.at_kitchen(g, n, what, now, d),
            FromPage::StashPut { what } => self.exchange(n, talk::STASH_PUT, what, now, d),
            FromPage::StashTake { what } => self.exchange(n, talk::STASH_TAKE, what, now, d),
            FromPage::LootMove { what, n: many, take } => self.loot_asked(n, loot::LootAsk::Move { what, n: many, take }, now, d),
            FromPage::LootPour { take } => self.loot_asked(n, loot::LootAsk::Pour { take }, now, d),
            FromPage::LootLay {} => self.loot_asked(n, loot::LootAsk::Lay, now, d),
            FromPage::LootWear { id } => self.loot_asked(n, loot::LootAsk::Wear { id }, now, d),
            FromPage::LootEmpty { id } => self.loot_asked(n, loot::LootAsk::Empty { id }, now, d),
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
        if d.mode() == Mode::Bases {
            self.say_places(d);
        }
        self.say_arenas(d);
        self.say_tracks(d);
        self.tablet.say_again();
        if let Some(w) = &mut self.works {
            w.said = None;
            w.of.tells().iter().for_each(|t| d.push(t));
        }
        self.say_chart(d);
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
