//! Where the dealer's vehicles are photographed, and how the picture is developed.
//!
//! A white room without a corner: what is behind the vehicle is one surface turned around it, a flat
//! floor that goes up into the wall by a wide curve, then a ceiling. Its back keeps the sun out. It
//! is one size for all, so it is made once: what goes with the size of a vehicle is how far the
//! camera is. The vehicle never turns: for its back the camera and the lamps go around it.
//!
//! The picture is then divided by the light of the room itself, measured around the vehicle and
//! carried on behind it: the backdrop comes out white and even however bright the game showed it, and
//! the vehicle keeps its tones beside it.

use seventh_house::plan::Light;
use seventh_house::shape::{Corner, Part, Skin, Solid};
use seventh_house::talk::MOST_PICTURE;

use super::super::jpeg;
use super::set::{Bare, Bounds, DARK, Developed, FULL_WHITE, LOST, Seen, corners, cross, dot, half_view, sum, unit};
use crate::natives::Shot;
use crate::photo::Frame;

type V = [f32; 3];
type Rgb = [f32; 3];

/// The room, in metres: how far its wall is, the curve between floor and wall, how high it is, and
/// the curve under its ceiling.
const RADIUS: f32 = 16.0;
const CURVE: f32 = 5.0;
const HIGH: f32 = 9.5;
const ROOF: f32 = 2.0;
/// How many sides it has, and steps in each curve: its light goes smoothly over them.
const SIDES: usize = 72;
const STEPS: (usize, usize) = (14, 6);
const THICK: f32 = 0.3;
/// White lacquer.
const WHITE: Skin = Skin::Finish(1);

/// From the front of the vehicle, to its left; and how far down the camera looks. Degrees.
const ASIDE: f32 = 35.0;
const DOWN: f32 = 10.0;
/// The camera never goes nearer to the wall than this.
const WALL_M: f32 = 1.5;
/// Of the photo, by the vehicle, in width or in height.
const FILLS: f32 = 0.86;

/// The photo, in pixels.
pub(super) const WIDE: usize = 480;
pub(super) const TALL: usize = 300;
/// The part of the game's picture that is cut: clear of its map, and of our line under it.
const TALL_PART: f32 = 0.64;

/// Lamps all around by the wall and over the vehicle (how far, how many, how high, how strong), and
/// those that give it its shape, on one side of the camera (degrees from it).
const RINGS: [(f32, usize, f32, f32); 2] = [(11.0, 16, 6.0, 16.0), (4.5, 8, 8.2, 7.0)];
const KEYS: [(f32, f32, f32, f32); 3] = [(-40.0, 8.0, 6.0, 18.0), (-25.0, 8.0, 6.5, 16.0), (12.0, 8.0, 5.0, 10.0)];
/// A share of 20, as `scene` draws the lights of a plan.
const FULL: f32 = 20.0;
const REACH_CM: i32 = 5_000;

/// How white the backdrop comes out, and where the tones begin to bend so as never to reach the end.
const PAPER: f32 = 247.0;
const BEND: f32 = 0.7;
/// Beside so much white, colours look paler than they are: a little deeper, the backdrop as it is.
const DEEP: f32 = 1.2;
/// The brightest of the vehicle, but for a few points of it, next to the backdrop at most.
const BRIGHT: f32 = 1.08;
const POINTS: f32 = 0.03;
/// As far from the backdrop's light as this, a point is still of it; and this near it is made it.
const LIKE: f32 = 0.09;
const SAME: (f32, f32) = (0.02, 0.07);
/// A picture with less of a vehicle than this shows none.
const EMPTY: f32 = 0.015;
/// The room's light is known in squares of this many pixels.
const CELL: usize = 10;
const CELLS: (usize, usize) = (WIDE / CELL, TALL / CELL);
/// The shadow under the vehicle, when the game draws none: how dark, and how far it goes, in metres.
const SHADOW: f32 = 0.5;
const SHADOW_M: f32 = 0.6;
const EDGE: f32 = 24.0;

/// The floor, its curve, the wall and the ceiling, from the middle of the one to the middle of the
/// other: how far, how high, and the way each looks.
fn outline() -> Vec<([f32; 2], [f32; 2])> {
    let quarter = |i: usize, n: usize| (i as f32 / n as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
    let flat = RADIUS - CURVE;
    let mut all: Vec<_> = [0.0, 2.0, 4.0, 7.0, flat].map(|r| ([r, 0.0], [0.0, 1.0])).to_vec();
    all.extend((1..=STEPS.0).map(|i| {
        let (s, c) = quarter(i, STEPS.0);
        ([flat + CURVE * s, CURVE * (1.0 - c)], [-s, c])
    }));
    all.extend((0..=STEPS.1).map(|i| {
        let (s, c) = quarter(i, STEPS.1);
        ([RADIUS - ROOF * (1.0 - c), HIGH - ROOF * (1.0 - s)], [-c, -s])
    }));
    all.extend([9.0, 4.5, 0.0].map(|r| ([r, HIGH], [0.0, -1.0])));
    all
}

/// The room, seen from inside, its back, and the floor a vehicle stands on.
pub(crate) fn around() -> Part {
    let mut part = Part { skin: WHITE, corners: Vec::new(), faces: Vec::new(), solids: Vec::new() };
    let outline = outline();
    for (more, side) in [(0.0, 1.0), (THICK, -1.0)] {
        let first = part.corners.len() as u32;
        for ([r, z], [out, up]) in &outline {
            for i in 0..SIDES {
                let (s, c) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                let far = (r - out * more).max(0.0);
                let at = [far * c, far * s, z - up * more];
                // One plain spot of the finish's picture over all of it.
                let uv = [at[0] + at[1], at[2] + at[1]].map(|x| 0.5 + x * 0.000_1);
                part.corners.push(Corner { at, normal: [out * c, out * s, *up].map(|v| v * side), uv });
            }
        }
        for ring in 0..outline.len() as u32 - 1 {
            for i in 0..SIDES as u32 {
                let next = (i + 1) % SIDES as u32;
                let [a, b, c, d] = [(ring, i), (ring, next), (ring + 1, next), (ring + 1, i)].map(|(r, i)| first + r * SIDES as u32 + i);
                for f in [[a, b, c], [a, c, d]] {
                    let [p, q, r] = f.map(|i| part.corners[i as usize]);
                    let less = |a: V, b: V| sum(a, 1.0, b, -1.0, [0.0; 3], 0.0);
                    let way = cross(less(r.at, p.at), less(q.at, p.at));
                    // In the middle of the floor and of the ceiling they come to a point.
                    if dot(way, way) < 1e-8 {
                        continue;
                    }
                    // Clockwise for who has the normal towards them.
                    let normal = sum(p.normal, 1.0, q.normal, 1.0, r.normal, 1.0);
                    part.faces.push(if dot(way, normal) > 0.0 { f } else { [f[0], f[2], f[1]] });
                }
            }
        }
    }
    let half = RADIUS - CURVE;
    part.solids.push(Solid { centre: [0.0, 0.0, -0.25], half: [half, half, 0.25], turn: 0.0, tilt: 0.0 });
    part
}

/// From the vehicle to who stands at so many degrees from its front, to its left.
fn towards(degrees: f32) -> V {
    let (s, c) = degrees.to_radians().sin_cos();
    [-s, c, 0.0]
}

/// The side the camera is on.
fn side(back: bool) -> f32 {
    if back { ASIDE + 180.0 } else { ASIDE }
}

/// The lamps, from the room's middle. `light`: a share of the usual.
pub(super) fn lamps(back: bool, light: f32) -> Vec<Light> {
    lamps_from(side(back), light)
}

/// For [`held_up`].
pub(super) fn lamps_for_goods(light: f32) -> Vec<Light> {
    lamps_from(180.0, light)
}

fn lamps_from(from: f32, light: f32) -> Vec<Light> {
    let one = |degrees: f32, far: f32, high: f32, power: f32| {
        let at = towards(degrees).map(|v| v * far);
        let power = (power / FULL * 100.0 * light).round().clamp(1.0, 100.0) as u8;
        Light { at: [at[0], at[1], high].map(|v| (v * 100.0).round() as i32), colour: [255; 3], power, reach: REACH_CM }
    };
    let rings = RINGS.iter().flat_map(|&(far, n, high, power)| (0..n).map(move |i| one(i as f32 * 360.0 / n as f32, far, high, power)));
    rings.chain(KEYS.iter().map(|&(aside, far, high, power)| one(from + aside, far, high, power))).collect()
}

/// The part of the picture that is cut.
pub(super) fn frame(aspect: f32) -> Frame {
    let shape = WIDE as f32 / TALL as f32;
    let width = (TALL_PART * shape).min(aspect - 0.04);
    let half = width / shape * 0.5;
    Frame { centre: 0.0, width, top: 0.5 - half, bottom: 0.5 + half }
}

/// How a vehicle is seen in its photo, from the middle of the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sight {
    pub key: u64,
    eye: V,
    /// The side the camera is on, and how far down it looks, in degrees.
    from: f32,
    down: f32,
    bounds: Bounds,
    /// What else is in the picture, for what is looked at on someone.
    body: &'static [Bounds],
    /// It stands on the floor of the room.
    stands: bool,
}

impl Sight {
    /// The camera's right, ahead and up.
    fn axes(&self) -> [V; 3] {
        let ((s, c), to) = (self.down.to_radians().sin_cos(), towards(self.from));
        let ahead = [-to[0] * c, -to[1] * c, -s];
        let right = unit(cross(ahead, [0.0, 0.0, 1.0]));
        [right, ahead, cross(right, ahead)]
    }

    /// Across and up in the picture, as tangents.
    fn see(&self, p: V) -> [f32; 2] {
        let [right, ahead, up] = self.axes();
        let d = sum(p, 1.0, self.eye, -1.0, [0.0; 3], 0.0);
        let deep = dot(d, ahead).max(0.05);
        [dot(d, right) / deep, dot(d, up) / deep]
    }

    /// The left, right, lowest and highest of the vehicle in the picture.
    fn edges(&self, of: &Bounds) -> [f32; 4] {
        corners(of).iter().map(|q| self.see(*q)).fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |e, [x, y]| {
            [e[0].min(x), e[1].max(x), e[2].min(y), e[3].max(y)]
        })
    }

    /// What the camera is held at.
    pub fn shot(&self, at: V) -> Shot {
        let yaw = (self.from + 360.0).rem_euclid(360.0) - 180.0;
        Shot { pos: sum(at, 1.0, self.eye, 1.0, [0.0; 3], 0.0), pitch: -self.down, yaw, fov: None }
    }

    /// How far from under the vehicle the floor seen there is, and whether it is on the camera's side
    /// of it, where nothing hides it; `None`: no floor is.
    fn under(&self, [x, y]: [f32; 2]) -> Option<(f32, bool)> {
        if !self.stands {
            return None;
        }
        let [right, ahead, up] = self.axes();
        let way = sum(ahead, 1.0, right, x, up, y);
        let far = (way[2] < -1e-3).then(|| -self.eye[2] / way[2])?;
        let at = sum(self.eye, 1.0, way, far, [0.0; 3], 0.0);
        let before = |k: usize| if self.eye[k] > 0.0 { at[k] > self.bounds.1[k] } else { at[k] < self.bounds.0[k] };
        Some((self.floor(at), before(0) || before(1)))
    }

    /// The same for a point of the floor.
    fn floor(&self, at: V) -> f32 {
        // Its corners are round, and its mirrors stand out.
        let out = |k: usize| {
            let (low, high) = (self.bounds.0[k], self.bounds.1[k]);
            let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5 * [0.8, 0.94][k]);
            ((at[k] - middle).abs() - half).max(0.0)
        };
        out(0).hypot(out(1))
    }
}

/// The camera for a vehicle that stands in the middle of the floor, its nose to the north.
pub(super) fn sight(key: u64, bounds: &Bounds, back: bool, aspect: f32) -> Sight {
    let mut bounds = *bounds;
    // Its lowest point is on the floor, whatever its springs do.
    bounds.0[2] = 0.0;
    seen(Sight { key, eye: [0.0; 3], from: side(back), down: DOWN, bounds, body: &[], stands: true }, aspect, 1.5)
}

/// The camera, to the south, for what is held up in the room, around the place it is shot from;
/// `body`: what else is seen with it.
pub(super) fn held_up(key: u64, bounds: &Bounds, body: &'static [Bounds], aspect: f32) -> Sight {
    seen(Sight { key, eye: [0.0; 3], from: 180.0, down: 0.0, bounds: *bounds, body, stands: false }, aspect, 0.3)
}

fn seen(mut s: Sight, aspect: f32, nearest: f32) -> Sight {
    let f = frame(aspect);
    let (half, bounds) = ([f.width, f.bottom - f.top].map(|v| v * half_view()), s.bounds);
    let [right, ahead, up] = s.axes();
    let mut middle: V = std::array::from_fn(|k| (bounds.0[k] + bounds.1[k]) * 0.5);
    let mut far = 8.0;
    let room = RADIUS - WALL_M;
    for _ in 0..16 {
        s.eye = sum(middle, 1.0, ahead, -far, [0.0; 3], 0.0);
        let [left, on, low, high] = s.edges(&bounds);
        middle = sum(middle, 1.0, right, (left + on) * 0.5 * far, up, (low + high) * 0.5 * far);
        far = (far * ((on - left) / half[0]).max((high - low) / half[1]) * 0.5 / FILLS).clamp(nearest, room);
    }
    s.eye = sum(middle, 1.0, ahead, -far, [0.0; 3], 0.0);
    let off = s.eye[0].hypot(s.eye[1]);
    if off > room {
        (s.eye[0], s.eye[1]) = (s.eye[0] * room / off, s.eye[1] * room / off);
    }
    s
}

fn light(v: f32) -> f32 {
    (v / 255.0).powf(2.2)
}

/// A piece of the picture (left, top, right and bottom, as shares of it) in the size of the photo, as
/// light is and not as it is written down.
fn shrunk(bare: &Bare, piece: [f32; 4]) -> Vec<Rgb> {
    const N: usize = 3;
    let lights: [f32; 256] = std::array::from_fn(|v| light(v as f32));
    let spots = |from: f32, to: f32, n: usize, most: usize| -> Vec<(usize, f32)> {
        let at = |i: usize| ((from + (to - from) * (i as f32 + 0.5) / (n * N) as f32) * most as f32 - 0.5).clamp(0.0, (most - 1) as f32);
        (0..n * N).map(|i| (at(i) as usize).min(most - 2)).zip((0..n * N).map(at)).map(|(i, v)| (i, v - i as f32)).collect()
    };
    let (xs, ys) = (spots(piece[0], piece[2], WIDE, bare.w), spots(piece[1], piece[3], TALL, bare.h));
    let mut out = vec![[0.0f32; 3]; WIDE * TALL];
    for (j, &(y, t)) in ys.iter().enumerate() {
        for (i, &(x, s)) in xs.iter().enumerate() {
            let to = &mut out[j / N * WIDE + i / N];
            let p = |x: usize, y: usize, c: usize| lights[usize::from(bare.rgb[(y * bare.w + x) * 3 + c])];
            for (c, v) in to.iter_mut().enumerate() {
                let (a, b) = (p(x, y, c) * (1.0 - s) + p(x + 1, y, c) * s, p(x, y + 1, c) * (1.0 - s) + p(x + 1, y + 1, c) * s);
                *v += (a * (1.0 - t) + b * t) / (N * N) as f32;
            }
        }
    }
    out
}

/// The light of the room over the whole picture, square by square.
struct Room(Vec<Rgb>);

impl Room {
    /// From the points that show it: behind the vehicle it goes evenly from one side to the other.
    fn of(all: &[Rgb], shows: impl Fn(usize) -> bool) -> Option<Room> {
        let (w, h) = CELLS;
        let mean = |cell: usize| {
            let (mut n, mut of) = (0, [0.0f32; 3]);
            for i in 0..CELL * CELL {
                let at = (cell / w * CELL + i / CELL) * WIDE + cell % w * CELL + i % CELL;
                if shows(at) {
                    n += 1;
                    (0..3).for_each(|c| of[c] += all[at][c]);
                }
            }
            (n * 2 >= CELL * CELL).then(|| of.map(|v| v / n as f32))
        };
        let known: Vec<Option<Rgb>> = (0..w * h).map(mean).collect();
        let n = known.iter().flatten().count();
        if n < w {
            return None;
        }
        let of_all: Rgb = std::array::from_fn(|c| known.iter().flatten().map(|k| k[c]).sum::<f32>() / n as f32);
        let mut cells: Vec<Rgb> = known.iter().map(|k| k.unwrap_or(of_all)).collect();
        for _ in 0..400 {
            for i in (0..w * h).filter(|i| known[*i].is_none()) {
                let (x, y) = (i % w, i / w);
                let near = [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)];
                let n = near.iter().flatten().count() as f32;
                for c in 0..3 {
                    let to = near.iter().flatten().map(|k| cells[*k][c]).sum::<f32>() / n;
                    cells[i][c] += (to - cells[i][c]) * 1.7;
                }
            }
        }
        Some(Room(cells))
    }

    /// At a share of the picture's width and height.
    fn at(&self, x: f32, y: f32) -> Rgb {
        let spot = |v: f32, n: usize| {
            let v = (v * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let i = (v as usize).min(n - 2);
            (i, v - i as f32)
        };
        let ((i, s), (j, t)) = (spot(x, CELLS.0), spot(y, CELLS.1));
        let p = |i: usize, j: usize| self.0[j * CELLS.0 + i];
        let row = |j: usize| sum(p(i, j), 1.0 - s, p(i + 1, j), s, [0.0; 3], 0.0);
        sum(row(j), 1.0 - t, row(j + 1), t, [0.0; 3], 0.0).map(|v| v.max(1e-4))
    }
}

/// Where a point of the photo is, in shares of a piece of the picture.
fn place(i: usize, piece: [f32; 4]) -> [f32; 2] {
    let (x, y) = (((i % WIDE) as f32 + 0.5) / WIDE as f32, ((i / WIDE) as f32 + 0.5) / TALL as f32);
    [piece[0] + (piece[2] - piece[0]) * x, piece[1] + (piece[3] - piece[1]) * y]
}

/// How far a point is from the backdrop beside it.
fn unlike(p: &Rgb) -> f32 {
    p.iter().fold(0.0, |m, v| m.max((v - 1.0).abs()))
}

/// The backdrop: what is like it and comes from the photo's edge without a break. A light part of the
/// vehicle is not of it, but where nothing at all tells it from the wall.
fn backdrop(all: &[Rgb]) -> Vec<bool> {
    let mut of = vec![false; all.len()];
    let edge = |i: &usize| i % WIDE == 0 || i % WIDE == WIDE - 1 || *i < WIDE || *i >= WIDE * (TALL - 1);
    let mut next: Vec<usize> = (0..all.len()).filter(edge).collect();
    while let Some(i) = next.pop() {
        if of[i] || unlike(&all[i]) > LIKE {
            continue;
        }
        of[i] = true;
        let (x, y) = (i % WIDE, i / WIDE);
        next.extend([(x > 0).then(|| i - 1), (x + 1 < WIDE).then_some(i + 1), (y > 0).then(|| i - WIDE), (y + 1 < TALL).then_some(i + WIDE)].into_iter().flatten());
    }
    of
}

/// The points around one, and itself.
fn around_of(i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % WIDE, i / WIDE);
    let rows = y.saturating_sub(1)..(y + 2).min(TALL);
    rows.flat_map(move |y| (x.saturating_sub(1)..(x + 2).min(WIDE)).map(move |x| y * WIDE + x))
}

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Light next to the backdrop's, as it is kept: the brightest bends instead of being cut off.
fn tone(v: f32) -> f32 {
    // So much that the backdrop itself comes out as [`PAPER`].
    let paper = light(PAPER);
    let v = v * (BEND - (1.0 - BEND) * (1.0 - (paper - BEND) / (1.0 - BEND)).ln());
    let v = if v <= BEND { v } else { BEND + (1.0 - BEND) * (1.0 - (-(v - BEND) / (1.0 - BEND)).exp()) };
    v.powf(1.0 / 2.2) * 255.0
}

/// The photo before it is written.
pub(super) fn cut(raw: &[u8], frame: Frame, s: &Sight, strict: bool) -> Result<Developed<Vec<u8>>, &'static str> {
    let bare = Bare::of(raw, frame).ok_or("l'image du jeu est illisible")?;
    let blank = |why, says: &str| Ok(Developed { photos: Vec::new(), blank: Some(why), says: says.into() });
    if bare.rgb.iter().all(|v| f32::from(*v) < DARK) {
        return blank("l'image du jeu est noire", "black");
    }
    let whole = [0.0, 0.0, 1.0, 1.0];
    let all = shrunk(&bare, whole);
    // Where the vehicle is, in shares of the picture.
    let half = [frame.width, frame.bottom - frame.top].map(|v| v * half_view());
    let in_picture = |of: &Bounds| {
        let e = s.edges(of);
        [0.5 + e[0] / half[0] * 0.5, 0.5 - e[3] / half[1] * 0.5, 0.5 + e[1] / half[0] * 0.5, 0.5 - e[2] / half[1] * 0.5]
    };
    let on = in_picture(&s.bounds);
    let body: Vec<[f32; 4]> = s.body.iter().map(in_picture).collect();
    let is_in = |on: [f32; 4], i: usize, more: f32| {
        let [x, y] = place(i, whole);
        x > on[0] - more && x < on[2] + more && y > on[1] - more && y < on[3] + more
    };
    // The room is known around it first, then up to its very edges.
    let not_shown = "le véhicule ne se voit pas sur l'image du jeu";
    let Some(mut room) = Room::of(&all, |i| !is_in(on, i, 0.02) && !body.iter().any(|b| is_in(*b, i, 0.02))) else { return blank(not_shown, "no backdrop around it") };
    let beside = |room: &Room, all: &[Rgb], piece: [f32; 4]| -> Vec<Rgb> {
        let one = |(i, p): (usize, &Rgb)| {
            let [x, y] = place(i, piece);
            let r = room.at(x, y);
            std::array::from_fn(|c| (p[c] / r[c]).powf(DEEP))
        };
        all.iter().enumerate().map(one).collect()
    };
    let wall = room.at(0.5, 0.1).iter().sum::<f32>() / 3.0;
    if wall < light(DARK) {
        return blank("le décor est noir", "a black backdrop");
    }
    // Before a wall as bright as can be, a light vehicle cannot be told from it.
    if strict && wall >= light(FULL_WHITE) {
        return Ok(Developed { photos: vec![(s.key, Seen::Burnt)], blank: None, says: "a wall as bright as can be".into() });
    }
    let mut mask = backdrop(&beside(&room, &all, whole));
    if let Some(better) = Room::of(&all, |i| mask[i]) {
        room = better;
        mask = backdrop(&beside(&room, &all, whole));
    }
    let car: Vec<usize> = (0..all.len()).filter(|i| !mask[*i] && is_in(on, *i, 0.0)).collect();
    if (car.len() as f32) < EMPTY * all.len() as f32 {
        return blank(not_shown, "nothing but the backdrop");
    }
    let white = car.iter().filter(|i| all[**i].iter().all(|v| *v >= light(FULL_WHITE))).count() as f32 / car.len() as f32;
    let says = format!("wall at {:.0} of 255, {:.0} % of the picture is the vehicle, {:.0} % of it white", wall.powf(1.0 / 2.2) * 255.0, car.len() as f32 / all.len() as f32 * 100.0, white * 100.0);
    if strict && white > LOST {
        return Ok(Developed { photos: vec![(s.key, Seen::Burnt)], blank: None, says });
    }

    // Its box is larger than itself: closer, until it fills the photo as the others do.
    let piece = closer(&car);
    let all = beside(&room, &shrunk(&bare, piece), piece);
    let mask = backdrop(&all);
    let tangent = |i: usize| {
        let [x, y] = place(i, piece);
        [(x * 2.0 - 1.0) * half[0], (1.0 - y * 2.0) * half[1]]
    };
    let mut points: Vec<f32> = (0..all.len()).filter(|i| !mask[*i]).map(|i| all[i].iter().fold(0.0f32, |m, v| m.max(*v))).collect();
    points.sort_by(f32::total_cmp);
    let top = points.get((points.len() as f32 * (1.0 - POINTS)) as usize).copied().unwrap_or(1.0);
    let gain = (BRIGHT / top.max(1e-3)).min(1.0);
    // Whether the floor by it is as light as elsewhere: the game may draw a shadow of its own.
    let floor: Vec<Option<(f32, bool)>> = (0..all.len()).map(|i| s.under(tangent(i))).collect();
    let by = (0..all.len()).filter(|i| floor[*i].is_some_and(|(d, before)| before && d > 0.05 && d < 0.2));
    let (lit, n) = by.fold((0, 0), |(lit, n), i| (lit + usize::from(mask[i]), n + 1));
    let shadow = if lit * 10 >= n * 7 { SHADOW } else { 0.0 };
    // A bike's is shorter.
    let reach = SHADOW_M.min((s.bounds.1[1] - s.bounds.0[1]) * 0.12);

    let mut rgb = Vec::with_capacity(all.len() * 3);
    for (i, p) in all.iter().enumerate() {
        let (mut n, mut of) = (0, 0);
        around_of(i).for_each(|k| (n, of) = (n + 1, of + usize::from(mask[k])));
        let back = of as f32 / n as f32;
        let mut by = back + (1.0 - back) * gain;
        if back > 0.0 {
            // The photo's own edge stays white.
            let shadow = shadow * smooth(0.0, EDGE, (TALL - 1 - i / WIDE) as f32);
            by *= 1.0 - shadow * floor[i].map_or(0.0, |(d, _)| 1.0 - smooth(0.0, reach, d));
        }
        // What is all but the backdrop is the backdrop.
        let keeps = if mask[i] { smooth(SAME.0, SAME.1, unlike(p)) } else { 1.0 };
        rgb.extend(p.map(|v| tone((1.0 + (v - 1.0) * keeps) * by).round().clamp(0.0, 255.0) as u8));
    }
    let says = format!("{says}, made {gain:.2} times as bright{}", if shadow > 0.0 { ", with a shadow of ours" } else { "" });
    Ok(Developed { photos: vec![(s.key, Seen::Photo(rgb))], blank: None, says })
}

/// The piece of the picture in which what is of the vehicle is in the middle and as large as it is to
/// be; never more than the picture.
fn closer(car: &[usize]) -> [f32; 4] {
    // A few points alone are not of it.
    let span = |of: fn(usize) -> usize, n: usize| {
        let mut count = vec![0usize; n];
        car.iter().for_each(|i| count[of(*i)] += 1);
        let first = count.iter().position(|c| *c > 2).unwrap_or(0);
        let last = count.iter().rposition(|c| *c > 2).unwrap_or(n - 1);
        (first as f32 / n as f32, (last + 1) as f32 / n as f32)
    };
    let (x, y) = (span(|i| i % WIDE, WIDE), span(|i| i / WIDE, TALL));
    let size = ((x.1 - x.0).max(y.1 - y.0) / FILLS).clamp(0.6, 1.0);
    let from = |(a, b): (f32, f32)| ((a + b - size) * 0.5).clamp(0.0, 1.0 - size);
    let (left, top) = (from(x), from(y));
    [left, top, left + size, top + size]
}

/// The same as it is kept.
pub(super) fn develop(raw: &[u8], frame: Frame, s: &Sight, strict: bool) -> Result<Developed<Vec<u8>>, &'static str> {
    let d = cut(raw, frame, s, strict)?;
    let kept = |s: Seen<Vec<u8>>| match s {
        Seen::Photo(rgb) => jpeg::within(&rgb, WIDE, TALL, MOST_PICTURE).map_or(Seen::Nothing, Seen::Photo),
        s => s,
    };
    Ok(Developed { photos: d.photos.into_iter().map(|(k, s)| (k, kept(s))).collect(), ..d })
}

#[cfg(test)]
mod tests;
