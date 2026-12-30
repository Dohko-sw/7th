//! The room where the character menu shows someone: a lit living room of ours, built where nothing
//! else is ([`seventh_house::talk::VOID`]). Outside, whoever stood there had the light of the hour
//! and the weather. Where our walls cannot be made, the menu shows them outside as before.

use seventh_house::catalogue::key;
use seventh_house::plan::{Item, Light, Room, Wall};
use seventh_house::talk::VOID;
use seventh_house::Plan;

use crate::house::scene::{Scene, State};
use crate::natives::Game;

/// The walls do not come: outside, then.
const BUILT_MS: u64 = 20_000;
/// The walls stand but some furniture does not come: the player goes in without it.
const BARE_MS: u64 = 6_000;
/// The game knows the size of an object once it has loaded it.
const SIZES_EVERY_MS: u64 = 500;
/// The middle of a standing body over its feet.
const BODY_M: f32 = 1.0;

/// The room from its middle, where one stands facing the camera, to the south.
const EAST: i32 = 400;
const NORTH: i32 = 330;
/// The camera goes 3.6 m away.
const SOUTH: i32 = -480;
const HEIGHT: i32 = 300;
const THICK: i32 = 16;

/// Model, how far to the east, how far from the north wall its back is, turn.
const FURNITURE: [(&str, i32, i32, i32); 5] = [
    ("prop_am_sofa_33a_3s", -95, 8, 0),
    ("prop_am_light_floor_club_shade_02a", 60, 12, 0),
    ("prop_am_table_console_06a", 165, 4, 0),
    ("prop_am_light_floor_club_shade_02a", -255, 12, 0),
    ("prop_am_chair_arm_19a", 270, 25, -35),
];

/// Two in front and above, one low between them for the shadows of the face, one behind for the
/// hair, and two for the room. What reaches the face is what the furniture is photographed with.
const LAMPS: [([i32; 3], u8, [u8; 3]); 6] = [
    ([-130, -200, 225], 36, [255, 250, 244]),
    ([130, -200, 225], 36, [255, 250, 244]),
    ([0, -260, 120], 18, [255, 250, 244]),
    ([60, 140, 215], 14, [255, 250, 244]),
    ([-240, 170, 190], 22, [255, 238, 214]),
    ([240, 170, 190], 22, [255, 238, 214]),
];

/// The room. `size`: the lowest and highest corner of a model from its own origin, in metres.
fn plan(mut size: impl FnMut(u64) -> Option<([f32; 3], [f32; 3])>) -> Plan {
    let c = [[-EAST, SOUTH], [EAST, SOUTH], [EAST, NORTH], [-EAST, NORTH]];
    // White, and pearl grey behind them: dark hair and white clothes both show against it.
    let wall = |i: usize| Wall { a: c[i], b: c[(i + 1) % 4], thick: THICK, left: if i == 2 { 4 } else { 1 }, right: 0, ..Default::default() };
    let item = |(model, x, off, turn): (&str, i32, i32, i32)| {
        let model = key(model);
        let (low, high) = size(model).unwrap_or(([0.0; 3], [0.0, 0.45, 0.0]));
        let cm = |m: f32| (m * 100.0).round() as i32;
        Item { model, at: [x, NORTH - THICK / 2 - off - cm(high[1]), cm(-low[2]).max(0)], turn }
    };
    Plan {
        height: HEIGHT,
        walls: (0..4).map(wall).collect(),
        openings: Vec::new(),
        rooms: vec![Room { at: [0, 0], floor: 20, ceiling: 1, ..Default::default() }],
        items: FURNITURE.into_iter().map(item).collect(),
        lights: LAMPS.iter().map(|&(at, power, colour)| Light { at, colour, power, reach: 900 }).collect(),
        entry: [0, 0],
        facing: 180,
        ..Plan::default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Off,
    Building {
        since: u64,
    },
    Stands,
    /// Not before the menu was left.
    GivenUp,
}

/// Where the menu's person stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Not known yet.
    Soon,
    /// In the room; there is a floor.
    Room([f32; 4]),
    Outside,
}

#[derive(Debug, Default)]
pub struct Parlour {
    step: Step,
    sizes_at: u64,
}

impl Parlour {
    /// The player is in there, or about to be.
    pub fn is_on(&self) -> bool {
        self.step == Step::Stands
    }

    /// Once a frame of the menu, with the only scene there is; nobody else has it then.
    pub fn step(&mut self, scene: &mut Option<Scene>, g: &mut impl Game, now: u64) -> Place {
        if self.step == Step::GivenUp {
            if let Some(s) = scene {
                s.tick(now, g);
            }
            return Place::Outside;
        }
        let s = scene.get_or_insert_with(Scene::new);
        if self.step == Step::Off {
            if let Err(why) = s.supported() {
                return self.give_up(s, &why);
            }
            self.step = Step::Building { since: now };
            self.sizes_at = now;
        }
        if now >= self.sizes_at {
            self.sizes_at = now + SIZES_EVERY_MS;
            s.show(&plan(|m| s.item_size(g, m)), VOID);
        }
        s.tick(now, g);
        if let Step::Building { since } = self.step {
            let waited = now.saturating_sub(since);
            match s.state() {
                State::Failed(why) => return self.give_up(s, &why),
                State::Ready => {}
                _ if s.stands_as_asked() && waited >= BARE_MS => {}
                _ if waited >= BUILT_MS => return self.give_up(s, "the walls do not come"),
                _ => return Place::Soon,
            }
            tracing::info!("online: the menu's room stands after {waited} ms");
            self.step = Step::Stands;
        }
        let ([x, y, z], facing) = (VOID, 180f32.to_radians());
        Place::Room([x, y, z + BODY_M, facing])
    }

    fn give_up(&mut self, s: &mut Scene, why: &str) -> Place {
        tracing::warn!("online: no room for the menu, people are shown outside: {why}");
        s.clear();
        self.step = Step::GivenUp;
        Place::Outside
    }

    /// The player is elsewhere, or the world went: true if they were in there.
    pub fn leave(&mut self, scene: &mut Option<Scene>) -> bool {
        let was = std::mem::take(&mut self.step);
        if let (Step::Building { .. } | Step::Stands, Some(s)) = (was, scene) {
            s.clear();
        }
        was == Step::Stands
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    #[test]
    fn the_room_is_one_our_editor_would_take_and_the_camera_fits_in_it() {
        let p = plan(|_| None);
        p.check().unwrap();
        assert!(p.items.iter().all(|i| seventh_house::catalogue::find(i.model).is_some()));
        // Nothing stands between the camera at its furthest and them, nor on them.
        assert!(p.items.iter().all(|i| i.at[1] > 120));
        assert!(SOUTH < -(360 + 80));
        // An object whose origin is in its middle still stands on the floor, against the wall.
        let q = plan(|_| Some(([-0.5, -0.4, -0.3], [0.5, 0.4, 0.3])));
        assert!(q.items.iter().all(|i| i.at[2] == 30 && i.at[1] + 40 <= NORTH - THICK / 2));
    }

    #[test]
    fn the_face_and_the_feet_are_lit_and_neither_is_burnt() {
        // As the scene draws a lamp: 20 at most, over the square of the distance.
        let at = |q: [f32; 3], lamps: &[([i32; 3], u8, [u8; 3])]| -> f32 {
            let far = |l: [i32; 3]| (0..3).map(|a| (l[a] as f32 / 100.0 - q[a]).powi(2)).sum::<f32>();
            lamps.iter().map(|l| f32::from(l.1) / 5.0 / far(l.0)).sum()
        };
        let front = &LAMPS[..3];
        let (face, feet) = (at([0.0, -0.1, 1.65], front), at([0.0, -0.1, 0.2], front));
        assert!((2.0..4.5).contains(&face), "{face}");
        assert!(feet > 1.0 && feet < face, "{feet}");
        // The ceiling and the wall in the picture.
        for x in [-2.4, 0.6, 2.4] {
            assert!(at([x, 1.7, 3.0], &LAMPS) < 6.0 && at([x, 3.22, 1.9], &LAMPS) < 6.0);
        }
    }

    #[test]
    fn without_our_walls_people_are_shown_outside() {
        let (mut p, mut scene, mut g) = (Parlour::default(), None, FakeGame::in_world());
        assert_eq!(p.step(&mut scene, &mut g, 0), Place::Outside);
        assert_eq!(p.step(&mut scene, &mut g, 16), Place::Outside);
        assert!(!p.is_on() && !p.leave(&mut scene));
    }
}
