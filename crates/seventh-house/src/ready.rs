//! A flat that is there at once: rooms, doors, windows, furniture and lamps, to keep as it is or to
//! change in the editor.
//!
//! Where a piece stands is said from the walls and from the other pieces ("its back to this wall",
//! "after that one"), for only the game knows how large a model is. It is worked out again with the
//! true sizes once they are known; a piece that turns out not to fit is left out.

use crate::catalogue::key;
use crate::edit::body::{Body, Size};
use crate::plan::{Hole, Item, Light, Opening, Plan, Room, Stash, Wall};
use crate::uses::Use;

/// Its name in the list, until the administrator writes another.
pub const NAME: &str = "Appartement meublé";

const HEIGHT: i32 = 280;
const OUTER: i32 = 20;
const INNER: i32 = 12;
/// Between a wall and what stands against it: skirting.
const OFF_WALL: i32 = 3;
/// Two pieces that share no more than this do not touch.
const TOUCH: i32 = 2;
/// Kept free in front of a door, on both sides.
const DOORWAY: i32 = 70;

/// The walls of a room, by where they are.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    North,
    South,
    East,
    West,
}
use Side::{East, North, South, West};

impl Side {
    /// The turn of what has its back there: at 0 a front looks to the south.
    fn turn(self) -> i32 {
        match self {
            North => 0,
            South => 180,
            West => 90,
            East => -90,
        }
    }

    /// The axis across the wall, and whether the wall is at its high end.
    fn axis(self) -> (usize, bool) {
        match self {
            North => (1, true),
            South => (1, false),
            East => (0, true),
            West => (0, false),
        }
    }
}

/// Where along its wall.
#[derive(Clone, Copy)]
enum Along {
    Mid(i32),
    /// From there on, to the east or the north.
    From(i32),
    /// Beside the piece before it, so far from it.
    Next(i32),
}
use Along::{From, Mid, Next};

#[derive(Clone, Copy)]
enum Put {
    Back(Side, Along),
    /// With its middle there, turned so.
    Free([i32; 2], i32),
    /// On the last piece that stands on the floor: from its middle, to its right and to its back.
    On([i32; 2]),
    /// At a side of the last piece that is no seat, looking at it, so far from the middle.
    Seat(Side, i32),
    /// From the ceiling, with a light: its colour, its power, how far it goes.
    Lamp([i32; 2], [u8; 3], u8, i32),
}
use Put::{Back, Free, Lamp, On, Seat};

/// Low corner and high corner, inside the walls.
struct Space {
    is: Use,
    low: [i32; 2],
    high: [i32; 2],
    floor: &'static str,
    ceiling: &'static str,
    /// What matters most comes first: of two that do not fit together, the second is left out.
    pieces: &'static [(&'static str, Put)],
}

const WARM: [u8; 3] = [255, 232, 204];
const SOFT: [u8; 3] = [255, 240, 222];
const CLEAR: [u8; 3] = [246, 248, 255];

const SPACES: [Space; 5] = [
    Space {
        is: Use::Living,
        low: [-590, -415],
        high: [254, 69],
        floor: "Parquet à chevrons",
        ceiling: "Laque blanche",
        pieces: &[
            ("table_coffee_34a", Back(West, Mid(-170))),
            ("tv_10a", On([0, 0])),
            ("speaker_03a", Back(West, Mid(-300))),
            ("speaker_03a", Back(West, Mid(-40))),
            ("table_coffee_13a", Free([-395, -170], 90)),
            ("con_bowl_fruit_01a", On([-20, 5])),
            ("magazine_pile_01a", On([25, 5])),
            ("sofa_33a_3s", Free([-250, -170], -90)),
            ("chair_arm_15a", Free([-400, -335], 180)),
            ("light_floor_club_shade_02a", Free([-545, -375], 0)),
            ("table_side_small_14b", Free([-250, -335], 0)),
            ("light_table_club_shade_04a", On([0, 0])),
            ("shelf_book_01a", Back(South, From(-180))),
            ("vase_06a", On([-15, 0])),
            ("trophy_generic_03a", On([18, 0])),
            ("shelf_book_01a", Back(South, Next(3))),
            ("globe_01a", On([0, 0])),
            ("coatrack_02a", Free([215, -385], 0)),
            ("table_dining_10b", Free([50, -130], 0)),
            ("bowl_fruit_02a", On([0, 0])),
            ("chair_wood_03a", Seat(North, -40)),
            ("chair_wood_03a", Seat(North, 40)),
            ("chair_wood_03a", Seat(South, -40)),
            ("chair_wood_03a", Seat(South, 40)),
            ("table_console_06a", Back(North, Mid(-420))),
            ("light_table_club_shade_05a", On([-40, 0])),
            ("radio_01a", On([20, 0])),
            ("clock_grandfather_01a", Back(North, Mid(60))),
            ("art_sculpture_01c", Back(North, Mid(-545))),
            ("light_flush_bowl_03b", Lamp([-370, -170], WARM, 34, 750)),
            ("light_pendant_bowl_01a", Lamp([50, -130], WARM, 34, 750)),
        ],
    },
    Space {
        is: Use::Kitchen,
        low: [266, -415],
        high: [590, 69],
        floor: "Terrazzo",
        ceiling: "Laque blanche",
        pieces: &[
            ("cabinet_drawers_01a", Back(East, From(-405))),
            ("microwave_04a", On([0, 5])),
            ("cabinet_drawers_01a", Back(East, Next(1))),
            ("knife_block_01a", On([-28, 8])),
            ("kettle_01a", On([0, 5])),
            ("blender_01a", On([28, 5])),
            ("cabinet_drawers_01a", Back(East, Next(1))),
            ("coffee_machine_02a", On([0, 0])),
            ("fridge_02a", Back(East, Next(6))),
            ("wine_displayrack_02a", Back(East, Next(6))),
            ("counter_cafe_02a", Free([415, -285], -90)),
            ("chair_stool_12a", Seat(West, -45)),
            ("chair_stool_12a", Seat(West, 45)),
            ("bin_21a", Back(South, Mid(300))),
            ("light_pendant_shade_13a", Lamp([415, -330], WARM, 20, 500)),
            ("light_pendant_shade_13a", Lamp([415, -240], WARM, 20, 500)),
            ("light_flush_bowl_03b", Lamp([430, -40], SOFT, 26, 600)),
        ],
    },
    Space {
        is: Use::Bedroom,
        low: [-590, 81],
        high: [-136, 455],
        floor: "Moquette grise",
        ceiling: "Laque blanche",
        pieces: &[
            ("bed_queen_01a", Back(North, Mid(-365))),
            ("bedpillow_01b", On([-38, 72])),
            ("bedpillow_01b", On([38, 72])),
            ("drawers_unit_01a", Back(North, From(-275))),
            ("light_table_club_shade_01a", On([0, 0])),
            ("drawers_unit_01a", Back(North, Mid(-503))),
            ("light_table_club_shade_01a", On([-15, 0])),
            ("radio_alarm_01b", On([14, -5])),
            ("table_dressing_01a", Back(West, Mid(180))),
            ("jewel_mirror_01a", On([0, 5])),
            ("jewel_bust_02a", On([32, 5])),
            ("chair_stool_20a", Free([-495, 180], 90)),
            ("cabinet_office_07a", Back(East, Mid(300))),
            ("chair_modern_07a", Back(South, Mid(-370))),
            ("light_pendant_drum_07a", Lamp([-365, 250], WARM, 30, 700)),
        ],
    },
    Space {
        is: Use::Bathroom,
        low: [-124, 81],
        high: [124, 455],
        floor: "Carreaux de ciment",
        ceiling: "Laque blanche",
        pieces: &[
            ("beach_shower_01a", Back(North, Mid(-65))),
            ("washing_machine_02a", Back(East, From(190))),
            ("towel_pile_2h_01a", On([0, 0])),
            ("dryer_01a", Back(East, Next(3))),
            ("clutter_toiletries_12a", On([0, 0])),
            ("bathroom_shelving_01a", Back(East, Next(10))),
            ("laundry_bag_01a", Back(East, Mid(140))),
            ("chair_stool_35a", Back(West, Mid(270))),
            ("towel_roll_03a", On([0, 0])),
            ("light_flush_bowl_03b", Lamp([0, 270], CLEAR, 30, 600)),
        ],
    },
    Space {
        is: Use::Office,
        low: [136, 81],
        high: [590, 455],
        floor: "Parquet chêne",
        ceiling: "Laque blanche",
        pieces: &[
            ("desk_office_12a", Back(North, Mid(345))),
            ("monitor_lcd_01a", On([0, 12])),
            ("pc_keyboard_01a", On([0, -18])),
            ("clutter_desk_08a", On([-52, 5])),
            ("light_table_task_swing_02a", On([55, 10])),
            ("chair_office_06a", Seat(South, 0)),
            ("shelf_book_01a", Back(West, Mid(300))),
            ("vase_08a", On([0, 0])),
            ("piano_keyboard_02a", Back(East, Mid(230))),
            ("speaker_04a", Back(East, Mid(120))),
            ("speaker_04a", Back(East, Mid(335))),
            ("gym_mat_01a", Free([385, 215], 0)),
            ("weight_rack_01a", Back(South, Mid(385))),
            ("light_flush_bowl_03b", Lamp([360, 265], SOFT, 34, 750)),
        ],
    },
];

/// From where to where, how thick, and the finishes on its left and right.
type Line = ([i32; 2], [i32; 2], i32, &'static str, &'static str);

const PLASTER: &str = "Plâtre blanc";
const TILES: &str = "Carrelage métro";
const PEARL: &str = "Peinture gris perle";

/// The outside, turning left from the south-west, then what divides it.
const WALLS: [Line; 16] = [
    ([-600, -425], [260, -425], OUTER, PLASTER, PLASTER),
    ([260, -425], [600, -425], OUTER, PLASTER, PLASTER),
    ([600, -425], [600, 75], OUTER, TILES, PLASTER),
    ([600, 75], [600, 465], OUTER, "Brique rouge", PLASTER),
    ([600, 465], [130, 465], OUTER, PLASTER, PLASTER),
    ([130, 465], [-130, 465], OUTER, TILES, PLASTER),
    ([-130, 465], [-600, 465], OUTER, "Peinture bleu nuit", PLASTER),
    ([-600, 465], [-600, 75], OUTER, PEARL, PLASTER),
    ([-600, 75], [-600, -425], OUTER, "Peinture anthracite", PLASTER),
    ([-600, 75], [-130, 75], INNER, PEARL, PLASTER),
    ([-130, 75], [130, 75], INNER, TILES, PLASTER),
    ([130, 75], [260, 75], INNER, PLASTER, PLASTER),
    ([260, 75], [600, 75], INNER, PLASTER, PLASTER),
    ([-130, 75], [-130, 465], INNER, PEARL, TILES),
    ([130, 75], [130, 465], INNER, TILES, PLASTER),
    ([260, -425], [260, 75], INNER, PLASTER, PLASTER),
];

/// Wall, what, style, middle, wide, sill, high, and how a door inside stands open.
type Gap = (usize, Hole, u8, i32, i32, i32, i32, Option<u8>);

const GAPS: [Gap; 9] = [
    (0, Hole::Door, 4, 700, 95, 0, 210, None),
    (0, Hole::Window, 1, 250, 160, 90, 120, None),
    (1, Hole::Window, 1, 200, 140, 90, 120, None),
    (4, Hole::Window, 1, 255, 160, 115, 110, None),
    (7, Hole::Window, 1, 215, 160, 90, 120, None),
    (9, Hole::Door, 4, 410, 85, 0, 210, Some(1)),
    (10, Hole::Door, 4, 55, 85, 0, 210, Some(0)),
    (11, Hole::Door, 4, 65, 85, 0, 210, Some(0)),
    (15, Hole::Arch, 0, 370, 210, 0, 230, None),
];

const ENTRY: [i32; 2] = [100, -330];
/// Between the desk and the piano.
const STASH: [i32; 2] = [530, 400];

fn finish(name: &str) -> u8 {
    crate::finish::LIST.iter().position(|f| f.name == name).map_or(0, |i| i as u8)
}

/// A rectangle of the floor.
#[derive(Clone, Copy)]
struct Rect {
    low: [i32; 2],
    high: [i32; 2],
}

impl Rect {
    fn of(b: &Body) -> Rect {
        let c = b.corners();
        let end = |i: usize, f: fn(f64, f64) -> f64, from: f64| c.iter().map(|q| q[i]).fold(from, f);
        Rect {
            low: [0, 1].map(|i| end(i, f64::min, f64::MAX).round() as i32),
            high: [0, 1].map(|i| end(i, f64::max, f64::MIN).round() as i32),
        }
    }

    fn meets(&self, o: &Rect) -> bool {
        (0..2).all(|i| self.low[i] + TOUCH < o.high[i] && o.low[i] + TOUCH < self.high[i])
    }

    fn holds(&self, o: &Rect) -> bool {
        (0..2).all(|i| self.low[i] - TOUCH <= o.low[i] && o.high[i] <= self.high[i] + TOUCH)
    }
}

/// What must stay free: before the doors and in the passage.
fn free() -> Vec<Rect> {
    let doors = GAPS.iter().filter(|g| g.1 != Hole::Window).map(|&(wall, _, _, at, wide, ..)| {
        let (a, b, ..) = WALLS[wall];
        let axis = usize::from(a[0] == b[0]);
        let way = (b[axis] - a[axis]).signum();
        let mut r = Rect { low: [0; 2], high: [0; 2] };
        let m = a[axis] + at * way;
        (r.low[axis], r.high[axis]) = (m - wide / 2, m + wide / 2);
        (r.low[1 - axis], r.high[1 - axis]) = (a[1 - axis] - DOORWAY, a[1 - axis] + DOORWAY);
        r
    });
    let entry = Rect { low: ENTRY.map(|v| v - 40), high: ENTRY.map(|v| v + 40) };
    let stash = Rect { low: STASH.map(|v| v - 45), high: STASH.map(|v| v + 45) };
    doors.chain([entry, stash]).collect()
}

/// A piece that found its place.
struct Stood {
    body: Body,
    rect: Rect,
    seat: bool,
}

/// The flat, with the sizes of the objects as far as they are known.
pub fn plan(size: impl Fn(u64) -> Size) -> Plan {
    let free = free();
    let mut plan = Plan {
        height: HEIGHT,
        walls: WALLS.iter().map(|&(a, b, thick, left, right)| Wall { a, b, thick, left: finish(left), right: finish(right), ..Default::default() }).collect(),
        openings: GAPS
            .iter()
            .map(|&(wall, kind, style, at, wide, sill, high, swing)| Opening { wall, kind, style, at, wide, sill, high, swing, ..Opening::default() })
            .collect(),
        rooms: Vec::new(),
        items: Vec::new(),
        lights: Vec::new(),
        entry: ENTRY,
        facing: 0,
        stashes: vec![Stash { at: STASH }],
        ..Plan::default()
    };
    for s in &SPACES {
        let at = [0, 1].map(|i| (s.low[i] + s.high[i]) / 2);
        plan.rooms.push(Room { at, floor: finish(s.floor), ceiling: finish(s.ceiling), is: s.is, ..Room::default() });
        furnish(s, &free, &size, &mut plan);
    }
    plan
}

fn furnish(s: &Space, free: &[Rect], size: &impl Fn(u64) -> Size, plan: &mut Plan) {
    let room = Rect { low: s.low, high: s.high };
    let mut stood: Vec<Stood> = Vec::new();
    // What the last piece of the floor left behind for `On`, `Seat` and `Next`, even when that piece
    // itself was left out.
    let (mut under, mut table, mut last): (Option<Body>, Option<Body>, Option<(Side, Rect)>) = (None, None, None);
    let mut borne_by_it: Vec<Rect> = Vec::new();
    let mut small: Vec<(Rect, f64)> = Vec::new();
    for &(name, put) in s.pieces {
        let model = key(&format!("prop_am_{name}"));
        let mut b = Body { at: [0.0; 2], z: 0.0, turn: 0.0, size: size(model) };
        // Its own point can be anywhere in its box.
        b.z = f64::from(-b.size.min[2]).max(0.0);
        match put {
            Back(side, along) => {
                b.turn = f64::from(side.turn());
                let (across, far) = side.axis();
                let r = Rect::of(&b);
                let (wide, deep) = (r.high[1 - across] - r.low[1 - across], r.high[across] - r.low[across]);
                let mut middle = [0.0; 2];
                middle[across] = if far { f64::from(s.high[across] - OFF_WALL) - f64::from(deep) * 0.5 } else { f64::from(s.low[across] + OFF_WALL) + f64::from(deep) * 0.5 };
                middle[1 - across] = match along {
                    Mid(m) => f64::from(m),
                    From(m) => f64::from(m) + f64::from(wide) * 0.5,
                    Next(gap) => {
                        let from = last.filter(|l| l.0 == side).map_or(s.low[1 - across], |l| l.1.high[1 - across]);
                        f64::from(from + gap) + f64::from(wide) * 0.5
                    }
                };
                b.put(middle);
                last = Some((side, Rect::of(&b)));
            }
            Free(at, turn) => {
                b.turn = f64::from(turn);
                b.put(at.map(f64::from));
            }
            Seat(side, along) => {
                let Some(t) = &table else { continue };
                b.turn = f64::from(side.turn());
                let (across, far) = side.axis();
                let (r, own) = (Rect::of(t), Rect::of(&b));
                let mut middle = t.middle();
                middle[1 - across] += f64::from(along);
                // Pulled up to the table, a little under it.
                let half = f64::from(own.high[across] - own.low[across]) * 0.5 - 12.0;
                middle[across] = if far { f64::from(r.high[across]) + half } else { f64::from(r.low[across]) - half };
                b.put(middle);
            }
            On(off) => {
                let Some(t) = &under else { continue };
                b.turn = t.turn;
                b.z = t.top() - f64::from(b.size.min[2]);
                let off = crate::edit::geo::turned(off.map(f64::from), t.turn);
                let m = t.middle();
                b.put([m[0] + off[0], m[1] + off[1]]);
                b.z = b.z.max(0.0);
                // Borne by its middle, and clear of what stands beside and is higher.
                let (r, m) = (Rect::of(&b), b.middle().map(|v| v.round() as i32));
                let borne = Rect::of(t).holds(&Rect { low: m, high: m });
                let clear = stood.iter().all(|o| o.body == *t || o.body.top() < b.bottom() || !o.rect.meets(&r));
                let alone = !borne_by_it.iter().any(|o| o.meets(&r));
                if borne && clear && alone && room.holds(&r) && b.top() < f64::from(HEIGHT) {
                    plan.items.push(item(model, &b));
                    borne_by_it.push(r);
                    small.push((r, b.top()));
                }
                continue;
            }
            Lamp(at, colour, power, reach) => {
                b.z = f64::from((HEIGHT - b.size.max[2]).min(HEIGHT));
                b.put(at.map(f64::from));
                // One that hangs too low for what is under it leaves its light alone.
                let r = Rect::of(&b);
                let mut below = stood.iter().map(|o| (o.rect, o.body.top())).chain(small.iter().copied());
                if below.all(|(o, top)| top + 30.0 < b.bottom() || !o.meets(&r)) {
                    plan.items.push(item(model, &b));
                }
                let low = (b.bottom().round() as i32 - 6).clamp(HEIGHT - 120, HEIGHT - 10);
                plan.lights.push(Light { at: [at[0], at[1], low], colour, power, reach });
                continue;
            }
        }
        let rect = Rect::of(&b);
        let seat = matches!(put, Seat(..));
        let own = |o: &Stood| seat && !o.seat && table.as_ref().is_some_and(|t| *t == o.body);
        let fits = room.holds(&rect)
            && b.top() < f64::from(HEIGHT)
            && !free.iter().any(|f| f.meets(&rect))
            && !stood.iter().any(|o| o.rect.meets(&rect) && !own(o));
        if !seat {
            table = fits.then_some(b);
            under = fits.then_some(b);
            borne_by_it.clear();
        }
        if fits {
            plan.items.push(item(model, &b));
            stood.push(Stood { body: b, rect, seat });
        }
    }
}

fn item(model: u64, b: &Body) -> Item {
    Item { model, at: [b.at[0].round() as i32, b.at[1].round() as i32, b.z.round() as i32], turn: b.turn as i32 }
}

/// Every model of it is in the catalogue.
#[cfg(test)]
fn models() -> impl Iterator<Item = (&'static str, Option<&'static crate::catalogue::Object>)> {
    SPACES.iter().flat_map(|s| s.pieces).map(|p| (p.0, crate::catalogue::find(key(&format!("prop_am_{}", p.0)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue;
    use crate::edit::closed::closed;

    fn guessed() -> Plan {
        plan(Size::guess_of)
    }

    fn wanted() -> usize {
        SPACES.iter().map(|s| s.pieces.len()).sum()
    }

    #[test]
    fn it_can_be_kept_and_an_older_game_shows_it() {
        let p = guessed();
        assert_eq!(p.check(), Ok(()));
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()));
        assert_eq!(closed(&p.walls).len(), 5, "five rooms");
        for (s, r) in SPACES.iter().zip(&p.rooms) {
            for (name, id) in [(s.floor, r.floor), (s.ceiling, r.ceiling)] {
                assert_eq!(crate::finish::get(id).name, name);
            }
        }
        for (w, line) in p.walls.iter().zip(&WALLS) {
            assert_eq!([w.left, w.right].map(|f| crate::finish::get(f).name), [line.3, line.4]);
        }
        // 0.9.8.2 had 32 finishes.
        let all = p.walls.iter().flat_map(|w| [w.left, w.right]).chain(p.rooms.iter().flat_map(|r| [r.floor, r.ceiling]));
        assert!(all.max().unwrap() < 32);
    }

    #[test]
    fn every_piece_is_in_the_catalogue_and_finds_its_place() {
        for (name, found) in models() {
            assert!(found.is_some(), "{name}");
        }
        let there: Vec<&str> = guessed().items.iter().map(|i| catalogue::find(i.model).unwrap().model).collect();
        let mut left: Vec<String> = SPACES.iter().flat_map(|s| s.pieces).map(|p| format!("prop_am_{}", p.0)).collect();
        for t in &there {
            let at = left.iter().position(|l| l == t).unwrap();
            left.remove(at);
        }
        assert!(left.is_empty(), "left out with the catalogue's own sizes: {left:?}");
    }

    #[test]
    fn whatever_the_true_sizes_nothing_is_in_a_wall_a_door_or_another_piece() {
        for (percent, dx) in [(60, 0), (80, 20), (115, -25), (130, 0), (160, 40), (220, 0)] {
            let size = |m: u64| {
                let s = Size::guess_of(m);
                let by = |v: i32| v * percent / 100;
                // The model's own point is off its middle, and off its foot.
                Size { min: [by(s.min[0]) + dx, by(s.min[1]) - dx, by(s.min[2]) - dx.abs() / 4], max: [by(s.max[0]) + dx, by(s.max[1]) - dx, by(s.max[2]) - dx.abs() / 4] }
            };
            let p = plan(size);
            assert_eq!(p.check(), Ok(()), "{percent}");
            let bodies: Vec<(Rect, f64, f64, bool)> = p
                .items
                .iter()
                .map(|i| {
                    let b = Body { at: i.at[..2].iter().map(|v| f64::from(*v)).collect::<Vec<_>>().try_into().unwrap(), z: f64::from(i.at[2]), turn: f64::from(i.turn), size: size(i.model) };
                    (Rect::of(&b), b.bottom(), b.top(), catalogue::find(i.model).unwrap().model.contains("chair"))
                })
                .collect();
            for (i, a) in bodies.iter().enumerate() {
                assert!(a.1 > -1.5, "{percent}: under the floor");
                assert!(SPACES.iter().any(|s| Rect { low: s.low, high: s.high }.holds(&a.0)), "{percent}: in a wall");
                for (j, b) in bodies[..i].iter().enumerate() {
                    let of = |i: usize| catalogue::find(p.items[i].model).unwrap().model;
                    let level = a.1 + 3.0 < b.2 && b.1 + 3.0 < a.2;
                    let near = Rect { low: a.0.low.map(|v| v + 2), high: a.0.high.map(|v| v - 2) };
                    assert!(!level || a.3 || b.3 || !near.meets(&b.0), "{percent}: {} and {} in one place", of(i), of(j));
                }
            }
            // No model is twice what the catalogue says: that one only has to stay clean.
            let least = [(115, 8), (160, 4)].iter().find(|l| percent <= l.0).map_or(0, |l| l.1);
            assert!(p.items.len() * 10 > wanted() * least, "{percent}: only {} of {}", p.items.len(), wanted());
        }
    }

    #[test]
    fn one_can_sit_sleep_and_wash_there() {
        let p = guessed();
        let does: Vec<String> = p.items.iter().filter_map(|i| crate::act::says(i.model)).collect();
        assert!(does.len() >= 8, "{does:?}");
    }

    /// `LARP_READY=<file>`: the plan and the boxes, to draw them.
    #[test]
    fn it_is_written_down_to_be_looked_at() {
        let Some(to) = std::env::var_os("LARP_READY") else { return };
        let p = guessed();
        let mut out = String::new();
        for w in &p.walls {
            out += &format!("wall|{}|{}|{}|{}|{}\n", w.a[0], w.a[1], w.b[0], w.b[1], w.thick);
        }
        for o in &p.openings {
            out += &format!("gap|{}|{:?}|{}|{}|{}\n", o.wall, o.kind, o.at, o.wide, o.swing.map_or(-1, i32::from));
        }
        for i in &p.items {
            let b = Body { at: [f64::from(i.at[0]), f64::from(i.at[1])], z: f64::from(i.at[2]), turn: f64::from(i.turn), size: Size::guess_of(i.model) };
            let r = Rect::of(&b);
            out += &format!("item|{}|{}|{}|{}|{:016x}|{}|{}|{}\n", r.low[0], r.low[1], r.high[0], r.high[1], i.model, i.turn, i.at[2], catalogue::find(i.model).unwrap().model);
        }
        std::fs::write(to, out).unwrap();
    }
}
