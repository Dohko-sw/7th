//! The other players' peds: one creation started per frame (the model requested first, without
//! blocking; the game takes some frames to make the ped), made passive, placed each frame from the timeline, deleted when the player is gone or has sent
//! no pose for 5 s, created again when the game deleted the ped. Pure bookkeeping over [`Game`].

use std::collections::BTreeMap;

use seventh_proto::{Look, Pose};

use crate::dress::{Dresser, needs_new};
use crate::engine::PedTask;
use crate::faces::Cast;
use crate::manner::Keeper;
use crate::natives::{As, Entity, Game};
use seventh_proto::roster::Manner;

/// A remote without a pose sample for this long has its ped removed.
pub const STALE_MS: u64 = 5_000;
/// After a refused creation, the next try.
const RETRY_MS: u64 = 3_000;
/// A model requested for this long and still not loaded is given up as bad; a face takes longer,
/// two people are read for it ([`crate::faces`]).
const MODEL_WAIT_MS: u64 = 25_000;

/// What the tick knows of one remote this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoteInfo {
    pub net: u16,
    /// Its APPEARANCE, if any.
    pub look: Option<Look>,
    pub manner: Manner,
    /// Where it is at the render time (the timeline 120 ms behind), if it has samples.
    pub pose: Option<Pose>,
    /// A pose arrived within `STALE_MS`.
    pub fresh: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RemotePed {
    pub ped: Option<Entity>,
    /// The creation under way.
    pub task: Option<u32>,
    /// The model of the ped (or the one being requested).
    pub model: u64,
    /// The look it is made in and dressed in, unless it shows as the fallback.
    dresser: Option<Dresser>,
    manner: Keeper,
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
    /// Creations whose player left meanwhile: the ped is deleted once it is there.
    orphans: Vec<u32>,
    pub created: u32,
    pub recreated: u32,
    pub deleted: u32,
}

impl RemotePeds {
    pub fn new(fallback: u64) -> Self {
        RemotePeds { fallback, ..Default::default() }
    }

    /// The model for players without a usable one of their own.
    pub fn set_fallback(&mut self, model: u64) {
        self.fallback = model;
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

    /// The look to make, or none: the fallback model.
    fn look_for(&self, wanted: Option<Look>) -> Option<Look> {
        wanted.filter(|l| l.model != 0 && !self.bad_models.contains(&l.model))
    }

    /// Deletes every ped (leaving the server, a loading screen).
    pub fn clear(&mut self, g: &mut impl Game) {
        for (_, p) in std::mem::take(&mut self.peds) {
            self.orphans.extend(p.task);
            if let Some(e) = p.ped {
                g.delete_ped(e);
                self.deleted += 1;
            }
        }
    }

    /// A creation nobody waits for any more.
    pub fn abandon(&mut self, ticket: u32) {
        self.orphans.push(ticket);
    }

    /// The creations nobody waits for any more: deleted as they come. Every frame, whatever the
    /// phase (a task must be asked until it is done).
    pub fn sweep(&mut self, g: &mut impl Game) {
        self.orphans.retain(|&t| match g.poll_ped(t) {
            PedTask::Waiting => true,
            PedTask::Refused => false,
            PedTask::Done(e) => {
                g.delete_ped(e);
                false
            }
        });
    }

    /// One frame: removals, creations that are done, at most one new, then placement.
    pub fn update(&mut self, g: &mut impl Game, now: u64, remotes: &[RemoteInfo]) {
        // Gone from the server's list: the ped goes.
        let present: Vec<u16> = remotes.iter().map(|r| r.net).collect();
        let gone: Vec<u16> = self.peds.keys().copied().filter(|n| !present.contains(n)).collect();
        for net in gone {
            if let Some(p) = self.peds.remove(&net) {
                self.orphans.extend(p.task);
                if let Some(e) = p.ped {
                    g.delete_ped(e);
                    self.deleted += 1;
                }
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
        // Another look: on the same ped when it can be, else on a new one.
        for r in remotes {
            let Some(want) = self.look_for(r.look) else { continue };
            let Some(p) = self.peds.get_mut(&r.net) else { continue };
            match (&mut p.dresser, p.ped) {
                (Some(d), Some(_)) if *d.look() == want => {}
                (Some(d), Some(_)) if !needs_new(d.look(), &want) => d.change(want),
                (_, Some(e)) => {
                    g.delete_ped(e);
                    (p.ped, p.dresser) = (None, None);
                    self.deleted += 1;
                }
                _ => {}
            }
        }
        // The creations under way.
        let waiting: Vec<(u16, u32)> = self.peds.iter().filter_map(|(n, p)| p.task.map(|t| (*n, t))).collect();
        for (net, ticket) in waiting {
            match g.poll_ped(ticket) {
                PedTask::Waiting => {}
                PedTask::Refused => self.refused(net, now),
                PedTask::Done(e) => {
                    g.make_passive(e);
                    self.created += 1;
                    if let Some(p) = self.peds.get_mut(&net) {
                        (p.ped, p.task, p.fails, p.requested_at) = (Some(e), None, 0, None);
                        tracing::info!("online: player {net}'s ped created with model {:#018x}", p.model);
                    }
                }
            }
        }
        // One is dressed at a time.
        if let Some((e, d)) =
            self.peds.values_mut().filter_map(|p| Some((p.ped?, p.dresser.as_mut()?))).find(|(_, d)| !d.done())
        {
            d.step(g, e);
        }
        // One new creation per frame; the next one's face is prepared meanwhile.
        let started = |s: &Self| s.peds.values().filter(|p| p.task.is_some()).count();
        let before = started(self);
        let mut asked = 0;
        for r in remotes {
            let due = r.fresh
                && r.pose.is_some()
                && self.peds.get(&r.net).is_none_or(|p| p.ped.is_none() && p.task.is_none() && p.next_try <= now);
            if due {
                self.create(g, now, r);
                asked += 1;
                if asked == 2 || started(self) > before {
                    break;
                }
            }
        }
        // Placement.
        for r in remotes {
            let Some(p) = self.peds.get_mut(&r.net) else { continue };
            let (Some(e), Some(pose)) = (p.ped, r.pose) else { continue };
            g.set_coords_no_offset(e, pose.pos);
            g.set_heading(e, pose.heading);
            g.set_velocity(e, pose.vel);
            if let Some(d) = &p.dresser {
                g.shape(now, e, &d.look().figure);
            }
            p.manner.hold(g, now, e, r.manner);
        }
    }

    fn create(&mut self, g: &mut impl Game, now: u64, r: &RemoteInfo) {
        let look = self.look_for(r.look);
        let model = look.map_or(self.fallback, |l| l.model);
        let entry = self.peds.entry(r.net).or_default();
        if entry.requested_at.is_none() || entry.model != model {
            entry.model = model;
            entry.requested_at = Some(now);
        }
        if look.is_none() && !g.request_model(model) {
            return self.waited(r.net, model, now);
        }
        let Some(pose) = r.pose else { return };
        let ticket = match look {
            None => g.start_ped(model, As::Any, pose.pos, pose.heading),
            Some(l) => match g.cast(now, &l, pose.pos, pose.heading) {
                Cast::Wait => return self.waited(r.net, model, now),
                Cast::Made { ticket, .. } => Some(ticket),
                Cast::Refused => None,
            },
        };
        match ticket {
            Some(ticket) => {
                if let Some(p) = self.peds.get_mut(&r.net) {
                    p.task = Some(ticket);
                    p.dresser = look.map(Dresser::new);
                }
            }
            None => self.refused(r.net, now),
        }
    }

    /// Not there yet: given up after a while.
    fn waited(&mut self, net: u16, model: u64, now: u64) {
        let Some(p) = self.peds.get_mut(&net) else { return };
        if now.saturating_sub(p.requested_at.unwrap_or(now)) >= MODEL_WAIT_MS {
            p.requested_at = None;
            self.give_up_model(net, model, now);
        }
    }

    /// The game would not make the ped: another model first, then again every 3 s.
    fn refused(&mut self, net: u16, now: u64) {
        let Some(p) = self.peds.get_mut(&net) else { return };
        p.fails = p.fails.saturating_add(1);
        p.requested_at = None;
        p.task = None;
        let model = p.model;
        if model != self.fallback {
            self.give_up_model(net, model, now);
        } else {
            p.next_try = now + RETRY_MS;
            if p.fails <= 3 || p.fails % 20 == 0 {
                tracing::info!("online: player {net}'s ped refused (try {}), again in 3 s", p.fails);
            }
        }
    }

    fn give_up_model(&mut self, net: u16, model: u64, now: u64) {
        if model != self.fallback && !self.bad_models.contains(&model) {
            self.bad_models.push(model);
            tracing::info!(
                "online: model {model:#018x} can't be made here: players with it show as {:#018x} (player {net} first)",
                self.fallback
            );
        } else if let Some(p) = self.peds.get_mut(&net) {
            p.next_try = now + RETRY_MS;
        }
    }
}

#[cfg(test)]
pub(crate) mod fake {
    //! A game that remembers what was asked of it.

    use std::collections::{BTreeMap, BTreeSet};

    use crate::clothes::{Drawn, joaat};
    use crate::engine::PedTask;
    use crate::faces::Cast;
    use crate::menu::{Feed, Wish};
    use crate::natives::{As, Entity, Gait, Game, Shot};
    use seventh_proto::Look;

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
        pub(crate) walks_loaded: bool,
        pub(crate) manners: (Option<Vec<u32>>, Option<Vec<u32>>),
        pub(crate) manner: crate::manner::Now,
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
        /// Threads told to end; they go when the test takes them out of `scripts`.
        pub(crate) exits: Vec<u32>,
        pub(crate) gate: bool,
        pub(crate) pause_held: bool,
        /// Frames the one player's things were kept off.
        pub(crate) solo_off: u64,
        pub(crate) models: BTreeMap<Entity, u64>,
        pub(crate) unknown_models: BTreeSet<u64>,
        pub(crate) dead: bool,
        pub(crate) hidden: Vec<(Entity, bool)>,
        pub(crate) map_up: bool,
        pub(crate) map_wish: bool,
        pub(crate) maps_opened: u32,
        pub(crate) upkeeps: u32,
        /// Frames a creation takes, and those under way: (ticket, polls left, ped).
        pub(crate) making_takes: u32,
        making: Vec<(u32, u32, Entity)>,
        pub(crate) no_wanted: u32,
        pub(crate) facts: crate::deeds::Facts,
        pub(crate) shooting: bool,
        pub(crate) ways: BTreeMap<Entity, crate::natives::Ways>,
        pub(crate) personalities: BTreeMap<Entity, u32>,
        pub(crate) cams_off: u32,
        pub(crate) faded_in: bool,
        /// The game timer stops while this is set; `unpause` clears it.
        pub(crate) paused: bool,
        timer: u32,
        pub(crate) unpaused: u32,
        pub(crate) cleared_tasks: u32,
        pub(crate) unfrozen: u32,
        pub(crate) kept_running: Vec<u32>,
        /// What each ped wears; the pieces the game knows and their categories; those among them
        /// that never show.
        pub(crate) drawn: BTreeMap<Entity, Vec<Drawn>>,
        pub(crate) wearable: BTreeMap<u32, u32>,
        pub(crate) never_lands: BTreeSet<u32>,
        /// The look every ped is made in.
        pub(crate) preset: u32,
        /// What people of a model are drawn with; what each ped was made in.
        pub(crate) people: BTreeMap<u64, Vec<Drawn>>,
        pub(crate) made_as: Vec<(u64, As)>,
        /// People whose face does not go on the body.
        pub(crate) faceless: BTreeSet<u64>,
        pub(crate) shapes: BTreeMap<Entity, [i8; seventh_proto::look::FIGURES]>,
        /// Pieces no catalogue has, looks put together, and those given back.
        pub(crate) unknown_pieces: BTreeSet<u32>,
        pub(crate) looks_made: Vec<Vec<(u32, u32)>>,
        pub(crate) looks_back: Vec<u32>,
        pub(crate) shot: Option<Shot>,
        pub(crate) money: Option<i64>,
        pub(crate) money_stuck: bool,
        /// The game's places with a service, the weapons had and their rounds, the one in hand; and
        /// whether what a shop asks for never comes.
        pub(crate) spots: Vec<crate::atlas::Spot>,
        pub(crate) weapons: BTreeMap<u32, i32>,
        /// The ground everywhere, and the marks on it.
        pub(crate) ground: Option<f32>,
        pub(crate) machines: Vec<[f32; 3]>,
        pub(crate) marks: BTreeMap<i32, ([f32; 3], f32)>,
        pub(crate) next_mark: i32,
        pub(crate) no_marks: bool,
        pub(crate) in_hand: Option<u32>,
        pub(crate) nothing_comes: bool,
        /// The last feed of the menu, how often it was fed, and what it answers.
        pub(crate) fed: Option<Feed>,
        pub(crate) wish: Wish,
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
        fn money(&mut self) -> Option<i64> {
            self.money
        }
        fn change_money(&mut self, by: i64) {
            if let Some(m) = self.money.as_mut().filter(|_| !self.money_stuck) {
                *m += by;
            }
        }
        fn show_money(&mut self) {}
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
        fn freeze(&mut self, _ped: Entity, on: bool) {
            self.unfrozen += !on as u32;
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
        fn allow_wanted(&mut self) {
            self.log.push("police".into());
        }
        fn facts(&mut self, _player_ped: Entity) -> crate::deeds::Facts {
            self.facts
        }
        fn spots(&mut self) -> Vec<crate::atlas::Spot> {
            self.spots.clone()
        }
        fn machines(&mut self, _around: [f32; 3]) -> Vec<[f32; 3]> {
            self.machines.clone()
        }
        fn place_facts(&mut self, _name: u32) -> crate::shops::PlaceFacts {
            Default::default()
        }
        fn held_weapon(&mut self, _ped: Entity) -> Option<u32> {
            self.in_hand
        }
        fn has_weapon(&mut self, _ped: Entity, weapon: u32) -> bool {
            self.weapons.contains_key(&weapon)
        }
        fn give_weapon(&mut self, _ped: Entity, weapon: u32, rounds: u32) {
            if !self.nothing_comes {
                self.weapons.insert(weapon, rounds as i32);
            }
        }
        fn rounds(&mut self, _ped: Entity, weapon: u32) -> Option<(i32, i32)> {
            self.weapons.get(&weapon).filter(|&&n| n > 0).map(|&n| (n, 100))
        }
        fn raise_rounds(&mut self, _ped: Entity, weapon: u32, to: i32) {
            if let Some(n) = self.weapons.get_mut(&weapon) {
                *n = to.max(*n);
            }
        }
        fn heal(&mut self, _ped: Entity, part: f32) {
            self.facts.health = self.facts.health.map(|h| (h + part).min(1.0));
        }
        fn ground(&mut self, _from: [f32; 3]) -> Option<f32> {
            self.ground
        }
        fn mark(&mut self, at: [f32; 3], radius: f32) -> Option<i32> {
            self.next_mark += 1;
            let made = !self.no_marks;
            made.then(|| _ = self.marks.insert(self.next_mark, (at, radius))).map(|()| self.next_mark)
        }
        fn unmark(&mut self, mark: i32) {
            assert!(self.marks.remove(&mark).is_some(), "a mark that is not there");
        }
        fn repair(&mut self, _vehicle: Entity) {
            self.facts.vehicle = self.facts.vehicle.map(|(v, _)| (v, 1.0));
        }
        fn shooting(&mut self, _ped: Entity) -> bool {
            self.shooting
        }
        fn ways_of(&mut self, ped: Entity) -> Option<crate::natives::Ways> {
            Some(self.ways.get(&ped).copied().unwrap_or_default())
        }
        fn give_ways(&mut self, ped: Entity, ways: crate::natives::Ways, personality: Option<u32>) {
            // As the game: the player's own ped does not take one.
            if let Some(p) = personality.filter(|_| self.player != Some(ped)) {
                self.personalities.insert(ped, p);
            }
            self.ways.insert(ped, ways);
        }
        fn no_phone(&mut self) {}
        fn no_solo(&mut self, _player_ped: Option<Entity>) {
            self.solo_off += 1;
        }

        fn manners_of(&mut self, _ped: Entity) -> (Option<Vec<u32>>, Option<Vec<u32>>) {
            self.manners.clone()
        }

        fn manner_now(&mut self, _ped: Entity) -> crate::manner::Now {
            self.manner
        }

        fn walk_loaded(&mut self, _ped: Entity, _walk: u32) -> bool {
            self.walks_loaded
        }

        fn set_walk(&mut self, _ped: Entity, walk: u32) {
            self.log.push(format!("walk {walk}"));
        }

        fn set_mood(&mut self, _ped: Entity, mood: u32) {
            self.log.push(format!("mood {mood}"));
        }

        fn gait(&mut self, _ped: Entity) -> Gait {
            self.gait
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.log.push(format!("request {model:#x}"));
            self.loaded_models.contains(&model)
        }
        fn is_dead(&mut self, _e: Entity) -> bool {
            self.dead
        }
        fn model_of(&mut self, e: Entity) -> Option<u64> {
            self.models.get(&e).copied()
        }
        fn model_valid(&mut self, model: u64) -> bool {
            model != 0 && !self.unknown_models.contains(&model)
        }
        fn poll_ped(&mut self, ticket: u32) -> PedTask {
            let Some(i) = self.making.iter().position(|m| m.0 == ticket) else { return PedTask::Refused };
            if self.making[i].1 > 0 {
                self.making[i].1 -= 1;
                return PedTask::Waiting;
            }
            PedTask::Done(self.making.remove(i).2)
        }
        fn change_player_ped(&mut self, ped: Entity) {
            self.player = Some(ped);
        }
        fn show_body(&mut self, ped: Entity) {
            self.log.push(format!("show {ped:?}"));
        }
        fn hide_body(&mut self, ped: Entity, hide: bool) {
            self.hidden.push((ped, hide));
        }
        fn cast(&mut self, _now: u64, look: &Look, pos: [f32; 3], heading: f32) -> Cast {
            if !self.request_model(look.model) {
                return Cast::Wait;
            }
            match self.start_ped(look.model, As::Look(look.preset), pos, heading) {
                Some(ticket) => Cast::Made { ticket, whole: !self.faceless.contains(&look.model) },
                None => Cast::Refused,
            }
        }
        fn upkeep(&mut self, _now: u64) {}
        fn shape(&mut self, _now: u64, ped: Entity, figure: &[i8; seventh_proto::look::FIGURES]) {
            self.shapes.insert(ped, *figure);
        }
        fn make_look(&mut self, pieces: &[(u32, u32)]) -> Result<(u32, [u32; 3]), Vec<u32>> {
            let unknown: Vec<u32> = pieces.iter().map(|p| p.0).filter(|i| self.unknown_pieces.contains(i)).collect();
            if !unknown.is_empty() {
                return Err(unknown);
            }
            self.looks_made.push(pieces.to_vec());
            let n = self.looks_made.len() as u32;
            Ok((n, [n, 1, 3]))
        }
        fn release_look(&mut self, handle: u32) {
            self.looks_back.push(handle);
        }
        fn start_ped(&mut self, model: u64, look: As, pos: [f32; 3], heading: f32) -> Option<u32> {
            if self.refused_models.contains(&model) {
                return None;
            }
            self.next_handle += 1;
            let e = [self.next_handle, 2];
            self.existing.insert(e);
            self.coords.insert(e, pos);
            self.headings.insert(e, heading);
            self.created.push(e);
            self.models.insert(e, model);
            let body = ["bodyuppers", "bodylowers"].map(|c| Drawn { item: joaat("", c), category: joaat("", c), state: 0 });
            self.drawn.insert(e, self.people.get(&model).cloned().unwrap_or(body.to_vec()));
            self.made_as.push((model, look));
            self.log.push(format!("create {model:#x}"));
            let ticket = self.next_handle as u32;
            self.making.push((ticket, self.making_takes, e));
            Some(ticket)
        }
        fn make_passive(&mut self, ped: Entity) {
            self.log.push(format!("passive {ped:?}"));
        }
        fn delete_ped(&mut self, ped: Entity) {
            self.existing.remove(&ped);
            self.deleted.push(ped);
        }
        fn drawn(&mut self, ped: Entity) -> Option<Vec<Drawn>> {
            self.drawn.get(&ped).cloned()
        }
        fn put_on(&mut self, ped: Entity, item: u32, state: u32) -> bool {
            let Some(&category) = self.wearable.get(&item) else { return false };
            if !self.never_lands.contains(&item) {
                let on = self.drawn.entry(ped).or_default();
                on.retain(|d| d.item != item);
                on.push(Drawn { item, category, state });
            }
            true
        }
        fn take_off(&mut self, ped: Entity, categories: &[u32], clothes: bool) -> bool {
            let on = self.drawn.entry(ped).or_default();
            if clothes && !crate::clothes::has_body(on) {
                return false;
            }
            on.retain(|d| !categories.contains(&d.category));
            true
        }
        fn take_piece_off(&mut self, ped: Entity, item: u32) {
            self.drawn.entry(ped).or_default().retain(|d| d.item != item);
        }
        fn looks_of(&mut self, _ped: Entity) -> Vec<u32> {
            vec![self.preset, 0x88]
        }
        fn look_of(&mut self, _ped: Entity) -> Option<u32> {
            Some(self.preset)
        }
        fn colours_of(&mut self, item: u32) -> Vec<u32> {
            vec![item, item + 1]
        }
        fn film(&mut self, shot: Option<Shot>) {
            self.shot = shot;
        }
        fn menu(&mut self, feed: Option<Feed>) -> Wish {
            self.fed = feed;
            self.wish.clone()
        }
        fn running_scripts(&mut self) -> Vec<(u32, u32)> {
            self.scripts.clone()
        }
        fn hash_of_thread(&mut self, thread: u32) -> u32 {
            self.scripts.iter().find(|s| s.0 == thread).map_or(0, |s| s.1)
        }
        fn request_exit(&mut self, thread: u32) {
            self.exits.push(thread);
        }
        fn refuse_scripts(&mut self, on: bool) {
            self.gate = on;
        }
        fn hold_pause(&mut self, on: bool) {
            self.pause_held = on;
        }
        fn map_available(&mut self) -> bool {
            true
        }
        fn map_open(&mut self) -> bool {
            self.map_up
        }
        fn map_key(&mut self, _ready: bool, _open: bool) -> bool {
            std::mem::take(&mut self.map_wish)
        }
        fn launch_map(&mut self) -> bool {
            self.maps_opened += 1;
            self.map_up = true;
            true
        }
        fn map_upkeep(&mut self, _now: u64) {
            self.upkeeps += 1;
        }
        fn world_gone(&mut self) {}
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
        let look = model.map(|model| Look { model, ..Look::default() });
        RemoteInfo { net, look, manner: Manner::default(), pose: Some(Pose { pos: [x, 0.0, 0.0], ..Pose::default() }), fresh: true }
    }

    #[test]
    fn one_creation_per_frame_after_the_model_loads() {
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB]);
        let mut peds = RemotePeds::new(FALLBACK);
        let remotes = [info(1, Some(BOB), 1.0), info(2, None, 2.0), info(3, Some(BOB), 3.0)];
        peds.update(&mut g, 1000, &remotes);
        assert_eq!(g.created.len(), 1, "one per frame");
        assert_eq!(peds.len(), 0, "the game takes at least a frame to make it");
        peds.update(&mut g, 1016, &remotes);
        assert_eq!(peds.len(), 1);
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
        peds.update(&mut g, 25_001, &remotes);
        assert_eq!(peds.bad_models(), &[BOB], "given up after 25 s");
        peds.update(&mut g, 25_017, &remotes);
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
        for t in [0, 8, 16] {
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
        peds.update(&mut g, 1116, &remotes);
        assert!(peds.get(1).unwrap().ped.is_some());
        assert_eq!(g.created.len(), 3);
        // Stale: no pose for 5 s.
        remotes[1].fresh = false;
        peds.update(&mut g, 1200, &remotes);
        assert_eq!(peds.get(2).unwrap().ped, None);
        assert_eq!(g.deleted.len(), 1);
        remotes[1].fresh = true;
        peds.update(&mut g, 1216, &remotes);
        peds.update(&mut g, 1232, &remotes);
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

    #[test]
    fn another_look_is_put_on_and_another_person_is_another_ped() {
        use seventh_proto::look::{HAT, Worn};
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([FALLBACK, BOB, 6]);
        g.wearable.insert(20, crate::clothes::joaat("", "hats"));
        let mut peds = RemotePeds::new(FALLBACK);
        let mut remotes = [info(1, Some(BOB), 1.0)];
        let mut now = 0;
        let mut run = |g: &mut FakeGame, peds: &mut RemotePeds, remotes: &[RemoteInfo]| {
            for _ in 0..60 {
                now += 16;
                peds.update(g, now, remotes);
            }
        };
        run(&mut g, &mut peds, &remotes);
        remotes[0].look.as_mut().unwrap().wear(HAT, Some(Worn { item: 20, variant: 0 }));
        run(&mut g, &mut peds, &remotes);
        assert_eq!(g.created.len(), 1);
        assert!(g.drawn[&g.created[0]].iter().any(|d| d.item == 20));
        remotes[0].look = Some(Look { model: 6, ..Look::default() });
        run(&mut g, &mut peds, &remotes);
        assert_eq!((g.created.len(), g.deleted.len()), (2, 1));
        assert_eq!(peds.get(1).unwrap().model, 6);
    }

    #[test]
    fn a_player_who_leaves_while_their_ped_is_made_leaves_none_behind() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(FALLBACK);
        g.making_takes = 5;
        let mut peds = RemotePeds::new(FALLBACK);
        peds.update(&mut g, 0, &[info(1, None, 1.0)]);
        assert_eq!(g.created.len(), 1);
        peds.update(&mut g, 16, &[]);
        for _ in 0..3 {
            peds.sweep(&mut g);
        }
        assert!(g.deleted.is_empty(), "not there yet");
        for _ in 0..4 {
            peds.sweep(&mut g);
        }
        assert_eq!(g.deleted, g.created);
    }
}
