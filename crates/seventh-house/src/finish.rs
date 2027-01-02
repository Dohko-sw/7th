//! What walls, floors and ceilings are covered with: their names, and small pictures made here,
//! that repeat without a seam. The game shows them without their smaller copies: nothing in them
//! is thinner than a few pixels, and contrasts are soft.

use crate::plan::FINISHES;

pub const WALL: u8 = 1;
pub const FLOOR: u8 = 2;
pub const CEILING: u8 = 4;
/// The leaves of doors, and the frames around openings.
pub const DOOR: u8 = 8;
const ALL_OVER: u8 = WALL | FLOOR | CEILING;

pub struct Finish {
    pub name: &'static str,
    /// Where it is offered: [`WALL`], [`FLOOR`], [`CEILING`], [`DOOR`].
    pub kinds: u8,
    /// The side of the picture on a wall or a floor, metres.
    pub tile: f32,
    /// The side of the picture, pixels.
    pub side: usize,
    paint: fn(f32, f32) -> Rgb,
}

/// A floor and a ceiling nobody chose.
pub const BARE_FLOOR: u8 = 18;
pub const BARE_CEILING: u8 = 0;
/// Frames, skirting, and the leaves of doors.
pub const FRAME: u8 = 1;
pub const LEAF: u8 = 16;
/// Of the handles.
pub const STEEL: u8 = 63;

type Rgb = [f32; 3];

pub struct Picture {
    pub side: usize,
    /// Rows from the top, four bytes a pixel.
    pub rgba: Vec<u8>,
}

const fn of(name: &'static str, kinds: u8, tile: f32, side: usize, paint: fn(f32, f32) -> Rgb) -> Finish {
    Finish { name, kinds, tile, side, paint }
}

pub static LIST: [Finish; FINISHES as usize] = [
    of("Plâtre blanc", ALL_OVER, 2.0, 256, |u, v| plaster(u, v, [226.0, 224.0, 218.0], 1)),
    of("Laque blanche", WALL | CEILING | DOOR, 2.0, 256, |u, v| plaster(u, v, [238.0, 237.0, 233.0], 2)),
    of("Peinture crème", WALL | CEILING, 2.0, 256, |u, v| plaster(u, v, [222.0, 207.0, 176.0], 3)),
    of("Peinture sable", WALL, 2.0, 256, |u, v| plaster(u, v, [190.0, 168.0, 136.0], 4)),
    of("Peinture gris perle", WALL | CEILING | DOOR, 2.0, 256, |u, v| plaster(u, v, [172.0, 174.0, 176.0], 5)),
    of("Peinture anthracite", WALL | CEILING | DOOR, 2.0, 256, |u, v| plaster(u, v, [62.0, 65.0, 70.0], 6)),
    of("Peinture bleu nuit", WALL | DOOR, 2.0, 256, |u, v| plaster(u, v, [38.0, 54.0, 86.0], 7)),
    of("Peinture bleu lagon", WALL, 2.0, 256, |u, v| plaster(u, v, [92.0, 160.0, 172.0], 8)),
    of("Peinture vert sauge", WALL | DOOR, 2.0, 256, |u, v| plaster(u, v, [140.0, 154.0, 126.0], 9)),
    of("Peinture terre cuite", WALL, 2.0, 256, |u, v| plaster(u, v, [172.0, 94.0, 68.0], 10)),
    of("Peinture rose poudré", WALL, 2.0, 256, |u, v| plaster(u, v, [214.0, 168.0, 164.0], 11)),
    of("Peinture noire", ALL_OVER | DOOR, 2.0, 256, |u, v| plaster(u, v, [24.0, 24.0, 26.0], 12)),
    of("Brique rouge", WALL, 1.6, 512, |u, v| brick(u, v, [150.0, 74.0, 54.0], [168.0, 158.0, 146.0], 0.34)),
    of("Brique blanche", WALL, 1.6, 512, |u, v| brick(u, v, [216.0, 212.0, 204.0], [184.0, 180.0, 172.0], 0.08)),
    of("Pierre de taille", WALL, 2.0, 512, stone),
    of("Lambris blanc", WALL | CEILING, 2.0, 512, panelling),
    of("Bois clair", ALL_OVER | DOOR, 2.0, 512, |u, v| planks(u, v, [196.0, 154.0, 106.0], 8, 2, 21)),
    of("Bois foncé", ALL_OVER | DOOR, 2.0, 512, |u, v| planks(u, v, [92.0, 60.0, 40.0], 8, 2, 22)),
    of("Parquet chêne", FLOOR, 2.0, 512, |u, v| planks(u, v, [176.0, 130.0, 82.0], 16, 2, 23)),
    of("Parquet noyer", FLOOR, 2.0, 512, |u, v| planks(u, v, [106.0, 70.0, 46.0], 16, 2, 24)),
    of("Parquet à chevrons", FLOOR, 2.0, 512, chevrons),
    of("Carrelage métro", WALL, 1.6, 512, metro),
    of("Grands carreaux blancs", WALL | FLOOR, 2.0, 512, |u, v| tiles(u, v, [[214.0, 213.0, 208.0]; 2])),
    of("Damier noir et blanc", FLOOR, 2.0, 512, |u, v| tiles(u, v, [[212.0, 210.0, 204.0], [40.0, 40.0, 43.0]])),
    of("Carreaux de ciment", WALL | FLOOR, 1.6, 512, cement),
    of("Terrazzo", FLOOR, 2.0, 512, terrazzo),
    of("Marbre blanc", WALL | FLOOR, 2.0, 512, |u, v| marble(u, v, [226.0, 225.0, 222.0], [150.0, 152.0, 158.0])),
    of("Marbre noir", WALL | FLOOR, 2.0, 512, |u, v| marble(u, v, [30.0, 30.0, 33.0], [166.0, 158.0, 142.0])),
    of("Moquette grise", FLOOR, 2.0, 256, |u, v| carpet(u, v, [122.0, 122.0, 126.0])),
    of("Moquette bordeaux", FLOOR, 2.0, 256, |u, v| carpet(u, v, [106.0, 32.0, 42.0])),
    of("Béton ciré", ALL_OVER, 2.0, 512, concrete),
    of("Papier peint rayé", WALL, 1.6, 256, wallpaper),
    // From here on, after 0.9.8.2.
    of("Peinture bleu ciel", WALL | CEILING, 2.0, 256, |u, v| plaster(u, v, [166.0, 194.0, 212.0], 14)),
    of("Peinture vert sapin", WALL | DOOR, 2.0, 256, |u, v| plaster(u, v, [36.0, 66.0, 54.0], 15)),
    of("Peinture jaune miel", WALL, 2.0, 256, |u, v| plaster(u, v, [214.0, 164.0, 78.0], 16)),
    of("Peinture bordeaux", WALL | DOOR, 2.0, 256, |u, v| plaster(u, v, [104.0, 34.0, 42.0], 17)),
    of("Peinture taupe", WALL | CEILING | DOOR, 2.0, 256, |u, v| plaster(u, v, [128.0, 114.0, 102.0], 18)),
    of("Peinture lavande", WALL, 2.0, 256, |u, v| plaster(u, v, [170.0, 162.0, 196.0], 19)),
    of("Enduit à la chaux", WALL | CEILING, 2.0, 512, |u, v| lime(u, v, [212.0, 200.0, 180.0])),
    of("Béton banché", WALL | CEILING, 2.4, 512, shuttered),
    of("Brique noire", WALL, 1.6, 512, |u, v| brick(u, v, [54.0, 54.0, 58.0], [34.0, 34.0, 36.0], 0.16)),
    of("Brique beige", WALL, 1.6, 512, |u, v| brick(u, v, [196.0, 168.0, 130.0], [206.0, 198.0, 184.0], 0.22)),
    of("Pierre sèche", WALL, 2.0, 512, |u, v| rubble(u, v, [168.0, 156.0, 138.0], [92.0, 84.0, 74.0], 7)),
    of("Ardoise", WALL | FLOOR, 2.0, 512, |u, v| rubble(u, v, [78.0, 84.0, 92.0], [44.0, 46.0, 50.0], 5)),
    of("Tasseaux de chêne", WALL | CEILING | DOOR, 1.6, 512, |u, v| slats(u, v, [186.0, 138.0, 88.0])),
    of("Tasseaux noirs", WALL | CEILING | DOOR, 1.6, 512, |u, v| slats(u, v, [52.0, 50.0, 50.0])),
    of("Lambris bleu nuit", WALL | DOOR, 2.0, 512, |u, v| tinted(panelling(u, v), [48.0, 66.0, 100.0])),
    of("Lambris vert sauge", WALL | DOOR, 2.0, 512, |u, v| tinted(panelling(u, v), [138.0, 154.0, 126.0])),
    of("Bois blanchi", ALL_OVER | DOOR, 2.0, 512, |u, v| bleached(u, v)),
    of("Bois gris", ALL_OVER | DOOR, 2.0, 512, |u, v| planks(u, v, [130.0, 124.0, 116.0], 8, 2, 26)),
    of("Acajou", ALL_OVER | DOOR, 2.0, 512, |u, v| planks(u, v, [124.0, 58.0, 38.0], 8, 2, 27)),
    of("Parquet mosaïque", FLOOR, 2.0, 512, basket),
    of("Parquet gris", FLOOR, 2.0, 512, |u, v| planks(u, v, [150.0, 142.0, 132.0], 16, 2, 28)),
    of("Carreaux hexagonaux", WALL | FLOOR, 2.0, 512, |u, v| hexagons(u, v)),
    of("Zellige vert", WALL, 1.6, 512, |u, v| zellige(u, v, [44.0, 118.0, 96.0], 16)),
    of("Mosaïque bleue", WALL | FLOOR, 1.0, 512, |u, v| zellige(u, v, [44.0, 104.0, 150.0], 32)),
    of("Damier vert et crème", FLOOR, 2.0, 512, |u, v| tiles(u, v, [[214.0, 206.0, 186.0], [66.0, 96.0, 78.0]])),
    of("Travertin", WALL | FLOOR, 2.0, 512, travertine),
    of("Marbre vert", WALL | FLOOR, 2.0, 512, |u, v| marble(u, v, [28.0, 62.0, 50.0], [140.0, 172.0, 156.0])),
    of("Moquette bleue", FLOOR, 2.0, 256, |u, v| carpet(u, v, [44.0, 62.0, 100.0])),
    of("Moquette à motifs", FLOOR, 2.0, 512, patterned),
    of("Papier peint feuillage", WALL, 1.6, 512, foliage),
    of("Papier peint éventails", WALL, 1.6, 512, fans),
    of("Acier brossé", WALL | CEILING | DOOR, 1.6, 512, |u, v| brushed(u, v, [158.0, 162.0, 168.0])),
    of("Dalles de plafond", CEILING, 2.4, 512, acoustic),
    of("Caissons blancs", WALL | CEILING, 2.4, 512, |u, v| coffers(u, v, None)),
    of("Caissons en bois", CEILING, 2.4, 512, |u, v| coffers(u, v, Some([142.0, 96.0, 58.0]))),
    of("Métal embossé", WALL | CEILING, 1.6, 512, embossed),
    of("Cuir capitonné", WALL | DOOR, 1.6, 512, |u, v| tufted(u, v, [92.0, 40.0, 34.0])),
    of("Laque noire", WALL | CEILING | DOOR, 2.0, 256, |u, v| plaster(u, v, [16.0, 16.0, 18.0], 20)),
    of("Laque rouge", WALL | DOOR, 2.0, 256, |u, v| plaster(u, v, [156.0, 26.0, 28.0], 21)),
    of("Cuivre patiné", WALL | DOOR, 1.6, 512, copper),
];

/// The finish of that number; the first for a number that is none.
pub fn get(id: u8) -> &'static Finish {
    LIST.get(id as usize).unwrap_or(&LIST[0])
}

impl Finish {
    pub fn picture(&self) -> Picture {
        paint(self.side, self.paint)
    }

    /// The same, small, for a menu.
    pub fn small(&self) -> Picture {
        paint(160, self.paint)
    }
}

/// The panes of a window: outside it is always night.
pub fn night() -> Picture {
    paint(64, |u, v| {
        let sheen = (1.0 - ((u + v) * 1.0 - 0.75).abs() * 5.0).max(0.0);
        mix([9.0, 13.0, 24.0], [34.0, 44.0, 64.0], (0.35 * (1.0 - v) + 0.4 * sheen).min(1.0))
    })
}

/// How many greys stand for all the finishes, under the storey an editor is on.
pub const GREYS: u8 = 4;

/// The grey that stands for a finish, from the darkest to the lightest.
pub fn tone(id: u8) -> u8 {
    static ALL: std::sync::OnceLock<[u8; FINISHES as usize]> = std::sync::OnceLock::new();
    let of = |f: &Finish| {
        const N: usize = 12;
        let at = |i: usize| (i as f32 + 0.37) / N as f32;
        let light = |i: usize| (f.paint)(at(i % N), at(i / N)).iter().sum::<f32>() / 3.0;
        let mean = (0..N * N).map(light).sum::<f32>() / (N * N) as f32;
        ((mean / 60.0) as u8).min(GREYS - 1)
    };
    ALL.get_or_init(|| std::array::from_fn(|i| of(&LIST[i])))[usize::from(id.min(FINISHES - 1))]
}

/// Dim: what is under is there to be placed over, not to be looked at.
pub fn grey(tone: u8) -> Picture {
    let v = [52.0, 88.0, 122.0, 152.0][usize::from(tone.min(GREYS - 1))];
    paint(256, |x, y| plaster(x, y, [v, v, v * 1.02], 13))
}

/// What there is outside: nothing.
pub fn black() -> Picture {
    paint(16, |_, _| [0.0; 3])
}

fn paint(side: usize, f: impl Fn(f32, f32) -> Rgb) -> Picture {
    let mut rgba = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let c = f((x as f32 + 0.5) / side as f32, (y as f32 + 0.5) / side as f32);
            rgba.extend(c.map(|v| v.round().clamp(0.0, 255.0) as u8));
            rgba.push(255);
        }
    }
    Picture { side, rgba }
}

pub(crate) fn chance(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth noise from 0 to 1 that repeats over the picture: `cx` by `cy` bumps.
pub(crate) fn noise(u: f32, v: f32, cx: i32, cy: i32, seed: u32) -> f32 {
    let (x, y) = (u * cx as f32, v * cy as f32);
    let (ix, iy) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (s(x - ix), s(y - iy));
    let at = |i: i32, j: i32| chance((ix as i32 + i).rem_euclid(cx), (iy as i32 + j).rem_euclid(cy), seed);
    let (a, b) = (at(0, 0) + (at(1, 0) - at(0, 0)) * fx, at(0, 1) + (at(1, 1) - at(0, 1)) * fx);
    a + (b - a) * fy
}

/// Noise on noise, each twice as fine and half as strong; about 0.5.
pub(crate) fn cloud(u: f32, v: f32, cx: i32, cy: i32, times: u32, seed: u32) -> f32 {
    let (mut sum, mut all, mut part) = (0.0, 0.0, 1.0);
    for k in 0..times {
        sum += noise(u, v, cx << k, cy << k, seed + k * 101) * part;
        all += part;
        part *= 0.5;
    }
    sum / all
}

pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

pub(crate) fn lit(c: Rgb, by: f32) -> Rgb {
    c.map(|v| v * by)
}

/// 0 under `from`, 1 over `to`, smooth between.
pub(crate) fn step(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far a place in a cell is from its nearest side, in parts of the picture.
fn inset(f: f32, cells: f32) -> f32 {
    f.min(1.0 - f) / cells
}

fn plaster(u: f32, v: f32, c: Rgb, seed: u32) -> Rgb {
    let wide = cloud(u, v, 4, 4, 3, seed) - 0.5;
    let fine = noise(u, v, 96, 96, seed + 50) - 0.5;
    lit(c, 1.0 + wide * 0.07 + fine * 0.03)
}

fn brick(u: f32, v: f32, c: Rgb, joint: Rgb, varied: f32) -> Rgb {
    let (across, rows) = (8.0, 20.0);
    let row = (v * rows).floor();
    let x = u * across + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
    let one = x.floor() as i32 % across as i32;
    let edge = inset(x.fract(), across).min(inset((v * rows).fract(), rows));
    let rough = (cloud(u, v, 16, 24, 3, 31) - 0.5) * 0.004;
    let tone = 1.0 + (chance(one, row as i32, 7) - 0.5) * varied;
    let warm = chance(one, row as i32, 8);
    let face = [c[0] * tone, c[1] * tone * (1.0 - varied * 0.25 * warm), c[2] * tone * (1.0 - varied * 0.35 * warm)];
    let face = lit(face, 0.9 + 0.2 * cloud(u, v, 24, 40, 3, 33));
    let face = lit(face, 0.86 + 0.14 * step(0.003, 0.009, edge));
    mix(lit(joint, 0.92 + 0.16 * noise(u, v, 64, 64, 34)), face, step(0.0018, 0.0045, edge + rough))
}

fn stone(u: f32, v: f32) -> Rgb {
    let (across, rows) = (2.0, 4.0);
    let row = (v * rows).floor();
    let x = u * across + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
    let one = x.floor() as i32 % across as i32;
    let edge = inset(x.fract(), across).min(inset((v * rows).fract(), rows));
    let tone = 0.94 + 0.12 * chance(one, row as i32, 41);
    let grain = 0.88 + 0.16 * cloud(u, v, 6, 10, 5, 42) + 0.08 * noise(u, v, 90, 90, 43);
    let face = lit([204.0, 188.0, 158.0], tone * grain);
    mix(lit([158.0, 146.0, 124.0], 0.95 + 0.1 * noise(u, v, 60, 60, 44)), face, step(0.0015, 0.005, edge))
}

fn panelling(u: f32, v: f32) -> Rgb {
    let boards = 16.0;
    let edge = inset((u * boards).fract(), boards);
    let grain = 0.985 + 0.03 * cloud(u, v, 64, 3, 2, 51);
    let tone = 0.985 + 0.03 * chance((u * boards) as i32, 0, 52);
    lit([232.0, 230.0, 224.0], grain * tone * (0.66 + 0.34 * step(0.0015, 0.008, edge)))
}

/// The rings of a board, along `v`.
fn grain(u: f32, v: f32, seed: u32) -> f32 {
    let bend = (cloud(u, v, 6, 2, 3, seed) - 0.5) * 0.10;
    let rings = ((u + bend) * std::f32::consts::TAU * 24.0).sin() * 0.5 + 0.5;
    0.88 + 0.09 * rings + 0.14 * cloud(u, v, 80, 4, 2, seed + 9)
}

fn planks(u: f32, v: f32, c: Rgb, boards: i32, long: i32, seed: u32) -> Rgb {
    let b = (u * boards as f32).floor() as i32;
    let y = v * long as f32 + chance(b, 0, seed);
    let one = (y.floor() as i32).rem_euclid(long);
    let tone = 0.86 + 0.28 * chance(b, one, seed + 1);
    // Every board is cut from elsewhere in the tree: shifted by whole bumps, so it still repeats.
    let slip = (chance(b, one, seed + 2) * 16.0).floor() / 16.0;
    let edge = inset((u * boards as f32).fract(), boards as f32).min(inset(y.fract(), long as f32));
    let warm = 0.96 + 0.08 * chance(b, one, seed + 3);
    let face = lit([c[0], c[1] * warm, c[2] * warm], tone * grain((u + slip).fract(), (v + slip).fract(), seed + 4));
    lit(face, 0.55 + 0.45 * step(0.0008, 0.0035, edge))
}

fn chevrons(u: f32, v: f32) -> Rgb {
    let (columns, strips) = (4.0, 16.0);
    let x = u * columns;
    let column = x.floor() as i32;
    let f = x.fract();
    let slope = if column % 2 == 0 { f } else { 1.0 - f };
    let y = v * strips + slope * strips / columns;
    let strip = (y.floor() as i32).rem_euclid(strips as i32);
    let edge = inset(f, columns).min(inset(y.fract(), strips) * 0.707);
    let tone = 0.86 + 0.26 * chance(column, strip, 61);
    let warm = 0.95 + 0.08 * chance(column, strip, 62);
    // The grain follows the strip.
    let along = 0.90 + 0.18 * cloud(f * 0.5, (y / strips).rem_euclid(1.0), 2, 128, 2, 63 + column as u32);
    lit(lit([178.0, 132.0 * warm, 84.0 * warm], tone * along), 0.58 + 0.42 * step(0.0008, 0.0035, edge))
}

fn metro(u: f32, v: f32) -> Rgb {
    let (across, rows) = (8.0, 16.0);
    let row = (v * rows).floor();
    let x = u * across + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
    let (fx, fy) = (x.fract(), (v * rows).fract());
    let edge = inset(fx, across).min(inset(fy, rows));
    let tone = 0.975 + 0.05 * chance(x.floor() as i32 % across as i32, row as i32, 71);
    // The bevel: lit above, darker below.
    let bevel = 1.0 - step(0.004, 0.011, edge);
    let side = if inset(fy, rows) <= inset(fx, across) { if fy < 0.5 { 0.04 } else { -0.13 } } else { -0.06 };
    let face = lit([228.0, 229.0, 226.0], tone * (1.0 + bevel * side));
    mix([172.0, 172.0, 168.0], face, step(0.0015, 0.0035, edge))
}

fn tiles(u: f32, v: f32, c: [Rgb; 2]) -> Rgb {
    let n = 4.0;
    let (i, j) = ((u * n) as i32, (v * n) as i32);
    let edge = inset((u * n).fract(), n).min(inset((v * n).fract(), n));
    let vein = (cloud(u, v, 5, 5, 4, 81) - 0.5) * 0.09;
    let face = lit(c[((i + j) % 2) as usize], 0.98 + 0.05 * chance(i, j, 82) + vein);
    mix([148.0, 146.0, 141.0], face, step(0.0012, 0.0032, edge))
}

fn cement(u: f32, v: f32) -> Rgb {
    let n = 4.0;
    let (fx, fy) = ((u * n).fract(), (v * n).fract());
    let (x, y) = ((fx - 0.5).abs(), (fy - 0.5).abs());
    let (blue, cream, ochre) = ([62.0, 84.0, 104.0], [212.0, 202.0, 180.0], [184.0, 126.0, 74.0]);
    let soft = |d: f32| step(-0.008, 0.008, d);
    // An eight-pointed star in the middle, a quarter of a flower in each corner.
    let star = (0.26 - x.max(y)).max(0.36 - (x + y));
    let heart = 0.13 - x.hypot(y);
    let petal = 0.30 - (0.5 - x).hypot(0.5 - y);
    let bud = 0.12 - (0.5 - x).hypot(0.5 - y);
    let mut c = mix(cream, blue, soft(star));
    c = mix(c, cream, soft(heart));
    c = mix(c, ochre, soft(petal));
    c = mix(c, blue, soft(bud));
    let edge = inset(fx, n).min(inset(fy, n));
    let worn = 0.93 + 0.12 * cloud(u, v, 8, 8, 4, 91);
    mix(lit(cream, 0.72), lit(c, worn), step(0.0006, 0.002, edge))
}

fn terrazzo(u: f32, v: f32) -> Rgb {
    let n = 22;
    let (x, y) = (u * n as f32, v * n as f32);
    let ground = lit([206.0, 200.0, 190.0], 0.97 + 0.06 * cloud(u, v, 10, 10, 3, 101));
    let mut best = (f32::MIN, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let (wx, wy) = (cx.rem_euclid(n), cy.rem_euclid(n));
            let at = |k: u32| chance(wx, wy, 102 + k);
            let (dx, dy) = (x - cx as f32 - 0.2 - 0.6 * at(0), y - cy as f32 - 0.2 - 0.6 * at(1));
            // A chip: a few straight sides around its middle.
            let turn = at(2) * std::f32::consts::TAU;
            let side = (0..5).map(|k| {
                let a = turn + k as f32 * 1.2566 + (chance(wx * 7 + k, wy, 109) - 0.5) * 0.7;
                dx * a.cos() + dy * a.sin()
            });
            let d = 0.10 + 0.26 * at(3) * at(3) + 0.05 - side.fold(f32::MIN, f32::max);
            if d > best.0 {
                best = (d, at(4));
            }
        }
    }
    let chips = [[122.0, 112.0, 104.0], [176.0, 116.0, 88.0], [236.0, 232.0, 224.0], [84.0, 90.0, 92.0], [190.0, 160.0, 116.0]];
    mix(ground, chips[(best.1 * 4.99) as usize], step(0.0, 0.05, best.0))
}

fn marble(u: f32, v: f32, c: Rgb, vein: Rgb) -> Rgb {
    let bend = |s| cloud(u, v, 3, 3, 4, s) - 0.5;
    let (wu, wv) = (u + bend(111) * 0.35, v + bend(112) * 0.35);
    let line = |cx, cy, s, thin: f32| 1.0 - ((cloud(wu, wv, cx, cy, 3, s) - 0.5).abs() / thin).min(1.0);
    let big = line(2, 3, 113, 0.018).powf(1.4) * step(0.35, 0.65, noise(u, v, 3, 3, 114));
    let small = line(5, 4, 115, 0.022).powf(2.0) * step(0.4, 0.75, noise(u, v, 4, 4, 116)) * 0.5;
    let mist = (cloud(u, v, 3, 3, 4, 117) - 0.45).max(0.0) * 0.5;
    mix(c, vein, (big * 0.75).max(small).max(mist))
}

fn carpet(u: f32, v: f32, c: Rgb) -> Rgb {
    let tuft = noise(u, v, 80, 80, 121) - 0.5;
    lit(c, 0.97 + 0.18 * tuft + 0.10 * (cloud(u, v, 5, 5, 3, 122) - 0.5))
}

fn concrete(u: f32, v: f32) -> Rgb {
    let trowel = cloud(u + (noise(u, v, 4, 4, 131) - 0.5) * 0.12, v, 3, 5, 5, 132) - 0.5;
    let spots = step(0.86, 0.97, noise(u, v, 40, 40, 133)) * 0.06;
    lit([150.0, 148.0, 144.0], 1.0 + trowel * 0.36 - spots + (noise(u, v, 110, 110, 134) - 0.5) * 0.03)
}

fn wallpaper(u: f32, v: f32) -> Rgb {
    let x = (u * 8.0).fract();
    let wide = step(0.0, 0.03, x) - step(0.5, 0.53, x);
    let thin = step(0.70, 0.72, x) - step(0.79, 0.81, x);
    let c = mix([216.0, 206.0, 186.0], [150.0, 162.0, 150.0], wide);
    lit(mix(c, [184.0, 150.0, 92.0], thin), 0.985 + 0.03 * noise(u, v, 64, 64, 141))
}

/// The light and dark of one, in the colour of another.
fn tinted(c: Rgb, to: Rgb) -> Rgb {
    lit(to, c[0] / 232.0)
}

/// A wall limed by hand: wide strokes, worn at places.
fn lime(u: f32, v: f32, c: Rgb) -> Rgb {
    let stroke = cloud(u + (noise(u, v, 5, 5, 151) - 0.5) * 0.2, v, 7, 3, 4, 152) - 0.5;
    let worn = step(0.58, 0.78, cloud(u, v, 4, 4, 4, 153));
    mix(lit(c, 1.0 + stroke * 0.26), [184.0, 164.0, 138.0], worn * 0.35)
}

/// Concrete as it comes out of its boards: two by one, with the holes of the ties.
fn shuttered(u: f32, v: f32) -> Rgb {
    let (across, rows) = (2.0, 4.0);
    let (i, j) = ((u * across) as i32, (v * rows) as i32);
    let (fx, fy) = ((u * across).fract(), (v * rows).fract());
    let edge = inset(fx, across).min(inset(fy, rows));
    let tone = 0.96 + 0.08 * chance(i, j, 161);
    // The nearest of the four ties, in parts of the picture.
    let tie = ((fx.min(1.0 - fx) - 0.2) / across).hypot((fy.min(1.0 - fy) - 0.25) / rows);
    let c = lit(concrete(u, v), tone * (0.72 + 0.28 * step(0.0012, 0.004, edge)));
    lit(c, 0.42 + 0.58 * step(0.006, 0.0095, tie))
}

/// Stones of all shapes: each place is of the nearest middle, dark between two.
fn rubble(u: f32, v: f32, c: Rgb, joint: Rgb, n: i32) -> Rgb {
    let bend = (noise(u, v, n * 3, n * 3, 171) - 0.5) * 0.25;
    let (x, y) = (u * n as f32 + bend, v * n as f32 * 1.6 + bend);
    let rows = (n as f32 * 1.6).round() as i32;
    let y = y / (n as f32 * 1.6) * rows as f32;
    let (mut first, mut second, mut one) = (f32::MAX, f32::MAX, (0, 0));
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let w = (cx.rem_euclid(n), cy.rem_euclid(rows));
            let at = |k| 0.15 + 0.7 * chance(w.0, w.1, k);
            let d = (x - cx as f32 - at(172)).hypot(y - cy as f32 - at(173));
            if d < first {
                (second, first, one) = (first, d, w);
            } else if d < second {
                second = d;
            }
        }
    }
    let tone = 0.80 + 0.36 * chance(one.0, one.1, 174);
    let warm = 0.95 + 0.08 * chance(one.0, one.1, 175);
    let grain = 0.86 + 0.28 * cloud(u, v, 14, 14, 4, 176);
    let face = lit([c[0] * warm, c[1], c[2] / warm], tone * grain);
    mix(joint, face, step(0.03, 0.13, second - first))
}

/// Laths with a dark gap between two.
fn slats(u: f32, v: f32, c: Rgb) -> Rgb {
    let n = 32.0;
    let one = (u * n) as i32;
    let f = (u * n).fract();
    let tone = 0.9 + 0.2 * chance(one, 0, 181);
    let slip = (chance(one, 1, 181) * 16.0).floor() / 16.0;
    // Round at its edges.
    let bow = 0.78 + 0.22 * step(0.0, 0.28, f.min(0.68 - f));
    let face = lit(c, tone * bow * grain((u + slip).fract(), (v + slip).fract(), 182));
    mix(lit(c, 0.14), face, step(0.0, 0.05, f) - step(0.68, 0.73, f))
}

/// Squares of five strips, laid one way then the other.
fn basket(u: f32, v: f32) -> Rgb {
    let (n, strips) = (8.0, 4.0);
    let (i, j) = ((u * n) as i32, (v * n) as i32);
    let (fx, fy) = ((u * n).fract(), (v * n).fract());
    let (a, b, turned) = if (i + j) % 2 == 0 { (fx, fy, false) } else { (fy, fx, true) };
    let strip = (a * strips) as i32;
    let edge = inset((a * strips).fract(), n * strips).min(inset(b, n));
    let tone = 0.82 + 0.32 * chance(i * 8 + strip, j, 191);
    let g = if turned { grain(v, u, 192) } else { grain(u, v, 192) };
    lit(lit([170.0, 118.0, 72.0], tone * g), 0.55 + 0.45 * step(0.0006, 0.0028, edge))
}

/// Six-sided tiles, in three greys. Eight across; nine rows and a bit are said to be eight so
/// that it repeats.
fn hexagons(u: f32, v: f32) -> Rgb {
    let (across, rows) = (8.0, 10.0);
    let (x, y) = (u * across, v * rows);
    let mut best = (f32::MAX, f32::MAX, (0, 0));
    for j in -1..=1 {
        let row = y.floor() as i32 + j;
        let shift = if row.rem_euclid(2) == 0 { 0.25 } else { 0.75 };
        for i in -1..=1 {
            let column = x.floor() as i32 + i;
            // In widths of a tile; a row is 0.866 of it.
            let d = (x - column as f32 - shift).hypot((y - row as f32 - 0.5) * 0.866);
            if d < best.0 {
                best = (d, best.0, (column.rem_euclid(across as i32), row.rem_euclid(rows as i32)));
            } else if d < best.1 {
                best.1 = d;
            }
        }
    }
    let c = [[206.0, 204.0, 198.0], [150.0, 154.0, 158.0], [74.0, 80.0, 88.0]][(chance(best.2.0, best.2.1, 201) * 2.99) as usize];
    let face = lit(c, 0.96 + 0.08 * cloud(u, v, 8, 8, 3, 202));
    mix([176.0, 172.0, 166.0], face, step(0.02, 0.06, best.1 - best.0))
}

/// Small glazed squares, no two alike.
fn zellige(u: f32, v: f32, c: Rgb, n: i32) -> Rgb {
    let cells = n as f32;
    let (i, j) = ((u * cells) as i32, (v * cells) as i32);
    let (fx, fy) = ((u * cells).fract(), (v * cells).fract());
    let edge = inset(fx, cells).min(inset(fy, cells));
    let tone = 0.70 + 0.55 * chance(i, j, 211);
    let hue = chance(i, j, 212) - 0.5;
    // Each leans its own way and shines there.
    let lean = (fx - 0.5) * (chance(i, j, 213) - 0.5) + (fy - 0.5) * (chance(i, j, 214) - 0.5);
    let face = lit([c[0] * (1.0 - hue * 0.3), c[1], c[2] * (1.0 + hue * 0.35)], tone * (1.0 + lean * 0.5) * (0.94 + 0.12 * cloud(u, v, 24, 24, 2, 215)));
    mix([196.0, 192.0, 182.0], face, step(0.04 / cells, 0.09 / cells, edge))
}

fn travertine(u: f32, v: f32) -> Rgb {
    let n = 2.0;
    let edge = inset((u * n).fract(), n).min(inset((v * n).fract(), n));
    let one = ((u * n) as i32, (v * n) as i32);
    let bands = cloud(u + (noise(u, v, 4, 4, 221) - 0.5) * 0.08, v, 3, 22, 4, 222 + (one.0 * 2 + one.1) as u32) - 0.5;
    let holes = step(0.70, 0.80, noise(u, v, 26, 60, 228)) * step(0.45, 0.6, noise(u, v, 9, 24, 229));
    let face = lit([214.0, 196.0, 166.0], (1.0 + bands * 0.34) * (1.0 - holes * 0.24));
    mix([166.0, 150.0, 124.0], face, step(0.001, 0.003, edge))
}

/// Lozenges with a dot in each.
fn patterned(u: f32, v: f32) -> Rgb {
    let n = 8.0;
    let (a, b) = (((u + v) * n * 0.5).rem_euclid(1.0), ((u - v) * n * 0.5).rem_euclid(1.0));
    let line = (a.min(1.0 - a)).min(b.min(1.0 - b));
    let dot = (a - 0.5).hypot(b - 0.5);
    let (ground, gold) = ([42.0, 40.0, 60.0], [168.0, 132.0, 78.0]);
    let c = mix(mix(gold, ground, step(0.03, 0.06, line)), gold, 1.0 - step(0.10, 0.14, dot));
    lit(c, 0.90 + 0.20 * noise(u, v, 100, 100, 231))
}

/// Leaves over leaves, on a dark ground.
fn foliage(u: f32, v: f32) -> Rgb {
    let mut c = lit([30.0, 50.0, 46.0], 0.95 + 0.1 * noise(u, v, 60, 60, 241));
    for layer in 0..3u32 {
        let n = 5 + layer as i32;
        let (x, y) = (u * n as f32, v * n as f32);
        for j in -1..=1 {
            for i in -1..=1 {
                let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
                let at = |k| chance(cx.rem_euclid(n), cy.rem_euclid(n), 242 + layer * 10 + k);
                let (dx, dy) = (x - cx as f32 - at(0), y - cy as f32 - at(1));
                let (s, k) = (at(2) * std::f32::consts::TAU).sin_cos();
                let (along, off) = (dx * k + dy * s, (dy * k - dx * s).abs());
                // Pointed at both ends.
                let half = 0.20 * (1.0 - (along / 0.62).powi(2)).max(0.0);
                let inside = step(0.0, 0.03, half - off);
                let vein = 1.0 - 0.25 * (1.0 - step(0.010, 0.028, off));
                let green = mix([64.0, 104.0, 76.0], [132.0, 158.0, 108.0], at(3));
                c = mix(c, lit(green, (0.72 + 0.14 * layer as f32) * vein), inside);
            }
        }
    }
    c
}

/// Rows of fans, each behind the one under it.
fn fans(u: f32, v: f32) -> Rgb {
    let (across, rows) = (6.0, 12.0);
    let (x, y) = (u * across, v * rows);
    let (ground, gold) = ([28.0, 46.0, 72.0], [196.0, 160.0, 96.0]);
    // From the lowest: the first that has the place hides the others.
    for down in [2, 1, 0] {
        let row = y.floor() as i32 + down;
        let shift = if row.rem_euclid(2) == 0 { 0.0 } else { 0.5 };
        let f = (x - shift).rem_euclid(1.0) - 0.5;
        // A row is a quarter of a fan's width.
        let d = f.hypot((row as f32 - y) * 0.25);
        if d < 0.5 {
            let ring = (d * 8.0).fract();
            let line = 1.0 - step(0.0, 0.10, ring.min(1.0 - ring) - 0.05);
            return lit(mix(ground, gold, line), 0.95 + 0.1 * noise(u, v, 70, 70, 251));
        }
    }
    ground
}

fn brushed(u: f32, v: f32, c: Rgb) -> Rgb {
    let scratch = noise(u, v, 3, 170, 261) * 0.6 + noise(u, v, 6, 90, 262) * 0.4 - 0.5;
    lit(c, 1.0 + scratch * 0.16 + (cloud(u, v, 3, 3, 3, 263) - 0.5) * 0.12)
}

/// Pale boards, of one same tone.
fn bleached(u: f32, v: f32) -> Rgb {
    let c = [208.0, 196.0, 178.0];
    let of = planks(u, v, c, 8, 2, 25);
    let light = (of[0] + of[1] + of[2]) / (c[0] + c[1] + c[2]);
    lit(c, 0.35 + light * 0.65)
}

/// Pierced tiles in a white grid.
fn acoustic(u: f32, v: f32) -> Rgb {
    let n = 4.0;
    let edge = inset((u * n).fract(), n).min(inset((v * n).fract(), n));
    let pits = step(0.60, 0.80, noise(u, v, 150, 150, 271)) * 0.10;
    let face = lit([216.0, 215.0, 210.0], 1.0 - pits + (cloud(u, v, 6, 6, 3, 272) - 0.5) * 0.04);
    let grid = lit([232.0, 232.0, 230.0], 0.72 + 0.28 * step(0.0, 0.0022, (edge - 0.0065).abs()));
    mix(grid, face, step(0.006, 0.0075, edge))
}

/// Deep squares between beams, lit from one side. `wood`: of this colour, else white.
fn coffers(u: f32, v: f32, wood: Option<Rgb>) -> Rgb {
    let n = 4.0;
    let (fx, fy) = ((u * n).fract(), (v * n).fract());
    let (x, y) = (fx.min(1.0 - fx), fy.min(1.0 - fy));
    let edge = x.min(y);
    // Which side of the square slopes there.
    let side = if y < x { if fy < 0.5 { 0.70 } else { 1.06 } } else if fx < 0.5 { 0.80 } else { 0.96 };
    let ring = |from: f32, to: f32| step(from - 0.006, from + 0.006, edge) - step(to - 0.006, to + 0.006, edge);
    let tone = 1.0 + ring(0.13, 0.19) * (side - 1.0) + ring(0.24, 0.27) * (side - 1.0) * 0.7 - step(0.13, 0.19, edge) * 0.10;
    let c = match wood {
        Some(c) => lit(c, if y < x { grain(v, u, 281) } else { grain(u, v, 281) }),
        None => plaster(u, v, [232.0, 230.0, 224.0], 282),
    };
    lit(c, tone)
}

/// Pressed tin: a flower in each square.
fn embossed(u: f32, v: f32) -> Rgb {
    let n = 5.0;
    let (fx, fy) = ((u * n).fract() - 0.5, (v * n).fract() - 0.5);
    let edge = 0.5 - fx.abs().max(fy.abs());
    let (d, turn) = (fx.hypot(fy), fy.atan2(fx));
    let petals = 0.27 + 0.07 * (turn * 8.0).cos();
    // Lit from the top left: what faces there is lighter.
    let way = -(fx + fy) / (d + 0.02) * 0.7;
    let rim = |at: f32, wide: f32| 1.0 - step(0.0, wide, (d - at).abs());
    let bump = rim(petals, 0.045) * way + rim(0.10, 0.04) * way;
    let frame = (1.0 - step(0.02, 0.05, (edge - 0.05).abs())) * if fx.abs() > fy.abs() { -fx.signum() } else { -fy.signum() };
    lit([182.0, 182.0, 178.0], 1.0 + bump * 0.22 + frame * 0.16 + (cloud(u, v, 5, 5, 3, 291) - 0.5) * 0.10)
}

/// Leather held by buttons.
fn tufted(u: f32, v: f32, c: Rgb) -> Rgb {
    let n = 8.0;
    let (a, b) = (((u + v) * n * 0.5).rem_euclid(1.0), ((u - v) * n * 0.5).rem_euclid(1.0));
    let (x, y) = (a.min(1.0 - a), b.min(1.0 - b));
    let fold = x.min(y);
    let button = x.hypot(y);
    let puff = 0.62 + 0.46 * step(0.0, 0.34, fold) + (0.5 - b) * 0.10 + (a - 0.5) * 0.06;
    let c = lit(c, puff * (0.95 + 0.1 * noise(u, v, 70, 70, 301)));
    lit(c, 0.55 + 0.45 * step(0.06, 0.10, button) + 0.55 * (1.0 - step(0.03, 0.06, button)))
}

fn copper(u: f32, v: f32) -> Rgb {
    let sheet = 2.0;
    let edge = inset((u * sheet).fract(), sheet).min(inset((v * sheet).fract(), sheet));
    let green = step(0.46, 0.66, cloud(u, v, 4, 4, 5, 311));
    let metal = lit([158.0, 92.0, 58.0], 0.85 + 0.3 * cloud(u, v, 6, 6, 4, 312));
    let c = mix(metal, lit([92.0, 150.0, 132.0], 0.88 + 0.24 * cloud(u, v, 12, 12, 3, 313)), green * 0.85);
    lit(c, 0.6 + 0.4 * step(0.001, 0.0035, edge))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finish_has_a_name_of_its_own_and_a_place() {
        let mut names: Vec<&str> = LIST.iter().map(|f| f.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), FINISHES as usize);
        assert!(LIST.iter().all(|f| f.kinds != 0 && f.kinds & !(ALL_OVER | DOOR) == 0));
        for kind in [WALL, FLOOR, CEILING, DOOR] {
            assert!(LIST.iter().filter(|f| f.kinds & kind != 0).count() >= 16);
        }
        assert!(LIST[FRAME as usize].kinds & DOOR != 0 && LIST[LEAF as usize].kinds & DOOR != 0);
        assert!(LIST[BARE_FLOOR as usize].kinds & FLOOR != 0 && LIST[BARE_CEILING as usize].kinds & CEILING != 0);
    }

    #[test]
    fn a_picture_repeats_without_a_seam() {
        for f in &LIST {
            assert!(f.side.is_power_of_two() && f.side <= 512, "{}", f.name);
            let p = paint(128, f.paint);
            assert_eq!(p.rgba.len(), p.side * p.side * 4);
            assert!(p.rgba.chunks(4).all(|c| c[3] == 255));
            let n = p.side;
            let at = |x: usize, y: usize| [0, 1, 2].map(|k| i32::from(p.rgba[(y * n + x) * 4 + k]));
            let gap = |a: [i32; 3], b: [i32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<i32>() as f64 / n as f64;
            let columns = |a: usize, b: usize| (0..n).map(|y| gap(at(a, y), at(b, y))).sum::<f64>();
            let rows = |a: usize, b: usize| (0..n).map(|x| gap(at(x, a), at(x, b))).sum::<f64>();
            // The step over the seam is one that is found inside too.
            let most = |s: &dyn Fn(usize, usize) -> f64| (1..n).map(|i| s(i - 1, i)).fold(0.0, f64::max);
            assert!(columns(n - 1, 0) <= most(&columns) * 1.15 + 2.0, "{}", f.name);
            assert!(rows(n - 1, 0) <= most(&rows) * 1.15 + 2.0, "{}", f.name);
        }
    }

    /// All of them on one picture: `FINISH_SHEET=<file.bmp> cargo test -p seventh-house sheet -- --ignored`
    #[test]
    #[ignore = "writes a picture to look at"]
    fn the_sheet_of_all_of_them() {
        let Ok(path) = std::env::var("FINISH_SHEET") else { return };
        // Each one as 3 m by 3 m of wall, so that its repeats show.
        let (one, gap, across) = (240, 8, 10);
        let pictures: Vec<(Picture, f32)> =
            LIST.iter().map(|f| (f.picture(), f.tile)).chain([(night(), 3.0), (black(), 3.0)]).collect();
        let (w, h) = (across * (one + gap), pictures.len().div_ceil(across) * (one + gap));
        let mut out = vec![128u8; w * h * 3];
        for (i, (p, tile)) in pictures.iter().enumerate() {
            let (ox, oy) = (i % across * (one + gap), i / across * (one + gap));
            for y in 0..one {
                for x in 0..one {
                    let at = |v: usize| (v as f32 / one as f32 * 3.0 / tile * p.side as f32) as usize % p.side;
                    let from = (at(y) * p.side + at(x)) * 4;
                    let to = ((h - 1 - oy - y) * w + ox + x) * 3;
                    // Blue first, and the rows from the bottom: a .bmp.
                    out[to..to + 3].copy_from_slice(&[p.rgba[from + 2], p.rgba[from + 1], p.rgba[from]]);
                }
            }
        }
        let head = [54 + out.len() as u32, 0, 54, 40, w as u32, h as u32, 1 | 24 << 16, 0, out.len() as u32, 2835, 2835, 0, 0];
        let head: Vec<u8> = head.iter().flat_map(|n| n.to_le_bytes()).collect();
        std::fs::write(path, [b"BM", &head[..], &out].concat()).unwrap();
    }
}
