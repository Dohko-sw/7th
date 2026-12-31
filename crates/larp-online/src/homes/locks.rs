//! The doors of the game's own world on the grounds of a home or of a base: who lives there, and
//! everyone of the group, turns their key. The server says which are locked, and every game keeps
//! them so around its player. Every other door the game keeps locked is open online, for all the
//! interiors of the map to be walked into, but where there is something to rob.

use std::collections::BTreeMap;

use seventh_house::talk::{self, Bolt, Home, Leaf, LEAVES};

use super::calls::For;
use seventh_house::page::Mode;

use super::page::Desk;
use super::{Homes, BODY_M};
use crate::atlas::Kind;
use crate::natives::{Entity, Game, MapDoor};

const LOOK_EVERY_MS: u64 = 700;
/// The doors this near are kept as they are to be, of the homes that have some this near.
const KEPT_M: f32 = 90.0;
/// How near the hinges one turns the key: a wide door has them at its side.
const REACH_M: f32 = 2.2;
/// The other leaf of a door has its hinges this near.
const PAIR_M: f32 = 3.0;
/// How far around such a place.
const ROBBED_M: f32 = 30.0;
/// Where the game undoes it, it is not said again and again.
const AGAIN_MS: u64 = 2_000;
const ANSWER_MS: u64 = 2_000;

#[derive(Default)]
pub(super) struct Locks {
    look_at: u64,
    /// The loaded doors around the player.
    seen: Vec<MapDoor>,
    /// Those this game changed, how, and when.
    held: BTreeMap<u64, (bool, u64)>,
    /// A key was turned: until the server answers, or this.
    wait: u64,
}

/// The doors of a bank or a jeweller's stay as the game has them: a robbery opens them.
fn is_robbed(at: [f32; 3]) -> bool {
    let robbed = crate::atlas_places::PLACES.iter().filter(|p| matches!(p.0, Kind::Bank | Kind::Jeweller));
    robbed.flat_map(|p| p.1).any(|q| flat(*q, at) < ROBBED_M)
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Locks {
    /// The homes changed: looked at anew.
    pub fn changed(&mut self) {
        (self.look_at, self.wait) = (0, 0);
    }

    pub fn step(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3], homes: &[Home]) {
        if now < self.look_at {
            return;
        }
        self.look_at = now + LOOK_EVERY_MS;
        let near = |h: &&Home| {
            let site = h.site.as_ref().filter(|_| h.bolts || !h.doors.is_empty());
            site.is_some_and(|s| s.holds(pos) || s.zone.iter().any(|c| flat(*c, pos) < KEPT_M))
        };
        let homes: Vec<&Home> = homes.iter().filter(near).collect();
        self.seen = g.map_doors(pos, KEPT_M).unwrap_or_default();
        for door in &self.seen {
            let to = homes.iter().flat_map(|h| &h.doors).find(|d| d.id == door.id).map(|d| d.on);
            let shut = self.held.get(&door.id).map_or(door.is_locked(), |h| !h.0);
            let to = to.or((shut && !is_robbed(door.at)).then_some(false));
            match (to, self.held.get(&door.id)) {
                (None, None) => {}
                (None, Some(_)) => {
                    g.set_map_door(door.id, None);
                    self.held.remove(&door.id);
                }
                (Some(on), Some(&(was, at))) if was == on && (door.is_as(on) || now < at + AGAIN_MS) => {}
                (Some(on), _) => {
                    g.set_map_door(door.id, Some(on));
                    if self.held.insert(door.id, (on, now)).is_none_or(|w| w.0 != on) {
                        tracing::info!("online: doors: {:016x} is {}", door.id, if on { "locked" } else { "open" });
                    }
                }
            }
        }
    }

    /// Nothing online any more: the doors around are the game's own again.
    pub fn clear(&mut self, g: &mut impl Game) {
        for door in self.seen.iter().filter(|d| self.held.contains_key(&d.id)) {
            g.set_map_door(door.id, None);
        }
        *self = Locks::default();
    }

    /// The door whose key the player would turn here, with its other leaf, and whether it is
    /// locked now.
    fn at(&self, h: &Home, feet: [f32; 3]) -> Option<(Vec<Leaf>, bool)> {
        let site = h.site.as_ref()?;
        // Those of a flat are its own: the others who live there do not have their key.
        let theirs = |d: &MapDoor| site.has_door(d.at) && h.turns(d.id);
        let here = |d: &&MapDoor| flat(d.at, feet) < REACH_M && (d.at[2] - feet[2]).abs() < 2.5 && theirs(d);
        let door = self.seen.iter().filter(here).min_by(|a, b| flat(a.at, feet).total_cmp(&flat(b.at, feet)))?;
        let pair = |d: &&MapDoor| d.id != door.id && flat(d.at, door.at) < PAIR_M && (d.at[2] - door.at[2]).abs() < 0.5 && theirs(d);
        let all = std::iter::once(door).chain(self.seen.iter().filter(pair)).take(*LEAVES.end());
        let on = h.doors.iter().find(|d| d.id == door.id).map_or(door.is_locked(), |d| d.on);
        Some((all.map(|d| Leaf { id: d.id, at: d.at }).collect(), on))
    }
}

impl Homes {
    /// On foot, where nothing else is offered: the door in front of the player.
    pub(super) fn at_lock(&mut self, g: &mut impl Game, now: u64, ped: Entity, pos: [f32; 3], acted: bool, d: &mut Desk) -> Option<String> {
        if d.mode() != Mode::None || now < self.locks.wait || g.vehicle_of(ped).is_some() {
            return None;
        }
        let feet = [pos[0], pos[1], pos[2] - BODY_M];
        let (home, doors, on) = self.all.iter().find_map(|h| self.locks.at(h, feet).map(|(doors, on)| (h.id, doors, on)))?;
        if acted {
            self.locks.wait = now + ANSWER_MS;
            self.calls.ask(talk::BOLT, &Bolt { home, doors, on: !on }, For::Page { n: 0 }, now);
            return None;
        }
        Some(if on { "Ouvrir à clé" } else { "Fermer à clé" }.into())
    }
}
