//! The player's body: the character's model. `SET_PLAYER_MODEL` does nothing in freeroam on this
//! build; as VI:MP does it, a ped of the model is made where the player stands, control moves to
//! it, and the body the game gave is kept, hidden, under the player. Then it is dressed, and what
//! the player changes on it from there is the character's ([`crate::keep`]).

use seventh_proto::Look;
use seventh_proto::look::{HAT, TATTOO};

use crate::dress::{Dresser, needs_new};
use crate::engine::PedTask;
use crate::faces::Cast;
use crate::keep::Keeper;
use crate::natives::{Entity, Game, Ways};

/// What the game's own two are to the world (from SixMP's notes, CC BY 4.0, see CREDITS.md): the
/// shops' people and shelves only know a player with such ways. The man's towards things is not
/// known: his is read off the body the game gave.
const MAN: (u32, u32) = (0x072B_3FF4, 0x080B_4E9B);
const WOMAN: (u32, u32) = (0xD058_819F, 0x1F1B_EC15);
const WOMAN_INTERACTION: u32 = 0x48C5_8E62;
const WAYS_EVERY_MS: u64 = 1_000;
/// Taken for one of its own two, the game may dress the body as that one just after it came: so
/// many clothes changed at once, within this long, are not the player's choice.
const STORY_CLOTHES: usize = 3;
const STORY_CLOTHES_MS: u64 = 90_000;
const STORY_CLOTHES_MOST: u8 = 3;
/// Its model, its face and the pieces of both ([`crate::faces`]).
const CAST_WAIT_MS: u64 = 25_000;
const MOVE_WAIT_MS: u64 = 1_500;
const RETRY_MS: u64 = 5_000;
const TRIES: u8 = 4;
const BACK_MOST: u8 = 3;
const KEEP_EVERY_MS: u64 = 2_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Idle,
    Loading { since: u64 },
    Making { ticket: u32 },
    Moving { body: Entity, since: u64 },
}

#[derive(Debug)]
pub struct Body {
    /// The character's look; model 0: the body the game gives.
    look: Look,
    stage: Stage,
    next: u64,
    tries: u8,
    /// The body the game gave, hidden while the player is in ours.
    first: Option<Entity>,
    ours: Option<Entity>,
    dresser: Option<Dresser>,
    /// The body of the character played before, until the player is out of it.
    before: Option<Entity>,
    keep_at: u64,
    keeper: Keeper,
    /// What the player made of their look, not taken yet.
    new_look: Option<Look>,
    /// Since when the player is in this body, and how often the game dressed it itself.
    came: u64,
    redressed: u8,
    /// Something bought is being put on: the look before it; then whether it went on.
    trying: Option<Look>,
    tried: Option<bool>,
    /// What the player's body is to keep; when that is looked at again, and how often it was lost.
    ways: Option<Ways>,
    ways_at: u64,
    ways_lost: u32,
    /// How often it had lost its personality; `None`: it cannot be kept.
    minds_lost: Option<u32>,
    /// The size of the bag their loot is in, 0 without one: on their back, and no part of the look.
    sack: u8,
    /// When the player was last put back in it from a body that is neither, and how often.
    back_at: u64,
    back: u8,
}

/// The ways of a player's body, and its personality. `own`: a man's towards things.
pub(crate) fn ways_for(man: bool, own: u32) -> (Ways, u32) {
    let (personality, brawl) = if man { MAN } else { WOMAN };
    let interaction = if man && own != 0 { own } else { WOMAN_INTERACTION };
    (Ways { interaction, brawl }, personality)
}

impl Body {
    pub fn new(look: Look) -> Body {
        Body {
            look,
            stage: Stage::Idle,
            next: 0,
            tries: 0,
            first: None,
            ours: None,
            dresser: None,
            before: None,
            keep_at: 0,
            keeper: Keeper::default(),
            new_look: None,
            came: 0,
            redressed: 0,
            trying: None,
            tried: None,
            ways: None,
            ways_at: 0,
            ways_lost: 0,
            minds_lost: Some(0),
            sack: 0,
            back_at: 0,
            back: 0,
        }
    }

    /// The character is this one from now on.
    pub fn become_(&mut self, look: Look) {
        // What is being put on is not known to the server yet.
        if look == self.look || self.trying == Some(look) {
            return;
        }
        self.trying = None;
        let on = self.dressed(look);
        if let (Some(_), Some(d)) = (self.ours, &mut self.dresser)
            && !needs_new(d.look(), &on)
        {
            d.change(on);
        } else if self.ours.is_some() {
            self.before = self.ours.take();
            self.dresser = None;
        }
        (self.look, self.next, self.tries) = (look, 0, 0);
        self.keeper.restart();
        self.new_look = None;
    }

    /// Another character comes in: another body, even for the same look, for what the last one owned
    /// is on this one.
    pub fn another(&mut self) {
        if self.ours.is_some() {
            self.before = self.ours.take();
            (self.dresser, self.trying, self.new_look) = (None, None, None);
            (self.next, self.tries) = (0, 0);
            self.keeper.restart();
        }
    }

    /// The look the player gave the character while playing, once.
    pub fn take_new_look(&mut self) -> Option<Look> {
        self.new_look.take()
    }

    fn dressed(&self, look: Look) -> Look {
        look.with_sack(seventh_proto::wardrobe::sack(self.sack, look.man))
    }

    /// The bag their loot is in, as the others see it too: the server shows it to them.
    pub fn carry(&mut self, sack: u8) {
        if self.sack != sack {
            self.sack = sack;
            let on = self.dressed(self.look);
            if let Some(d) = &mut self.dresser {
                d.change(on);
            }
        }
    }

    /// What the character looks like now.
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// Whether `look` only takes putting something on, now.
    pub fn may_try(&self, look: &Look) -> bool {
        self.trying.is_none()
            && self.stage == Stage::Idle
            && self.ours.is_some()
            && look.allowed()
            && self.dresser.as_ref().is_some_and(|d| d.done() && !needs_new(d.look(), &self.dressed(*look)))
    }

    /// Whether something is still being put on or taken off.
    pub fn is_trying(&self) -> bool {
        self.trying.is_some()
    }

    /// Something bought is put on; [`Body::tried`] then says whether it went on, and the look is
    /// the character's as any other change is.
    pub fn try_on(&mut self, look: Look) -> bool {
        if !self.may_try(&look) {
            return false;
        }
        (self.trying, self.tried) = (Some(self.look), None);
        self.look = look;
        let on = self.dressed(look);
        if let Some(d) = &mut self.dresser {
            d.change(on);
        }
        true
    }

    /// Whether what was tried went on, once.
    pub fn tried(&mut self) -> Option<bool> {
        self.tried.take()
    }

    fn try_over(&mut self) {
        let Some(before) = self.trying.take() else { return };
        let changed = |s: u8| before.worn[s as usize] != self.look.worn[s as usize];
        let refused = self.dresser.as_ref().is_none_or(|d| d.refused().any(changed));
        if refused {
            self.look = before;
            let on = self.dressed(before);
            if let Some(d) = &mut self.dresser {
                d.accept(on);
            }
        } else {
            self.new_look = Some(self.look);
        }
        self.tried = Some(!refused);
    }

    fn watch(&mut self, g: &mut impl Game, now: u64, me: Entity) {
        if let Some(look) = self.keeper.step(g, now, me, &self.look) {
            let clothes = (HAT..TATTOO).filter(|&s| look.worn[s as usize] != self.look.worn[s as usize]).count();
            if clothes >= STORY_CLOTHES && now.saturating_sub(self.came) < STORY_CLOTHES_MS && self.redressed < STORY_CLOTHES_MOST {
                self.redressed += 1;
                tracing::info!("online: the game changed {clothes} clothes just after the body came: not kept, the character's put on again");
                self.dresser = Some(Dresser::new(self.dressed(self.look)));
                self.keeper.restart();
                return;
            }
            self.look = look;
            let on = self.dressed(look);
            if let Some(d) = &mut self.dresser {
                d.accept(on);
            }
            self.new_look = Some(look);
        }
    }

    /// Nothing more to wait for: the character is there and dressed, or will not come.
    pub fn settled(&self) -> bool {
        self.look.model == 0 || self.tries > 0 || (self.ours.is_some() && self.dresser.as_ref().is_none_or(Dresser::done))
    }

    /// The bodies went with their world (a loading screen).
    pub fn world_gone(&mut self) {
        *self = Body { sack: self.sack, ..Body::new(self.look) };
    }

    /// Whether the player is in the character's body.
    pub fn changed(&self) -> bool {
        self.ours.is_some()
    }

    fn fail(&mut self, now: u64, why: &str) {
        self.tries += 1;
        self.stage = Stage::Idle;
        self.next = now + RETRY_MS;
        tracing::info!(
            "online: the character's body ({:#018x}): {why}{}",
            self.look.model,
            if self.tries < TRIES { ", again in 5 s" } else { ": the game's body stays" }
        );
    }

    /// Once a frame in freeroam; `me` is the player's ped.
    pub fn step(&mut self, g: &mut impl Game, now: u64, me: Entity) {
        if self.look.model == 0 {
            return;
        }
        match self.stage {
            Stage::Idle => {
                if let (Some(first), Some(ours)) = (self.first, self.ours) {
                    if me == ours {
                        self.keep(g, now, me, first);
                        crate::solo::take_for(if self.look.man { MAN.0 } else { WOMAN.0 });
                        self.keep_ways(g, now, me);
                        g.shape(now, me, &self.look.figure);
                        if self.dresser.as_ref().is_some_and(Dresser::broken) && !g.gait(me).in_vehicle && !g.is_dead(me) {
                            (self.before, self.ours, self.dresser) = (self.ours.take(), None, None);
                            (self.next, self.tries) = (0, 0);
                            return;
                        }
                        if let Some(d) = &mut self.dresser
                            && !d.done()
                        {
                            d.step(g, me);
                            self.keeper.restart();
                        } else if self.trying.is_some() {
                            self.try_over();
                        } else {
                            self.watch(g, now, me);
                        }
                        return;
                    }
                    // In a third body (a switch of the story's characters): back in ours.
                    if me != first && self.back < BACK_MOST && g.entity_exists(ours) && !g.is_dead(ours) {
                        if now >= self.back_at {
                            self.back_at = now + MOVE_WAIT_MS;
                            self.back += 1;
                            tracing::info!("online: the game put the player in another body: back in the character's");
                            g.change_player_ped(ours);
                        }
                        return;
                    }
                    // Back in the first body (a respawn does it): shown again, then changed again.
                    if me == first {
                        g.hide_body(first, false);
                    }
                    g.delete_ped(ours);
                    (self.first, self.ours, self.dresser) = (None, None, None);
                    self.next = now + RETRY_MS;
                }
                if now < self.next || self.tries >= TRIES || g.is_dead(me) || g.gait(me).in_vehicle {
                    return;
                }
                if !g.model_valid(self.look.model) {
                    self.tries = TRIES;
                    self.fail(now, "not a model of this game");
                    return;
                }
                self.stage = Stage::Loading { since: now };
            }
            Stage::Loading { since } => {
                let (Some([x, y, z]), heading) = (g.coords(me), g.heading(me).unwrap_or(0.0)) else { return };
                // A little above: not inside the body the player is in.
                match g.cast(now, &self.look, [x, y, z + 0.5], heading) {
                    Cast::Made { ticket, .. } => self.stage = Stage::Making { ticket },
                    Cast::Refused => self.fail(now, "the game would not make it"),
                    Cast::Wait if now.saturating_sub(since) >= CAST_WAIT_MS => self.fail(now, "the model did not load"),
                    Cast::Wait => {}
                }
            }
            Stage::Making { ticket } => match g.poll_ped(ticket) {
                PedTask::Waiting => {}
                PedTask::Refused => self.fail(now, "the game refused it"),
                PedTask::Done(body) => {
                    if g.is_dead(me) || g.gait(me).in_vehicle {
                        g.delete_ped(body);
                        self.fail(now, "not while dead or in a vehicle");
                        return;
                    }
                    g.show_body(body);
                    // Now or never: the player's own ped takes no personality.
                    self.give_ways(g, me, body);
                    g.change_player_ped(body);
                    if self.before != Some(me) {
                        self.first = Some(me);
                    }
                    self.stage = Stage::Moving { body, since: now };
                }
            },
            Stage::Moving { body, since } => {
                let Some(from) = self.before.or(self.first) else {
                    self.stage = Stage::Idle;
                    return;
                };
                if me == body {
                    let at = g.coords(from);
                    let heading = g.heading(from);
                    if self.before.take().is_some() {
                        g.delete_ped(from);
                    } else {
                        g.hide_body(from, true);
                    }
                    if let Some(at) = at {
                        g.set_coords_no_offset(body, at);
                    }
                    if let Some(h) = heading {
                        g.set_heading(body, h);
                    }
                    g.show_body(body);
                    self.ours = Some(body);
                    self.came = now;
                    self.dresser = Some(Dresser::new(self.dressed(self.look)));
                    self.stage = Stage::Idle;
                    self.tries = 0;
                    self.keep_at = now;
                    tracing::info!("online: the player is in the character's body ({:#018x})", self.look.model);
                } else if now.saturating_sub(since) >= MOVE_WAIT_MS {
                    g.delete_ped(body);
                    if self.before.is_none() {
                        self.first = None;
                    }
                    self.fail(now, "control did not move to it");
                }
            }
        }
    }

    /// The body about to be the player's gets the ways of one.
    fn give_ways(&mut self, g: &mut impl Game, me: Entity, body: Entity) {
        let (had, made) = (g.ways_of(me).unwrap_or_default(), g.ways_of(body).unwrap_or_default());
        let (ways, personality) = ways_for(self.look.man, had.interaction);
        g.give_ways(body, ways, Some(personality));
        tracing::info!("online: the body's ways: the game's had {had:x?}, this one {made:x?}, given {ways:x?}, now {:x?}", g.ways_of(body));
        self.ways = Some(ways);
    }

    /// The game may take them back (a respawn does).
    fn keep_ways(&mut self, g: &mut impl Game, now: u64, me: Entity) {
        let Some(ways) = self.ways.filter(|_| now >= self.ways_at) else { return };
        self.ways_at = now + WAYS_EVERY_MS;
        // Without it the arms no longer follow the camera past half a turn: they went through the
        // body when the player aimed behind them.
        if let Some(lost) = self.minds_lost {
            let had_another = g.keep_personality(me, if self.look.man { MAN.0 } else { WOMAN.0 });
            self.minds_lost = had_another.map(|was| lost + was as u32);
            match self.minds_lost {
                None => tracing::warn!("online: the body's personality cannot be kept here: aiming behind it may look wrong"),
                Some(n) if n != lost && n <= 3 => tracing::info!("online: the body had another personality: given its own again ({n})"),
                _ => {}
            }
        }
        let Some(is) = g.ways_of(me).filter(|is| *is != ways) else { return };
        g.give_ways(me, ways, None);
        self.ways_lost += 1;
        if self.ways_lost <= 3 {
            tracing::info!("online: the body's ways were {is:x?}: given {ways:x?} again");
        }
    }

    /// The hidden body stays under the player, so the game does not use it somewhere else.
    fn keep(&mut self, g: &mut impl Game, now: u64, me: Entity, first: Entity) {
        if now.saturating_sub(self.keep_at) < KEEP_EVERY_MS {
            return;
        }
        self.keep_at = now;
        if g.entity_exists(first)
            && let Some([x, y, z]) = g.coords(me)
        {
            g.set_coords_no_offset(first, [x, y, z - 25.0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const JASON: u64 = 0x51EB;

    fn person(model: u64) -> Look {
        Look { model, ..Look::default() }
    }

    #[test]
    fn control_moves_to_a_ped_of_the_model_and_the_first_body_is_hidden() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(JASON);
        let first = g.player.unwrap();
        let mut b = Body::new(person(JASON));
        for t in 0..8 {
            let me = g.player.unwrap();
            b.step(&mut g, t * 16, me);
        }
        let me = g.player.unwrap();
        assert_ne!(me, first);
        assert!(b.changed());
        assert_eq!(g.hidden, vec![(first, true)]);
        assert_eq!(g.coords(me), Some([0.0, 0.0, 10.0]), "where the player stood");
        // Two seconds later the hidden one is under the player.
        g.coords.insert(me, [50.0, 60.0, 30.0]);
        b.step(&mut g, 3_000, me);
        assert_eq!(g.coords(first), Some([50.0, 60.0, 5.0]));
        // The game puts the player back in the first body: shown again, ours goes, tried again.
        g.player = Some(first);
        b.step(&mut g, 4_000, first);
        assert_eq!(g.hidden.last(), Some(&(first, false)));
        assert!(!b.changed() && g.deleted.contains(&me));
        for t in 0..8 {
            let me = g.player.unwrap();
            b.step(&mut g, 9_001 + t * 16, me);
        }
        assert!(b.changed() && g.player != Some(first));
    }

    #[test]
    fn the_bag_for_loot_is_on_the_back_and_not_in_the_look() {
        use seventh_proto::look::{BAG, Worn};
        use seventh_proto::wardrobe::{self, LUCIA};
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(LUCIA);
        let mut b = Body::new(person(LUCIA));
        let has = |g: &mut FakeGame, item: u32| {
            let me = g.player.unwrap();
            g.drawn(me).unwrap_or_default().iter().any(|d| d.item == item)
        };
        let mut now = 0;
        let mut run = |g: &mut FakeGame, b: &mut Body| {
            for _ in 0..200 {
                now += 50;
                let me = g.player.unwrap();
                b.step(g, now, me);
            }
        };
        let sack = |size| wardrobe::sack(size, false).unwrap();
        for size in 1..=3 {
            g.wearable.insert(sack(size), crate::dress::category_of(BAG));
        }
        let own = wardrobe::pieces(BAG, false).map(|p| p.item).find(|i| !wardrobe::is_sack(*i)).unwrap();
        g.wearable.insert(own, crate::dress::category_of(BAG));
        b.carry(1);
        run(&mut g, &mut b);
        assert!(b.changed() && has(&mut g, sack(1)));
        let body = g.player;
        b.carry(3);
        run(&mut g, &mut b);
        assert!(has(&mut g, sack(3)) && !has(&mut g, sack(1)));
        assert_eq!((b.take_new_look(), b.look().worn[BAG as usize]), (None, None));
        // The bag they chose is not replaced.
        let mut look = *b.look();
        look.wear(BAG, Some(Worn { item: own, variant: 0 }));
        assert!(b.try_on(look));
        run(&mut g, &mut b);
        assert!(has(&mut g, own) && !has(&mut g, sack(3)) && b.take_new_look() == Some(look));
        b.carry(0);
        run(&mut g, &mut b);
        assert!(has(&mut g, own) && g.player == body, "nobody was made again for it");
    }

    #[test]
    fn a_player_put_in_a_third_body_comes_back_to_the_characters() {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(JASON);
        let mut b = Body::new(person(JASON));
        for t in 0..8 {
            let me = g.player.unwrap();
            b.step(&mut g, t * 16, me);
        }
        let (ours, other) = (g.player.unwrap(), [999, 0]);
        g.existing.insert(ours);
        for t in 1..=u64::from(BACK_MOST) {
            g.player = Some(other);
            b.step(&mut g, t * 2_000, other);
            assert_eq!(g.player, Some(ours));
        }
        assert!(b.changed() && !g.deleted.contains(&ours));
        // The game insists: a new body is made as after a respawn.
        g.player = Some(other);
        b.step(&mut g, 20_000, other);
        assert!(!b.changed() && g.deleted.contains(&ours));
    }

    #[test]
    fn a_body_gets_the_ways_the_shops_know_and_keeps_them() {
        for man in [true, false] {
            let mut g = FakeGame::in_world();
            g.loaded_models.insert(JASON);
            let first = g.player.unwrap();
            g.ways.insert(first, Ways { interaction: 0xAB, brawl: 1 });
            let mut b = Body::new(Look { man, ..person(JASON) });
            let mut now = 0;
            let mut run = |g: &mut FakeGame, ms: u64| {
                for _ in 0..ms / 16 {
                    now += 16;
                    let me = g.player.unwrap();
                    b.step(g, now, me);
                }
            };
            run(&mut g, 500);
            let me = g.player.unwrap();
            assert_ne!(me, first);
            let want = if man { Ways { interaction: 0xAB, brawl: MAN.1 } } else { Ways { interaction: WOMAN_INTERACTION, brawl: WOMAN.1 } };
            assert_eq!((g.ways[&me], g.personalities[&me]), (want, if man { MAN.0 } else { WOMAN.0 }));
            // The game gives it others, as it does after the change of bodies and a death.
            g.ways.insert(me, Ways::default());
            g.personalities.insert(me, 5);
            run(&mut g, 1_100);
            assert_eq!((g.ways[&me], g.personalities[&me]), (want, if man { MAN.0 } else { WOMAN.0 }));
        }
    }

    #[test]
    fn no_change_without_a_model_in_a_vehicle_or_for_a_model_the_game_does_not_know() {
        let mut g = FakeGame::in_world();
        let me = g.player.unwrap();
        let mut b = Body::new(person(0));
        b.step(&mut g, 0, me);
        assert!(g.log.is_empty());
        g.loaded_models.insert(JASON);
        g.gait.in_vehicle = true;
        let mut b = Body::new(person(JASON));
        for t in 0..8 {
            b.step(&mut g, t * 16, me);
        }
        assert!(g.created.is_empty());
        g.gait.in_vehicle = false;
        let mut b = Body::new(person(1));
        g.unknown_models.insert(1);
        for t in 0..2_000 {
            b.step(&mut g, t * 16, me);
        }
        assert!(g.log.is_empty() && g.created.is_empty(), "not even requested: {:?}", g.log);
    }

    #[test]
    fn clothes_the_game_puts_on_a_new_body_are_not_kept() {
        use seventh_proto::look::Worn;
        use seventh_proto::wardrobe;
        // Three real pieces of the wardrobe, each for another place.
        let pieces: Vec<(u8, u32)> = (HAT..TATTOO)
            .filter_map(|s| wardrobe::pieces(s, true).next().map(|p| (s, p.item)))
            .take(3)
            .collect();
        assert_eq!(pieces.len(), 3);
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(wardrobe::JASON);
        let mut b = Body::new(Look::plain(wardrobe::JASON));
        let mut now = 0;
        let mut run = |b: &mut Body, g: &mut FakeGame, ms: u64| {
            for _ in 0..ms / 50 {
                now += 50;
                let me = g.player.unwrap();
                b.step(g, now, me);
            }
        };
        run(&mut b, &mut g, 10_000);
        let me = g.player.unwrap();
        let put_on = |g: &mut FakeGame, n: usize| {
            for &(_, item) in &pieces[..n] {
                g.drawn.entry(me).or_default().push(crate::clothes::Drawn { item, category: 0, state: 0 });
            }
        };
        put_on(&mut g, 3);
        run(&mut b, &mut g, 8_000);
        assert_eq!((b.redressed, b.take_new_look()), (1, None), "the game's, not the player's");
        // Later on, what is put on is a choice.
        g.drawn.get_mut(&me).unwrap().clear();
        run(&mut b, &mut g, STORY_CLOTHES_MS + 8_000);
        let _ = b.take_new_look();
        put_on(&mut g, 3);
        run(&mut b, &mut g, 8_000);
        let look = b.take_new_look().expect("kept");
        assert!(pieces.iter().all(|&(s, item)| look.worn[s as usize] == Some(Worn { item, variant: 0 })));
    }

    #[test]
    fn another_character_takes_over_from_the_one_before_and_wears_their_clothes() {
        use seventh_proto::look::Worn;
        let mut g = FakeGame::in_world();
        g.loaded_models.extend([JASON, 6]);
        g.wearable.insert(20, crate::clothes::joaat("", "hats"));
        let first = g.player.unwrap();
        let mut b = Body::new(person(JASON));
        let mut now = 0;
        let mut run = |b: &mut Body, g: &mut FakeGame| {
            for _ in 0..60 {
                now += 16;
                let me = g.player.unwrap();
                b.step(g, now, me);
            }
        };
        assert!(!b.settled());
        run(&mut b, &mut g);
        let jason = g.player.unwrap();
        assert!(b.settled());
        // The same person with a hat: no new body.
        let mut hat = person(JASON);
        hat.wear(HAT, Some(Worn { item: 20, variant: 0 }));
        b.become_(hat);
        assert!(!b.settled());
        run(&mut b, &mut g);
        assert!(b.settled() && g.player == Some(jason));
        assert!(g.drawn[&jason].iter().any(|d| d.item == 20));
        // Someone else: the body before is deleted, the game's own stays hidden.
        b.become_(person(6));
        run(&mut b, &mut g);
        let other = g.player.unwrap();
        assert!(b.settled() && other != jason && g.deleted == vec![jason]);
        assert_eq!(g.hidden, vec![(first, true)]);
        assert_eq!(b.first, Some(first));
    }
}
