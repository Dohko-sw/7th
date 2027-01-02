//! The editor's camera: a point looked at on the floor, a turn, a tilt and a distance. What is
//! asked of it is reached softly; [`Camera::pose`] is what the game is given.

use super::geo::{self, P};
use super::ray::{self, Ray};
use crate::plan::REACH;

/// Up and down, in degrees: the client's script camera has the same.
pub const FOV: f32 = 45.0;
const TILTS: (f64, f64) = (18.0, 80.0);
/// Straight down, but for what a camera needs to know its right.
const DOWN: f64 = 89.0;
const DISTANCES: (f64, f64) = (200.0, 6_000.0);
/// The same outside, where nothing holds it in.
const OUTSIDE: (f64, f64) = (600.0, 25_000.0);
/// To lay small things on a table, and to see all that lies around it.
const CLOSE: (f64, f64) = (150.0, 4_000.0);
/// How much nearer a notch of the wheel brings it.
const NOTCH: f64 = 0.87;
/// How much of the way is left after a second.
const LEFT_AFTER: f64 = 1e-6;

/// Where it is in the world, in metres, and where it looks, in degrees: up above 0, to the left
/// from the north, as the game's own script camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub at: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    at: P,
    /// How high the floor looked at is.
    base: f64,
    turn: f64,
    tilt: f64,
    far: f64,
    /// Over the world, not over a plan.
    outside: bool,
    /// There too, and from as near as an arm.
    close: bool,
}

impl Look {
    fn distances(&self) -> (f64, f64) {
        if self.close { CLOSE } else if self.outside { OUTSIDE } else { DISTANCES }
    }

    /// Forward on the floor, and to the right.
    fn ways(&self) -> (P, P) {
        let ahead = geo::turned([0.0, 1.0], self.turn);
        (ahead, geo::mul(geo::left(ahead), -1.0))
    }

    fn eye(&self) -> [f64; 3] {
        let (s, c) = self.tilt.to_radians().sin_cos();
        let q = geo::sub(self.at, geo::mul(self.ways().0, c * self.far));
        [q[0], q[1], self.base + s * self.far]
    }

    fn bound(&mut self) {
        let r = if self.outside { 1e7 } else { REACH as f64 };
        self.at = self.at.map(|c| if c.is_finite() { c.clamp(-r, r) } else { 0.0 });
        let (least, most) = self.distances();
        self.far = self.far.clamp(least, most);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Camera {
    now: Look,
    to: Look,
    /// The tilt to go back to from straight above.
    top: Option<f64>,
}

impl Default for Camera {
    fn default() -> Camera {
        let l = Look { at: [0.0, 0.0], base: 0.0, turn: 30.0, tilt: 48.0, far: 1_500.0, outside: false, close: false };
        Camera { now: l, to: l, top: None }
    }
}

impl Camera {
    /// Over the world, looking this way from high up.
    pub fn outside(turn: f64) -> Camera {
        let l = Look { at: [0.0, 0.0], base: 0.0, turn, tilt: 60.0, far: 4_500.0, outside: true, close: false };
        Camera { now: l, to: l, top: None }
    }

    /// Over the world too, near the ground.
    pub fn close(turn: f64) -> Camera {
        let l = Look { at: [0.0, 0.0], base: 0.0, turn, tilt: 40.0, far: 700.0, outside: true, close: true };
        Camera { now: l, to: l, top: None }
    }

    /// The point looked at, on its floor.
    pub fn looked_at(&self) -> [f64; 3] {
        [self.now.at[0], self.now.at[1], self.now.base]
    }

    /// Goes to look at this point.
    pub fn go(&mut self, at: P) {
        self.to.at = at;
        self.to.bound();
    }

    pub(super) fn distance(&self) -> f64 {
        self.now.far
    }

    pub fn pose(&self) -> Pose {
        Pose { at: ray::world(self.now.eye()), pitch: -self.now.tilt as f32, yaw: geo::round_turn(self.now.turn) as f32 }
    }

    pub fn eye(&self) -> [f64; 3] {
        self.now.eye()
    }

    pub fn is_top(&self) -> bool {
        self.top.is_some()
    }

    /// What is under a point of the picture: 0 to 1 from the top left; `aspect`: its width over
    /// its height.
    pub fn ray(&self, x: f32, y: f32, aspect: f32) -> Ray {
        let (ahead, right) = self.now.ways();
        let (s, c) = self.now.tilt.to_radians().sin_cos();
        let half = (FOV as f64 * 0.5).to_radians().tan();
        let (across, up) = ((2.0 * x as f64 - 1.0) * half * aspect as f64, (1.0 - 2.0 * y as f64) * half);
        let flat = geo::add(geo::mul(ahead, c + s * up), geo::mul(right, across));
        let way = [flat[0], flat[1], c * up - s];
        let l = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
        Ray { from: self.now.eye(), way: way.map(|w| w / l) }
    }

    /// Where a point of the plan is in the picture, as `ray` takes it; `None`: behind.
    pub fn place(&self, q: [f64; 3], aspect: f32) -> Option<(f32, f32)> {
        let (ahead, right) = self.now.ways();
        let (s, c) = self.now.tilt.to_radians().sin_cos();
        let e = self.now.eye();
        let d = [q[0] - e[0], q[1] - e[1]];
        let (f, z) = (geo::dot(d, ahead), q[2] - e[2]);
        let deep = f * c - z * s;
        let half = (FOV as f64 * 0.5).to_radians().tan();
        let (x, y) = (geo::dot(d, right) / deep / half / aspect as f64, (f * s + z * c) / deep / half);
        (deep > 1.0).then_some(((x * 0.5 + 0.5) as f32, (0.5 - y * 0.5) as f32))
    }

    /// Goes on towards what was asked.
    pub fn step(&mut self, seconds: f32) {
        let k = 1.0 - LEFT_AFTER.powf(f64::from(seconds.clamp(0.0, 0.25)));
        let go = |a: &mut f64, b: f64| {
            *a += (b - *a) * k;
            if (b - *a).abs() < 0.01 {
                *a = b;
            }
        };
        go(&mut self.now.at[0], self.to.at[0]);
        go(&mut self.now.at[1], self.to.at[1]);
        go(&mut self.now.base, self.to.base);
        go(&mut self.now.turn, self.to.turn);
        go(&mut self.now.tilt, self.to.tilt);
        go(&mut self.now.far, self.to.far);
    }

    /// To a floor so high, seen as the one before was; whether it is another.
    pub(super) fn lift(&mut self, base: f64) -> bool {
        std::mem::replace(&mut self.to.base, base) != base
    }

    /// Moved by keys: to the right and ahead, each 1 at a walk.
    pub fn walk(&mut self, right: f32, ahead: f32, seconds: f32) {
        let (a, r) = self.to.ways();
        let k = self.to.far * 0.9 * f64::from(seconds.clamp(0.0, 0.25));
        self.to.at = geo::add(self.to.at, geo::add(geo::mul(a, ahead as f64 * k), geo::mul(r, right as f64 * k)));
        self.to.bound();
    }

    /// Turned with the pointer, in heights of the picture. It answers at once.
    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.to.turn -= dx as f64 * 170.0;
        if self.top.is_none() {
            let (least, most) = if self.to.tilt < 0.0 { (-TILTS.1, -TILTS.0) } else { TILTS };
            self.to.tilt = (self.to.tilt + dy as f64 * 110.0).clamp(least, most);
            self.now.tilt = self.to.tilt;
        }
        self.now.turn = self.to.turn;
    }

    /// The floor goes with the pointer: `held` under it when it was taken, `under` now.
    pub fn drag(&mut self, held: P, under: P) {
        let by = geo::sub(held, under);
        let most = self.now.far * 0.5;
        let by = if geo::len(by) > most { geo::mul(geo::unit(by), most) } else { by };
        self.now.at = geo::add(self.now.at, by);
        self.now.bound();
        self.to.at = self.now.at;
    }

    /// Nearer (above 0) or further, towards the point of the floor under the pointer.
    pub fn zoom(&mut self, notches: i32, under: Option<P>) {
        let was = self.to.far;
        let (least, most) = self.to.distances();
        self.to.far = (was * NOTCH.powi(notches.clamp(-10, 10))).clamp(least, most);
        if let Some(q) = under {
            self.to.at = geo::add(self.to.at, geo::mul(geo::sub(q, self.to.at), 1.0 - self.to.far / was));
        }
        self.to.bound();
    }

    /// Forward on the floor.
    pub(super) fn ahead(&self) -> P {
        self.now.ways().0
    }

    /// From above, square to the plan; and back as it was.
    pub fn from_top(&mut self, on: bool) {
        if on && self.top.is_none() {
            self.top = Some(self.to.tilt);
            self.to.tilt = DOWN;
            self.to.turn = (self.to.turn / 90.0).round() * 90.0;
        } else if let (false, Some(tilt)) = (on, self.top) {
            self.top = None;
            self.to.tilt = tilt;
        }
    }

    /// From under the level looked at, or from over it, at once: nothing is seen on the way.
    pub(super) fn from_under(&mut self, on: bool) {
        self.from_top(false);
        self.to.tilt = if on { -self.to.tilt.abs() } else { self.to.tilt.abs() };
        self.now.tilt = self.to.tilt;
    }

    /// All of a plan so wide around `at` in the picture.
    pub fn show(&mut self, at: P, wide: f64) {
        self.to.far = wide * 1.75 + 300.0;
        // A little above the middle: the page's shelf has the lower quarter.
        self.to.at = geo::sub(at, geo::mul(self.to.ways().0, self.to.far * 0.11));
        self.to.bound();
    }

    /// At once where it was going.
    pub fn arrive(&mut self) {
        self.now = self.to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_under_a_point_of_the_picture_is_shown_there() {
        let mut c = Camera::default();
        c.turn(0.7, -0.1);
        for (x, y) in [(0.5, 0.5), (0.1, 0.8), (0.95, 0.4)] {
            let r = c.ray(x, y, 16.0 / 9.0);
            let (px, py) = c.place(r.at(700.0), 16.0 / 9.0).unwrap();
            assert!((px - x).abs() < 1e-4 && (py - y).abs() < 1e-4, "{px} {py}");
        }
        let mid = c.ray(0.5, 0.5, 2.0).level(0.0).unwrap();
        assert!(geo::len(mid) < 1e-6, "it looks at its point");
        assert!(c.place(c.eye().map(|v| v * 2.0), 2.0).is_none(), "behind");
    }

    #[test]
    fn the_pose_is_the_games_heading_and_the_middle_of_the_picture() {
        let c = Camera::default();
        let p = c.pose();
        let (yaw, pitch) = (f64::from(p.yaw).to_radians(), f64::from(p.pitch).to_radians());
        let way = [-yaw.sin() * pitch.cos(), yaw.cos() * pitch.cos(), pitch.sin()];
        let r = c.ray(0.5, 0.5, 1.5);
        assert!((0..3).all(|i| (way[i] - r.way[i]).abs() < 1e-5), "{way:?} {:?}", r.way);
    }

    #[test]
    fn to_another_floor_it_goes_softly_and_sees_it_the_same() {
        let mut c = Camera::default();
        let was = c.ray(0.7, 0.4, 1.8).level(0.0).unwrap();
        c.lift(305.0);
        c.step(0.016);
        let first = c.eye()[2];
        assert!(first > Camera::default().eye()[2] && first < Camera::default().eye()[2] + 100.0);
        (0..21).for_each(|_| c.step(0.016));
        assert!((c.eye()[2] - Camera::default().eye()[2] - 305.0).abs() < 5.0, "there after a third of a second");
        c.arrive();
        let now = c.ray(0.7, 0.4, 1.8).over(305.0).level(0.0).unwrap();
        assert!(geo::far(was, now) < 1e-6);
    }

    #[test]
    fn the_wheel_keeps_what_is_under_the_pointer_and_nothing_goes_out_of_reach() {
        let mut c = Camera::default();
        let q = c.ray(0.8, 0.3, 1.8).level(0.0).unwrap();
        c.zoom(3, Some(q));
        c.arrive();
        let after = c.ray(0.8, 0.3, 1.8).level(0.0).unwrap();
        assert!(geo::far(q, after) < 1.0, "{q:?} {after:?}");
        for _ in 0..200 {
            c.zoom(-9, Some([1e9, 0.0]));
            c.walk(1.0, 1.0, 10.0);
            c.turn(3.0, 5.0);
            c.step(0.016);
        }
        assert!(c.eye().iter().all(|v| v.is_finite() && v.abs() < 20_000.0) && c.to.tilt == TILTS.1);
        c.from_top(true);
        c.arrive();
        assert!(c.is_top() && c.pose().pitch < -88.0);
        c.from_top(false);
        assert_eq!((c.to.tilt, c.is_top()), (TILTS.1, false));
    }
}
