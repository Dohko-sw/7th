//! Where the objects are photographed, many in one picture, and how the picture is cut.
//!
//! The camera never moves: it looks down a little, and each object stands in a cell of the middle
//! of its picture (clear of the game's map), turned so that all are seen from the same side.
//! Those of a picture are of about one size, and as far as that size asks: a bed fills its cell as
//! a cup does. Around them is a closed box of our own, plain and pale: a dark object is told from
//! it, the sun and the sky stay out, and the title's own exposure has the same thing to look at in
//! every picture. Each object has a lamp above it to the left, so none is in the dark at the edge.
//!
//! What is cut out is seen again as by a camera of its own that looks straight at the object:
//! nothing leans or is drawn wide at the edges. Then it is made as bright as its backdrop asks for:
//! the wall is behind the objects and gets a few times less light than they do, so it is brought to
//! a middling grey, never to a pale one, which would leave of a light object nothing but white.

use seventh_house::catalogue::{Object, Place};
use seventh_house::edit::FOV;
use seventh_house::plan::{Item, Light};
use seventh_house::shape::{Corner, Part, Skin};

use super::super::jpeg;
use crate::photo::Frame;

/// The lowest and highest corner of an object from its origin, in metres.
pub(super) type Bounds = ([f32; 3], [f32; 3]);
type V = [f32; 3];

/// The way these photos are made, for the folder and the server: one more, and all are taken again.
pub(super) const MADE: i64 = 2;

/// A cell's side and how many rows, in heights of the picture.
const CELL: f32 = 0.18;
const ROWS: usize = 3;
const COLUMNS: f32 = 9.0;
/// How far down the camera looks, and how far an object is turned to its right, in degrees.
const TILT: f32 = 20.0;
const TURN: f32 = -30.0;
/// The largest objects of the first class, in metres; each class goes to 1.41 times the one before.
const LEAST: f32 = 0.122;
pub(super) const CLASSES: usize = 12;
/// Larger still: one at a time, in a cell as high as the three rows.
pub(super) const ALONE: usize = CLASSES;
/// How far the objects are, and the wall behind them, in sizes of the class: far enough that one
/// at the picture's edge, which looks wider there, stays out of its neighbour's photo.
const AWAY: f32 = 9.2;
const BEHIND: f32 = 11.9;
/// From an object to its lamp, in sizes: to the camera, to the left and up; at least in metres.
const LAMP: V = [1.6, 0.8, 1.0];
const LAMP_LEAST_M: f32 = 1.2;
/// What the lamps give together where the objects are: a lamp of power 9 at 1.7 m.
const LIT: f32 = 3.0;
/// A share of 20, as `scene` draws the lights of a plan.
const FULL: f32 = 20.0;
/// The scene draws no more of them.
const LAMPS: usize = seventh_house::plan::MOST_LIGHTS;

/// The side of a photo in pixels, how much of it the object fills, and how good it is kept.
pub(super) const SIDE: usize = 160;
const FILLS: f32 = 0.86;
const QUALITY: u32 = 84;
/// The backdrop, when nothing in front of it is too bright for that.
const GREY: [f32; 3] = [118.0, 122.0, 128.0];
/// The brightest of an object, but for a few points of it, is at most this.
const BRIGHT: f32 = 236.0;
const POINTS: f32 = 0.03;
/// With more of an object than this at the end of what the picture can hold, its shape is lost.
pub(super) const FULL_WHITE: f32 = 250.0;
pub(super) const LOST: f32 = 0.2;
/// Under this there is no light at all.
pub(super) const DARK: f32 = 14.0;
/// A photo with less than this share of it unlike its backdrop shows nothing.
const EMPTY: f32 = 0.003;
const UNLIKE: f32 = 10.0;

pub(super) fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(super) fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    a.map(|v| v / l)
}

/// `x` of `a`, `y` of `b` and `z` of `c`.
pub(super) fn sum(a: V, x: f32, b: V, y: f32, c: V, z: f32) -> V {
    std::array::from_fn(|i| a[i] * x + b[i] * y + c[i] * z)
}

/// Around z, to the left.
fn turned(a: V, degrees: f32) -> V {
    let (s, c) = degrees.to_radians().sin_cos();
    [a[0] * c - a[1] * s, a[0] * s + a[1] * c, a[2]]
}

/// The camera's right, ahead and up.
fn eye() -> [V; 3] {
    let (s, c) = TILT.to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// The tangent of half of what the camera sees, up and down.
pub(super) fn half_view() -> f32 {
    (FOV * 0.5).to_radians().tan()
}

pub(super) fn corners((low, high): &Bounds) -> [V; 8] {
    std::array::from_fn(|i| std::array::from_fn(|k| if i >> k & 1 == 0 { low[k] } else { high[k] }))
}

/// What the camera is held at, from the set's own place.
pub(super) fn shot(at: V) -> crate::natives::Shot {
    crate::natives::Shot { pos: at, pitch: -TILT, yaw: 0.0, fov: None }
}

/// The catalogue's size of an object, until the game says its own.
pub(super) fn guess(o: &Object) -> Bounds {
    let [w, d, h] = o.size.map(|v| v as f32 / 100.0);
    match o.place {
        Place::Floor | Place::Small => ([-w * 0.5, -d * 0.5, 0.0], [w * 0.5, d * 0.5, h]),
        Place::Wall => ([-w * 0.5, -d, -h * 0.5], [w * 0.5, 0.0, h * 0.5]),
        Place::Ceiling => ([-w * 0.5, -d * 0.5, -h], [w * 0.5, d * 0.5, 0.0]),
    }
}

/// By how large it looks from the camera's side.
pub(super) fn class(b: &Bounds) -> usize {
    let [right, _, up] = eye();
    let all = corners(b).map(|q| turned(q, TURN));
    let wide = |way: V| {
        let on = all.map(|q| dot(q, way));
        on.iter().fold(f32::MIN, |m, v| m.max(*v)) - on.iter().fold(f32::MAX, |m, v| m.min(*v))
    };
    let size = wide(right).max(wide(up));
    (0..CLASSES).find(|&c| size <= largest(c)).unwrap_or(ALONE)
}

fn largest(class: usize) -> f32 {
    LEAST * std::f32::consts::SQRT_2.powi(class.min(CLASSES - 1) as i32)
}

/// How many columns a picture so wide (in heights) has.
fn columns(aspect: f32) -> usize {
    ((aspect - 0.02) / CELL).clamp(1.0, COLUMNS) as usize
}

/// How many objects of a class one picture has.
pub(super) fn holds(class: usize, aspect: f32) -> usize {
    if class == ALONE { 1 } else { columns(aspect) * ROWS }
}

/// The part of the picture that is cut.
pub(super) fn frame(aspect: f32) -> Frame {
    let high = CELL * ROWS as f32;
    Frame { centre: 0.0, width: CELL * columns(aspect) as f32, top: 0.5 - high * 0.5, bottom: 0.5 + high * 0.5 }
}

/// The middle of a cell in the picture: across from its middle and up, as tangents.
fn cell(class: usize, i: usize, aspect: f32) -> [f32; 2] {
    if class == ALONE {
        return [0.0; 2];
    }
    let columns = columns(aspect);
    let (x, y) = ((i % columns) as f32 - (columns - 1) as f32 * 0.5, (ROWS - 1) as f32 * 0.5 - (i / columns) as f32);
    [x, y].map(|v| v * CELL * 2.0 * half_view())
}

/// What is cut out for one object: the way to its middle, and how far to each side, as a tangent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cut {
    pub key: u64,
    way: V,
    half: f32,
}

/// The right and up of a camera that looks this way.
fn upright(way: V) -> (V, V) {
    let right = unit(cross(way, [0.0, 0.0, 1.0]));
    (right, cross(right, way))
}

/// An object in the cell `i` of its class: where the plan has it, from the set's place, and its cut.
pub(super) fn stand(class: usize, i: usize, key: u64, b: &Bounds, aspect: f32) -> (Item, Cut) {
    let [right, ahead, up] = eye();
    let [x, y] = cell(class, i, aspect);
    let away = AWAY * largest(class) * if class == ALONE { size_of(b) } else { 1.0 };
    let way = sum(ahead, 1.0, right, x, up, y);
    // As seen from the camera, not from the south.
    let turn = (TURN + (-way[0]).atan2(way[1]).to_degrees()).round();
    let middle = turned(std::array::from_fn(|k| (b.0[k] + b.1[k]) * 0.5), turn);
    let at: [i32; 3] = std::array::from_fn(|k| ((way[k] * away - middle[k]) * 100.0).round() as i32);
    let all = corners(b).map(|q| {
        let q = turned(q, turn);
        std::array::from_fn(|k| q[k] + at[k] as f32 / 100.0)
    });
    (Item { model: key, at, turn: turn as i32 }, aim(key, &all))
}

/// How many times the largest class an object alone is, at least 1.
fn size_of(b: &Bounds) -> f32 {
    let far = (0..3).map(|k| (b.1[k] - b.0[k]).powi(2)).sum::<f32>().sqrt();
    // Its cell is three times as wide as the others.
    (far / (largest(CLASSES - 1) * 3.0)).clamp(1.0, 1.4)
}

/// The cut that has all these points, however the whole centimetres of a plan moved them.
fn aim(key: u64, points: &[V; 8]) -> Cut {
    let mut way = unit(points.iter().fold([0.0; 3], |s, q| sum(s, 1.0, *q, 1.0, [0.0; 3], 0.0)));
    let mut half = 0.0;
    for _ in 0..3 {
        let (right, up) = upright(way);
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for q in points {
            let deep = dot(*q, way).max(0.05);
            for (k, v) in [dot(*q, right) / deep, dot(*q, up) / deep].into_iter().enumerate() {
                (low[k], high[k]) = (low[k].min(v), high[k].max(v));
            }
        }
        half = (high[0] - low[0]).max(high[1] - low[1]) * 0.5 / FILLS;
        way = unit(sum(way, 1.0, right, (low[0] + high[0]) * 0.5, up, (low[1] + high[1]) * 0.5));
    }
    Cut { key, way, half: half.max(0.002) }
}

/// The lamps for the first `n` cells of a class, from the set's place. `light`: a share of the usual.
/// Where one is not enough, several are in its place.
pub(super) fn lamps(class: usize, n: usize, aspect: f32, light: f32) -> Vec<Light> {
    let (size, [right, ahead, up]) = (largest(class), eye());
    let k = (LAMP_LEAST_M / size).max(1.0);
    let object = |i: usize| {
        let [x, y] = cell(class, i, aspect);
        sum(ahead, 1.0, right, x, up, y).map(|v| v * AWAY * size)
    };
    let off = sum(ahead, -LAMP[0], right, -LAMP[1], up, LAMP[2]).map(|v| v * size * k);
    let all: Vec<V> = (0..n).map(|i| object(i).map(|v| v * 100.0)).collect();
    let lamps: Vec<V> = all.iter().map(|q| std::array::from_fn(|a| q[a] + off[a] * 100.0)).collect();
    let far = dot(off, off).sqrt();
    // The middle one has the most of its neighbours' light: what each gives is counted there.
    let here = all[n / 2];
    let share: f32 = lamps.iter().map(|l| 1.0 / sum(*l, 0.01, here, -0.01, [0.0; 3], 0.0).iter().map(|v| v * v).sum::<f32>()).sum();
    let all_of_it = LIT * light / share / FULL * 100.0;
    let each = ((all_of_it / 100.0).ceil() as usize).clamp(1, (LAMPS / n.max(1)).max(1));
    let power = (all_of_it / each as f32).round().clamp(1.0, 100.0) as u8;
    let reach = (far * 6.0).clamp(2.0, 50.0) * 100.0;
    let one = |l: &V| Light { at: l.map(|v| v.round() as i32), colour: [255; 3], power, reach: reach as i32 };
    lamps.iter().flat_map(|l| std::iter::repeat_n(one(l), each)).collect()
}

/// How deep the set of a class is, in centimetres.
pub(super) fn deep(class: usize) -> u16 {
    let far = if class == ALONE { 1.4 } else { 1.0 };
    (BEHIND * largest(class) * far * 100.0).round() as u16
}

/// The set: a box around the camera, seen from inside, and its back, which keeps the sun out.
pub(crate) fn around(deep: u16) -> Part {
    let d = f32::from(deep) / 100.0;
    let [right, ahead, up] = eye();
    // Behind the camera there is room for the lamps of the smallest.
    let behind = (d * 0.2).max(2.0);
    let (wide, high) = ((d * 0.9).max(2.0), (d * 0.47).max(2.0));
    let mut part = Part { skin: Skin::Finish(4), corners: Vec::new(), faces: Vec::new(), solids: Vec::new() };
    for (more, inside) in [(0.0, true), (0.25 + d * 0.02, false)] {
        let corner = |i: usize| {
            let side = |k: usize, low: f32, high: f32| if i >> k & 1 == 0 { -low - more } else { high + more };
            sum(right, side(0, wide, wide), ahead, side(1, behind, d), up, side(2, high, high))
        };
        for axis in 0..3 {
            let (u, v) = (1 << ((axis + 1) % 3), 1 << ((axis + 2) % 3));
            for far in [0, 1 << axis] {
                let outward = [right, ahead, up][axis].map(|x| if far == 0 { -x } else { x });
                let normal = if inside { outward.map(|x| -x) } else { outward };
                let four = [far, far | u, far | u | v, far | v].map(corner);
                let first = part.corners.len() as u32;
                // One plain spot of the finish's picture over all of it.
                let spot = |q: V| [q[0] + q[1], q[2] + q[1]].map(|x| 0.5 + x * 0.000_1);
                part.corners.extend(four.map(|at| Corner { at, normal, uv: spot(at) }));
                // Clockwise for who has the normal towards them.
                let edge = |i: usize| sum(four[i], 1.0, four[0], -1.0, [0.0; 3], 0.0);
                let right_way = dot(cross(edge(2), edge(1)), normal) > 0.0;
                for f in [[0, 1, 2], [0, 2, 3]] {
                    let f = if right_way { f } else { [f[0], f[2], f[1]] };
                    part.faces.push(f.map(|i| first + i));
                }
            }
        }
    }
    part
}

/// The bare picture of the engine: its width and height, then three bytes a pixel.
pub(super) struct Bare<'a> {
    pub rgb: &'a [u8],
    pub w: usize,
    pub h: usize,
    frame: Frame,
}

impl<'a> Bare<'a> {
    pub fn of(raw: &'a [u8], frame: Frame) -> Option<Bare<'a>> {
        let n = |at: usize| Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?) as usize);
        let (w, h) = (n(0)?, n(4)?);
        let rgb = raw.get(8..)?;
        (w > 1 && h > 1 && w.checked_mul(h)?.checked_mul(3)? == rgb.len()).then_some(Bare { rgb, w, h, frame })
    }

    /// The colour seen that way, from the four pixels around it.
    fn seen(&self, way: V) -> [f32; 3] {
        let [right, ahead, up] = eye();
        let deep = dot(way, ahead).max(1e-3) * 2.0 * half_view();
        let (x, y) = (dot(way, right) / deep, 0.5 - dot(way, up) / deep);
        let f = &self.frame;
        let across = (x - f.centre + f.width * 0.5) / f.width * self.w as f32 - 0.5;
        let down = (y - f.top) / (f.bottom - f.top) * self.h as f32 - 0.5;
        let (across, down) = (across.clamp(0.0, (self.w - 1) as f32), down.clamp(0.0, (self.h - 1) as f32));
        let (i, j) = ((across as usize).min(self.w - 2), (down as usize).min(self.h - 2));
        let (s, t) = (across - i as f32, down - j as f32);
        let p = |i: usize, j: usize, c: usize| f32::from(self.rgb[(j * self.w + i) * 3 + c]);
        std::array::from_fn(|c| (p(i, j, c) * (1.0 - s) + p(i + 1, j, c) * s) * (1.0 - t) + (p(i, j + 1, c) * (1.0 - s) + p(i + 1, j + 1, c) * s) * t)
    }

    fn cut(&self, cut: &Cut) -> Vec<[f32; 3]> {
        let (right, up) = upright(cut.way);
        let at = |v: usize, half: f32| (v as f32 * 2.0 + 0.5 + half) / SIDE as f32 - 1.0;
        let mut out = Vec::with_capacity(SIDE * SIDE);
        for j in 0..SIDE {
            for i in 0..SIDE {
                let mut all = [0.0; 3];
                for (a, b) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let c = self.seen(sum(cut.way, 1.0, right, at(i, a) * cut.half, up, -at(j, b) * cut.half));
                    (0..3).for_each(|k| all[k] += c[k] * 0.25);
                }
                out.push(all);
            }
        }
        out
    }
}

/// The colour of the backdrop: of the brighter part of a photo's edge.
fn backdrop(photo: &[[f32; 3]]) -> [f32; 3] {
    let edge = |i: &usize| {
        let (x, y) = (i % SIDE, i / SIDE);
        x < 6 || y < 6 || x >= SIDE - 6 || y >= SIDE - 6
    };
    let on: Vec<&[f32; 3]> = (0..photo.len()).filter(edge).map(|i| &photo[i]).collect();
    std::array::from_fn(|c| {
        let mut v: Vec<f32> = on.iter().map(|p| p[c]).collect();
        v.sort_by(f32::total_cmp);
        v[v.len() * 3 / 4]
    })
}

/// What a picture shows of an object.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Seen<T> {
    Photo(T),
    Nothing,
    /// White, for the most part: to be taken again with less light.
    Burnt,
}

pub(super) struct Developed<T> {
    pub photos: Vec<(u64, Seen<T>)>,
    /// None of it is any good, and why.
    pub blank: Option<&'static str>,
    /// For the log: how bright it came, and what was made of it.
    pub says: String,
}

/// The photos of a picture before they are written.
pub(super) fn cut_all(raw: &[u8], frame: Frame, cuts: &[Cut], strict: bool) -> Result<Developed<Vec<u8>>, &'static str> {
    let bare = Bare::of(raw, frame).ok_or("l'image du jeu est illisible")?;
    if bare.rgb.iter().all(|v| f32::from(*v) < DARK) {
        return Ok(Developed { photos: Vec::new(), blank: Some("l'image du jeu est noire"), says: "black".into() });
    }
    let mut photos = Vec::with_capacity(cuts.len());
    let (mut walls, mut tops, mut gains) = (Vec::new(), Vec::new(), Vec::new());
    for cut in cuts {
        let photo = bare.cut(cut);
        let behind = backdrop(&photo);
        let object: Vec<&[f32; 3]> = photo.iter().filter(|p| (0..3).any(|c| (p[c] - behind[c]).abs() > UNLIKE)).collect();
        if (object.len() as f32) < EMPTY * photo.len() as f32 {
            photos.push((cut.key, Seen::Nothing));
            continue;
        }
        let white = object.iter().filter(|p| p.iter().all(|v| *v >= FULL_WHITE)).count();
        // As light is, not as it is written down.
        let light = |v: f32| (v / 255.0).powf(2.2);
        let grey = |v: [f32; 3]| light(v[0]) * 0.3 + light(v[1]) * 0.6 + light(v[2]) * 0.1;
        let wall = grey(behind).max(light(DARK));
        let ask = grey(GREY) / wall;
        // The colour of the light goes too, as far as it is one of the lamps'.
        let hue: [f32; 3] = std::array::from_fn(|c| (light(GREY[c]) / grey(GREY) * wall / light(behind[c].max(DARK))).clamp(0.7, 1.4));
        let mut points: Vec<f32> = object.iter().map(|p| (0..3).fold(0.0f32, |m, c| m.max(light(p[c]) * hue[c]))).collect();
        points.sort_by(f32::total_cmp);
        let top = points[((points.len() as f32 * (1.0 - POINTS)) as usize).min(points.len() - 1)];
        let gain = ask.min(light(BRIGHT) / top.max(1e-4)).clamp(0.05, 12.0);
        walls.push(wall.powf(1.0 / 2.2) * 255.0);
        tops.push(top.powf(1.0 / 2.2) * 255.0);
        gains.push(gain);
        if strict && white as f32 > LOST * object.len() as f32 {
            photos.push((cut.key, Seen::Burnt));
            continue;
        }
        let tone = |v: f32, c: usize| (light(v) * hue[c] * gain).powf(1.0 / 2.2) * 255.0;
        let rgb = photo.iter().flat_map(|p| std::array::from_fn::<u8, 3, _>(|c| tone(p[c], c).round().clamp(0.0, 255.0) as u8));
        photos.push((cut.key, Seen::Photo(rgb.collect())));
    }
    let middle = |v: &mut Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let count = |of: fn(&Seen<Vec<u8>>) -> bool| photos.iter().filter(|p| of(&p.1)).count();
    let (nothing, burnt) = (count(|s| *s == Seen::Nothing), count(|s| *s == Seen::Burnt));
    let says = format!(
        "wall at {:.0}, their brightest at {:.0} of 255, made {:.1} times brighter; {nothing} not seen, {burnt} too bright",
        middle(&mut walls),
        middle(&mut tops),
        middle(&mut gains)
    );
    let blank = (photos.len() > 3 && nothing == photos.len()).then_some("aucun meuble ne se voit sur l'image du jeu");
    Ok(Developed { photos, blank, says })
}

/// The same as they are kept.
pub(super) fn develop(raw: &[u8], frame: Frame, cuts: &[Cut], strict: bool) -> Result<Developed<Vec<u8>>, &'static str> {
    let d = cut_all(raw, frame, cuts, strict)?;
    let kept = |s: Seen<Vec<u8>>| match s {
        Seen::Photo(rgb) => jpeg::encode(&rgb, SIDE, SIDE, QUALITY).map_or(Seen::Nothing, Seen::Photo),
        s => s,
    };
    Ok(Developed { photos: d.photos.into_iter().map(|(k, s)| (k, kept(s))).collect(), ..d })
}
