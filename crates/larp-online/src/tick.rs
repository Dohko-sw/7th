//! The state machine run on the game's script threads, one step per frame:
//!
//! ```text
//! Connecting -> WaitWorld -> Arrive -> Freeroam
//!      ^           ^  (loading screen)  |
//!      |           +--------------------+
//!      +------- (not welcomed any more) --+
//! ```
//!
//! - **WaitWorld**: the world is up (the player ped exists, no loading screen, the screen faded
//!   in, the collision loaded around the ped) for 3 s; or at once, the frame a story script is
//!   ended, as VI:MP does (its teleport is in the same frame as the end of the prologue).
//! - **Arrive**: the spawn the server sent: up to 8 tries 1.5 s apart, `SET_ENTITY_COORDS_NO_OFFSET`
//!   and `START_PLAYER_TELEPORT` turn about, done when within 3 m.
//! - **Freeroam**: every second the police kept away; every 50 ms the own pose sent; every frame
//!   the remote peds ([`crate::remotes`]).
//! - **Story cut** (every phase but Connecting, every frame the world is up): the kill list (the
//!   story's scripts, [`crate::config::STORY_SCRIPTS`], and `LARP_ONLINE_KILL`) is looked for and
//!   ended, so the prologue of a new game never gets a frame in the world, as VI:MP does it
//!   ("first 0 ms after the world was up"). Never during the loading screen or before the fade
//!   in: the prologue is what brings the world up, and ending it there leaves the title loading
//!   forever (seen 2026-12-26). The frame a script is ended, the player is given back: the game
//!   unpaused, script cameras off, tasks cleared, position unfrozen (VI:MP's `release`: a story
//!   script that froze the player leaves a ped that animates in place, seen 2026-12-26), and the
//!   arrival starts. The same release once more at arrival.
//! - **Empty world** (`LARP_ONLINE_SCRIPTS=only`): every game script but the tick's own thread
//!   and the keep list ([`crate::config::WORLD_SCRIPTS`], `LARP_ONLINE_KEEP`) is ended, every
//!   frame the world is up: a new game's prologue leaves helper scripts behind that keep acting
//!   on the player (seen 2026-12-26: `E6902700`, `EA3310E8`), and VI:MP's world runs with the
//!   main thread and the ambient script alone.
//! - **Under the pause menu**: the owner thread is set not to pause with the game
//!   (`SET_THIS_SCRIPT_CAN_BE_PAUSED(false)`, once per elected thread), VI:MP's
//!   `pause_keep_running`.
//! - **Pause watchdog** (while the world is up): the game timer standing still for 300 ms of wall
//!   time means the game paused itself (a story script does that while it sets up; ended, it
//!   never unpauses: a black frame of 2 draws, seen 2026-12-26): `SET_GAME_PAUSED(false)`.
//!
//! Which script thread runs the step: of all the threads calling `PLAYER_PED_ID`, the one that
//! called most often over 60 frames is the owner ([`Election`], as `bench_route` does it); when it
//! falls silent for 90 frames another is elected. One step per frame, whoever calls first.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use seventh_proto::{Pose, tdiff};

use crate::natives::{Entity, Game, pose_flags};
use crate::net::{Outgoing, Shared};
use crate::remotes::{RemoteInfo, RemotePeds, STALE_MS};
use crate::Config;

/// Seconds the world must be ready before arrival.
pub const WORLD_SETTLE_MS: u64 = 3_000;
/// Waiting this long for a SPAWN after the world is ready: freeroam where we are.
pub const SPAWN_WAIT_MS: u64 = 10_000;
pub const ARRIVE_TRIES: u8 = 8;
pub const ARRIVE_RETRY_MS: u64 = 1_500;
pub const ARRIVE_WITHIN_M: f32 = 3.0;
pub const POSE_EVERY_MS: u64 = 50;
pub const SECOND_MS: u64 = 1_000;
/// The game timer standing still this long while the world is up: the game is paused, unpause it.
pub const PAUSE_STALL_MS: u64 = 300;
/// The remote timelines are played this far behind the shared clock.
pub const PLAYBACK_DELAY_MS: u32 = 120;
const ELECTION_WINDOW_FRAMES: u32 = 60;
const ELECTION_SILENCE_FRAMES: u32 = 90;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Connecting,
    WaitWorld { ready_since: Option<u64> },
    Arrive { target: [f32; 4], tries: u8, next: u64 },
    Freeroam,
}

/// Which script thread owns the tick (`bench_route`'s algorithm).
#[derive(Debug, Default)]
pub struct Election {
    started: Option<u32>,
    owner: Option<(u32, u32)>,
    seen: BTreeMap<u32, (u32, u32)>,
}

impl Election {
    /// Whether the call from `script` at `frame` runs the step.
    pub fn accepts(&mut self, frame: u32, script: u32) -> bool {
        if let Some((id, last_seen)) = self.owner {
            if id == script {
                self.owner = Some((id, frame));
                return true;
            }
            if frame.wrapping_sub(last_seen) < ELECTION_SILENCE_FRAMES {
                return false;
            }
            self.owner = None;
        }
        let start = *self.started.get_or_insert(frame);
        let seen = self.seen.entry(script).or_default();
        if seen.0 == 0 || seen.1 != frame {
            seen.0 += 1;
            seen.1 = frame;
        }
        if frame.wrapping_sub(start) < ELECTION_WINDOW_FRAMES {
            return false;
        }
        let Some((&best, _)) = self.seen.iter().max_by_key(|(id, (count, _))| (*count, Reverse(**id))) else {
            return false;
        };
        self.owner = Some((best, frame));
        self.seen.clear();
        self.started = None;
        best == script
    }

    pub fn owner(&self) -> Option<u32> {
        self.owner.map(|o| o.0)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub steps: u64,
    pub poses_sent: u64,
    pub arrivals: u32,
    pub scripts_ended: u32,
    pub unpauses: u32,
}

pub struct Machine {
    pub phase: Phase,
    election: Election,
    last_frame: Option<u32>,
    /// The SPAWN count acted on.
    spawn_seen: u32,
    world_ready_at: Option<u64>,
    last_pose_at: u64,
    prev_pos: Option<([f32; 3], u64)>,
    last_second: u64,
    scripts_logged: bool,
    kill: Vec<u32>,
    only_kept: bool,
    keep: Vec<u32>,
    /// The thread set not to pause with the game.
    unpausable: Option<u32>,
    /// How many times each hash of the kill list was ended, for the arrival report.
    ended: BTreeMap<u32, u32>,
    /// The game timer last read and when (wall ms) it last changed.
    timer_seen: Option<(u32, u64)>,
    /// A story script was ended: the world is ours, no need to let it settle before arriving.
    released: bool,
    peds_enabled: bool,
    pub peds: RemotePeds,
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
            spawn_seen: 0,
            world_ready_at: None,
            last_pose_at: 0,
            prev_pos: None,
            last_second: 0,
            scripts_logged: false,
            kill: cfg.kill.clone(),
            only_kept: cfg.only_kept,
            keep: cfg.keep.clone(),
            unpausable: None,
            ended: BTreeMap::new(),
            timer_seen: None,
            released: false,
            peds_enabled: cfg.peds,
            peds: RemotePeds::new(cfg.model),
            stats: Stats::default(),
            my_pos: None,
        }
    }

    pub fn owner_thread(&self) -> Option<u32> {
        self.election.owner()
    }

    /// One call of `PLAYER_PED_ID`: a step if this is the frame's first call from the owner thread.
    pub fn step(&mut self, g: &mut impl Game, now: u64, net: &Shared, out: &mut Vec<Outgoing>) {
        let Some(frame) = g.frame_count() else { return };
        if self.last_frame == Some(frame) {
            return;
        }
        let Some(thread) = g.this_thread() else { return };
        if !self.election.accepts(frame, thread) {
            return;
        }
        self.last_frame = Some(frame);
        self.stats.steps += 1;
        if self.unpausable != Some(thread) {
            self.unpausable = Some(thread);
            g.keep_this_script_running();
            tracing::info!("online: tick on script thread {thread}: set not to pause with the game");
        }
        self.run(g, now, net, out);
    }

    fn run(&mut self, g: &mut impl Game, now: u64, net: &Shared, out: &mut Vec<Outgoing>) {
        if !net.state.is_welcomed() {
            if self.phase != Phase::Connecting {
                tracing::info!("online: not connected: waiting for the server");
                self.peds.clear(g);
                self.phase = Phase::Connecting;
                self.released = false;
            }
            return;
        }
        if self.phase == Phase::Connecting {
            self.phase = Phase::WaitWorld { ready_since: None };
            self.world_ready_at = None;
        }
        let loading = g.loading_screen();
        if loading && !matches!(self.phase, Phase::WaitWorld { .. } | Phase::Connecting) {
            tracing::info!("online: loading screen: waiting for the world again");
            self.peds.clear(g);
            self.phase = Phase::WaitWorld { ready_since: None };
            self.released = false;
            self.world_ready_at = None;
        }
        let ped = g.player_ped().filter(|&p| g.entity_exists(p));
        let world_up = match ped {
            Some(p) => !loading && !g.screen_faded_out() && g.screen_faded_in() && g.collision_loaded_around(p),
            None => false,
        };
        if world_up {
            self.watch_pause(g, now);
            if self.cut_story(g) > 0
                && let Some(p) = ped
            {
                Self::release(g, p);
                self.released = true;
            }
        } else {
            self.timer_seen = None;
        }
        match self.phase {
            Phase::Connecting => {}
            Phase::WaitWorld { ready_since } => {
                if !world_up {
                    self.phase = Phase::WaitWorld { ready_since: None };
                    return;
                }
                let since = ready_since.unwrap_or(now);
                self.phase = Phase::WaitWorld { ready_since: Some(since) };
                if !self.released && now.saturating_sub(since) < WORLD_SETTLE_MS {
                    return;
                }
                let ready_at = *self.world_ready_at.get_or_insert(now);
                match net.spawn {
                    Some((target, seq)) if seq != self.spawn_seen => {
                        self.spawn_seen = seq;
                        tracing::info!("online: world ready: going to the spawn");
                        self.phase = Phase::Arrive { target, tries: 0, next: now };
                        if let Some(ped) = ped {
                            self.arrive(g, ped, now);
                        }
                    }
                    Some(_) => self.enter_freeroam(g, now, ped),
                    None if now.saturating_sub(ready_at) >= SPAWN_WAIT_MS => {
                        tracing::warn!("online: no spawn from the server after {} s: freeroam here", SPAWN_WAIT_MS / 1000);
                        self.enter_freeroam(g, now, ped);
                    }
                    None => {}
                }
            }
            Phase::Arrive { .. } => {
                if let Some(ped) = ped {
                    self.arrive(g, ped, now);
                }
            }
            Phase::Freeroam => {
                if let Some((target, seq)) = net.spawn
                    && seq != self.spawn_seen
                {
                    self.spawn_seen = seq;
                    tracing::info!("online: a new spawn from the server: going there");
                    self.phase = Phase::Arrive { target, tries: 0, next: now };
                    if let Some(ped) = ped {
                        self.arrive(g, ped, now);
                    }
                    return;
                }
                let Some(ped) = ped else { return };
                if now.saturating_sub(self.last_second) >= SECOND_MS {
                    self.last_second = now;
                    self.every_second(g, ped);
                }
                if now.saturating_sub(self.last_pose_at) >= POSE_EVERY_MS {
                    self.last_pose_at = now;
                    if let Some(p) = self.own_pose(g, ped, now) {
                        out.push(Outgoing::Move(p));
                        self.stats.poses_sent += 1;
                    }
                }
                if self.peds_enabled {
                    let infos = remote_infos(net, now);
                    self.peds.update(g, now, &infos);
                }
            }
        }
    }

    /// One try of the arrival when it is due: done within 3 m, given up after 8 tries.
    fn arrive(&mut self, g: &mut impl Game, ped: Entity, now: u64) {
        let Phase::Arrive { target, tries, next } = self.phase else { return };
        if now < next {
            return;
        }
        let dist = g.coords(ped).map(|p| {
            let d = [p[0] - target[0], p[1] - target[1], p[2] - target[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        });
        if tries > 0 && dist.is_some_and(|d| d <= ARRIVE_WITHIN_M) {
            tracing::info!("online: arrived at the spawn after {tries} tr{}", if tries == 1 { "y" } else { "ies" });
            self.stats.arrivals += 1;
            self.enter_freeroam(g, now, Some(ped));
            return;
        }
        if tries >= ARRIVE_TRIES {
            tracing::warn!(
                "online: still {:.0} m from the spawn after {tries} tries: freeroam here",
                dist.unwrap_or(f32::NAN)
            );
            self.enter_freeroam(g, now, Some(ped));
            return;
        }
        let pos = [target[0], target[1], target[2]];
        if tries % 2 == 0 {
            g.set_coords_no_offset(ped, pos);
            g.set_heading(ped, target[3]);
        } else {
            g.player_teleport(pos, target[3]);
        }
        self.phase = Phase::Arrive { target, tries: tries + 1, next: now + ARRIVE_RETRY_MS };
    }

    /// The player given back after a story script was ended (VI:MP's `release`): the game
    /// unpaused, script cameras off, the ped's tasks cleared and its position unfrozen.
    fn release(g: &mut impl Game, ped: Entity) {
        g.unpause();
        g.script_cams_off();
        g.clear_tasks(ped);
        g.unfreeze(ped);
    }

    fn enter_freeroam(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>) {
        self.phase = Phase::Freeroam;
        self.last_second = 0;
        self.last_pose_at = 0;
        self.prev_pos = None;
        if !self.scripts_logged {
            self.scripts_logged = true;
            match ped {
                Some(p) => Self::release(g, p),
                None => g.script_cams_off(),
            }
            let scripts = g.running_scripts();
            let list: Vec<String> = scripts.iter().map(|(t, h)| format!("{h:08x}:{t}")).collect();
            let ended: Vec<String> = self.ended.iter().map(|(h, n)| format!("{h:08x} x{n}")).collect();
            tracing::info!(
                "online: at arrival: {} script threads running ({}); story scripts ended so far: {}; released (unpaused, script cameras off, tasks cleared, unfrozen)",
                scripts.len(),
                list.join(" "),
                if ended.is_empty() { "none".to_string() } else { ended.join(", ") }
            );
        }
        let _ = now;
    }

    fn every_second(&mut self, g: &mut impl Game, ped: Entity) {
        g.no_wanted(ped);
    }

    /// Ends every running thread of the kill list, this frame (in `only` mode: every thread but
    /// ours and the keep list); returns how many. The first time a hash is ended is logged; the
    /// rest is counted for the arrival report.
    fn cut_story(&mut self, g: &mut impl Game) -> u32 {
        if self.kill.is_empty() && !self.only_kept {
            return 0;
        }
        let own = self.election.owner();
        let mut ended = 0;
        for (thread, hash) in g.running_scripts() {
            let cut = if self.only_kept {
                own != Some(thread) && !self.keep.contains(&hash)
            } else {
                self.kill.contains(&hash)
            };
            if cut {
                g.terminate_thread(thread);
                self.stats.scripts_ended += 1;
                ended += 1;
                let n = self.ended.entry(hash).or_insert(0);
                *n += 1;
                if *n == 1 {
                    tracing::info!(
                        "online: ended script {hash:08x} (thread {thread}): the story does not run online; released (unpaused, script cameras off, tasks cleared, unfrozen)"
                    );
                }
            }
        }
        ended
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
        self.prev_pos = Some((pos, now));
        self.my_pos = Some(pos);
        Some(Pose { pos, heading, vel, flags: pose_flags(g.gait(ped)), rot: [0.0; 2] })
    }
}

/// The remotes as the ped bookkeeping takes them: the pose at the render time and freshness.
pub fn remote_infos(net: &Shared, now: u64) -> Vec<RemoteInfo> {
    let server_now = net.server_now(now);
    net.remotes
        .values()
        .map(|r| {
            let pose = server_now.and_then(|t| r.timeline.at(t.wrapping_sub(PLAYBACK_DELAY_MS)));
            let fresh = match (server_now, r.timeline.last_t()) {
                (Some(t), Some(last)) => tdiff(t, last) < STALE_MS as i32,
                _ => false,
            };
            RemoteInfo { net: r.net, model: r.model, pose, fresh }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{ConnState, RemoteView};
    use crate::remotes::fake::FakeGame;
    use seventh_proto::Timeline;

    fn cfg() -> Config {
        Config {
            server: "s:1".into(),
            name: "me".into(),
            token: vec![],
            model: 0xF00D,
            kill: vec![0xDEAD],
            only_kept: false,
            keep: vec![],
            peds: true,
        }
    }

    fn welcomed() -> Shared {
        let mut s = Shared::new("me");
        s.state = ConnState::Welcomed { id: 7 };
        s.my_id = Some(7);
        s.offset = Some(1_000_000);
        s.spawn = Some(([100.0, 200.0, 30.0, 1.5], 1));
        s
    }

    /// Runs one step per frame from `now`, `frames` frames 16 ms apart.
    fn frames(m: &mut Machine, g: &mut FakeGame, net: &Shared, now: &mut u64, n: u32, out: &mut Vec<Outgoing>) {
        for _ in 0..n {
            g.frame += 1;
            *now += 16;
            m.step(g, *now, net, out);
        }
    }

    #[test]
    fn election_is_one_owner_and_one_step_per_frame() {
        let mut e = Election::default();
        // Thread 5 calls every frame, thread 9 every other frame.
        for f in 0..ELECTION_WINDOW_FRAMES {
            assert!(!e.accepts(f, 5));
            if f % 2 == 0 {
                assert!(!e.accepts(f, 9));
            }
        }
        assert!(e.accepts(ELECTION_WINDOW_FRAMES, 5));
        assert_eq!(e.owner(), Some(5));
        assert!(!e.accepts(ELECTION_WINDOW_FRAMES, 9));
        assert!(e.accepts(ELECTION_WINDOW_FRAMES + 1, 5));
        // The owner silent for 90 frames: a new election starts.
        assert!(!e.accepts(ELECTION_WINDOW_FRAMES + 1 + ELECTION_SILENCE_FRAMES, 9));
        assert_eq!(e.owner(), None);

        // The machine takes one step per frame even when the owner calls several times.
        let mut m = Machine::new(&cfg());
        let mut g = FakeGame::in_world();
        let net = welcomed();
        let mut out = Vec::new();
        let mut now = 0;
        frames(&mut m, &mut g, &net, &mut now, ELECTION_WINDOW_FRAMES + 1, &mut out);
        let steps = m.stats.steps;
        assert!(steps >= 1);
        m.step(&mut g, now, &net, &mut out);
        m.step(&mut g, now, &net, &mut out);
        assert_eq!(m.stats.steps, steps);
    }

    #[test]
    fn waits_three_seconds_then_arrives_then_freeroams() {
        let mut m = Machine::new(&cfg());
        let mut g = FakeGame::in_world();
        let mut net = welcomed();
        let mut out = Vec::new();
        let mut now = 0;
        frames(&mut m, &mut g, &net, &mut now, ELECTION_WINDOW_FRAMES + 2, &mut out);
        assert!(matches!(m.phase, Phase::WaitWorld { ready_since: Some(_) }));
        // A loading screen resets the three seconds.
        g.loading = true;
        frames(&mut m, &mut g, &net, &mut now, 2, &mut out);
        assert_eq!(m.phase, Phase::WaitWorld { ready_since: None });
        g.loading = false;
        frames(&mut m, &mut g, &net, &mut now, 2, &mut out);
        let since = match m.phase {
            Phase::WaitWorld { ready_since: Some(s) } => s,
            p => panic!("{p:?}"),
        };
        now = since + WORLD_SETTLE_MS;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        // The first try: SET_ENTITY_COORDS_NO_OFFSET. The fake does not move us until told.
        assert!(matches!(m.phase, Phase::Arrive { tries: 1, .. }));
        assert_eq!(g.set_coords, 1);
        // But the fake applied the coords, so the next try finds us within 3 m.
        now += ARRIVE_RETRY_MS;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(m.phase, Phase::Freeroam);
        assert_eq!(m.stats.arrivals, 1);
        // Freeroam: police off every second, the kill list every frame, a pose every 50 ms.
        assert_eq!((g.cams_off, g.unfrozen, g.cleared_tasks), (1, 1, 1), "released once at arrival");
        g.scripts = vec![(11, 0xDEAD), (12, 0xBEEF)];
        out.clear();
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(g.no_wanted, 1);
        assert_eq!(g.terminated, vec![11]);
        g.scripts.push((13, 0xDEAD));
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(g.terminated, vec![11, 13], "the next frame, not the next second");
        assert!(matches!(out.as_slice(), [Outgoing::Move(_)]));
        frames(&mut m, &mut g, &net, &mut now, 2, &mut out);
        assert_eq!(out.len(), 1, "not before 50 ms");
        frames(&mut m, &mut g, &net, &mut now, 2, &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(g.no_wanted, 1, "once a second");
        // A new spawn from the server: we go there.
        net.spawn = Some(([500.0, 500.0, 10.0, 0.0], 2));
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert!(matches!(m.phase, Phase::Arrive { tries: 1, .. }));
        // Dropped by the server: back to Connecting; welcomed again: the world is waited for
        // again but the spawn already acted on does not teleport us again.
        net.state = ConnState::Lost;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(m.phase, Phase::Connecting);
        net.state = ConnState::Welcomed { id: 7 };
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert!(matches!(m.phase, Phase::WaitWorld { .. }));
        now += WORLD_SETTLE_MS;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(m.phase, Phase::Freeroam);
    }

    #[test]
    fn story_scripts_are_ended_from_the_first_frame_the_world_is_up() {
        let c = Config::from_values(Some("s:1"), Some("me"), None, None, None, None, None, None).unwrap();
        let mut m = Machine::new(&c);
        let mut g = FakeGame::in_world();
        // The prologue and the story's script run during the loading screen: left alone there,
        // the prologue is what brings the world up. Ours (2) is never touched.
        g.scripts = vec![(2, 0x5B5E_EFFE), (28, 0xF024_C932), (34, 0x02FF_4AE9)];
        g.loading = true;
        let net = welcomed();
        let mut out = Vec::new();
        let mut now = 0;
        frames(&mut m, &mut g, &net, &mut now, ELECTION_WINDOW_FRAMES + 1, &mut out);
        assert!(g.terminated.is_empty(), "nothing ended while loading");
        g.loading = false;
        g.faded = true;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert!(g.terminated.is_empty(), "nor while faded out");
        g.faded = false;
        g.faded_in = false;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert!(g.terminated.is_empty(), "nor before the fade in");
        g.faded_in = true;
        g.collision = false;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert!(g.terminated.is_empty(), "nor before the collision is in");
        g.collision = true;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(g.terminated, vec![28, 34], "ended the first frame the world is up");
        assert_eq!(g.scripts, vec![(2, 0x5B5E_EFFE)]);
        // That same frame the player is given back and the arrival starts: no 3 s settle.
        assert_eq!((g.unpaused, g.cams_off, g.cleared_tasks, g.unfrozen), (1, 1, 1, 1));
        assert!(matches!(m.phase, Phase::Arrive { tries: 1, .. }), "{:?}", m.phase);
        assert_eq!(g.set_coords, 1, "teleported the frame the prologue ended");
        // The game starts the prologue again: ended again the same frame it shows up.
        g.scripts.push((40, 0xF024_C932));
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(g.terminated, vec![28, 34, 40]);
        assert_eq!(m.stats.scripts_ended, 3);
    }

    #[test]
    fn an_empty_world_ends_every_script_but_ours_and_the_kept() {
        let c = Config::from_values(Some("s:1"), Some("me"), None, None, None, None, Some("only"), Some("ABCD")).unwrap();
        let mut m = Machine::new(&c);
        let mut g = FakeGame::in_world();
        // Our thread is 42 (the fake's), whatever its hash; main and ambient kept by hash.
        g.scripts = vec![(42, 0x1111_1111), (2, 0x5B5E_EFFE), (38, 0xE690_2700), (39, 0xEA33_10E8), (40, 0x71BD_9CF7), (41, 0xABCD)];
        let net = welcomed();
        let mut out = Vec::new();
        let mut now = 0;
        frames(&mut m, &mut g, &net, &mut now, ELECTION_WINDOW_FRAMES + 1, &mut out);
        assert_eq!(g.terminated, vec![38, 39], "the prologue's helpers, nothing else");
        assert_eq!(g.kept_running, vec![42], "our thread set not to pause, once");
        assert_eq!(m.stats.scripts_ended, 2);
    }

    #[test]
    fn a_game_paused_with_the_world_up_is_unpaused_after_300_ms() {
        let mut m = Machine::new(&cfg());
        let mut g = FakeGame::in_world();
        let net = welcomed();
        let mut out = Vec::new();
        let mut now = 0;
        m.phase = Phase::Freeroam;
        m.spawn_seen = 1;
        frames(&mut m, &mut g, &net, &mut now, ELECTION_WINDOW_FRAMES + 2, &mut out);
        assert_eq!(g.unpaused, 0, "the timer moves: nothing to do");
        g.paused = true;
        frames(&mut m, &mut g, &net, &mut now, 18, &mut out);
        assert_eq!(g.unpaused, 0, "288 ms: not yet");
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!((g.unpaused, m.stats.unpauses), (1, 1));
        assert!(!g.paused);
        frames(&mut m, &mut g, &net, &mut now, 30, &mut out);
        assert_eq!(g.unpaused, 1, "the timer moves again: once was enough");
        // Not while the world is down (a loading screen stops the timer legitimately).
        g.paused = true;
        g.loading = true;
        frames(&mut m, &mut g, &net, &mut now, 40, &mut out);
        assert_eq!(g.unpaused, 1);
    }

    #[test]
    fn arrival_alternates_and_gives_up_after_eight_tries() {
        let mut m = Machine::new(&cfg());
        let mut g = FakeGame::in_world();
        let net = welcomed();
        let mut out = Vec::new();
        let mut now = 0;
        frames(&mut m, &mut g, &net, &mut now, ELECTION_WINDOW_FRAMES + 1, &mut out);
        now += WORLD_SETTLE_MS;
        m.phase = Phase::WaitWorld { ready_since: Some(now - WORLD_SETTLE_MS) };
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert!(matches!(m.phase, Phase::Arrive { tries: 1, .. }));
        // The world keeps putting us back far away.
        for i in 1..ARRIVE_TRIES {
            g.coords.insert(g.player.unwrap(), [0.0, 0.0, 10.0]);
            now += ARRIVE_RETRY_MS;
            frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
            if i < ARRIVE_TRIES - 1 {
                assert!(matches!(m.phase, Phase::Arrive { tries, .. } if tries == i + 1), "{:?}", m.phase);
            }
        }
        g.coords.insert(g.player.unwrap(), [0.0, 0.0, 10.0]);
        now += ARRIVE_RETRY_MS;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(m.phase, Phase::Freeroam, "gave up");
        assert_eq!(g.teleports, 4, "every odd try is START_PLAYER_TELEPORT");
        assert_eq!(g.set_coords, 4);
        assert_eq!(m.stats.arrivals, 0);
    }

    #[test]
    fn own_pose_has_velocity_and_flags_and_remotes_are_placed_behind() {
        let mut m = Machine::new(&cfg());
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(0xF00D);
        g.gait.running = true;
        let mut net = welcomed();
        let mut tl = Timeline::default();
        let server_now = |now: u64| (now as i64 + 1_000_000) as u32;
        let base = 10_000u64;
        tl.push(server_now(base) - 1000, Pose { pos: [0.0, 0.0, 0.0], vel: [1.0, 0.0, 0.0], ..Pose::default() });
        tl.push(server_now(base), Pose { pos: [1.0, 0.0, 0.0], vel: [1.0, 0.0, 0.0], ..Pose::default() });
        net.remotes.insert(
            3,
            RemoteView { net: 3, owner: 3, kind: 1, name: "Bob".into(), model: None, timeline: tl, last_rx: base },
        );
        m.phase = Phase::Freeroam;
        m.spawn_seen = 1;
        let mut out = Vec::new();
        let mut now = base - 16;
        // Elect first.
        for _ in 0..=ELECTION_WINDOW_FRAMES {
            g.frame += 1;
            m.step(&mut g, now, &net, &mut out);
        }
        // The first step (at base - 16) took a pose at [0, 0, 10]; 100 ms later we are 1 m on.
        assert!(matches!(out.as_slice(), [Outgoing::Move(_)]), "{out:?}");
        out.clear();
        g.coords.insert(g.player.unwrap(), [1.0, 0.0, 10.0]);
        now = base - 16 + 100 - 16;
        frames(&mut m, &mut g, &net, &mut now, 1, &mut out);
        assert_eq!(now, base + 84);
        let Some(Outgoing::Move(p)) = out.last() else { panic!("{out:?}") };
        assert!((p.vel[0] - 10.0).abs() < 0.01, "1 m in 100 ms: {:?}", p.vel);
        assert_eq!(p.flags & seventh_proto::GAIT_MASK, 2);
        assert_eq!(m.my_pos, Some([1.0, 0.0, 10.0]));
        // The remote ped was created (one per frame) and placed 120 ms behind the clock.
        assert_eq!(g.created.len(), 1);
        let infos = remote_infos(&net, now);
        assert_eq!(infos.len(), 1);
        assert!(infos[0].fresh);
        let at = infos[0].pose.unwrap().pos[0];
        // now = base + 84: render time base - 36 ms, between the two samples: x = 0.964.
        assert!((at - 0.964).abs() < 0.01, "{at}");
        // Six seconds later with no new sample it is stale.
        let infos = remote_infos(&net, now + 6_000);
        assert!(!infos[0].fresh);
    }
}
