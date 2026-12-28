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
use crate::street::Street;
use crate::remotes::{RemoteInfo, RemotePeds, STALE_MS, Seat};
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
pub const SECOND_MS: u64 = 1_000;
/// The game timer standing still this long while the world is up: the game is paused, unpause it.
pub const PAUSE_STALL_MS: u64 = 300;
/// How far behind the shared clock the others are followed: people, who are walked there, hardly;
/// what is put in its place every frame, enough to be always between two poses.
pub const PEOPLE_DELAY_MS: u32 = 40;
pub const SMOOTH_DELAY_MS: u32 = 110;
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
        if self.tries > 0 && dist.is_some_and(|d| d <= ARRIVE_WITHIN_M) {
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
    said_dead: bool,
    prev_pos: Option<([f32; 3], u64)>,
    peds_enabled: bool,
    fallback_known: bool,
    cars: Cars,
    street: Street,
    pub peds: RemotePeds,
    /// The people of a street another game makes.
    passers: RemotePeds,
    body: Body,
    manner: crate::manner::Keeper,
    /// The walks and moods the panel lists.
    lister: crate::manner::Lister,
    /// What the player changed on the character, on its way to the server.
    saver: Saver,
    purse: Purse,
    deeds: Deeds,
    shops: Shops,
    stage: Stage,
    wish: Wish,
    booth: crate::photo::Booth,
    menu_since: u64,
    /// Chosen, and on the way in since then.
    entering: Option<u64>,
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
            said_dead: false,
            prev_pos: None,
            peds_enabled: cfg.peds,
            fallback_known: false,
            cars: Cars::default(),
            street: Street::default(),
            peds: RemotePeds::new(cfg.model),
            passers: RemotePeds::default(),
            body: Body::new(if cfg.model == 0 { Look::default() } else { Look::plain(cfg.model) }),
            manner: Default::default(),
            lister: Default::default(),
            saver: Saver::default(),
            purse: Purse::default(),
            deeds: Deeds::default(),
            shops: Shops::default(),
            stage: Stage::default(),
            wish: Wish::default(),
            booth: crate::photo::Booth::new(cfg.photos.clone()),
            menu_since: 0,
            entering: None,
            stats: Stats::default(),
            my_pos: None,
        }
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

    fn run(&mut self, g: &mut impl Game, now: u64, net: &Shared, out: &mut Vec<Outgoing>) {
        let ped = g.player_ped().filter(|&p| g.entity_exists(p));
        let loading = g.loading_screen();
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

        if net.choosing() {
            if let (Some(_), Some(ped)) = (self.handed_at, ped) {
                self.choose(g, now, ped, net, out);
            }
            return;
        }
        if self.phase == Phase::Menu {
            self.chosen(g, now);
        }
        if let Some(c) = &net.playing {
            self.body.become_(self.saver.look_of(c.id).unwrap_or(c.look));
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
            if self.phase != Phase::Connecting {
                tracing::info!("online: not connected: waiting for the server");
                self.peds.clear(g);
                self.passers.clear(g);
                self.street.clear(g);
                self.cars.clear(g);
                self.phase = Phase::Connecting;
                // The next session starts from a living player.
                self.said_dead = false;
            }
            return;
        }
        if self.phase == Phase::Connecting {
            self.phase = Phase::WaitWorld;
        }
        let (Some(handed_at), Some(ped)) = (self.handed_at, ped) else { return };
        if self.phase == Phase::WaitWorld {
            match net.spawn {
                Some((target, seq)) if seq != self.spawn_seen => {
                    self.spawn_seen = seq;
                    self.go_home = false;
                    tracing::info!("online: world ready: going to the spawn");
                    self.phase = Phase::Arrive(Trip::to(target, now));
                }
                _ if self.go_home && self.home.is_some() => {
                    self.go_home = false;
                    tracing::info!("online: the story ran again in a loading: going back to where the player was");
                    self.phase = Phase::Arrive(Trip::to(self.home.unwrap_or_default(), now));
                }
                Some(_) => self.enter_freeroam(g, ped),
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
            tracing::info!("online: a new spawn from the server: going there");
            self.phase = Phase::Arrive(Trip::to(target, now));
        }
        match self.phase {
            Phase::Connecting | Phase::WaitWorld | Phase::Menu => {}
            Phase::Arrive(mut trip) => {
                let over = trip.step(g, ped, now);
                self.phase = Phase::Arrive(trip);
                if let Some(there) = over {
                    self.stats.arrivals += there as u32;
                    self.enter_freeroam(g, ped);
                }
            }
            Phase::Freeroam => {
                g.no_phone();
                let dead = g.is_dead(ped);
                if dead != self.said_dead {
                    self.said_dead = dead;
                    let data = seventh_proto::health(if dead { 0 } else { -1 }, dead);
                    out.push(Outgoing::Node { node: seventh_proto::NODE_HEALTH, data });
                    tracing::info!("online: the player {}", if dead { "died" } else { "is alive again" });
                }
                if now.saturating_sub(self.last_pose_at) >= POSE_EVERY_MS {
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
                    if let (Some(at), true) = (self.my_pos, net.playing.is_some() || !net.account) {
                        let view = car_view(net, now);
                        if let Some(me) = net.my_id {
                            let others = players(net, now);
                            self.street.step(g, now, ped, (me, at), &others, self.passers.len(), &view, &mut self.cars, out);
                        }
                        self.cars.update(g, now, ped, at, &view, out);
                        if cars::asked_in() && g.vehicle_of(ped).is_none() && !self.cars.hop_in(g, ped, at, &view) {
                            crate::shops::tell_player("Aucun véhicule avec un joueur et une place libre à côté de toi.");
                        }
                    }
                    let infos = remote_infos(net, now, &self.cars, ENTITY_PLAYER);
                    self.peds.update(g, now, &infos);
                    let infos = remote_infos(net, now, &self.cars, ENTITY_PED);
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
                    let has = self.saver.money_of(c.id).unwrap_or((c.money, net.dues_in));
                    if let Some(money) = self.purse.step(g, now, c.id, ped, has, &net.dues) {
                        self.saver.keep_money(c.id, money);
                    }
                    out.extend(self.deeds.step(g, now, ped).into_iter().map(Outgoing::Deed));
                } else {
                    // Another body may come under the same handle.
                    (self.manner, self.lister) = Default::default();
                }
                let ours = net.playing.is_some() && self.body.settled();
                out.extend(self.shops.step(g, now, ped, &mut self.body, ours, &net.teller).into_iter().map(Outgoing::Call));
            }
        }
    }

    /// One frame of the character menu.
    fn choose(&mut self, g: &mut impl Game, now: u64, ped: Entity, net: &Shared, out: &mut Vec<Outgoing>) {
        if self.phase != Phase::Menu {
            tracing::info!("online: the character menu");
            self.peds.clear(g);
            self.passers.clear(g);
            self.street.clear(g);
            self.cars.clear(g);
            self.phase = Phase::Menu;
            self.menu_since = now;
            self.entering = None;
            self.wish = Wish::default();
            // The character that comes in next is alive.
            self.said_dead = false;
        }
        let seen = if self.stage.is_open() || net.place.is_some() || now.saturating_sub(self.menu_since) >= PLACE_WAIT_MS {
            self.stage.step(g, now, ped, net.place, self.wish.look.as_ref(), self.wish.view)
        } else {
            Default::default()
        };
        // The person shown is the one of the last wish.
        let still = seen.ready && !seen.busy && seen.posed && seen.failed.is_none();
        let who = self.wish.photo_of.as_ref().filter(|(_, look)| still && look.model == seen.model);
        self.booth.step(now, who.map(|(id, look)| (*id, look)), crate::photo::take);
        let known = Known {
            roster: net.roster.clone(),
            answer: net.answer.clone(),
            trouble: crate::ui::trouble(&net.state, net.socket_error.as_deref()),
            seen,
            colours: self.wish.colours_of.map(|item| (item, g.colours_of(item))),
        };
        self.wish = g.menu(Some(Feed::Choosing(known)));
        if let Some((number, ask)) = self.wish.ask.take() {
            if let Ask::Play { .. } | Ask::Change { .. } = ask {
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
        self.peds.clear(g);
        self.passers.clear(g);
        self.street.clear(g);
        self.cars.clear(g);
        self.body.world_gone();
        self.shops.world_gone();
        self.stage.world_gone(g);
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
        if let Some(ped) = ped
            && now.saturating_sub(self.last_second) >= SECOND_MS
        {
            self.last_second = now;
            // Not in the menu, nor on the way in.
            if self.phase == Phase::Freeroam {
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
        self.home = Some([pos[0], pos[1], pos[2], heading]);
        Some(Pose { pos, heading, vel, flags: pose_flags(g.gait(ped)), rot: [0.0; 2] })
    }
}

/// The vehicles as [`Cars`] takes them.
pub fn car_view(net: &Shared, now: u64) -> View {
    let server_now = net.server_now(now);
    let cars = net.remotes.values().filter(|r| r.kind == ENTITY_VEHICLE).map(|r| {
        let at = |behind: u32| server_now.and_then(|t| r.timeline.at(t.wrapping_sub(behind)));
        CarInfo { net: r.net, model: r.model, pose: at(SMOOTH_DELAY_MS), ahead: at(0) }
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
    }
}

/// The other players and where they are now.
fn players(net: &Shared, now: u64) -> Vec<(u16, [f32; 3])> {
    let Some(t) = net.server_now(now) else { return Vec::new() };
    let others = net.remotes.values().filter(|r| r.kind == ENTITY_PLAYER);
    others.filter_map(|r| Some((r.net, r.timeline.at(t)?.pos))).collect()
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
            let fresh = match (server_now, r.timeline.last_t()) {
                (Some(t), Some(last)) => tdiff(t, last) < STALE_MS as i32,
                _ => false,
            };
            RemoteInfo { net: r.net, look: r.look, manner: r.manner, pose, seat, dead: r.dead, npc: r.model.filter(|_| kind == ENTITY_PED), fresh }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{ConnState, RemoteView};
    use crate::remotes::fake::FakeGame;
    use seventh_proto::Timeline;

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
    fn arrives_then_freeroams() {
        let mut r = Run::in_freeroam(&[]);
        assert_eq!(r.m.stats.arrivals, 1);
        assert_eq!(r.g.set_coords, 1, "one try was enough");
        r.frames(1);
        r.out.clear();
        r.frames(4);
        assert!(matches!(r.out.as_slice(), [Outgoing::Move(_)]), "a pose every 50 ms: {:?}", r.out);
        let police = |r: &Run| (r.g.no_wanted, r.g.log.iter().filter(|l| *l == "police").count());
        let before = police(&r);
        r.frames(63);
        assert_eq!(police(&r), (before.0, before.1 + 1), "the police may come, said once a second");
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
            RemoteView { net: 3, owner: 3, kind: 1, name: "Bob".into(), look: None, level: None, manner: Default::default(), model: None, seat: None, dead: false, timeline: tl, last_rx: base },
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
                        p[1].g.seated.insert(me, (c, 0));
                        stage = 2;
                    }
                }
            }
            if stage == 2 && t > 13.0 {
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

    /// A full street over a real server, as `two_games_over_a_server`.
    #[test]
    #[ignore]
    fn two_games_with_one_street() {
        use crate::crowd::{Kind, Near, Ride};
        use std::time::{Duration, Instant};
        let server = std::env::var("SEVENTH_TEST_SERVER").expect("SEVENTH_TEST_SERVER");
        let mut p: Vec<_> = ["Ana", "Beto"]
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
                    let ride = Ride { vehicle: car.handle, seat: -1 };
                    let driver = own(base + 100 + i, Kind::Person, 6, i as f32, Some(ride));
                    for n in [car, driver, own(base + 200 + i, Kind::Person, 6, i as f32, None)] {
                        g.add_vehicle(n.handle, n.model, n.pos);
                        g.velocities.insert(n.handle, [1.4, 0.0, 0.0]);
                        g.street.push(n);
                    }
                }
                (g, Machine::new(&cfg), shared, tx)
            })
            .into();
        let begin = Instant::now();
        let mut full_at = None;
        while begin.elapsed() < Duration::from_secs(22) {
            for (g, m, shared, tx) in &mut p {
                let net = shared.lock().unwrap().clone();
                g.frame += 1;
                let mut out = Vec::new();
                m.step(g, crate::now_ms(), &net, &mut out);
                for n in &g.street {
                    g.coords.get_mut(&n.handle).unwrap()[0] += 1.4 * 0.03;
                }
                out.into_iter().for_each(|o| tx.send(o).unwrap());
            }
            if full_at.is_none() && p.iter().any(|q| q.1.passers.len() == 36 && q.1.cars.shown() == 28) {
                full_at = Some(begin.elapsed().as_secs_f32());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let shows: Vec<_> = p.iter().map(|q| (q.1.passers.len(), q.1.cars.shown(), q.1.street.shared(), q.1.cars.street().count())).collect();
        println!("(people shown, cars shown, people shared, cars shared): {shows:?}, all there after {full_at:?} s");
        let shower = (shows[0].0 == 0) as usize;
        assert_eq!((shows[shower], shows[1 - shower]), ((36, 28, 0, 0), (0, 0, 36, 28)));
        assert!(p[shower].0.filled.last() == Some(&0.0) && !p[shower].0.emptied.is_empty());
        assert!(p[1 - shower].0.emptied.is_empty() && p[1 - shower].0.filled.is_empty());
        for q in &p {
            q.3.send(Outgoing::Bye).unwrap();
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
