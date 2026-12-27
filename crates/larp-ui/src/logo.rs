//! The 7th logo as vector shapes, in the 1024-unit square of the artwork.
//! Each layer is one coverage mask in the glyph atlas, drawn as strips of it
//! with their own colour: the gradients need nothing the glyph quad lacks,
//! and the edges are sharp at every output size.

use crate::theme::Rgba;

pub const UNITS: f32 = 1024.0;
/// Strips a gradient is cut into.
const STRIPS: usize = 32;
/// Samples per pixel side of a mask.
const SUB: u32 = 4;

/// `y = top + k * (x - at)^2`, `k` picked by the side of `at`: the edge of a gloss.
struct Curve {
    at: f32,
    top: f32,
    left: f32,
    right: f32,
}

impl Curve {
    fn y(&self, x: f32) -> f32 {
        let d = x - self.at;
        self.top + if d < 0.0 { self.left } else { self.right } * d * d
    }
}

enum Axis {
    X,
    Y,
}

pub(crate) struct Layer {
    polygon: &'static [[f32; 2]],
    /// Only what lies under this curve.
    under: Option<Curve>,
    /// Only what lies above this one.
    above: Option<Curve>,
    axis: Axis,
    /// Unit along the axis and the colour there, ascending.
    stops: &'static [(f32, u32)],
}

const FRAME: &[[f32; 2]] = &[
    [519.0, 7.0],
    [702.0, 298.0],
    [421.0, 298.0],
    [251.0, 672.0],
    [495.0, 672.0],
    [427.0, 831.0],
    [1.0, 831.0],
];
const CORNER: &[[f32; 2]] = &[[834.0, 548.0], [1023.0, 830.0], [713.0, 830.0]];
const SEVEN: &[[f32; 2]] = &[
    [456.0, 351.0],
    [863.0, 351.0],
    [587.0, 1018.0],
    [415.0, 1018.0],
    [655.0, 430.0],
    [587.0, 430.0],
    [503.0, 625.0],
    [330.0, 625.0],
];
const SEVEN_HOOK: &[[f32; 2]] = &[[456.0, 351.0], [587.0, 351.0], [587.0, 430.0], [503.0, 625.0], [330.0, 625.0]];
const SEVEN_LEG: &[[f32; 2]] =
    &[[587.0, 351.0], [863.0, 351.0], [587.0, 1018.0], [415.0, 1018.0], [655.0, 430.0], [587.0, 430.0]];
const WHITE: &[(f32, u32)] = &[(0.0, 0xFDFDFE)];
const SEVEN_GLOSS: Curve = Curve { at: 550.0, top: 479.0, left: 0.0007, right: 0.00054 };
const FRAME_LOW: Curve = Curve { at: 370.0, top: 747.0, left: 0.00063, right: 0.0 };

pub(crate) const LAYERS: [Layer; 9] = [
    Layer { polygon: FRAME, under: None, above: None, axis: Axis::Y, stops: WHITE },
    Layer { polygon: CORNER, under: None, above: None, axis: Axis::Y, stops: WHITE },
    Layer {
        polygon: FRAME,
        under: Some(Curve { at: 655.0, top: 221.0, left: 0.00126, right: 0.0 }),
        above: Some(Curve { at: 0.0, top: 299.0, left: 0.0, right: 0.0 }),
        axis: Axis::X,
        stops: &[(400.0, 0xFAFBFC), (520.0, 0xEBEFF4), (700.0, 0xE3E8F0)],
    },
    Layer {
        polygon: FRAME,
        under: Some(Curve { at: 400.0, top: 505.0, left: 0.0022, right: 0.0022 }),
        above: Some(FRAME_LOW),
        axis: Axis::Y,
        stops: &[(520.0, 0xC6D1E2), (590.0, 0xCFD8E6), (650.0, 0xE7EBF2), (690.0, 0xF1F3F7), (780.0, 0xFBFCFD)],
    },
    Layer {
        polygon: FRAME,
        under: Some(FRAME_LOW),
        above: None,
        axis: Axis::X,
        stops: &[(60.0, 0xDFE5EE), (250.0, 0xECEFF5), (430.0, 0xF9FAFC)],
    },
    Layer {
        polygon: CORNER,
        under: Some(Curve { at: 752.0, top: 757.0, left: 0.0, right: 0.001 }),
        above: None,
        axis: Axis::Y,
        stops: &[(757.0, 0xDFE4EE), (830.0, 0xF0F2F7)],
    },
    Layer {
        polygon: SEVEN,
        under: None,
        above: None,
        axis: Axis::X,
        stops: &[(390.0, 0x4AE7FC), (480.0, 0x54E8FD), (590.0, 0x42E6FC), (670.0, 0x24E4FD), (790.0, 0x06E3FE), (863.0, 0x00E5FF)],
    },
    Layer {
        polygon: SEVEN_HOOK,
        under: Some(SEVEN_GLOSS),
        above: None,
        axis: Axis::Y,
        stops: &[(480.0, 0x04AEEE), (530.0, 0x09C2F5), (560.0, 0x0ED0FB), (590.0, 0x10DDFD), (625.0, 0x0DE6FE)],
    },
    Layer {
        polygon: SEVEN_LEG,
        under: Some(SEVEN_GLOSS),
        above: None,
        axis: Axis::Y,
        stops: &[
            (510.0, 0x05ACED),
            (570.0, 0x07B7F2),
            (630.0, 0x15C8F8),
            (690.0, 0x3AD6FB),
            (750.0, 0x62E2FC),
            (810.0, 0x87EDFD),
            (870.0, 0xA8F3FD),
            (930.0, 0xC8F8FE),
            (1015.0, 0xE8FBFD),
        ],
    },
];

/// A layer's coverage at `size` pixels for the whole logo, cropped.
pub(crate) struct Mask {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub coverage: Vec<u8>,
}

/// One quad of the logo, in pixels from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub x: u32,
    pub y: u32,
    pub uv: [u16; 4],
    pub color: Rgba,
}

impl Layer {
    fn color(&self, at: f32) -> Rgba {
        let next = self.stops.iter().position(|s| s.0 > at).unwrap_or(self.stops.len());
        if next == 0 || next == self.stops.len() {
            return Rgba::hex(self.stops[next.saturating_sub(1)].1);
        }
        let (a, b) = (self.stops[next - 1], self.stops[next]);
        let t = (at - a.0) / (b.0 - a.0);
        let mix = |shift: u32| {
            let (x, y) = ((a.1 >> shift & 255) as f32, (b.1 >> shift & 255) as f32);
            ((x + (y - x) * t).round() as u32) << shift
        };
        Rgba::hex(mix(16) | mix(8) | mix(0))
    }

    pub(crate) fn mask(&self, size: u32) -> Option<Mask> {
        let unit = UNITS / size as f32;
        let bound = |i: usize, pick: fn(f32, f32) -> f32, from: f32| self.polygon.iter().map(|p| p[i]).fold(from, pick);
        let x0 = (bound(0, f32::min, UNITS) / unit).floor() as u32;
        let x1 = ((bound(0, f32::max, 0.0) / unit).ceil() as u32).min(size);
        let top = bound(1, f32::min, UNITS).max(self.under.as_ref().map_or(0.0, |c| c.top));
        let y0 = (top / unit).floor() as u32;
        let y1 = ((bound(1, f32::max, 0.0) / unit).ceil() as u32).min(size);
        let (w, h) = (x1.checked_sub(x0)?, y1.checked_sub(y0)?);
        if w == 0 || h == 0 {
            return None;
        }
        let step = unit / SUB as f32;
        let mut hits = vec![0u8; (w * h) as usize];
        let mut crossings: Vec<f32> = Vec::with_capacity(self.polygon.len());
        for sy in 0..h * SUB {
            let y = y0 as f32 * unit + (sy as f32 + 0.5) * step;
            crossings.clear();
            for (i, a) in self.polygon.iter().enumerate() {
                let b = self.polygon[(i + 1) % self.polygon.len()];
                if (a[1] <= y) != (b[1] <= y) {
                    crossings.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                }
            }
            crossings.sort_by(f32::total_cmp);
            for span in crossings.chunks_exact(2) {
                let index = |x: f32| ((x - x0 as f32 * unit) / step - 0.5).ceil().max(0.0) as u32;
                for sx in index(span[0])..index(span[1]).min(w * SUB) {
                    let x = x0 as f32 * unit + (sx as f32 + 0.5) * step;
                    let kept = self.under.as_ref().is_none_or(|c| y >= c.y(x)) && self.above.as_ref().is_none_or(|c| y < c.y(x));
                    hits[(sy / SUB * w + sx / SUB) as usize] += u8::from(kept);
                }
            }
        }
        let full = SUB * SUB;
        let coverage = hits.into_iter().map(|n| (u32::from(n) * 255 / full) as u8).collect();
        Some(Mask { x: x0, y: y0, w, h, coverage })
    }

    /// Cuts the mask placed at `uv` into its coloured strips.
    pub(crate) fn pieces(&self, mask: &Mask, uv: [u16; 4], size: u32, out: &mut Vec<Piece>) {
        let along = if matches!(self.axis, Axis::X) { mask.w } else { mask.h };
        let strips = if self.stops.len() < 2 { 1 } else { (STRIPS as u32).min(along) };
        let unit = UNITS / size as f32;
        for i in 0..strips {
            let (from, to) = (along * i / strips, along * (i + 1) / strips);
            let mid = (from + to) as f32 * 0.5;
            let (f, t) = (from as u16, to as u16);
            out.push(match self.axis {
                Axis::X => Piece {
                    x: mask.x + from,
                    y: mask.y,
                    uv: [uv[0] + f, uv[1], uv[0] + t, uv[3]],
                    color: self.color((mask.x as f32 + mid) * unit),
                },
                Axis::Y => Piece {
                    x: mask.x,
                    y: mask.y + from,
                    uv: [uv[0], uv[1] + f, uv[2], uv[1] + t],
                    color: self.color((mask.y as f32 + mid) * unit),
                },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_masks_cover_the_shapes_and_leave_the_gaps() {
        let size = 256;
        let covered = |x: u32, y: u32| {
            LAYERS.iter().filter_map(|l| l.mask(size)).any(|m| {
                x >= m.x && y >= m.y && x < m.x + m.w && y < m.y + m.h && m.coverage[((y - m.y) * m.w + x - m.x) as usize] == 255
            })
        };
        // The frame, the corner, the hook and the leg of the seven.
        for (x, y) in [(130, 40), (60, 190), (215, 190), (100, 140), (150, 170)] {
            assert!(covered(x, y), "{x},{y}");
        }
        // Outside, between the frame and the seven, inside the hook.
        for (x, y) in [(5, 5), (110, 79), (145, 115), (174, 200)] {
            assert!(!covered(x, y), "{x},{y}");
        }
    }

    #[test]
    fn the_strips_tile_their_mask_and_run_through_the_stops() {
        for layer in &LAYERS {
            let mask = layer.mask(128).unwrap();
            let mut pieces = Vec::new();
            layer.pieces(&mask, [10, 20, 10 + mask.w as u16, 20 + mask.h as u16], 128, &mut pieces);
            let area: u32 = pieces.iter().map(|p| u32::from(p.uv[2] - p.uv[0]) * u32::from(p.uv[3] - p.uv[1])).sum();
            assert_eq!(area, mask.w * mask.h);
        }
        assert_eq!(LAYERS[8].color(0.0), Rgba::hex(0x05ACED));
        assert_eq!(LAYERS[8].color(2000.0), Rgba::hex(0xE8FBFD));
    }
}
