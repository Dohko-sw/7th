//! A picture of an object of ours for the shelf of the editor, drawn without the game: what it is
//! made of is known here. Lit as the photos of the game's objects are, on the same grey.

use super::mesh::{Mesh, P3, cross, dot, unit};
use super::paint;

/// What is behind it.
const BACK: [f32; 3] = [44.0, 47.0, 54.0];
/// Drawn so many times larger, for smooth edges.
const FINE: usize = 2;
/// From where one looks at it: to its front, from its left and a little from above.
const FROM: P3 = [-0.62, -1.0, 0.52];
const SUN: P3 = [-0.25, -0.75, 0.9];

/// Three bytes a pixel, rows from the top.
pub fn picture(m: &Mesh, side: usize) -> Vec<u8> {
    static SHEET: std::sync::OnceLock<crate::finish::Picture> = std::sync::OnceLock::new();
    let sheet = SHEET.get_or_init(paint::sheet);
    let n = side * FINE;
    let back = unit(FROM);
    let right = unit(cross([0.0, 0.0, 1.0], back));
    let over = cross(back, right);
    let flat = |p: P3| [dot(p, right), dot(p, over), dot(p, back)];
    let all = m.faces.iter().flat_map(|f| f.at).map(flat);
    let (low, high) = all.fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    let wide = (high[0] - low[0]).max(high[1] - low[1]).max(1.0) * 1.12;
    let scale = n as f64 / wide;
    let middle = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
    let mut depth = vec![f64::MIN; n * n];
    let mut seen = vec![BACK; n * n];
    let sun = unit(SUN);
    for f in &m.faces {
        if dot(f.way(), back) <= 0.0 {
            continue;
        }
        let uv = paint::place(f);
        let at = f.at.map(|p| {
            let q = flat(p);
            [(q[0] - middle[0]) * scale + n as f64 * 0.5, n as f64 * 0.5 - (q[1] - middle[1]) * scale, q[2]]
        });
        for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
            let (p, q, r) = (at[a], at[b], at[c]);
            let area = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let span = |k: usize| {
                let v = [p[k], q[k], r[k]];
                let (l, h) = (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
                (l.floor().max(0.0) as usize)..=(h.ceil().clamp(0.0, n as f64 - 1.0) as usize)
            };
            for y in span(1) {
                for x in span(0) {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let v = ((px - p[0]) * (r[1] - p[1]) - (py - p[1]) * (r[0] - p[0])) / area;
                    let w = ((q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0])) / area;
                    let u = 1.0 - v - w;
                    if u < -1e-6 || v < -1e-6 || w < -1e-6 {
                        continue;
                    }
                    let z = p[2] * u + q[2] * v + r[2] * w;
                    let i = y * n + x;
                    if z <= depth[i] {
                        continue;
                    }
                    depth[i] = z;
                    let mix3 = |g: [P3; 4]| [0, 1, 2].map(|k| g[a][k] * u + g[b][k] * v + g[c][k] * w);
                    let normal = unit(mix3(f.normal));
                    let s = [0, 1].map(|k| (f64::from(uv[a][k]) * u + f64::from(uv[b][k]) * v + f64::from(uv[c][k]) * w) * sheet.side as f64);
                    let t = (s[1] as usize).min(sheet.side - 1) * sheet.side + (s[0] as usize).min(sheet.side - 1);
                    let light = 0.50 + 0.50 * dot(normal, sun).max(0.0) + 0.10 * normal[2].max(0.0);
                    seen[i] = [0, 1, 2].map(|k| (f64::from(sheet.rgba[t * 4 + k]) * light).min(255.0) as f32);
                }
            }
        }
    }
    let mut out = Vec::with_capacity(side * side * 3);
    for y in 0..side {
        for x in 0..side {
            let all = (0..FINE * FINE).map(|i| seen[(y * FINE + i / FINE) * n + x * FINE + i % FINE]);
            let sum = all.fold([0.0; 3], |s: [f32; 3], c| [0, 1, 2].map(|k| s[k] + c[k]));
            out.extend(sum.map(|v| (v / (FINE * FINE) as f32).round() as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_shows_the_object_in_the_middle_of_its_ground() {
        let m = crate::made::mesh(crate::made::FRIDGE).unwrap();
        let p = picture(m, 64);
        assert_eq!(p.len(), 64 * 64 * 3);
        let at = |x: usize, y: usize| [0, 1, 2].map(|k| p[(y * 64 + x) * 3 + k]);
        assert_eq!(at(1, 1), BACK.map(|v| v as u8));
        assert_ne!(at(32, 32), BACK.map(|v| v as u8));
    }
}
