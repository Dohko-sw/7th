//! The circles on the ground at the shops, the services and the cash machines: standing in one,
//! and only there, one is served ([`crate::shops`]).
//!
//! The mark is the game's own (`_CREATE_MARKER`: a cylinder with a ring on the ground). Where the
//! game refuses one, a ring of ours is drawn over the picture at the same place. How the command
//! is called, its models and its limits: FasterMP (GPL-3.0, `mods/sixm/src/script_markers.rs`,
//! `world_markers.rs`).
//!
//! A shop's circle is inside, in front of its seller ([`crate::sellers`]), never at the point
//! itself, its door.
//!
//! `/boutique` moves the nearest shop's circle to the player's feet, for one that cannot be
//! reached; where they were moved to is kept in a file of the player's.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use larp_ui::views::Painter;

use crate::atlas::{Kind, Spot};
use crate::atlas_places::PLACES;
use crate::natives::Game;
use crate::ui::CameraPose;

/// A mark is made within this distance and taken down past the other.
const SHOW_M: f32 = 45.0;
const KEEP_M: f32 = 60.0;
const HIGH_M: f32 = 12.0;
/// The game holds few of them; and how many are asked for at one look.
const MOST: usize = 12;
const AT_ONCE: usize = 2;
const REFUSED_MS: u64 = 2_000;
/// Without ground under a point after this long, the point's own height is taken.
const GROUND_MS: u64 = 2_500;
/// Once in, one step more before it is left.
const OUT_M: f32 = 0.4;
/// The player's middle is about this far over their feet.
const FEET_M: f32 = 1.0;
const TALL_M: f32 = 2.5;
const RING: usize = 40;

/// Where something is sold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    pub kind: Kind,
    pub at: [f32; 3],
    /// Where one is served, once it is known.
    pub stand: Option<[f32; 3]>,
}

impl Point {
    /// Where its circle is, unless the player moved it.
    pub(crate) fn spot(&self) -> [f32; 3] {
        self.stand.unwrap_or(self.at)
    }
}

pub(crate) fn radius(kind: Kind) -> f32 {
    match kind {
        Kind::Paint | Kind::Garage => 4.0,
        _ => 1.5,
    }
}

/// The game's table and ours put one shop at two points this near.
fn same(kind: Kind) -> f32 {
    if kind == Kind::Machine { 6.0 } else { 40.0 }
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Every point that `sells`, once: the game's own, the cash machines seen, then ours where there is
/// none.
pub(crate) fn points(spots: &[Spot], machines: &[[f32; 3]], sells: impl Fn(Kind) -> bool) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    let near = |out: &[Point], p: &Point, m: f32| {
        out.iter().any(|o| o.kind == p.kind && flat(o.at, p.at) < m && (o.at[2] - p.at[2]).abs() < HIGH_M)
    };
    let seen = machines.iter().map(|&at| Point { kind: Kind::Machine, at, stand: None });
    for p in spots.iter().map(|s| Point { kind: s.kind, at: s.at, stand: None }).chain(seen).filter(|p| sells(p.kind)) {
        if !near(&out, &p, 2.0 * radius(p.kind)) {
            out.push(p);
        }
    }
    let theirs = out.len();
    for p in PLACES.iter().filter(|p| sells(p.0)).flat_map(|&(kind, at)| at.iter().map(move |&at| Point { kind, at, stand: None })) {
        if !near(&out[..theirs], &p, same(p.kind)) {
            out.push(p);
        }
    }
    out
}

#[derive(Debug)]
struct Live {
    point: Point,
    /// On the ground.
    at: [f32; 3],
    /// The game's mark; none: ours is drawn.
    mark: Option<i32>,
}

/// Points whose circle the player put elsewhere: from, to.
type Moved = Vec<([f32; 3], [f32; 3])>;

#[derive(Debug, Default)]
pub(crate) struct Circles {
    live: Vec<Live>,
    /// Marks to take down that belong to nothing any more.
    old: Vec<i32>,
    wait: u64,
    /// A point near by with no ground found under it, since when.
    groundless: Vec<(Point, u64)>,
    inside: Option<Point>,
    moved: Option<Moved>,
    said: bool,
}

static FILE: OnceLock<PathBuf> = OnceLock::new();
/// The rings the game would not draw, for the overlay: where and how wide.
static OURS: Mutex<Vec<([f32; 3], f32)>> = Mutex::new(Vec::new());

/// Where the circles the player moved are kept.
pub fn keep_in(file: PathBuf) {
    let _ = FILE.set(file);
}

fn read_moved(text: &str) -> Moved {
    text.lines()
        .filter_map(|l| {
            let v: Vec<f32> = l.split_whitespace().map_while(|w| w.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
            let [a, b, c, x, y, z] = v[..] else { return None };
            Some(([a, b, c], [x, y, z]))
        })
        .collect()
}

fn write_moved(moved: &Moved) -> String {
    moved.iter().map(|([a, b, c], [x, y, z])| format!("{a} {b} {c} {x} {y} {z}\n")).collect()
}

impl Circles {
    fn moved(&mut self) -> &mut Moved {
        self.moved.get_or_insert_with(|| {
            FILE.get().and_then(|f| std::fs::read_to_string(f).ok()).map_or_else(Vec::new, |t| read_moved(&t))
        })
    }

    pub(crate) fn is_moved(&mut self, p: &Point) -> bool {
        self.moved().iter().any(|m| m.0 == p.at)
    }

    /// Where a point's circle is.
    fn place(&mut self, p: &Point) -> [f32; 3] {
        self.moved().iter().find(|m| m.0 == p.at).map_or_else(|| p.spot(), |m| m.1)
    }

    /// The circle of the nearest of `points` within `reach` comes to the player's feet.
    pub(crate) fn bring(&mut self, points: &[Point], pos: [f32; 3], reach: f32) -> Option<Kind> {
        // By its door or by its circle.
        let far = |p: &Point| flat(p.at, pos).min(flat(p.spot(), pos));
        let near = |p: &&Point| far(p) <= reach && (p.at[2] - pos[2]).abs() <= HIGH_M;
        let p = *points.iter().filter(near).min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let to = [pos[0], pos[1], pos[2] - FEET_M];
        tracing::info!("online: the circle of the {:?} at {:?} is moved to {to:?}", p.kind, p.at);
        let moved = self.moved();
        moved.retain(|m| m.0 != p.at);
        moved.push((p.at, to));
        if let Some(f) = FILE.get()
            && let Err(e) = std::fs::write(f, write_moved(moved))
        {
            tracing::warn!("online: the moved circle is not kept: {e}");
        }
        if let Some(i) = self.live.iter().position(|l| l.point == p) {
            self.old.extend(self.live.remove(i).mark);
        }
        Some(p.kind)
    }

    /// Every mark goes: at the next step, or with the world they were in.
    pub(crate) fn forget(&mut self, world_gone: bool) {
        self.old.extend(self.live.drain(..).filter_map(|l| l.mark));
        if world_gone {
            self.old.clear();
        }
        self.inside = None;
        self.groundless.clear();
        OURS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// The marks around the player, and the point whose circle they stand in.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, pos: [f32; 3], points: &[Point], show: bool) -> Option<Point> {
        if !show {
            self.forget(false);
        }
        for mark in std::mem::take(&mut self.old) {
            g.unmark(mark);
        }
        if !show {
            return None;
        }
        self.live.retain(|l| {
            let stays = flat(l.at, pos) <= KEEP_M && points.contains(&l.point);
            if let (false, Some(mark)) = (stays, l.mark) {
                g.unmark(mark);
            }
            stays
        });
        let mut near: Vec<(f32, Point, [f32; 3])> = Vec::new();
        for p in points.iter().filter(|p| flat(p.at, pos).min(flat(p.spot(), pos)) <= KEEP_M) {
            let at = self.place(p);
            let far = flat(at, pos);
            if far <= SHOW_M && (at[2] - pos[2]).abs() <= HIGH_M && !self.live.iter().any(|l| l.point == *p) {
                near.push((far, *p, at));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.groundless.retain(|g| near.iter().any(|n| n.1 == g.0));
        let mut made = 0;
        for (_, point, at) in near {
            if made == AT_ONCE || self.live.len() == MOST || now < self.wait {
                break;
            }
            let Some(at) = self.on_ground(g, now, point, at) else { continue };
            made += 1;
            let mark = g.mark(at, radius(point.kind));
            if mark.is_none() {
                self.wait = now + REFUSED_MS;
            }
            if !std::mem::replace(&mut self.said, true) {
                let how = if mark.is_some() { "the game's own mark" } else { "refused by the game: drawn over the picture" };
                tracing::info!("online: the first circle on the ground ({:?}): {how}", point.kind);
            }
            self.live.push(Live { point, at, mark });
        }
        *OURS.lock().unwrap_or_else(|e| e.into_inner()) =
            self.live.iter().filter(|l| l.mark.is_none()).map(|l| (l.at, radius(l.point.kind))).collect();
        let within = |l: &&Live, more: f32| {
            flat(l.at, pos) <= radius(l.point.kind) + more && (pos[2] - FEET_M - l.at[2]).abs() <= TALL_M
        };
        // The one the player is in already, else the nearest.
        let was = self.inside;
        let stays = self.live.iter().find(|l| Some(l.point) == was && within(l, OUT_M));
        let new = || {
            let all = self.live.iter().filter(|l| within(l, 0.0));
            all.min_by(|a, b| flat(a.at, pos).total_cmp(&flat(b.at, pos)))
        };
        self.inside = stays.or_else(new).map(|l| l.point);
        self.inside
    }

    fn on_ground(&mut self, g: &mut impl Game, now: u64, p: Point, at: [f32; 3]) -> Option<[f32; 3]> {
        let found = g.ground([at[0], at[1], at[2] + 1.0]).filter(|z| (-4.0..=1.0).contains(&(z - at[2])));
        if let Some(z) = found {
            return Some([at[0], at[1], z]);
        }
        let since = match self.groundless.iter().find(|g| g.0 == p) {
            Some(g) => g.1,
            None => {
                self.groundless.push((p, now));
                now
            }
        };
        (now - since >= GROUND_MS).then_some(at)
    }
}

/// The rings the game did not draw.
pub(crate) fn paint(p: &mut Painter, cam: &CameraPose, w: f32, h: f32) {
    let ours = OURS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for (at, r) in ours {
        let far = (0..3).map(|i| (cam.matrix[3][i] - at[i]).powi(2)).sum::<f32>().sqrt();
        if far > 30.0 {
            continue;
        }
        let width = (26.0f32 / far.max(2.0)).clamp(1.5, 7.0);
        let spot = |i: usize| {
            let (s, c) = (i as f32 / RING as f32 * std::f32::consts::TAU).sin_cos();
            let (x, y) = crate::ui::world_to_screen(cam, [at[0] + r * c, at[1] + r * s, at[2] + 0.05])?;
            ((-0.5..=1.5).contains(&x) && (-0.5..=1.5).contains(&y)).then_some([x * w, y * h])
        };
        for i in 0..RING {
            if let (Some(a), Some(b)) = (spot(i), spot(i + 1)) {
                p.segment(a, b, width, crate::look::BLUE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const AT: [f32; 3] = [15_000.0, 15_000.0, 10.0];
    const SHOP: Point = Point { kind: Kind::Guns, at: AT, stand: None };

    fn by(x: f32) -> [f32; 3] {
        [AT[0] + x, AT[1], AT[2] + 1.0]
    }

    #[test]
    fn one_is_in_a_circle_only_within_it() {
        let (mut g, mut c) = (FakeGame::in_world(), Circles::default());
        g.ground = Some(9.8);
        assert_eq!(c.step(&mut g, 0, by(100.0), &[SHOP], true), None);
        assert!(g.marks.is_empty(), "too far to be seen");
        assert_eq!(c.step(&mut g, 250, by(20.0), &[SHOP], true), None);
        assert_eq!(g.marks.values().copied().collect::<Vec<_>>(), [([AT[0], AT[1], 9.8], 1.5)]);
        for (x, inside) in [(1.8, false), (1.4, true), (1.8, true), (2.0, false), (1.8, false)] {
            assert_eq!(c.step(&mut g, 500, by(x), &[SHOP], true).is_some(), inside, "{x}");
        }
        assert_eq!(c.step(&mut g, 600, [AT[0], AT[1], 16.0], &[SHOP], true), None, "on the floor above");
        assert_eq!(c.step(&mut g, 700, by(0.0), &[SHOP], true), Some(SHOP));
        assert_eq!(c.step(&mut g, 800, by(0.0), &[SHOP], false), None, "the map is open");
        assert!(g.marks.is_empty());
        c.step(&mut g, 900, by(0.0), &[SHOP], true);
        assert_eq!(g.marks.len(), 1);
        c.step(&mut g, 950, by(70.0), &[SHOP], true);
        assert!(g.marks.is_empty(), "far again");
    }

    #[test]
    fn a_shop_serves_without_the_games_mark_or_ground() {
        let (mut g, mut c) = (FakeGame::in_world(), Circles::default());
        g.no_marks = true;
        assert_eq!(c.step(&mut g, 0, by(0.0), &[SHOP], true), None, "the ground may still come");
        assert_eq!(c.step(&mut g, 2_500, by(0.0), &[SHOP], true), Some(SHOP));
        assert!(c.live[0].mark.is_none());
        c.forget(true);
        assert!(c.live.is_empty() && c.old.is_empty());
    }

    #[test]
    fn a_circle_is_brought_to_the_players_feet_and_stays_there() {
        let (mut g, mut c) = (FakeGame::in_world(), Circles::default());
        c.moved = Some(Vec::new());
        g.ground = Some(10.0);
        c.step(&mut g, 0, by(8.0), &[SHOP], true);
        assert_eq!(c.bring(&[SHOP], by(200.0), 20.0), None);
        assert_eq!(c.bring(&[SHOP], by(8.0), 20.0), Some(Kind::Guns));
        assert_eq!(c.step(&mut g, 250, by(8.0), &[SHOP], true), Some(SHOP));
        assert_eq!(g.marks.len(), 1, "the old one is gone");
        assert_eq!(c.step(&mut g, 500, by(0.0), &[SHOP], true), None);
        assert_eq!(read_moved(&write_moved(c.moved())), *c.moved());
        assert_eq!(read_moved("1 2 3\nno\n1 2 3 4 5 NaN\n"), []);
    }

    #[test]
    fn a_shop_both_tables_know_has_one_circle() {
        let (kind, at) = PLACES.iter().find(|p| p.0 == Kind::Guns).map(|p| (p.0, p.1[0])).unwrap();
        let all = points(&[], &[], |k| k == Kind::Guns).len();
        assert!(all >= 10);
        let spot = |x: f32| Spot { name: 7, kind, at: [at[0] + x, at[1], at[2]] };
        assert_eq!(points(&[spot(6.0), spot(6.5)], &[[0.0; 3]], |k| k == Kind::Guns).len(), all);
        assert_eq!(points(&[spot(6.0)], &[], |k| k == Kind::Guns)[0].at, spot(6.0).at, "the game's");
        assert!(points(&[spot(6.0)], &[], |_| false).is_empty());
    }
}
