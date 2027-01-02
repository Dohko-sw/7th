//! Plants in their pots: each leaf bends as its own weight would have it, none twice the same.

use super::mesh::{Mesh, P3, add, ring};
use super::paint::Mat;
use crate::finish::chance;

/// How wide a leaf is along it.
const HEART: [f64; 5] = [0.0, 0.92, 1.0, 0.62, 0.0];
const OVAL: [f64; 4] = [0.0, 0.95, 0.85, 0.0];
const SMALL: [f64; 3] = [0.0, 1.0, 0.0];
const BLADE: [f64; 5] = [0.8, 1.0, 0.92, 0.6, 0.0];
const SWORD: [f64; 4] = [1.0, 0.85, 0.5, 0.0];
/// Turned by this much, each leaf is clear of those under it.
const ROUND: f64 = 137.5;

/// From -1 to 1, the same each time.
fn any(k: usize, seed: u32) -> f64 {
    f64::from(chance(k as i32, 5, seed)) * 2.0 - 1.0
}

fn way(turn: f64, up: f64) -> P3 {
    let (s, c) = turn.to_radians().sin_cos();
    let (z, flat) = up.to_radians().sin_cos();
    [s * flat, -c * flat, z]
}

fn on(from: P3, turn: f64, up: f64, far: f64) -> P3 {
    add(from, way(turn, up).map(|v| v * far))
}

/// A pot and its earth; where that is.
fn pot(m: &mut Mesh, mat: Mat, r: f64, high: f64) -> f64 {
    m.lathe(mat, [0.0, 0.0], &[(r * 0.74, 0.0), (r, high - 3.0), (r, high), (r * 0.9, high), (r * 0.88, high * 0.86)], 20);
    earth(m, r * 0.89, high * 0.88);
    m.bump([-r * 0.8, -r * 0.8, 0.0], [r * 0.8, r * 0.8, high]);
    high * 0.88
}

fn earth(m: &mut Mesh, r: f64, z: f64) {
    m.lathe(Mat::Soil, [0.0, 0.0], &[(r, z), (0.0, z + 1.0)], 12);
}

fn green(k: usize) -> Mat {
    [Mat::Leaf, Mat::LeafDark, Mat::Leaf, Mat::LeafLight, Mat::LeafDark][k % 5]
}

pub fn monstera(m: &mut Mesh) {
    let z = pot(m, Mat::PotWhite, 19.0, 34.0);
    for k in 0..15 {
        let (turn, part) = (k as f64 * ROUND, k as f64 / 14.0);
        let up = 48.0 + 34.0 * part + any(k, 1) * 5.0;
        let long = 44.0 + 42.0 * part + any(k, 2) * 6.0;
        let foot = on([0.0, 0.0, z], turn, 0.0, 4.0 - 2.0 * part);
        let (mid, end) = (on(foot, turn, up + 8.0, long * 0.55), on(foot, turn, up - 4.0, long));
        m.rod(Mat::Stem, &[foot, mid, end], 0.8, 5);
        let wide = 30.0 - 8.0 * part;
        m.leaf(green(k + 1), end, [turn + any(k, 3) * 20.0, 14.0 - 20.0 * (1.0 - part), 58.0], wide * 1.12, wide, &HEART);
    }
}

pub fn palm(m: &mut Mesh) {
    let z = pot(m, Mat::Wicker, 22.0, 36.0);
    for k in 0..9 {
        let turn = k as f64 * ROUND;
        let (up, bend) = (88.0 - (k % 4) as f64 * 4.0, 40.0 + any(k, 11) * 8.0);
        let long = 176.0 - (k % 3) as f64 * 24.0;
        let foot = on([0.0, 0.0, z], turn, 0.0, 5.0);
        // The rib, bending more and more.
        const N: usize = 9;
        let mut rib = vec![foot];
        let mut ups = Vec::new();
        for i in 0..N {
            let t = (i as f64 + 0.5) / N as f64;
            let now = up - bend * 1.5 * t * t;
            ups.push(now);
            rib.push(on(rib[i], turn, now, long / N as f64));
        }
        m.rod(Mat::Stem, &rib, 0.9, 4);
        for i in 4..=N {
            let part = (i - 4) as f64 / (N - 4) as f64;
            let long = 46.0 * (1.0 - (part - 0.35).abs() * 0.9);
            for (half, side) in [(0.0, 62.0), (0.5, -62.0)] {
                let at = if i == N { rib[i] } else { add(rib[i].map(|v| v * (1.0 - half)), rib[i + 1].map(|v| v * half)) };
                let lean = side * (1.0 - 0.55 * part);
                m.leaf(green(k + i), at, [turn + lean, ups[i.min(N - 1)] * 0.35 - 2.0, 46.0], long, 7.0, &SMALL);
            }
        }
    }
}

pub fn snake(m: &mut Mesh) {
    let z = pot(m, Mat::PotBlack, 16.0, 26.0);
    for k in 0..13 {
        let turn = k as f64 * ROUND;
        let out = 2.0 + 8.0 * (k as f64 / 13.0);
        let foot = on([0.0, 0.0, z], turn, 0.0, out);
        let (up, long) = (87.0 - out * 0.9, 62.0 - out * 2.6 + any(k, 21) * 8.0);
        // Its pale edge is a wider leaf behind it, on both sides.
        m.leaf(Mat::LeafEdge, foot, [turn, up, 6.0], long, 7.0, &BLADE);
        for side in [-0.35, 0.35] {
            m.leaf(Mat::LeafDark, on(foot, turn, up - 90.0, side), [turn, up, 6.0], long * 0.97, 5.0, &BLADE);
        }
    }
}

pub fn cactus(m: &mut Mesh) {
    let z = pot(m, Mat::Terracotta, 17.0, 26.0);
    let column = |m: &mut Mesh, [x, y]: [f64; 2], low: f64, high: f64, r: f64| {
        m.lathe(Mat::Cactus, [x, y], &[(r * 0.8, low), (r, low + 6.0), (r, high - r), (r * 0.8, high - r * 0.45), (r * 0.45, high - r * 0.12), (0.0, high)], 12);
    };
    column(m, [0.0, 0.0], z, 122.0, 7.5);
    for (turn, from, to, far) in [(80.0, 58.0, 98.0, 16.0), (-95.0, 74.0, 108.0, 15.0)] {
        let at = on([0.0, 0.0, 0.0], turn, 0.0, far);
        m.rod(Mat::Cactus, &[[0.0, 0.0, from], [at[0] * 0.8, at[1] * 0.8, from + 1.0], [at[0], at[1], from + 6.0], [at[0], at[1], from + 10.0]], 4.6, 10);
        column(m, [at[0], at[1]], from + 7.0, to, 5.0);
    }
    for k in 0..3 {
        let turn = k as f64 * 120.0;
        m.leaf(Mat::Pink, [0.0, 0.0, 121.0], [turn, 50.0, 30.0], 6.0, 4.0, &SMALL);
    }
}

pub fn ficus(m: &mut Mesh) {
    let z = pot(m, Mat::PotWhite, 20.0, 36.0);
    // Three stems twined, and a crown.
    for k in 0..3 {
        let way: Vec<P3> = (0..8).map(|i| {
            let t = i as f64 / 7.0;
            let (s, c) = (t * 7.0 + k as f64 * 2.094).sin_cos();
            [s * 2.8, c * 2.8, z + t * 78.0]
        }).collect();
        m.rod(Mat::Bark, &way, 1.7, 6);
    }
    let middle = [0.0, 0.0, 142.0];
    for k in 0..11 {
        m.rod(Mat::Bark, &[[0.0, 0.0, z + 74.0], on(middle, k as f64 * ROUND, 60.0 - k as f64 * 9.0, 28.0)], 0.7, 4);
    }
    for k in 0..130 {
        let t = (k as f64 + 0.5) / 130.0;
        let (turn, up) = (k as f64 * ROUND, (1.0 - 1.85 * t).asin().to_degrees());
        let at = on(middle, turn, up, 27.0 + any(k, 31) * 8.0);
        m.leaf(green(k), [at[0], at[1], middle[2] + (at[2] - middle[2]) * 1.25], [turn + any(k, 32) * 30.0, up * 0.5 - 8.0, 45.0], 15.0, 7.5, &SMALL);
    }
}

/// From the ceiling.
pub fn hanging(m: &mut Mesh) {
    m.lathe(Mat::Brass, [0.0, 0.0], &[(0.0, -2.2), (2.5, -2.0), (3.0, 0.0)], 10);
    for k in 0..3 {
        let p = on([0.0, 0.0, -44.0], k as f64 * 120.0, 0.0, 12.5);
        m.rod(Mat::Bread, &[[0.0, 0.0, -2.0], p], 0.35, 4);
    }
    m.lathe(Mat::PotWhite, [0.0, 0.0], &[(0.0, -58.0), (7.0, -57.0), (12.5, -50.0), (13.5, -43.0), (12.4, -43.0), (11.8, -46.0)], 18);
    earth(m, 12.0, -46.0);
    for k in 0..13 {
        let turn = k as f64 * ROUND;
        let long = 26.0 + any(k, 41) * 14.0 + (k % 3) as f64 * 8.0;
        let over = on([0.0, 0.0, -42.0], turn, 0.0, 14.0);
        let way = [on([0.0, 0.0, -45.0], turn, 0.0, 7.0), over, on([over[0], over[1], -48.0], turn, 0.0, 3.0), on([over[0], over[1], -43.0 - long], turn, 0.0, 3.5)];
        m.rod(Mat::Stem, &way, 0.3, 3);
        let n = (long / 7.0) as usize;
        for i in 0..=n {
            let z = -46.0 - long * i as f64 / n as f64;
            let at = [way[3][0], way[3][1], z.max(way[3][2])];
            m.leaf(green(k + i), at, [turn + if i % 2 == 0 { 70.0 } else { -70.0 }, -10.0, 50.0], 8.5, 6.0, &OVAL);
        }
    }
    for k in 0..12 {
        let turn = k as f64 * ROUND;
        m.leaf(green(k), on([0.0, 0.0, -45.0], turn, 0.0, 3.0), [turn, 62.0, 90.0], 15.0, 7.0, &OVAL);
    }
}

pub fn small(m: &mut Mesh) {
    let z = pot(m, Mat::Terracotta, 8.0, 12.0);
    for k in 0..22 {
        let (turn, part) = (k as f64 * ROUND, k as f64 / 21.0);
        let foot = on([0.0, 0.0, z], turn, 0.0, 2.0);
        let end = on(foot, turn, 40.0 + 45.0 * part, 7.0 + 6.0 * part);
        m.rod(Mat::Stem, &[foot, end], 0.25, 3);
        m.leaf(green(k), end, [turn, 24.0, 70.0], 7.5, 6.0, &OVAL);
    }
}

pub fn small_cactus(m: &mut Mesh) {
    let z = pot(m, Mat::PotWhite, 7.0, 9.0);
    m.lathe(Mat::Cactus, [0.0, 0.0], &[(4.4, z), (6.0, z + 4.0), (6.0, z + 7.0), (4.4, z + 10.5), (2.0, z + 12.0), (0.0, z + 12.2)], 12);
    for k in 0..5 {
        m.leaf(Mat::Pink, [0.0, 0.0, z + 12.0], [k as f64 * 72.0, 45.0, 40.0], 3.4, 2.6, &SMALL);
    }
}

pub fn aloe(m: &mut Mesh) {
    let z = pot(m, Mat::PotBlack, 9.0, 12.0);
    for k in 0..16 {
        let (turn, part) = (k as f64 * ROUND, k as f64 / 15.0);
        m.leaf(if k % 3 == 0 { Mat::LeafLight } else { Mat::Leaf }, on([0.0, 0.0, z], turn, 0.0, 2.5 - part), [turn, 36.0 + 46.0 * part, -14.0], 17.0 + 3.0 * part, 3.8, &SWORD);
    }
}

pub fn herbs(m: &mut Mesh) {
    m.cube_but(Mat::Oak, [-22.0, -7.0, 0.0], [22.0, 7.0, 10.0], 0);
    m.quad(Mat::Soil, [[-21.0, -6.0, 10.1], [21.0, -6.0, 10.1], [21.0, 6.0, 10.1], [-21.0, 6.0, 10.1]], [0.0, 0.0, 1.0]);
    for (p, x) in [-14.0, 0.0, 14.0].into_iter().enumerate() {
        for k in 0..14 {
            let (turn, part) = (k as f64 * ROUND, k as f64 / 13.0);
            let foot = [x, 0.0, 10.0];
            let end = on(foot, turn, 50.0 + 38.0 * part, 7.0 + 6.0 * part);
            m.rod(Mat::Stem, &[foot, end], 0.2, 3);
            let (mat, long, wide) = [(Mat::LeafLight, 5.5, 4.4), (Mat::LeafDark, 6.0, 1.8), (Mat::Leaf, 5.0, 3.6)][p];
            m.leaf(mat, end, [turn, 20.0, 60.0], long, wide, &SMALL);
            m.leaf(mat, on(foot, turn, 50.0 + 38.0 * part, 5.0), [turn + 90.0, 20.0, 50.0], long, wide, &SMALL);
        }
    }
}

pub fn flowers(m: &mut Mesh) {
    m.rings(Mat::Frost, &[ring(0.0, 0.0, 0.0), ring(5.0, 5.0, 0.2), ring(7.5, 7.5, 7.0), ring(6.0, 6.0, 16.0), ring(4.0, 4.0, 21.0), ring(5.0, 5.0, 24.0), ring(4.4, 4.4, 24.0), ring(3.4, 3.4, 20.0)], 2.0, 16);
    for k in 0..11 {
        let (turn, part) = (k as f64 * ROUND, k as f64 / 10.0);
        let foot = [0.0, 0.0, 19.0];
        let (up, long) = (54.0 + 34.0 * part, 19.0 + 6.0 * part);
        let head = on(foot, turn, up, long);
        m.rod(Mat::Stem, &[foot, head], 0.3, 4);
        m.leaf(green(k), on(foot, turn, up, long * 0.45), [turn + 60.0, 30.0, 60.0], 8.0, 3.0, &SMALL);
        let petal = [Mat::Pink, Mat::Milk, Mat::Red, Mat::Yellow][k % 4];
        for p in 0..7 {
            m.leaf(petal, head, [p as f64 * 51.4, 32.0, 50.0], 4.2, 3.0, &SMALL);
        }
        m.lathe(if k % 4 == 3 { Mat::Bark } else { Mat::Yellow }, [head[0], head[1]], &[(1.2, head[2]), (1.0, head[2] + 0.8), (0.0, head[2] + 1.1)], 6);
    }
}

pub fn planter(m: &mut Mesh) {
    let (w, d, high) = (50.0, 15.0, 34.0);
    for (low, top) in [
        ([-w, -d, 2.0], [w, -d + 2.0, high]),
        ([-w, d - 2.0, 2.0], [w, d, high]),
        ([-w, -d + 2.0, 2.0], [-w + 2.0, d - 2.0, high]),
        ([w - 2.0, -d + 2.0, 2.0], [w, d - 2.0, high]),
    ] {
        m.cube(Mat::Walnut, low, top);
    }
    m.cube(Mat::PotBlack, [-w + 4.0, -d + 3.0, 0.0], [w - 4.0, d - 3.0, 2.0]);
    let z = high - 4.0;
    m.quad(Mat::Soil, [[-w, -d, z], [w, -d, z], [w, d, z], [-w, d, z]].map(|p| [p[0] * 0.96, p[1] * 0.87, z]), [0.0, 0.0, 1.0]);
    for p in 0..7 {
        let x = -42.0 + p as f64 * 14.0;
        for k in 0..7 {
            let turn = k as f64 * ROUND + p as f64 * 31.0;
            let foot = [x, any(k + p * 9, 51) * 6.0, z];
            if p % 2 == 0 {
                m.leaf(green(k + p), foot, [turn, 72.0, 60.0], 30.0 + any(k, 52) * 6.0, 4.4, &SWORD);
            } else {
                let head = on(foot, turn, 76.0, 27.0 + any(k + p, 53) * 5.0);
                m.rod(Mat::Stem, &[foot, head], 0.3, 3);
                for q in 0..5 {
                    m.leaf(if p == 3 { Mat::Yellow } else { Mat::Pink }, head, [q as f64 * 72.0, 30.0, 50.0], 4.4, 3.2, &SMALL);
                }
                m.leaf(green(k), foot, [turn + 40.0, 60.0, 50.0], 16.0, 5.0, &SMALL);
            }
        }
    }
    m.bump([-w, -d, 0.0], [w, d, high]);
}

pub fn bamboo(m: &mut Mesh) {
    let z = pot(m, Mat::PotBlack, 18.0, 32.0);
    for k in 0..8 {
        let turn = k as f64 * ROUND;
        let high = 150.0 - (k % 4) as f64 * 16.0;
        let lean = 88.0 - (k % 3) as f64 * 1.5;
        let foot = on([0.0, 0.0, z], turn, 0.0, 3.0 + k as f64 * 1.1);
        m.rod(Mat::LeafLight, &[foot, on(foot, turn, lean, high)], 1.1, 6);
        for i in 1..6 {
            let at = on(foot, turn, lean, high * i as f64 / 6.0);
            m.lathe(Mat::LeafEdge, [at[0], at[1]], &[(1.1, at[2] - 0.5), (1.45, at[2]), (1.1, at[2] + 0.5)], 6);
        }
        for i in 0..11 {
            let part = 0.42 + 0.58 * i as f64 / 10.0;
            let at = on(foot, turn, lean, high * part);
            m.leaf(green(k + i), at, [i as f64 * ROUND + turn, 32.0, 85.0], 19.0 + any(i + k, 61) * 4.0, 3.4, &SMALL);
        }
    }
}
