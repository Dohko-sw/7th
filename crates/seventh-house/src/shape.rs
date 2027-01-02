//! A plan as what the game draws and what one bumps into: faces, one part per finish, and boxes.
//! Metres from the plan's middle, x to the east, y to the north, z up from the floor. Everything
//! is one-sided: a face shows to who has its normal towards them, and turns clockwise for them.
//!
//! Storeys stand over each other at [`Plan::base`]: `wells` has the holes in the floors between
//! them, `stairs` what goes up through those.

use std::hash::{DefaultHasher, Hasher};

use crate::finish::{self, BARE_CEILING, BARE_FLOOR, FRAME, LEAF, STEEL};
use crate::hollow::Hollow;
use crate::plan::{Coat, Hole, Plan, SLAB};
use crate::rooms::{self, along, far, left, sub, Corner as Meet, Cut, Graph, Rooms, Way, P2};

mod furniture;
mod ladder;
pub mod doors;
mod stairs;
mod wells;

pub use furniture::alone;

/// The most corners a part has. The game counts them in 16 bits, and what puts them in its format
/// has some of them twice.
pub const MOST_CORNERS: usize = 40_000;
/// The most boxes the game takes with one part.
pub const MOST_SOLIDS: usize = 384;
/// A picture is not said to repeat more often than this over one face.
const REPEATS: f64 = 6.0;
/// Of a face: four, and one more for every line it is cut along.
const MOST_SIDES: usize = 12;

/// Centimetres: the skirting, and the frames around openings.
const SKIRT: (f64, f64) = (1.2, 8.0);
const FRAME_WIDE: f64 = 6.0;
const FRAME_OUT: f64 = 1.5;
/// With more stretches of wall than this, it is a trial of the drawing board: no skirting.
const MOST_SKIRTED: usize = 600;
/// What is left of a wall that is down (the editor's pointer takes it so), and what the top of a cut wall shows.
const STUB: f64 = 14.0;
const CUT: u8 = 5;
/// The nothing all around: at least this far.
const VOID: f64 = 3_000.0;
/// And for an editor's camera, that goes 60 m away.
const VOID_OPEN: f64 = 7_500.0;

type P3 = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Skin {
    /// The nothing around the home.
    Black,
    /// [`finish::LIST`]
    Finish(u8),
    /// The panes of windows.
    Night,
    /// What is under the storey an editor is on, from the darkest to the lightest:
    /// [`finish::GREYS`] of them.
    Grey(u8),
    /// All furniture of ours ([`crate::made`]).
    Made,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    /// In repeats of the picture, from its top: within 3 of 0.
    pub uv: [f32; 2],
}

/// A box, turned around z, then up around the way across it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    pub centre: [f32; 3],
    pub half: [f32; 3],
    /// Radians, to the left.
    pub turn: f32,
    /// Radians, how much its own x goes up.
    pub tilt: f32,
}

#[derive(Debug, Clone)]
pub struct Part {
    pub skin: Skin,
    pub corners: Vec<Corner>,
    pub faces: Vec<[u32; 3]>,
    pub solids: Vec<Solid>,
}

#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub parts: Vec<Part>,
    /// For each part, the storey it comes and goes with in an editor's view; 0 for what is always
    /// there, and for all of them when the whole home is shown.
    pub storeys: Vec<usize>,
}

impl Skin {
    pub fn picture(self) -> finish::Picture {
        match self {
            Skin::Finish(id) => finish::get(id).picture(),
            Skin::Night => finish::night(),
            Skin::Black => finish::black(),
            Skin::Grey(tone) => finish::grey(tone),
            Skin::Made => crate::made::paint::sheet(),
        }
    }

    /// Repeats per centimetre.
    fn scale(self) -> f64 {
        match self {
            Skin::Finish(id) => 0.01 / f64::from(finish::get(id).tile),
            Skin::Night | Skin::Black | Skin::Made => 0.0001,
            Skin::Grey(_) => 0.005,
        }
    }
}

impl Part {
    fn new(skin: Skin) -> Part {
        Part { skin, corners: Vec::new(), faces: Vec::new(), solids: Vec::new() }
    }

    /// The same for two parts that are the same.
    pub fn mark(&self) -> u64 {
        let mut h = DefaultHasher::new();
        std::hash::Hash::hash(&self.skin, &mut h);
        let mut put = |v: &[f32]| v.iter().for_each(|v| h.write_u32(v.to_bits()));
        for c in &self.corners {
            put(&c.at);
            put(&c.normal);
            put(&c.uv);
        }
        for s in &self.solids {
            put(&s.centre);
            put(&s.half);
            put(&[s.turn, s.tilt]);
        }
        for f in &self.faces {
            h.write_u32(f[0]);
            h.write_u32(f[1]);
            h.write_u32(f[2]);
        }
        h.finish()
    }

    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for c in &self.corners {
            for i in 0..3 {
                low[i] = low[i].min(c.at[i]);
                high[i] = high[i].max(c.at[i]);
            }
        }
        (low, high)
    }
}

/// The parts being filled: the open one of every skin.
#[derive(Default)]
struct Build {
    parts: Vec<Part>,
    /// For each part, whether it is of what changes with the walls that are down.
    loose: Vec<bool>,
    /// What is added now goes in such parts.
    walls: bool,
    /// Looked through for every face: seldom more than ten.
    open: Vec<((Skin, bool), usize)>,
    /// The storey each part goes with, and that of what is added now.
    storeys: Vec<usize>,
    storey: usize,
    /// Heights are from this one: that of the storey's floor.
    base: f64,
    /// What is added now is under the storey one is on.
    grey: bool,
    /// Corners of the furniture so far.
    furniture: usize,
    /// The sine and the cosine of how much the pictures are turned now.
    turned: Option<(f64, f64)>,
}

fn less(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn up(p: P2, z: f64) -> P3 {
    [p[0], p[1], z]
}

/// Of a flat outline without hollows, what is on one side of the line where `f` is 0.
fn cut_off(p: &[P3], f: impl Fn(P3) -> f64) -> Vec<P3> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (x, y) = (f(a), f(b));
        if x >= 0.0 {
            out.push(a);
        }
        if (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0) {
            // From the same end whichever side it is asked from: two halves meet exactly.
            let (a, b, x, y) = if a < b { (a, b, x, y) } else { (b, a, y, x) };
            let t = x / (x - y);
            out.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

/// Where a picture turned to the left, for who looks at it, is at a place. Down is above 0.
fn spun(turned: Option<(f64, f64)>, [u, v]: [f64; 2]) -> [f64; 2] {
    turned.map_or([u, v], |(sin, cos)| [u * cos - v * sin, v * cos + u * sin])
}

impl Build {
    /// The finish of what is added next, turned as it is there: until the next one, or [`Build::straight`].
    fn wear(&mut self, coat: Coat) -> Skin {
        self.turned = (coat.turn != 0).then(|| f64::from(coat.turn).to_radians().sin_cos());
        Skin::Finish(coat.finish)
    }

    fn straight(&mut self) {
        self.turned = None;
    }

    fn part(&mut self, skin: Skin, room: usize) -> &mut Part {
        let skin = match skin {
            Skin::Finish(id) if self.grey => Skin::Grey(finish::tone(id)),
            Skin::Night if self.grey => Skin::Grey(0),
            _ => skin,
        };
        let key = (skin, self.walls);
        let open = self.open.iter().position(|o| o.0 == key).unwrap_or(self.open.len());
        if open == self.open.len() || self.parts[self.open[open].1].corners.len() + room > MOST_CORNERS {
            self.parts.push(Part::new(skin));
            self.loose.push(self.walls);
            self.storeys.push(if matches!(skin, Skin::Black | Skin::Grey(_)) { 0 } else { self.storey });
            let new = (key, self.parts.len() - 1);
            if open == self.open.len() { self.open.push(new) } else { self.open[open] = new }
        }
        &mut self.parts[self.open[open].1]
    }

    /// A flat outline without hollows, whichever way it turns. `uv` in repeats, straight.
    fn flat(&mut self, skin: Skin, p: &[P3], normal: P3, uv: impl Fn(P3) -> [f64; 2]) {
        for k in 0..2 {
            let (low, high) = p.iter().map(|q| uv(*q)[k]).fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
            let line = (((low + 1e-6) / REPEATS).floor() + 1.0) * REPEATS;
            if line < high - 1e-6 {
                // One cell off, then the rest of it the same way.
                self.flat(skin, &cut_off(p, |q| line - uv(q)[k]), normal, &uv as &dyn Fn(P3) -> [f64; 2]);
                return self.flat(skin, &cut_off(p, |q| uv(q)[k] - line), normal, &uv as &dyn Fn(P3) -> [f64; 2]);
            }
        }
        let same = |a: P3, b: P3| less(a, b).iter().all(|v| v.abs() < 1e-3);
        let mut all = [[0.0; 3]; MOST_SIDES];
        let mut n = 0;
        for q in p.iter().take(MOST_SIDES) {
            if n == 0 || !same(all[n - 1], *q) {
                all[n] = *q;
                n += 1;
            }
        }
        while n > 1 && same(all[0], all[n - 1]) {
            n -= 1;
        }
        if n < 3 {
            return;
        }
        let p = &mut all[..n];
        let turns: f64 = (1..n - 1).map(|i| dot(cross(less(p[i], p[0]), less(p[i + 1], p[0])), normal)).sum();
        if turns > 0.0 {
            p.reverse();
        }
        let t = &mut [[0.0; 2]; MOST_SIDES][..n];
        t.iter_mut().zip(p.iter()).for_each(|(t, q)| *t = uv(*q));
        let shift = [0, 1].map(|k| {
            let middle = t.iter().map(|t| t[k]).sum::<f64>() / n as f64;
            (middle / REPEATS).floor() * REPEATS + REPEATS * 0.5
        });
        let base = self.base;
        let part = self.part(skin, n);
        let mut at = [0; MOST_SIDES];
        for (i, q) in p.iter().enumerate() {
            let c = Corner {
                at: [q[0], q[1], q[2] + base].map(|v| (v * 0.01) as f32),
                normal: normal.map(|v| v as f32),
                uv: [0, 1].map(|k| ((t[i][k] - shift[k]) as f32).clamp(-3.0, 3.0)),
            };
            let last = part.corners.len().saturating_sub(8);
            let known = part.corners[last..].iter().position(|k| *k == c);
            at[i] = known.map_or(part.corners.len(), |i| last + i) as u32;
            if known.is_none() {
                part.corners.push(c);
            }
        }
        for i in 1..n - 1 {
            let area = cross(less(p[i], p[0]), less(p[i + 1], p[0]));
            if dot(area, area) > 1e-4 {
                part.faces.push([at[0], at[i], at[i + 1]]);
            }
        }
    }

    /// An upright face between two points of the ground. `from`: where the first is along the
    /// wall; the picture runs on from there.
    fn upright(&mut self, skin: Skin, a: P2, b: P2, [low, high]: [f64; 2], normal: P2, from: f64) {
        if high - low < 0.05 || far(a, b) < 0.05 {
            return;
        }
        self.column(skin, a, b, &[low, high], &[low, high], normal, from);
    }

    /// The same whose sides have more corners: heights, going up.
    #[allow(clippy::too_many_arguments)]
    fn column(&mut self, skin: Skin, a: P2, b: P2, first: &[f64], second: &[f64], normal: P2, from: f64) {
        let (d, s, turned) = (rooms::unit(sub(b, a)), skin.scale(), self.turned);
        // To the right for who looks at it.
        let way = if d[0] * normal[1] - d[1] * normal[0] > 0.0 { -1.0 } else { 1.0 };
        let uv = move |p: P3| {
            let t = (p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1];
            spun(turned, [way * (from + t) * s, -p[2] * s])
        };
        let n = up(normal, 0.0);
        if first.len() == 2 && second.len() == 2 {
            return self.flat(skin, &[up(a, first[0]), up(b, second[0]), up(b, second[1]), up(a, first[1])], n, uv);
        }
        let (mut i, mut j) = (0, 0);
        while i + 1 < first.len() || j + 1 < second.len() {
            let (p, q) = (up(a, first[i]), up(b, second[j]));
            let up_first = j + 1 == second.len() || i + 1 < first.len() && first[i + 1] <= second[j + 1];
            let r = if up_first {
                i += 1;
                up(a, first[i])
            } else {
                j += 1;
                up(b, second[j])
            };
            self.flat(skin, &[p, q, r], n, uv);
        }
    }

    /// A level face, seen from above or from below.
    fn level(&mut self, skin: Skin, p: &[P2], z: f64, above: bool) {
        let (s, turned) = (skin.scale(), self.turned);
        let side = if above { -1.0 } else { 1.0 };
        let p: Vec<P3> = p.iter().map(|p| up(*p, z)).collect();
        self.flat(skin, &p, [0.0, 0.0, if above { 1.0 } else { -1.0 }], |p| spun(turned, [p[0] * s, side * p[1] * s]));
    }

    /// A box along a wall: `t` along it, `o` to its left, `z` up.
    fn block(&mut self, skin: Skin, at: P2, d: P2, t: [f64; 2], o: [f64; 2], z: [f64; 2]) {
        if t[1] - t[0] < 0.1 || o[1] - o[0] < 0.1 || z[1] - z[0] < 0.1 {
            return;
        }
        let l = left(d);
        let p = |t: f64, o: f64| along(along(at, d, t), l, o);
        let back = |v: P2| [-v[0], -v[1]];
        self.upright(skin, p(t[0], o[1]), p(t[1], o[1]), z, l, t[0]);
        self.upright(skin, p(t[0], o[0]), p(t[1], o[0]), z, back(l), t[0]);
        self.upright(skin, p(t[0], o[0]), p(t[0], o[1]), z, back(d), o[0]);
        self.upright(skin, p(t[1], o[0]), p(t[1], o[1]), z, d, o[0]);
        let flat = [p(t[0], o[0]), p(t[1], o[0]), p(t[1], o[1]), p(t[0], o[1])];
        self.level(skin, &flat, z[1], true);
        self.level(skin, &flat, z[0], false);
    }
}

/// One side of a stretch of wall: from where to where along the way, and those points.
#[derive(Clone, Copy)]
struct Side {
    from: f64,
    to: f64,
    first: P2,
    last: P2,
    /// Its start ends in the open; so does its end.
    open: [bool; 2],
    /// The face that closes its start.
    cap: Option<(P2, P2)>,
}

fn sides(g: &Graph, around: &rooms::Around, more: f64) -> Vec<Side> {
    let meets: Vec<Meet> = (0..g.edges.len() * 2).map(|w| g.corner(w, around.next[w], more)).collect();
    let side = |w: Way| {
        let (start, end) = (meets[w], meets[around.before[w ^ 1]]);
        let cap = (start.cap && far(start.first, start.second) > 0.05).then_some((start.first, start.second));
        Side { from: start.t, to: g.length(w) - end.u, first: start.first, last: end.second, open: [start.cap, end.cap], cap }
    };
    (0..meets.len()).map(side).collect()
}

impl Side {
    /// The point `t` along the way.
    fn at(&self, d: P2, t: f64) -> P2 {
        if t <= self.from {
            self.first
        } else if t >= self.to {
            self.last
        } else {
            along(self.first, d, t - self.from)
        }
    }
}

/// The cuts of an edge, less what the walls at its ends cover, in order.
fn cuts(g: &Graph, all: &[Side], edge: usize) -> Vec<Cut> {
    let len = g.length(edge * 2);
    let (l, r) = (&all[edge * 2], &all[edge * 2 + 1]);
    let (low, high) = (l.from.max(len - r.to), l.to.min(len - r.from));
    let trim = |c: &Cut| Cut { from: c.from.max(low), to: c.to.min(high), ..*c };
    let mut v: Vec<Cut> = g.edges[edge].cuts.iter().map(trim).filter(|c| c.to - c.from >= 5.0).collect();
    v.sort_by(|a, b| a.from.total_cmp(&b.from));
    v
}

pub fn build(plan: &Plan) -> Shape {
    build_as(plan, &[], false)
}

/// The same with some walls down, or open from above, all storeys in colour: see [`build_on`].
pub fn build_as(plan: &Plan, down: &[bool], open: bool) -> Shape {
    build_on(plan, None, down, open)
}

/// The same as an editor shows it from a storey: that one as it is, those under it grey and
/// without ceilings, those over it not at all. None: the whole home, as [`build`].
///
/// `down`: for each wall of that storey (the ground's when there is none), whether only its foot is
/// drawn; none is when it is not one for each. `open`: no ceiling, the walls closed on top. What is
/// drawn of these walls is then in parts of its own, without boxes: nothing else changes with
/// `down`. One bumps into everything as in [`build`], whatever is shown: the boxes are on what is
/// black, so they stay when one goes from a storey to another.
pub fn build_on(plan: &Plan, storey: Option<usize>, down: &[bool], open: bool) -> Shape {
    made(plan, storey, down, open, false, &[])
}

/// That storey alone with its ceiling, for who looks at it from under its floor: only what one sees
/// from there is drawn.
pub fn build_under(plan: &Plan, storey: usize, down: &[bool]) -> Shape {
    made(plan, Some(storey), down, false, true, &[])
}

/// `apart`: for each opening, those of a storey after those under it, whether its leaves are not of this ([`doors`]).
fn made(plan: &Plan, storey: Option<usize>, down: &[bool], open: bool, from_under: bool, apart: &[bool]) -> Shape {
    let on = storey.map(|n| n.min(plan.storeys() - 1));
    let mut levels: Vec<Level> = (0..plan.storeys()).filter_map(|n| Some(Level::of(plan.storey(n)?, f64::from(plan.base(n))))).collect();
    let mut first = 0;
    for l in &mut levels {
        l.apart = apart.iter().skip(first).take(l.plan.openings.len()).copied().collect();
        first += l.plan.openings.len();
    }
    let top = levels.last().map_or(0.0, |l| l.base + l.h);
    let (low, high) = levels.iter().map(|l| extent(&l.rooms.graph)).reduce(|(a, b), (c, d)| {
        ([a[0].min(c[0]), a[1].min(c[1])], [b[0].max(d[0]), b[1].max(d[1])])
    }).unwrap_or_default();
    let reach = [low[0], low[1], high[0], high[1]].iter().fold(VOID, |m, v| m.max(v.abs() + 200.0));

    let mut b = Build::default();
    let last = levels.last().map_or(0.0, |l| f64::from(l.plan.top() - l.plan.height));
    nothing(&mut b, low, high, top + last, if open || from_under { reach.max(VOID_OPEN) } else { reach }, !open);
    // First what keeps one from falling, whatever the walls are.
    let slab = |x: [f64; 2], y: [f64; 2], z: [f64; 2]| Solid {
        centre: [x, y, z].map(|v| ((v[0] + v[1]) * 0.005) as f32),
        half: [x, y, z].map(|v| ((v[1] - v[0]) * 0.005) as f32),
        turn: 0.0,
        tilt: 0.0,
    };
    let (r, all, tall) = (reach, [-reach, reach], [0.0, (top + 200.0).max(1000.0)]);
    let (from, to) = ([low[0] - 100.0, low[1] - 100.0], [high[0] + 100.0, high[1] + 100.0]);
    let mut solids = vec![
        slab(all, all, [-100.0, 0.0]),
        slab([from[0], to[0]], [from[1], to[1]], [top, top + 50.0]),
        slab([r, r + 50.0], all, tall),
        slab([-r - 50.0, -r], all, tall),
        slab(all, [r, r + 50.0], tall),
        slab(all, [-r - 50.0, -r], tall),
    ];
    let wells: Vec<Vec<wells::Well>> = (0..=levels.len()).map(|n| {
        let Some(l) = levels.get(n) else { return Vec::new() };
        let stairs = plan.wells(n).into_iter().map(|w| w.to_vec());
        stairs.chain(l.plan.voids.iter().flat_map(Hollow::pieces)).collect()
    }).collect();
    for (n, l) in levels.iter().enumerate().skip(1) {
        solids.extend(wells::slab(from, to, [l.base - f64::from(SLAB), l.base], &wells[n]));
    }
    for l in &levels {
        solids.extend(bumps(l));
    }

    let mut coming: Vec<stairs::Laid> = Vec::new();
    for (n, l) in levels.iter().enumerate() {
        let hidden = on.is_some_and(|on| n > on || from_under && n < on);
        let under = on.is_some_and(|on| n < on);
        // What is not shown is bumped into all the same.
        let mut unseen = Build::default();
        let b = if hidden { &mut unseen } else { &mut b };
        (b.base, b.grey, b.storey) = (l.base, under, if on == Some(n) { n } else { 0 });
        let laid: Vec<stairs::Laid> = l.plan.stairs.iter().map(|s| stairs::Laid::of(s, l.plan.height)).collect();
        if !hidden {
            let down = if n == on.unwrap_or(0) && down.len() == l.plan.walls.len() { down } else { &[] };
            l.draw(b, down, open || under, !under && (open || down.contains(&true)), [&wells[n], &wells[n + 1]]);
            let voids: Vec<wells::Well> = l.plan.voids.iter().flat_map(Hollow::pieces).collect();
            for w in plan.wells(n) {
                wells::edges(b, &w, &voids, true);
            }
            if n > 0 && (open || on.is_some()) {
                l.band(b);
            }
        }
        for h in &l.plan.voids {
            let near: Vec<&stairs::Laid> = coming.iter().filter(|s| l.together(s.middle(), h.inside())).collect();
            wells::void(b, l, h, h.rail(&plan.coming(n)).unwrap_or(FRAME), &near, &mut solids);
        }
        for s in &coming {
            let near = l.plan.voids.iter().filter(|h| l.together(s.middle(), h.inside()));
            s.guard(b, l, &near.flat_map(Hollow::pieces).collect::<Vec<_>>(), &mut solids);
        }
        for s in &laid {
            s.draw(b, l, &mut solids);
        }
        // An editor looks from above: nothing of it changes what one stands on.
        furniture::draw(b, &l.plan.items, (!open).then_some(&mut solids), from_under);
        coming = laid;
    }
    (b.base, b.grey) = (0.0, false);

    let mut some = solids.chunks(MOST_SOLIDS);
    b.parts[0].solids = some.next().unwrap_or_default().to_vec();
    for some in some {
        // Boxes go with something drawn: a speck under the floor.
        b.open.clear();
        b.level(Skin::Black, &[[0.0, 0.0], [5.0, 0.0], [5.0, 5.0], [0.0, 5.0]], -50.0, false);
        b.parts.last_mut().expect("just drawn").solids = some.to_vec();
    }
    let (parts, storeys) = b.parts.into_iter().zip(b.storeys).filter(|(p, _)| !p.faces.is_empty()).unzip();
    Shape { parts, storeys }
}

/// One storey, worked out.
struct Level {
    plan: Plan,
    /// Its floor, over the ground's.
    base: f64,
    h: f64,
    rooms: Rooms,
    plain: Vec<Side>,
    /// None when there are too many walls for a skirting.
    skirts: Vec<Side>,
    cuts: Vec<Vec<Cut>>,
    /// For each edge, whether there is a room on both sides: between two one goes through, what
    /// leads out stays shut.
    inner: Vec<bool>,
    /// For each opening, whether its leaves are objects of their own; none when none is.
    apart: Vec<bool>,
}

impl Level {
    fn of(plan: Plan, base: f64) -> Level {
        let rooms = rooms::of(&plan);
        let g = &rooms.graph;
        let around = g.around(|_| true);
        let plain = sides(g, &around, 0.0);
        let skirts = if g.edges.len() <= MOST_SKIRTED { sides(g, &around, SKIRT.0) } else { Vec::new() };
        let cuts = (0..g.edges.len()).map(|e| cuts(g, &plain, e)).collect();
        let inner = (0..g.edges.len()).map(|e| rooms.beside(e * 2).is_some() && rooms.beside(e * 2 + 1).is_some()).collect();
        Level { h: f64::from(plan.height), plan, base, rooms, plain, skirts, cuts, inner, apart: Vec::new() }
    }

    /// `split`: what is of the walls in parts of its own. `wells`: in its floor and in its ceiling.
    fn draw(&self, b: &mut Build, down: &[bool], open: bool, split: bool, wells: [&[wells::Well]; 2]) {
        let (g, h) = (&self.rooms.graph, self.h);
        let low_wall: Vec<bool> = g.edges.iter().map(|e| down.get(e.wall).copied().unwrap_or(false)).collect();
        // What is drawn in the walls: nothing in those that are down.
        let shown: Vec<Vec<Cut>> = self.cuts.iter().zip(&low_wall).map(|(c, &l)| if l { Vec::new() } else { c.clone() }).collect();
        b.walls = split;
        let tall: Vec<f64> = low_wall.iter().map(|&l| if l { STUB.min(h) } else { h }).collect();
        walls(b, g, &self.plain, &shown, &tall);
        if open || split {
            tops(b, g, &self.plain, &tall, h, open);
        }
        for w in (0..self.skirts.len()).filter(|&w| self.rooms.beside(w).is_some() && !low_wall[w / 2]) {
            skirting(b, g, w, &self.plain[w], &self.skirts[w], &self.cuts[w / 2]);
        }
        for (e, cuts) in shown.iter().enumerate() {
            for c in cuts {
                opening(b, &self.plan, g, e, c, self.inner[e], h, self.is_apart(c.opening));
            }
        }
        b.walls = false;
        floors(b, self, !open, wells);
        // The tops of the walls that stand under a mezzanine's hole.
        for w in wells[1].iter().filter(|_| !open) {
            for e in 0..g.edges.len() {
                for p in footprint(g, &self.plain, e) {
                    fan(b, Skin::Finish(CUT), &wells::within(&p, w), h, true);
                }
            }
        }
        for w in wells[0] {
            // A wall that goes over it, from below.
            for (e, edge) in g.edges.iter().enumerate() {
                for p in footprint(g, &self.plain, e) {
                    fan(b, Skin::Finish(edge.left.finish), &wells::within(&p, w), 0.0, false);
                }
            }
        }
    }

    fn is_apart(&self, opening: usize) -> bool {
        self.apart.get(opening).copied().unwrap_or(false)
    }

    /// The edge of its floor, seen from outside.
    fn band(&self, b: &mut Build) {
        for (w, side) in self.plain.iter().enumerate().filter(|(w, _)| self.rooms.beside(*w).is_none()) {
            let normal = left(self.rooms.graph.heading(w));
            b.upright(Skin::Finish(CUT), side.first, side.last, [-f64::from(SLAB), 0.0], normal, 0.0);
        }
    }
}

/// A level outline without hollows, however many corners it has.
fn fan(b: &mut Build, skin: Skin, p: &[P2], z: f64, above: bool) {
    if p.len() <= MOST_SIDES {
        return b.level(skin, p, z, above);
    }
    for i in 1..p.len() - 1 {
        b.level(skin, &[p[0], p[i], p[i + 1]], z, above);
    }
}

fn extent(g: &Graph) -> (P2, P2) {
    let start = ([f64::MAX; 2], [f64::MIN; 2]);
    let (low, high) = g.nodes.iter().fold(start, |(l, h), p| {
        ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])
    });
    if low[0] > high[0] { ([0.0; 2], [0.0; 2]) } else { (low, high) }
}

/// The black all around, seen from inside, and its back, which keeps the sun out. A roof too: a
/// ceiling only shows from below, and lets light through from above.
fn nothing(b: &mut Build, low: P2, high: P2, h: f64, r: f64, roof: bool) {
    for (r, inside) in [(r, true), (r + 50.0, false)] {
        for (d, side) in [([1.0, 0.0], [0.0, 1.0]), ([-1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [1.0, 0.0]), ([0.0, -1.0], [1.0, 0.0])] {
            let m = along([0.0; 2], d, r);
            let normal = if inside { [-d[0], -d[1]] } else { d };
            b.upright(Skin::Black, along(m, side, -r), along(m, side, r), [-r, r], normal, 0.0);
        }
        let all = [[-r, -r], [r, -r], [r, r], [-r, r]];
        b.level(Skin::Black, &all, r, !inside);
        b.level(Skin::Black, &all, -r, inside);
    }
    if !roof {
        return;
    }
    let (l, m) = ([low[0] - 60.0, low[1] - 60.0], [high[0] + 60.0, high[1] + 60.0]);
    for above in [true, false] {
        b.level(Skin::Black, &[l, [m[0], l[1]], m, [l[0], m[1]]], if above { h + 12.0 } else { h + 10.0 }, above);
    }
}

/// What only shows from above, or beside a wall that is down: the tops of the walls, and the ends
/// of those that stand where they meet one that does not.
fn tops(b: &mut Build, g: &Graph, all: &[Side], tall: &[f64], h: f64, open: bool) {
    let mut cut = vec![false; g.nodes.len()];
    for (edge, _) in g.edges.iter().zip(tall).filter(|(_, t)| **t < h) {
        (cut[edge.a], cut[edge.b]) = (true, true);
    }
    for (e, (edge, &z)) in g.edges.iter().zip(tall).enumerate() {
        let (a, c) = (g.nodes[edge.a], g.nodes[edge.b]);
        let skin = Skin::Finish(CUT);
        if open || z < h {
            for p in footprint(g, all, e) {
                b.level(skin, &p, z, true);
            }
        }
        if z < h {
            continue;
        }
        for (w, node, near) in [(e * 2, edge.a, a), (e * 2 + 1, edge.b, c)] {
            if cut[node] && !all[w].open[0] {
                // From its left round to its right, as an end in the open is.
                for (p, q) in [(all[w].first, near), (near, all[w ^ 1].last)] {
                    let to = rooms::unit(sub(q, p));
                    b.upright(skin, p, q, [0.0, h], [to[1], -to[0]], 0.0);
                }
            }
        }
    }
}

/// What a stretch of wall covers of the floor. Both ends go on to where the middle lines meet. In a
/// tight corner a piece would be inside out: the wall next to it covers that.
fn footprint(g: &Graph, all: &[Side], e: usize) -> impl Iterator<Item = [P2; 3]> {
    let (l, r) = (all[e * 2], all[e * 2 + 1]);
    let (a, c) = (g.nodes[g.edges[e].a], g.nodes[g.edges[e].b]);
    let pieces = [[r.last, r.first, l.last], [r.last, l.last, l.first], [r.first, c, l.last], [l.first, a, r.last]];
    pieces.into_iter().filter(|p| rooms::twice_area(p) > 0.5)
}

fn walls(b: &mut Build, g: &Graph, all: &[Side], cuts: &[Vec<Cut>], tall: &[f64]) {
    for (w, side) in all.iter().enumerate() {
        let h = tall[w / 2];
        let edge = &g.edges[w / 2];
        let (back, len, d) = (w % 2 == 1, g.length(w), g.heading(w));
        let normal = left(d);
        let skin = b.wear(if back { edge.right } else { edge.left });
        // Where a point of the way is along the whole wall, counted on this way.
        let from = |t: f64| if back { t - len - edge.from } else { t + edge.from };
        if let Some((p, q)) = side.cap {
            let to = rooms::unit(sub(q, p));
            b.upright(skin, p, q, [0.0, h], [to[1], -to[0]], 0.0);
        }
        if side.to - side.from < 0.1 {
            continue;
        }
        let mut at = side.from;
        let mut edges = vec![0.0, h];
        let turned: Vec<Cut> = if back {
            cuts[w / 2].iter().rev().map(|c| Cut { from: len - c.to, to: len - c.from, ..*c }).collect()
        } else {
            cuts[w / 2].clone()
        };
        for c in &turned {
            let mut next = vec![0.0];
            next.extend([c.sill, c.top].into_iter().filter(|z| (0.05..h - 0.05).contains(z)));
            next.push(h);
            let (p, q) = (side.at(d, c.from), side.at(d, c.to));
            if c.from - at > 0.05 {
                b.column(skin, side.at(d, at), p, &edges, &next, normal, from(at));
            }
            b.upright(skin, p, q, [0.0, c.sill], normal, from(c.from));
            b.upright(skin, p, q, [c.top, h], normal, from(c.from));
            (at, edges) = (c.to, next);
        }
        if side.to - at > 0.05 {
            b.column(skin, side.at(d, at), side.last, &edges, &[0.0, h], normal, from(at));
        }
    }
    b.straight();
}

fn skirting(b: &mut Build, g: &Graph, w: Way, wall: &Side, out: &Side, cuts: &[Cut]) {
    let (d, len) = (g.heading(w), g.length(w));
    let skin = Skin::Finish(FRAME);
    let mut gaps: Vec<[f64; 2]> = cuts.iter().filter(|c| c.sill < SKIRT.1).map(|c| {
        if w % 2 == 1 { [len - c.to, len - c.from] } else { [c.from, c.to] }
    }).collect();
    gaps.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // Its corners are nearer or further than the wall's, unless the wall is not there at all.
    let (first, last) = (wall.from, wall.to);
    let mut at = first;
    for [from, to] in gaps.into_iter().chain([[last, last]]) {
        let (start, end) = (at <= first, from >= last);
        // In a tight corner its front would end before it starts.
        let long = (if end { out.to } else { from }) - (if start { out.from } else { at });
        if from - at > SKIRT.0 * 2.0 && long > 0.1 {
            let p = [if start { wall.first } else { wall.at(d, at) }, if end { wall.last } else { wall.at(d, from) }];
            let on = |t: f64| along(along(g.nodes[g.start(w)], left(d), g.edges[w / 2].half + SKIRT.0), d, t);
            let q = [if start { out.first } else { on(at) }, if end { out.last } else { on(from) }];
            let z = [0.0, SKIRT.1];
            b.upright(skin, q[0], q[1], z, left(d), at);
            b.level(skin, &[p[0], p[1], q[1], q[0]], z[1], true);
            if !start || wall.open[0] {
                b.upright(skin, p[0], q[0], z, [-d[0], -d[1]], 0.0);
            }
            if !end || wall.open[1] {
                b.upright(skin, p[1], q[1], z, d, 0.0);
            }
        }
        at = to;
    }
}

/// The inside of an opening and what is in it, but for the leaves that are `apart`.
#[allow(clippy::too_many_arguments)]
fn opening(b: &mut Build, plan: &Plan, g: &Graph, e: usize, c: &Cut, inner: bool, h: f64, apart: bool) {
    let (at, d, edge) = (g.nodes[g.edges[e].a], g.heading(e * 2), &g.edges[e]);
    let (o, half) = (&plan.openings[c.opening], edge.half);
    let l = left(d);
    let p = |t: f64, o: f64| along(along(at, d, t), l, o);
    let coats = match o.kind {
        Hole::Arch => [edge.left, edge.right],
        Hole::Door | Hole::Window => [Coat { finish: o.frame.unwrap_or(FRAME), turn: 0 }; 2],
    };
    for (coat, out) in [(coats[0], half), (coats[1], -half)] {
        let skin = b.wear(coat);
        b.upright(skin, p(c.from, 0.0), p(c.from, out), [c.sill, c.top], d, 0.0);
        b.upright(skin, p(c.to, 0.0), p(c.to, out), [c.sill, c.top], [-d[0], -d[1]], 0.0);
        let flat = [p(c.from, 0.0), p(c.to, 0.0), p(c.to, out), p(c.from, out)];
        if c.sill > 0.05 {
            b.level(skin, &flat, c.sill, true);
        }
        if c.top < h - 0.05 {
            b.level(skin, &flat, c.top, false);
        }
    }
    b.straight();
    let frame = Skin::Finish(o.frame.unwrap_or(FRAME));
    let wood = Skin::Finish(o.leaf.unwrap_or(LEAF));
    let mut block = |skin, t, o, z| b.block(skin, at, d, t, o, z);
    match o.kind {
        Hole::Arch => {}
        Hole::Door => {
            let deep = [-half - FRAME_OUT, half + FRAME_OUT];
            let head = (c.top + FRAME_WIDE).min(h);
            block(frame, [c.from - FRAME_WIDE, c.from + 2.0], deep, [c.sill, head]);
            block(frame, [c.to - 2.0, c.to + FRAME_WIDE], deep, [c.sill, head]);
            block(frame, [c.from + 2.0, c.to - 2.0], deep, [c.top - 2.0, head]);
            if !inner {
                let (t, z) = ([c.from + 2.0, c.to - 2.0], [c.sill + 0.5, c.top - 2.0]);
                match single(o.style) {
                    (style, false) => leaf(&mut block, wood, style, t, z, false, true),
                    (style, true) => {
                        let m = (t[0] + t[1]) * 0.5;
                        leaf(&mut block, wood, style, [t[0], m - 0.4], z, false, true);
                        leaf(&mut block, wood, style, [m + 0.4, t[1]], z, true, true);
                        block(wood, [m - 0.4, m + 0.4], [-1.0, 1.0], z);
                    }
                }
            } else if !apart {
                for s in standing(plan, g, c.opening) {
                    let mut block = |skin, t, o, z| b.block(skin, s.at, s.d, t, o, z);
                    leaf(&mut block, wood, single(o.style).0, [0.0, s.wide], [c.sill + 0.5, c.top - 2.0], false, false);
                }
            }
        }
        Hole::Window => {
            let (deep, bar) = ([-3.5, 3.5], 4.5);
            block(frame, [c.from, c.from + bar], deep, [c.sill, c.top]);
            block(frame, [c.to - bar, c.to], deep, [c.sill, c.top]);
            let (t, z) = ([c.from + bar, c.to - bar], [c.sill + bar, c.top - bar]);
            block(frame, t, deep, [c.sill, z[0]]);
            block(frame, t, deep, [z[1], c.top]);
            let (across, over) = [(0, 0), (1, 0), (1, 1), (2, 2)][usize::from(o.style % 4)];
            for i in 1..=across {
                let m = t[0] + (t[1] - t[0]) * f64::from(i) / f64::from(across + 1);
                block(frame, [m - 1.5, m + 1.5], [-2.5, 2.5], z);
            }
            for i in 1..=over {
                let m = z[0] + (z[1] - z[0]) * f64::from(i) / f64::from(over + 1);
                block(frame, t, [-2.2, 2.2], [m - 1.5, m + 1.5]);
            }
            if c.sill > 5.0 {
                block(frame, [c.from - 4.0, c.to + 4.0], [-half - 3.0, half + 3.0], [c.sill - 3.0, c.sill + 0.6]);
            }
            if !inner {
                for (side, out) in [(l, 0.4), ([-l[0], -l[1]], -0.4)] {
                    let q = [p(t[0], out), p(t[1], out)];
                    let (w, tall) = ((t[1] - t[0]).max(1.0), (z[1] - z[0]).max(1.0));
                    let uv = |q: P3| {
                        let s = (q[0] - at[0]) * d[0] + (q[1] - at[1]) * d[1];
                        [(s - t[0]) / w, (z[1] - q[2]) / tall]
                    };
                    let face = [up(q[0], z[0]), up(q[1], z[0]), up(q[1], z[1]), up(q[0], z[1])];
                    b.flat(Skin::Night, &face, up(side, 0.0), uv);
                }
            }
        }
    }
}

/// A door that stands open: its hinges, the way it goes from them, and how wide it is.
struct Standing {
    at: P2,
    d: P2,
    wide: f64,
}

/// Square to its wall, just out of its frame: in no one's way.
fn standing(plan: &Plan, g: &Graph, opening: usize) -> Vec<Standing> {
    let o = &plan.openings[opening];
    let Some(swing) = o.swing.filter(|_| o.kind == Hole::Door) else { return Vec::new() };
    let [a, z] = g.ends[o.wall];
    let d = rooms::unit(sub(z, a));
    let (half, side) = (f64::from(plan.walls[o.wall].thick) * 0.5, if swing & 2 == 0 { left(d) } else { [d[1], -d[0]] });
    let (from, to) = (f64::from(o.at) - f64::from(o.wide) * 0.5, f64::from(o.at) + f64::from(o.wide) * 0.5);
    let wide = to - from - 4.0;
    let one = |t: f64, wide: f64| Standing { at: along(along(a, d, t), side, half + FRAME_OUT + 0.3), d: side, wide };
    match (single(o.style).1, swing & 1 == 0) {
        (true, _) => vec![one(from, wide * 0.5), one(to, wide * 0.5)],
        (false, true) => vec![one(from, wide)],
        (false, false) => vec![one(to, wide)],
    }
}

/// The style of one leaf, and whether there are two of them.
fn single(style: u8) -> (u8, bool) {
    match style {
        3 => (0, true),
        7 => (6, true),
        s => (s, false),
    }
}

/// A door, hinged where `t` starts. `back`: at its other end. `glass`: there is the night behind
/// it; else one sees through.
fn leaf(block: &mut impl FnMut(Skin, [f64; 2], [f64; 2], [f64; 2]), wood: Skin, style: u8, t: [f64; 2], z: [f64; 2], back: bool, glass: bool) {
    let (wide, tall) = (t[1] - t[0], z[1] - z[0]);
    let part = |a: f64, b: f64, c: f64, d: f64| ([t[0] + wide * a, t[0] + wide * b], [z[0] + tall * c, z[0] + tall * d]);
    let flat = [-2.0, 2.0];
    // A pane in its rails: wood around, and bars across it and up it.
    let mut pane = |stile: f64, low: f64, across: u8, up: u8| {
        let s = stile.min(wide * 0.25);
        let (inside, z) = ([t[0] + s, t[1] - s], [z[0] + low, z[1]]);
        block(wood, [t[0], inside[0]], flat, z);
        block(wood, [inside[1], t[1]], flat, z);
        block(wood, inside, flat, [z[1] - s, z[1]]);
        let z = [z[0], z[1] - s];
        for i in 1..=up {
            let m = inside[0] + (inside[1] - inside[0]) * f64::from(i) / f64::from(up + 1);
            block(wood, [m - 1.0, m + 1.0], [-1.5, 1.5], z);
        }
        for i in 1..=across {
            let m = z[0] + (z[1] - z[0]) * f64::from(i) / f64::from(across + 1);
            block(wood, inside, [-1.4, 1.4], [m - 1.0, m + 1.0]);
        }
        if glass {
            block(Skin::Night, inside, [-0.5, 0.5], z);
        }
    };
    match style {
        1 => {
            block(wood, t, flat, z);
            for (t, z) in [part(0.14, 0.86, 0.07, 0.42), part(0.14, 0.86, 0.52, 0.94)] {
                block(wood, t, [-2.8, 2.8], z);
            }
        }
        2 => {
            pane(12.0, tall * 0.32, 0, 0);
            block(wood, t, flat, [z[0], z[0] + tall * 0.32]);
        }
        // Wide boards lying, a groove between them.
        4 => {
            block(wood, t, [-1.4, 1.4], z);
            for i in 0..5 {
                let low = z[0] + tall * f64::from(i) / 5.0;
                block(wood, t, [-2.2, 2.2], [low + if i == 0 { 0.0 } else { 0.7 }, low + tall / 5.0 - if i == 4 { 0.0 } else { 0.7 }]);
            }
        }
        5 => {
            block(wood, t, [-1.8, 1.8], z);
            for (a, b) in [(0.12, 0.46), (0.54, 0.88)] {
                for (c, d) in [(0.06, 0.38), (0.45, 0.76), (0.82, 0.95)] {
                    let (t, z) = part(a, b, c, d);
                    block(wood, t, [-2.8, 2.8], z);
                }
            }
        }
        6 => {
            pane(5.0, 45.0f64.min(tall * 0.3), 3, 1);
            block(wood, t, flat, [z[0], z[0] + 45.0f64.min(tall * 0.3)]);
        }
        // Upright boards held by three across.
        8 => {
            block(wood, t, [-1.2, 1.2], z);
            for i in 0..6 {
                let (t, z) = part(f64::from(i) / 6.0, f64::from(i + 1) / 6.0, 0.0, 1.0);
                block(wood, [t[0] + if i == 0 { 0.0 } else { 0.6 }, t[1] - if i == 5 { 0.0 } else { 0.6 }], [-2.0, 2.0], z);
            }
            for low in [0.07, 0.47, 0.86] {
                let (t, z) = part(0.0, 1.0, low, low + 0.08);
                block(wood, t, [-3.2, 3.2], z);
            }
        }
        9 => {
            let (slit, up) = part(0.26, 0.40, 0.12, 0.90);
            block(wood, [t[0], slit[0]], flat, z);
            block(wood, [slit[1], t[1]], flat, z);
            block(wood, slit, flat, [z[0], up[0]]);
            block(wood, slit, flat, [up[1], z[1]]);
            if glass {
                block(Skin::Night, slit, [-0.5, 0.5], up);
            }
        }
        _ => block(wood, t, flat, z),
    }
    let steel = Skin::Finish(STEEL);
    let (hand, bar) = if back { (t[0] + 6.0, [t[0] + 4.8, t[0] + 16.0]) } else { (t[1] - 6.0, [t[1] - 16.0, t[1] - 4.8]) };
    if wide > 24.0 && tall > 110.0 {
        let z = [z[0] + 100.0, z[0] + 102.2];
        block(steel, [hand - 1.2, hand + 1.2], [-5.5, 5.5], z);
        for o in [[-7.0, -5.0], [5.0, 7.0]] {
            block(steel, bar, o, z);
        }
    }
}

fn floors(b: &mut Build, l: &Level, ceilings: bool, wells: [&[wells::Well]; 2]) {
    let (plan, rooms, h) = (&l.plan, &l.rooms, l.h);
    let (bare, over) = (Coat { finish: BARE_FLOOR, turn: 0 }, Coat { finish: BARE_CEILING, turn: 0 });
    let mut chosen = vec![(bare, over); rooms.all.len()];
    for r in plan.rooms.iter().rev() {
        if let Some(i) = rooms.holding([r.at[0] as f32, r.at[1] as f32]) {
            chosen[i] = (Coat { finish: r.floor, turn: r.floor_turn }, Coat { finish: r.ceiling, turn: r.ceiling_turn });
        }
    }
    // Where the ceiling is at another height, it is not at this one.
    let cut: Vec<wells::Well> = if ceilings { wells[1].iter().cloned().chain(plan.ceilings.iter().flat_map(Hollow::pieces)).collect() } else { Vec::new() };
    for c in plan.ceilings.iter().filter(|_| ceilings) {
        let own = rooms.find(c.inside()).map_or(over, |i| chosen[i].1);
        wells::recess(b, c, own, h);
    }
    let zones: Vec<(Coat, Vec<wells::Well>)> = plan.zones.iter().map(|z| (Coat { finish: z.finish.unwrap_or(BARE_FLOOR), turn: z.turn }, z.pieces())).collect();
    for (room, (floor, ceiling)) in rooms.all.iter().zip(chosen) {
        let all: Vec<Vec<P2>> = rooms::floor(room).iter().map(|t| t.to_vec()).collect();
        if ceilings {
            wells::cover(b, all.iter().map(|t| (ceiling, t.clone())).collect(), &cut, h, false);
        }
        wells::cover(b, wells::zoned(floor, all, &zones), wells[0], 0.0, true);
    }
    if rooms.all.is_empty() {
        // Walls being drawn: something to stand on all the same.
        let (low, high) = extent(&rooms.graph);
        let all = vec![low, [high[0], low[1]], high, [low[0], high[1]]];
        if ceilings {
            wells::cover(b, vec![(over, all.clone())], &cut, h, false);
        }
        wells::cover(b, vec![(bare, all)], wells[0], 0.0, true);
    }
    b.straight();
}

/// The walls as boxes, less the openings one goes through.
fn bumps(l: &Level) -> Vec<Solid> {
    let Level { plan, base, h, rooms: Rooms { graph: g, .. }, cuts, inner, .. } = l;
    let (base, h) = (*base, *h);
    let mut out = Vec::new();
    for (i, wall) in plan.walls.iter().enumerate() {
        let [a, z] = g.ends[i];
        let (d, len) = (rooms::unit(sub(z, a)), far(a, z));
        let mut free: Vec<Cut> = Vec::new();
        for &(e, back) in &g.of_wall[i] {
            let n = sub(g.nodes[g.edges[e].a], a);
            let start = n[0] * d[0] + n[1] * d[1];
            for c in cuts[e].iter().filter(|c| inner[e] && plan.openings[c.opening].kind != Hole::Window) {
                let (from, to) = if back { (start - c.to, start - c.from) } else { (start + c.from, start + c.to) };
                free.push(Cut { from, to, ..*c });
            }
        }
        for s in free.iter().filter(|c| !l.is_apart(c.opening)).flat_map(|c| standing(plan, g, c.opening).into_iter().map(move |s| (s, c))) {
            let (s, c) = s;
            let m = along(s.at, s.d, s.wide * 0.5);
            out.push(Solid {
                centre: up(m, base + (c.sill + c.top) * 0.5).map(|v| (v * 0.01) as f32),
                half: [(s.wide * 0.005) as f32, 0.02, ((c.top - c.sill) * 0.005) as f32],
                turn: s.d[1].atan2(s.d[0]) as f32,
                tilt: 0.0,
            });
        }
        free.sort_by(|a, b| a.from.total_cmp(&b.from));
        let half = (f64::from(wall.thick) * 0.005) as f32;
        let mut put = |from: f64, to: f64, low: f64, high: f64| {
            if to - from > 1.0 && high - low > 1.0 {
                let m = along(a, d, (from + to) * 0.5);
                out.push(Solid {
                    centre: up(m, base + (low + high) * 0.5).map(|v| (v * 0.01) as f32),
                    half: [((to - from) * 0.005) as f32, half, ((high - low) * 0.005) as f32],
                    turn: d[1].atan2(d[0]) as f32,
                    tilt: 0.0,
                });
            }
        };
        let mut at = 0.0;
        for c in &free {
            put(at, c.from, 0.0, h);
            put(c.from, c.to, 0.0, c.sill);
            put(c.from, c.to, c.top, h);
            at = c.to;
        }
        put(at, len, 0.0, h);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::plan::{Opening, Room, Wall, FINISHES, MOST_OPENINGS, MOST_WALLS};

    mod storeys;

    /// The same numbers every time.
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
        fn within(&mut self, low: f64, high: f64) -> f64 {
            low + (high - low) * self.roll()
        }
    }

    fn wall(a: [i32; 2], b: [i32; 2], thick: i32) -> Wall {
        Wall { a, b, thick, left: 3, right: 12, ..Default::default() }
    }

    fn hole(wall: usize, kind: Hole, style: u8, at: i32, wide: i32, sill: i32, high: i32) -> Opening {
        Opening { wall, kind, style, at, wide, sill, high, swing: (kind == Hole::Door).then_some(style % 4), ..Opening::default() }
    }

    fn square(more: &[Wall], openings: &[Opening]) -> Plan {
        let mut p = Plan::default();
        p.walls.extend(more);
        p.openings = openings.to_vec();
        p.check().unwrap();
        p
    }

    fn nasty() -> Vec<(&'static str, Plan)> {
        let door = |w, at| hole(w, Hole::Door, 0, at, 90, 0, 210);
        let across = wall([0, -400], [0, 400], 10);
        let mut list = vec![
            ("the first", Plan::default()),
            ("a T", square(&[across], &[door(4, 400), door(0, 200)])),
            ("a cross", square(&[across, wall([-400, 0], [400, 0], 30)], &[door(4, 200), door(5, 600)])),
            ("over the edge", square(&[wall([0, -700], [0, 700], 20)], &[door(4, 700)])),
            ("a dead end", square(&[wall([0, -400], [0, 100], 25)], &[door(4, 45)])),
            ("a wall alone", square(&[wall([-100, 0], [100, 40], 25)], &[])),
            ("slanted", square(&[wall([-400, -400], [400, 400], 12), wall([-400, 100], [100, 400], 40)], &[door(4, 700), door(5, 200)])),
            ("narrow", square(&[wall([-400, -400], [400, -330], 20), wall([-400, 0], [400, 20], 50)], &[])),
            ("openings at the ends", square(&[across], &[
                door(4, 45), door(4, 755), hole(0, Hole::Window, 2, 75, 150, 90, 120), hole(1, Hole::Arch, 0, 400, 600, 0, 280),
                hole(2, Hole::Window, 3, 660, 280, 0, 280), hole(3, Hole::Door, 2, 60, 120, 0, 210), hole(3, Hole::Door, 3, 200, 160, 0, 210),
            ])),
            ("an opening over a T", square(&[wall([0, -400], [0, 0], 15), wall([-400, 0], [400, 0], 15)], &[
                hole(5, Hole::Arch, 0, 400, 300, 0, 230), hole(0, Hole::Window, 1, 400, 200, 80, 130),
            ])),
            ("short walls", square(&[
                wall([0, 0], [20, 0], 50), wall([20, 0], [20, 20], 8), wall([20, 20], [40, 20], 50), wall([40, 20], [40, 41], 20),
                wall([400, 100], [380, 100], 50), wall([-390, 390], [-370, 370], 50),
            ], &[])),
            ("other widths", {
                let mut p = Plan::default();
                for (w, t) in p.walls.iter_mut().zip([8, 50, 20, 33]) {
                    w.thick = t;
                }
                p.walls.push(wall([-400, 0], [0, 0], 8));
                p.walls.push(wall([0, 0], [400, 0], 50));
                p
            }),
            ("one over the other", square(&[wall([-300, -400], [600, -400], 30), wall([400, 400], [400, -400], 10)], &[door(0, 200), door(5, 300)])),
            ("open", {
                let mut p = Plan::default();
                p.walls.pop();
                p
            }),
        ];
        // A round room, and a block in the middle of it.
        let ring = |n: i32, r: f64| -> Vec<Wall> {
            let at = |i: i32| {
                let a = f64::from(i % n) / f64::from(n) * std::f64::consts::TAU;
                [(a.cos() * r) as i32, (a.sin() * r) as i32]
            };
            (0..n).map(|i| wall(at(i), at(i + 1), 15)).collect()
        };
        let round = Plan { walls: [ring(40, 900.0), ring(12, 200.0)].concat(), openings: vec![door(3, 70)], ..Plan::default() };
        list.push(("round", round));
        list
    }

    fn largest() -> Plan {
        let mut walls = Vec::new();
        for i in 0..80 {
            let at = -2_900 + i * 73;
            walls.push(Wall { a: [at, -3_000], b: [at, 3_000], thick: 10, left: (i % 32) as u8, right: 5, ..Default::default() });
            walls.push(Wall { a: [-3_000, at], b: [3_000, at], thick: 12, left: 7, right: (i % 32) as u8, ..Default::default() });
        }
        let opening = |i: usize| hole(i, Hole::Window, 3, 3_000, 40, 60, 100);
        Plan { height: 600, openings: (0..MOST_OPENINGS).map(opening).collect(), walls, ..Plan::default() }
    }

    #[test]
    fn a_door_between_two_rooms_stands_open_beside_its_hole() {
        let mut p = Plan::default();
        let mid = p.walls.len();
        p.walls.push(wall([0, -400], [0, 400], 10));
        p.openings = vec![Opening { wall: mid, at: 400, wide: 90, high: 210, ..Opening::default() }];
        let of = |p: &Plan| {
            let s = build(p);
            (s.parts.iter().map(|p| p.corners.len()).sum::<usize>(), s.parts.iter().flat_map(|p| p.solids.clone()).collect::<Vec<_>>())
        };
        let bare = of(&p);
        for style in 0..10 {
            for swing in 0..crate::plan::SWINGS {
                p.openings[0] = Opening { style, swing: Some(swing), ..p.openings[0] };
                let (corners, solids) = of(&p);
                let leaves = solids.iter().filter(|s| (s.half[1] - 0.02).abs() < 1e-6).collect::<Vec<_>>();
                assert!(corners > bare.0);
                assert_eq!((solids.len() - bare.1.len(), leaves.len()), (if single(style).1 { (2, 2) } else { (1, 1) }));
                for l in leaves {
                    // On the side it opens to, off the hole one goes through.
                    assert_eq!(l.centre[0] > 0.0, swing & 2 != 0, "{l:?}");
                    assert!(l.centre[1].abs() >= 0.44 && l.centre[0].abs() - l.half[0] > 0.05, "{l:?}");
                }
            }
        }
        // One that leads out is shut, however it opens.
        p.openings[0].wall = 0;
        let shut = of(&p);
        p.openings[0].swing = None;
        assert_eq!(of(&p), shut);
    }

    /// As many walls and openings as a plan has, the way one draws them: rooms side by side.
    fn full() -> Plan {
        let mut walls = Vec::new();
        for i in 0..=8 {
            for j in 0..8 {
                let (at, from) = (i * 400 - 1_600, j * 400 - 1_600);
                walls.push(wall([at, from], [at, from + 400], 15));
                walls.push(wall([from, at], [from + 400, at], 15));
            }
        }
        for i in 0..16 {
            let [x, y] = [i % 4, i / 4].map(|v| v * 800 - 1_600);
            walls.push(wall([x + 200, y], [x + 200, y + 250], 10));
        }
        let kinds = [Hole::Door, Hole::Window, Hole::Arch];
        let opening = |i: usize| hole(i, kinds[i % 3], i as u8, 200, 100, if i % 3 == 1 { 90 } else { 0 }, 120);
        Plan { openings: (0..MOST_OPENINGS).map(opening).collect(), walls, ..Plan::default() }
    }

    fn random(d: &mut Dice) -> Plan {
        let mut p = Plan::default();
        let n = 3 + (d.roll() * 40.0) as usize;
        while p.walls.len() < n {
            // Often on a grid, often from where another one is.
            let mut end = |p: &Plan| {
                if d.roll() < 0.5 {
                    let w = p.walls[(d.roll() * p.walls.len() as f64) as usize];
                    return if d.roll() < 0.5 { w.a } else { w.b };
                }
                let step = if d.roll() < 0.7 { 50.0 } else { 1.0 };
                [0, 1].map(|_| ((d.within(-600.0, 600.0) / step).round() * step) as i32)
            };
            let w = Wall { a: end(&p), b: end(&p), thick: d.within(8.0, 50.0) as i32, left: 1, right: 4, ..Default::default() };
            if w.length() >= 20.0 {
                p.walls.push(w);
            }
        }
        for _ in 0..20 {
            let i = (d.roll() * n as f64) as usize;
            let wide = d.within(40.0, 200.0) as i32;
            let at = d.within(0.0, f64::from(p.walls[i].length())) as i32;
            let kind = [Hole::Door, Hole::Window, Hole::Arch][(d.roll() * 3.0) as usize];
            let sill = if kind == Hole::Window { 80 } else { 0 };
            p.openings.push(hole(i, kind, (d.roll() * 4.0) as u8, at, wide, sill, 200));
            if p.check().is_err() {
                p.openings.pop();
            }
        }
        p.check().unwrap();
        p
    }

    fn sound(name: &str, s: &Shape) {
        for p in &s.parts {
            assert!(!p.faces.is_empty() && p.corners.len() <= MOST_CORNERS && p.faces.len() <= 65_535, "{name}");
            assert!(p.solids.len() <= MOST_SOLIDS, "{name}");
            for c in &p.corners {
                assert!(c.at.iter().chain(&c.normal).chain(&c.uv).all(|v| v.is_finite()), "{name}: {c:?}");
                assert!(c.uv.iter().all(|v| v.abs() <= 3.0), "{name}: {c:?}");
                assert!((c.normal.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3, "{name}: {c:?}");
            }
            for f in &p.faces {
                let [a, b, c] = f.map(|i| p.corners[i as usize]);
                let v = |p: Corner| p.at.map(f64::from);
                let turn = cross(less(v(b), v(a)), less(v(c), v(a)));
                assert!(dot(turn, turn).sqrt() > 1e-8, "{name}: a face of nothing {a:?} {b:?} {c:?}");
                assert!(dot(turn, a.normal.map(f64::from)) < 0.0, "{name}: it turns the wrong way {a:?} {b:?} {c:?}");
                assert!(a.normal == b.normal && b.normal == c.normal);
            }
            for q in &p.solids {
                assert!(q.half.iter().all(|h| *h > 0.0) && q.centre.iter().all(|c| c.is_finite()), "{name}: {q:?}");
            }
        }
    }

    struct Face {
        a: P3,
        u: P3,
        v: P3,
        out: P3,
    }

    fn faces(s: &Shape) -> Vec<Face> {
        s.parts.iter().flat_map(|p| p.faces.iter().map(|f| {
            let [a, b, c] = f.map(|i| p.corners[i as usize].at.map(f64::from));
            let (u, v) = (less(b, a), less(c, a));
            Face { a, u, v, out: cross(v, u) }
        })).collect()
    }

    /// The nearest thing that way: how far, and whether its front is what is seen.
    fn look(faces: &[Face], from: P3, d: P3) -> Option<(f64, bool)> {
        let mut best: Option<(f64, bool)> = None;
        for f in faces {
            let h = cross(d, f.v);
            let det = dot(f.u, h);
            if det.abs() < 1e-12 {
                continue;
            }
            let s = less(from, f.a);
            let u = dot(s, h) / det;
            let q = cross(s, f.u);
            let v = dot(d, q) / det;
            let t = dot(f.v, q) / det;
            if u < 0.0 || v < 0.0 || u + v > 1.0 || t < 1e-6 || best.is_some_and(|b| b.0 <= t) {
                continue;
            }
            best = Some((t, dot(f.out, d) < 0.0));
        }
        best
    }

    /// From anywhere in a room, whichever way one looks there is the front of something, and it
    /// is not the nothing outside.
    fn closed(name: &str, p: &Plan, s: &Shape, looks: usize) {
        closed_at(name, p, 0.0, &[], s, looks);
    }

    /// The same for one storey, whose floor is at `base`; not from where stairs are.
    fn closed_at(name: &str, p: &Plan, base: f64, stairs: &[wells::Well], s: &Shape, looks: usize) {
        let rooms = rooms::of(p);
        let faces = faces(s);
        let mut d = Dice(0x5EED);
        let (low, high) = extent(&rooms.graph);
        let clear = |q: P2| {
            let on_stairs = |w: &wells::Well| (0..w.len()).all(|i| {
                let d = rooms::unit(sub(w[(i + 1) % w.len()], w[i]));
                rooms::cross(d, sub(q, w[i])) > -12.0
            });
            !stairs.iter().any(on_stairs) && rooms.graph.ends.iter().zip(&p.walls).all(|([a, b], w)| {
                let (d, len) = (rooms::unit(sub(*b, *a)), far(*a, *b));
                let r = sub(q, *a);
                let t = (r[0] * d[0] + r[1] * d[1]).clamp(0.0, len);
                far(q, along(*a, d, t)) > f64::from(w.thick) * 0.75 + 9.0
            })
        };
        let mut done = 0;
        for _ in 0..looks * 40 {
            let q = [d.within(low[0], high[0]), d.within(low[1], high[1])];
            if done == looks || rooms.find(q).is_none() || !clear(q) {
                continue;
            }
            done += 1;
            let from = up(q, base + d.within(12.0, f64::from(p.height) - 5.0)).map(|v| v * 0.01);
            for _ in 0..8 {
                let way = [d.within(-1.0, 1.0), d.within(-1.0, 1.0), d.within(-0.6, 0.6)];
                let seen = look(&faces, from, way);
                assert!(seen.is_some_and(|s| s.1), "{name}: from {from:?} towards {way:?}: {seen:?}");
                let (t, _) = seen.unwrap();
                let at = [0, 1].map(|k| (from[k] + way[k] * t) * 100.0);
                let near = (0..2).all(|k| at[k] > low[k] - 60.0 && at[k] < high[k] + 60.0);
                // Nothing is in an arch, even one that leads out.
                let out = p.openings.iter().any(|o| o.kind == Hole::Arch && o.wall < 4);
                assert!(near || out, "{name}: out of the home from {from:?} towards {way:?}");
            }
        }
        assert!(done > 0 || rooms.all.is_empty(), "{name}: no place to look from");
    }

    #[test]
    fn a_home_is_closed_and_every_face_shows_to_who_is_in_it() {
        for (name, p) in nasty() {
            let s = build(&p);
            sound(name, &s);
            closed(name, &p, &s, 150);
        }
    }

    #[test]
    fn whatever_is_drawn_makes_a_shape_the_game_takes() {
        let mut d = Dice(7);
        for i in 0..150 {
            sound(&format!("random {i}"), &build(&random(&mut d)));
        }
    }

    fn inside(s: &Solid, p: [f32; 3]) -> bool {
        let (x, y) = (p[0] - s.centre[0], p[1] - s.centre[1]);
        let (sin, cos) = s.turn.sin_cos();
        let (x, y, z) = (x * cos + y * sin, y * cos - x * sin, p[2] - s.centre[2]);
        let (sin, cos) = s.tilt.sin_cos();
        let q = [x * cos + z * sin, y, z * cos - x * sin];
        (0..3).all(|k| q[k].abs() <= s.half[k])
    }

    fn solid(s: &Shape, p: [f32; 3]) -> bool {
        s.parts.iter().any(|q| q.solids.iter().any(|b| inside(b, p)))
    }

    #[test]
    fn one_walks_through_a_door_between_two_rooms_and_not_through_what_leads_out() {
        let across = wall([0, -400], [0, 400], 10);
        let p = square(&[across], &[
            hole(4, Hole::Door, 0, 400, 90, 0, 210), hole(4, Hole::Window, 0, 600, 100, 90, 120),
            hole(0, Hole::Door, 0, 200, 90, 0, 210), hole(1, Hole::Window, 0, 400, 100, 90, 120), hole(2, Hole::Arch, 0, 200, 100, 0, 210),
        ]);
        let s = build(&p);
        assert!(!solid(&s, [0.0, 0.0, 1.0]), "the door inside");
        assert!(solid(&s, [0.0, 0.0, 2.3]) && solid(&s, [0.0, 0.6, 1.0]), "around it");
        assert!(solid(&s, [0.0, 2.0, 1.5]), "a window inside");
        assert!(solid(&s, [-2.0, -4.0, 1.0]) && solid(&s, [4.0, 0.0, 1.5]) && solid(&s, [2.0, 4.0, 1.0]), "outside");
        assert!(solid(&s, [1.0, 1.0, -0.01]) && !solid(&s, [1.0, 1.0, 0.01]), "the floor");
        assert!(solid(&s, [1.0, 1.0, 2.81]) && !solid(&s, [1.0, 1.0, 2.79]), "the ceiling");
        // A slanted wall is where it is drawn.
        let s = build(&square(&[wall([-200, -200], [200, 100], 20)], &[]));
        assert!(solid(&s, [0.0, -0.5, 1.0]) && !solid(&s, [0.0, -0.8, 1.0]) && !solid(&s, [-1.5, 0.5, 1.0]));
    }

    #[test]
    fn each_room_has_the_floor_that_was_chosen_for_it() {
        let mut p = square(&[wall([0, -400], [0, 400], 10)], &[]);
        p.rooms = vec![Room { at: [-200, 0], floor: 23, ceiling: 15, ..Default::default() }, Room { at: [900, 0], floor: 25, ceiling: 25, ..Default::default() }];
        let s = build(&p);
        let area = |skin| -> f64 {
            let parts = s.parts.iter().filter(|p| p.skin == skin);
            parts.flat_map(|p| p.faces.iter().map(|f| {
                let [a, b, c] = f.map(|i| p.corners[i as usize].at.map(f64::from));
                let level = p.corners[f[0] as usize].normal[2].abs();
                dot(cross(less(b, a), less(c, a)), cross(less(b, a), less(c, a))).sqrt() * 0.5 * f64::from(level)
            })).sum()
        };
        for (skin, want) in [(23, 32.0), (15, 32.0), (BARE_FLOOR, 32.0), (BARE_CEILING, 32.0), (25, 0.0)] {
            assert!((area(Skin::Finish(skin)) - want).abs() < 0.01, "{skin}: {}", area(Skin::Finish(skin)));
        }
    }

    #[test]
    fn a_part_that_did_not_change_keeps_its_mark() {
        let (p, mut q) = (Plan::default(), Plan::default());
        q.walls[2].left = 12;
        let marks = |p: &Plan| -> HashMap<Skin, u64> { build(p).parts.iter().map(|p| (p.skin, p.mark())).collect() };
        let (a, b) = (marks(&p), marks(&q));
        assert_eq!(a, marks(&p));
        assert_eq!(a[&Skin::Black], b[&Skin::Black]);
        assert_ne!(a[&Skin::Finish(0)], b[&Skin::Finish(0)]);
        assert!(b.contains_key(&Skin::Finish(12)) && !a.contains_key(&Skin::Finish(12)));
        assert!(FINISHES as usize >= a.len());
    }

    #[test]
    fn the_largest_plan_fits() {
        let p = full();
        assert_eq!((p.walls.len(), p.check()), (MOST_WALLS, Ok(())));
        sound("full", &build(&p));
        closed("full", &p, &build(&p), 60);
        let p = largest();
        assert_eq!((p.walls.len(), p.check()), (MOST_WALLS, Ok(())));
        let s = build(&p);
        sound("the largest", &s);
        let boxes: usize = s.parts.iter().map(|p| p.solids.len()).sum();
        assert!(boxes >= MOST_WALLS && s.parts.len() <= 64, "{boxes} {}", s.parts.len());
    }

    /// `cargo test --release -p seventh-house fast -- --ignored --nocapture`
    #[test]
    #[ignore = "a time, for a release build"]
    fn the_largest_plan_is_fast() {
        for (name, p) in [("a full plan", full()), ("the first", Plan::default()), ("80 walls across 80", largest())] {
            let mut best = f64::MAX;
            for _ in 0..10 {
                let t = std::time::Instant::now();
                let s = std::hint::black_box(build(&p));
                best = best.min(t.elapsed().as_secs_f64() * 1e3);
                std::hint::black_box(s.parts.iter().map(Part::mark).sum::<u64>());
            }
            let s = build(&p);
            let sum = |f: fn(&Part) -> usize| s.parts.iter().map(f).sum::<usize>();
            println!("{name}: {best:.2} ms, {} parts, {} corners, {} faces, {} boxes",
                s.parts.len(), sum(|p| p.corners.len()), sum(|p| p.faces.len()), sum(|p| p.solids.len()));
            // The last is 6,241 rooms nobody draws: only said.
            assert!(best < 20.0 || s.parts.len() > 30);
        }
    }

    /// One view of each: open with none, one, every other and all of the walls down.
    fn views(p: &Plan) -> Vec<Vec<bool>> {
        let n = p.walls.len();
        vec![vec![], (0..n).map(|i| i == 0).collect(), (0..n).map(|i| i % 2 == 0).collect(), vec![true; n]]
    }

    #[test]
    fn from_above_one_sees_only_fronts_whatever_walls_are_down() {
        for (name, p) in nasty() {
            for down in views(&p) {
                let s = build_as(&p, &down, true);
                sound(name, &s);
                let faces = faces(&s);
                let (low, high) = extent(&rooms::of(&p).graph);
                let mut d = Dice(0xCAFE);
                let mut wrong = 0;
                for _ in 0..600 {
                    let from = [d.within(-15.0, 15.0), d.within(-15.0, 15.0), d.within(6.0, 20.0)];
                    let to = [d.within(low[0], high[0]) * 0.01, d.within(low[1], high[1]) * 0.01, 0.0];
                    let seen = look(&faces, from, less(to, from));
                    wrong += usize::from(!seen.is_some_and(|s| s.1));
                }
                // Tight corners may have a sliver.
                assert!(wrong <= 3, "{name}, {down:?}: {wrong} looks of 600 see a back");
            }
        }
    }

    #[test]
    fn a_wall_that_is_down_leaves_its_foot_and_what_one_bumps_into() {
        let p = square(&[], &[hole(0, Hole::Door, 0, 400, 90, 0, 210)]);
        let (up, down) = (build_as(&p, &[], true), build_as(&p, &[true, false, false, false], true));
        let boxes = |s: &Shape| s.parts.iter().flat_map(|p| p.solids.clone()).collect::<Vec<_>>();
        assert_eq!(boxes(&up), boxes(&down));
        assert_eq!(boxes(&up), boxes(&build(&p)));
        // Straight down on the middle of the first wall, off its door.
        let (a, b) = (p.walls[0].a.map(f64::from), p.walls[0].b.map(f64::from));
        let at = along(a, rooms::unit(sub(b, a)), 100.0).map(|v| v * 0.01);
        let height = |s: &Shape| 20.0 - look(&faces(s), [at[0], at[1], 20.0], [0.0, 0.0, -1.0]).unwrap().0;
        assert!((height(&up) - f64::from(p.height) * 0.01).abs() < 0.01, "{}", height(&up));
        assert!((height(&down) - 0.14).abs() < 0.01, "{}", height(&down));
    }

    #[test]
    fn a_wall_that_flips_changes_no_part_with_boxes_nor_the_floors() {
        for (name, p) in nasty() {
            let marks = |down: &[bool]| -> Vec<(bool, u64)> {
                build_as(&p, down, true).parts.iter().map(|p| (!p.solids.is_empty(), p.mark())).collect()
            };
            let (a, b) = (marks(&[]), marks(&views(&p)[2]));
            let solid = |v: &[(bool, u64)]| v.iter().filter(|m| m.0).copied().collect::<Vec<_>>();
            assert_eq!(solid(&a), solid(&b), "{name}");
            assert!(a.iter().filter(|m| b.contains(m)).count() >= 2, "{name}: the nothing and the floor");
        }
    }

    #[test]
    fn a_wrong_number_of_walls_down_is_none() {
        let p = Plan::default();
        let marks = |s: Shape| s.parts.iter().map(Part::mark).collect::<Vec<_>>();
        assert_eq!(marks(build_as(&p, &[true], false)), marks(build(&p)));
        assert_eq!(marks(build_as(&p, &[false; 4], false)), marks(build(&p)));
    }

    /// The faces of finishes one stands on at a point of the ground floor, and how their picture goes
    /// there: how much its right goes east and north, in repeats per centimetre.
    fn under_foot(s: &Shape, q: P2) -> Vec<(u8, P2)> {
        let mut out = Vec::new();
        for part in &s.parts {
            let Skin::Finish(id) = part.skin else { continue };
            for f in &part.faces {
                let c = f.map(|i| part.corners[i as usize]);
                if c.iter().any(|c| c.normal[2] < 0.5 || c.at[2].abs() > 1e-4) {
                    continue;
                }
                let at = c.map(|c| [f64::from(c.at[0]) * 100.0, f64::from(c.at[1]) * 100.0]);
                let turns = [0, 1, 2].map(|i| rooms::cross(sub(at[(i + 1) % 3], at[i]), sub(q, at[i])));
                if turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0) {
                    let (a, b) = (sub(at[1], at[0]), sub(at[2], at[0]));
                    let [u, v] = [1, 2].map(|i| f64::from(c[i].uv[0] - c[0].uv[0]));
                    let whole = rooms::cross(a, b);
                    out.push((id, [(u * b[1] - v * a[1]) / whole, (v * a[0] - u * b[0]) / whole]));
                }
            }
        }
        out
    }

    #[test]
    fn a_floor_in_several_finishes_is_whole_and_the_last_one_shows() {
        use crate::hollow::Hollow;
        let zone = |points: &[[i32; 2]], round: i32, finish: u8, turn: i32| {
            let mut h = Hollow { points: points.to_vec(), finish: Some(finish), turn, ..Hollow::default() };
            h.set_round(None, round);
            h.check().unwrap();
            h
        };
        let l = [[-300, -300], [200, -300], [200, 0], [0, 0], [0, 250], [-300, 250]];
        let mut p = Plan { zones: vec![
            zone(&[[-392, -392], [0, -392], [0, 0], [-392, 0]], 0, 20, 0),
            zone(&l, 90, 25, 90),
            // Over the walls, and past them.
            zone(&[[100, 100], [600, 100], [600, 600], [100, 600]], 0, 30, 30),
            zone(&[[-80, -80], [80, -80], [80, 80], [-80, 80]], 1_500, 33, 45),
        ], ..Plan::default() };
        p.walls.push(Wall { a: [0, -400], b: [0, 400], thick: 12, ..Wall::default() });
        p.rooms[0].at = [-200, 0];
        p.rooms.push(Room { at: [200, 0], floor: 18, floor_turn: -90, ..Room::default() });
        p.check().unwrap();
        let s = build(&p);
        sound("zones", &s);
        closed("zones", &p, &s, 200);
        let mut d = Dice(0x20E5);
        let mut each = std::collections::HashSet::new();
        for _ in 0..2_000 {
            let q = [d.within(-385.0, 385.0), d.within(-385.0, 385.0)];
            if q[0].abs() < 8.0 || p.zones.iter().any(|z| {
                let r = z.outline();
                (0..r.len()).any(|i| {
                    let (a, b) = (r[i], r[(i + 1) % r.len()]);
                    let d = rooms::unit(sub(b, a));
                    let t = { let v = sub(q, a); (v[0] * d[0] + v[1] * d[1]).clamp(0.0, far(a, b)) };
                    far(q, along(a, d, t)) < 0.5
                })
            }) {
                continue;
            }
            let own = &p.rooms[usize::from(q[0] > 0.0)];
            let over = p.zones.iter().rev().find(|z| crate::hollow::holds(&z.outline(), q));
            let (finish, turn) = over.map_or((own.floor, own.floor_turn), |z| (z.finish.unwrap(), z.turn));
            let there = under_foot(&s, q);
            // On the line between two faces, none.
            if there.is_empty() {
                continue;
            }
            assert_eq!((there.len(), there[0].0), (1, finish), "at {q:?}");
            let (sin, cos) = f64::from(turn).to_radians().sin_cos();
            let scale = Skin::Finish(finish).scale();
            let [east, north] = there[0].1.map(|v| v / scale);
            assert!((east - cos).abs() < 0.02 && (north - sin).abs() < 0.02, "at {q:?}: {east} {north}, turned {turn}");
            each.insert((finish, turn));
        }
        assert_eq!(each.len(), 6);
    }

    #[test]
    fn the_picture_of_a_wall_and_of_a_ceiling_is_turned_as_one_sees_it() {
        let mut p = Plan::default();
        let i = p.walls.iter().position(|w| w.a[1] == 400 && w.b[1] == 400).unwrap();
        let left = p.walls[i].a[0] > p.walls[i].b[0];
        p.walls[i].wear(left, Coat { finish: 7, turn: 90 });
        (p.rooms[0].ceiling, p.rooms[0].ceiling_turn) = (9, 90);
        let s = build(&p);
        sound("turned", &s);
        // What its right goes along: up on a wall; from under the ceiling, with the east to one's
        // right, the south is up.
        for (finish, way) in [(7, [0.0, 0.0, 1.0]), (9, [0.0, -1.0, 0.0])] {
            let part = s.parts.iter().find(|p| p.skin == Skin::Finish(finish)).unwrap();
            let f = part.faces[0].map(|i| part.corners[i as usize]);
            for (a, b) in [(f[0], f[1]), (f[1], f[2])] {
                let go: f64 = (0..3).map(|k| f64::from(b.at[k] - a.at[k]) * 100.0 * way[k]).sum();
                let u = f64::from(b.uv[0] - a.uv[0]) / Skin::Finish(finish).scale();
                assert!((u - go).abs() < 0.5, "{finish}: {u} for {go}");
            }
        }
    }

    #[test]
    fn a_plan_of_before_has_no_new_word_and_one_of_now_is_read_back() {
        let was = String::from_utf8(Plan::default().write()).unwrap();
        assert!(!was.contains("turn\":0") && !was.contains("zones") && !was.contains("_turn"), "{was}");
        let mut p = Plan::default();
        p.walls[0].left_turn = 45;
        p.rooms[0].floor_turn = -90;
        p.zones = vec![crate::hollow::Hollow { points: vec![[0, 0], [100, 0], [100, 100]], finish: Some(20), turn: 15, ..Default::default() }];
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()));
        p.zones[0].turn = 4_000;
        assert!(p.check().is_err());
        p.zones = vec![crate::hollow::Hollow { points: vec![[0, 0], [100, 0], [100, 100]], ..Default::default() }; crate::plan::MOST_ZONES + 1];
        assert!(p.check().is_err());
    }
}
