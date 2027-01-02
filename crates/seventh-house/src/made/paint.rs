//! The one picture all furniture of ours wears: a sheet of cells, one for each thing it is made of.
//! A whole storey's furniture is then one part, whatever it is made of, and takes one model of the
//! game's. The numbers of the cells are kept nowhere: they may change.

use super::mesh::{Face, dot, sub};
use crate::finish::{Picture, chance, cloud, lit, mix, noise, step};

type Rgb = [f32; 3];

macro_rules! mats {
    ($($mat:ident)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Mat { $($mat),* }
        const ALL: &[Mat] = &[$(Mat::$mat),*];
    };
}

mats! {
    // Large cells first, for what has something to see on it.
    Oak Walnut Stone Steel Mirror Terry Wicker Tile
    // Small ones.
    Ceramic Lacquer Chrome BlackGlass Shadow White Grey Frost
    Leaf LeafDark LeafLight LeafEdge Terracotta Soil Bark Cactus
    Silver PotWhite PotBlack Brass Pink Red Yellow Orange
    Blue Milk Bread GreenGlass Light Stem Card Meat
}

const SIDE: usize = 512;
const LARGE: usize = 128;
const SMALL: usize = 64;
/// Cells of the large sort: two rows of four.
const LARGES: usize = 8;
/// What a cell covers, in centimetres.
const LARGE_CM: f64 = 100.0;
const SMALL_CM: f64 = 50.0;
/// Kept clear at the sides of a cell, in pixels: what is next to it never shows.
const CLEAR: f64 = 1.5;

impl Mat {
    /// Its first pixel and its side.
    fn cell(self) -> ([usize; 2], usize) {
        let n = self as usize;
        if n < LARGES {
            return ([n % 4 * LARGE, n / 4 * LARGE], LARGE);
        }
        let n = n - LARGES;
        ([n % 8 * SMALL, 2 * LARGE + n / 8 * SMALL], SMALL)
    }

    /// Seen whole on every face, however large.
    fn whole(self) -> bool {
        matches!(self, Mat::Mirror | Mat::BlackGlass | Mat::Frost)
    }

    fn paint(self, u: f32, v: f32) -> Rgb {
        let n = self as u32 * 13 + 900;
        let plain = |c: Rgb| lit(c, 0.98 + 0.04 * cloud(u, v, 3, 3, 3, n));
        let rough = |c: Rgb, by: f32| lit(c, 1.0 + (cloud(u, v, 5, 5, 4, n) - 0.5) * by);
        // The veins of a plant run along it.
        let green = |c: Rgb| lit(c, 0.86 + 0.18 * cloud(u, v, 4, 12, 3, n) + 0.10 * noise(u, v, 24, 3, n + 7));
        match self {
            Mat::Oak => wood(u, v, [196.0, 154.0, 106.0], n),
            Mat::Walnut => wood(u, v, [98.0, 64.0, 44.0], n),
            Mat::Stone => {
                let grain = noise(u, v, 60, 60, n) * 0.5 + noise(u, v, 34, 34, n + 1) * 0.5;
                let c = lit([58.0, 59.0, 63.0], 0.86 + 0.28 * cloud(u, v, 4, 4, 3, n + 2));
                mix(c, [150.0, 148.0, 144.0], step(0.66, 0.84, grain) * 0.7)
            }
            Mat::Steel => {
                let scratch = noise(u, v, 90, 3, n) * 0.6 + noise(u, v, 50, 5, n + 1) * 0.4 - 0.5;
                lit([166.0, 169.0, 174.0], 1.0 + scratch * 0.12 + 0.10 * (0.5 - v))
            }
            Mat::Mirror => {
                let sheen = [(0.7, 0.16), (1.02, 0.05)].iter().map(|(at, wide)| step(*wide, 0.0, (u + v - at).abs())).sum::<f32>();
                mix(mix([150.0, 168.0, 180.0], [196.0, 208.0, 214.0], 1.0 - v), [232.0, 238.0, 242.0], sheen * 0.5)
            }
            Mat::Terry => rough([206.0, 212.0, 218.0], 0.16).map(|c| c * (0.94 + 0.08 * noise(u, v, 50, 50, n + 3))),
            Mat::Wicker => {
                let (x, y) = (u * 18.0, v * 24.0);
                let over = (x.floor() as i32 + y.floor() as i32) % 2 == 0;
                let edge = if over { (y.fract() - 0.5).abs() } else { (x.fract() - 0.5).abs() };
                lit([184.0, 146.0, 98.0], (1.06 - edge * 0.9) * (0.9 + 0.2 * chance(x as i32, y as i32, n)))
            }
            Mat::Tile => {
                let (x, y) = (u * 8.0, v * 8.0);
                let edge = x.fract().min(1.0 - x.fract()).min(y.fract().min(1.0 - y.fract()));
                let c = lit([218.0, 224.0, 226.0], 0.97 + 0.05 * chance(x as i32, y as i32, n));
                mix([168.0, 172.0, 174.0], c, step(0.03, 0.09, edge))
            }
            Mat::Ceramic => plain([238.0, 238.0, 235.0]),
            Mat::Lacquer => plain([226.0, 225.0, 220.0]),
            Mat::Chrome => mix([120.0, 126.0, 134.0], [226.0, 230.0, 234.0], step(0.1, 0.55, v) * step(1.0, 0.7, v) + 0.25),
            Mat::BlackGlass => {
                let sheen = step(0.18, 0.0, (u + v - 0.8).abs());
                mix([14.0, 15.0, 18.0], [58.0, 62.0, 70.0], sheen * 0.55)
            }
            Mat::Shadow => [20.0, 19.0, 19.0],
            Mat::White => plain([222.0, 223.0, 224.0]),
            Mat::Grey => plain([104.0, 107.0, 112.0]),
            Mat::Frost => mix([178.0, 200.0, 206.0], [212.0, 226.0, 230.0], step(0.3, 0.0, (u + v - 0.9).abs()) * 0.7 + 0.2 * (1.0 - v)),
            Mat::Leaf => green([66.0, 116.0, 54.0]),
            Mat::LeafDark => green([38.0, 82.0, 46.0]),
            Mat::LeafLight => green([112.0, 156.0, 74.0]),
            Mat::LeafEdge => green([186.0, 182.0, 96.0]),
            Mat::Terracotta => rough([184.0, 102.0, 70.0], 0.16),
            Mat::Soil => rough([62.0, 44.0, 32.0], 0.7),
            Mat::Bark => lit([110.0, 84.0, 60.0], 0.72 + 0.5 * cloud(u, v, 10, 3, 3, n)),
            // Its ribs, each with its spines.
            Mat::Cactus => {
                let rib = ((u * 14.0).fract() - 0.5).abs() * 2.0;
                let spine = step(0.25, 0.1, rib) * step(0.35, 0.15, ((v * 16.0).fract() - 0.5).abs());
                mix(lit([82.0, 130.0, 78.0], 1.1 - 0.35 * rib), [220.0, 214.0, 178.0], spine * 0.8)
            }
            Mat::Silver => [178.0, 193.0, 203.0],
            Mat::PotWhite => plain([228.0, 225.0, 216.0]),
            Mat::PotBlack => plain([46.0, 46.0, 50.0]),
            Mat::Brass => lit([196.0, 158.0, 84.0], 0.84 + 0.3 * v),
            Mat::Pink => rough([222.0, 126.0, 152.0], 0.2),
            Mat::Red => rough([186.0, 44.0, 38.0], 0.14),
            Mat::Yellow => rough([232.0, 192.0, 72.0], 0.14),
            Mat::Orange => rough([226.0, 132.0, 46.0], 0.14),
            Mat::Blue => rough([44.0, 98.0, 168.0], 0.08),
            Mat::Milk => plain([240.0, 236.0, 224.0]),
            Mat::Bread => rough([196.0, 142.0, 84.0], 0.24),
            Mat::GreenGlass => mix([46.0, 104.0, 64.0], [110.0, 160.0, 118.0], step(0.2, 0.0, (u - 0.35).abs())),
            Mat::Light => [255.0, 250.0, 236.0],
            Mat::Stem => green([92.0, 128.0, 62.0]),
            Mat::Card => plain([204.0, 190.0, 164.0]),
            Mat::Meat => rough([172.0, 76.0, 56.0], 0.3),
        }
    }

    /// Its colour all in all.
    pub fn mean(self) -> Rgb {
        const N: usize = 6;
        let at = |i: usize| (i as f32 + 0.5) / N as f32;
        let all = (0..N * N).map(|i| self.paint(at(i % N), at(i / N)));
        all.fold([0.0; 3], |s, c| [0, 1, 2].map(|k| s[k] + c[k] / (N * N) as f32))
    }

    /// The grey that stands for it, as [`crate::finish::tone`].
    pub fn tone(self) -> u8 {
        static TONES: std::sync::OnceLock<[u8; ALL.len()]> = std::sync::OnceLock::new();
        let of = |m: Mat| ((m.mean().iter().sum::<f32>() / 180.0) as u8).min(crate::finish::GREYS - 1);
        TONES.get_or_init(|| std::array::from_fn(|i| of(ALL[i])))[self as usize]
    }
}

/// Boards joined without a gap, the grain upright.
fn wood(u: f32, v: f32, c: Rgb, n: u32) -> Rgb {
    let bend = (cloud(u, v, 5, 2, 3, n) - 0.5) * 0.12;
    let rings = ((u + bend) * std::f32::consts::TAU * 14.0).sin() * 0.5 + 0.5;
    lit(c, 0.86 + 0.08 * rings + 0.18 * cloud(u, v, 40, 3, 2, n + 9))
}

/// Where each corner of a face is on the sheet, in parts of it from its top left.
pub fn place(f: &Face) -> [[f32; 2]; 4] {
    let n = f.way();
    let p = f.at.map(|p| match [0, 1, 2].map(|i| n[i].abs()) {
        [x, y, z] if z > x && z > y => [p[0], -p[1]],
        [x, y, _] if x > y => [p[1], -p[2]],
        _ => [p[0], -p[2]],
    });
    let low = [0, 1].map(|k| p.iter().map(|p| p[k]).fold(f64::MAX, f64::min));
    let high = [0, 1].map(|k| p.iter().map(|p| p[k]).fold(f64::MIN, f64::max));
    let (from, side) = f.mat.cell();
    let cover = if side == LARGE { LARGE_CM } else { SMALL_CM };
    let room = side as f64 - 2.0 * CLEAR;
    // Two boards side by side are not cut from the same place.
    let d = dot(sub(f.at[0], f.at[2]), [1.0, 1.0, 1.0]).abs();
    let wide = [0, 1].map(|k| (high[k] - low[k]).max(1e-6));
    let own = (low[0] * 0.37 + low[1] * 0.61 + d * 0.13).rem_euclid(1.0);
    p.map(|p| [0, 1].map(|k| {
        let (at, span) = if f.mat.whole() { (0.0, wide[k]) } else { ((cover - wide[k]).max(0.0) * own, cover.max(wide[k])) };
        ((from[k] as f64 + CLEAR + (at + p[k] - low[k]) / span * room) / SIDE as f64) as f32
    }))
}

pub fn sheet() -> Picture {
    let mut rgba = [0, 0, 0, 255].repeat(SIDE * SIDE);
    for &m in ALL {
        let ([x0, y0], side) = m.cell();
        for y in 0..side {
            for x in 0..side {
                let c = m.paint((x as f32 + 0.5) / side as f32, (y as f32 + 0.5) / side as f32);
                let at = ((y0 + y) * SIDE + x0 + x) * 4;
                rgba[at..at + 3].copy_from_slice(&c.map(|v| v.round().clamp(0.0, 255.0) as u8));
            }
        }
    }
    Picture { side: SIDE, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_is_on_the_sheet_and_on_no_other() {
        assert!(SIDE.is_power_of_two() && ALL.len() == 40);
        let mut taken = vec![false; SIDE * SIDE];
        for &m in ALL {
            let ([x, y], side) = m.cell();
            assert!(x + side <= SIDE && y + side <= SIDE, "{m:?}");
            for i in 0..side * side {
                assert!(!std::mem::replace(&mut taken[(y + i / side) * SIDE + x + i % side], true), "{m:?}");
            }
            assert!(m.tone() < crate::finish::GREYS);
        }
        let all = sheet();
        assert_eq!(all.rgba.len(), SIDE * SIDE * 4);
    }

    #[test]
    fn a_face_stays_in_its_cell_however_large_it_is() {
        for (mat, wide) in [(Mat::Oak, 30.0), (Mat::Oak, 400.0), (Mat::Leaf, 1.0), (Mat::Mirror, 20.0), (Mat::Meat, 90.0)] {
            let ([x, y], side) = mat.cell();
            for at in [
                [[0.0, 0.0, 0.0], [wide, 0.0, 0.0], [wide, 0.0, wide], [0.0, 0.0, wide]],
                [[-50.0, 3.0, 8.0], [-50.0, 3.0 + wide, 8.0], [-50.0, 3.0 + wide, 9.0], [-50.0, 3.0, 9.0]],
                [[-50.0, 3.0, 8.0], [-50.0, 3.0 + wide, 8.0], [-50.0 + wide, 3.0 + wide, 8.0], [-50.0 + wide, 3.0, 8.0]],
            ] {
                let uv = place(&Face { mat, at, normal: [[0.0; 3]; 4] });
                for [u, v] in uv.map(|uv| uv.map(|k| k * SIDE as f32)) {
                    assert!(u > x as f32 + 1.0 && u < (x + side) as f32 - 1.0, "{mat:?} {u}");
                    assert!(v > y as f32 + 1.0 && v < (y + side) as f32 - 1.0, "{mat:?} {v}");
                }
            }
        }
    }
}
