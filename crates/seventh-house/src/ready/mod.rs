//! Interiors that are there at once: rooms, doors, windows, furniture and lamps, to keep as they
//! are or to change in the editor.
//!
//! A floor is said by its rooms; the walls come from them. Where a piece stands is said from the
//! walls and from the other pieces ("its back to this wall", "a metre in front of that one"), for
//! only the game knows how large a model is. It is worked out again with the true sizes once they
//! are known. A piece that turns out not to fit is left out, and so is one that is in the way: a
//! body gets to every room, every seat and every bed ([`walk`]).

mod bases;
mod flat;
pub(crate) mod garages;
mod hotel;
mod houses;
#[cfg(test)]
mod tests;
mod walk;

use std::collections::BTreeSet;

use crate::act;
use crate::catalogue::{self, key};
use crate::edit::body::{Body, Size};
use crate::hollow::Hollow;
use crate::plan::{Flight, Hole, Item, Light, Opening, Plan, Room as Closed, SLAB, Stair, Stash, Wall};
use crate::uses::Use;
use walk::{Block, Walk};

/// What an interior is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    House,
    Base,
}

/// An interior that is there at once.
pub struct Model {
    pub key: &'static str,
    /// Its name in the list, until the administrator writes another.
    pub name: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    entry: [i32; 2],
    facing: i32,
    floors: &'static [Floor],
}

/// From the most modest home to the largest base.
pub static MODELS: [&Model; 13] = [
    &houses::MODEST,
    &flat::FLAT,
    &hotel::MOTEL,
    &hotel::HOTEL,
    &hotel::SUITE,
    &houses::FAMILY,
    &houses::MODERN,
    &houses::VILLA,
    &houses::MANOR,
    &bases::HIDEOUT,
    &bases::WAREHOUSE,
    &bases::CLUB,
    &bases::HEADQUARTERS,
];

pub fn find(key: &str) -> Option<&'static Model> {
    MODELS.iter().copied().find(|m| m.key == key)
}

const OUTER: i32 = 20;
const INNER: i32 = 12;
/// Between a wall and what stands against it: skirting.
const OFF_WALL: i32 = 3;
/// Two pieces that share no more than this do not touch.
const TOUCH: i32 = 2;
/// Kept free in front of a door, on both sides.
const DOORWAY: i32 = 90;
/// The same around where one arrives, opens the storage, or steps on and off stairs.
const AROUND: i32 = 45;
/// What outside walls wear on the side no one sees.
const PLASTER: &str = "Plâtre blanc";
/// What lies on a unit can go a little over the next one, whose top is not quite as high.
const LIES: f64 = 2.0;
/// What lies on the floor and one walks over, or hangs over the heads.
const LOW: f64 = 15.0;
const OVER: f64 = 195.0;

/// The walls of a room, by where they are.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    North,
    South,
    East,
    West,
}
use Side::{East, North, South, West};

impl Side {
    /// The turn of what has its back there: at 0 a front looks to the south.
    fn turn(self) -> i32 {
        match self {
            North => 0,
            South => 180,
            West => 90,
            East => -90,
        }
    }

    /// The axis across the wall, and whether the wall is at its high end.
    fn axis(self) -> (usize, bool) {
        match self {
            North => (1, true),
            South => (1, false),
            East => (0, true),
            West => (0, false),
        }
    }
}

/// Where along its wall.
#[derive(Clone, Copy)]
enum Along {
    Mid(i32),
    /// From there on, to the east or the north.
    From(i32),
    /// After the piece before it on that wall, so far from it.
    Next(i32),
}
use Along::{From, Mid, Next};

/// How a piece is put. The *main* piece is the last one of `Back`, `Free` or `Then`.
#[derive(Clone, Copy)]
enum Put {
    /// Its back to that wall.
    Back(Side, Along),
    /// With its middle there, turned so.
    Free([i32; 2], i32),
    /// At a side of the main piece, looking at it, so far from it and from its middle.
    By(Side, i32, i32),
    /// The same, and it is the main piece from then on.
    Then(Side, i32, i32),
    /// Pulled up to the main piece, so far from its middle.
    Seat(Side, i32),
    /// On the last piece that stands on the floor and is no `Seat`: from its middle, to its right
    /// and to its back.
    On([i32; 2]),
    /// On that wall, its middle so high.
    Hung(Side, i32, i32),
    /// From the ceiling, with a light: its colour, its power, how far it goes. Without a name, the
    /// light alone.
    Lamp([i32; 2], [u8; 3], u8, i32),
}
use Put::{Back, By, Free, Hung, Lamp, On, Seat, Then};

type Piece = (&'static str, Put);
/// Low corner and high corner: `[x, y, x, y]`.
type Area = [i32; 4];

/// A rectangle of a room, between the middles of its walls, and what is in it. What matters most
/// comes first: of two pieces that do not go together, the second is left out.
struct Part {
    at: Area,
    pieces: &'static [Piece],
}

/// There is no wall between two parts of the same room.
struct Room {
    is: Use,
    walls: &'static str,
    /// The sides that wear something else.
    but: &'static [(Side, &'static str)],
    floor: &'static str,
    floor_turn: i32,
    ceiling: &'static str,
    /// Parts of the floor in another finish: carpets.
    rugs: &'static [(Area, &'static str)],
    parts: &'static [Part],
}

/// A room with one finish on its walls and no carpet.
const fn room(is: Use, walls: &'static str, floor: &'static str, ceiling: &'static str, parts: &'static [Part]) -> Room {
    Room { is, walls, but: &[], floor, floor_turn: 0, ceiling, rugs: &[], parts }
}

/// An opening in the wall that goes by `at`, its middle there.
#[derive(Clone, Copy)]
struct Gap {
    at: [i32; 2],
    kind: Hole,
    style: u8,
    wide: i32,
    sill: i32,
    high: i32,
    swing: Option<u8>,
    leaf: Option<&'static str>,
}

/// How a door stands open: into the room at that side of its wall, hinged at the end of the opening
/// to the south or the west (`Low`), or at the other (`High`).
#[derive(Clone, Copy)]
enum Hinge {
    Low,
    High,
}
use Hinge::{High, Low};

const fn gap(kind: Hole, style: u8, at: [i32; 2], wide: i32, sill: i32, high: i32) -> Gap {
    Gap { at, kind, style, wide, sill, high, swing: None, leaf: None }
}

/// Between two rooms: 1.10 m, for a leaf that stands open takes a little of it.
const fn door(style: u8, at: [i32; 2], into: Side, hinge: Hinge) -> Gap {
    // Walls go to the north or to the east, so their left is the west or the north.
    let other = matches!(into, South | East);
    let swing = if other { 2 } else { 0 } + matches!(hinge, High) as u8;
    Gap { swing: Some(swing), ..gap(Hole::Door, style, at, 110, 0, 212) }
}

/// The one to the world.
const fn front(style: u8, at: [i32; 2], wide: i32) -> Gap {
    gap(Hole::Door, style, at, wide, 0, 215)
}

const fn arch(at: [i32; 2], wide: i32, high: i32) -> Gap {
    gap(Hole::Arch, 0, at, wide, 0, high)
}

const fn window(style: u8, at: [i32; 2], wide: i32) -> Gap {
    gap(Hole::Window, style, at, wide, 90, 120)
}

/// From the floor up.
const fn bay(at: [i32; 2], wide: i32, high: i32) -> Gap {
    gap(Hole::Window, 1, at, wide, 10, high)
}

struct Floor {
    height: i32,
    rooms: &'static [Room],
    gaps: &'static [Gap],
    stairs: &'static [Stair],
    /// The finish of each of the stairs.
    steps: &'static str,
    stashes: &'static [[i32; 2]],
    /// Where there is no floor.
    voids: &'static [Area],
    /// Where the ceiling is higher or lower, and what it wears there.
    trays: &'static [(Area, i32, &'static str)],
}

const fn floor(height: i32, rooms: &'static [Room], gaps: &'static [Gap]) -> Floor {
    Floor { height, rooms, gaps, stairs: &[], steps: PLASTER, stashes: &[], voids: &[], trays: &[] }
}

/// The middle of the rectangle they take, and which way one goes up: to the north at 0.
const fn stairs(at: [i32; 2], turn: i32, flight: Flight, wide: i32) -> Stair {
    Stair { at, turn, flight, wide, finish: 0, ladder: false }
}

const WARM: [u8; 3] = [255, 232, 204];
const SOFT: [u8; 3] = [255, 240, 222];
const CLEAR: [u8; 3] = [246, 248, 255];
const AMBER: [u8; 3] = [255, 206, 150];
const BLUE: [u8; 3] = [120, 160, 255];
const RED: [u8; 3] = [255, 96, 80];

fn finish(name: &str) -> u8 {
    crate::finish::LIST.iter().position(|f| f.name == name).map_or(0, |i| i as u8)
}

/// A rectangle of the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rect {
    low: [i32; 2],
    high: [i32; 2],
}

impl Rect {
    fn of(b: &Body) -> Rect {
        Rect::around(&b.corners())
    }

    fn around(c: &[[f64; 2]]) -> Rect {
        let end = |i: usize, f: fn(f64, f64) -> f64, from: f64| c.iter().map(|q| q[i]).fold(from, f);
        Rect {
            low: [0, 1].map(|i| end(i, f64::min, f64::MAX).round() as i32),
            high: [0, 1].map(|i| end(i, f64::max, f64::MIN).round() as i32),
        }
    }

    fn area([x0, y0, x1, y1]: Area) -> Rect {
        Rect { low: [x0, y0], high: [x1, y1] }
    }

    fn at(p: [i32; 2], by: i32) -> Rect {
        Rect { low: p.map(|v| v - by), high: p.map(|v| v + by) }
    }

    fn meets(&self, o: &Rect) -> bool {
        (0..2).all(|i| self.low[i] + TOUCH < o.high[i] && o.low[i] + TOUCH < self.high[i])
    }

    fn holds(&self, o: &Rect) -> bool {
        (0..2).all(|i| self.low[i] - TOUCH <= o.low[i] && o.high[i] <= self.high[i] + TOUCH)
    }

    fn long(&self, i: usize) -> i32 {
        self.high[i] - self.low[i]
    }
}

impl Floor {
    fn parts(&self) -> impl Iterator<Item = (usize, &'static Part)> {
        self.rooms.iter().enumerate().flat_map(|(i, r)| r.parts.iter().map(move |p| (i, p)))
    }

    /// The walls the rooms make, each to the north or to the east.
    fn walls(&self) -> Vec<Wall> {
        let mut walls = Vec::new();
        for axis in 0..2 {
            // Along x (0) or along y (1), at `line` on the other axis.
            let across = 1 - axis;
            let ends = |i: usize| -> BTreeSet<i32> { self.parts().flat_map(|(_, p)| [p.at[i], p.at[i + 2]]).collect() };
            for line in ends(across) {
                // The room on a side of it: `low`, to the south or the west.
                let beside = |low: bool, m: i32| {
                    self.parts().find(|(_, p)| p.at[across + if low { 2 } else { 0 }] == line && (p.at[axis]..p.at[axis + 2]).contains(&m)).map(|(i, _)| i)
                };
                let cuts: Vec<i32> = ends(axis).into_iter().collect();
                for c in cuts.windows(2) {
                    let (low, high) = (beside(true, c[0]), beside(false, c[0]));
                    if low == high {
                        continue;
                    }
                    let wears = |room: Option<usize>, side: Side| {
                        room.map_or(PLASTER, |i| self.rooms[i].but.iter().find(|b| b.0 == side).map_or(self.rooms[i].walls, |b| b.1))
                    };
                    let point = |v: i32| if axis == 0 { [v, line] } else { [line, v] };
                    let (left, right) = if axis == 0 { (wears(high, South), wears(low, North)) } else { (wears(low, East), wears(high, West)) };
                    let thick = if low.is_some() && high.is_some() { INNER } else { OUTER };
                    walls.push(Wall { a: point(c[0]), b: point(c[1]), thick, left: finish(left), right: finish(right), ..Wall::default() });
                }
            }
        }
        // One wall as far as nothing starts from it and it wears the same.
        let mut i = 0;
        while i < walls.len() {
            let w = walls[i];
            let at = |v: &Wall| v.a == w.b || v.b == w.b;
            let next = walls.iter().position(|v| v.a == w.b && (v.a[0] == v.b[0]) == (w.a[0] == w.b[0]) && (v.left, v.right, v.thick) == (w.left, w.right, w.thick));
            match next.filter(|_| walls.iter().filter(|v| at(v)).count() == 2) {
                Some(n) => {
                    walls[i].b = walls[n].b;
                    walls.remove(n);
                    i -= usize::from(n < i);
                }
                None => i += 1,
            }
        }
        walls
    }

    fn openings(&self, walls: &[Wall]) -> Vec<Opening> {
        let on = |g: &Gap| {
            walls.iter().position(|w| {
                let axis = usize::from(w.a[0] == w.b[0]);
                w.a[1 - axis] == g.at[1 - axis] && w.a[axis] <= g.at[axis] - g.wide / 2 && g.at[axis] + g.wide / 2 <= w.b[axis]
            })
        };
        let one = |g: &Gap| {
            let wall = on(g)?;
            let axis = usize::from(walls[wall].a[0] == walls[wall].b[0]);
            let at = g.at[axis] - walls[wall].a[axis];
            Some(Opening { wall, kind: g.kind, style: g.style, at, wide: g.wide, sill: g.sill, high: g.high, swing: g.swing, leaf: g.leaf.map(finish), ..Opening::default() })
        };
        self.gaps.iter().filter_map(one).collect()
    }

    /// The part between the faces of its walls.
    fn inside(&self, part: &Part, walls: &[Wall]) -> Rect {
        let half = |axis: usize, line: i32| {
            let on = |w: &&Wall| w.a[axis] == line && w.b[axis] == line && w.a[1 - axis] < part.at[3 - axis] && w.b[1 - axis] > part.at[1 - axis];
            walls.iter().filter(on).map(|w| w.thick / 2).max().unwrap_or(0)
        };
        let [x0, y0, x1, y1] = part.at;
        Rect { low: [x0 + half(0, x0), y0 + half(1, y0)], high: [x1 - half(0, x1), y1 - half(1, y1)] }
    }
}

/// The ends of stairs: in front of the first step, and where one comes out above.
fn ends(s: &Stair, rise: i32) -> [[i32; 2]; 2] {
    let c = s.corners(rise);
    let [w, h] = s.size(rise).map(f64::from);
    let unit = |a: [f64; 2], b: [f64; 2], long: f64| [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
    let (x, y) = (unit(c[0], c[1], w), unit(c[0], c[3], h));
    let at = |a: f64, b: f64| [0, 1].map(|i| (c[0][i] + x[i] * a + y[i] * b).round() as i32);
    let (half, off) = (f64::from(s.wide) * 0.5, f64::from(AROUND + 5));
    if s.ladder {
        return [at(w * 0.5, -off), at(w * 0.5, h + off)];
    }
    match s.flight {
        Flight::Straight => [at(half, -off), at(half, h + off)],
        Flight::Quarter => [at(w - half, -off), at(-off, h - half)],
        Flight::Half => [at(w - half, -off), at(half, -off)],
    }
}

/// What the furniture of a floor has to leave alone.
struct Ground<'a> {
    floor: &'a Floor,
    /// Each part between its walls.
    inside: Vec<Rect>,
    /// Where no piece stands.
    free: Vec<Rect>,
    /// The openings on a wall: which side of them it is seen from, from where to where, how high.
    height: i32,
}

/// A floor with its furniture.
#[derive(Default)]
struct Laid {
    items: Vec<Item>,
    lights: Vec<Light>,
    blocks: Vec<Block>,
    /// The pieces that found no place.
    left: Vec<usize>,
}

/// A piece that found its place.
struct Stood {
    body: Body,
    rect: Rect,
    seat: bool,
    hung: bool,
}

/// What the last pieces of the floor left behind for those that say where they are by them, even
/// when they were left out themselves.
#[derive(Default)]
struct Before {
    main: Option<Body>,
    /// Whether the main piece is there.
    there: bool,
    under: Option<Body>,
    on_it: Vec<Rect>,
    wall: Option<(Side, Rect)>,
}

impl Ground<'_> {
    /// All of it but the pieces in `out`.
    fn furnish(&self, size: &impl Fn(u64) -> Size, out: &BTreeSet<usize>) -> Laid {
        let mut laid = Laid::default();
        let mut n = 0;
        for ((_, part), room) in self.floor.parts().zip(&self.inside) {
            let mut stood: Vec<Stood> = Vec::new();
            let mut before = Before::default();
            for piece in part.pieces {
                self.put(*piece, n, room, size, out.contains(&n), &mut stood, &mut before, &mut laid);
                n += 1;
            }
        }
        laid
    }

    #[allow(clippy::too_many_arguments)]
    fn put(&self, (name, put): Piece, n: usize, room: &Rect, size: &impl Fn(u64) -> Size, out: bool, stood: &mut Vec<Stood>, before: &mut Before, laid: &mut Laid) {
        let model = self::model(name);
        let mut b = Body { at: [0.0; 2], z: 0.0, turn: 0.0, size: size(model) };
        // Its own point can be anywhere in its box.
        b.z = f64::from(-b.size.min[2]).max(0.0);
        // Turned, how wide it is along a wall's axis.
        let long = |b: &Body, axis: usize| f64::from(Rect::of(b).long(axis));
        let against = |b: &mut Body, side: Side, along: f64, off: i32| {
            let (across, far) = side.axis();
            let mut middle = [along; 2];
            let half = long(b, across) * 0.5;
            middle[across] = if far { f64::from(room.high[across] - off) - half } else { f64::from(room.low[across] + off) + half };
            b.put(middle);
        };
        // At a side of the main piece, so far from it.
        let beside = |b: &mut Body, t: &Body, side: Side, gap: i32, along: i32| {
            let (across, far) = side.axis();
            let (r, half) = (Rect::of(t), long(b, across) * 0.5 + f64::from(gap));
            let mut middle = t.middle();
            middle[1 - across] += f64::from(along);
            middle[across] = if far { f64::from(r.high[across]) + half } else { f64::from(r.low[across]) - half };
            b.put(middle);
        };
        match put {
            Back(side, along) => {
                b.turn = f64::from(side.turn());
                let along_it = 1 - side.axis().0;
                let half = long(&b, along_it) * 0.5;
                let m = match along {
                    Mid(m) => f64::from(m),
                    From(m) => f64::from(m) + half,
                    Next(gap) => f64::from(before.wall.filter(|l| l.0 == side).map_or(room.low[along_it], |l| l.1.high[along_it]) + gap) + half,
                };
                against(&mut b, side, m, OFF_WALL);
                before.wall = Some((side, Rect::of(&b)));
            }
            Free(at, turn) => {
                b.turn = f64::from(turn);
                b.put(at.map(f64::from));
            }
            By(side, gap, along) | Then(side, gap, along) => {
                let Some(t) = before.main else { return laid.left.push(n) };
                b.turn = f64::from(side.turn());
                beside(&mut b, &t, side, gap, along);
            }
            Seat(side, along) => {
                let Some(t) = before.main.filter(|_| before.there) else { return laid.left.push(n) };
                b.turn = f64::from(side.turn());
                // A little under it.
                beside(&mut b, &t, side, -12, along);
            }
            On(off) => {
                let Some(t) = &before.under else { return laid.left.push(n) };
                b.turn = t.turn;
                b.z = (t.top() - f64::from(b.size.min[2])).max(0.0);
                let off = crate::edit::geo::turned(off.map(f64::from), t.turn);
                let m = t.middle();
                b.put([m[0] + off[0], m[1] + off[1]]);
                // Borne by its middle, and clear of what stands beside and is higher.
                let (r, m) = (Rect::of(&b), b.middle().map(|v| v.round() as i32));
                let borne = Rect::of(t).holds(&Rect::at(m, 0));
                let clear = stood.iter().all(|o| o.body == *t || o.body.top() < b.bottom() || o.body.bottom() > b.top() || !o.rect.meets(&r));
                let alone = !before.on_it.iter().any(|o| o.meets(&r));
                if !out && borne && clear && alone && room.holds(&r) && b.top() < f64::from(self.height) {
                    laid.items.push(item(model, &b));
                    before.on_it.push(r);
                    stood.push(Stood { body: b, rect: r, seat: false, hung: true });
                } else {
                    laid.left.push(n);
                }
                return;
            }
            Hung(side, along, z) => {
                b.turn = f64::from(side.turn());
                b.z = f64::from(z) - f64::from(b.size.min[2] + b.size.max[2]) * 0.5;
                against(&mut b, side, f64::from(along), 0);
                let rect = Rect::of(&b);
                let clear = !stood.iter().any(|o| o.body.top() > b.bottom() && o.body.bottom() < b.top() && o.rect.meets(&rect));
                let doors = b.bottom() > 0.0 && b.top() < f64::from(self.height) && !self.holes(side, &rect, [b.bottom(), b.top()]);
                if out || !clear || !doors || !room.holds(&rect) {
                    return laid.left.push(n);
                }
                laid.items.push(item(model, &b));
                if b.bottom() < OVER && rect.long(side.axis().0) > 25 {
                    laid.blocks.push(Block { piece: n, rect, used: act::is_used(model) });
                }
                stood.push(Stood { body: b, rect, seat: false, hung: true });
                return;
            }
            Lamp(at, colour, power, reach) => {
                let ceiling = self.floor.trays.iter().find(|t| Rect::area(t.0).holds(&Rect::at(at, 0))).map_or(self.height, |t| self.height + t.1);
                let mut low = ceiling - 12;
                if !name.is_empty() {
                    b.z = f64::from((ceiling - b.size.max[2]).min(ceiling));
                    b.put(at.map(f64::from));
                    low = b.bottom().round() as i32 - 6;
                    // One that hangs too low for what is under it leaves its light alone.
                    let r = Rect::of(&b);
                    if !out && stood.iter().all(|o| o.body.top() + 60.0 < b.bottom() || !o.rect.meets(&r)) {
                        laid.items.push(item(model, &b));
                        if b.bottom() < OVER {
                            laid.blocks.push(Block { piece: n, rect: r, used: false });
                        }
                    } else {
                        laid.left.push(n);
                    }
                }
                laid.lights.push(Light { at: [at[0], at[1], low.clamp(ceiling - 120, ceiling - 10)], colour, power, reach });
                return;
            }
        }
        let rect = Rect::of(&b);
        let seat = matches!(put, Seat(..));
        // A seat goes a little under its table, whatever lies on that.
        let own = |o: &Stood| seat && !o.seat && before.main.is_some_and(|t| t == o.body || (o.hung && Rect::of(&t).meets(&o.rect)));
        let fits = !out
            && room.holds(&rect)
            && b.top() < f64::from(self.height)
            && !self.free.iter().any(|f| f.meets(&rect))
            && !stood.iter().any(|o| o.rect.meets(&rect) && !own(o) && !(o.hung && (o.body.bottom() + LIES > b.top() || b.bottom() + LIES > o.body.top())));
        if matches!(put, Back(..) | Free(..) | Then(..)) {
            (before.main, before.there) = (Some(b), fits);
        }
        if !seat {
            before.under = fits.then_some(b);
            before.on_it.clear();
        }
        #[cfg(test)]
        if !fits && std::env::var_os("LARP_WHY").is_some() {
            let on: Vec<_> = stood.iter().filter(|o| o.rect.meets(&rect)).map(|o| o.rect).collect();
            eprintln!("WHY {name} {rect:?} out {out} in {room:?} free {:?} on {on:?}", self.free.iter().filter(|f| f.meets(&rect)).collect::<Vec<_>>());
        }
        if !fits {
            return laid.left.push(n);
        }
        laid.items.push(item(model, &b));
        if b.top() > LOW {
            laid.blocks.push(Block { piece: n, rect, used: act::is_used(model) });
        }
        stood.push(Stood { body: b, rect, seat, hung: false });
    }

    /// Whether an opening is behind what hangs there.
    fn holes(&self, side: Side, r: &Rect, z: [f64; 2]) -> bool {
        let (across, far) = side.axis();
        let line = if far { r.high[across] } else { r.low[across] };
        self.floor.gaps.iter().any(|g| {
            let on = (g.at[across] - line).abs() <= OUTER && r.low[1 - across] < g.at[1 - across] + g.wide / 2 && r.high[1 - across] > g.at[1 - across] - g.wide / 2;
            on && z[0] < f64::from(g.sill + g.high) && z[1] > f64::from(g.sill)
        })
    }
}

/// Of a piece as it is named here: the game's without what they all begin with, ours as they are.
fn model(name: &str) -> u64 {
    if name.starts_with("7th_") { catalogue::all().iter().find(|o| o.model == name).map_or(0, |o| o.key) } else { key(&format!("prop_am_{name}")) }
}

fn item(model: u64, b: &Body) -> Item {
    Item { model, at: [b.at[0].round() as i32, b.at[1].round() as i32, b.z.round() as i32], turn: b.turn as i32 }
}

/// What of a floor is solid, what must stay free and what must be reached.
struct Way {
    solid: Vec<Rect>,
    free: Vec<Rect>,
    from: [i32; 2],
    to: Vec<[i32; 2]>,
}

impl Model {
    pub fn storeys(&self) -> usize {
        self.floors.len()
    }

    pub fn rooms(&self) -> usize {
        self.floors.iter().map(|f| f.rooms.len()).sum()
    }

    fn way(&self, n: usize, walls: &[Wall]) -> Way {
        let f = &self.floors[n];
        let mut w = Way { solid: Vec::new(), free: Vec::new(), from: self.entry, to: f.stashes.to_vec() };
        for wall in walls {
            let axis = usize::from(wall.a[0] == wall.b[0]);
            let half = wall.thick / 2;
            let through = |g: &&Gap| g.kind != Hole::Window && g.at[1 - axis] == wall.a[1 - axis] && (wall.a[axis]..wall.b[axis]).contains(&g.at[axis]);
            let mut gaps: Vec<&Gap> = f.gaps.iter().filter(through).collect();
            gaps.sort_by_key(|g| g.at[axis]);
            let rect = |from: i32, to: i32, low: i32, high: i32| {
                let (mut a, mut b) = ([low; 2], [high; 2]);
                (a[axis], b[axis]) = (from, to);
                Rect { low: a, high: b }
            };
            let line = wall.a[1 - axis];
            let mut at = wall.a[axis] - half;
            for g in gaps {
                let (from, to) = (g.at[axis] - g.wide / 2, g.at[axis] + g.wide / 2);
                w.free.push(rect(from, to, line - half - DOORWAY, line + half + DOORWAY));
                if wall.thick == OUTER {
                    continue;
                }
                // Its frame.
                let trim = if g.kind == Hole::Door { 2 } else { 0 };
                w.solid.push(rect(at, from + trim, line - half, line + half));
                at = to - trim;
                for off in [-half - 50, half + 50] {
                    let mut p = [line + off; 2];
                    p[axis] = g.at[axis];
                    w.to.push(p);
                }
                if let Some(s) = g.swing {
                    let t = if s & 1 == 0 { from + 2 } else { to - 2 };
                    // To the left of the wall, unless it says the other side.
                    let up = (s & 2 == 0) == (axis == 0);
                    let (low, high) = if up { (line + half, line + half + g.wide) } else { (line - half - g.wide, line - half) };
                    let leaf = rect(t - 2, t + 2, low, high);
                    w.solid.push(leaf);
                    w.free.push(leaf);
                }
            }
            w.solid.push(rect(at, wall.b[axis] + half, line - half, line + half));
        }
        let stairs = |f: &Floor, up: bool, w: &mut Way| {
            for s in f.stairs {
                let (rise, end) = (f.height + SLAB, ends(s, f.height + SLAB)[usize::from(!up)]);
                let body = Rect::around(&s.corners(rise));
                w.solid.push(body);
                w.free.extend([body, Rect::at(end, AROUND)]);
                w.to.push(end);
            }
        };
        stairs(f, true, &mut w);
        if let Some(under) = n.checked_sub(1).map(|n| &self.floors[n]) {
            stairs(under, false, &mut w);
            if let Some(s) = under.stairs.first() {
                w.from = ends(s, under.height + SLAB)[1];
            }
        } else {
            w.free.push(Rect::at(self.entry, AROUND));
        }
        let voids = f.voids.iter().map(|v| Rect::area(*v));
        w.solid.extend(voids.clone());
        w.free.extend(voids);
        w.free.extend(f.stashes.iter().map(|s| Rect::at(*s, AROUND)));
        w
    }

    /// The interior, with the sizes of the objects as far as they are known.
    pub fn plan(&self, size: impl Fn(u64) -> Size) -> Plan {
        let mut house = Plan::default();
        for n in 0..self.floors.len() {
            house.put(n, self.floor(n, &size).0);
        }
        house
    }

    /// One of its floors, and the names of the pieces that found no place.
    fn floor(&self, n: usize, size: &impl Fn(u64) -> Size) -> (Plan, Vec<&'static str>) {
        let f = &self.floors[n];
        let walls = f.walls();
        let way = self.way(n, &walls);
        let inside: Vec<Rect> = f.parts().map(|(_, p)| f.inside(p, &walls)).collect();
        let ground = Ground { floor: f, inside, free: way.free.clone(), height: f.height };
        let all = Rect::around(&walls.iter().flat_map(|w| [w.a, w.b]).map(|p| p.map(f64::from)).collect::<Vec<_>>());
        let walk = Walk::new(all, &way.solid, way.from, way.to);
        let names: Vec<&'static str> = f.parts().flat_map(|(_, p)| p.pieces).map(|p| p.0).collect();
        let mut out = BTreeSet::new();
        let laid = loop {
            let laid = ground.furnish(size, &out);
            match walk.in_the_way(&laid.blocks, names.len()) {
                Some(piece) if out.insert(piece) => {}
                _ => break laid,
            }
        };
        let square = |a: &Area| vec![[a[0], a[1]], [a[2], a[1]], [a[2], a[3]], [a[0], a[3]]];
        let rooms = f.rooms.iter().map(|r| {
            let a = r.parts[0].at;
            Closed { at: [(a[0] + a[2]) / 2, (a[1] + a[3]) / 2], floor: finish(r.floor), ceiling: finish(r.ceiling), floor_turn: r.floor_turn, is: r.is, ..Closed::default() }
        });
        let rugs = f.rooms.iter().flat_map(|r| r.rugs);
        let plan = Plan {
            height: f.height,
            openings: f.openings(&walls),
            walls,
            rooms: rooms.collect(),
            items: laid.items,
            lights: laid.lights,
            entry: self.entry,
            facing: self.facing,
            stairs: f.stairs.iter().map(|s| Stair { finish: finish(f.steps), ..*s }).collect(),
            stashes: f.stashes.iter().map(|at| Stash { at: *at }).collect(),
            ceilings: f.trays.iter().map(|(a, up, wears)| Hollow { points: square(a), up: *up, finish: Some(finish(wears)), ..Hollow::default() }).collect(),
            voids: f.voids.iter().map(|a| Hollow { points: square(a), ..Hollow::default() }).collect(),
            zones: rugs.map(|(a, wears)| Hollow { points: square(a), finish: Some(finish(wears)), ..Hollow::default() }).collect(),
            above: Vec::new(),
        };
        (plan, laid.left.iter().map(|i| names[*i]).collect())
    }
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Model").field(&self.key).finish()
    }
}
