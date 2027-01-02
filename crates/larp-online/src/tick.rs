//! The state machine run on the game's script threads, one step per frame.
//!
//! **The world** (whatever the server says: the story must not play because a server is down):
//!
//! - The world is up once the player ped exists, no loading screen shows and the screen is faded
//!   in, for 3 s without a break. Nothing is touched before: the prologue is what brings a new
//!   game's world up (ended earlier, the title loads forever, seen 2026-12-26).
//! - **Hand-over**, one frame: the story's scripts are *told to end* and clean up after
//!   themselves (`_REQUEST_THREAD_EXIT`, once each; `TERMINATE_THREAD` left the player in the
//!   prologue's animation and its helpers running); the gate closes, so none starts again
//!   ([`crate::gate`]); the player is given back once (the game unpaused, script cameras off,
//!   tasks cleared, position unfrozen). As VI:MP does it (`client/freeroam.h`).
//! - From then on until the next loading screen: scripts that should not run are told to end when
//!   seen (in an empty world, `LARP_ONLINE_SCRIPTS=only`, also the prologue's helpers, 3 s after
//!   they are first seen: they mostly leave alone); the game's pause is held off, with a watchdog
//!   on its clock; the map is kept open and free of the story; the police stays away until
//!   freeroam. The player
//!   is not released or moved again: doing it at every restart of the prologue is what made the
//!   character "reset all the time".
//! - A loading screen opens the gate and starts all this over. If the story ran in that loading,
//!   the player goes back to where they were.
//!
//! **The connection**:
//!
//! ```text
//! Connecting -> WaitWorld -> Arrive -> Freeroam
//!      ^           ^  (loading screen)  |
//!      |           +--------------------+
//!      +------- (not welcomed any more) --+
//! ```
//!
//! - **Arrive**: the spawn the server sent: up to 8 tries 1.5 s apart, `SET_ENTITY_COORDS_NO_OFFSET`
//!   and `START_PLAYER_TELEPORT` turn about, done when within 3 m (on the ground plan: the height
//!   is the ground's).
//! - **Menu**: with an account, before all that and whenever no character is in the world: the
//!   character menu ([`crate::menu`]) over its stage ([`crate::stage`]), also while the server
//!   does not answer. The chosen character's SPAWN comes with the server's yes.
//! - **Freeroam**: every 33 ms the own pose sent; every frame the remote peds ([`crate::remotes`])
//!   and the player's own body ([`crate::body`]), and what the player did ([`crate::deeds`]).
//!
//! Which script thread runs the step: the game mode's main script as soon as it calls (it never
//! ends), else the thread that called most often over 60 frames ([`Election`]), a story script
//! only when nobody else calls; when the owner falls silent for 90 frames, or was told to end,
//! another is elected. One step per frame.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use seventh_proto::roster::Ask;
use seventh_proto::things::Stack;
use seventh_proto::{ENTITY_PED, ENTITY_PLAYER, ENTITY_VEHICLE, Look, Pose, tdiff};

use crate::body::Body;
use crate::config::MAIN_SCRIPT;
use crate::deeds::Deeds;
use crate::shops::Shops;
use crate::gate::Rule;
use crate::keep::Saver;
use crate::menu::{Feed, Known, Wish};
use crate::natives::{Entity, Game, pose_flags};
use crate::net::{Outgoing, Shared};
use crate::cars::{self, CarInfo, Cars, View};
use crate::homes::guards::Around;
use crate::street::Street;
use crate::remotes::{Way, RemoteInfo, RemotePeds, STALE_MS, Seat};
use crate::parlour::Place;
use crate::stage::Stage;
use crate::wallet::Purse;
use crate::Config;

/// The world must be up this long without a break before the story is ended.
pub const WORLD_SETTLE_MS: u64 = 3_000;
/// A script of the prologue's that is not the story's own is left this long to leave alone.
pub const HELPER_LEAVES_MS: u64 = 3_000;
/// The scripts running are listed this often after the hand-over.
const SCAN_EVERY_MS: u64 = 100;
/// A script still running this long after it was told to end is worth a line in the log.
const STUBBORN_MS: u64 = 10_000;
/// The world not up, or the screen black, this long: said in the log.
const NOT_UP_MS: u64 = 60_000;
const BLACK_MS: u64 = 10_000;
/// Waiting this long for a SPAWN after the world is ready: freeroam where we are.
pub const SPAWN_WAIT_MS: u64 = 10_000;
pub const ARRIVE_TRIES: u8 = 8;
pub const ARRIVE_RETRY_MS: u64 = 1_500;
pub const ARRIVE_WITHIN_M: f32 = 3.0;
/// The spawn's height may be off the ground's by this much.
pub const ARRIVE_HEIGHT_M: f32 = 30.0;
/// The server says where players come in within this long; the menu's stage waits for it.
const PLACE_WAIT_MS: u64 = 3_000;
/// The way into the world is covered until the character is there, at most this long.
const COVER_MS: u64 = 20_000;
pub const POSE_EVERY_MS: u64 = 33;
/// With another player this near, every frame up to 60 a second.
const CLOSE_M: f32 = 45.0;
const CLOSE_POSE_EVERY_MS: u64 = 15;
/// In a race from farther: a second and a half apart is still a duel.
const RACE_CLOSE_M: f32 = 110.0;
/// A race has no traffic: what the game still makes around goes, this often and this far.
const CLEARS_EVERY_MS: u64 = 400;
const CLEARS_M: f32 = 260.0;
const TRACKER_MS: u64 = 200;
pub const SECOND_MS: u64 = 1_000;
/// The game timer standing still this long while the world is up: the game is paused, unpause it.
pub const PAUSE_STALL_MS: u64 = 300;
/// How far behind the shared clock the others are followed: people, who are walked there, hardly;
/// what is put in its place every frame, enough to be always between two poses.
pub const PEOPLE_DELAY_MS: u32 = 40;

/// The other players for the map: those near as they are seen, the rest as the server says. In a
/// heist only one's own side, for the others are not told; in a race only the racers.
fn others(net: &Shared, now: u64) -> Vec<crate::whereabouts::Seen> {
    if !net.state.is_welcomed() || net.choosing() {
        return Vec::new();
    }
    let heist = crate::heist::on(net).map(|h| &h.0);
    // All who are near then are racers.
    let races = crate::race::on(net).is_some();
    let t = net.server_now(now);
    let mut all: BTreeMap<u16, (String, [f32; 3])> = BTreeMap::new();
    if heist.is_none() && !races {
        all.extend(net.places.iter().filter(|p| Some(p.net) != net.my_id).map(|p| (p.net, (p.name.clone(), p.pos))));
    }
    for r in net.remotes.values().filter(|r| r.kind == seventh_proto::ENTITY_PLAYER) {
        if heist.is_some_and(|h| !h.mates.iter().any(|m| m.net == r.net)) {
            continue;
        }
        if let Some(pose) = t.and_then(|t| r.timeline.at(t.wrapping_sub(PEOPLE_DELAY_MS))) {
            all.insert(r.net, (r.name.clone(), pose.pos));
        }
    }
    all.into_iter().map(|(net, (name, pos))| (net, name, pos)).collect()
}
pub const SMOOTH_DELAY_MS: u32 = 70;
const ELECTION_WINDOW_FRAMES: u32 = 60;
const ELECTION_SILENCE_FRAMES: u32 = 90;
/// After an owner was told to end: the others are already calling, no need to count for long.
const ELECTION_SHORT_FRAMES: u32 = 5;
/// While another thread owns the tick, the main script is looked for once in so many frames.
const MAIN_LOOK_FRAMES: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Connecting,
    WaitWorld,
    Menu,
    Arrive(Trip),
    Freeroam,
}

/// The player on the way to a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trip {
    target: [f32; 4],
    pub tries: u8,
    next: u64,
}

impl Trip {
    pub fn to(target: [f32; 4], now: u64) -> Trip {
        Trip { target, tries: 0, next: now }
    }

    /// One try when it is due. Over within 3 m (`Some(true)`) or after 8 tries.
    pub fn step(&mut self, g: &mut impl Game, ped: Entity, now: u64) -> Option<bool> {
        if now < self.next {
            return None;
        }
        let target = self.target;
        let dist = g.coords(ped).map(|p| {
            let flat = (p[0] - target[0]).hypot(p[1] - target[1]);
            if (p[2] - target[2]).abs() <= ARRIVE_HEIGHT_M { flat } else { flat.max((p[2] - target[2]).abs()) }
        });
        // Through a ground that was not there yet: put back over it, which is there by now.
        let falls = self.tries > 0
            && g.coords(ped).is_some_and(|p| p[2] < target[2] - ARRIVE_WITHIN_M && g.ground([p[0], p[1], p[2] + 0.5]).is_none());
        if self.tries > 0 && !falls && dist.is_some_and(|d| d <= ARRIVE_WITHIN_M) {
            tracing::info!("online: arrived after {} tr{}", self.tries, if self.tries == 1 { "y" } else { "ies" });
            return Some(true);
        }
        if self.tries >= ARRIVE_TRIES {
            let far = dist.unwrap_or(f32::NAN);
            tracing::warn!("online: still {far:.0} m away after {} tries: staying here", self.tries);
            return Some(false);
        }
        let pos = [target[0], target[1], target[2]];
        if self.tries % 2 == 0 {
            g.set_coords_no_offset(ped, pos);
            g.set_heading(ped, target[3]);
        } else {
            g.player_teleport(pos, target[3]);
        }
        (self.tries, self.next) = (self.tries + 1, now + ARRIVE_RETRY_MS);
        None
    }
}

/// What a script thread is to the election.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Told to end: never.
    Leaving,
    /// The story's: only when nobody else calls.
    Story,
    Other,
    /// The game mode's main script: at once.
    Main,
}

/// Which script thread owns the tick.
#[derive(Debug, Default)]
pub struct Election {
    started: Option<u32>,
    owner: Option<(u32, u32, Kind)>,
    seen: BTreeMap<u32, (Kind, u32, u32)>,
    short: bool,
}

impl Election {
    /// Whether the call from `script` at `frame` runs the step.
    pub fn accepts(&mut self, frame: u32, script: u32, kind: Kind) -> bool {
        if kind == Kind::Leaving {
            return false;
        }
        if kind == Kind::Main {
            self.own(frame, script, kind);
            return true;
        }
        if let Some((id, last_seen, _)) = self.owner {
            if id == script {
                self.owner = Some((id, frame, kind));
                return true;
            }
            if frame.wrapping_sub(last_seen) < ELECTION_SILENCE_FRAMES {
                return false;
            }
            self.owner = None;
        }
        let start = *self.started.get_or_insert(frame);
        let seen = self.seen.entry(script).or_insert((kind, 0, 0));
        if seen.1 == 0 || seen.2 != frame {
            seen.1 += 1;
            seen.2 = frame;
        }
        let window = if self.short { ELECTION_SHORT_FRAMES } else { ELECTION_WINDOW_FRAMES };
        if frame.wrapping_sub(start) < window {
            return false;
        }
        let Some((&best, &(kind, ..))) = self.seen.iter().max_by_key(|(id, (kind, count, _))| (*kind, *count, Reverse(**id)))
        else {
            return false;
        };
        self.own(frame, best, kind);
        best == script
    }

    fn own(&mut self, frame: u32, script: u32, kind: Kind) {
        self.owner = Some((script, frame, kind));
        self.seen.clear();
        self.started = None;
        self.short = false;
    }

    /// `script` was told to end: if it owns the tick, the next one is found quickly.
    pub fn leaves(&mut self, script: u32) {
        self.seen.remove(&script);
        if self.owner.is_some_and(|o| o.0 == script) {
            self.owner = None;
            self.started = None;
            self.short = true;
        }
    }

    pub fn owner(&self) -> Option<u32> {
        self.owner.map(|o| o.0)
    }

    fn owner_is_main(&self) -> bool {
        self.owner.is_some_and(|o| o.2 == Kind::Main)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub steps: u64,
    pub poses_sent: u64,
    pub arrivals: u32,
    /// Scripts told to end.
    pub scripts_ended: u32,
    /// Times the player was given back.
    pub releases: u32,
    pub unpauses: u32,
}

/// A script told to end.
#[derive(Clone, Copy, Debug)]
struct Asked {
    hash: u32,
    at: u64,
    said: bool,
}

pub struct Machine {
    pub phase: Phase,
    election: Election,
    last_frame: Option<u32>,
    /// Each thread's script, looked up once.
    hashes: BTreeMap<u32, u32>,
    rule: Rule,

    // The world.
    ped_since: Option<u64>,
    up_since: Option<u64>,
    said_not_up: bool,
    /// When this world was taken over from the story.
    handed_at: Option<u64>,
    asked: BTreeMap<u32, Asked>,
    /// Scripts that should not be there but may leave alone: when first seen.
    helpers: BTreeMap<u32, u64>,
    next_scan: u64,
    black_since: Option<u64>,
    /// The game timer last read and when (wall ms) it last changed.
    timer_seen: Option<(u32, u64)>,
    last_second: u64,
    /// The thread set not to pause with the game.
    unpausable: Option<u32>,
    /// Where the player last was in freeroam: where they go back to if a loading replays the story.
    home: Option<[f32; 4]>,
    go_home: bool,

    // The connection.
    /// The SPAWN count acted on.
    spawn_seen: u32,
    scripts_logged: bool,
    last_pose_at: u64,
    /// Whether the server was told the player is dead: it lets the game bring them back elsewhere.
    vital: crate::fight::Vital,
    prev_pos: Option<([f32; 3], u64)>,
    peds_enabled: bool,
    fallback_known: bool,
    cars: Cars,
    street: Street,
    theft: crate::theft::Theft,
    pub peds: RemotePeds,
    /// The people of a street another game makes.
    passers: RemotePeds,
    poses: crate::pose::Poses,
    arms: crate::arms::Arms,
    fight: crate::fight::Fight,
    body: Body,
    manner: crate::manner::Keeper,
    /// The walks and moods the panel lists.
    lister: crate::manner::Lister,
    /// What the player changed on the character, on its way to the server.
    saver: Saver,
    purse: Purse,
    /// What the character owns, on its body and on its way to the server.
    things: crate::things::Keeper,
    fittings: crate::fittings::Fittings,
    sender: crate::things::Sender,
    marks: crate::marks::Marks,
    wear: crate::wear::Wear,
    bag_at: u64,
    /// The character in the world last.
    was: i64,
    deeds: Deeds,
    /// They may come, as the game was last told.
    police: bool,
    tracker_at: u64,
    shops: Shops,
    probe: crate::house::probe::Probe,
    night: crate::house::night::Night,
    skies: crate::sky::Skies,
    homes: crate::homes::Homes,
    heist: crate::heist::Heist,
    race: crate::race::Race,
    haul: crate::haul::Haul,
    tow: crate::tow::Tow,
    rob: crate::rob::Rob,
    fence: crate::yas::Fence,
    deal: crate::deal::Deal,
    raid: crate::raid::Raid,
    cleared_at: u64,
    powers: crate::powers::Powers,
    films: crate::film::Films,
    stage: Stage,
    parlour: crate::parlour::Parlour,
    display: crate::display::Display,
    wish: Wish,
    booth: crate::photo::Booth,
    menu_since: u64,
    /// Chosen, and on the way in since then.
    entering: Option<u64>,
    /// The map of the menu, once read kept.
    relief: crate::relief::Relief,
    pub stats: Stats,
    /// Our own last position, for the overlay (distance, players in range).
    pub my_pos: Option<[f32; 3]>,
}

impl Machine {
    pub fn new(cfg: &Config) -> Machine {
        Machine {
            phase: Phase::Connecting,
            election: Election::default(),
            last_frame: None,
            hashes: BTreeMap::new(),
            rule: Rule::of(cfg),
            ped_since: None,
            up_since: None,
            said_not_up: false,
            handed_at: None,
            asked: BTreeMap::new(),
            helpers: BTreeMap::new(),
            next_scan: 0,
            black_since: None,
            timer_seen: None,
            last_second: 0,
            unpausable: None,
            home: None,
            go_home: false,
            spawn_seen: 0,
            scripts_logged: false,
            last_pose_at: 0,
            vital: Default::default(),
            prev_pos: None,
            peds_enabled: cfg.peds,
            fallback_known: false,
            cars: Cars::default(),
            street: Street::default(),
            theft: Default::default(),
            peds: RemotePeds::new(cfg.model),
            passers: RemotePeds::default(),
            poses: Default::default(),
            arms: Default::default(),
            fight: Default::default(),
            body: Body::new(if cfg.model == 0 { Look::default() } else { Look::plain(cfg.model) }),
            manner: Default::default(),
            lister: Default::default(),
            saver: Saver::default(),
            purse: Purse::default(),
            things: Default::default(),
            fittings: Default::default(),
            sender: Default::default(),
            marks: Default::default(),
            wear: Default::default(),
            bag_at: 0,
            was: 0,
            deeds: Deeds::default(),
            police: false,
            tracker_at: 0,
            shops: Shops::default(),
            probe: Default::default(),
            night: Default::default(),
            skies: Default::default(),
            homes: Default::default(),
            heist: Default::default(),
            race: Default::default(),
            haul: Default::default(),
            tow: Default::default(),
            rob: Default::default(),
            fence: Default::default(),
            deal: Default::default(),
            raid: Default::default(),
            cleared_at: 0,
            powers: Default::default(),
            films: Default::default(),
            stage: Stage::default(),
            parlour: Default::default(),
            display: Default::default(),
            wish: Wish::default(),
            booth: crate::photo::Booth::new(cfg.photos.clone()),
            menu_since: 0,
            entering: None,
            relief: Default::default(),
            stats: Stats::default(),
            my_pos: None,
        }
    }

    /// After the last error there may be: the player's body is not left held somewhere.
    pub fn let_go(&mut self, g: &mut impl Game) {
        self.homes.let_go(g);
    }

    /// Whether the player has the world: the story is over and the map key is ours.
    pub fn in_world(&self) -> bool {
        self.handed_at.is_some()
    }

    pub fn owner_thread(&self) -> Option<u32> {
        self.election.owner()
    }

    /// One call from a script thread: a step if this is the frame's first call from the owner.
    pub fn step(&mut self, g: &mut impl Game, now: u64, net: &Shared, out: &mut Vec<Outgoing>) {
        let Some(frame) = g.frame_count() else { return };
        let stepped = self.last_frame == Some(frame);
        if stepped && (self.election.owner_is_main() || frame % MAIN_LOOK_FRAMES != 0) {
            return;
        }
        let Some(thread) = g.this_thread() else { return };
        let kind = self.kind(g, thread);
        if stepped {
            if kind == Kind::Main {
                self.election.accepts(frame, thread, kind);
            }
            return;
        }
        if !self.election.accepts(frame, thread, kind) {
            return;
        }
        self.last_frame = Some(frame);
        self.stats.steps += 1;
        if self.unpausable != Some(thread) {
            self.unpausable = Some(thread);
            g.keep_this_script_running();
            let hash = self.hashes.get(&thread).copied().unwrap_or(0);
            tracing::info!("online: tick on script {hash:08x} (thread {thread}), set not to pause with the game");
        }
        self.run(g, now, net, out);
        // Here, for all the ways out of an interior end up here.
        self.showcase(g, now);
        if self.parlour.is_on() {
            crate::house::stay_in();
        }
        let inside = self.homes.away() || self.probe.away() || self.parlour.is_on();
        self.night.step(g, now, inside);
        if self.handed_at.is_some() {
            let t = net.server_now(now);
            self.skies.step(g, now, self.films.sky(net.sky.as_ref(), t).as_ref(), t, inside);
            let seen = if self.phase == Phase::Freeroam { others(net, now) } else { Vec::new() };
            g.show_players(now, &seen);
        }
    }

    fn kind(&mut self, g: &mut impl Game, thread: u32) -> Kind {
        if self.asked.contains_key(&thread) {
            return Kind::Leaving;
        }
        let hash = match self.hashes.get(&thread) {
            Some(&h) => h,
            None => {
                let h = g.hash_of_thread(thread);
                if h != 0 {
                    self.hashes.insert(thread, h);
                }
                h
            }
        };
        if hash == MAIN_SCRIPT {
            Kind::Main
        } else if self.rule.is_story(hash) {
            Kind::Story
        } else {
            Kind::Other
        }
    }

    /// An administrator's flight and the rest, before anything else moves the player: their body is
    /// theirs again by then.
    fn empower(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>, loading: bool, net: &Shared, out: &mut Vec<Outgoing>) {
        let here = crate::powers::Here {
            admin: net.state.is_welcomed() && net.playing.is_some() && crate::homes::is_admin(),
            gone: loading || self.handed_at.is_none() || net.choosing() || self.phase == Phase::Menu,
            moved: net.state.is_welcomed() && (self.phase != Phase::Freeroam || net.spawn.is_some_and(|s| s.1 != self.spawn_seen)),
            inside: self.homes.away() || !self.probe.is_idle(),
            draws: self.homes.draws_outside(),
        };
        let mut asked = crate::powers::Asked::take(now);
        if self.films.rolls() {
            asked.hands = Default::default();
        }
        self.powers.step(g, now, ped, net, here, asked, &self.cars, out);
        self.powers.show();
        let busy = here.gone || here.inside || here.draws || self.parlour.is_on() || self.display.is_on();
        let films = crate::film::Here { admin: here.admin, busy, flying: self.powers.flies() };
        self.films.step(g, now, ped, films, crate::film::take_cuts());
        self.films.show();
        let dead = ped.is_some_and(|p| g.is_dead(p));
        let free = !here.gone && self.handed_at.is_some();
        if self.heist.hold(g, now, ped, dead, free, net) | self.race.hold(g, now, ped, free, net) {
            // Nothing of the city is offered while it lasts, and one comes on foot.
            if let Some((ped, car)) = ped.and_then(|p| Some((p, g.vehicle_of(p)?))) {
                g.leave(ped, car, crate::homes::garage::AT_ONCE);
            }
            crate::phone::close();
            self.shops.forget();
            self.rob.hush();
            g.hands_off(now, false);
            self.homes.hush();
        }
        self.fight.spared = self.powers.spares() || here.draws;
    }

    fn run(&mut self, g: &mut impl Game, now: u64, net: &Shared, out: &mut Vec<Outgoing>) {
        let ped = g.player_ped().filter(|&p| g.entity_exists(p));
        let loading = g.loading_screen();
        self.empower(g, now, ped, loading, net, out);
        if loading {
            self.world_gone(g);
        }
        self.world(g, now, ped, loading);
        self.peds.sweep(g, now);
        self.passers.sweep(g, now);
        self.cars.sweep(g, now);
        g.upkeep(now);
        if net.state.is_welcomed()
            && let Some((number, ask)) = self.saver.step(now, net.saved.as_ref())
        {
            out.push(Outgoing::Ask { number, ask });
        }
        if net.state.is_welcomed()
            && let Some(report) = self.sender.step(now, net.session, net.things_kept)
        {
            out.push(Outgoing::Things(report));
        }

        if net.choosing() {
            self.homes.leave(g, ped);
            if let (Some(_), Some(ped)) = (self.handed_at, ped) {
                self.choose(g, now, ped, net, out);
            }
            return;
        }
        if self.phase == Phase::Menu {
            self.chosen(g, now);
        }
        if let Some(c) = &net.playing {
            if std::mem::replace(&mut self.was, c.id) != c.id {
                self.body.another();
            }
            self.body.become_(self.saver.look_of(c.id).unwrap_or(c.look));
            self.body.carry(net.kit.bag.map_or(0, |b| b as u8));
        }
        if let Some(since) = self.entering {
            let there = self.phase == Phase::Freeroam && self.body.settled();
            let over = there || now.saturating_sub(since) >= COVER_MS;
            g.menu((!over).then_some(Feed::Entering));
            if over {
                self.entering = None;
            }
        }

        if !net.state.is_welcomed() {
            self.homes.lost();
            // One who is in an interior stays in it, and goes on drawing.
            if let Some(ped) = ped.filter(|_| self.homes.away() && self.handed_at.is_some()) {
                self.homes.frame(g, now, ped, net, false, out);
            }
            if self.phase != Phase::Connecting {
                tracing::info!("online: not connected: waiting for the server");
                self.poses.clear();
                self.fight.clear(g);
                self.peds.clear(g);
                self.passers.clear(g);
                self.no_street(g);
                self.theft.clear(g);
                self.cars.clear(g);
                self.haul.lost(g, now);
                self.tow.clear();
                self.phase = Phase::Connecting;
                // The next session starts from a living player.
                self.vital = Default::default();
            }
            return;
        }
        if self.phase == Phase::Connecting {
            self.phase = Phase::WaitWorld;
        }
        let (Some(handed_at), Some(ped)) = (self.handed_at, ped) else { return };
        self.homes.hear(g, now, net);
        if self.phase == Phase::WaitWorld {
            match net.spawn {
                Some((target, seq)) if seq != self.spawn_seen => {
                    self.spawn_seen = seq;
                    self.homes.go_out(g, Some(ped));
                    self.go_home = false;
                    tracing::info!("online: world ready: going to the spawn");
                    self.phase = Phase::Arrive(Trip::to(target, now));
                }
                _ if self.go_home && self.home.is_some() => {
                    self.go_home = false;
                    tracing::info!("online: the story ran again in a loading: going back to where the player was");
                    self.phase = Phase::Arrive(Trip::to(self.home.unwrap_or_default(), now));
                }
                // Nowhere to stay: there is only the menu's room.
                Some((target, _)) if self.parlour.is_on() => self.phase = Phase::Arrive(Trip::to(target, now)),
                Some(_) => self.enter_freeroam(g, ped),
                None if self.parlour.is_on() => {
                    if let Some(to) = net.place.or(self.home).filter(|_| now.saturating_sub(handed_at) >= SPAWN_WAIT_MS) {
                        self.phase = Phase::Arrive(Trip::to(to, now));
                    }
                }
                None if now.saturating_sub(handed_at) >= SPAWN_WAIT_MS => {
                    tracing::warn!("online: no spawn from the server after {} s: freeroam here", SPAWN_WAIT_MS / 1000);
                    self.enter_freeroam(g, ped);
                }
                None => {}
            }
        } else if self.phase == Phase::Freeroam
            && let Some((target, seq)) = net.spawn
            && seq != self.spawn_seen
        {
            self.spawn_seen = seq;
            if !self.homes.takes(target, now) {
                tracing::info!("online: a new spawn from the server: going there");
                self.homes.go_out(g, Some(ped));
                self.phase = Phase::Arrive(Trip::to(self.homes.outside(target), now));
            }
        }
        match self.phase {
            Phase::Connecting | Phase::WaitWorld | Phase::Menu => {}
            Phase::Arrive(mut trip) => {
                let over = trip.step(g, ped, now);
                self.phase = Phase::Arrive(trip);
                if over == Some(false) && self.parlour.is_on() {
                    self.phase = Phase::Arrive(Trip::to(trip.target, now));
                } else if let Some(there) = over {
                    self.stats.arrivals += there as u32;
                    self.enter_freeroam(g, ped);
                }
            }
            Phase::Freeroam => {
                g.no_phone();
                let dead = g.is_dead(ped);
                let health = g.health_of(ped).map(|h| h.0);
                out.extend(self.vital.tell(now, dead, health).map(|data| Outgoing::Node { node: seventh_proto::NODE_HEALTH, data }));
                if let Some(home) = self.probe.step(&mut self.homes.scene, g, now, ped) {
                    self.phase = Phase::Arrive(Trip::to(home, now));
                    return;
                }
                if self.probe.away() {
                    crate::house::stay_in();
                }
                if self.probe.is_idle() {
                    self.homes.rides = g.vehicle_of(ped).map(|car| (car, self.cars.net_of(car)));
                    self.homes.owns(net.playing.as_ref().and_then(|c| self.things.owned(c.id)));
                    self.homes.find_boot(g, now, ped, |car| self.cars.net_of(car));
                    self.homes.frame(g, now, ped, net, !self.plays(), out);
                    if let Some(car) = self.homes.left.take() {
                        self.cars.give_up(car, out);
                    }
                    self.theft.shut = self.homes.standing();
                    self.cars.shut.clone_from(&self.theft.shut);
                    let own: Vec<u32> = net.playing.as_ref().and_then(|c| self.things.owned(c.id)).map(|t| t.weapons.keys().copied().collect()).unwrap_or_default();
                    self.heist.step(g, now, ped, dead, own.into_iter(), net, out);
                    self.race.step(g, now, ped, dead, net, &self.cars, out);
                    let busy = self.plays();
                    self.haul.step(g, now, ped, dead, busy, net, &mut self.cars, &mut self.tow, out);
                    let homes = &self.homes;
                    self.raid.step(g, now, ped, dead, busy, net, |at| homes.to_raid(at), out);
                    if let Some(back) = self.homes.trip.take() {
                        self.phase = Phase::Arrive(Trip::to(back, now));
                        return;
                    }
                }
                if let Some(to) = crate::phone::way() {
                    g.set_waypoint(to);
                }
                if let Some(at) = self.my_pos {
                    crate::rings::step(g, now, [at[0], at[1], at[2] - 1.0]);
                }
                let indoors = self.homes.away();
                if indoors {
                    self.no_street(g);
                    self.theft.clear(g);
                    self.rob.hush();
                    g.hands_off(now, false);
                    self.fence.clear(g);
                    self.deal.clear(g, now);
                } else if let (Some(at), false) = (self.my_pos, dead) {
                    self.theft.step(g, now, ped, at);
                }
                if !self.probe.away() && now.saturating_sub(self.last_pose_at) >= if self.cars.close { CLOSE_POSE_EVERY_MS } else { POSE_EVERY_MS } {
                    self.last_pose_at = now;
                    if let Some(p) = self.own_pose(g, ped, now) {
                        out.push(Outgoing::Move(p));
                        self.stats.poses_sent += 1;
                    }
                }
                if self.peds_enabled {
                    if !self.fallback_known
                        && let Some(model) = g.model_of(ped)
                    {
                        // The model of our own body is loaded and surely a ped's.
                        self.fallback_known = true;
                        self.peds.set_fallback(model);
                    }
                    crate::house::signals(net.offset);
                    if let (Some(at), true) = (self.my_pos, net.playing.is_some() || !net.account) {
                        let view = car_view(net, now);
                        if self.race.is_on() {
                            self.clear_way(g, now, at);
                        } else if let Some(me) = net.my_id.filter(|_| !indoors) {
                            let others = players(net, now);
                            self.street.step(g, now, ped, (me, at), &others, &mut self.passers, &view, &mut self.cars, out);
                            let hits = std::mem::take(&mut self.fight.on_ours);
                            let mut around = Around { street: &mut self.street, passers: &mut self.passers, hits };
                            self.homes.guard(g, now, Some((ped, at, dead)), &mut around, out);
                            self.fight.foes = self.homes.foes();
                        }
                        self.tow.step(g, now, ped, &mut self.cars, &view, out);
                        self.cars.update(g, now, ped, at, &view, out);
                        if cars::asked_in() && g.vehicle_of(ped).is_none() && !self.cars.hop_in(g, ped, at, &view) {
                            crate::shops::tell_player("Aucun véhicule avec un joueur et une place libre à côté de toi.");
                        }
                    }
                    let off = |p: [f32; 3], q: [f32; 3]| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt();
                    let nearest = self.my_pos.and_then(|me| players(net, now).iter().map(|p| off(p.1, me)).min_by(f32::total_cmp));
                    self.cars.close = nearest.is_some_and(|m| m <= if self.race.is_on() { RACE_CLOSE_M } else { CLOSE_M });
                    out.extend(self.poses.own(g, now, net, ped, dead, nearest).map(Outgoing::Bones));
                    let mut infos = remote_infos(net, now, &self.cars, ENTITY_PLAYER);
                    nearest_first(&mut infos, self.my_pos);
                    self.poses.clock(now, net, &mut infos);
                    self.peds.posed = infos.iter().map(|i| i.net).filter(|&n| self.poses.moves(n)).collect();
                    self.peds.resting = infos.iter().filter(|i| i.pose.is_some_and(|p| p.vel == [0.0; 3] && self.homes.seats(p.pos))).map(|i| i.net).collect();
                    self.peds.lags = net.server_now(now).map_or_else(Default::default, |t| infos.iter().map(|i| (i.net, self.poses.lag(i.net, t))).collect());
                    self.peds.aiming = net.weapons.iter().filter(|(_, w)| w.1 && g.is_gun(w.0)).map(|(&n, _)| n).collect();
                    self.peds.update(g, now, &infos);
                    self.poses.show(g, now, net, &self.peds);
                    if self.fight.look(g, now, ped, dead) {
                        self.arms.hurry();
                    }
                    out.extend(self.arms.step(g, now, net, ped, &self.peds, &self.passers));
                    self.fight.step(g, now, net, ped, dead, &mut self.peds, &mut self.passers, out);
                    let mut infos = remote_infos(net, now, &self.cars, ENTITY_PED);
                    nearest_first(&mut infos, self.my_pos);
                    // Those of the street hold nothing.
                    self.passers.aiming = net.weapons.iter().filter(|(_, w)| w.1).map(|(&n, _)| n).collect();
                    self.passers.update(g, now, &infos);
                }
                self.body.step(g, now, ped);
                if let (Some(look), Some(c)) = (self.body.take_new_look(), &net.playing) {
                    tracing::info!("online: the player changed their look: sent to the server");
                    self.saver.keep(c.id, look);
                }
                if let Some(c) = net.playing.as_ref().filter(|_| self.body.settled()) {
                    self.manner.own(g, now, ped, c.manner);
                    if let Some((walks, moods)) = self.lister.step(g, now, ped) {
                        crate::hub::set_manners(walks, moods);
                    }
                    self.purse.barred = net.kit.bag.is_none() && self.deeds.in_a_place() && !self.plays();
                    let has = self.saver.money_of(c.id).unwrap_or((c.money, net.dues_in));
                    if let Some(money) = self.purse.step(g, now, c.id, ped, has, &net.dues) {
                        self.saver.keep_money(c.id, money);
                    }
                    if !indoors && !self.plays() {
                        out.extend(self.deeds.step(g, now, ped).into_iter().map(Outgoing::Deed));
                    }
                    if self.heist.is_on() {
                        // What is on the body is lent: nothing of it is told, and their own comes back after.
                        self.things.off();
                        self.fittings.off();
                    } else {
                        self.belongings(g, now, c.id, ped, net, out);
                        self.fittings.step(g, now, c.id, ped, self.shops.counter(now), net, out);
                    }
                } else {
                    // Another body may come under the same handle.
                    (self.manner, self.lister) = Default::default();
                }
                if !self.body.changed() {
                    self.things.off();
                    self.marks.off();
                    self.wear.off();
                }
                let ours = net.playing.is_some() && self.body.settled();
                if !self.plays() {
                    if let (Some(at), false) = (self.my_pos, indoors) {
                        self.fence.step(g, now, at, &net.fence);
                        self.deal.step(g, now, at, &net.deal, self.homes.things_laid());
                        let mut around = crate::rob::Around { theft: &mut self.theft, cars: &self.cars, deeds: &mut self.deeds };
                        self.rob.step(g, now, ped, at, dead, net, &mut around, out);
                    }
                    self.shops.fence(&net.fence, &net.kit);
                    self.shops.deal(&net.deal);
                    out.extend(self.shops.step(g, now, ped, &mut self.body, ours, &net.teller).into_iter().map(Outgoing::Call));
                }
            }
        }
    }

    /// What a shop shows in three dimensions, for as long as its list is offered.
    fn showcase(&mut self, g: &mut impl Game, now: u64) {
        let free = self.phase == Phase::Freeroam && !self.homes.away() && !self.probe.away() && !self.homes.draws();
        let want = if free { crate::showcase::want() } else { None };
        let ped = g.player_ped();
        let aspect = crate::homes::page::aspect();
        let shows = self.display.step(g, now, ped, self.body.look(), aspect, want.as_ref());
        if want.is_some() {
            crate::showcase::told(shows);
        }
    }

    /// What the character owns, and what the inventory menu puts on and takes off.
    fn belongings(&mut self, g: &mut impl Game, now: u64, id: i64, ped: Entity, net: &Shared, out: &mut Vec<Outgoing>) {
        if !self.body.changed() {
            return;
        }
        let held = self.chest(g, now, id, ped, net, out);
        if now >= self.bag_at && !held {
            self.bag_at = now + crate::things::PASS_MS;
            let bag = g.belongings();
            if let Some(bag) = &bag {
                self.marks.read(g, now, ped, &self.body, bag);
            }
            // Without the server's list nothing is known of what is theirs.
            if let Some((_, has)) = net.things.as_ref().filter(|t| t.0 == id) {
                let has = self.sender.of(id).unwrap_or(has).clone();
                if let Some(owns) = self.things.step(g, now, id, ped, &has, bag.as_ref()) {
                    self.sender.keep(id, owns);
                }
            }
        }
        self.marks.step(g, now, ped, &mut self.body);
        out.extend(self.wear.step(g, now, id, ped, &mut self.body, &net.teller, self.marks.take_clothes()).map(Outgoing::Call));
    }

    /// What goes in a storage or comes out of it; true: the character's things are as the
    /// server is about to say, and nothing is told of them.
    fn chest(&mut self, g: &mut impl Game, now: u64, id: i64, ped: Entity, net: &Shared, out: &mut Vec<Outgoing>) -> bool {
        use crate::chest::{Lane, Next, Wants, next, send};
        let during = (net.session, id);
        match next(now, during) {
            Next::Nothing => return false,
            Next::Waiting => {}
            Next::Wants(what) => {
                // The last of what was said is kept by the server, and nothing more is said.
                if self.things.is_settled(id) && self.sender.of(id).is_none() {
                    let bare = matches!(what, Wants::Lay(w) if self.things.shares_rounds(g, ped, w));
                    let most = if let Wants::Take(item, n) = what { self.things.takes(g, ped, item).filter(|m| *m < n) } else { None };
                    out.extend(send(during, bare, most).map(|(lane, call)| match lane {
                        Lane::Phone => Outgoing::Call(call),
                        Lane::Home => Outgoing::Home(call),
                    }));
                }
            }
            Next::Done(change) => {
                if let Some(w) = change.gone {
                    self.things.lay(g, ped, w);
                }
                if let Some(got) = change.got {
                    self.things.take(got.weapon, got.rounds);
                }
                if let Some(s) = change.stack {
                    let less = self.things.owned(id).and_then(|t| t.stacks.get(&s.item)).is_some_and(|k| s.n <= k.n);
                    if less {
                        self.things.lay_stack(g, s.item, s.n);
                    } else {
                        self.things.take_stack(g, ped, s.item, Stack { slot: s.slot, n: s.n });
                    }
                }
                return false;
            }
            Next::Lost => {
                tracing::warn!("online: things: cut while something went in or out of a storage: the server's list is taken");
                self.things.restart();
                self.sender.forget(id);
                return false;
            }
        }
        true
    }

    /// In a game or a race: nothing of the city is for them then.
    fn plays(&self) -> bool {
        self.heist.is_on() || self.race.is_on()
    }

    /// The street is this game's own again, and none of the guards it makes is here.
    fn no_street(&mut self, g: &mut impl Game) {
        let mut around = Around { street: &mut self.street, passers: &mut self.passers, hits: Vec::new() };
        self.homes.guard(g, 0, None, &mut around, &mut Vec::new());
        self.street.clear(g);
    }

    /// The way of a race: nobody and nothing of the city on it.
    fn clear_way(&mut self, g: &mut impl Game, now: u64, at: [f32; 3]) {
        self.no_street(g);
        g.fill_streets(0.0);
        if now.saturating_sub(self.cleared_at) < CLEARS_EVERY_MS {
            return;
        }
        self.cleared_at = now;
        let Some(near) = g.streets(at, CLEARS_M) else { return };
        let ours: Vec<Entity> = near.iter().map(|n| n.handle).filter(|h| self.cars.has(*h) || self.race.car() == Some(*h)).collect();
        if near.len() > ours.len() {
            g.empty_streets(at, CLEARS_M, &ours);
        }
    }

    /// One frame of the character menu.
    fn choose(&mut self, g: &mut impl Game, now: u64, ped: Entity, net: &Shared, out: &mut Vec<Outgoing>) {
        if self.phase != Phase::Menu {
            tracing::info!("online: the character menu");
            self.poses.clear();
            self.fight.clear(g);
            self.peds.clear(g);
            self.passers.clear(g);
            self.no_street(g);
            self.theft.clear(g);
            self.cars.clear(g);
            self.haul.lost(g, now);
            self.tow.clear();
            self.phase = Phase::Menu;
            self.menu_since = now;
            self.entering = None;
            self.wish = Wish::default();
            // The character that comes in next is alive.
            self.vital = Default::default();
        }
        let outside = self.stage.is_open() || net.place.is_some() || now.saturating_sub(self.menu_since) >= PLACE_WAIT_MS;
        let (look, view) = (self.wish.look.as_ref(), self.wish.view);
        let seen = match self.parlour.step(&mut self.homes.scene, g, now) {
            Place::Room(at) => self.stage.step(g, now, ped, Some(at), true, look, view),
            Place::Outside if outside => self.stage.step(g, now, ped, net.place, false, look, view),
            _ => Default::default(),
        };
        // The person shown is the one of the last wish.
        let still = seen.ready && !seen.busy && seen.posed && seen.failed.is_none();
        let who = self.wish.photo_of.as_ref().filter(|(_, look)| still && look.model == seen.model);
        self.booth.step(now, who.map(|(id, look)| (*id, look)), crate::photo::take);
        // Only a character that never played needs the map.
        if !net.starts.fresh.is_empty() && !net.starts.places.is_empty() && !self.relief.is_whole() {
            self.relief.step(|x, y| g.far_height(x, y));
        }
        let known = Known {
            roster: net.roster.clone(),
            starts: net.starts.clone(),
            relief: self.relief.drawing.clone(),
            answer: net.answer.clone(),
            trouble: crate::ui::trouble(&net.state, net.socket_error.as_deref()),
            seen,
            colours: self.wish.colours_of.map(|item| (item, g.colours_of(item))),
        };
        self.wish = g.menu(Some(Feed::Choosing(known)));
        if let Some((number, ask)) = self.wish.ask.take() {
            if let Ask::Play { .. } | Ask::PlayAt { .. } | Ask::Change { .. } = ask {
                self.saver.forget();
            }
            out.push(Outgoing::Ask { number, ask });
        }
    }

    /// A character goes into the world: the stage is cleared, the way there covered.
    fn chosen(&mut self, g: &mut impl Game, now: u64) {
        if let Some(late) = self.stage.close(g) {
            self.peds.abandon(late);
        }
        // There is nothing under the room, and it goes once they are in the world.
        if let Some(ped) = g.player_ped().filter(|_| self.parlour.is_on()) {
            g.freeze(ped, true);
        }
        self.phase = Phase::Connecting;
        self.entering = Some(now);
    }

    // ---- the world -----------------------------------------------------------------------------

    /// A loading screen: the next world is the story's until it is up.
    fn world_gone(&mut self, g: &mut impl Game) {
        g.refuse_scripts(false);
        g.hold_pause(false);
        g.map_key(false, false);
        self.up_since = None;
        self.timer_seen = None;
        if self.handed_at.take().is_none() {
            return;
        }
        tracing::info!("online: loading screen: waiting for the world again");
        self.asked.clear();
        self.helpers.clear();
        self.hashes.clear();
        self.black_since = None;
        self.poses.clear();
        self.fight.clear(g);
        self.peds.clear(g);
        self.passers.clear(g);
        self.no_street(g);
        self.theft.clear(g);
        self.cars.clear(g);
        self.body.world_gone();
        self.things.off();
        self.marks.off();
        self.shops.forget();
        self.probe.world_gone(&mut self.homes.scene);
        self.homes.world_gone(g);
        self.stage.world_gone(g);
        self.parlour.leave(&mut self.homes.scene);
        self.display.world_gone(g);
        self.heist.world_gone();
        self.race.world_gone();
        self.haul.world_gone();
        self.tow.clear();
        self.rob.world_gone();
        self.fence.world_gone();
        self.deal.world_gone();
        g.world_gone();
        if self.phase != Phase::Connecting {
            self.phase = Phase::WaitWorld;
        }
    }

    fn world(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>, loading: bool) {
        let shown = !loading && !g.screen_faded_out() && g.screen_faded_in();
        if self.handed_at.is_none() {
            let Some(ped) = ped else {
                self.up_since = None;
                return;
            };
            let ped_since = *self.ped_since.get_or_insert(now);
            if !shown {
                self.up_since = None;
                if !self.said_not_up && now.saturating_sub(ped_since) >= NOT_UP_MS {
                    self.said_not_up = true;
                    tracing::warn!(
                        "online: the world is not up 60 s after the player exists (loading screen {}): the story is not ended until it is",
                        if loading { "on" } else { "off, the screen black" }
                    );
                }
                return;
            }
            if now.saturating_sub(*self.up_since.get_or_insert(now)) < WORLD_SETTLE_MS {
                return;
            }
            self.hand_over(g, now, ped);
        } else if now >= self.next_scan {
            self.scan(g, now);
        }
        // After a death the screen goes black: the world stays ours.
        self.watch_black(now, shown);
        self.watch_pause(g, now);
        g.no_solo(ped);
        // The GPS tracker of the dear vehicles calls the police and shows as soon as one is stolen.
        if let Some(ped) = ped
            && now >= self.tracker_at
        {
            self.tracker_at = now + TRACKER_MS;
            g.no_tracker(ped);
        }
        // For robberies alone; not in the menu, nor on the way in.
        let police = self.phase == Phase::Freeroam && !self.plays() && self.deeds.police();
        if let Some(ped) = ped
            && (police != self.police || now.saturating_sub(self.last_second) >= SECOND_MS)
        {
            (self.last_second, self.police) = (now, police);
            if police {
                g.allow_wanted();
            } else {
                g.no_wanted(ped);
            }
        }
        g.map_upkeep(now);
        let ready = g.map_available();
        let open = ready && g.map_open();
        if g.map_key(ready, open) && ready && !open && ped.is_some() {
            g.launch_map();
        }
    }

    /// The story ends and the player gets the world, once per world.
    fn hand_over(&mut self, g: &mut impl Game, now: u64, ped: Entity) {
        self.handed_at = Some(now);
        g.refuse_scripts(true);
        let story = self.scan(g, now);
        self.go_home = story > 0;
        g.hold_pause(true);
        self.release(g, ped);
        tracing::info!("online: the world is up: {story} script(s) of the story told to end, no more start; the player is released");
    }

    /// The scripts that must not run are told to end, each once; returns how many of the story's.
    fn scan(&mut self, g: &mut impl Game, now: u64) -> u32 {
        self.next_scan = now + SCAN_EVERY_MS;
        let running = g.running_scripts();
        let here = |thread: &u32| running.iter().any(|(t, _)| t == thread);
        self.asked.retain(|t, _| here(t));
        self.helpers.retain(|t, _| here(t));
        let owner = self.election.owner();
        let mut story = 0;
        for &(thread, hash) in &running {
            if let Some(a) = self.asked.get_mut(&thread) {
                if !a.said && now.saturating_sub(a.at) >= STUBBORN_MS {
                    a.said = true;
                    tracing::warn!("online: script {:08x} (thread {thread}) still runs 10 s after it was told to end", a.hash);
                }
                continue;
            }
            if self.rule.allows(hash) {
                continue;
            }
            let is_story = self.rule.is_story(hash);
            if !is_story {
                // The tick runs in it: it stays, whatever it is.
                if owner == Some(thread) {
                    continue;
                }
                if now.saturating_sub(*self.helpers.entry(thread).or_insert(now)) < HELPER_LEAVES_MS {
                    continue;
                }
            }
            g.request_exit(thread);
            self.asked.insert(thread, Asked { hash, at: now, said: false });
            self.election.leaves(thread);
            self.stats.scripts_ended += 1;
            story += is_story as u32;
            if self.stats.scripts_ended <= 40 {
                tracing::info!("online: script {hash:08x} (thread {thread}) told to end");
            }
        }
        story
    }

    fn watch_black(&mut self, now: u64, shown: bool) {
        if shown {
            self.black_since = None;
            return;
        }
        let since = *self.black_since.get_or_insert(now);
        if since != u64::MAX && now.saturating_sub(since) >= BLACK_MS {
            // Said once per black screen.
            self.black_since = Some(u64::MAX);
            tracing::warn!("online: the screen has been black for 10 s with the world ours");
        }
    }

    /// The player given back after the story (VI:MP's `releasePlayer`): the game unpaused, script
    /// cameras off, the ped's tasks cleared and its position unfrozen.
    fn release(&mut self, g: &mut impl Game, ped: Entity) {
        g.unpause();
        g.script_cams_off();
        g.clear_tasks(ped);
        g.freeze(ped, false);
        self.stats.releases += 1;
    }

    fn enter_freeroam(&mut self, g: &mut impl Game, ped: Entity) {
        self.phase = Phase::Freeroam;
        if self.parlour.leave(&mut self.homes.scene) {
            g.freeze(ped, false);
        }
        self.deeds.forget();
        self.shops.forget();
        self.last_pose_at = 0;
        self.prev_pos = None;
        if !self.scripts_logged {
            self.scripts_logged = true;
            let scripts = g.running_scripts();
            let list: Vec<String> = scripts.iter().map(|(t, h)| format!("{h:08x}:{t}")).collect();
            let at = g.coords(ped).unwrap_or_default();
            tracing::info!(
                "online: in freeroam at {:.0} {:.0} {:.0}: {} scripts running ({}); {} told to end, {} starts refused",
                at[0],
                at[1],
                at[2],
                scripts.len(),
                list.join(" "),
                self.stats.scripts_ended,
                crate::gate::refused()
            );
        }
    }

    /// The game timer standing still for [`PAUSE_STALL_MS`] while the world is up: unpause.
    fn watch_pause(&mut self, g: &mut impl Game, now: u64) {
        let Some(t) = g.game_timer() else { return };
        match self.timer_seen {
            Some((seen, since)) if seen == t => {
                if now.saturating_sub(since) >= PAUSE_STALL_MS {
                    g.unpause();
                    self.stats.unpauses += 1;
                    self.timer_seen = Some((t, now));
                    if self.stats.unpauses == 1 || self.stats.unpauses % 20 == 0 {
                        tracing::info!(
                            "online: the game timer stood still {} ms: SET_GAME_PAUSED(false) ({} so far)",
                            now.saturating_sub(since),
                            self.stats.unpauses
                        );
                    }
                }
            }
            _ => self.timer_seen = Some((t, now)),
        }
    }

    fn own_pose(&mut self, g: &mut impl Game, ped: Entity, now: u64) -> Option<Pose> {
        let pos = g.coords(ped)?;
        let heading = g.heading(ped).unwrap_or(0.0);
        let mut vel = [0.0f32; 3];
        if let Some((prev, t)) = self.prev_pos
            && now > t
        {
            let dt = (now - t) as f32 / 1000.0;
            for k in 0..3 {
                vel[k] = (pos[k] - prev[k]) / dt;
            }
            // A teleport, not a speed.
            if vel[0] * vel[0] + vel[1] * vel[1] > 100.0 * 100.0 {
                vel = [0.0; 3];
            }
        }
        if let Some(v) = g.velocity(ped) {
            vel = v;
        }
        self.prev_pos = Some((pos, now));
        self.my_pos = Some(pos);
        // An interior is only there while the player is in it.
        if !self.homes.away() {
            self.home = Some([pos[0], pos[1], pos[2], heading]);
        }
        // On a seat or a bed the body goes nowhere, whatever the game makes of its animation.
        if self.homes.is_at_rest() {
            let flags = if self.homes.climbs() { seventh_proto::F_CLIMB } else { 0 };
            return Some(Pose { pos, heading, flags, ..Pose::default() });
        }
        Some(Pose { pos, heading, vel, flags: pose_flags(g.gait(ped)), ..Pose::default() })
    }
}

/// The vehicles as [`Cars`] takes them.
pub fn car_view(net: &Shared, now: u64) -> View {
    let server_now = net.server_now(now);
    let cars = net.remotes.values().filter(|r| r.kind == ENTITY_VEHICLE).map(|r| {
        let at = |behind: u32| server_now.and_then(|t| r.timeline.at(t.wrapping_sub(behind)));
        CarInfo { net: r.net, model: r.model, pose: at(SMOOTH_DELAY_MS), ahead: server_now.and_then(|t| r.timeline.ahead(t)), condition: r.condition, paint: r.paint }
    });
    let players = net.remotes.values().filter(|r| r.kind == ENTITY_PLAYER);
    let riders = players.filter_map(|r| r.seat.map(|(car, seat)| (r.net, car, seat)));
    let driven = net.remotes.values().filter_map(|r| r.seat.filter(|s| s.1 == cars::DRIVER).map(|s| s.0));
    View {
        session: net.session,
        mine: net.mine.clone(),
        owned: net.owned.clone(),
        cars: cars.collect(),
        riders: riders.collect(),
        driven: driven.collect(),
        passers: net.remotes.values().filter(|r| r.kind == ENTITY_PED).count(),
        owners: net.remotes.values().filter(|r| r.kind == ENTITY_VEHICLE).map(|r| (r.net, r.owner)).collect(),
        tows: net.remotes.values().filter_map(|r| Some((r.net, r.tow?))).collect(),
    }
}

/// The other players and where they are now.
fn players(net: &Shared, now: u64) -> Vec<(u16, [f32; 3])> {
    let Some(t) = net.server_now(now) else { return Vec::new() };
    let others = net.remotes.values().filter(|r| r.kind == ENTITY_PLAYER);
    others.filter_map(|r| Some((r.net, r.timeline.at(t)?.pos))).collect()
}

/// People are made a few at a time, in this order: with many around, those beside me before all.
fn nearest_first(all: &mut [RemoteInfo], me: Option<[f32; 3]>) {
    let Some(me) = me else { return };
    all.sort_by_cached_key(|r| r.pose.map_or(u32::MAX, |p| (0..3).map(|k| (p.pos[k] - me[k]).powi(2)).sum::<f32>() as u32));
}

/// The remotes as the ped bookkeeping takes them: the pose at the render time and freshness.
pub fn remote_infos(net: &Shared, now: u64, cars: &Cars, kind: u8) -> Vec<RemoteInfo> {
    let server_now = net.server_now(now);
    net.remotes
        .values()
        // One of the street's shows once what they are is known.
        .filter(|r| r.kind == kind && (kind == ENTITY_PLAYER || r.model.is_some()))
        .map(|r| {
            let pose = server_now.and_then(|t| r.timeline.at(t.wrapping_sub(PEOPLE_DELAY_MS)));
            let seat = r.seat.map(|(car, seat)| Seat { car: cars.handle(car), seat });
            let way = r.way.and_then(|w| match w.into {
                Some((car, seat)) => cars.handle(car).map(|car| Way { into: Some((car, seat)), out: false, at: w.at }),
                None => Some(Way { into: None, out: w.out, at: w.at }),
            });
            let fresh = match (server_now, r.timeline.last_t()) {
                (Some(t), Some(last)) => tdiff(t, last) < STALE_MS as i32,
                _ => false,
            };
            RemoteInfo { net: r.net, look: r.look, manner: r.manner, pose, seat, way, dead: r.dead, npc: r.model.filter(|_| kind == ENTITY_PED), fresh }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{ConnState, RemoteView};
    use crate::remotes::fake::FakeGame;
    use seventh_proto::Timeline;

    mod acts;
    mod guns;
    mod hauls;
    mod kitchen;
    mod ladders;
    mod blocks;
    mod manage;
    mod doors;
    mod races;
    mod sacks;
    mod robs;
    mod deals;
    mod raids;
    mod stash;
    mod wheels;

    const PROLOGUE: u32 = 0xF024_C932;
    const HELPER: u32 = 0xE690_2700;
    const AMBIENT: u32 = 0x71BD_9CF7;
    /// The fake's calling thread.
    const OURS: u32 = 42;

    /// As the launcher starts it: an empty world, no model chosen.
    fn cfg() -> Config {
        Config::from_values(Some("s:1"), Some("me"), None, None, None, None, Some("only"), None).unwrap()
    }

    fn welcomed() -> Shared {
        let mut s = Shared::new("me");
        s.state = ConnState::Welcomed { id: 7 };
        s.my_id = Some(7);
        s.offset = Some(1_000_000);
        s.spawn = Some(([100.0, 200.0, 30.0, 1.5], 1));
        s
    }

    /// A world with the main script calling, and `scripts` besides.
    fn world(scripts: &[(u32, u32)]) -> FakeGame {
        let mut g = FakeGame::in_world();
        g.scripts = vec![(OURS, MAIN_SCRIPT)];
        g.scripts.extend(scripts);
        g
    }

    /// Runs one step per frame from `now`, `frames` frames 16 ms apart.
    fn frames(m: &mut Machine, g: &mut FakeGame, net: &Shared, now: &mut u64, n: u64, out: &mut Vec<Outgoing>) {
        for _ in 0..n {
            g.frame += 1;
            *now += 16;
            m.step(g, *now, net, out);
        }
    }

    const SETTLE: u64 = WORLD_SETTLE_MS / 16 + 2;

    #[test]
    fn the_clock_is_put_back_whichever_way_one_leaves_an_interior() {
        // A loading screen, the character menu, a new place from the server.
        let ways: [fn(&mut FakeGame, &mut Shared); 3] = [
            |g, _| g.loading = true,
            |_, net| (net.account, net.playing) = (true, None),
            |_, net| net.spawn = Some(([5.0, 6.0, 7.0, 0.0], 2)),
        ];
        for (i, leave) in ways.into_iter().enumerate() {
            let (mut m, mut g, mut net, mut now, mut out) = (Machine::new(&cfg()), world(&[]), welcomed(), 1_000, Vec::new());
            g.clock = Some((14, 35));
            frames(&mut m, &mut g, &net, &mut now, SETTLE + 400, &mut out);
            assert_eq!((m.phase, g.clock, g.clock_held), (Phase::Freeroam, Some((14, 35)), false));
            assert!(!g.indoors);
            m.homes.stand_inside();
            frames(&mut m, &mut g, &net, &mut now, 100, &mut out);
            assert_eq!((g.clock, g.clock_held, g.indoors), (Some((0, 0)), true, true));
            // Without the server one stays in there, and it stays night.
            net.state = ConnState::Connecting;
            frames(&mut m, &mut g, &net, &mut now, 10, &mut out);
            assert!(m.homes.away() && g.clock_held);
            net.state = ConnState::Welcomed { id: 7 };
            leave(&mut g, &mut net);
            frames(&mut m, &mut g, &net, &mut now, 3, &mut out);
            assert_eq!((m.homes.away(), g.clock, g.clock_held, g.indoors), (false, Some((14, 35)), false, false), "way {i}");
        }
    }

    struct Run {
        m: Machine,
        g: FakeGame,
        net: Shared,
        now: u64,
        out: Vec<Outgoing>,
    }

    impl Run {
        fn new(scripts: &[(u32, u32)]) -> Run {
            Run { m: Machine::new(&cfg()), g: world(scripts), net: welcomed(), now: 0, out: Vec::new() }
        }

        fn frames(&mut self, n: u64) {
            frames(&mut self.m, &mut self.g, &self.net, &mut self.now, n, &mut self.out);
        }

        fn in_freeroam(scripts: &[(u32, u32)]) -> Run {
            let mut r = Run::new(scripts);
            r.frames(SETTLE + ARRIVE_RETRY_MS / 16 + 2);
            assert_eq!(r.m.phase, Phase::Freeroam);
            r
        }
    }

    #[test]
    fn in_a_heist_the_server_moves_the_player_and_nothing_of_the_city_is_offered() {
        use crate::heist::tests::{play, told};
        use seventh_house::heist::{Phase as Part, Play};
        let me = FakeGame::in_world().player.unwrap();
        let mut r = Run::in_freeroam(&[]);
        let ready = told(Play { phase: Part::Ready, ..play(0) });
        (r.net.playing, r.net.heist) = (ready.playing, ready.heist);
        r.net.spawn = Some(([500.0, 200.0, 30.0, 1.5], 2));
        crate::rings::set(crate::rings::By::Shops, &[([1.0; 3], 1.0)]);
        r.frames(2);
        assert!(r.g.frozen.contains(&me), "held on the way too");
        r.frames(ARRIVE_RETRY_MS / 16 + 10);
        assert!(r.m.phase == Phase::Freeroam && r.g.frozen.contains(&me));
        assert_eq!(r.g.coords[&me][0], 500.0);
        r.net.heist = told(play(0)).heist;
        r.g.coords.insert(me, [4.0, 12.0, 1.0]);
        let sent = r.out.len();
        r.frames(5);
        assert!(!r.g.frozen.contains(&me) && crate::heist::hand().offer && r.m.heist.is_on());
        assert!(!r.out[sent..].iter().any(|o| matches!(o, Outgoing::Deed(_))));
        r.net.heist = None;
        r.frames(5);
        assert!(!r.m.heist.is_on() && !crate::heist::hand().offer);
    }

    #[test]
    fn in_a_race_the_way_is_clear_and_nothing_of_the_city_is_offered() {
        use crate::race::tests::{now_is, play, told};
        use seventh_house::race::Phase as Part;
        let mut r = Run::in_freeroam(&[]);
        r.g.loaded_models.insert(0xCA);
        let ready = told(play(false), now_is(Part::On, Some(1), 0));
        (r.net.playing, r.net.race) = (ready.playing, ready.race);
        r.frames(60);
        let car = r.m.race.car().expect("made");
        assert!(r.m.race.is_on() && r.m.plays() && !r.g.frozen.contains(&car));
        assert_eq!(r.g.seated.get(&r.g.player.unwrap()), Some(&(car, -1)));
        let sent = r.out.len();
        r.frames(60);
        assert!(!r.out[sent..].iter().any(|o| matches!(o, Outgoing::Deed(_))));
        r.net.race = None;
        r.frames(1);
        assert!(!r.m.plays() && r.g.existing.contains(&car), "not from under who is in it");
        r.g.seated.clear();
        r.frames(5);
        assert!(!r.m.plays() && !r.g.existing.contains(&car));
    }

    #[test]
    fn one_held_by_an_administrator_is_free_for_a_new_place_and_a_loading() {
        let says = |body: &str| seventh_proto::phone::Says { number: crate::net::CALL_ADMIN, ok: true, body: body.into() };
        let me = FakeGame::in_world().player.unwrap();
        let mut r = Run::in_freeroam(&[]);
        r.net.hear_admin(says(r#"{"freeze":true}"#));
        r.frames(2);
        assert!(r.g.frozen.contains(&me));
        r.net.spawn = Some(([500.0, 200.0, 30.0, 1.5], 2));
        r.frames(1);
        assert!(!r.g.frozen.contains(&me) && matches!(r.m.phase, Phase::Arrive(_)));
        r.frames(ARRIVE_RETRY_MS / 16 + 10);
        assert!(r.m.phase == Phase::Freeroam && r.g.frozen.contains(&me), "held there again");
        r.g.loading = true;
        r.frames(2);
        assert!(!r.g.frozen.contains(&me));
    }

    #[test]
    fn the_main_script_owns_the_tick_at_once_else_the_busiest_never_a_leaving_one() {
        let mut e = Election::default();
        // Without the main script: 60 frames, the busiest, a story script last.
        for f in 0..ELECTION_WINDOW_FRAMES {
            assert!(!e.accepts(f, 5, Kind::Story));
            if f % 2 == 0 {
                assert!(!e.accepts(f, 9, Kind::Other));
            }
        }
        assert!(!e.accepts(ELECTION_WINDOW_FRAMES, 5, Kind::Story), "it called more, but it is the story's");
        assert_eq!(e.owner(), Some(9));
        assert!(e.accepts(ELECTION_WINDOW_FRAMES + 1, 9, Kind::Other));
        assert!(!e.accepts(ELECTION_WINDOW_FRAMES + 1, 5, Kind::Story));
        // The owner told to end: another within 5 frames.
        e.leaves(9);
        for f in 100..100 + ELECTION_SHORT_FRAMES {
            assert!(!e.accepts(f, 9, Kind::Leaving) && !e.accepts(f, 11, Kind::Other));
        }
        assert!(e.accepts(100 + ELECTION_SHORT_FRAMES, 11, Kind::Other));
        // Silent for 90 frames: a new election.
        assert!(!e.accepts(105 + ELECTION_SILENCE_FRAMES, 12, Kind::Other));
        assert_eq!(e.owner(), None);
        // The main script as soon as it calls.
        assert!(e.accepts(300, 2, Kind::Main));
        assert!(!e.accepts(301, 12, Kind::Other) && e.owner() == Some(2));

        let mut r = Run::new(&[]);
        r.frames(1);
        assert_eq!(r.m.stats.steps, 1, "from the first frame");
        r.m.step(&mut r.g, r.now, &r.net, &mut r.out);
        assert_eq!(r.m.stats.steps, 1, "one step a frame");
        assert_eq!(r.g.kept_running, vec![OURS], "set not to pause, once");
    }

    #[test]
    fn the_story_is_told_to_end_once_when_the_world_was_up_three_seconds() {
        let mut r = Run::new(&[(28, PROLOGUE), (34, 0x02FF_4AE9), (40, AMBIENT)]);
        r.g.loading = true;
        r.frames(400);
        assert!(r.g.exits.is_empty() && !r.g.gate, "nothing while loading: the prologue brings the world up");
        r.g.loading = false;
        r.g.faded_in = false;
        r.frames(400);
        assert!(r.g.exits.is_empty(), "nor on a black screen");
        r.g.faded_in = true;
        r.frames(150);
        r.g.faded = true;
        r.frames(1);
        r.g.faded = false;
        r.frames(150);
        assert!(r.g.exits.is_empty() && !r.g.gate, "three seconds without a break");
        r.frames(SETTLE - 150);
        // In that one frame: both told to end, no other start, the player given back, off to the spawn.
        assert_eq!(r.g.exits, vec![28, 34]);
        assert!(r.g.gate && r.g.pause_held);
        assert_eq!((r.g.unpaused, r.g.cams_off, r.g.cleared_tasks, r.g.unfrozen), (1, 1, 1, 1));
        assert_eq!(r.g.set_coords, 1);
        // They take some frames to go: not told again.
        r.frames(100);
        assert_eq!(r.g.exits, vec![28, 34]);
        assert_eq!(r.m.stats.scripts_ended, 2);
    }

    #[test]
    fn a_prologue_that_starts_again_does_not_take_the_player_back() {
        let mut r = Run::in_freeroam(&[(28, PROLOGUE)]);
        r.g.scripts.retain(|s| s.0 != 28);
        let (moves, clears) = (r.g.set_coords + r.g.teleports, r.g.cleared_tasks);
        assert_eq!((clears, r.m.stats.releases), (1, 1));
        // Without the gate the game starts it again, over and over.
        for t in 100..120 {
            r.g.scripts.push((t, PROLOGUE));
            r.frames(20);
            assert_eq!(r.g.exits.last(), Some(&t), "told to end");
            r.g.scripts.pop();
        }
        assert_eq!(r.g.exits.len(), 21);
        assert_eq!(r.m.phase, Phase::Freeroam);
        assert_eq!(r.g.set_coords + r.g.teleports, moves, "the player stays where they are");
        assert_eq!((r.g.cleared_tasks, r.m.stats.releases), (1, 1), "and in what they do");
    }

    #[test]
    fn the_prologues_helpers_are_given_time_to_leave() {
        let mut r = Run::new(&[(28, PROLOGUE), (38, HELPER), (39, 0xEA33_10E8), (40, AMBIENT)]);
        r.frames(SETTLE);
        assert_eq!(r.g.exits, vec![28]);
        r.g.scripts.retain(|s| s.0 != 38);
        r.frames(HELPER_LEAVES_MS / 16 + 10);
        assert_eq!(r.g.exits, vec![28, 39], "the one that stayed; the world's own never");
    }

    #[test]
    fn a_tick_in_the_prologue_moves_to_another_script_when_it_ends() {
        // The main script does not call; the prologue does, every frame.
        let mut r = Run::new(&[]);
        r.g.scripts = vec![(OURS, PROLOGUE), (50, AMBIENT)];
        r.frames(u64::from(ELECTION_WINDOW_FRAMES) + SETTLE);
        assert_eq!(r.g.exits, vec![OURS]);
        assert_eq!(r.m.owner_thread(), None);
        r.frames(10);
        assert_eq!(r.m.owner_thread(), None, "a script on its way out runs nothing");
        r.g.thread = 50;
        r.frames(u64::from(ELECTION_SHORT_FRAMES) + 1);
        assert_eq!(r.m.owner_thread(), Some(50));
    }

    #[test]
    fn without_a_server_the_story_ends_all_the_same() {
        let mut r = Run::new(&[(28, PROLOGUE)]);
        r.net.state = ConnState::Connecting;
        r.frames(SETTLE);
        assert_eq!(r.g.exits, vec![28]);
        assert!(r.g.gate && r.m.in_world());
        assert_eq!((r.m.phase, r.g.set_coords), (Phase::Connecting, 0));
        // The server answers later: the spawn then.
        r.net.state = ConnState::Welcomed { id: 7 };
        r.frames(1);
        assert_eq!(r.g.set_coords, 1);
        assert_eq!(r.m.stats.releases, 1);
    }

    #[test]
    fn with_an_account_the_menu_comes_first_and_the_chosen_character_goes_in() {
        use seventh_proto::roster::{Ask, Entry};
        const ANA: u64 = 0xA4A;
        let mut r = Run::new(&[(28, PROLOGUE)]);
        r.g.loaded_models.insert(ANA);
        r.net.account = true;
        r.net.spawn = None;
        r.net.state = ConnState::Connecting;
        r.frames(SETTLE);
        assert_eq!(r.m.phase, Phase::Menu, "before the server answers");
        assert!(matches!(&r.g.fed, Some(Feed::Choosing(k)) if k.trouble.is_some() && k.roster.is_none()));
        r.net.state = ConnState::Welcomed { id: 7 };
        r.net.place = Some([100.0, 200.0, 30.0, 1.5]);
        let look = Look { model: ANA, ..Look::default() };
        r.g.wish.look = Some(look);
        r.g.wish.colours_of = Some(5);
        r.out.clear();
        r.frames(200);
        assert!(matches!(&r.g.fed, Some(Feed::Choosing(k)) if k.seen.ready && k.colours == Some((5, vec![5, 6]))));
        assert!(r.g.shot.is_some() && r.out.is_empty(), "no pose from the menu: {:?}", r.out);
        let (me, shown) = (r.g.player.unwrap(), r.g.created[0]);
        r.g.wish.ask = Some((1, Ask::Play { id: 4 }));
        r.frames(1);
        assert_eq!(r.out, vec![Outgoing::Ask { number: 1, ask: Ask::Play { id: 4 } }]);
        r.g.wish = Wish::default();
        // The server says yes: its SPAWN is there with it.
        r.net.spawn = Some(([500.0, 600.0, 30.0, 0.0], 1));
        r.net.playing = Some(Entry { id: 4, name: "Ana".into(), look, money: 0, xp: 0, manner: Default::default() });
        r.frames(1);
        assert!(r.g.shot.is_none() && r.g.deleted == vec![shown] && r.g.hidden.last() == Some(&(me, false)));
        assert_eq!(r.g.fed, Some(Feed::Entering));
        r.frames(ARRIVE_RETRY_MS / 16 + 30);
        assert_eq!((r.m.phase, r.g.fed.as_ref()), (Phase::Freeroam, None));
        let body = r.g.player.unwrap();
        assert!(body != me && r.g.models[&body] == ANA);
        assert_eq!(r.g.coords(body), Some([500.0, 600.0, 30.0]));
        // Back to the menu, and in again as they were: the same body.
        r.net.playing = None;
        r.frames(1);
        assert_eq!(r.m.phase, Phase::Menu);
        r.frames(150);
        assert_eq!(r.g.hidden.last(), Some(&(body, true)));
        r.net.playing = Some(Entry { id: 4, name: "Ana".into(), look, money: 0, xp: 0, manner: Default::default() });
        r.net.spawn = Some(([500.0, 600.0, 30.0, 0.0], 2));
        r.frames(200);
        assert_eq!((r.m.phase, r.g.player), (Phase::Freeroam, Some(body)));
        assert_eq!(r.g.hidden.last(), Some(&(body, false)));
    }

    #[test]
    fn the_menu_shows_people_in_a_lit_room_and_nothing_of_it_is_left_in_the_world() {
        use seventh_house::talk::VOID;
        use seventh_proto::roster::Entry;
        const ANA: u64 = 0xA4A;
        let mut r = Run::new(&[]);
        r.m.homes.scene = Some(crate::house::scene::tests::fake().0);
        r.g.loaded_models.insert(ANA);
        r.g.clock = Some((23, 10));
        r.net.account = true;
        r.net.spawn = None;
        r.net.place = Some([100.0, 200.0, 30.0, 1.5]);
        let look = Look { model: ANA, ..Look::default() };
        r.g.wish.look = Some(look);
        // The furniture may not come in this game: the walls are enough, a little later.
        for _ in 0..2_000 {
            r.frames(1);
            // The walls are drawn on a thread of their own, in its time.
            std::thread::sleep(std::time::Duration::from_millis(2));
            let shown = matches!(&r.g.fed, Some(Feed::Choosing(k)) if k.seen.ready);
            let me = r.g.coords[&r.g.player.unwrap()];
            assert!(me[0] < VOID[0] - 100.0 || r.m.homes.scene.as_ref().unwrap().stands(), "never where there is no floor");
            if shown {
                break;
            }
        }
        let (me, shown) = (r.g.player.unwrap(), r.g.created[0]);
        assert_eq!(r.g.coords[&shown], [VOID[0], VOID[1], VOID[2] + 1.0]);
        assert!(r.g.hidden.last() == Some(&(me, true)) && r.g.indoors && r.g.clock_held);
        r.frames(2);
        // The camera is in the room, to the south, and they look at it.
        let shot = r.g.shot.unwrap();
        assert!(shot.pos[1] < VOID[1] - 2.0 && shot.pos[1] > VOID[1] - 4.5, "{shot:?}");
        assert!((r.g.heading(shown).unwrap().cos() + 1.0).abs() < 1e-3);

        r.g.wish = Wish::default();
        r.net.playing = Some(Entry { id: 4, name: "Ana".into(), look, money: 0, xp: 0, manner: Default::default() });
        r.frames(20);
        assert!(r.g.frozen.contains(&me) && r.m.homes.scene.as_ref().unwrap().stands(), "held there until the server says where");
        r.net.spawn = Some(([500.0, 600.0, 30.0, 0.0], 1));
        r.frames(ARRIVE_RETRY_MS / 16 + 60);
        assert_eq!(r.m.phase, Phase::Freeroam);
        let body = r.g.player.unwrap();
        assert_eq!(r.g.coords(body), Some([500.0, 600.0, 30.0]));
        assert!(!r.g.frozen.contains(&body) && !r.m.homes.scene.as_ref().unwrap().stands());
        assert_eq!((r.g.clock, r.g.clock_held, r.g.indoors), (Some((23, 10)), false, false));

        // A second time, and a loading screen in the middle of it.
        r.net.playing = None;
        r.g.wish.look = Some(look);
        for _ in 0..1_000 {
            r.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(r.m.parlour.is_on() && r.g.indoors);
        r.g.loading = true;
        r.frames(3);
        assert!(!r.m.parlour.is_on() && !r.g.indoors && !r.g.clock_held);
    }

    #[test]
    fn what_a_character_buys_is_told_and_comes_back_and_never_goes_to_another() {
        use seventh_proto::roster::Entry;
        use seventh_proto::things::Things;
        const ANA: u64 = 0xA4A;
        const PISTOL: u32 = 0x362C_337E;
        let look = Look { model: ANA, ..Look::default() };
        let entry = |id| Some(Entry { id, name: "Ana".into(), look, money: 0, xp: 0, manner: Default::default() });
        let told = |r: &mut Run| -> Vec<seventh_proto::things::Report> {
            std::mem::take(&mut r.out).into_iter().filter_map(|o| if let Outgoing::Things(t) = o { Some(t) } else { None }).collect()
        };
        let mut r = Run::new(&[]);
        r.g.loaded_models.insert(ANA);
        r.g.bag = Some(Default::default());
        r.net.account = true;
        r.net.playing = entry(4);
        r.net.things = Some((4, Things::default()));
        r.frames(SETTLE + 600);
        assert_eq!(r.m.phase, Phase::Freeroam);
        assert!(told(&mut r).is_empty(), "nothing is said of a character that has nothing");
        r.g.weapons.insert(PISTOL, 24);
        r.frames(60);
        let said = told(&mut r);
        assert_eq!((said.len(), said[0].character, said[0].things.weapons.get(&PISTOL)), (1, 4, Some(&Some(24))));

        // To the menu before the server answered: told again from there.
        r.net.playing = None;
        r.net.things = None;
        r.frames(1_100);
        let again = told(&mut r);
        assert_eq!((again.len(), again[0].character, &again[0].things), (1, 4, &said[0].things));
        r.net.things_kept = Some((again[0].number, true));

        // Another character with the same look has a body of its own, with nothing on it.
        let body = r.g.player;
        r.net.playing = entry(5);
        r.net.things = Some((5, Things::default()));
        r.net.spawn = Some(([500.0, 600.0, 30.0, 0.0], 2));
        r.frames(1_000);
        assert!(r.m.phase == Phase::Freeroam && r.g.player != body);
        assert!(r.g.weapons.is_empty() && told(&mut r).is_empty());

        // The first one again: as the server has it.
        r.net.playing = entry(4);
        r.net.things = Some((4, said[0].things.clone()));
        r.frames(1_000);
        assert_eq!(r.g.weapons, [(PISTOL, 24)].into());
        assert!(told(&mut r).is_empty());

        // A server that keeps no things: nothing is given nor said.
        r.net.playing = entry(6);
        r.net.things = None;
        r.frames(1_000);
        r.g.weapons.insert(PISTOL, 3);
        r.frames(200);
        assert!(told(&mut r).is_empty());
    }

    #[test]
    fn arrives_then_freeroams() {
        let mut r = Run::in_freeroam(&[]);
        assert_eq!(r.m.stats.arrivals, 1);
        assert_eq!(r.g.set_coords, 1, "one try was enough");
        r.frames(1);
        r.out.clear();
        r.frames(4);
        assert!(matches!(r.out.as_slice(), [Outgoing::Move(_)]), "a pose every 50 ms: {:?}", r.out);
        let police = |r: &Run| (r.g.no_wanted, r.g.log.iter().filter(|l| *l == "police").count());
        let (before, marks) = (police(&r), r.g.untracked);
        r.frames(63);
        assert_eq!(police(&r), (before.0 + 1, before.1), "no police, said once a second");
        assert!((4..=6).contains(&(r.g.untracked - marks)), "no vehicle of the player's is stolen");
        assert!(r.g.upkeeps > 0);
        // A new spawn from the server: we go there.
        r.net.spawn = Some(([500.0, 500.0, 10.0, 0.0], 2));
        r.frames(1);
        assert!(matches!(r.m.phase, Phase::Arrive(Trip { tries: 1, .. })));
        // Dropped by the server and welcomed again: not moved a second time to a spawn acted on.
        r.net.state = ConnState::Lost;
        r.frames(1);
        assert_eq!(r.m.phase, Phase::Connecting);
        r.net.state = ConnState::Welcomed { id: 7 };
        let moves = r.g.set_coords + r.g.teleports;
        r.frames(1);
        assert_eq!(r.m.phase, Phase::Freeroam);
        assert_eq!(r.g.set_coords + r.g.teleports, moves);
        assert_eq!(r.m.stats.releases, 1);
    }

    #[test]
    fn what_is_for_one_player_is_kept_off_from_the_moment_the_world_is_ours() {
        let mut r = Run::new(&[(28, PROLOGUE)]);
        r.frames(10);
        assert_eq!(r.g.solo_off, 0, "the prologue is the game's");
        r.frames(SETTLE);
        let before = r.g.solo_off;
        r.frames(5);
        assert!(r.m.in_world() && before > 0);
        assert_eq!(r.g.solo_off, before + 5, "every frame, wherever the player is");
        r.g.loading = true;
        r.frames(5);
        assert_eq!(r.g.solo_off, before + 5);
    }

    #[test]
    fn a_loading_opens_the_gate_and_the_player_goes_back_where_they_were() {
        let mut r = Run::in_freeroam(&[]);
        let me = r.g.player.unwrap();
        r.g.coords.insert(me, [700.0, 800.0, 20.0]);
        r.frames(10);
        r.g.loading = true;
        r.frames(1);
        assert!(!r.g.gate && !r.g.pause_held && !r.m.in_world());
        assert_eq!(r.m.phase, Phase::WaitWorld);
        // The story ran in it and put the player at its own place.
        r.g.scripts.push((60, PROLOGUE));
        r.g.coords.insert(me, [0.0, 0.0, 10.0]);
        r.g.loading = false;
        r.frames(SETTLE);
        assert_eq!(r.g.exits, vec![60]);
        assert_eq!(r.g.coords(me), Some([700.0, 800.0, 20.0]));
        assert_eq!(r.m.stats.releases, 2, "once a world");
        // A black screen (a death) is not a loading: the world stays ours.
        r.g.faded_in = false;
        r.frames(100);
        assert!(r.g.gate && r.m.in_world());
        assert_eq!(r.m.stats.releases, 2);
    }

    #[test]
    fn the_map_key_opens_the_map_once_the_world_is_ours() {
        let mut r = Run::in_freeroam(&[]);
        assert_eq!(r.g.maps_opened, 0);
        r.g.map_wish = true;
        r.frames(3);
        assert_eq!(r.g.maps_opened, 1);
    }

    #[test]
    fn a_game_paused_with_the_world_ours_is_unpaused_after_300_ms() {
        let mut r = Run::in_freeroam(&[]);
        let before = r.g.unpaused;
        r.g.paused = true;
        r.frames(18);
        assert_eq!(r.g.unpaused, before, "288 ms: not yet");
        r.frames(1);
        assert_eq!((r.g.unpaused, r.m.stats.unpauses), (before + 1, 1));
        r.frames(30);
        assert_eq!(r.g.unpaused, before + 1, "the timer moves again: once was enough");
        // Not during a loading screen, which stops the timer legitimately.
        r.g.paused = true;
        r.g.loading = true;
        r.frames(40);
        assert_eq!(r.g.unpaused, before + 1);
    }

    #[test]
    fn one_who_falls_through_the_ground_is_put_back_and_a_low_ground_is_an_arrival() {
        let mut g = world(&[]);
        let me = g.player.unwrap();
        let mut trip = Trip::to([100.0, 200.0, 30.0, 0.0], 0);
        assert_eq!(trip.step(&mut g, me, 0), None);
        g.coords.insert(me, [100.0, 200.0, 12.0]);
        g.ground = None;
        assert_eq!((trip.step(&mut g, me, ARRIVE_RETRY_MS), trip.tries), (None, 2));
        // The place is higher than its ground.
        g.coords.insert(me, [100.0, 200.0, 12.0]);
        g.ground = Some(11.0);
        assert_eq!(trip.step(&mut g, me, 2 * ARRIVE_RETRY_MS), Some(true));
    }

    #[test]
    fn arrival_alternates_and_gives_up_after_eight_tries() {
        let mut r = Run::new(&[]);
        r.frames(SETTLE);
        assert!(matches!(r.m.phase, Phase::Arrive(Trip { tries: 1, .. })));
        // The world keeps putting us back far away.
        for _ in 1..=ARRIVE_TRIES {
            r.g.coords.insert(r.g.player.unwrap(), [0.0, 0.0, 10.0]);
            r.now += ARRIVE_RETRY_MS;
            r.frames(1);
        }
        assert_eq!(r.m.phase, Phase::Freeroam, "gave up");
        assert_eq!((r.g.set_coords, r.g.teleports), (4, 4), "every odd try is START_PLAYER_TELEPORT");
        assert_eq!(r.m.stats.arrivals, 0);
    }

    #[test]
    fn the_ground_may_be_lower_than_the_spawn_but_not_under_the_map() {
        for (z, arrives) in [(12.0, true), (-900.0, false)] {
            let mut r = Run::new(&[]);
            r.frames(SETTLE);
            // Standing on it.
            r.g.ground = Some(z - 1.0);
            r.g.coords.insert(r.g.player.unwrap(), [101.0, 200.0, z]);
            r.now += ARRIVE_RETRY_MS;
            r.frames(1);
            assert_eq!(r.m.phase == Phase::Freeroam, arrives, "{z}");
        }
    }

    #[test]
    fn own_pose_has_velocity_and_flags_and_remotes_are_placed_behind() {
        let mut r = Run::in_freeroam(&[]);
        let me = r.g.player.unwrap();
        const OWN_MODEL: u64 = 0xF00D;
        r.g.models.insert(me, OWN_MODEL);
        r.g.loaded_models.insert(OWN_MODEL);
        r.g.gait.running = true;
        let clock = |now: u64| (now as i64 + 1_000_000) as u32;
        let base = r.now;
        let mut tl = Timeline::default();
        tl.push(clock(base) - 1000, Pose { pos: [0.0, 0.0, 0.0], vel: [1.0, 0.0, 0.0], ..Pose::default() });
        tl.push(clock(base), Pose { pos: [1.0, 0.0, 0.0], vel: [1.0, 0.0, 0.0], ..Pose::default() });
        r.net.remotes.insert(
            3,
            RemoteView { net: 3, owner: 3, kind: 1, name: "Bob".into(), look: None, level: None, manner: Default::default(), model: None, seat: None, way: None, condition: None, paint: None, tow: None, dead: false, timeline: tl, last_rx: base },
        );
        r.now += 200;
        r.frames(1);
        r.out.clear();
        let from = r.g.coords(me).unwrap();
        r.g.coords.insert(me, [from[0] + 1.0, from[1], from[2]]);
        r.now += 84;
        r.frames(1);
        let Some(Outgoing::Move(p)) = r.out.last() else { panic!("{:?}", r.out) };
        assert!((p.vel[0] - 10.0).abs() < 0.01, "1 m in 100 ms: {:?}", p.vel);
        assert_eq!(p.flags & seventh_proto::GAIT_MASK, 2);
        // Bob has no model of his own: ours, which the game surely can make.
        r.frames(3);
        assert_eq!(r.g.created.len(), 1);
        assert_eq!(r.g.models.get(&r.g.created[0]), Some(&OWN_MODEL));
        // Just before the last sample: between the two.
        let infos = remote_infos(&r.net, base + 4, &Cars::default(), ENTITY_PLAYER);
        assert!(infos[0].fresh);
        let at = infos[0].pose.unwrap().pos[0];
        assert!((at - 0.964).abs() < 0.01, "{at}");
        assert!(!remote_infos(&r.net, base + 6_084, &Cars::default(), ENTITY_PLAYER)[0].fresh, "stale after 5 s");
    }

    /// Two games over a real server (one that takes guests), through the real network threads:
    /// `SEVENTH_TEST_SERVER=127.0.0.1:port cargo test -p larp-online two_games -- --ignored`.
    #[test]
    #[ignore]
    fn two_games_over_a_server() {
        use std::time::{Duration, Instant};
        let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
        const MODEL: u64 = 0xF00D;
        let bike = [77, 0];
        struct Player {
            g: FakeGame,
            m: Machine,
            shared: std::sync::Arc<std::sync::Mutex<Shared>>,
            tx: std::sync::mpsc::Sender<Outgoing>,
        }
        let join = |name: &str| {
            let cfg = Config { server: server.clone(), name: name.into(), ..cfg() };
            let (shared, tx) = crate::net::start(&cfg).unwrap();
            let mut g = world(&[]);
            g.loaded_models.extend([MODEL, 5]);
            g.models.insert(g.player.unwrap(), MODEL);
            Player { g, m: Machine::new(&cfg), shared, tx }
        };
        let mut p = [join("Ana"), join("Beto")];
        let me = p[0].g.player.unwrap();
        let begin = Instant::now();
        // Ana's motorcycle goes round; Beto gets on behind, then she leaves it to him.
        let (mut behind, mut late) = (0.0f32, Vec::new());
        let mut stage = 0;
        while begin.elapsed() < Duration::from_secs(20) {
            let t = begin.elapsed().as_secs_f32();
            for i in 0..2 {
                let net = p[i].shared.lock().unwrap().clone();
                let q = &mut p[i];
                q.g.frame += 1;
                // Those seated go with their vehicle.
                for (who, (car, _)) in q.g.seated.clone() {
                    let at = q.g.coords[&car];
                    q.g.coords.insert(who, at);
                }
                let mut out = Vec::new();
                q.m.step(&mut q.g, crate::now_ms(), &net, &mut out);
                for (e, v) in q.g.velocities.clone() {
                    if let Some(at) = q.g.coords.get_mut(&e).filter(|_| e != bike || i == 1) {
                        (at[0], at[1]) = (at[0] + v[0] * 0.03, at[1] + v[1] * 0.03);
                    }
                }
                for o in out {
                    q.tx.send(o).unwrap();
                }
            }
            if stage == 0 && p.iter().all(|q| matches!(q.m.phase, Phase::Freeroam)) && t > 5.0 {
                let at = p[0].g.coords[&me];
                p[0].g.add_vehicle(bike, 5, at);
                p[0].g.seated.insert(me, (bike, -1));
                stage = 1;
            }
            let copy = p[1].m.cars.handle(p[0].m.cars.net_of_first().unwrap_or(0));
            if (1..3).contains(&stage) {
                let at = p[0].g.coords.get_mut(&bike).unwrap();
                at[0] += 15.0 * 0.03;
                let at = *at;
                p[0].g.velocities.insert(bike, [15.0, 0.0, 0.0]);
                if let Some(c) = copy {
                    let off = (p[1].g.coords[&c][0] - at[0]).abs();
                    behind = behind.max(if t > 9.0 { off } else { 0.0 });
                    late.push(off);
                    if t > 10.0 && stage == 1 {
                        p[1].g.coords.insert(me, p[1].g.coords[&c]);
                        // The button beside it: behind her, not in her place.
                        p[1].g.buttons = vec![crate::ride::ENTER];
                        stage = 2;
                    }
                }
            }
            if p[1].g.seated.contains_key(&me) {
                p[1].g.buttons.clear();
            }
            if stage == 2 && t > 13.0 {
                // The same weather for both, and each on the other's map.
                assert!(p[0].g.sky.1 != 0 && p[0].g.sky == p[1].g.sky, "{:?} {:?}", p[0].g.sky, p[1].g.sky);
                for (q, other) in [(0, "Beto"), (1, "Ana")] {
                    assert_eq!(p[q].g.on_map.iter().map(|s| s.1.as_str()).collect::<Vec<_>>(), [other]);
                }
                assert_eq!(p[1].g.seated[&me], (copy.unwrap(), 0));
                let ped = *p[1].g.created.iter().find(|e| p[1].g.seated.contains_key(*e)).expect("Ana sits on Beto's copy");
                assert_eq!(p[1].g.seated[&ped], (copy.unwrap(), -1));
                assert!(p[0].g.seated.values().any(|s| *s == (bike, 0)), "and Beto on hers");
                p[0].g.velocities.insert(bike, [0.0; 3]);
                p[0].g.seated.remove(&me);
                stage = 3;
            }
            if stage == 3 && t > 15.0 {
                p[1].g.seated.remove(&me);
                let car = copy.unwrap();
                p[1].g.seated.retain(|_, s| s.1 != -1);
                p[1].g.seated.insert(me, (car, -1));
                stage = 4;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        assert_eq!(stage, 4);
        late.sort_by(f32::total_cmp);
        println!("copy off by {:.2} m half of the time, {behind:.2} m at most, at 15 m/s", late[late.len() / 2]);
        assert!(behind < 3.0, "{behind}");
        assert_eq!((p[1].m.cars.taken, p[0].m.cars.net_of_first()), (1, None), "his now");
        assert_eq!(p[0].m.cars.made, 0, "it is the same motorcycle on hers");
        for q in &p {
            q.tx.send(Outgoing::Bye).unwrap();
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    /// A fight over a real server: Ana punches, knocks down and shoots Beto, who loses what she
    /// took once each, dies, comes back, and is safe for a moment.
    /// `SEVENTH_TEST_SERVER=127.0.0.1:port cargo test -p larp-online a_fight_over -- --ignored`.
    #[test]
    #[ignore]
    fn a_fight_over_a_server() {
        use std::time::{Duration, Instant};
        const MODEL: u64 = 0xF00D;
        const PISTOL: u32 = 0x362C_337E;
        type One = (FakeGame, Machine, std::sync::Arc<std::sync::Mutex<Shared>>, std::sync::mpsc::Sender<Outgoing>);
        let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
        let join = |name: &str| -> One {
            let cfg = Config { server: server.clone(), name: name.into(), ..cfg() };
            let (shared, tx) = crate::net::start(&cfg).unwrap();
            let mut g = world(&[]);
            let me = g.player.unwrap();
            g.loaded_models.insert(MODEL);
            g.models.insert(me, MODEL);
            (g.new_health, g.view) = (200, Some(([0.0; 3], [0.0; 3])));
            g.health.insert(me, (200, 200));
            (g, Machine::new(&cfg), shared, tx)
        };
        let mut p = [join("Ana"), join("Beto")];
        let me = p[0].0.player.unwrap();
        fn frame(p: &mut [One; 2]) {
            for (g, m, shared, tx) in p {
                let net = shared.lock().unwrap().clone();
                g.frame += 1;
                let mut out = Vec::new();
                m.step(g, crate::now_ms(), &net, &mut out);
                out.into_iter().for_each(|o| tx.send(o).unwrap());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        fn run(p: &mut [One; 2], ms: u64) {
            let begin = Instant::now();
            while begin.elapsed() < Duration::from_millis(ms) {
                frame(p);
            }
        }
        /// The copy of the other here, if it can be fought.
        fn copy(q: &One) -> Option<Entity> {
            q.0.created.iter().rev().copied().find(|e| q.0.existing.contains(e) && q.0.fair.contains(e))
        }
        let until = |p: &mut [One; 2], what: &str, is: &dyn Fn(&[One; 2]) -> bool| {
            let begin = Instant::now();
            while !is(p) {
                assert!(begin.elapsed() < Duration::from_secs(20), "{what}: {:?} {:?}", p[1].0.health, p[1].0.log);
                frame(p);
            }
            begin.elapsed().as_millis()
        };
        let beto = |p: &[One; 2]| p[1].0.health[&me].0;
        // The blow the game of Ana's makes of it.
        let takes = |p: &mut [One; 2], health: i32| {
            let c = copy(&p[0]).expect("Beto's copy");
            p[0].0.health.get_mut(&c).unwrap().0 -= health;
        };

        until(&mut p, "both see the other", &|p| p.iter().all(|q| matches!(q.1.phase, Phase::Freeroam) && copy(q).is_some()));
        // Those who just came in are safe.
        run(&mut p, 3_500);

        p[0].0.swings = true;
        frame(&mut p);
        takes(&mut p, 22);
        let ms = until(&mut p, "the blow", &|p| beto(p) < 200);
        println!("a blow is felt after {ms} ms");
        run(&mut p, 1_000);
        assert_eq!(beto(&p), 178, "once");
        takes(&mut p, 195);
        until(&mut p, "on the ground", &|p| p[1].0.lies);
        assert_eq!(beto(&p), 148);
        until(&mut p, "up again", &|p| !p[1].0.lies);

        // Who was wounded is made again once the fight is calm. Then a gun, drawn and fired in the
        // same instant.
        p[0].0.swings = false;
        let wounded = copy(&p[0]);
        until(&mut p, "a whole copy", &|p| copy(&p[0]).is_some_and(|c| Some(c) != wounded));
        p[0].0.in_hand = Some(PISTOL);
        for shot in 1..=5 {
            p[0].0.shooting = true;
            frame(&mut p);
            p[0].0.shooting = false;
            takes(&mut p, 34);
            run(&mut p, 300);
            assert_eq!(beto(&p), (148 - 34 * shot).max(0));
        }
        assert_eq!(p[1].0.shots.len(), 5, "and seen");
        assert!(p[1].0.shots.iter().all(|s| Some(s.0) == copy(&p[1]) && s.3 == PISTOL), "from Ana's hand");
        let kills = |p: &[One; 2]| p[0].0.log.iter().filter(|l| l.starts_with("kill")).count();
        until(&mut p, "dead on Ana's too", &|p| kills(p) == 1);
        let hurts = |p: &[One; 2]| p[1].0.log.iter().filter(|l| l.starts_with("hurt")).count();
        assert_eq!(hurts(&p), 7, "two blows, five shots");

        // Back to life: safe, then not.
        let body = copy(&p[0]);
        p[1].0.health.insert(me, (200, 200));
        until(&mut p, "another copy", &|p| copy(&p[0]).is_some_and(|c| Some(c) != body));
        p[0].0.in_hand = None;
        p[0].0.swings = true;
        frame(&mut p);
        takes(&mut p, 22);
        run(&mut p, 500);
        assert_eq!((beto(&p), hurts(&p)), (200, 7));
        run(&mut p, 3_000);
        takes(&mut p, 22);
        until(&mut p, "a blow again", &|p| beto(p) == 178);
        assert_eq!(p[0].0.health[&me].0, 200, "Ana has all hers");
        for q in &p {
            q.3.send(Outgoing::Bye).unwrap();
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    /// An administrator over a real server, from an interior to draw to a home to live in:
    /// `SEVENTH_TEST_SERVER=127.0.0.1:port SEVENTH_TEST_ADMIN="<ticket> <character>"`, on a new
    /// database.
    #[test]
    #[ignore]
    fn a_home_over_a_server() {
        use crate::homes::page::desk;
        use seventh_house::page::{FromPage, Mode, Said};
        use seventh_house::talk::VOID;
        use std::time::{Duration, Instant};
        let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
        let admin = std::env::var("SEVENTH_TEST_ADMIN").expect("SEVENTH_TEST_ADMIN");
        let (ticket, character) = admin.trim().split_once(' ').unwrap();
        let cfg = Config { server, token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() };
        let (shared, tx) = crate::net::start(&cfg).unwrap();
        let (mut g, mut m) = (world(&[]), Machine::new(&cfg));
        let me = g.player.unwrap();
        m.homes.scene = Some(crate::house::scene::tests::fake().0);
        let wait = |what: &str, g: &mut FakeGame, m: &mut Machine, is: &mut dyn FnMut(&FakeGame, &Machine) -> bool| {
            let begin = Instant::now();
            while !is(g, m) {
                assert!(begin.elapsed() < Duration::from_secs(20), "{what}: {:?} at {:?}", m.phase, g.coords[&me]);
                let net = shared.lock().unwrap().clone();
                g.frame += 1;
                let mut out = Vec::new();
                m.step(g, crate::now_ms(), &net, &mut out);
                out.into_iter().for_each(|o| tx.send(o).unwrap());
                std::thread::sleep(Duration::from_millis(16));
            }
        };
        let say = |n: u32, what: FromPage| desk().hear(&serde_json::to_string(&Said { n, what }).unwrap(), &mut 0);
        let back = |n: u32| -> String {
            let out = desk().take_out();
            let said: String = out.into_iter().filter_map(|t| if let larp_phone::Tell::Say(s) = t { Some(s + "\n") } else { None }).collect();
            said.lines().filter(|l| l.contains(&format!("\"n\":{n},"))).collect()
        };
        let press = || {
            for held in [false, true, false] {
                let _ = desk().act(held, b'E', true);
            }
        };
        let void = |g: &FakeGame| (g.coords[&me][0] - VOID[0]).abs() < 100.0;

        wait("welcomed", &mut g, &mut m, &mut |_, _| shared.lock().unwrap().state.is_welcomed());
        tx.send(Outgoing::Ask { number: 1, ask: seventh_proto::roster::Ask::Play { id: character.parse().unwrap() } }).unwrap();
        desk().ready = true;
        wait("freeroam", &mut g, &mut m, &mut |_, m| m.phase == Phase::Freeroam);
        wait("an administrator", &mut g, &mut m, &mut |_, _| crate::homes::is_admin());
        say(1, FromPage::ShellNew { ready: None });
        wait("drawing", &mut g, &mut m, &mut |g, _| desk().mode() == Mode::Editor && void(g));
        say(2, FromPage::Save { name: "Studio".into() });
        let mut kept = String::new();
        wait("saved", &mut g, &mut m, &mut |_, _| { kept += &back(2); !kept.is_empty() });
        assert!(kept.contains("Studio") && kept.contains("\"id\":1"), "{kept}");
        say(0, FromPage::Leave {});
        wait("back outside", &mut g, &mut m, &mut |g, m| !void(g) && m.phase == Phase::Freeroam);
        wait("the body is free", &mut g, &mut m, &mut |g, _| g.hidden.last() == Some(&(me, false)) && g.shot.is_none());

        say(3, FromPage::ShellPlace { id: 1 });
        wait("the form", &mut g, &mut m, &mut |_, _| desk().mode() == Mode::HomeEdit);
        say(4, FromPage::HomeSave { id: 0, shell: 1, name: "Le Phare".into(), about: String::new(), price: 500, here: true, base: false, tier: None, rent: None, sale: None, block: None });
        wait("for sale", &mut g, &mut m, &mut |_, _| desk().offer.as_deref() == Some("Le Phare, à vendre"));
        let door = g.coords[&me];
        for (n, buy) in [(5, false), (7, true)] {
            press();
            wait("the card", &mut g, &mut m, &mut |_, _| desk().mode() == Mode::Card);
            if buy {
                say(n - 1, FromPage::HomeBuy { id: 1, card: true });
                wait("bought", &mut g, &mut m, &mut |_, _| !back(n - 1).is_empty());
                say(n, FromPage::HomeEnter { id: 1 });
            } else {
                say(n, FromPage::HomeVisit { id: 1 });
            }
            wait("in it", &mut g, &mut m, &mut |g, m| void(g) && desk().offer.as_deref() == Some("Sortir") && m.homes.away());
            let there = Instant::now();
            wait("staying", &mut g, &mut m, &mut |g, _| { assert!(void(g)); there.elapsed() > Duration::from_secs(4) });
            press();
            wait("out", &mut g, &mut m, &mut |g, m| !void(g) && m.phase == Phase::Freeroam && desk().offer.is_some());
            let at = g.coords[&me];
            assert!((at[0] - door[0]).hypot(at[1] - door[1]) < 0.1 && (at[2] - door[2]).abs() < 0.1, "{at:?}, not {door:?}");
        }
        assert_eq!(desk().offer.as_deref(), Some("Le Phare"), "theirs");
        tx.send(Outgoing::Bye).unwrap();
        std::thread::sleep(Duration::from_millis(200));
    }

    /// A group's base and its chest over a real server, with a weapon laid in it, taken back and
    /// still owned once by the next game: as [`a_home_over_a_server`].
    #[test]
    #[ignore]
    fn a_group_over_a_server() {
        use crate::homes::page::desk;
        use seventh_house::page::{FromPage, Mode, Said};
        use seventh_house::talk::VOID;
        use seventh_proto::phone::Call;
        use seventh_proto::roster::{Ask, GroupAsk};
        use serde_json::{Value, json};
        use std::time::{Duration, Instant};
        const PISTOL: u32 = 0x362C_337E;
        let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
        let admin = std::env::var("SEVENTH_TEST_ADMIN").expect("SEVENTH_TEST_ADMIN");
        let (ticket, character) = admin.trim().split_once(' ').unwrap();
        let cfg = Config { server, token: crate::config::parse_token(Some(ticket)).unwrap(), ..cfg() };
        type Net = std::sync::Arc<std::sync::Mutex<Shared>>;
        struct Player {
            g: FakeGame,
            m: Machine,
            shared: Net,
            tx: std::sync::mpsc::Sender<Outgoing>,
            answers: Vec<seventh_proto::phone::Says>,
        }
        impl Player {
            fn until(&mut self, what: &str, is: &mut dyn FnMut(&Player) -> bool) {
                let begin = Instant::now();
                while !is(self) {
                    assert!(begin.elapsed() < Duration::from_secs(15), "{what}: {:?}, {:?}, {:?}", self.m.phase, self.g.weapons, self.answers);
                    let net = {
                        let mut sh = self.shared.lock().unwrap();
                        sh.phone.iter().for_each(|s| crate::chest::hear(crate::chest::Lane::Phone, s));
                        self.answers.extend(sh.phone.drain(..));
                        sh.clone()
                    };
                    self.g.frame += 1;
                    let mut out = Vec::new();
                    self.m.step(&mut self.g, crate::now_ms(), &net, &mut out);
                    out.into_iter().for_each(|o| self.tx.send(o).unwrap());
                    std::thread::sleep(Duration::from_millis(16));
                }
            }
            fn answer(&mut self, number: u32) -> Value {
                self.until("an answer", &mut |p| p.answers.iter().any(|a| a.number == number));
                let a = self.answers.iter().find(|a| a.number == number).unwrap();
                assert!(a.ok, "{number}: {}", a.body);
                serde_json::from_str(&a.body).unwrap()
            }
            fn call(&mut self, number: u32, route: &str, data: Value) -> Value {
                self.tx.send(Outgoing::Call(Call { number, route: route.into(), body: data.to_string() })).unwrap();
                self.answer(number)
            }
            fn exchange(&mut self, number: u32, route: &str, data: Value) -> Value {
                assert!(crate::chest::ask(crate::chest::Lane::Phone, number, route, &data, crate::now_ms()));
                self.answer(number)
            }
        }
        let me = |p: &Player| p.g.player.unwrap();
        let void = |p: &Player| (p.g.coords[&p.g.player.unwrap()][0] - VOID[0]).abs() < 100.0;
        let say = |n: u32, what: FromPage| desk().hear(&serde_json::to_string(&Said { n, what }).unwrap(), &mut 0);
        let join = || {
            let (shared, tx) = crate::net::start(&cfg).unwrap();
            let mut g = world(&[]);
            g.bag = Some(Default::default());
            let mut p = Player { g, m: Machine::new(&cfg), shared, tx, answers: vec![] };
            p.g.loaded_models.extend([seventh_proto::wardrobe::MAN, seventh_proto::wardrobe::WOMAN]);
            p.m.homes.scene = Some(crate::house::scene::tests::fake().0);
            p.until("welcomed", &mut |p| p.shared.lock().unwrap().state.is_welcomed());
            p.tx.send(Outgoing::Ask { number: 1, ask: Ask::Play { id: character.parse().unwrap() } }).unwrap();
            desk().ready = true;
            p.until("freeroam", &mut |p| p.m.phase == Phase::Freeroam && p.m.body.settled());
            p
        };

        let mut p = join();
        p.until("an administrator", &mut |_| crate::homes::is_admin());
        say(1, FromPage::ShellNew { ready: None });
        p.until("drawing", &mut |p| desk().mode() == Mode::Editor && void(p));
        say(2, FromPage::Save { name: "Hangar".into() });
        p.until("saved", &mut |_| desk().take_out().iter().any(|t| matches!(t, larp_phone::Tell::Say(s) if s.contains("Hangar"))));
        say(0, FromPage::Leave {});
        p.until("back outside", &mut |p| !void(p) && p.m.phase == Phase::Freeroam && p.g.shot.is_none());
        say(3, FromPage::ShellPlace { id: 1 });
        p.until("the form", &mut |_| desk().mode() == Mode::HomeEdit);
        say(4, FromPage::HomeSave { id: 0, shell: 1, name: "Le Repaire".into(), about: String::new(), price: 0, here: true, base: true, tier: None, rent: None, sale: None, block: None });
        p.until("for sale", &mut |_| desk().offer.is_some());

        p.tx.send(Outgoing::Ask { number: 2, ask: Ask::Group(GroupAsk::Create { name: "Nord".into() }) }).unwrap();
        p.until("a group", &mut |p| p.shared.lock().unwrap().party.as_ref().is_some_and(|party| party.group.is_some()));
        assert_eq!(p.call(10, "crew", json!({}))["role"], 1);
        assert_eq!(p.call(11, "crew.bases", json!({}))[0]["name"], "Le Repaire");
        assert_eq!(p.call(12, "crew.buy", json!({ "id": 1 }))["base"]["name"], "Le Repaire");
        p.g.weapons.insert(PISTOL, 24);
        p.until("kept", &mut |p| p.shared.lock().unwrap().things_kept.is_some_and(|k| k.1));
        say(5, FromPage::HomeEnter { id: 1 });
        p.until("in it", &mut |p| void(p) && desk().offer.as_deref() == Some("Sortir"));

        let laid = p.exchange(20, "crew.chest.put", json!({ "weapon": PISTOL }));
        assert_eq!((&laid["there"][0]["rounds"], laid["hand"].as_array().unwrap().len()), (&json!(24), 0));
        p.until("off the body", &mut |p| p.g.weapons.is_empty());
        let taken = p.exchange(21, "crew.chest.take", json!({ "id": laid["there"][0]["id"] }));
        assert!(taken["there"].as_array().unwrap().is_empty());
        p.until("on the body", &mut |p| p.g.weapons.get(&PISTOL) == Some(&24));
        // Laid in again, and gone at once: the next game has nothing of it, the chest all.
        p.until("said", &mut |p| p.m.things.is_settled(character.parse().unwrap()));
        p.exchange(22, "crew.chest.put", json!({ "weapon": PISTOL }));
        p.tx.send(Outgoing::Bye).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let mut p = join();
        let begin = Instant::now();
        p.until("a while", &mut |_| begin.elapsed() > Duration::from_secs(4));
        assert!(p.g.weapons.is_empty(), "{:?} on {:?}", p.g.weapons, me(&p));
        assert_eq!(p.call(30, "crew", json!({}))["kept"], 1);
        p.tx.send(Outgoing::Bye).unwrap();
        std::thread::sleep(Duration::from_millis(200));
    }

    /// A weapon bought just before leaving, over a real server: `SEVENTH_TEST_SERVER=127.0.0.1:port
    /// SEVENTH_TEST_TICKET=<ticket>`, of an account that has no character yet.
    #[test]
    #[ignore]
    fn what_a_character_owns_over_a_server() {
        use seventh_proto::roster::Ask;
        use std::time::{Duration, Instant};
        const PISTOL: u32 = 0x362C_337E;
        const KIT: u32 = 0xF00D_0001;
        let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
        let ticket = std::env::var("SEVENTH_TEST_TICKET").expect("SEVENTH_TEST_TICKET");
        let cfg = Config { server, token: crate::config::parse_token(Some(&ticket)).unwrap(), ..cfg() };
        let look = Look::plain(seventh_proto::wardrobe::WOMAN);
        struct Player {
            g: FakeGame,
            m: Machine,
            shared: std::sync::Arc<std::sync::Mutex<Shared>>,
            tx: std::sync::mpsc::Sender<Outgoing>,
        }
        impl Player {
            fn until(&mut self, what: &str, is: &mut dyn FnMut(&Player) -> bool) {
                let begin = Instant::now();
                while !is(self) {
                    assert!(begin.elapsed() < Duration::from_secs(25), "{what}: {:?}, {:?}", self.m.phase, self.g.weapons);
                    let net = self.shared.lock().unwrap().clone();
                    self.g.frame += 1;
                    let mut out = Vec::new();
                    self.m.step(&mut self.g, crate::now_ms(), &net, &mut out);
                    out.into_iter().for_each(|o| self.tx.send(o).unwrap());
                    std::thread::sleep(Duration::from_millis(16));
                }
            }
            fn stay(&mut self, ms: u64) {
                let begin = Instant::now();
                self.until("staying", &mut |_| begin.elapsed() >= Duration::from_millis(ms));
            }
            fn ask(&mut self, number: u32, ask: Ask) -> i64 {
                self.tx.send(Outgoing::Ask { number, ask }).unwrap();
                let mut got = 0;
                self.until("an answer", &mut |p| {
                    let net = p.shared.lock().unwrap();
                    let answer = net.answer.as_ref().filter(|a| a.ask == number);
                    got = answer.map_or(0, |a| *a.result.as_ref().expect("asked"));
                    answer.is_some()
                });
                got
            }
            fn owns(&self, id: i64) -> bool {
                self.shared.lock().unwrap().things.as_ref().is_some_and(|t| t.0 == id && !t.1.is_empty())
            }
        }
        let join = || {
            let (shared, tx) = crate::net::start(&cfg).unwrap();
            let mut g = world(&[]);
            g.loaded_models.insert(look.model);
            g.bag = Some(Default::default());
            let mut p = Player { g, m: Machine::new(&cfg), shared, tx };
            p.until("welcomed", &mut |p| p.shared.lock().unwrap().roster.is_some());
            p
        };
        let in_body = |p: &Player| p.m.phase == Phase::Freeroam && p.m.body.changed() && p.m.body.settled();

        let mut p = join();
        let ana = p.ask(1, Ask::Create { name: "Ana".into(), look });
        // Never played: it begins where it chooses, if the server knows of it.
        let starts = p.shared.lock().unwrap().starts.clone();
        let chosen = starts.places.get(3).filter(|_| starts.fresh.contains(&ana)).map(|s| s.pos);
        p.ask(2, if chosen.is_some() { Ask::PlayAt { id: ana, at: 3 } } else { Ask::Play { id: ana } });
        p.until("in", &mut |p| in_body(p));
        if let Some(to) = chosen {
            let at = p.g.coords[&p.g.player.unwrap()];
            assert!((at[0] - to[0]).hypot(at[1] - to[1]) < 1.0, "{at:?}");
        }
        println!("began at a chosen place: {}", chosen.is_some());
        p.stay(2_500);
        assert!(!p.owns(ana) && p.g.weapons.is_empty(), "a new character has nothing");
        p.g.weapons.insert(PISTOL, 24);
        p.g.bag.as_mut().unwrap().stacks.push((KIT, 7, 2));
        let bought = Instant::now();
        p.until("kept", &mut |p| p.shared.lock().unwrap().things_kept.is_some_and(|k| k.1));
        assert!(bought.elapsed() < Duration::from_secs(2), "{:?}", bought.elapsed());
        p.tx.send(Outgoing::Bye).unwrap();
        std::thread::sleep(Duration::from_millis(300));

        // Another game, with nothing: it all comes back.
        let mut p = join();
        p.ask(1, Ask::Play { id: ana });
        p.until("given back", &mut |p| p.g.weapons.get(&PISTOL) == Some(&24) && p.g.bag.as_ref().is_some_and(|b| b.stacks == [(KIT, 7, 2)]));
        p.stay(1_500);
        // Shots just before the menu, then another character of the account.
        p.g.weapons.insert(PISTOL, 9);
        p.stay(600);
        p.ask(2, Ask::Leave);
        p.stay(1_500);
        let zoe = p.ask(3, Ask::Create { name: "Zoe".into(), look });
        p.ask(4, Ask::Play { id: zoe });
        p.until("in", &mut |p| in_body(p));
        p.stay(3_000);
        assert!(!p.owns(zoe) && p.g.weapons.is_empty(), "hers alone");
        p.ask(5, Ask::Leave);
        p.ask(6, Ask::Play { id: ana });
        p.until("hers again", &mut |p| p.g.weapons.get(&PISTOL) == Some(&9));
        p.tx.send(Outgoing::Bye).unwrap();
        std::thread::sleep(Duration::from_millis(200));
    }

    /// A full street over a real server, as `two_games_over_a_server`.
    #[test]
    #[ignore]
    fn three_games_with_one_street() {
        use crate::crowd::{Kind, Near, Ride};
        use std::time::{Duration, Instant};
        let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
        let mut p: Vec<_> = ["Ana", "Beto", "Cleo"]
            .map(|name| {
                let cfg = Config { server: server.clone(), name: name.into(), ..cfg() };
                let (shared, tx) = crate::net::start(&cfg).unwrap();
                let mut g = world(&[]);
                g.loaded_models.extend([0xF00D, 5, 6]);
                let me = g.player.unwrap();
                g.models.insert(me, 0xF00D);
                let own = |id: u32, kind, model, x: f32, ride| {
                    let handle = [id as u64, 0];
                    Near { handle, id, kind, model, pos: [x, 5.0, 10.0], heading: 0.0, mission: false, player: false, dead: false, train: false, ride }
                };
                let base = 0x10000;
                for i in 0..40 {
                    let car = own(base + i, Kind::Vehicle, 5, i as f32, None);
                    let ride = Ride { vehicle: car.handle, seat: 0 };
                    let driver = own(base + 100 + i, Kind::Person, 6, i as f32, Some(ride));
                    for n in [car, driver, own(base + 200 + i, Kind::Person, 6, i as f32, None)] {
                        g.add_vehicle(n.handle, n.model, n.pos);
                        g.velocities.insert(n.handle, [1.4, 0.0, 0.0]);
                        g.street.push(n);
                    }
                }
                (g, Machine::new(&cfg), shared, tx, (name, 0))
            })
            .into();
        let begin = Instant::now();
        // The one whose street it is leaves in the middle: it stays, with one of the two others.
        let mut left = None;
        let (mut first, mut doubles) = (None, 0);
        while begin.elapsed() < Duration::from_secs(26) {
            let at = begin.elapsed().as_secs_f32();
            for (g, m, shared, tx, (_, emptied)) in &mut p {
                let net = shared.lock().unwrap().clone();
                g.frame += 1;
                let mut out = Vec::new();
                m.step(g, crate::now_ms(), &net, &mut out);
                // Those told to go are gone, and what was made real is of the street.
                for (_, _, keep) in &g.emptied[*emptied..] {
                    g.street.retain(|n| keep.contains(&n.handle) || n.ride.is_some_and(|r| keep.contains(&r.vehicle)));
                }
                *emptied = g.emptied.len();
                let cars = net.owned.iter().filter_map(|n| m.cars.handle(*n)).map(|h| (h, Kind::Vehicle));
                let given: Vec<_> = cars.chain(m.street.given().into_iter().map(|h| (h, Kind::Person))).collect();
                for own in given {
                    if g.street.iter().all(|n| n.handle != own.0) {
                        let ride = g.seated.get(&own.0).map(|s| Ride { vehicle: s.0, seat: s.1 });
                        let pos = g.coords[&own.0];
                        g.street.push(Near {
                            handle: own.0, id: own.0[0] as u32, kind: own.1, model: 5, pos, heading: 0.0, mission: false, player: false, dead: false, train: false, ride,
                        });
                    }
                }
                for n in &g.street {
                    if let Some(c) = g.coords.get_mut(&n.handle) {
                        c[0] += 1.4 * 0.03;
                    }
                }
                out.into_iter().for_each(|o| tx.send(o).unwrap());
            }
            let count = |q: &(_, Machine, _, _, _)| (q.1.passers.len(), q.1.cars.shown(), q.1.street.shared(), q.1.cars.street().count());
            let shows: Vec<_> = p.iter().map(count).collect();
            // Once met, nobody sees more than the one street.
            doubles = doubles.max(if at > 12.0 { shows.iter().map(|s| s.0 + s.2).max().unwrap() } else { 0 });
            if first.is_none() && shows.iter().filter(|s| **s == (80, 40, 0, 0)).count() == 2 {
                first = Some(at);
            }
            if left.is_none() && at > 13.0 {
                let maker = shows.iter().position(|s| *s == (0, 0, 80, 40)).unwrap_or_else(|| panic!("{shows:?}"));
                assert_eq!(shows.iter().filter(|s| **s == (80, 40, 0, 0)).count(), 2, "{shows:?}");
                assert!(p[maker].0.emptied.is_empty());
                let gone = p.remove(maker);
                gone.3.send(Outgoing::Bye).unwrap();
                left = Some(gone.4.0);
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let shows: Vec<_> = p.iter().map(|q| (q.1.passers.len(), q.1.cars.shown(), q.1.street.shared(), q.1.cars.street().count())).collect();
        println!("(people shown, cars shown, people shared, cars shared): {shows:?}, all there after {first:?} s, {left:?} left");
        let shower = (shows[0].0 == 0) as usize;
        assert_eq!((shows[shower], shows[1 - shower]), ((80, 40, 0, 0), (0, 0, 80, 40)));
        assert_eq!(doubles, 80, "never two streets");
        let heir = &p[1 - shower].0;
        assert_eq!(heir.log.iter().filter(|l| l.starts_with("real ")).count(), 80, "each goes on by itself");
        for q in &p {
            q.3.send(Outgoing::Bye).unwrap();
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
