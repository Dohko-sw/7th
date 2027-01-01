//! What a shop shows in three dimensions while its list is open: the thing pointed at, before the
//! camera, in the very place the player stands. They and what they hold are not seen meanwhile and
//! do not move; the shop goes on behind, out of focus ([`crate::showcase_paint`]).
//!
//! A weapon or an article is an object of ours ([`maker`]), what one wears is on someone who looks
//! like the character ([`figure`]).

pub(crate) mod figure;
pub(crate) mod maker;

use seventh_proto::Look;
use seventh_proto::goods::Good;

use crate::natives::{Entity, Game, Shot};
use crate::stage::{FOV, Part, View};
use figure::Figure;
use maker::Maker;

/// Another shop.
const ELSEWHERE_M: f32 = 30.0;
/// The mannequin that only holds the weapons, over every roof there is.
const HIGH_M: f32 = 250.0;
/// The middle of a thing over the middle of the player's body: before their chest.
const CHEST_M: f32 = 0.42;
/// Two lamps from where the camera is, to its left and to its right: as far to a side, towards the
/// camera and up, how strong, and how far they reach.
const LAMPS: [([f32; 3], f32); 2] = [([-0.85, 1.1, 0.8], 2.2), ([0.95, 1.2, 0.35], 1.3)];
const LAMP_REACH_M: f32 = 3.0;
const LAMP: [u8; 3] = [255, 252, 246];

/// To each side of the way it is seen best, and how long there and back.
const SWAY: f32 = 0.6;
const SWAY_MS: f32 = 9_000.0;
/// How far it is tipped at most.
pub(crate) const MOST_TILT: f32 = 1.35;
/// How much of the picture it takes, across and up, and where its middle is from the top.
const ACROSS: f32 = 0.38;
const UP: f32 = 0.30;
const MIDDLE: f32 = 0.36;
const NEAR_M: f32 = 0.55;
const FAR_M: f32 = 2.6;
/// Between what is the sharpest and the glass, as a share of the picture's height.
const CLEAR: f32 = 0.05;

/// What the list wants of the world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Want {
    /// Where the player is served.
    pub at: [f32; 3],
    /// The list is open.
    pub open: bool,
    pub good: Option<Good>,
    /// What it is worn as, with the piece on.
    pub worn: Option<Worn>,
    /// Those that may be asked for next.
    pub next: Vec<Good>,
    /// How far the player turned it, radians; `None`: not touched, it sways.
    pub turn: Option<f32>,
    pub tilt: f32,
    /// -1 nearest, 1 furthest.
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub look: Look,
    pub slot: u8,
}

/// What the list can count on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shows {
    /// The camera is held.
    pub held: bool,
    /// What is wanted is before it.
    pub thing: bool,
    /// It is not, and will not be.
    pub never: bool,
    /// Where it is in the picture: left, top, width and height, as shares of it.
    pub clear: [f32; 4],
    /// How far it is turned now, radians: a hand on it goes on from there.
    pub turn: f32,
}

/// The view held from when the list was opened: from which way the player is looked at, how far the
/// game's own camera was, and where they stand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    at: [f32; 3],
    /// The way the camera looks, radians.
    yaw: f32,
    free: f32,
    player: Entity,
}

#[derive(Debug, Default)]
pub struct Display {
    at: Option<[f32; 3]>,
    held: Option<Held>,
    maker: Maker,
    figure: Figure,
    /// The one that is seen, and since when.
    seen: Option<(Good, u64)>,
}

/// The part of the body a slot is on.
fn part(slot: u8) -> Part {
    use seventh_proto::look::*;
    match slot {
        HAIR | HAIR_COLOUR | BEARD | HAT | GLASSES | MASK => Part::Face,
        TOP | SHIRT | JACKET | GLOVES | WATCH | BAG => Part::Torso,
        BOTTOM | UNDERWEAR => Part::Legs,
        SHOES => Part::Feet,
        _ => Part::Whole,
    }
}

type M = [[f32; 3]; 3];

fn by(a: M, b: M) -> M {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn apply(m: &M, v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| (0..3).map(|k| m[i][k] * v[k]).sum())
}

/// About the east, the north and the up.
fn about(axis: usize, angle: f32) -> M {
    let (s, c) = angle.sin_cos();
    match axis {
        0 => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
        1 => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
        _ => [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
    }
}

/// The game's pitch, roll and yaw of a turn: it does the roll first and the yaw last.
fn angles(m: &M) -> [f32; 3] {
    let pitch = m[2][1].clamp(-1.0, 1.0).asin();
    if pitch.cos() < 1e-3 {
        return [pitch, 0.0, m[1][0].atan2(m[0][0])];
    }
    [pitch, (-m[2][0]).atan2(m[2][2]), (-m[0][1]).atan2(m[1][1])]
}

/// How a thing of this size is laid so that its longest side goes across the picture.
fn laid(size: [f32; 3]) -> M {
    use std::f32::consts::FRAC_PI_2;
    if size[2] > size[0] * 1.6 && size[2] > size[1] * 1.6 && size[2] > 0.5 {
        about(1, FRAC_PI_2)
    } else if size[1] > size[0] {
        about(2, FRAC_PI_2)
    } else {
        about(2, 0.0)
    }
}

/// Where to put a thing for its middle to be at `at`, turned and tipped before a camera that looks
/// north, how the game is to turn it, and its box around that middle then.
pub(crate) fn posed(t: &maker::Thing, at: [f32; 3], turn: f32, tilt: f32) -> ([f32; 3], [f32; 3], ([f32; 3], [f32; 3])) {
    let size = std::array::from_fn(|k| t.high[k] - t.low[k]);
    let m = by(about(0, tilt), by(about(2, turn), laid(size)));
    let half: [f32; 3] = std::array::from_fn(|k| (t.high[k] + t.low[k]) * 0.5);
    let middle = apply(&m, half);
    let far: [f32; 3] = std::array::from_fn(|i| (0..3).map(|k| (m[i][k] * size[k]).abs() * 0.5).sum());
    (std::array::from_fn(|k| at[k] - middle[k]), angles(&m), (far.map(|v| -v), far))
}

fn half_view() -> f32 {
    (FOV.to_radians() * 0.5).tan()
}

/// How far the camera is from a thing this long and this high.
fn away(long: f32, high: f32, aspect: f32, zoom: f32, free: f32) -> f32 {
    let half = 2.0 * half_view();
    let far = (long / (ACROSS * half * aspect)).max(high / (UP * half)).clamp(NEAR_M, FAR_M);
    // Not further than the game's own camera had room for, and never through it when it is seen end on.
    (far * (1.0 + 0.35 * zoom)).min(free).max(long * 0.5 + 0.3)
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Held {
    fn of(g: &mut impl Game, player: Entity) -> Option<Held> {
        let at = g.coords(player)?;
        let heading = g.heading(player).unwrap_or(0.0);
        let (yaw, free) = match g.view() {
            Some((eye, _)) if flat(eye, at) > 0.6 => ((eye[0] - at[0]).atan2(at[1] - eye[1]), flat(eye, at)),
            _ => (heading, 1.6),
        };
        Some(Held { at, yaw, free: free.clamp(1.4, 3.6), player })
    }

    /// From the player: this much to the right in the picture, towards the camera and up.
    fn from(&self, [right, near, up]: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.sin_cos();
        [self.at[0] + right * c + near * s, self.at[1] + right * s - near * c, self.at[2] + up]
    }

    fn shot(&self, far: f32, high: f32) -> Shot {
        Shot { pos: self.from([0.0, far, high]), pitch: 0.0, yaw: self.yaw.to_degrees(), fov: None }
    }
}

impl Display {
    /// The camera is ours.
    pub fn is_on(&self) -> bool {
        self.held.is_some()
    }

    /// The world went, and what was in it.
    pub fn world_gone(&mut self, g: &mut impl Game) {
        if self.held.take().is_some() {
            g.film(None);
        }
        self.maker.world_gone();
        self.figure.world_gone();
        (self.at, self.seen) = (None, None);
    }

    /// Once a frame, wherever the player is; `None`: no such list. `look`: the character's.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Option<Entity>, look: &Look, aspect: f32, want: Option<&Want>) -> Shows {
        self.maker.sweep(g);
        self.figure.sweep(g);
        let want = want.filter(|w| w.open && !self.at.is_some_and(|at| flat(at, w.at) > ELSEWHERE_M));
        let (Some(want), Some(ped)) = (want, ped) else {
            self.pack(g);
            return Shows::default();
        };
        self.at = Some(want.at);
        if self.held.is_some_and(|h| h.player != ped) {
            self.pack(g);
            return Shows::default();
        }
        let held = match self.held {
            Some(h) => h,
            None => {
                let Some(h) = Held::of(g, ped) else { return Shows::default() };
                g.hide_body(ped, true);
                self.held = Some(h);
                h
            }
        };
        for (at, power) in LAMPS {
            g.light(held.from([at[0], at[1], at[2] + CHEST_M]), LAMP, LAMP_REACH_M, power);
        }

        let mut someone = *look;
        if someone.model == 0 {
            someone.model = g.model_of(ped).unwrap_or(0);
        }
        let above = [held.at[0], held.at[1], held.at[2] + HIGH_M];
        let goods: Vec<Good> = want.good.iter().chain(&want.next).copied().collect();
        self.maker.step(g, now, &someone, above, held.from([0.0, 0.0, CHEST_M]), &goods);
        if want.worn.is_none() {
            self.figure.off(g);
        }
        let turn = self.turn(now, want);
        let worn = want.worn.map(|w| Worn { look: Look { model: if w.look.model == 0 { someone.model } else { w.look.model }, ..w.look }, ..w });
        let shows = match (want.good, &worn) {
            (Some(good), Some(worn)) => self.dressed(g, now, &held, good, worn, aspect, want),
            (Some(good), None) => self.object(g, now, &held, good, aspect, want),
            (None, _) => {
                self.hide(g);
                g.film(Some(held.shot(held.free, CHEST_M)));
                Shows { held: true, never: true, ..Shows::default() }
            }
        };
        Shows { turn, ..shows }
    }

    fn hide(&mut self, g: &mut impl Game) {
        if let Some(old) = self.seen.take().and_then(|s| self.maker.things.get(&s.0)) {
            self.maker.put_away(g, old.is);
        }
    }

    fn turn(&self, now: u64, want: &Want) -> f32 {
        let from = self.seen.map_or(now, |s| s.1);
        want.turn.unwrap_or(SWAY * (now.saturating_sub(from) as f32 / SWAY_MS * std::f32::consts::TAU).sin())
    }

    fn object(&mut self, g: &mut impl Game, now: u64, held: &Held, good: Good, aspect: f32, want: &Want) -> Shows {
        let thing = self.maker.get(good, now);
        if self.seen.is_some_and(|s| s.0 != good || thing.is_none()) {
            self.hide(g);
        }
        let Some(t) = thing else {
            g.film(Some(held.shot(away(0.8, 0.2, aspect, want.zoom, held.free), CHEST_M)));
            return Shows { held: true, never: self.maker.refused(good), ..Shows::default() };
        };
        let size: [f32; 3] = std::array::from_fn(|k| t.high[k] - t.low[k]);
        // As it is seen: turned about its up, then tipped towards the camera.
        let turned = by(about(0, want.tilt), by(about(2, self.turn(now, want)), laid(size)));
        let whole = by(about(2, held.yaw), turned);
        let spot = held.from([0.0, 0.0, CHEST_M]);
        let half: [f32; 3] = std::array::from_fn(|k| (t.high[k] + t.low[k]) * 0.5);
        let middle = apply(&whole, half);
        g.pose_object(t.is, std::array::from_fn(|k| spot[k] - middle[k]), angles(&whole));
        if self.seen.is_none() {
            g.same_room(t.is, held.player);
            g.show_object(t.is, true);
            self.seen = Some((good, now));
        }
        let as_laid = apply(&laid(size), size).map(f32::abs);
        // Tipped, its length goes up the picture.
        let (s, c) = want.tilt.abs().sin_cos();
        let far = away(as_laid[0], as_laid[2] * c + as_laid[0].max(as_laid[1]) * s, aspect, want.zoom, held.free);
        // Its box as the camera has it: across, away and up.
        let mut edge = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for i in 0..8 {
            let at = apply(&turned, std::array::from_fn(|k| if i >> k & 1 == 1 { t.high[k] } else { t.low[k] } - half[k]));
            let deep = (far + at[1]).max(0.1) * half_view();
            let (x, y) = (at[0] / deep / aspect, at[2] / deep);
            edge = [edge[0].min(x), edge[1].min(y), edge[2].max(x), edge[3].max(y)];
        }
        let low = (0.5 - MIDDLE) * 2.0 * half_view() * far;
        g.film(Some(held.shot(far, CHEST_M - low)));
        // An oval around a box is larger than it.
        let grow = |a: f32, b: f32, more: f32| ((a + b) * 0.25, (b - a) * 0.25 * 1.2 + more);
        let ((x, w), (y, h)) = (grow(edge[0], edge[2], CLEAR / aspect), grow(edge[1], edge[3], CLEAR));
        Shows { held: true, thing: true, never: false, clear: [0.5 + x - w, MIDDLE - y - h, w * 2.0, h * 2.0], turn: 0.0 }
    }

    #[allow(clippy::too_many_arguments)]
    fn dressed(&mut self, g: &mut impl Game, now: u64, held: &Held, good: Good, worn: &Worn, aspect: f32, want: &Want) -> Shows {
        if self.seen.is_some_and(|s| !matches!(s.0, Good::Piece(_))) {
            self.hide(g);
        }
        // The sway goes on from one piece to the next.
        let since = self.seen.map_or(now, |s| s.1);
        self.seen = Some((good, since));
        let facing = held.yaw + std::f32::consts::PI + self.turn(now, want);
        let had = self.figure.ped();
        self.figure.step(g, now, &worn.look, held.at, facing);
        let there = self.figure.ped();
        if let Some(e) = there.filter(|_| there != had) {
            g.same_room(e, held.player);
        }
        let (far, high) = View { part: part(worn.slot), turn: 0.0, zoom: want.zoom }.frame();
        let far = far.min(held.free.max(1.2));
        // The part looked at is above the cards, as the things are.
        let low = (0.5 - MIDDLE) * 2.0 * half_view() * far;
        g.film(Some(held.shot(far, high - low)));
        let up = |m: f32| MIDDLE - (m - high) / (far * half_view() * 2.0);
        let (top, foot, wide) = (up(1.05).max(-0.1), up(-1.1).min(1.3), 1.15 / (far * half_view() * 2.0) / aspect);
        let never = self.figure.failed(&worn.look) || self.figure.wears(&worn.look) && self.figure.refuses(worn.slot);
        Shows { held: true, thing: there.is_some(), never, clear: [0.5 - wide * 0.5, top, wide, foot - top], turn: 0.0 }
    }

    /// The list is shut: the picture is the game's again and nothing stays.
    fn pack(&mut self, g: &mut impl Game) {
        (self.at, self.seen) = (None, None);
        let Some(held) = self.held.take() else { return };
        g.film(None);
        if g.entity_exists(held.player) {
            g.hide_body(held.player, false);
        }
        self.maker.off(g);
        self.figure.off(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;
    use seventh_house::catalogue;
    use seventh_proto::goods::ARTICLES;
    use seventh_proto::look::HAT;
    use seventh_proto::wardrobe;

    const PISTOL: u32 = 0x5875_B5DC;
    const WIDE: f32 = 16.0 / 9.0;

    struct Run {
        g: FakeGame,
        d: Display,
        now: u64,
        want: Option<Want>,
        shows: Shows,
        at: [f32; 3],
        before: usize,
    }

    impl Run {
        fn new(good: Good) -> Run {
            let mut g = FakeGame::in_world();
            g.sizes.insert(PISTOL as u64, ([-0.05, -0.02, -0.1], [0.2, 0.02, 0.05]));
            let burger = catalogue::key(ARTICLES[9].1);
            g.sizes.insert(burger, ([-0.06, -0.06, 0.0], [0.06, 0.06, 0.09]));
            g.loaded_models.extend([5, PISTOL as u64, burger]);
            let at = g.coords[&g.player.unwrap()];
            // The game's camera behind them, to the south.
            g.view = Some(([at[0], at[1] - 2.4, at[2] + 0.8], [0.0; 3]));
            let before = g.existing.len();
            let want = Want { at, open: true, good: Some(good), ..Want::default() };
            Run { g, d: Display::default(), now: 1_000, want: Some(want), shows: Shows::default(), at, before }
        }

        fn run(&mut self, ms: u64) {
            for _ in 0..ms / 16 {
                self.now += 16;
                let ped = self.g.player;
                self.shows = self.d.step(&mut self.g, self.now, ped, &Look::plain(5), WIDE, self.want.as_ref());
            }
        }

        fn is_clean(&self) -> bool {
            self.g.shot.is_none() && self.g.existing.len() == self.before && self.d.maker.is_clean() && self.d.figure.is_clean()
        }
    }

    #[test]
    fn the_turns_of_the_game_are_those_of_the_eye() {
        for m in [by(about(2, 1.1), by(about(0, 0.7), about(1, -2.0))), by(about(0, -1.2), by(about(2, 2.5), laid([0.1, 0.2, 1.0]))), about(0, 0.0)] {
            let [pitch, roll, yaw] = angles(&m);
            let back = by(about(2, yaw), by(about(0, pitch), about(1, roll)));
            assert!((0..3).all(|i| (0..3).all(|k| (back[i][k] - m[i][k]).abs() < 1e-4)), "{m:?} {back:?}");
        }
        for size in [[1.0, 0.1, 0.2], [0.1, 1.0, 0.2], [0.1, 0.2, 1.0]] {
            assert!((apply(&laid(size), size)[0].abs() - 1.0).abs() < 1e-4, "{size:?}");
        }
    }

    #[test]
    fn the_thing_stands_in_the_shop_before_the_camera_however_it_is_turned() {
        let mut r = Run::new(Good::Weapon(PISTOL));
        r.run(4_000);
        assert!(r.shows.held && r.shows.thing && !r.shows.never, "{:?}", r.shows);
        let me = r.g.player.unwrap();
        assert_eq!(r.g.hidden.iter().rfind(|h| h.0 == me).map(|h| h.1), Some(true), "the player does not stand in it");
        let t = r.d.maker.things[&Good::Weapon(PISTOL)];
        for (turn, tilt) in [(None, 0.0), (Some(1.0), 0.6), (Some(3.0), -1.3), (Some(5.0), 1.35)] {
            let w = r.want.as_mut().unwrap();
            (w.turn, w.tilt) = (turn, tilt);
            r.run(200);
            let (pos, rot) = (r.g.coords[&t.is], r.g.rotations[&t.is]);
            let m = by(about(2, rot[2]), by(about(0, rot[0]), about(1, rot[1])));
            let half = apply(&m, [0.075, 0.0, -0.025]);
            let c: [f32; 3] = std::array::from_fn(|k| pos[k] + half[k]);
            assert!(flat(c, r.at) < 0.01 && (c[2] - r.at[2] - CHEST_M).abs() < 0.01, "{c:?}");
            // The camera is on the side the game's was, no further than it, and not in the thing.
            let shot = r.g.shot.unwrap();
            let far = r.at[1] - shot.pos[1];
            assert!((0.4..2.4).contains(&far) && (shot.pos[0] - r.at[0]).abs() < 0.01 && shot.yaw.abs() < 0.1, "{shot:?}");
            // What is left sharp is around it, over the cards.
            let [x, y, w, h] = r.shows.clear;
            assert!(x > 0.0 && x + w < 1.0 && y > 0.0 && y + h < 0.75 && (x + w * 0.5 - 0.5).abs() < 0.03, "{:?}", r.shows.clear);
        }
    }

    #[test]
    fn a_knife_or_a_lamp_that_takes_no_round_is_shown_too() {
        let mut r = Run::new(Good::Weapon(PISTOL));
        r.g.take_no_round.insert(PISTOL);
        r.run(4_000);
        assert!(r.shows.thing && !r.shows.never, "{:?}", r.shows);
    }

    #[test]
    fn a_weapon_is_the_one_the_game_put_together_in_a_hand_and_never_its_bare_model() {
        const OTHER: u32 = 0x362C_337E;
        let mut r = Run::new(Good::Weapon(PISTOL));
        r.g.sizes.insert(OTHER as u64, ([-0.05, -0.02, -0.1], [0.2, 0.02, 0.05]));
        r.run(4_000);
        let t = r.d.maker.things[&Good::Weapon(PISTOL)];
        assert!(r.g.from_hand.contains(&t.is), "what the hand held");
        assert!(r.shows.thing && !r.g.unseen.contains(&t.is) && (r.g.coords[&t.is][2] - r.at[2]).abs() < 2.0);
        // Another is shown: the first is neither seen nor in its way.
        r.want.as_mut().unwrap().good = Some(Good::Weapon(OTHER));
        r.run(4_000);
        assert!(r.shows.thing && r.g.coords[&t.is][2] < r.at[2] - 3.0);
        assert!(r.g.from_hand.contains(&r.d.maker.things[&Good::Weapon(OTHER)].is));
        // A hand that keeps it: made from its model with all its parts on.
        let mut r = Run::new(Good::Weapon(PISTOL));
        r.g.hands_shut = true;
        r.g.parts_go_on = true;
        r.run(4_000);
        let t = r.d.maker.things[&Good::Weapon(PISTOL)];
        assert!(r.shows.thing && r.g.parts[&t.is] == [PISTOL, 7], "{:?}", r.g.parts);
        // They do not go on: a drawing, never the frame.
        let mut r = Run::new(Good::Weapon(PISTOL));
        r.g.hands_shut = true;
        r.run(4_000);
        assert!(r.shows.never && !r.shows.thing && r.d.maker.things.is_empty());
        r.want = None;
        r.run(500);
        assert!(r.is_clean());
    }

    #[test]
    fn an_article_shows_by_its_model_and_one_without_is_said() {
        let mut r = Run::new(Good::Article(9));
        r.run(1_000);
        assert!(r.shows.thing);
        let water = catalogue::key(ARTICLES[0].1);
        r.g.unknown_models.insert(water);
        r.want.as_mut().unwrap().good = Some(Good::Article(0));
        r.run(1_000);
        assert!(!r.shows.thing && !r.shows.never, "on its way");
        r.run(6_000);
        assert!(r.shows.never && r.shows.held, "{:?}", r.shows);
    }

    #[test]
    fn what_is_worn_is_on_someone_like_the_player() {
        let hats: Vec<u32> = wardrobe::pieces(HAT, true).take(2).map(|p| p.item).collect();
        let mut r = Run::new(Good::Piece(hats[0]));
        let worn = |hat: u32| {
            // As it comes from the server: whoever the player is.
            let mut look = Look { model: 0, ..Look::plain(5) };
            look.wear(HAT, Some(seventh_proto::look::Worn { item: hat, variant: 0 }));
            Some(Worn { look, slot: HAT })
        };
        r.want.as_mut().unwrap().worn = worn(hats[0]);
        r.run(3_000);
        assert!(r.shows.thing, "{:?}", r.d.figure);
        let who = r.d.figure.ped().unwrap();
        assert_ne!(Some(who), r.g.player);
        assert!(flat(r.g.coords[&who], r.at) < 0.01);
        // Another hat goes on the same one.
        let w = r.want.as_mut().unwrap();
        (w.good, w.worn) = (Some(Good::Piece(hats[1])), worn(hats[1]));
        r.run(3_000);
        assert_eq!(r.d.figure.ped(), Some(who));
        r.want = None;
        r.run(500);
        assert!(r.is_clean(), "{:?}", r.d);
    }

    #[test]
    fn nothing_is_left_when_the_list_is_shut_whenever_that_is() {
        for good in [Good::Weapon(PISTOL), Good::Article(9)] {
            for ms in [16, 48, 200, 400, 900, 4_000] {
                for gone in [false, true] {
                    let mut r = Run::new(good);
                    r.run(ms);
                    if gone {
                        r.want = None;
                    } else {
                        r.want.as_mut().unwrap().open = false;
                    }
                    r.run(700);
                    assert!(r.is_clean(), "after {ms} ms: {:?} {:?}", r.d, r.g.existing);
                    let me = r.g.player.unwrap();
                    assert_ne!(r.g.hidden.iter().rfind(|h| h.0 == me).map(|h| h.1), Some(true), "the player is seen again");
                    assert_eq!(r.shows, Shows::default());
                }
            }
        }
    }
}
