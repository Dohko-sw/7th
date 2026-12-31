//! For filming, an administrator's: the picture without any interface, a way for the camera
//! through a few points, and an hour and a weather of one's own. All of it is this player's alone:
//! nothing is sent, and nothing is left once the connection or the right is lost.
//!
//! The camera goes through its points while the player flies ([`crate::powers`]): their unseen body
//! is brought along, so that the streets there are loaded. It waits on the first point for them, and
//! the picture is the same each time, for it depends on the points and the time gone alone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

use seventh_proto::world::{Sky, WEATHERS};

use crate::natives::{Entity, Game, Shot};

/// F7: hides the interface and gives it back, or stops the camera.
pub const KEY: u8 = 0x76;
pub const MOST_POINTS: usize = 8;
pub const SECONDS: [u8; 10] = [2, 3, 4, 5, 6, 8, 10, 12, 15, 20];
const FIRST_SECONDS: u8 = 6;
pub const HOURS: [u8; 14] = [5, 6, 7, 8, 10, 12, 15, 17, 18, 19, 20, 21, 23, 2];
/// The names of [`WEATHERS`].
pub const SKIES: [&str; 9] = ["Grand soleil", "Dégagé", "Nuages", "Couvert", "Brouillard", "Bruine", "Pluie", "Orage", "Ouragan"];

/// On the first point before it goes, and on the last one.
const BEFORE_MS: u64 = 2_500;
const AFTER_MS: u64 = 1_000;
/// Part of the time in which it gets up to its pace, and as much to stop.
const RAMP: f32 = 0.25;
/// A turn of so many degrees counts as a metre, for a camera that only turns.
const DEGREES_M: f32 = 6.0;
/// The body is brought under the camera once it is this far from it.
const FOLLOWS_M: f32 = 2.0;
/// The game is told again: a script may have turned its HUD on.
const HUD_EVERY_MS: u64 = 500;

/// What the panel asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Hidden, or shown again; while the camera goes, it stops.
    Hide,
    Point,
    /// The last point goes.
    Undo,
    Seconds(u8),
    Play,
    /// `None`: the server's.
    Hour(Option<u8>),
    /// Which of [`WEATHERS`].
    Weather(Option<u8>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub hidden: bool,
    pub points: usize,
    pub seconds: u8,
    pub hour: Option<u8>,
    pub weather: Option<u8>,
}

impl Default for Shown {
    fn default() -> Shown {
        Shown { hidden: false, points: 0, seconds: FIRST_SECONDS, hour: None, weather: None }
    }
}

/// Between the panel's thread and the game's.
#[derive(Debug, Default)]
struct Board {
    cuts: Vec<Cut>,
    shown: Shown,
    said: Option<(String, bool)>,
}

static BOARD: Mutex<Option<Board>> = Mutex::new(None);
static HIDDEN: AtomicBool = AtomicBool::new(false);

fn board() -> MutexGuard<'static, Option<Board>> {
    BOARD.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn order(c: Cut) {
    board().get_or_insert_default().cuts.push(c);
}

pub(crate) fn shown() -> Shown {
    board().as_ref().map_or_else(Shown::default, |b| b.shown)
}

pub(crate) fn take_said() -> Option<(String, bool)> {
    board().as_mut()?.said.take()
}

pub(crate) fn take_cuts() -> Vec<Cut> {
    board().as_mut().map_or_else(Vec::new, |b| std::mem::take(&mut b.cuts))
}

/// Whether nothing of ours is drawn over the world. What one opens is shown all the same.
pub(crate) fn hides() -> bool {
    HIDDEN.load(Ordering::Relaxed) && !crate::homes::page::is_open()
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Here {
    /// The server says they are an administrator, and they are in the world.
    pub admin: bool,
    /// A loading, a menu, an interior, the drawing of a base: something else has the picture.
    pub busy: bool,
    pub flying: bool,
}

/// A place, pitch and yaw (degrees, the yaw never jumping from one point to the next).
type Knot = [f32; 5];

/// The way through the points.
#[derive(Debug)]
struct Way {
    knots: Vec<Knot>,
    /// How far along each is.
    at: Vec<f32>,
}

impl Way {
    fn through(points: &[Shot]) -> Way {
        let (mut knots, mut at): (Vec<Knot>, Vec<f32>) = (Vec::new(), Vec::new());
        for p in points {
            let yaw = knots.last().map_or(p.yaw, |k: &Knot| k[4] + (p.yaw - k[4] + 180.0).rem_euclid(360.0) - 180.0);
            let k = [p.pos[0], p.pos[1], p.pos[2], p.pitch, yaw];
            let gone = knots.last().map_or(0.0, |was| {
                let of = |r: std::ops::Range<usize>| r.map(|i| (k[i] - was[i]).powi(2)).sum::<f32>().sqrt();
                (of(0..3) + of(3..5) / DEGREES_M).max(0.01)
            });
            at.push(at.last().copied().unwrap_or(0.0) + gone);
            knots.push(k);
        }
        Way { knots, at }
    }

    fn slope(&self, i: usize) -> Knot {
        let of = |a: usize| std::array::from_fn(|k| (self.knots[a + 1][k] - self.knots[a][k]) / (self.at[a + 1] - self.at[a]));
        let last = self.knots.len() - 1;
        if i == 0 || i == last {
            return of(if i == 0 { 0 } else { last - 1 });
        }
        let (a, b): (Knot, Knot) = (of(i - 1), of(i));
        let (before, after) = (self.at[i] - self.at[i - 1], self.at[i + 1] - self.at[i]);
        std::array::from_fn(|k| (a[k] * after + b[k] * before) / (before + after))
    }

    /// `part` of the way, 0 to 1. There are two points at least.
    fn shot(&self, part: f32, fov: Option<f32>) -> Shot {
        let last = self.knots.len() - 1;
        let d = part.clamp(0.0, 1.0) * self.at[last];
        let i = (1..last).take_while(|&i| self.at[i] <= d).count();
        let h = self.at[i + 1] - self.at[i];
        let t = ((d - self.at[i]) / h).clamp(0.0, 1.0);
        let (t2, t3) = (t * t, t * t * t);
        let (ma, mb) = (self.slope(i), self.slope(i + 1));
        let v: Knot = std::array::from_fn(|k| {
            (2.0 * t3 - 3.0 * t2 + 1.0) * self.knots[i][k]
                + (t3 - 2.0 * t2 + t) * h * ma[k]
                + (3.0 * t2 - 2.0 * t3) * self.knots[i + 1][k]
                + (t3 - t2) * h * mb[k]
        });
        Shot { pos: [v[0], v[1], v[2]], pitch: v[3].clamp(-89.0, 89.0), yaw: v[4], fov }
    }
}

/// How far along it is after a part of the time: up to its pace, on at it, and to a stop.
fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let pace = 1.0 / (1.0 - RAMP);
    if t < RAMP {
        pace * t * t / (2.0 * RAMP)
    } else if t > 1.0 - RAMP {
        1.0 - pace * (1.0 - t).powi(2) / (2.0 * RAMP)
    } else {
        pace * (t - RAMP / 2.0)
    }
}

#[derive(Debug)]
struct Roll {
    way: Way,
    fov: Option<f32>,
    since: u64,
    lasts: u64,
}

#[derive(Debug, Default)]
pub struct Films {
    points: Vec<(Shot, Option<f32>)>,
    seconds: Option<u8>,
    hidden: bool,
    hour: Option<u8>,
    weather: Option<u8>,
    roll: Option<Roll>,
    /// When the game's HUD was last told to be off; `None`: it is the game's.
    hud_off: Option<u64>,
    said: Option<(String, bool)>,
}

impl Films {
    /// The camera goes through its points: the hands do nothing.
    pub fn rolls(&self) -> bool {
        self.roll.is_some()
    }

    fn say(&mut self, text: &str, good: bool) {
        self.said = Some((text.into(), good));
    }

    fn veiled(&self) -> bool {
        self.hidden || self.roll.is_some()
    }

    /// Once a frame, after the flight's step, wherever the player is.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>, here: Here, cuts: Vec<Cut>) {
        if !here.admin {
            self.cut(g);
            (self.points, self.hidden, self.hour, self.weather) = Default::default();
        } else {
            for c in cuts {
                self.obey(g, now, here, c);
            }
        }
        if here.busy {
            self.hidden = false;
        }
        if here.busy || !here.flying {
            self.cut(g);
        }
        self.go_on(g, now, ped);
        self.veil(g, now);
    }

    /// The game's own camera again, if it was not.
    fn cut(&mut self, g: &mut impl Game) {
        if self.roll.take().is_some() {
            g.film(None);
        }
    }

    fn obey(&mut self, g: &mut impl Game, now: u64, here: Here, c: Cut) {
        match c {
            Cut::Hide if self.roll.is_some() => self.cut(g),
            Cut::Hide => self.hidden = !self.hidden,
            Cut::Seconds(s) => self.seconds = Some(s),
            Cut::Hour(h) => self.hour = h,
            Cut::Weather(w) => self.weather = w,
            Cut::Undo => {
                self.points.pop();
            }
            Cut::Point | Cut::Play if here.busy => self.say("Sors d'abord d'ici.", false),
            Cut::Point | Cut::Play if !here.flying => self.say("Active d'abord le vol libre.", false),
            Cut::Point | Cut::Play if self.roll.is_some() => {}
            Cut::Point if self.points.len() >= MOST_POINTS => self.say("8 points au plus : retire le dernier.", false),
            Cut::Point => {
                let Some((pos, rot)) = g.view().filter(|(p, r)| p.iter().chain(r).all(|v| v.is_finite())) else {
                    return self.say("Attends un instant.", false);
                };
                let shot = Shot { pos, pitch: rot[0].to_degrees(), yaw: rot[2].to_degrees(), fov: None };
                self.points.push((shot, g.lens()));
                self.say(&format!("Point {} posé.", self.points.len()), true);
            }
            Cut::Play if self.points.len() < 2 => self.say("Pose au moins 2 points.", false),
            Cut::Play => {
                let way = Way::through(&self.points.iter().map(|p| p.0).collect::<Vec<_>>());
                let lasts = u64::from(self.seconds.unwrap_or(FIRST_SECONDS)) * 1_000;
                tracing::info!("online: film: the camera goes through {} points in {lasts} ms", self.points.len());
                self.roll = Some(Roll { way, fov: self.points[0].1, since: now, lasts });
            }
        }
    }

    fn go_on(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>) {
        let Some(r) = &self.roll else { return };
        let gone = now.saturating_sub(r.since);
        if gone >= BEFORE_MS + r.lasts + AFTER_MS {
            return self.cut(g);
        }
        let shot = r.way.shot(eased(gone.saturating_sub(BEFORE_MS) as f32 / r.lasts as f32), r.fov);
        g.film(Some(shot));
        let Some(ped) = ped else { return };
        if g.coords(ped).is_none_or(|at| (0..3).map(|k| (at[k] - shot.pos[k]).powi(2)).sum::<f32>() > FOLLOWS_M * FOLLOWS_M) {
            g.want_ground(shot.pos);
            g.set_velocity(ped, [0.0; 3]);
            g.set_coords_no_offset(ped, shot.pos);
        }
    }

    fn veil(&mut self, g: &mut impl Game, now: u64) {
        let off = self.veiled();
        if off && self.hud_off.is_none_or(|at| now.saturating_sub(at) >= HUD_EVERY_MS) {
            g.hud(false);
            self.hud_off = Some(now);
        } else if !off && self.hud_off.take().is_some() {
            g.hud(true);
        }
    }

    /// For the panel and the picture, after a step.
    pub fn show(&mut self) {
        HIDDEN.store(self.veiled(), Ordering::Relaxed);
        let mut b = board();
        // Nobody ever asked for anything: nothing to say.
        let Some(b) = b.as_mut() else { return };
        b.shown = Shown {
            hidden: self.hidden,
            points: self.points.len(),
            seconds: self.seconds.unwrap_or(FIRST_SECONDS),
            hour: self.hour,
            weather: self.weather,
        };
        if let Some(said) = self.said.take() {
            b.said = Some(said);
        }
    }

    /// The server's sky at `t`, or what was chosen instead of its hour or its weather.
    pub fn sky(&self, server: Option<&Sky>, t: Option<u32>) -> Option<Sky> {
        let mut sky = *server?;
        if let (Some(h), Some(t)) = (self.hour, t) {
            (sky.clock, sky.second) = (t, u32::from(h) * 3_600);
        }
        if let Some((_, w)) = self.weather.and_then(|w| WEATHERS.get(usize::from(w))) {
            (sky.from, sky.to) = (*w, *w);
        }
        Some(sky)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const ME: Entity = [0x5EED, 1];
    const FLIES: Here = Here { admin: true, busy: false, flying: true };

    fn at(x: f32, y: f32, yaw: f32) -> Shot {
        Shot { pos: [x, y, 50.0], pitch: -10.0, yaw, fov: None }
    }

    #[test]
    fn it_goes_through_its_points_and_never_jumps() {
        let points = [at(0.0, 0.0, 170.0), at(20.0, 5.0, -170.0), at(30.0, 40.0, -90.0), at(30.0, 40.0, 0.0)];
        let way = Way::through(&points);
        for (p, d) in points.iter().zip(&way.at) {
            let s = way.shot(d / way.at[3], None);
            assert!((0..3).all(|k| (s.pos[k] - p.pos[k]).abs() < 0.02), "{s:?} {p:?}");
            assert!(((s.yaw - p.yaw + 180.0).rem_euclid(360.0) - 180.0).abs() < 0.1, "{s:?} {p:?}");
        }
        let mut was = way.shot(0.0, None);
        for i in 1..=1_000 {
            let s = way.shot(eased(i as f32 / 1_000.0), None);
            assert!((0..3).all(|k| (s.pos[k] - was.pos[k]).abs() < 0.3) && (s.yaw - was.yaw).abs() < 1.0, "{i}: {was:?} {s:?}");
            was = s;
        }
    }

    #[test]
    fn it_starts_and_stops_softly() {
        assert_eq!((eased(0.0), eased(1.0)), (0.0, 1.0));
        assert!((eased(0.5) - 0.5).abs() < 1e-6);
        assert!(eased(0.01) < 0.001 && eased(0.99) > 0.999);
        let steps: Vec<f32> = (0..100).map(|i| eased((i + 1) as f32 / 100.0) - eased(i as f32 / 100.0)).collect();
        assert!(steps.iter().all(|s| *s > 0.0) && steps.windows(2).all(|w| (w[1] - w[0]).abs() < 6e-4), "{steps:?}");
    }

    fn two_points() -> (Films, FakeGame) {
        let (mut f, mut g) = (Films::default(), FakeGame::in_world());
        for x in [0.0, 60.0] {
            g.view = Some(([x, 0.0, 80.0], [-0.2, 0.0, 0.5]));
            f.step(&mut g, 0, Some(ME), FLIES, vec![Cut::Point]);
        }
        (f, g)
    }

    #[test]
    fn the_same_way_twice_gives_the_same_picture_without_interface() {
        let (mut f, mut g) = two_points();
        let run = |f: &mut Films, g: &mut FakeGame, from: u64| {
            f.step(g, from, Some(ME), FLIES, vec![Cut::Seconds(4), Cut::Play]);
            let mut shots = Vec::new();
            for t in (0..8_000).step_by(16) {
                f.step(g, from + t, Some(ME), FLIES, vec![]);
                if f.rolls() {
                    assert!(f.veiled() && !g.hud);
                    let shot = g.shot.expect("a camera");
                    let body = g.coords(ME).unwrap();
                    assert!((0..3).all(|k| (body[k] - shot.pos[k]).abs() <= FOLLOWS_M));
                    shots.push(shot);
                }
            }
            assert!(!f.rolls() && g.shot.is_none() && g.hud && !f.hidden);
            shots
        };
        let first = run(&mut f, &mut g, 10_000);
        assert_eq!(first, run(&mut f, &mut g, 90_000));
        assert_eq!((first[0].pos[0], first.last().unwrap().pos[0]), (0.0, 60.0));
        assert!((first[0].pitch + 0.2_f32.to_degrees()).abs() < 1e-3);
    }

    #[test]
    fn nothing_is_left_of_it_when_the_flight_or_the_connection_ends() {
        let (mut f, mut g) = two_points();
        f.step(&mut g, 100, Some(ME), FLIES, vec![Cut::Play]);
        assert!(g.shot.is_some());
        f.step(&mut g, 200, Some(ME), Here { flying: false, ..FLIES }, vec![]);
        assert!(g.shot.is_none() && g.hud && f.points.len() == 2);
        // F7 stops the camera and gives the interface back; pressed again it hides it.
        f.step(&mut g, 300, Some(ME), FLIES, vec![Cut::Play]);
        f.step(&mut g, 400, Some(ME), FLIES, vec![Cut::Hide]);
        assert!(!f.rolls() && g.hud);
        f.step(&mut g, 500, Some(ME), FLIES, vec![Cut::Hide, Cut::Hour(Some(5)), Cut::Weather(Some(6))]);
        assert!(!g.hud);
        // A script turned it on again.
        g.hud = true;
        f.step(&mut g, 1_100, Some(ME), FLIES, vec![]);
        assert!(!g.hud);
        f.step(&mut g, 1_200, None, Here::default(), vec![Cut::Hide]);
        assert!(g.hud && !f.veiled() && f.points.is_empty() && f.hour.is_none() && f.weather.is_none());
    }

    #[test]
    fn it_wants_a_flight_and_points() {
        let (mut f, mut g) = (Films::default(), FakeGame::in_world());
        g.view = Some(([0.0; 3], [0.0; 3]));
        let mut said = |f: &mut Films, here: Here, c: Cut| {
            f.step(&mut g, 0, Some(ME), here, vec![c]);
            f.said.take().map_or(String::new(), |s| s.0)
        };
        assert_eq!(said(&mut f, Here { flying: false, ..FLIES }, Cut::Point), "Active d'abord le vol libre.");
        assert_eq!(said(&mut f, FLIES, Cut::Play), "Pose au moins 2 points.");
        for n in 1..=MOST_POINTS {
            assert_eq!(said(&mut f, FLIES, Cut::Point), format!("Point {n} posé."));
        }
        assert_eq!(said(&mut f, FLIES, Cut::Point), "8 points au plus : retire le dernier.");
        said(&mut f, FLIES, Cut::Undo);
        assert_eq!(f.points.len(), MOST_POINTS - 1);
    }

    #[test]
    fn an_hour_and_a_weather_of_ones_own_and_the_servers_again() {
        let server = Sky { clock: 0, second: 12 * 3_600, minute_ms: 2_000, from: WEATHERS[1].1, to: WEATHERS[2].1, since: 0, lasts: 9_000 };
        let mut f = Films::default();
        assert_eq!(f.sky(Some(&server), Some(5_000)), Some(server));
        (f.hour, f.weather) = (Some(5), Some(6));
        for t in [5_000, 500_000] {
            let sky = f.sky(Some(&server), Some(t)).unwrap();
            assert_eq!((sky.second_at(t), sky.part_at(t), sky.to), (5 * 3_600, 1.0, WEATHERS[6].1));
        }
        (f.hour, f.weather) = (None, None);
        assert_eq!(f.sky(Some(&server), Some(5_000)), Some(server));
        assert_eq!(SKIES.len(), WEATHERS.len());
        assert!(f.sky(None, None).is_none());
    }
}
