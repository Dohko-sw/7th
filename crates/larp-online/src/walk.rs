//! How the ped of someone else's player goes about: it is told to walk, by the game's own order to
//! go straight on, so it moves its legs; it is put somewhere only when it is far off.
//!
//! The order aims well ahead on the player's way and is given again when that way turns, when most
//! of it is walked or when the ped does not move; the pace is held every frame, a little more than
//! the player's while the ped is behind. The game takes over a second to have a ped set off, so what
//! is missing is made up for by moving it, from the first frame on ([`Act::nudge`]). The rules and their numbers were measured by others:
//! VI:MP's `client/follow.h` and `client/gait.h`, and sixm's `walk.rs` (FasterMP), both
//! GPL-3.0-or-later.
//!
//! No game here: [`Walker::step`] says what to do, [`crate::remotes`] does it.

use seventh_proto::{F_CLIMB, F_FALL, F_JUMP, Pose, turn};

/// The pace of a ped (a "move blend ratio") at which it goes this fast, m/s.
const PACES: [(f32, f32); 14] = [
    (1.9, 1.0),
    (2.1, 1.2),
    (2.3, 1.4),
    (2.7, 1.55),
    (3.4, 1.7),
    (4.4, 1.8),
    (4.75, 1.85),
    (5.05, 1.9),
    (5.4, 1.95),
    (5.7, 2.0),
    (6.1, 2.25),
    (6.45, 2.5),
    (6.9, 2.75),
    (7.2, 3.0),
];

pub fn blend_for(speed: f32) -> f32 {
    if speed <= 0.05 || !speed.is_finite() {
        return 0.0;
    }
    if speed <= PACES[0].0 {
        return (speed / PACES[0].0).max(0.3);
    }
    let Some(i) = PACES.iter().position(|p| speed <= p.0) else { return 3.0 };
    let ((v0, b0), (v1, b1)) = (PACES[i - 1], PACES[i]);
    b0 + (b1 - b0) * (speed - v0) / (v1 - v0)
}

/// Faster than this it goes, slower than that it stands.
const GOES_MPS: f32 = 0.35;
const STANDS_MPS: f32 = 0.2;
/// The way an order covers: seconds of the speed, and at least so many metres.
const HORIZON_S: f32 = 8.0;
const HORIZON_M: f32 = 8.0;
/// Given again with less than this part of it left, after this long, or with the way this much
/// turned.
const RENEW_PART: f32 = 0.4;
const RENEW_MS: u64 = 3_000;
const RENEW_TURN: f32 = 8.0 * std::f32::consts::PI / 180.0;
/// Not more often than this, but for a sharp turn.
const APART_MS: u64 = 200;
const SHARP: f32 = 0.8;
/// Told to go and still this slow for this long (a ped takes a while to start): the order was lost.
const STUCK_MPS: f32 = 0.3;
const STUCK_MS: u64 = 1_300;
/// Put in its place at once past this; past the second when it lasts.
const FAR_M: f32 = 8.0;
const OFF_M: f32 = 5.0;
const OFF_MS: u64 = 1_500;
/// Standing this far off for this long: put in its place.
const STAND_OFF_M: f32 = 0.6;
const STAND_OFF_MS: u64 = 3_000;
/// On another floor for this long.
const FLOOR_M: f32 = 0.8;
const FLOOR_MS: u64 = 600;
const PLACE_APART_MS: u64 = 250;
/// Standing: slid closer from this far, this fast at most.
const SLIDE_M: f32 = 0.12;
const SLIDE_MPS: f32 = 0.5;
/// Turned on the spot from this far off until this close, this fast.
const TURN_FROM: f32 = 6.0 * std::f32::consts::PI / 180.0;
const TURN_TO: f32 = 0.5 * std::f32::consts::PI / 180.0;
const TURN_RATE: f32 = 4.0;
/// While the player goes: what is missing goes away at this rate a second, and this little of it is
/// left alone; the ground under its feet is this game's unless it is farther off than that.
const CLOSES_BY: f32 = 9.0;
const CLOSE_ENOUGH_M: f32 = 0.05;
const GROUND_M: f32 = 0.25;
/// A jump's own animation is left alone this long.
const JUMP_MS: u64 = 300;

/// An order to walk straight to a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Go {
    pub to: [f32; 3],
    pub blend: f32,
    /// Facing this way at the end; `None`: whichever.
    pub heading: Option<f32>,
}

/// What to do with the ped this frame, in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    pub place: Option<[f32; 3]>,
    /// Moved a little, whatever it does going on.
    pub nudge: Option<[f32; 3]>,
    pub heading: Option<f32>,
    pub velocity: Option<[f32; 3]>,
    pub go: Option<Go>,
    /// The pace, held every frame.
    pub blend: Option<f32>,
    pub jump: bool,
}

/// The ped as the game has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own {
    pub pos: [f32; 3],
    pub heading: f32,
}

#[derive(Clone, Copy, Debug)]
struct Order {
    to: [f32; 2],
    way: [f32; 2],
    length: f32,
    at: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Walker {
    goes: bool,
    order: Option<Order>,
    /// The last order leads to where the player stopped.
    ends: bool,
    turning: bool,
    airborne: bool,
    jumped_at: Option<u64>,
    last: Option<([f32; 3], u64)>,
    /// Its own speed, smoothed.
    speed: f32,
    slow: Option<u64>,
    off: Option<u64>,
    stand_off: Option<u64>,
    floor: Option<u64>,
    placed_at: Option<u64>,
    pub placed: u32,
    pub orders: u32,
}

/// Whether a condition has held since long enough; the clock starts over when it ends.
fn lasts(since: &mut Option<u64>, on: bool, now: u64, ms: u64) -> bool {
    if !on {
        *since = None;
        return false;
    }
    now.saturating_sub(*since.get_or_insert(now)) >= ms
}

impl Walker {
    /// One frame. `pose`: where the player is now, as far as is known.
    pub fn step(&mut self, now: u64, own: Own, pose: &Pose) -> Act {
        let mut act = Act::default();
        let dt = self.last.map_or(0.0, |(_, t)| (now.saturating_sub(t) as f32 / 1000.0).min(0.1));
        if let Some((p, _)) = self.last
            && dt > 0.0
        {
            let v = (own.pos[0] - p[0]).hypot(own.pos[1] - p[1]) / dt;
            self.speed += (v.min(12.0) - self.speed) * (dt / 0.15).min(1.0);
        }
        self.last = Some((own.pos, now));
        let d = [pose.pos[0] - own.pos[0], pose.pos[1] - own.pos[1], pose.pos[2] - own.pos[2]];
        let dist = d[0].hypot(d[1]);
        let speed = pose.vel[0].hypot(pose.vel[1]);

        // In the air, falling, climbing: carried along, no walking gets there.
        let airborne = pose.flags & (F_JUMP | F_FALL | F_CLIMB) != 0;
        if airborne {
            if pose.flags & F_JUMP != 0 && !self.airborne {
                act.jump = true;
                self.jumped_at = Some(now);
            }
            self.airborne = true;
            self.order = None;
            let most = if pose.flags & F_JUMP != 0 { 2.0 } else { 1.0 };
            if dist > most || d[2].abs() > most {
                self.place(now, pose, &mut act);
            }
            act.velocity = Some([pose.vel[0] + d[0] * 4.0, pose.vel[1] + d[1] * 4.0, pose.vel[2] + d[2] * 4.0]);
            return act;
        }
        if std::mem::take(&mut self.airborne) {
            self.slow = None;
        }

        let was = self.goes;
        self.goes = speed > if self.goes { STANDS_MPS } else { GOES_MPS };
        // Out of place.
        let far = dist > FAR_M || d[2].abs() > FAR_M;
        let off = lasts(&mut self.off, dist > OFF_M, now, OFF_MS);
        let stand_off = lasts(&mut self.stand_off, !self.goes && dist > STAND_OFF_M, now, STAND_OFF_MS);
        let floor = lasts(&mut self.floor, dist < 1.0 && d[2].abs() > FLOOR_M, now, FLOOR_MS);
        let rested = self.placed_at.is_none_or(|t| now.saturating_sub(t) >= PLACE_APART_MS);
        if (far || off || stand_off || floor) && rested {
            self.place(now, pose, &mut act);
            act.heading = Some(pose.heading);
            act.velocity = Some(pose.vel);
        }
        let from = act.place.unwrap_or(own.pos);
        if self.goes {
            self.walk(now, from, pose, speed, &mut act);
            if act.place.is_none() && dt > 0.0 && dist > CLOSE_ENOUGH_M {
                let part = 1.0 - (-CLOSES_BY * dt).exp();
                let up = if d[2].abs() > GROUND_M { d[2] } else { 0.0 };
                let to = [own.pos[0] + d[0] * part, own.pos[1] + d[1] * part, own.pos[2] + up * part];
                act.nudge = Some(to);
                // Its speed is the one it has of its own.
                self.last = Some((to, now));
                let turned = turn(own.heading, pose.heading);
                act.heading = Some((own.heading + turned * part).rem_euclid(std::f32::consts::TAU));
            }
        } else {
            self.stand(now, dt, was, own, from, pose, &mut act);
        }
        act
    }

    fn place(&mut self, now: u64, pose: &Pose, act: &mut Act) {
        act.place = Some(pose.pos);
        self.placed += 1;
        self.placed_at = Some(now);
        self.order = None;
        (self.off, self.stand_off, self.floor, self.slow) = (None, None, None, None);
        self.last = Some((pose.pos, now));
    }

    fn walk(&mut self, now: u64, from: [f32; 3], pose: &Pose, speed: f32, act: &mut Act) {
        self.ends = false;
        self.turning = false;
        let dir = [pose.vel[0] / speed, pose.vel[1] / speed];
        let d = [pose.pos[0] - from[0], pose.pos[1] - from[1]];
        let behind = d[0] * dir[0] + d[1] * dir[1];
        // Toward a point of the player's way a little ahead, and on.
        let lead = (1.5 * speed).max(3.0) + behind.max(0.0);
        let aim = [pose.pos[0] + dir[0] * (lead - behind), pose.pos[1] + dir[1] * (lead - behind)];
        let to = [aim[0] - from[0], aim[1] - from[1]];
        let length = to[0].hypot(to[1]).max(0.01);
        let way = [to[0] / length, to[1] / length];

        let mut pace = speed + 0.6 * behind;
        if speed > 2.4 && behind > 0.6 {
            pace += 0.8 * (behind - 0.6);
        }
        let blend = blend_for(pace.max(0.5 * speed).min(7.2));
        let setting_off = self.speed < 0.6 * speed;
        act.blend = Some(if setting_off && speed > 1.9 { 3.0 } else { blend });

        let started = self.order.map(|o| now.saturating_sub(o.at));
        let lost = lasts(&mut self.slow, self.speed < STUCK_MPS, now, STUCK_MS);
        let again = match self.order {
            None => true,
            Some(o) => {
                let turned = (o.way[0] * way[1] - o.way[1] * way[0]).atan2(o.way[0] * way[0] + o.way[1] * way[1]).abs();
                let left = (o.to[0] - from[0]).hypot(o.to[1] - from[1]);
                let age = started.unwrap_or(0);
                turned > SHARP || age >= APART_MS && (turned > RENEW_TURN || left < o.length * RENEW_PART || age >= RENEW_MS || lost)
            }
        };
        if !again {
            return;
        }
        if lost {
            self.slow = None;
        }
        let length = (HORIZON_S * speed).max(HORIZON_M);
        let to = [from[0] + way[0] * length, from[1] + way[1] * length];
        self.order = Some(Order { to, way, length, at: now });
        self.orders += 1;
        let blend = if speed > 1.9 && setting_off { 3.0 } else { blend.max(0.9) };
        act.go = Some(Go { to: [to[0], to[1], pose.pos[2]], blend, heading: None });
    }

    fn stand(&mut self, now: u64, dt: f32, was: bool, own: Own, from: [f32; 3], pose: &Pose, act: &mut Act) {
        let d = [pose.pos[0] - from[0], pose.pos[1] - from[1]];
        let dist = d[0].hypot(d[1]);
        let arriving = self.ends && self.speed > STUCK_MPS;
        if was || self.order.is_some() && !self.ends {
            // One short order to where the player stopped, facing as they do.
            let blend = blend_for((dist * 1.5).clamp(0.9, 7.2));
            let way = if dist > 0.01 { [d[0] / dist, d[1] / dist] } else { [0.0, 1.0] };
            self.order = Some(Order { to: [pose.pos[0], pose.pos[1]], way, length: dist, at: now });
            self.ends = true;
            self.orders += 1;
            act.go = Some(Go { to: pose.pos, blend, heading: Some(pose.heading) });
            act.blend = Some(blend);
            return;
        }
        if arriving {
            act.blend = Some(blend_for((dist * 1.5).clamp(0.6, 7.2)));
            return;
        }
        // Walked away from while it stood: there and no further.
        if dist > 1.2 && self.order.is_none_or(|o| now.saturating_sub(o.at) >= 1_000) {
            self.ends = true;
            let way = [d[0] / dist, d[1] / dist];
            self.order = Some(Order { to: [pose.pos[0], pose.pos[1]], way, length: dist, at: now });
            self.orders += 1;
            act.go = Some(Go { to: pose.pos, blend: 1.0, heading: Some(pose.heading) });
            return;
        }
        if self.jumped_at.is_some_and(|t| now.saturating_sub(t) < JUMP_MS) {
            return;
        }
        if act.place.is_none() && dist > SLIDE_M && dt > 0.0 {
            let step = (dist * 4.0 * dt).min(SLIDE_MPS * dt).min(dist * 0.5);
            let k = step / dist;
            act.place = Some([own.pos[0] + d[0] * k, own.pos[1] + d[1] * k, own.pos[2]]);
        }
        let diff = turn(own.heading, pose.heading);
        self.turning = diff.abs() > if self.turning { TURN_TO } else { TURN_FROM };
        if self.turning && act.heading.is_none() {
            let step = TURN_RATE * dt;
            act.heading = Some((own.heading + diff.clamp(-step, step)).rem_euclid(std::f32::consts::TAU));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn someone_off_a_motorcycle_at_speed_is_followed() {
        // Faster than anyone runs: the pace has its limit, and this stopped the whole online mode.
        let mut w = Walker::default();
        let own = Own { pos: [0.0, 0.0, 10.0], heading: 0.0 };
        for (i, v) in [5.0, 14.5, 30.0, 80.0].into_iter().enumerate() {
            let pose = Pose { pos: [1.0, 0.0, 10.0], vel: [v, 0.0, 0.0], ..Pose::default() };
            assert!(w.step(i as u64 * 16, own, &pose).blend.is_some_and(|b| b <= 3.0));
        }
    }

    /// A ped that takes the orders as the game's do: a while to get going, then at the pace held.
    struct Ped {
        own: Own,
        go: Option<Go>,
        blend: f32,
        v: f32,
        deaf: bool,
    }

    impl Ped {
        fn at(x: f32) -> Ped {
            Ped { own: Own { pos: [x, 0.0, 10.0], heading: 0.0 }, go: None, blend: 0.0, v: 0.0, deaf: false }
        }

        fn take(&mut self, a: Act, dt: f32) {
            if let Some(p) = a.place.or(a.nudge) {
                self.own.pos = p;
            }
            if let Some(h) = a.heading {
                self.own.heading = h;
            }
            if let Some(g) = a.go.filter(|_| !self.deaf) {
                self.go = Some(g);
                self.blend = g.blend;
            }
            if let Some(b) = a.blend {
                self.blend = b;
            }
            let Some(g) = self.go else {
                self.v = 0.0;
                return;
            };
            let d = [g.to[0] - self.own.pos[0], g.to[1] - self.own.pos[1]];
            let left = d[0].hypot(d[1]);
            let want = PACES.iter().rev().find(|p| p.1 <= self.blend).map_or(1.9 * self.blend, |p| p.0);
            self.v += (want - self.v).clamp(-12.0 * dt, 6.0 * dt);
            if left < 0.1 {
                self.go = None;
                return;
            }
            let step = (self.v * dt).min(left);
            self.own.pos[0] += d[0] / left * step;
            self.own.pos[1] += d[1] / left * step;
        }
    }

    fn pose(t: f32, path: impl Fn(f32) -> [f32; 2]) -> Pose {
        let (a, b) = (path(t), path(t + 0.01));
        Pose { pos: [a[0], a[1], 10.0], vel: [(b[0] - a[0]) * 100.0, (b[1] - a[1]) * 100.0, 0.0], ..Pose::default() }
    }

    /// The farthest off after the first `settle` seconds.
    fn follow(ped: &mut Ped, w: &mut Walker, seconds: f32, settle: f32, path: impl Fn(f32) -> [f32; 2]) -> f32 {
        let dt = 0.03;
        let mut worst = 0.0f32;
        for i in 0..(seconds / dt) as u32 {
            let t = i as f32 * dt;
            let p = pose(t, &path);
            let act = w.step(1_000 + (t * 1000.0) as u64, ped.own, &p);
            ped.take(act, dt);
            if t > settle {
                worst = worst.max((p.pos[0] - ped.own.pos[0]).hypot(p.pos[1] - ped.own.pos[1]));
            }
        }
        worst
    }

    #[test]
    fn the_pace_grows_with_the_speed() {
        assert_eq!(blend_for(0.0), 0.0);
        assert_eq!(blend_for(0.1), 0.3);
        assert!((blend_for(1.9) - 1.0).abs() < 1e-5 && blend_for(50.0) == 3.0);
        let mut last = 0.0;
        for i in 1..80 {
            let b = blend_for(i as f32 * 0.1);
            assert!(b >= last, "{i}");
            last = b;
        }
    }

    #[test]
    fn walks_runs_and_turns_without_being_put_anywhere() {
        for speed in [1.4, 3.5, 5.5] {
            let (mut ped, mut w) = (Ped::at(0.0), Walker::default());
            let worst = follow(&mut ped, &mut w, 12.0, 4.0, |t| [t * speed, 0.0]);
            assert!(worst < 1.0 && w.placed == 0, "{speed} m/s: {worst} m off, placed {}", w.placed);
            assert!(w.orders < 20, "{} orders", w.orders);
        }
        // Round a square corner, then along a circle.
        let (mut ped, mut w) = (Ped::at(0.0), Walker::default());
        let worst = follow(&mut ped, &mut w, 12.0, 4.0, |t| if t < 6.0 { [t * 3.0, 0.0] } else { [18.0, (t - 6.0) * 3.0] });
        assert!(worst < 2.0 && w.placed == 0, "corner: {worst}");
        let (mut ped, mut w) = (Ped::at(10.0), Walker::default());
        let worst = follow(&mut ped, &mut w, 15.0, 4.0, |t| [10.0 * (t * 0.3).cos(), 10.0 * (t * 0.3).sin()]);
        assert!(worst < 1.5 && w.placed == 0, "circle: {worst}");
    }

    #[test]
    fn stops_where_the_player_stops_and_turns_as_they_do() {
        let (mut ped, mut w) = (Ped::at(0.0), Walker::default());
        follow(&mut ped, &mut w, 9.0, 0.0, |t| [t.min(4.0) * 3.0, 0.0]);
        assert!((ped.own.pos[0] - 12.0).abs() < 0.3, "{:?}", ped.own.pos);
        assert_eq!(w.placed, 0);
        let (orders, mut p) = (w.orders, pose(0.0, |_| [12.0, 0.0]));
        p.heading = 3.0;
        for i in 0..100 {
            let act = w.step(20_000 + i * 30, ped.own, &p);
            ped.take(act, 0.03);
        }
        assert!(turn(ped.own.heading, 3.0).abs() < 0.02 && w.orders == orders, "{} {}", ped.own.heading, w.orders);
    }

    #[test]
    fn far_off_is_put_there_at_once_and_an_order_not_taken_is_given_again() {
        let mut w = Walker::default();
        let act = w.step(0, Own { pos: [0.0, 0.0, 10.0], heading: 0.0 }, &pose(0.0, |_| [30.0, 0.0]));
        assert_eq!(act.place, Some([30.0, 0.0, 10.0]));
        let (mut ped, mut w) = (Ped::at(0.0), Walker::default());
        ped.deaf = true;
        follow(&mut ped, &mut w, 1.6, 0.0, |t| [t * 1.4, 0.0]);
        assert!(w.orders >= 2, "{}", w.orders);
        // It never sets off: brought along all the same.
        let worst = follow(&mut ped, &mut w, 10.0, 1.0, |t| [t * 1.4, 0.0]);
        assert!(worst < 0.4 && w.placed == 0, "{worst}");
    }

    #[test]
    fn who_sets_off_is_followed_from_the_first_frames() {
        // The game has the ped stand for over a second.
        for speed in [1.6, 3.5, 6.5] {
            let (mut ped, mut w) = (Ped::at(0.0), Walker::default());
            ped.deaf = true;
            let worst = follow(&mut ped, &mut w, 1.3, 0.0, |t| [t * speed, 0.0]);
            assert!(worst < speed * 0.16 && w.placed == 0, "{speed} m/s: {worst} m, over 160 ms behind");
            // And it still counts as one that did not set off.
            assert!(w.speed < STUCK_MPS, "{}", w.speed);
        }
    }

    #[test]
    fn another_floor_and_a_jump() {
        let mut w = Walker::default();
        let own = Own { pos: [0.0, 0.0, 6.0], heading: 0.0 };
        let mut p = pose(0.0, |_| [0.0, 0.0]);
        assert!((0..20).all(|i| w.step(i * 30, own, &p).place.is_none()));
        assert_eq!(w.step(700, own, &p).place, Some(p.pos));
        p.flags = F_JUMP;
        p.vel = [3.0, 0.0, 3.0];
        let own = Own { pos: p.pos, heading: 0.0 };
        let a = w.step(1000, own, &p);
        assert!(a.jump && a.go.is_none() && a.velocity == Some([3.0, 0.0, 3.0]));
        assert!(!w.step(1030, own, &p).jump, "once");
    }
}
