//! The emblem of a level, as lines: a globe around the number, in a frame that changes with the
//! tier. The game and the launcher draw the same one. Lengths are in the globe's radius, from its
//! middle, down being positive.

use crate::level::TOP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Ring,
    TwoRings,
    Compass,
    Hexagon,
    Seal,
    Shield,
    Star,
    Laurel,
    Wings,
    Crown,
}

/// The first level of each tier, its name and its frame.
pub const TIERS: [(u16, &str, Frame); 10] = [
    (0, "Nouveau", Frame::Ring),
    (25, "Habitué", Frame::TwoRings),
    (50, "Connu", Frame::Compass),
    (100, "Reconnu", Frame::Hexagon),
    (200, "Respecté", Frame::Seal),
    (300, "Influent", Frame::Shield),
    (450, "Redouté", Frame::Star),
    (600, "Élite", Frame::Laurel),
    (800, "Icône", Frame::Wings),
    (TOP, "Légende", Frame::Crown),
];

/// Which tier `level` is in.
pub fn tier_of(level: u16) -> usize {
    TIERS.iter().rposition(|t| level >= t.0).unwrap_or(0)
}

/// From, to, how wide (in the globe's radius).
pub type Line = ([f32; 2], [f32; 2], f32);

fn at(degrees: f32, r: f32) -> [f32; 2] {
    let (s, c) = degrees.to_radians().sin_cos();
    [c * r, s * r]
}

fn path(out: &mut Vec<Line>, points: &[[f32; 2]], width: f32) {
    out.extend(points.windows(2).map(|w| (w[0], w[1], width)));
}

pub fn closed(out: &mut Vec<Line>, points: &[[f32; 2]], width: f32) {
    path(out, points, width);
    if let (Some(a), Some(b)) = (points.last(), points.first()) {
        out.push((*a, *b, width));
    }
}

fn mirrored(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    points.iter().map(|p| [-p[0], p[1]]).collect()
}

fn around(sides: usize, turn: f32, radii: &[f32]) -> Vec<[f32; 2]> {
    (0..sides).map(|i| at(turn + 360.0 * i as f32 / sides as f32, radii[i % radii.len()])).collect()
}

/// How wide the plate's rim is.
pub const RIM: f32 = 0.115;

impl Frame {
    /// The plate behind the globe, a disc where there is none: its corners.
    pub fn plate(self) -> Vec<[f32; 2]> {
        match self {
            Frame::Hexagon => around(6, 30.0, &[1.42]),
            Frame::Seal => around(24, -90.0, &[1.5, 1.27]),
            Frame::Star => around(16, -90.0, &[1.72, 1.2]),
            Frame::Shield => {
                let mut half = vec![[0.0, -1.5], [0.62, -1.3], [1.3, -1.24], [1.32, 0.1]];
                half.extend((1..=5).map(|i| i as f32 / 5.0).map(|t| [1.32 * (1.0 - t * t), 0.1 + 1.52 * t]));
                let left = mirrored(&half[1..half.len() - 1]);
                half.extend(left.into_iter().rev());
                half
            }
            _ => Vec::new(),
        }
    }

    /// What is around the plate.
    pub fn around(self) -> Vec<Line> {
        let mut out = Vec::new();
        let mut both = |points: &[[f32; 2]], width: f32| {
            path(&mut out, points, width);
            path(&mut out, &mirrored(points), width);
        };
        match self {
            Frame::Laurel | Frame::Crown => {
                let stem: Vec<_> = (0..=8).map(|i| at(96.0 + 13.0 * i as f32, 1.28)).collect();
                both(&stem, 0.09);
                for i in 0..6 {
                    let a = 102.0 + 20.0 * i as f32;
                    both(&[at(a + 5.0, 1.36), at(a + 17.0, 1.56)], 0.19);
                }
                if self == Frame::Crown {
                    both(&[[0.0, -1.36], [0.5, -1.36], [0.66, -1.84], [0.3, -1.56], [0.0, -2.0]], 0.13);
                    both(&[[0.0, -1.5], [0.42, -1.5]], 0.2);
                }
            }
            Frame::Wings => {
                for (i, (long, rise)) in [(2.5, -0.95), (2.2, -0.42), (1.86, 0.04)].into_iter().enumerate() {
                    let y = -0.12 + 0.34 * i as f32;
                    let root = 1.24 - 0.05 * i as f32;
                    let mid = [root + (long - root) * 0.5, y + (rise - y) * 0.36];
                    both(&[[root, y], mid, [long, rise]], 0.24 - 0.03 * i as f32);
                }
            }
            _ => {}
        }
        out
    }
}

/// The globe in lines, but where the number is (`gap`: half its width and height).
pub fn globe(gap: [f32; 2]) -> Vec<Line> {
    const STEPS: usize = 18;
    let mut out = Vec::new();
    let mut line = |f: &dyn Fn(f32) -> [f32; 2]| {
        let points: Vec<_> = (0..=STEPS).map(|i| f(i as f32 / STEPS as f32)).collect();
        let clear = |p: [f32; 2]| p[0].abs() > gap[0] || p[1].abs() > gap[1];
        out.extend(points.windows(2).filter(|w| clear(w[0]) && clear(w[1])).map(|w| (w[0], w[1], 0.075)));
    };
    line(&|t| [0.0, t * 2.0 - 1.0]);
    for side in [-1.0, 1.0] {
        line(&|t| {
            let (s, c) = ((t - 0.5) * std::f32::consts::PI).sin_cos();
            [side * 0.52 * c, s]
        });
        line(&|t| {
            let x = (t * 2.0 - 1.0) * 0.84;
            [x, side * (0.46 + 0.09 * (1.0 - (x / 0.84).powi(2)))]
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_has_its_tier() {
        assert_eq!([0, 24, 25, 799, 800, 999, TOP].map(tier_of), [0, 0, 1, 7, 8, 8, 9]);
        assert!(TIERS.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
