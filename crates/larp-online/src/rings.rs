//! The points on the ground where a key does something: shops, services, homes, garages. Each is a
//! small flat ring of dashes that lies still on the ground, faint; it lights up once one is close
//! enough for the key, which is a little wider than the ring.
//!
//! It is drawn over the picture, where nothing of the world hides anything. So the dashes behind a
//! wall, a vehicle or the player's own body are found with the game's sight test, a few of them
//! each frame, and fade away. The call: FasterMP (GPL-3.0, `mods/sixm/src/raycast.rs`).

use std::sync::{Mutex, MutexGuard};

use larp_ui::theme::Rgba;
use larp_ui::views::Painter;

use crate::look;
use crate::natives::Game;
use crate::ui::CameraPose;

/// Drawn from here on, more and more, and whole from the other.
const FAR_M: f32 = 26.0;
const WHOLE_M: f32 = 16.0;
/// Around a ring: where the ground is measured, and where the sight is tested.
const PARTS: usize = 24;
/// Sight tests in one frame, all rings together.
const TESTS: usize = 8;
const OVER_GROUND_M: f32 = 0.04;
/// The sight ends this much before the ground: it would hit that.
const SHORT_M: f32 = 0.12;
/// The ground of one part is not this far from the middle's: a step down, a hole, a roof.
const STEP_M: f32 = 0.6;
/// A dash and the gap after it, and how wide it is.
const DASH_M: f32 = 0.33;
const FULL: f32 = 0.58;
const WIDE_M: f32 = 0.04;
/// How wide a ring is drawn, for who walks and for a vehicle.
const SMALL_M: f32 = 0.42;
const CAR_M: f32 = 1.0;
/// Wider than this it is drawn as wide as it is, and seen from farther away: one drives into it.
const DRIVES_M: f32 = 5.0;
const FARTHER: f32 = 3.0;
/// The key works farther than this only at the points of vehicles.
const WALKS_M: f32 = 1.5;
/// How much of it covers the ground, and once one is there.
const FAINT: f32 = 0.42;
const LIT: f32 = 0.68;
const FADE_MS: f32 = 160.0;
/// Pieces of one dash, to follow the curve.
const PIECES: usize = 3;

/// Whose points they are: each tells its own, all of them, whenever they change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    Shops,
    Homes,
    Rob,
    /// While there is a game of it, no others are drawn.
    Heist,
    /// The drop point of a delivery.
    Haul,
}

/// A point: its middle on the ground, and how near one has to be.
pub(crate) type Spot = ([f32; 3], f32);

#[derive(Clone, Debug)]
struct Ring {
    by: By,
    at: [f32; 3],
    wide: f32,
    /// The height of the ground at each part, once measured.
    ground: Option<[f32; PARTS]>,
    seen: [bool; PARTS],
    /// What is shown of each part, 0 to 1, going towards `seen`.
    shown: [f32; PARTS],
    next: usize,
    inside: bool,
    /// How much it is lit, 0 to 1.
    lit: f32,
}

#[derive(Debug, Default)]
struct All {
    rings: Vec<Ring>,
    at: u64,
}

#[cfg(not(test))]
fn all() -> MutexGuard<'static, All> {
    static ALL: Mutex<All> = Mutex::new(All { rings: Vec::new(), at: 0 });
    ALL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Each test has its own.
#[cfg(test)]
fn all() -> MutexGuard<'static, All> {
    thread_local!(static ALL: &'static Mutex<All> = Box::leak(Box::default()));
    ALL.with(|a| *a).lock().unwrap_or_else(|e| e.into_inner())
}

/// The points of one of them, from now on.
pub(crate) fn set(by: By, spots: &[Spot]) {
    let mut a = all();
    a.rings.retain(|r| r.by != by || spots.contains(&(r.at, r.wide)));
    for &(at, wide) in spots {
        if !a.rings.iter().any(|r| r.by == by && (r.at, r.wide) == (at, wide)) {
            let (seen, shown) = ([false; PARTS], [0.0; PARTS]);
            a.rings.push(Ring { by, at, wide, ground: None, seen, shown, next: 0, inside: false, lit: 0.0 });
        }
    }
}

#[cfg(test)]
pub(crate) fn of(by: By) -> Vec<Spot> {
    all().rings.iter().filter(|r| r.by == by).map(|r| (r.at, r.wide)).collect()
}

fn round(i: f32) -> (f32, f32) {
    (i / PARTS as f32 * std::f32::consts::TAU).sin_cos()
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

impl Ring {
    /// As it is drawn.
    fn radius(&self) -> f32 {
        match self.wide {
            w if w > DRIVES_M => w,
            w if w > WALKS_M => CAR_M,
            _ => SMALL_M,
        }
    }

    /// How many times farther, and how far from its middle the ground may be.
    fn large(&self) -> (f32, f32) {
        if self.wide > DRIVES_M { (FARTHER, 4.0 * STEP_M) } else { (1.0, STEP_M) }
    }

    /// From an eye, as if it were a small one.
    fn off(&self, eye: [f32; 3]) -> f32 {
        far(self.at, eye) / self.large().0
    }

    /// On the ring, at `i` parts of [`PARTS`] around it.
    fn on(&self, i: f32, more: f32) -> [f32; 3] {
        let (s, c) = round(i);
        let (a, part) = (i.rem_euclid(PARTS as f32) as usize % PARTS, i.rem_euclid(1.0));
        let z = self.ground.map_or(self.at[2], |g| g[a] + (g[(a + 1) % PARTS] - g[a]) * part);
        let r = self.radius() + more;
        [self.at[0] + r * c, self.at[1] + r * s, z + OVER_GROUND_M]
    }

    fn shows(&self, i: f32) -> f32 {
        let (a, part) = (i.rem_euclid(PARTS as f32) as usize % PARTS, i.rem_euclid(1.0));
        self.shown[a] + (self.shown[(a + 1) % PARTS] - self.shown[a]) * part
    }
}

/// One frame of the game: the ground under them, and what is seen of them from the camera.
pub(crate) fn step(g: &mut impl Game, now: u64, feet: [f32; 3]) {
    let mut a = all();
    let ms = now.saturating_sub(std::mem::replace(&mut a.at, now)).min(100) as f32;
    let Some((eye, _)) = g.view() else { return };
    let mut near: Vec<(f32, usize)> = a.rings.iter().enumerate().map(|(i, r)| (r.off(eye), i)).filter(|n| n.0 < FAR_M).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut tests = TESTS;
    let mut measured = false;
    for (n, &(_, i)) in near.iter().enumerate() {
        let r = &mut a.rings[i];
        if r.ground.is_none() && !std::mem::replace(&mut measured, true) {
            let (wide, step) = (r.radius(), r.large().1);
            r.ground = Some(std::array::from_fn(|k| {
                let (s, c) = round(k as f32);
                let from = [r.at[0] + wide * c, r.at[1] + wide * s, r.at[2] + step];
                g.ground(from).filter(|z| (z - r.at[2]).abs() <= step).unwrap_or(r.at[2])
            }));
        }
        // The nearest gets half of what is left, so that every one of them has some.
        let some = if n + 1 == near.len() { tests } else { tests.div_ceil(2) };
        tests -= some;
        for _ in 0..some {
            // Far from the last one, for the whole ring to come at once and not one part after another.
            r.next = (r.next + 7) % PARTS;
            let to = r.on(r.next as f32, 0.0);
            let long = far(eye, to);
            let short = (1.0 - SHORT_M / long.max(SHORT_M)).max(0.0);
            let to = std::array::from_fn(|k| eye[k] + (to[k] - eye[k]) * short);
            // One that cannot be told is shown.
            r.seen[r.next] = g.sees(eye, to).unwrap_or(true);
        }
        r.inside = (feet[0] - r.at[0]).hypot(feet[1] - r.at[1]) <= r.wide && (feet[2] - r.at[2]).abs() < 2.0;
        let step = ms / FADE_MS;
        for k in 0..PARTS {
            let to = f32::from(u8::from(r.seen[k]));
            r.shown[k] += (to - r.shown[k]).clamp(-step, step);
        }
        r.lit += (f32::from(u8::from(r.inside)) - r.lit).clamp(-step, step);
    }
}

fn mixed(a: Rgba, b: Rgba, t: f32, alpha: f32) -> Rgba {
    let of = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Rgba { r: of(a.r, b.r), g: of(a.g, b.g), b: of(a.b, b.b), a: (255.0 * alpha.clamp(0.0, 1.0)) as u8 }
}

/// How wide a flat band is on the picture across the way `a` to `b`, seen as it lies.
fn across(a: [f32; 2], b: [f32; 2], inner: [f32; 2], outer: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx.hypot(dy).max(0.001);
    ((outer[0] - inner[0]) * dy - (outer[1] - inner[1]) * dx).abs() / long
}

pub(crate) fn paint(p: &mut Painter, cam: &CameraPose, w: f32, h: f32) {
    let mut rings: Vec<Ring> = all().rings.clone();
    if rings.iter().any(|r| r.by == By::Heist) {
        rings.retain(|r| r.by == By::Heist);
    }
    let eye = [cam.matrix[3][0], cam.matrix[3][1], cam.matrix[3][2]];
    let on_picture = |at: [f32; 3]| {
        let (x, y) = crate::ui::world_to_screen(cam, at)?;
        ((-0.3..=1.3).contains(&x) && (-0.3..=1.3).contains(&y)).then_some([x * w, y * h])
    };
    for r in &rings {
        let whole = ((FAR_M - r.off(eye)) / (FAR_M - WHOLE_M)).clamp(0.0, 1.0);
        if whole <= 0.0 || r.ground.is_none() {
            continue;
        }
        let dashes = ((r.radius() * std::f32::consts::TAU / DASH_M).round() as usize).max(8);
        let each = PARTS as f32 / dashes as f32;
        // Once one is in it the gaps close halfway.
        let full = each * (FULL + 0.2 * r.lit);
        for d in 0..dashes {
            let from = d as f32 * each;
            let alpha = whole * r.shows(from + full * 0.5);
            if alpha < 0.02 {
                continue;
            }
            let mut dash: [Option<([f32; 2], [f32; 2], f32)>; PIECES] = [None; PIECES];
            for (k, piece) in dash.iter_mut().enumerate() {
                let (a, b) = (from + full * k as f32 / PIECES as f32, from + full * (k + 1) as f32 / PIECES as f32);
                let mid = (a + b) * 0.5;
                let (Some(a), Some(b)) = (on_picture(r.on(a, 0.0)), on_picture(r.on(b, 0.0))) else { continue };
                let (Some(i), Some(o)) = (on_picture(r.on(mid, -WIDE_M * 0.5)), on_picture(r.on(mid, WIDE_M * 0.5))) else { continue };
                let wide = across(a, b, i, o).clamp(1.2, 40.0);
                *piece = Some((a, b, wide));
            }
            // Seen from its end one is short, and its round ends would make a ball of it.
            let long: f32 = dash.iter().flatten().map(|(a, b, _)| (b[0] - a[0]).hypot(b[1] - a[1])).sum();
            dash.iter_mut().flatten().for_each(|p| p.2 = p.2.min(0.45 * long).max(1.2));
            // A soft dark edge under it: white on a white floor would not be seen.
            for (a, b, wide) in dash.iter().flatten() {
                p.segment(*a, *b, wide + 1.6, Rgba::hex(0x000000).with_alpha((34.0 * alpha) as u8));
            }
            for (a, b, wide) in dash.iter().flatten() {
                p.segment(*a, *b, *wide, mixed(look::PAPER, look::BLUE, r.lit, (FAINT + (LIT - FAINT) * r.lit) * alpha));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    #[test]
    fn a_ring_lies_on_the_ground_and_what_is_hidden_of_it_fades() {
        let mut g = FakeGame::in_world();
        g.ground = Some(9.8);
        g.view = Some(([20.0, 10.0, 12.0], [0.0; 3]));
        set(By::Shops, &[([10.0, 10.0, 9.7], 1.5), ([500.0, 0.0, 0.0], 1.5)]);
        for f in 0..40 {
            step(&mut g, f * 30, [10.5, 10.0, 9.7]);
        }
        {
            let a = all();
            let r = &a.rings[0];
            assert_eq!(r.ground, Some([9.8; PARTS]));
            assert!(r.shown.iter().all(|s| *s == 1.0) && r.lit == 1.0, "{r:?}");
            assert!((r.on(0.0, 0.0)[0] - 10.0 - SMALL_M).abs() < 1e-3 && (r.on(6.0, 0.0)[1] - 10.0 - SMALL_M).abs() < 1e-3);
            assert_eq!(a.rings[1].ground, None, "too far to be looked at");
        }
        g.walled = true;
        for f in 40..80 {
            step(&mut g, f * 30, [50.0, 10.0, 9.7]);
        }
        assert!(all().rings[0].shown.iter().all(|s| *s == 0.0));
        assert!(all().rings[0].lit == 0.0);
        set(By::Homes, &[([1.0; 3], 2.0)]);
        set(By::Shops, &[]);
        assert_eq!((of(By::Shops).len(), of(By::Homes)), (0, vec![([1.0; 3], 2.0)]));
        set(By::Homes, &[]);
    }

    #[test]
    fn two_rings_as_a_picture() {
        let mut g = FakeGame::in_world();
        g.ground = Some(0.0);
        let (s, c) = 14f32.to_radians().sin_cos();
        let eye = [0.0, -5.5, 2.4];
        g.view = Some((eye, [0.0; 3]));
        set(By::Shops, &[([-1.9, 0.0, 0.0], 1.1), ([1.9, 0.0, 0.0], 1.1), ([3.0, 9.0, 0.0], 2.5)]);
        for f in 0..40 {
            step(&mut g, f * 30, [1.9, 0.0, 0.0]);
        }
        let cam = CameraPose { matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, s, c, 0.0], [0.0, -c, s, 0.0], [eye[0], eye[1], eye[2], 1.0]], fov_degrees: 50.0, aspect: 16.0 / 9.0 };
        crate::ui::tests::shots("9-rings", |p| paint(p, &cam, 1920.0, 1080.0));
        set(By::Shops, &[]);
    }

    #[test]
    fn a_flat_band_is_thin_seen_from_the_side() {
        // Along x on the picture, the band's edges 2 apart up and down, 10 apart along.
        assert_eq!(across([0.0, 0.0], [10.0, 0.0], [0.0, 0.0], [10.0, 2.0]), 2.0);
    }
}
