//! Kitchen units: 60 deep, their worktop at 90, flush at both sides so that it goes on from one to
//! the next.

use super::mesh::{EAST, Mesh, NORTH, OVER, SOUTH, UNDER, WEST, ring};
use super::paint::Mat;

/// The fronts and the handles of a line of units.
#[derive(Clone, Copy)]
pub struct Look {
    front: Mat,
    bar: Mat,
}

pub const PALE: Look = Look { front: Mat::Lacquer, bar: Mat::Chrome };
pub const OAK: Look = Look { front: Mat::Oak, bar: Mat::PotBlack };

/// Half of how deep they are, the worktop's underside and its top, and how high they stand.
const D: f64 = 30.0;
const TOP: [f64; 2] = [86.0, 90.0];
const FOOT: f64 = 10.0;
/// The fronts, from their face to what they close.
const FRONT: [f64; 2] = [-28.5, -26.5];

enum Bar {
    /// Level, near the top.
    Top,
    /// Upright, near this side: its foot and its head.
    West(f64, f64),
    East(f64, f64),
}

/// What is behind the fronts, `w` half its width, between two heights.
fn body(m: &mut Mesh, look: Look, w: f64, [low, high]: [f64; 2]) {
    // Under a worktop nobody sees its top, and a basin goes through it.
    let over = if high == TOP[0] { OVER } else { 0 };
    m.cube_but(look.front, [-w, FRONT[1], low], [w, D, high], NORTH | SOUTH | over);
    m.quad(Mat::Shadow, [[-w, FRONT[1], low], [w, FRONT[1], low], [w, FRONT[1], high], [-w, FRONT[1], high]], [0.0, -1.0, 0.0]);
}

fn foot(m: &mut Mesh, w: f64) {
    m.cube_but(Mat::Shadow, [-w, -22.0, 0.0], [w, D, FOOT], NORTH | UNDER | OVER);
}

fn worktop(m: &mut Mesh, w: f64) {
    m.cube_but(Mat::Stone, [-w, -D, TOP[0]], [w, D, TOP[1]], NORTH);
}

/// A door or the face of a drawer, in the plane `y` of its face.
fn front_at(m: &mut Mesh, look: Look, y: f64, [x0, x1]: [f64; 2], [z0, z1]: [f64; 2], bar: Bar) {
    m.bevel(look.front, [x0 + 0.2, y, z0 + 0.2], [x1 - 0.2, y + 2.0, z1 - 0.2], 0.4);
    let (out, half) = (y - 1.4, ((x1 - x0) * 0.28).min(14.0));
    let (from, to) = match bar {
        Bar::Top => ([(x0 + x1) * 0.5 - half, out, z1 - 4.5], [(x0 + x1) * 0.5 + half, out, z1 - 4.5]),
        Bar::West(a, b) => ([x0 + 4.0, out, a], [x0 + 4.0, out, b]),
        Bar::East(a, b) => ([x1 - 4.0, out, a], [x1 - 4.0, out, b]),
    };
    m.rod(look.bar, &[from, to], 0.6, 6);
    for p in [from, to] {
        let inside = |i: usize| p[i] + (if p == from { to[i] - from[i] } else { from[i] - to[i] }) * 0.1;
        m.rod(look.bar, &[[inside(0), out, inside(2)], [inside(0), y + 0.3, inside(2)]], 0.4, 4);
    }
}

fn front(m: &mut Mesh, look: Look, x: [f64; 2], z: [f64; 2], bar: Bar) {
    front_at(m, look, FRONT[0], x, z, bar);
}

fn solid(m: &mut Mesh, w: f64, high: f64) {
    m.bump([-w, -D, 0.0], [w, D, high]);
}

fn unit(m: &mut Mesh, look: Look, w: f64) {
    foot(m, w);
    body(m, look, w, [FOOT, TOP[0]]);
    solid(m, w, TOP[1]);
}

/// Behind one door, or two from 70 wide on.
pub fn base(m: &mut Mesh, look: Look, wide: f64) {
    let w = wide / 2.0;
    unit(m, look, w);
    doors(m, look, w, [FOOT, TOP[0]]);
    worktop(m, w);
}

fn doors(m: &mut Mesh, look: Look, w: f64, z: [f64; 2]) {
    let bar = [z[1] - 24.0, z[1] - 5.0];
    if w > 35.0 {
        front(m, look, [-w, 0.0], z, Bar::East(bar[0], bar[1]));
        front(m, look, [0.0, w], z, Bar::West(bar[0], bar[1]));
    } else {
        front(m, look, [-w, w], z, Bar::West(bar[0], bar[1]));
    }
}

pub fn drawers(m: &mut Mesh, look: Look, wide: f64) {
    let w = wide / 2.0;
    unit(m, look, w);
    for z in [[FOOT, 38.0], [38.0, 66.0], [66.0, TOP[0]]] {
        front(m, look, [-w, w], z, Bar::Top);
    }
    worktop(m, w);
}

/// In the corner of two walls, at its back and at its west side: the line goes on along the first
/// at its east side, and along the other, turned a quarter, in front of it.
pub fn corner(m: &mut Mesh, look: Look) {
    // Its two arms: the back one, and the one that comes to the front.
    let (w, arm) = (45.0, 15.0);
    let (x, y) = (arm - 3.5, 3.5 - arm);
    for [low, high] in [[[-w, -7.0, 0.0], [w, w, FOOT]], [[-w, -w, 0.0], [7.0, -7.0, FOOT]]] {
        m.cube_but(Mat::Shadow, low, high, NORTH | UNDER | OVER);
    }
    m.cube_but(look.front, [-w, y, FOOT], [w, w, TOP[0]], NORTH | SOUTH | UNDER);
    m.cube_but(look.front, [-w, -w, FOOT], [x, y, TOP[0]], NORTH | EAST | UNDER);
    m.quad(Mat::Shadow, [[x, y, FOOT], [w, y, FOOT], [w, y, TOP[0]], [x, y, TOP[0]]], [0.0, -1.0, 0.0]);
    m.quad(Mat::Shadow, [[x, -w, FOOT], [x, y, FOOT], [x, y, TOP[0]], [x, -w, TOP[0]]], [1.0, 0.0, 0.0]);
    front_at(m, look, y - 2.0, [x + 2.2, w], [FOOT, TOP[0]], Bar::East(62.0, 81.0));
    // The other leaf of the same door, turned a quarter to the left.
    let mut leaf = Mesh::default();
    leaf.bevel(look.front, [0.2, 0.0, FOOT + 0.2], [w + y - 0.2, 2.0, TOP[0] - 0.2], 0.4);
    m.with(&leaf, [x + 2.0, -w, 0.0], 90.0);
    m.cube_but(Mat::Stone, [-w, -arm, TOP[0]], [w, w, TOP[1]], NORTH);
    m.cube_but(Mat::Stone, [-w, -w, TOP[0]], [arm, -arm, TOP[1]], NORTH);
    m.bump([-w, -arm, 0.0], [w, w, TOP[1]]);
    m.bump([-w, -w, 0.0], [arm, -arm, TOP[1]]);
}

/// A mixer tap standing at a point, its spout towards the front.
pub fn tap(m: &mut Mesh, mat: Mat, [x, y, z]: [f64; 3], high: f64, out: f64) {
    m.lathe(mat, [x, y], &[(2.6, z), (2.6, z + 1.0), (1.9, z + 1.6), (1.9, z + 6.0), (0.0, z + 6.4)], 10);
    let r = out * 0.5;
    let mut way = vec![[x, y, z + 5.0], [x, y, z + high - r]];
    for k in 1..=6 {
        let (s, c) = (k as f64 * 30f64.to_radians()).sin_cos();
        way.push([x, y - r + r * c, z + high - r + r * s]);
    }
    way.push([x, y - out, z + high - r - 2.5]);
    m.rod(mat, &way, 1.1, 8);
    m.rod(mat, &[[x + 1.8, y, z + 4.0], [x + 6.5, y - 0.5, z + 6.8]], 0.55, 6);
}

/// A flat top of stone or ceramic with a basin let into it: the hole, and how deep it is.
pub fn basin(m: &mut Mesh, [top, inside]: [Mat; 2], [low, high]: [[f64; 3]; 2], hole: [[f64; 2]; 2], deep: f64) {
    let [[x0, y0], [x1, y1]] = hole;
    m.cube_but(top, low, [high[0], y0, high[2]], NORTH);
    m.cube_but(top, [low[0], y1, low[2]], high, SOUTH | NORTH);
    m.cube_but(top, [low[0], y0, low[2]], [x0, y1, high[2]], SOUTH | NORTH | EAST);
    m.cube_but(top, [x1, y0, low[2]], [high[0], y1, high[2]], SOUTH | NORTH | WEST);
    let z = high[2] + 0.15;
    m.hollow(inside, [x0, y0, z - deep], [x1, y1, z], OVER);
    for [a, b] in [
        [[x0 - 1.0, y0 - 1.0], [x1 + 1.0, y0]],
        [[x0 - 1.0, y1], [x1 + 1.0, y1 + 1.0]],
        [[x0 - 1.0, y0], [x0, y1]],
        [[x1, y0], [x1 + 1.0, y1]],
    ] {
        m.quad(inside, [[a[0], a[1], z], [b[0], a[1], z], [b[0], b[1], z], [a[0], b[1], z]], [0.0, 0.0, 1.0]);
    }
    m.lathe(Mat::Chrome, [(x0 + x1) * 0.5, (y0 + y1) * 0.5], &[(2.8, z - deep + 0.2), (0.0, z - deep + 0.3)], 10);
}

pub fn sink(m: &mut Mesh, look: Look) {
    let w = 40.0;
    unit(m, look, w);
    doors(m, look, w, [FOOT, TOP[0]]);
    basin(m, [Mat::Stone, Mat::Steel], [[-w, -D, TOP[0]], [w, D, TOP[1]]], [[-32.0, -21.0], [10.0, 17.0]], 17.0);
    // Where things dry.
    for k in 0..6 {
        let x = 15.0 + k as f64 * 3.6;
        m.cube_but(Mat::Steel, [x, -19.0, TOP[1]], [x + 1.2, 15.0, TOP[1] + 0.3], UNDER);
    }
    tap(m, Mat::Chrome, [-11.0, 23.0, TOP[1]], 30.0, 18.0);
}

pub fn hob(m: &mut Mesh, look: Look) {
    let w = 30.0;
    unit(m, look, w);
    worktop(m, w);
    m.cube_but(Mat::BlackGlass, [-28.0, -25.0, TOP[1]], [28.0, 25.0, TOP[1] + 0.5], UNDER);
    for (x, y, r) in [(-14.0, -11.0, 8.0), (14.0, -11.0, 10.0), (-14.0, 12.0, 10.0), (14.0, 12.0, 8.0)] {
        m.lathe(Mat::Grey, [x, y], &[(r, TOP[1] + 0.6), (r - 0.7, TOP[1] + 0.6)], 18);
        m.lathe(Mat::Grey, [x, y], &[(r * 0.5, TOP[1] + 0.6), (r * 0.5 - 0.5, TOP[1] + 0.6)], 12);
    }
    let y = FRONT[0];
    front(m, look, [-w, w], [FOOT, 22.0], Bar::Top);
    m.bevel(Mat::Steel, [-29.8, y, 74.2], [29.8, FRONT[1], 85.8], 0.4);
    for x in [-23.0, -15.0, 15.0, 23.0] {
        m.rod(Mat::PotBlack, &[[x, y + 0.5, 80.0], [x, y - 1.5, 80.0]], 2.2, 12);
    }
    m.cube_but(Mat::BlackGlass, [-8.0, y - 0.2, 77.0], [8.0, y, 83.0], NORTH);
    m.bevel(Mat::Steel, [-29.8, y, 22.4], [29.8, FRONT[1], 73.8], 0.4);
    m.cube_but(Mat::BlackGlass, [-26.0, y - 0.3, 27.0], [26.0, y, 64.0], NORTH);
    m.rod(Mat::Chrome, &[[-24.0, y - 1.4, 69.0], [24.0, y - 1.4, 69.0]], 0.8, 8);
    for x in [-21.0, 21.0] {
        m.rod(Mat::Chrome, &[[x, y - 1.4, 69.0], [x, y + 0.3, 69.0]], 0.5, 5);
    }
}

pub fn tall(m: &mut Mesh, look: Look) {
    let (w, high) = (30.0, 210.0);
    foot(m, w);
    body(m, look, w, [FOOT, high]);
    front(m, look, [-w, w], [FOOT, 90.0], Bar::West(66.0, 85.0));
    front(m, look, [-w, w], [90.0, high], Bar::West(95.0, 114.0));
    solid(m, w, high);
}

/// On a wall: its back there, its middle where it hangs.
pub fn wall(m: &mut Mesh, look: Look, wide: f64) {
    let (w, high) = (wide / 2.0, 35.0);
    m.cube_but(look.front, [-w, -32.5, -high], [w, 0.0, high], NORTH | SOUTH);
    m.quad(Mat::Shadow, [[-w, -32.5, -high], [w, -32.5, -high], [w, -32.5, high], [-w, -32.5, high]], [0.0, -1.0, 0.0]);
    let bar = [-high + 4.0, -high + 20.0];
    if w > 35.0 {
        front_at(m, look, -34.5, [-w, 0.0], [-high, high], Bar::East(bar[0], bar[1]));
        front_at(m, look, -34.5, [0.0, w], [-high, high], Bar::West(bar[0], bar[1]));
    } else {
        front_at(m, look, -34.5, [-w, w], [-high, high], Bar::West(bar[0], bar[1]));
    }
    m.bump([-w, -36.0, -high], [w, 0.0, high]);
}

pub fn hood(m: &mut Mesh) {
    m.cube_but(Mat::Steel, [-30.0, -48.0, -40.0], [30.0, 0.0, -35.0], NORTH | OVER | UNDER);
    m.quad(Mat::Grey, [[-30.0, -48.0, -40.0], [30.0, -48.0, -40.0], [30.0, 0.0, -40.0], [-30.0, 0.0, -40.0]], [0.0, 0.0, -1.0]);
    for x in [-18.0, 18.0] {
        m.lathe(Mat::Light, [x, -38.0], &[(0.0, -40.2), (3.0, -40.1)], 10);
    }
    let (low, high) = ([[-30.0, -48.0], [30.0, 0.0]], [[-14.0, -27.0], [14.0, 0.0]]);
    let (z0, z1) = (-35.0, -16.0);
    let p = |c: [[f64; 2]; 2], i: usize, j: usize, z: f64| [c[i][0], c[j][1], z];
    m.quad(Mat::Steel, [p(low, 0, 0, z0), p(low, 1, 0, z0), p(high, 1, 0, z1), p(high, 0, 0, z1)], [0.0, -z1 + z0, 21.0].map(|v: f64| v));
    m.quad(Mat::Steel, [p(low, 0, 1, z0), p(low, 0, 0, z0), p(high, 0, 0, z1), p(high, 0, 1, z1)], [-19.0, 0.0, 16.0]);
    m.quad(Mat::Steel, [p(low, 1, 1, z0), p(low, 1, 0, z0), p(high, 1, 0, z1), p(high, 1, 1, z1)], [19.0, 0.0, 16.0]);
    m.cube_but(Mat::Steel, [-14.0, -27.0, z1], [14.0, 0.0, 40.0], NORTH | UNDER);
    for (k, x) in [-6.0, -2.0, 2.0, 6.0].into_iter().enumerate() {
        m.rod(if k == 0 { Mat::Light } else { Mat::PotBlack }, &[[x, -47.9, -37.5], [x, -48.3, -37.5]], 0.8, 6);
    }
    m.bump([-30.0, -48.0, -40.0], [30.0, 0.0, 40.0]);
}

/// Two sides to work and to sit at: the worktop goes over the stools at its back.
pub fn island(m: &mut Mesh, look: Look) {
    let (w, d) = (80.0, 45.0);
    m.cube_but(Mat::Shadow, [-w + 6.0, -d + 8.0, 0.0], [w - 6.0, 10.0, FOOT], UNDER | OVER);
    m.cube_but(look.front, [-w + 2.0, -d + 3.5, FOOT], [w - 2.0, 15.0, TOP[0]], SOUTH | OVER);
    m.quad(Mat::Shadow, [[-w + 2.0, -d + 3.5, FOOT], [w - 2.0, -d + 3.5, FOOT], [w - 2.0, -d + 3.5, TOP[0]], [-w + 2.0, -d + 3.5, TOP[0]]], [0.0, -1.0, 0.0]);
    let y = -d + 1.5;
    for z in [[FOOT, 38.0], [38.0, 66.0], [66.0, TOP[0]]] {
        front_at(m, look, y, [-78.0, -18.0], z, Bar::Top);
    }
    front_at(m, look, y, [-18.0, 30.0], [FOOT, TOP[0]], Bar::East(62.0, 81.0));
    front_at(m, look, y, [30.0, 78.0], [FOOT, TOP[0]], Bar::West(62.0, 81.0));
    m.cube(Mat::Stone, [-w, -d, TOP[0]], [w, d, TOP[1]]);
    m.bump([-w, -d, 0.0], [w, 15.0, TOP[1]]);
    m.bump([-w, 15.0, 80.0], [w, d, TOP[1]]);
}

pub fn dishwasher(m: &mut Mesh) {
    let w = 30.0;
    unit(m, PALE, w);
    worktop(m, w);
    let y = FRONT[0];
    m.bevel(Mat::Steel, [-29.8, y, 10.2], [29.8, FRONT[1], 74.0], 0.4);
    m.bevel(Mat::Steel, [-29.8, y, 74.4], [29.8, FRONT[1], 85.8], 0.4);
    m.cube_but(Mat::BlackGlass, [-27.0, y - 0.2, 77.0], [27.0, y, 83.5], NORTH);
    m.cube_but(Mat::Light, [12.0, y - 0.3, 79.5], [18.0, y, 81.5], NORTH);
    m.rod(Mat::Chrome, &[[-24.0, y - 1.4, 69.0], [24.0, y - 1.4, 69.0]], 0.8, 8);
    for x in [-21.0, 21.0] {
        m.rod(Mat::Chrome, &[[x, y - 1.4, 69.0], [x, y + 0.3, 69.0]], 0.5, 5);
    }
}

pub fn washer(m: &mut Mesh) {
    let (w, high) = (30.0, 86.0);
    m.bevel(Mat::White, [-w, -27.0, 1.0], [w, D, high], 1.2);
    m.cube_but(Mat::Shadow, [-w + 2.0, -25.0, 0.0], [w - 2.0, 28.0, 1.0], UNDER | OVER);
    let y = -27.0;
    m.cube_but(Mat::Grey, [-28.5, y - 0.3, 71.0], [28.5, y, 83.5], NORTH);
    m.cube_but(Mat::White, [-26.0, y - 0.6, 73.5], [-10.0, y, 81.0], NORTH);
    m.cube_but(Mat::BlackGlass, [6.0, y - 0.5, 74.0], [24.0, y, 80.5], NORTH);
    m.rod(Mat::Chrome, &[[-2.0, y, 77.2], [-2.0, y - 2.4, 77.2]], 3.4, 14);
    m.rod(Mat::Chrome, &[[0.0, y + 0.5, 40.0], [0.0, y - 1.6, 40.0]], 19.0, 24);
    m.rod(Mat::PotBlack, &[[0.0, y, 40.0], [0.0, y - 1.9, 40.0]], 16.0, 24);
    m.rod(Mat::BlackGlass, &[[0.0, y, 40.0], [0.0, y - 2.6, 40.0]], 13.5, 20);
    m.cube_but(Mat::Chrome, [15.0, y - 2.8, 36.0], [19.0, y - 1.0, 44.0], NORTH);
    m.cube_but(Mat::Grey, [18.0, y - 0.3, 5.0], [27.0, y, 12.0], NORTH);
    solid(m, w, high);
}

/// The fridge: half its width, and the heights of its shelves, seen once it is open.
pub const FRIDGE: [f64; 3] = [35.0, 34.0, 190.0];
pub const SHELVES: [f64; 4] = [78.0, 106.0, 132.0, 158.0];
/// What is inside of it, from corner to corner.
pub const INSIDE: [[f64; 3]; 2] = [[-31.0, -25.0, 76.0], [31.0, 29.0, 185.0]];
/// What its door turns around, and its two heights.
pub const HINGE: [f64; 2] = [35.0, -28.6];
const DOOR: [f64; 2] = [72.0, 188.0];

/// `open`: without its door, which is then [`fridge_door`].
pub fn fridge(m: &mut Mesh, open: bool) {
    let [w, d, high] = FRIDGE;
    let y = HINGE[1];
    m.cube_but(Mat::Shadow, [-w + 2.0, y + 2.0, 0.0], [w - 2.0, d - 2.0, 4.0], UNDER | OVER);
    m.cube_but(Mat::Steel, [-w, y, 4.0], [w, d, high], SOUTH);
    // The freezer below.
    m.bevel(Mat::Steel, [-w, y - 5.4, 5.0], [w, y - 0.2, DOOR[0] - 1.0], 0.8);
    handle(m, [-w + 4.5, y - 5.4], [34.0, 66.0]);
    if open {
        let [low, top] = INSIDE;
        m.hollow(Mat::White, low, top, SOUTH);
        // Its rim, and what is over the freezer.
        for [a, b] in [
            [[-w, DOOR[0] - 1.0], [low[0], high]],
            [[top[0], DOOR[0] - 1.0], [w, high]],
            [[low[0], DOOR[0] - 1.0], [top[0], low[2]]],
            [[low[0], top[2]], [top[0], high]],
        ] {
            m.quad(Mat::White, [[a[0], y, a[1]], [b[0], y, a[1]], [b[0], y, b[1]], [a[0], y, b[1]]], [0.0, -1.0, 0.0]);
        }
        m.cube_but(Mat::White, [low[0], y, low[2]], [top[0], low[1], low[2]], NORTH | SOUTH | WEST | EAST | UNDER);
        m.hollow(Mat::White, [low[0], y, low[2]], [top[0], low[1], top[2]], SOUTH | NORTH);
        for z in &SHELVES[1..] {
            m.cube_but(Mat::Frost, [low[0], low[1] + 2.0, z - 1.0], [top[0], top[1], *z], WEST | EAST | NORTH);
        }
        // The drawer at the bottom holds nothing of its own.
        m.cube_but(Mat::Light, [-12.0, top[1] - 0.6, 176.0], [12.0, top[1], 180.0], NORTH);
    } else {
        m.with(&fridge_door(), [HINGE[0], HINGE[1], 0.0], 0.0);
    }
    m.bump([-w, -d, 0.0], [w, d, high]);
}

fn handle(m: &mut Mesh, [x, y]: [f64; 2], [low, high]: [f64; 2]) {
    m.rod(Mat::Chrome, &[[x, y - 2.0, low], [x, y - 2.0, high]], 0.9, 8);
    for z in [low + 3.0, high - 3.0] {
        m.rod(Mat::Chrome, &[[x, y - 2.0, z], [x, y + 0.3, z]], 0.6, 5);
    }
}

/// Shut, around its hinge. It opens to the left.
pub fn fridge_door() -> Mesh {
    let mut m = Mesh::default();
    let wide = FRIDGE[0] * 2.0;
    m.bevel(Mat::Steel, [-wide, -5.4, DOOR[0]], [0.0, -0.2, DOOR[1]], 0.8);
    handle(&mut m, [-wide + 4.5, -5.4], [80.0, 128.0]);
    m.cube_but(Mat::Grey, [-wide * 0.5 - 7.0, -5.5, 168.0], [-wide * 0.5 + 7.0, -5.3, 176.0], NORTH);
    // What shows once it is open: its lining, and three shelves for bottles.
    m.cube_but(Mat::White, [-wide + 5.0, -0.2, DOOR[0] + 5.0], [-5.0, 0.0, DOOR[1] - 5.0], SOUTH);
    m
}

/// The shelves of the door and what stands there: they are inside of the body as long as it is shut.
pub fn door_shelves(m: &mut Mesh) {
    let wide = FRIDGE[0] * 2.0;
    for z in [84.0, 120.0, 152.0] {
        let (low, high) = ([-wide + 8.0, 0.0, z], [-8.0, 9.0, z + 7.0]);
        m.cube_but(Mat::Frost, low, [high[0], high[1], z + 1.0], SOUTH);
        m.cube_but(Mat::Frost, [low[0], 8.2, z + 1.0], high, UNDER);
        for x in [low[0], high[0] - 0.8] {
            m.cube_but(Mat::Frost, [x, 0.0, z + 1.0], [x + 0.8, 8.2, z + 7.0], SOUTH | NORTH | UNDER);
        }
    }
}

/// A mixer tap alone, to put on a worktop.
pub fn lone_tap(m: &mut Mesh) {
    tap(m, Mat::Chrome, [0.0, 9.0, 0.0], 30.0, 18.0);
}

/// A bowl of fruit, for the worktop.
pub fn fruit(m: &mut Mesh) {
    m.rings(Mat::PotWhite, &[ring(0.0, 0.0, 0.0), ring(6.0, 6.0, 0.0), ring(7.0, 7.0, 1.0), ring(14.0, 14.0, 8.0), ring(13.2, 13.2, 8.0), ring(6.0, 6.0, 2.0), ring(0.0, 0.0, 2.0)], 2.0, 18);
    for (mat, x, y, z) in [(Mat::Red, -5.0, -3.0, 7.0), (Mat::Orange, 4.0, -5.0, 7.2), (Mat::Yellow, 5.0, 4.0, 7.0), (Mat::LeafLight, -4.0, 5.0, 7.4), (Mat::Red, 0.0, 0.0, 11.5)] {
        ball(m, mat, [x, y, z], 3.8);
    }
}

pub fn ball(m: &mut Mesh, mat: Mat, [x, y, z]: [f64; 3], r: f64) {
    let outline: Vec<(f64, f64)> = (0..=6).map(|k| {
        let (s, c) = (std::f64::consts::PI * k as f64 / 6.0).sin_cos();
        (if k % 6 == 0 { 0.0 } else { r * s }, z - r * c)
    }).collect();
    m.lathe(mat, [x, y], &outline, 10);
}
