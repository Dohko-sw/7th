//! What a player has in hand, on their copy in the others' games: the WEAPON node, sent when it
//! changes, and the same weapon given to the copy, without a round, taken away again when it is
//! put away; what is fitted on it is [`crate::fittings`]' part. How the aim looks is in the bones ([`crate::pose`]). The commands and their order are
//! FasterMP's (`mods/sixm/src/world.rs`, GPL-3.0-or-later). See CREDITS.md.
//!
//! What they do with it is [`crate::fight`]'s.

use std::collections::BTreeMap;

use seventh_proto::{NODE_WEAPON, weapon};

use crate::natives::{Entity, Game};
use crate::net::{Outgoing, Shared};
use crate::remotes::RemotePeds;

const LOOK_EVERY_MS: u64 = 200;
/// A weapon given takes some frames to come; not there after so many times: this game has none.
const AGAIN_MS: u64 = 1_000;
const TRIES: u8 = 3;

/// What a copy was given.
#[derive(Debug, Default)]
struct Hand {
    ped: Option<Entity>,
    /// The one it has, and the one asked for: how often, and when next.
    has: Option<u32>,
    asked: Option<(u32, u8, u64)>,
}

#[derive(Debug, Default)]
pub struct Arms {
    next: u64,
    session: u32,
    told: Option<(Option<u32>, bool)>,
    hands: BTreeMap<u16, Hand>,
    /// The parts of what they hold.
    parts: crate::fittings::Copies,
}

impl Arms {
    /// The weapon in hand is told in this frame: a shot or a blow of it follows.
    pub fn hurry(&mut self) {
        self.next = 0;
    }

    /// One frame. `own`: the player's ped, only ever looked at.
    pub fn step(&mut self, g: &mut impl Game, now: u64, net: &Shared, own: Entity, peds: &RemotePeds, passers: &RemotePeds) -> Option<Outgoing> {
        if net.session != self.session {
            *self = Arms { session: net.session, ..Arms::default() };
        }
        if now < self.next {
            return None;
        }
        self.next = now + LOOK_EVERY_MS;
        self.hands.retain(|id, _| net.remotes.contains_key(id));
        self.parts.keep(|id| net.remotes.contains_key(&id));
        for (id, r) in &net.remotes {
            let Some(ped) = peds.get(*id).or_else(|| passers.get(*id)).and_then(|p| p.ped).filter(|&p| p != own && !r.dead) else { continue };
            let wants = net.weapons.get(id).map(|w| w.0);
            let hand = self.hands.entry(*id).or_default();
            hand.bring(g, now, *id, ped, wants);
            if let Some(w) = hand.has {
                self.parts.step(g, now, *id, ped, w, net);
            }
        }
        let held = g.held_weapon(own);
        let is = (held, held.is_some() && g.aims());
        if self.told == Some(is) || self.told.is_none() && held.is_none() {
            return None;
        }
        self.told = Some(is);
        Some(Outgoing::Node { node: NODE_WEAPON, data: weapon(is.0.unwrap_or(0) as u64, is.1) })
    }
}

impl Hand {
    fn bring(&mut self, g: &mut impl Game, now: u64, id: u16, ped: Entity, wants: Option<u32>) {
        if self.ped != Some(ped) {
            *self = Hand { ped: Some(ped), ..Hand::default() };
        }
        if self.has == wants {
            // Getting in somewhere or falling can put it away.
            if let Some(w) = wants.filter(|_| g.held_weapon(ped) != wants) {
                g.hold_weapon(ped, w);
            }
            return;
        }
        let Some(w) = wants else {
            if let Some(old) = self.has.take() {
                g.take_weapon(ped, old);
            }
            self.asked = None;
            return;
        };
        if g.has_weapon(ped, w) {
            g.hold_weapon(ped, w);
            if let Some(old) = self.has.replace(w) {
                g.take_weapon(ped, old);
                g.hold_weapon(ped, w);
            }
            self.asked = None;
            return;
        }
        let (tries, next) = self.asked.filter(|a| a.0 == w).map_or((0, 0), |a| (a.1, a.2));
        if now < next || tries > TRIES {
            return;
        }
        self.asked = Some((w, tries + 1, now + AGAIN_MS));
        // A number that is no weapon of this game's is not given to it.
        if tries == TRIES || !g.is_weapon(w) {
            tracing::info!("online: player {id}'s weapon {w:#010x} is none here: not shown");
            self.asked = Some((w, TRIES + 1, u64::MAX));
        } else {
            g.give_weapon(ped, w, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::{ConnState, RemoteView};
    use crate::remotes::RemoteInfo;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::{Pose, read_weapon};

    const RIFLE: u32 = 0x1234;
    const PISTOL: u32 = 0x362C_337E;

    /// A copy of player 3, and the player's own ped.
    fn two() -> (FakeGame, RemotePeds, Shared, Entity) {
        let mut g = FakeGame::in_world();
        g.loaded_models.insert(7);
        let mut peds = RemotePeds::new(7);
        let info = RemoteInfo {
            net: 3,
            look: None,
            manner: Default::default(),
            pose: Some(Pose::default()),
            seat: None,
            way: None,
            dead: false,
            npc: None,
            fresh: true,
        };
        (0..5).for_each(|i| peds.update(&mut g, i * 16, &[info]));
        let copy = peds.get(3).unwrap().ped.unwrap();
        g.log.clear();
        let mut net = Shared::new("me");
        net.state = ConnState::Welcomed { id: 1 };
        let view = RemoteView {
            net: 3,
            owner: 3,
            kind: 1,
            name: "Bob".into(),
            look: None,
            level: None,
            manner: Default::default(),
            model: None,
            seat: None,
            way: None,
            condition: None, paint: None, tow: None,
            dead: false,
            timeline: Default::default(),
            last_rx: 0,
        };
        net.remotes.insert(3, view);
        (g, peds, net, copy)
    }

    #[test]
    fn a_copy_holds_what_its_player_holds_and_nothing_else() {
        let (mut g, peds, mut net, copy) = two();
        let me = g.player.unwrap();
        let mut a = Arms::default();
        net.weapons.insert(3, (RIFLE, true));
        (0..100).for_each(|i| _ = a.step(&mut g, 1_000 + i * 16, &net, me, &peds, &RemotePeds::default()));
        assert_eq!(g.log, [format!("give {copy:?} {RIFLE:x}"), format!("hold {copy:?} {RIFLE:x}")]);
        g.log.clear();
        net.weapons.insert(3, (PISTOL, false));
        (0..100).for_each(|i| _ = a.step(&mut g, 5_000 + i * 16, &net, me, &peds, &RemotePeds::default()));
        let held = format!("hold {copy:?} {PISTOL:x}");
        assert_eq!(g.log, [format!("give {copy:?} {PISTOL:x}"), held.clone(), format!("take {copy:?} {RIFLE:x}"), held]);
        g.log.clear();
        net.weapons.clear();
        (0..100).for_each(|i| _ = a.step(&mut g, 9_000 + i * 16, &net, me, &peds, &RemotePeds::default()));
        assert_eq!(g.log, [format!("take {copy:?} {PISTOL:x}")]);
        assert!(!g.log.iter().any(|l| l.contains(&format!("{me:?}"))), "never the player");
    }

    #[test]
    fn a_weapon_that_does_not_come_is_asked_for_three_times() {
        let (mut g, peds, mut net, _) = two();
        let me = g.player.unwrap();
        g.nothing_comes = true;
        let mut a = Arms::default();
        net.weapons.insert(3, (RIFLE, true));
        (0..1_000).for_each(|i| _ = a.step(&mut g, i * 16, &net, me, &peds, &RemotePeds::default()));
        assert_eq!(g.log.iter().filter(|l| l.starts_with("give")).count(), 3);
        g.log.clear();
        // What is no weapon at all is never asked for.
        net.weapons.insert(3, (0, false));
        (0..1_000).for_each(|i| _ = a.step(&mut g, 20_000 + i * 16, &net, me, &peds, &RemotePeds::default()));
        assert!(g.log.is_empty(), "{:?}", g.log);
    }

    #[test]
    fn the_players_own_weapon_is_told_when_it_changes() {
        let (mut g, peds, net, _) = two();
        let me = g.player.unwrap();
        let mut a = Arms::default();
        let mut told = Vec::new();
        for i in 0..100u64 {
            g.in_hand = (20..60).contains(&i).then_some(PISTOL);
            g.aiming = (40..80).contains(&i);
            if let Some(Outgoing::Node { node, data }) = a.step(&mut g, i * 100, &net, me, &peds, &RemotePeds::default()) {
                assert_eq!(node, NODE_WEAPON);
                told.push(read_weapon(&data).unwrap());
            }
        }
        assert_eq!(told, [(PISTOL as u64, false), (PISTOL as u64, true), (0, false)]);
    }
}
