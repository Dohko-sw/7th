//! The other players' peds: one creation per frame (the model requested first, without blocking),
//! made passive, placed each frame from the timeline, deleted when the player is gone or has sent
//! no pose for 5 s, created again when the game deleted the ped. Pure bookkeeping over [`Game`].

use std::collections::BTreeMap;

use seventh_proto::Pose;

use crate::natives::{Entity, Game};

/// A remote without a pose sample for this long has its ped removed.
pub const STALE_MS: u64 = 5_000;
/// After a refused creation, the next try.
const RETRY_MS: u64 = 3_000;
/// A model requested for this long and still not loaded is given up as bad.
const MODEL_WAIT_MS: u64 = 10_000;

/// What the tick knows of one remote this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoteInfo {
    pub net: u16,
    /// Its APPEARANCE model, if any.
    pub model: Option<u64>,
    /// Where it is at the render time (the timeline 120 ms behind), if it has samples.
    pub pose: Option<Pose>,
    /// A pose arrived within `STALE_MS`.
    pub fresh: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RemotePed {
    pub ped: Option<Entity>,
    /// The model of the ped (or the one being requested).
    pub model: u64,
    /// When the model request started.
    pub requested_at: Option<u64>,
    pub fails: u8,
    pub next_try: u64,
}

#[derive(Debug, Default)]
pub struct RemotePeds {
    peds: BTreeMap<u16, RemotePed>,
    /// Models the game would not make this session: players with them show as the fallback.
    bad_models: Vec<u64>,
    fallback: u64,
    pub created: u32,
    pub recreated: u32,
    pub deleted: u32,
}

impl RemotePeds {
    pub fn new(fallback: u64) -> Self {
        RemotePeds { fallback, ..Default::default() }
    }

    pub fn len(&self) -> usize {
        self.peds.values().filter(|p| p.ped.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, net: u16) -> Option<&RemotePed> {
        self.peds.get(&net)
    }

    pub fn bad_models(&self) -> &[u64] {
        &self.bad_models
    }

    fn model_for(&self, wanted: Option<u64>) -> u64 {
        match wanted {
            Some(m) if m != 0 && !self.bad_models.contains(&m) => m,
            _ => self.fallback,
        }
    }

    /// Deletes every ped (leaving the server, a loading screen).
    pub fn clear(&mut self, g: &mut impl Game) {
        for (_, p) in std::mem::take(&mut self.peds) {
            if let Some(e) = p.ped {
                g.delete_ped(e);
                self.deleted += 1;
            }
        }
    }

    /// One frame: removals, at most one creation, then placement.
    pub fn update(&mut self, g: &mut impl Game, now: u64, remotes: &[RemoteInfo]) {
        // Gone from the server's list: the ped goes.
        let present: Vec<u16> = remotes.iter().map(|r| r.net).collect();
        let gone: Vec<u16> = self.peds.keys().copied().filter(|n| !present.contains(n)).collect();
        for net in gone {
            if let Some(p) = self.peds.remove(&net)
                && let Some(e) = p.ped
            {
                g.delete_ped(e);
                self.deleted += 1;
            }
        }
        // Silent for 5 s: the ped goes, the entry stays (it comes back with the next pose).
        for r in remotes.iter().filter(|r| !r.fresh) {
            if let Some(p) = self.peds.get_mut(&r.net)
                && let Some(e) = p.ped.take()
            {
                g.delete_ped(e);
                self.deleted += 1;
            }
        }
        // The game deleted one: create it again.
        for (net, p) in self.peds.iter_mut() {
            if let Some(e) = p.ped
                && !g.entity_exists(e)
            {
                tracing::info!("online: the game removed player {net}'s ped: creating it again");
                p.ped = None;
                p.next_try = now + 1000;
                self.recreated += 1;
            }
        }
        // One creation per frame.
        let candidate = remotes.iter().find(|r| {
            r.fresh
                && r.pose.is_some()
                && self.peds.get(&r.net).is_none_or(|p| p.ped.is_none() && p.next_try <= now)
        });
        if let Some(r) = candidate {
            self.create(g, now, r);
        }
        // Placement.
        for r in remotes {
            let Some(p) = self.peds.get(&r.net) else { continue };
            let (Some(e), Some(pose)) = (p.ped, r.pose) else { continue };
            g.set_coords_no_offset(e, pose.pos);
            g.set_heading(e, pose.heading);
            g.set_velocity(e, pose.vel);
        }
    }

    fn create(&mut self, g: &mut impl Game, now: u64, r: &RemoteInfo) {
        let model = self.model_for(r.model);
        let entry = self.peds.entry(r.net).or_default();
        if entry.requested_at.is_none() || entry.model != model {
            entry.model = model;
            entry.requested_at = Some(now);
        }
        if !g.request_model(model) {
            if now.saturating_sub(entry.requested_at.unwrap_or(now)) >= MODEL_WAIT_MS {
                entry.requested_at = None;
                self.give_up_model(r.net, model);
            }
            return;
        }
        let Some(pose) = r.pose else { return };
        match g.create_ped(model, pose.pos, pose.heading) {
            Some(e) => {
                g.make_passive(e);
                let entry = self.peds.entry(r.net).or_default();
                entry.ped = Some(e);
                entry.fails = 0;
                entry.requested_at = None;
                self.created += 1;
                tracing::info!("online: player {}'s ped created with model {model:#018x}", r.net);
            }
            None => {
                let entry = self.peds.entry(r.net).or_default();
                entry.fails = entry.fails.saturating_add(1);
                entry.requested_at = None;
                if model != self.fallback {
                    self.give_up_model(r.net, model);
                } else {
                    entry.next_try = now + RETRY_MS;
                    tracing::info!("online: player {}'s ped refused (try {}), again in 3 s", r.net, entry.fails);
                }
            }
        }
    }

    fn give_up_model(&mut self, net: u16, model: u64) {
        if model != self.fallback && !self.bad_models.contains(&model) {
            self.bad_models.push(model);
            tracing::info!(
                "online: model {model:#018x} can't be made here: players with it show as {:#018x} (player {net} first)",
                self.fallback
            );
        } else if let Some(p) = self.peds.get_mut(&net) {
            p.next_try = p.next_try.max(RETRY_MS);
        }
    }
}

#[cfg(test)]
pub(crate) mod fake {
    //! A game that remembers what was asked of it.

    use std::collections::{BTreeMap, BTreeSet};

    use crate::natives::{Entity, Gait, Game};

    #[derive(Debug, Default)]
    pub(crate) struct FakeGame {
        pub(crate) player: Option<Entity>,
        pub(crate) frame: u32,
        pub(crate) thread: u32,
        pub(crate) loading: bool,
        pub(crate) faded: bool,
        pub(crate) existing: BTreeSet<Entity>,
        pub(crate) coords: BTreeMap<Entity, [f32; 3]>,
        pub(crate) headings: BTreeMap<Entity, f32>,
        pub(crate) gait: Gait,
        /// Models that load (others never do).
        pub(crate) loaded_models: BTreeSet<u64>,
        /// Models the creation refuses.
        pub(crate) refused_models: BTreeSet<u64>,
        pub(crate) next_handle: u64,
        pub(crate) scripts: Vec<(u32, u32)>,
        /// Everything called, in order: a name and a few numbers.
        pub(crate) log: Vec<String>,
        pub(crate) teleports: u32,
        pub(crate) set_coords: u32,
        pub(crate) created: Vec<Entity>,
        pub(crate) deleted: Vec<Entity>,
        pub(crate) terminated: Vec<u32>,
        pub(crate) no_wanted: u32,
        pub(crate) cams_off: u32,
        pub(crate) faded_in: bool,
        pub(crate) collision: bool,
        /// The game timer stops while this is set; `unpause` clears it.
        pub(crate) paused: bool,
        timer: u32,
        pub(crate) unpaused: u32,
        pub(crate) cleared_tasks: u32,
        pub(crate) unfrozen: u32,
        pub(crate) kept_running: Vec<u32>,
    }

    impl FakeGame {
        pub(crate) fn in_world() -> FakeGame {
            let player = [0x5EED, 1];
            let mut g = FakeGame {
                player: Some(player),
                frame: 1,
                thread: 42,
                next_handle: 100,
                faded_in: true,
                collision: true,
                ..Default::default()
            };
            g.existing.insert(player);
            g.coords.insert(player, [0.0, 0.0, 10.0]);
            g.headings.insert(player, 0.0);
            g
        }
    }

    impl Game for FakeGame {
        fn player_ped(&mut self) -> Option<Entity> {
            self.player
        }
        fn frame_count(&mut self) -> Option<u32> {
            Some(self.frame)
        }
        fn this_thread(&mut self) -> Option<u32> {
            Some(self.thread)
        }
        fn loading_screen(&mut self) -> bool {
            self.loading
        }
        fn screen_faded_out(&mut self) -> bool {
            self.faded
        }
        fn screen_faded_in(&mut self) -> bool {
            self.faded_in && !self.faded
        }
        fn collision_loaded_around(&mut self, _e: Entity) -> bool {
            self.collision
        }
        fn game_timer(&mut self) -> Option<u32> {
            if !self.paused {
                self.timer = self.frame.wrapping_mul(16);
            }
            Some(self.timer)
        }
        fn unpause(&mut self) {
            self.unpaused += 1;
            self.paused = false;
        }
        fn clear_tasks(&mut self, _ped: Entity) {
            self.cleared_tasks += 1;
        }
        fn unfreeze(&mut self, _ped: Entity) {
            self.unfrozen += 1;
        }
        fn keep_this_script_running(&mut self) {
            self.kept_running.push(self.thread);
        }
        fn entity_exists(&mut self, e: Entity) -> bool {
            self.existing.contains(&e)
        }
        fn coords(&mut self, e: Entity) -> Option<[f32; 3]> {
            self.coords.get(&e).copied()
        }
        fn heading(&mut self, e: Entity) -> Option<f32> {
            self.headings.get(&e).copied()
        }
        fn set_coords_no_offset(&mut self, e: Entity, pos: [f32; 3]) {
            self.set_coords += 1;
            self.coords.insert(e, pos);
            self.log.push(format!("coords {e:?} {pos:?}"));
        }
        fn set_heading(&mut self, e: Entity, heading: f32) {
            self.headings.insert(e, heading);
        }
        fn set_velocity(&mut self, e: Entity, vel: [f32; 3]) {
            self.log.push(format!("vel {e:?} {vel:?}"));
        }
        fn player_teleport(&mut self, pos: [f32; 3], heading: f32) {
            self.teleports += 1;
            if let Some(p) = self.player {
                self.coords.insert(p, pos);
                self.headings.insert(p, heading);
            }
            self.log.push(format!("teleport {pos:?} {heading}"));
        }
        fn no_wanted(&mut self, _player_ped: Entity) {
            self.no_wanted += 1;
        }
        fn gait(&mut self, _ped: Entity) -> Gait {
            self.gait
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.log.push(format!("request {model:#x}"));
            self.loaded_models.contains(&model)
        }
        fn create_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity> {
            if self.refused_models.contains(&model) {
                return None;
            }
            self.next_handle += 1;
            let e = [self.next_handle, 2];
            self.existing.insert(e);
            self.coords.insert(e, pos);
            self.headings.insert(e, heading);
            self.created.push(e);
            self.log.push(format!("create {model:#x}"));
            Some(e)
        }
        fn make_passive(&mut self, ped: Entity) {
            self.log.push(format!("passive {ped:?}"));
        }
        fn delete_ped(&mut self, ped: Entity) {
            self.existing.remove(&ped);
            self.deleted.push(ped);
        }
        fn running_scripts(&mut self) -> Vec<(u32, u32)> {
            self.scripts.clone()
        }
        fn terminate_thread(&mut self, thread: u32) {
            self.terminated.push(thread);
            self.scripts.retain(|(t, _)| *t != thread);
        }
        fn script_cams_off(&mut self) {
            self.cams_off += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeGame;
    use super::*;

    const FALLBACK: u64 = 0xF00D;
    const BOB: u64 = 0xB0B;

    fn info(net: u16, model: Option<u64>, x: f32) -> RemoteInfo {
        RemoteInfo { net, model, pose: Some(Pose { pos: [x, 0.0, 0.0], ..Pose::default() }), fresh: true }
    }

    #[test]
    fn one_creation_per_frame_after_the_model_loads() {
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB]);
        let mut peds = RemotePeds::new(FALLBACK);
        let remotes = [info(1, Some(BOB), 1.0), info(2, None, 2.0), info(3, Some(BOB), 3.0)];
        peds.update(&mut g, 1000, &remotes);
        assert_eq!(g.created.len(), 1, "one per frame");
        assert_eq!(peds.len(), 1);
        peds.update(&mut g, 1016, &remotes);
        peds.update(&mut g, 1032, &remotes);
        assert_eq!(g.created.len(), 3);
        assert_eq!(peds.get(1).unwrap().model, BOB);
        assert_eq!(peds.get(2).unwrap().model, FALLBACK, "no appearance: the fallback");
        // Each frame every ped is placed from its pose.
        g.set_coords = 0;
        peds.update(&mut g, 1048, &remotes);
        assert_eq!(g.set_coords, 3);
        assert!(g.log.iter().any(|l| l.starts_with("passive")));
    }

    #[test]
    fn a_model_that_never_loads_or_is_refused_falls_back() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        let mut peds = RemotePeds::new(FALLBACK);
        let remotes = [info(1, Some(BOB), 1.0)];
        peds.update(&mut g, 0, &remotes);
        assert!(g.created.is_empty(), "the model is not loaded yet");
        peds.update(&mut g, 5_000, &remotes);
        assert!(g.created.is_empty());
        peds.update(&mut g, 10_001, &remotes);
        assert_eq!(peds.bad_models(), &[BOB], "given up after 10 s");
        peds.update(&mut g, 10_017, &remotes);
        assert_eq!(g.created.len(), 1);
        assert_eq!(peds.get(1).unwrap().model, FALLBACK);

        // Refused outright: the fallback on the next frame; a refused fallback retries in 3 s.
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB]);
        g.refused_models.extend([BOB, FALLBACK]);
        let mut peds = RemotePeds::new(FALLBACK);
        peds.update(&mut g, 0, &remotes);
        assert_eq!(peds.bad_models(), &[BOB]);
        peds.update(&mut g, 16, &remotes);
        assert_eq!(peds.get(1).unwrap().fails, 2);
        assert_eq!(peds.get(1).unwrap().next_try, 16 + 3000);
        peds.update(&mut g, 1000, &remotes);
        assert_eq!(peds.get(1).unwrap().fails, 2, "not before 3 s");
        g.refused_models.clear();
        peds.update(&mut g, 3016, &remotes);
        assert_eq!(g.created.len(), 1);
    }

    #[test]
    fn deleted_by_the_game_is_recreated_and_gone_or_stale_is_removed() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        let mut peds = RemotePeds::new(FALLBACK);
        let mut remotes = vec![info(1, None, 1.0), info(2, None, 2.0)];
        for t in [0, 16] {
            peds.update(&mut g, t, &remotes);
        }
        assert_eq!(peds.len(), 2);
        let e1 = peds.get(1).unwrap().ped.unwrap();
        // The game removed it.
        g.existing.remove(&e1);
        peds.update(&mut g, 32, &remotes);
        assert_eq!(peds.get(1).unwrap().ped, None);
        assert_eq!(peds.recreated, 1);
        peds.update(&mut g, 500, &remotes);
        assert_eq!(peds.get(1).unwrap().ped, None, "a second's pause first");
        peds.update(&mut g, 1100, &remotes);
        assert!(peds.get(1).unwrap().ped.is_some());
        assert_eq!(g.created.len(), 3);
        // Stale: no pose for 5 s.
        remotes[1].fresh = false;
        peds.update(&mut g, 1200, &remotes);
        assert_eq!(peds.get(2).unwrap().ped, None);
        assert_eq!(g.deleted.len(), 1);
        remotes[1].fresh = true;
        peds.update(&mut g, 1216, &remotes);
        assert!(peds.get(2).unwrap().ped.is_some(), "back with the next pose");
        // Gone from the list.
        remotes.remove(0);
        peds.update(&mut g, 1300, &remotes);
        assert!(peds.get(1).is_none());
        assert_eq!(g.deleted.len(), 2);
        peds.clear(&mut g);
        assert!(peds.is_empty());
        assert_eq!(g.deleted.len(), 3);
    }
}
