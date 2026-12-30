//! The other players on the map and the minimap, however far: a dot each, with their name. The
//! style and the pace are after FasterMP's `playerblips.rs` (GPL-3.0-or-later).

use std::collections::{BTreeMap, HashMap};

use crate::atlas::{named, remove};
use crate::engine::Command;
use crate::natives::{id, vector_cells};

/// `blip_style_companion`: also in the map's list, and kept at the edge of the minimap from afar.
const STYLE: u32 = 0x1936_5607;
const MOVE_EVERY_MS: u64 = 50;
/// Most of the way to where they are is done in this long; further than that many metres, at once.
const GLIDE_MS: f32 = 200.0;
const SNAP_M: f32 = 100.0;
const LEAST_M: f32 = 0.35;
const ADDED_AT_ONCE: usize = 4;
/// Whether the game still has a dot is asked of a part of them each time: there may be hundreds.
const ASKED_IN: u16 = 8;
/// A game that makes no dot is asked again after this long.
const AGAIN_MS: u64 = 5_000;

/// Someone to show: who, their name, where they are.
pub type Seen = (u16, String, [f32; 3]);

struct Dot {
    icon: u32,
    name: String,
    /// Where the game has it, and where it is on its way.
    set: [f32; 3],
    at: [f32; 3],
}

#[derive(Default)]
pub(crate) struct Dots {
    all: BTreeMap<u16, Dot>,
    moved_at: u64,
    turn: u16,
    add_at: u64,
    said: bool,
}

fn exists(command: Command, icon: u32) -> bool {
    command(id::DOES_BLIP_EXIST.hash, &[icon as u64]).is_some_and(|r| r[0] & 0xFF != 0)
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()
}

/// The game reads `~` and `<` in a name as orders.
fn plain(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && !matches!(c, '~' | '<' | '>')).take(32).collect()
}

impl Dots {
    /// The world is gone, and its icons with it.
    pub fn world_gone(&mut self) {
        self.all.clear();
    }

    pub fn step(&mut self, now: u64, seen: &[Seen], command: Command) {
        let passed = now.saturating_sub(self.moved_at);
        if passed < MOVE_EVERY_MS {
            return;
        }
        self.moved_at = now;
        self.turn = (self.turn + 1) % ASKED_IN;
        let (turn, names) = (self.turn, seen.iter().map(|s| (s.0, &s.1)).collect::<HashMap<_, _>>());
        // Another name is another character.
        self.all.retain(|net, d| {
            let stays = names.get(net).is_some_and(|n| **n == d.name) && (net % ASKED_IN != turn || exists(command, d.icon));
            if !stays {
                remove(command, d.icon);
            }
            stays
        });
        let part = 1.0 - (-(passed as f32) / GLIDE_MS).exp();
        let mut added = 0;
        for (net, name, to) in seen {
            if !to.iter().all(|v| v.is_finite()) {
                continue;
            }
            let Some(d) = self.all.get_mut(net) else {
                if added < ADDED_AT_ONCE && now >= self.add_at {
                    added += 1;
                    self.add(now, *net, name, *to, command);
                }
                continue;
            };
            d.at = if far(d.at, *to) > SNAP_M { *to } else { std::array::from_fn(|i| d.at[i] + (to[i] - d.at[i]) * part) };
            if far(d.at, d.set) >= LEAST_M {
                let v = vector_cells(d.at);
                let _ = command(id::SET_BLIP_COORDS.hash, &[d.icon as u64, v[0], v[1]]);
                d.set = d.at;
            }
        }
    }

    fn add(&mut self, now: u64, net: u16, name: &str, at: [f32; 3], command: Command) {
        let v = vector_cells(at);
        let icon = command(id::BLIP_ADD_FOR_COORDS.hash, &[STYLE as u64, v[0], v[1]]).map_or(0, |r| r[0] as u32);
        let made = icon != 0 && exists(command, icon);
        if !std::mem::replace(&mut self.said, true) {
            tracing::info!("online: map: the players' dots {}", if made { "are on" } else { "cannot be made" });
        }
        if !made {
            self.add_at = now + AGAIN_MS;
            return;
        }
        named(command, icon, &plain(name));
        self.all.insert(net, Dot { icon, name: name.into(), set: at, at });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The icons of a map: where each is.
    #[derive(Default)]
    struct Map {
        icons: BTreeMap<u32, [f32; 3]>,
        next: u32,
        full: bool,
    }

    impl Map {
        fn at(a: u64, b: u64) -> [f32; 3] {
            [f32::from_bits(a as u32), f32::from_bits((a >> 32) as u32), f32::from_bits(b as u32)]
        }

        fn call(&mut self, hash: u64, args: &[u64]) -> Option<[u64; 4]> {
            let one = |v: u64| Some([v, 0, 0, 0]);
            if hash == id::BLIP_ADD_FOR_COORDS.hash {
                assert_eq!(args[0], STYLE as u64);
                if self.full {
                    return one(0);
                }
                self.next += 1;
                self.icons.insert(self.next, Map::at(args[1], args[2]));
                one(self.next.into())
            } else if hash == id::DOES_BLIP_EXIST.hash {
                one(self.icons.contains_key(&(args[0] as u32)).into())
            } else if hash == id::SET_BLIP_COORDS.hash {
                *self.icons.get_mut(&(args[0] as u32)).unwrap() = Map::at(args[1], args[2]);
                one(1)
            } else if hash == id::REMOVE_BLIP.hash {
                // SAFETY: `remove` gives the address of its cell.
                self.icons.remove(&unsafe { *(args[0] as *const u32) });
                one(0)
            } else {
                assert_eq!(hash, id::SET_BLIP_LABEL.hash);
                one(0)
            }
        }
    }

    #[test]
    fn each_player_has_one_dot_that_follows_them() {
        let (mut map, mut dots) = (Map::default(), Dots::default());
        let mut seen: Vec<Seen> = vec![(3, "Ana".into(), [0.0; 3]), (4, "Zoë".into(), [5_000.0, 0.0, 0.0])];
        let mut now = 0;
        let mut run = |dots: &mut Dots, map: &mut Map, seen: &[Seen], ms: u64| {
            for _ in 0..ms / 16 {
                now += 16;
                dots.step(now, seen, &mut |h, a| map.call(h, a));
            }
        };
        run(&mut dots, &mut map, &seen, 200);
        assert_eq!(map.icons.len(), 2, "five kilometres away too");
        seen[0].2 = [40.0, 0.0, 0.0];
        run(&mut dots, &mut map, &seen, 100);
        let ana = map.icons[&dots.all[&3].icon][0];
        assert!(ana > 5.0 && ana < 35.0, "on its way: {ana}");
        run(&mut dots, &mut map, &seen, 1_500);
        assert!((map.icons[&dots.all[&3].icon][0] - 40.0).abs() < 1.0);
        seen[0].2 = [900.0, 0.0, 0.0];
        run(&mut dots, &mut map, &seen, 100);
        assert_eq!(map.icons[&dots.all[&3].icon][0], 900.0, "somewhere else: at once");
        // Another character, the game taking one away, and someone leaving.
        seen[1].1 = "Lou".into();
        map.icons.remove(&dots.all[&3].icon);
        run(&mut dots, &mut map, &seen, 700);
        assert_eq!((map.icons.len(), dots.all.len()), (2, 2));
        seen.pop();
        run(&mut dots, &mut map, &seen, 200);
        assert_eq!((map.icons.len(), dots.all.len()), (1, 1));
        run(&mut dots, &mut map, &[], 200);
        assert!(map.icons.is_empty());
    }

    #[test]
    fn a_map_with_no_room_is_not_asked_every_frame() {
        let (mut map, mut dots) = (Map { full: true, ..Map::default() }, Dots::default());
        let mut asked = 0;
        for now in (0..4_000).step_by(16) {
            dots.step(now, &[(3, "Ana".into(), [0.0; 3])], &mut |h, a| {
                asked += u32::from(h == id::BLIP_ADD_FOR_COORDS.hash);
                map.call(h, a)
            });
        }
        assert_eq!(asked, 1);
        assert_eq!(plain("~r~<b>Ana"), "rbAna");
    }
}
