//! What a bathroom needs.

use super::kitchen::{basin, tap};
use super::mesh::{Mesh, NORTH, OVER, SOUTH, UNDER, ring};
use super::paint::Mat;

/// How high one sits on the toilet, its lid down.
pub const SEAT: f64 = 43.0;
/// The floor of the baths, and how high the water is in them.
pub const BATH_FLOOR: f64 = 14.0;
/// The tray of the shower.
pub const TRAY: f64 = 4.0;

pub fn toilet(m: &mut Mesh) {
    let by = |x: f64, y: f64, z: f64, at: f64| ring(x, y, z).by(0.0, at);
    m.rings(Mat::Ceramic, &[by(11.0, 19.0, 0.0, 0.0), by(11.0, 19.0, 5.0, 0.0), by(12.0, 20.0, 16.0, -1.0), by(17.0, 25.0, 32.0, -6.0), by(18.5, 26.5, 39.0, -6.5)], 2.4, 24);
    m.rings(Mat::White, &[by(19.0, 27.0, 39.0, -6.5), by(19.5, 27.5, 40.0, -6.5), by(19.5, 27.5, 42.0, -6.5), by(18.0, 26.0, SEAT, -6.5), by(0.0, 0.0, SEAT + 0.2, -6.5)], 2.3, 24);
    m.bevel(Mat::Ceramic, [-18.0, 17.0, 36.0], [18.0, 34.0, 77.0], 2.0);
    m.bevel(Mat::Ceramic, [-19.0, 16.0, 77.0], [19.0, 34.0, 80.0], 1.0);
    m.lathe(Mat::Chrome, [0.0, 25.0], &[(3.0, 80.0), (3.0, 80.8), (0.0, 81.0)], 12);
    for x in [-8.0, 8.0] {
        m.rod(Mat::Chrome, &[[x - 2.0, 18.5, 41.5], [x + 2.0, 18.5, 41.5]], 1.2, 6);
    }
    m.bump([-18.0, -30.0, 0.0], [18.0, 20.0, SEAT]);
    m.bump([-19.0, 16.0, 0.0], [19.0, 34.0, 80.0]);
}

pub fn bidet(m: &mut Mesh) {
    let by = |x: f64, y: f64, z: f64, at: f64| ring(x, y, z).by(0.0, at);
    m.rings(Mat::Ceramic, &[
        by(11.0, 20.0, 0.0, 6.0), by(11.0, 20.0, 5.0, 6.0), by(13.0, 22.0, 18.0, 4.0), by(18.0, 27.0, 34.0, 0.5), by(19.0, 28.0, 39.0, 0.0), by(18.6, 27.6, 40.0, 0.0),
        by(15.0, 18.0, 40.0, -6.0), by(13.0, 16.0, 36.0, -6.0), by(7.0, 9.0, 27.0, -6.0), by(0.0, 0.0, 26.0, -6.0),
    ], 2.4, 24);
    tap(m, Mat::Chrome, [0.0, 20.0, 40.0], 13.0, 9.0);
    m.bump([-19.0, -28.0, 0.0], [19.0, 28.0, 40.0]);
}

pub fn washbasin(m: &mut Mesh) {
    m.lathe(Mat::Ceramic, [0.0, 8.0], &[(12.0, 0.0), (11.5, 3.0), (8.5, 10.0), (8.0, 45.0), (10.0, 70.0)], 16);
    let by = |x: f64, y: f64, z: f64, at: f64| ring(x, y, z).by(0.0, at);
    m.rings(Mat::Ceramic, &[
        by(0.0, 0.0, 64.0, 4.0), by(11.0, 10.0, 66.0, 4.0), by(24.0, 19.0, 76.0, 1.5), by(28.0, 23.0, 83.0, 0.0), by(28.0, 23.0, 86.0, 0.0),
        by(24.0, 15.5, 86.0, -4.0), by(21.0, 13.0, 80.0, -4.0), by(8.0, 6.0, 73.0, -4.0), by(0.0, 0.0, 72.6, -4.0),
    ], 3.2, 28);
    m.lathe(Mat::Chrome, [0.0, -4.0], &[(2.2, 73.3), (0.0, 73.5)], 10);
    tap(m, Mat::Chrome, [0.0, 17.0, 86.0], 15.0, 12.0);
    m.bump([-28.0, -23.0, 62.0], [28.0, 23.0, 86.0]);
    m.bump([-12.0, -4.0, 0.0], [12.0, 20.0, 62.0]);
}

/// With its mirror cabinet over it, on the same wall.
pub fn vanity(m: &mut Mesh) {
    vanity_low(m);
    let mut over = Mesh::default();
    cabinet(&mut over);
    m.with(&over, [0.0, 24.0, 153.0], 0.0);
}

pub fn vanity_low(m: &mut Mesh) {
    let (w, d) = (40.0, 24.0);
    m.cube_but(Mat::Oak, [-w, -d + 3.5, 28.0], [w, d, 82.0], NORTH | OVER);
    for (k, z) in [[28.0, 55.0], [55.0, 82.0]].into_iter().enumerate() {
        m.bevel(Mat::Oak, [-w + 0.2, -d + 1.0, z[0] + 0.2], [w - 0.2, -d + 3.0, z[1] - 0.2 - k as f64], 0.4);
        m.rod(Mat::PotBlack, &[[-12.0, -d, z[1] - 5.0], [12.0, -d, z[1] - 5.0]], 0.6, 6);
    }
    basin(m, [Mat::Ceramic; 2], [[-w, -d, 82.0], [w, d, 86.0]], [[-25.0, -17.0], [25.0, 12.0]], 12.0);
    tap(m, Mat::Chrome, [0.0, 18.0, 86.0], 18.0, 13.0);
    m.bump([-w, -d, 28.0], [w, d, 86.0]);
}

/// Two doors of mirror, and a light over them. On a wall.
pub fn cabinet(m: &mut Mesh) {
    m.cube_but(Mat::Lacquer, [-38.0, -13.0, -35.0], [38.0, 0.0, 33.0], NORTH | SOUTH);
    for [a, b] in [[-38.0, -0.2], [0.2, 38.0]] {
        m.cube_but(Mat::Mirror, [a, -14.0, -35.0], [b, -13.0, 33.0], NORTH);
    }
    m.cube_but(Mat::Chrome, [-30.0, -15.0, 33.0], [30.0, 0.0, 34.0], NORTH);
    m.cube_but(Mat::Light, [-29.0, -14.5, 34.0], [29.0, -10.0, 35.0], NORTH | UNDER);
    m.bump([-38.0, -14.0, -35.0], [38.0, 0.0, 35.0]);
}

pub fn mirror(m: &mut Mesh) {
    let (w, h) = (30.0, 45.0);
    for (low, high) in [
        ([-w, -3.0, -h], [-w + 2.0, 0.0, h]),
        ([w - 2.0, -3.0, -h], [w, 0.0, h]),
        ([-w + 2.0, -3.0, -h], [w - 2.0, 0.0, -h + 2.0]),
        ([-w + 2.0, -3.0, h - 2.0], [w - 2.0, 0.0, h]),
    ] {
        m.cube_but(Mat::PotBlack, low, high, NORTH);
    }
    m.quad(Mat::Mirror, [[-w + 2.0, -1.5, -h + 2.0], [w - 2.0, -1.5, -h + 2.0], [w - 2.0, -1.5, h - 2.0], [-w + 2.0, -1.5, h - 2.0]], [0.0, -1.0, 0.0]);
}

pub fn round_mirror(m: &mut Mesh) {
    m.rod(Mat::Brass, &[[0.0, 0.0, 0.0], [0.0, -2.0, 0.0]], 35.0, 32);
    m.rod(Mat::Silver, &[[0.0, -1.0, 0.0], [0.0, -2.4, 0.0]], 33.5, 32);
}

/// Along a wall, its taps at its east end.
pub fn bath(m: &mut Mesh) {
    let (w, d, high) = (85.0, 38.0, 58.0);
    m.rings(Mat::Ceramic, &[
        ring(w, d, 0.0), ring(w, d, high - 1.5), ring(w - 1.0, d - 1.0, high), ring(w - 6.0, d - 6.0, high), ring(w - 8.0, d - 8.0, high - 3.0),
        ring(w - 16.0, d - 13.0, BATH_FLOOR + 4.0), ring(w - 24.0, d - 20.0, BATH_FLOOR), ring(0.0, 0.0, BATH_FLOOR),
    ], 7.0, 36);
    bath_boxes(m, w, d, high);
    // From the rim: a spout and its two taps, and the shower head on its hook.
    for y in [-7.0, 7.0] {
        m.lathe(Mat::Chrome, [w - 3.5, y], &[(1.6, high), (1.6, high + 4.0), (2.6, high + 4.5), (2.6, high + 6.5), (0.0, high + 7.0)], 10);
    }
    m.rod(Mat::Chrome, &[[w - 3.5, 0.0, high], [w - 3.5, 0.0, high + 11.0], [w - 7.0, 0.0, high + 13.5], [w - 14.0, 0.0, high + 12.0], [w - 16.0, 0.0, high + 9.0]], 1.5, 8);
    m.lathe(Mat::Chrome, [w - 30.0, 0.0], &[(2.6, BATH_FLOOR + 0.2), (0.0, BATH_FLOOR + 0.4)], 10);
}

fn bath_boxes(m: &mut Mesh, w: f64, d: f64, high: f64) {
    m.bump([-w, -d, 0.0], [w, d, BATH_FLOOR]);
    m.bump([-w, -d, 0.0], [w, -d + 8.0, high]);
    m.bump([-w, d - 8.0, 0.0], [w, d, high]);
    m.bump([-w, -d, 0.0], [-w + 9.0, d, high]);
    m.bump([w - 9.0, -d, 0.0], [w, d, high]);
}

/// To stand in the middle of a room.
pub fn oval_bath(m: &mut Mesh) {
    let (w, d, high) = (85.0, 40.0, 62.0);
    m.rings(Mat::Ceramic, &[
        ring(66.0, 27.0, 0.0), ring(68.0, 28.0, 4.0), ring(74.0, 32.0, 25.0), ring(83.0, 38.5, 55.0), ring(w, d, high - 1.0), ring(w - 1.0, d - 1.0, high),
        ring(w - 3.5, d - 3.5, high), ring(w - 5.0, d - 5.0, high - 2.0), ring(w - 16.0, d - 12.0, BATH_FLOOR + 6.0), ring(w - 26.0, d - 19.0, BATH_FLOOR), ring(0.0, 0.0, BATH_FLOOR),
    ], 2.5, 36);
    m.lathe(Mat::Chrome, [0.0, 0.0], &[(2.6, BATH_FLOOR + 0.2), (0.0, BATH_FLOOR + 0.4)], 10);
    bath_boxes(m, w, d, high);
}

/// Open at its front and its east side: a wall of tiles, and a pane that stops the water.
pub fn shower(m: &mut Mesh) {
    let (w, high) = (45.0, 205.0);
    m.cube_but(Mat::Ceramic, [-w, -w, 0.0], [w, w, TRAY], NORTH | UNDER);
    m.lathe(Mat::Chrome, [0.0, 8.0], &[(5.0, TRAY + 0.1), (0.0, TRAY + 0.2)], 14);
    m.cube_but(Mat::Tile, [-w, w - 3.0, TRAY], [w, w, 104.0], NORTH | UNDER | OVER);
    m.cube_but(Mat::Tile, [-w, w - 3.0, 104.0], [w, w, high], NORTH | UNDER);
    // The pane, in its frame.
    m.cube_but(Mat::Frost, [-w + 0.8, -w + 2.0, TRAY + 2.0], [-w + 1.8, w - 3.0, 196.0], NORTH | SOUTH | UNDER | OVER);
    for (low, top) in [
        ([-w, -w, TRAY], [-w + 2.6, -w + 2.6, 198.5]),
        ([-w, -w + 2.6, TRAY], [-w + 2.6, w - 3.0, TRAY + 2.5]),
        ([-w, -w + 2.6, 196.0], [-w + 2.6, w - 3.0, 198.5]),
    ] {
        m.cube_but(Mat::PotBlack, low, top, UNDER);
    }
    // The pipe and its two heads, the mixer, a shelf.
    let y = w - 6.0;
    m.rod(Mat::Chrome, &[[10.0, y, 104.0], [10.0, y, 192.0], [10.0, y - 3.0, 198.0], [10.0, y - 10.0, 200.0], [10.0, y - 34.0, 200.0]], 1.1, 8);
    m.lathe(Mat::Chrome, [10.0, y - 34.0], &[(0.0, 196.0), (12.0, 196.0), (12.0, 197.6), (2.0, 198.6), (0.0, 200.0)], 20);
    m.rod(Mat::Chrome, &[[-2.0, y, 104.0], [22.0, y, 104.0]], 2.2, 10);
    for z in [104.0, 180.0] {
        m.rod(Mat::Chrome, &[[10.0, y, z], [10.0, w - 3.0, z]], 1.0, 6);
    }
    m.rod(Mat::Chrome, &[[10.0, y - 2.0, 150.0], [10.0, y - 9.0, 156.0]], 1.0, 6);
    m.rod(Mat::Chrome, &[[10.0, y - 9.0, 153.0], [10.0, y - 11.0, 159.0]], 4.6, 12);
    m.cube(Mat::Frost, [-34.0, w - 14.0, 112.0], [-12.0, w - 3.0, 113.2]);
    bottle(m, Mat::Blue, [-28.0, w - 8.5, 113.2], 2.8, 17.0);
    bottle(m, Mat::Milk, [-19.0, w - 8.5, 113.2], 3.0, 13.0);
    m.bump([-w, -w, 0.0], [w, w, TRAY]);
    m.bump([-w, w - 3.0, 0.0], [w, w, high]);
    m.bump([-w, -w, 0.0], [-w + 2.6, w, 198.0]);
}

fn bottle(m: &mut Mesh, mat: Mat, [x, y, z]: [f64; 3], r: f64, high: f64) {
    m.lathe(mat, [x, y], &[(r, z), (r, z + high * 0.75), (r * 0.4, z + high * 0.84), (r * 0.4, z + high), (0.0, z + high)], 10);
}

pub fn towel_rail(m: &mut Mesh) {
    let (w, h) = (25.0, 45.0);
    for x in [-w + 1.5, w - 1.5] {
        m.rod(Mat::Chrome, &[[x, -6.0, -h], [x, -6.0, h]], 1.5, 8);
        for z in [-h + 8.0, h - 8.0] {
            m.rod(Mat::Chrome, &[[x, -6.0, z], [x, 0.0, z]], 1.0, 6);
        }
    }
    for k in 0..9 {
        let z = -h + 6.0 + k as f64 * 9.6;
        m.rod(Mat::Chrome, &[[-w + 1.5, -6.0, z], [w - 1.5, -6.0, z]], 0.9, 6);
    }
    for (mat, [x0, x1], z, [front, back]) in [(Mat::Terry, [-19.0, 9.0], 31.4, [44.0, 30.0]), (Mat::Blue, [-4.0, 16.0], -16.6, [24.0, 18.0])] {
        let over = z + 1.6;
        m.bevel(mat, [x0, -9.0, over - front], [x1, -7.2, over], 0.7);
        m.cube_but(mat, [x0, -4.8, over - back], [x1, -3.6, over], 0);
        m.cube_but(mat, [x0, -8.4, over - 0.2], [x1, -3.6, over + 0.7], 0);
    }
}

pub fn basket(m: &mut Mesh) {
    let r = |x: f64, z: f64| ring(x, x * 0.8, z);
    m.rings(Mat::Wicker, &[r(17.0, 0.0), r(19.0, 4.0), r(21.0, 52.0)], 3.0, 20);
    m.rings(Mat::Wicker, &[r(21.8, 51.0), r(21.8, 56.0), r(18.0, 58.5), r(0.0, 59.0)], 3.0, 20);
    m.rod(Mat::Bark, &[[-5.0, 0.0, 58.5], [-3.0, 0.0, 60.0], [3.0, 0.0, 60.0], [5.0, 0.0, 58.5]], 0.9, 6);
    m.cube_but(Mat::Terry, [-9.0, -18.6, 44.0], [6.0, -16.0, 51.5], NORTH);
    m.bump([-21.0, -17.0, 0.0], [21.0, 17.0, 58.0]);
}

pub fn mat(m: &mut Mesh) {
    m.bevel(Mat::Terry, [-40.0, -25.0, 0.0], [40.0, 25.0, 2.0], 0.8);
    for y in [-20.0, 19.0] {
        m.cube_but(Mat::Blue, [-38.0, y, 1.5], [38.0, y + 1.0, 2.1], UNDER);
    }
}

pub fn paper(m: &mut Mesh) {
    m.cube_but(Mat::Chrome, [-8.0, -12.0, 4.0], [8.0, 0.0, 5.0], NORTH);
    m.rod(Mat::Chrome, &[[-7.5, 0.0, 0.0], [-7.5, -6.0, 0.0], [7.5, -6.0, 0.0]], 0.6, 6);
    m.rod(Mat::Milk, &[[-5.5, -6.0, -1.0], [5.5, -6.0, -1.0]], 4.8, 16);
    m.cube_but(Mat::Milk, [-5.5, -11.0, -6.0], [5.5, -10.7, -1.0], UNDER | OVER);
}

pub fn soap(m: &mut Mesh) {
    bottle(m, Mat::PotBlack, [-5.0, 0.0, 0.0], 3.2, 15.0);
    m.rod(Mat::Chrome, &[[-5.0, 0.0, 14.5], [-5.0, 0.0, 17.0], [-5.0, -4.0, 17.0]], 0.6, 6);
    m.lathe(Mat::Frost, [5.0, 0.0], &[(3.4, 0.0), (3.8, 10.0), (3.4, 10.0), (3.0, 1.0), (0.0, 1.0)], 12);
    for (mat, x, y) in [(Mat::Blue, 2.2, -1.5), (Mat::Red, 7.0, 1.8)] {
        m.rod(mat, &[[5.0, 0.0, 1.5], [x, y, 16.0]], 0.5, 5);
        m.cube(Mat::Milk, [x - 0.6, y - 1.4, 15.0], [x + 0.6, y + 0.2, 17.8]);
    }
}
