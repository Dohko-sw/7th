//! What is drawn over the picture for homes: the editor's lines, arrows and measures, and what the
//! key does at a door.

use larp_ui::theme::{Rgba, TypeToken};
use larp_ui::views::Painter;
use seventh_house::edit::Tint;

use crate::pad;

use super::page::{desk, KEY_CHANGE, KEY_OPEN, KEY_REFUSE};
use crate::look;
use crate::ui::CameraPose;

const MEASURE: TypeToken = TypeToken { size: 15.0, line: 20.0, semibold: true };
/// A line is cut this far before the camera, in metres.
const NEAR_M: f32 = 0.08;
/// Between two strokes of a filled shape.
const HATCH: f32 = 3.0;
const MOST_STROKES: usize = 5_000;

/// Where the camera sees things, on a picture of `w` by `h`.
pub(crate) struct Eye<'a> {
    pub(crate) cam: &'a CameraPose,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

impl Eye<'_> {
    /// Across, up and ahead of the camera, in metres.
    pub(crate) fn of(&self, at: [f32; 3]) -> [f32; 3] {
        let m = &self.cam.matrix;
        let d: [f32; 3] = std::array::from_fn(|k| at[k] - m[3][k]);
        let dot = |r: &[f32; 4]| d[0] * r[0] + d[1] * r[1] + d[2] * r[2];
        [dot(&m[0]), dot(&m[1]), -dot(&m[2])]
    }

    pub(crate) fn place(&self, [x, y, ahead]: [f32; 3]) -> [f32; 2] {
        let f = 0.5 * self.h / (self.cam.fov_degrees.to_radians() * 0.5).tan();
        [self.w * 0.5 + x * f / ahead, self.h * 0.5 - y * f / ahead]
    }

    pub(crate) fn line(&self, a: [f32; 3], b: [f32; 3]) -> Option<([f32; 2], [f32; 2])> {
        let (a, b) = (self.of(a), self.of(b));
        let cut = |from: [f32; 3], to: [f32; 3]| {
            let t = (NEAR_M - from[2]) / (to[2] - from[2]);
            std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t)
        };
        let (a, b) = match (a[2] >= NEAR_M, b[2] >= NEAR_M) {
            (true, true) => (a, b),
            (true, false) => (a, cut(a, b)),
            (false, true) => (cut(b, a), b),
            (false, false) => return None,
        };
        let (a, b) = (self.place(a), self.place(b));
        // Far off the picture there is nothing to see, and no end to how far.
        let clip = |p: [f32; 2]| p.iter().all(|v| v.is_finite() && v.abs() < 60_000.0);
        let off = |k: usize, most: f32| (a[k] < 0.0 && b[k] < 0.0) || (a[k] > most && b[k] > most);
        (clip(a) && clip(b) && !off(0, self.w) && !off(1, self.h)).then_some((a, b))
    }

    /// The corners of a flat shape, those behind the camera cut off.
    fn shape(&self, points: &[[f32; 3]]) -> Vec<[f32; 2]> {
        let all: Vec<[f32; 3]> = points.iter().map(|p| self.of(*p)).collect();
        let mut out = Vec::with_capacity(all.len() + 2);
        for (i, a) in all.iter().enumerate() {
            let b = all[(i + 1) % all.len()];
            if a[2] >= NEAR_M {
                out.push(self.place(*a));
            }
            if (a[2] >= NEAR_M) != (b[2] >= NEAR_M) {
                let t = (NEAR_M - a[2]) / (b[2] - a[2]);
                out.push(self.place(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)));
            }
        }
        out
    }
}

/// Where the row at `y` goes through a convex shape.
fn row(shape: &[[f32; 2]], y: f32) -> Option<(f32, f32)> {
    let mut at = (f32::MAX, f32::MIN);
    for (i, a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        if (a[1] <= y) != (b[1] <= y) {
            let x = a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]);
            at = (at.0.min(x), at.1.max(x));
        }
    }
    (at.1 > at.0).then_some(at)
}

fn colour(t: Tint, strong: f32) -> Rgba {
    let [r, g, b, a] = t.rgba();
    let hex = u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
    Rgba::hex(hex).with_alpha((f32::from(a) * strong.clamp(0.0, 1.0)) as u8)
}

/// Over the picture, under the rest of ours.
pub(crate) fn paint(p: &mut Painter, cam: Option<&CameraPose>) {
    let (dark, overlay, offer, busy, key, bell, other) = {
        let d = desk();
        (d.dark, d.overlay.clone(), d.offer.clone(), d.busy.clone(), d.key, d.bell.clone(), d.change.then_some(d.other))
    };
    if dark.0 > 0.0 && crate::now_ms() < dark.1 {
        let (w, h) = (p.full_w(), p.full_h());
        // Its ends are round: well out of the picture.
        p.segment([-h, h * 0.5], [w + h, h * 0.5], h + 4.0, Rgba::hex(0).with_alpha((255.0 * dark.0.min(1.0)) as u8));
    }
    if let (Some(o), Some(cam)) = (overlay, cam) {
        let eye = Eye { cam, w: p.full_w(), h: p.full_h() };
        let mut strokes = 0;
        for f in &o.fills {
            let shape = eye.shape(&f.points);
            if shape.len() < 3 {
                continue;
            }
            let ink = colour(f.tint, f.strong);
            let (low, high) = shape.iter().fold((eye.h, 0.0f32), |(l, h), c| (l.min(c[1]), h.max(c[1])));
            let mut y = (low.max(0.0) / HATCH).ceil() * HATCH;
            while y < high.min(eye.h) && strokes < MOST_STROKES {
                if let Some((a, b)) = row(&shape, y) {
                    p.segment([a.max(0.0), y], [b.min(eye.w), y], HATCH, ink);
                    strokes += 1;
                }
                y += HATCH;
            }
        }
        for l in &o.lines {
            if let Some((a, b)) = eye.line(l.from, l.to) {
                p.segment(a, b, l.wide, colour(l.tint, 1.0));
            }
        }
        for l in &o.labels {
            let at = eye.of(l.at);
            if at[2] >= NEAR_M {
                let [x, y] = eye.place(at);
                let w = p.measure(&l.text, MEASURE, false);
                look::outlined(p, &l.text, x - w * 0.5, y, MEASURE, colour(l.tint, 1.0));
            }
        }
    }
    if let Some(busy) = busy {
        let w = p.measure(&busy, look::ROW_ON, false);
        let (x, y) = ((p.full_w() - w) * 0.5, p.full_h() * 0.84);
        look::outlined(p, &busy, x, y, look::ROW_ON, look::PAPER);
    } else if let (Some(offer), Some(other)) = (&offer, other) {
        let y = p.full_h() * 0.84;
        ways(p, y, &[(key, offer), (or_pad(KEY_CHANGE, pad::OTHER), other)]);
    } else if let Some(offer) = offer {
        crate::shops_paint::prompt(p, key, &offer);
    }
    if let Some(who) = bell {
        rings(p, &who);
    }
}

/// Someone at the door, and the two keys that answer: above what the key that uses things does.
pub(crate) fn rings(p: &mut Painter, who: &str) {
    p.set_opacity(1.0);
    let text = format!("{who} sonne à la porte");
    let w = p.measure(&text, look::ROW_ON, false);
    let (x, y) = ((p.full_w() - w) * 0.5, p.full_h() * 0.7);
    look::outlined(p, &text, x, y, look::ROW_ON, look::PAPER);
    ways(p, y + 30.0, &[(or_pad(KEY_OPEN, pad::YES), "Ouvrir"), (or_pad(KEY_REFUSE, pad::NO), "Refuser")]);
}

/// The key, or the way of the pad's cross when the player holds a pad.
pub(crate) fn or_pad(key: u8, cross: u8) -> u8 {
    if pad::shown() == pad::Held::Keys { key } else { cross }
}

/// Two keys side by side and what each does, in the middle of the picture.
fn ways(p: &mut Painter, cy: f32, ways: &[(u8, &str); 2]) {
    let (after_key, between) = (10.0, 28.0);
    let all: f32 = ways.iter().map(|(k, t)| look::press_width(p, *k) + after_key + p.measure(t, look::ROW_ON, false)).sum::<f32>() + between;
    let mut x = (p.full_w() - all) * 0.5;
    for (key, text) in ways {
        let kw = look::press(p, *key, x, cy);
        x += kw + after_key;
        look::outlined(p, text, x, cy + look::ROW.size * 0.36, look::ROW_ON, look::PAPER);
        x += p.measure(text, look::ROW_ON, false) + between;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_goes_behind_the_camera_is_cut_before_it() {
        // At the origin, looking along +y.
        let cam = CameraPose {
            matrix: [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
            fov_degrees: 90.0,
            aspect: 2.0,
        };
        let eye = Eye { cam: &cam, w: 2_000.0, h: 1_000.0 };
        let (a, b) = eye.line([0.0, 10.0, 0.0], [0.0, 10.0, 5.0]).unwrap();
        assert_eq!((a, b), ([1_000.0, 500.0], [1_000.0, 250.0]));
        let (_, b) = eye.line([0.0, 10.0, -1.0], [0.0, -10.0, -1.0]).unwrap();
        assert!(b[1] > 1_000.0, "down and under: {b:?}");
        assert!(eye.line([0.0, -1.0, 0.0], [0.0, -5.0, 0.0]).is_none());
        let floor = [[-5.0, -5.0, -1.0], [5.0, -5.0, -1.0], [5.0, 5.0, -1.0], [-5.0, 5.0, -1.0]];
        let shape = eye.shape(&floor);
        assert!(shape.len() == 4 && shape.iter().all(|c| c[1] >= 600.0 - 0.1), "{shape:?}");
        let (l, r) = row(&shape, 800.0).unwrap();
        assert!(l < 1_000.0 && r > 1_000.0 && row(&shape, 400.0).is_none());
    }
}
