//! What furniture of ours is put together from: faces of three or four corners, each of one
//! [`super::paint`] cell, and the boxes one bumps into. Centimetres, around the point the object is
//! placed by; x to its left side seen from the front, y to its back, z up.

use super::paint::Mat;

pub type P3 = [f64; 3];

/// How much lower the edges of a leaf are than its middle, in parts of its width.
const FOLD: f64 = 0.14;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub mat: Mat,
    /// The fourth is the third again for a triangle.
    pub at: [P3; 4],
    /// For each corner, for the light: round things look round.
    pub normal: [P3; 4],
}

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub faces: Vec<Face>,
    /// Lowest and highest corner.
    pub boxes: Vec<[P3; 2]>,
}

/// The sides of a box: [`Mesh::cube_but`] leaves some out.
pub const WEST: u8 = 1;
pub const EAST: u8 = 2;
pub const SOUTH: u8 = 4;
pub const NORTH: u8 = 8;
pub const UNDER: u8 = 16;
pub const OVER: u8 = 32;

/// One ring of a [`Mesh::rings`]: half its width and depth, its height, and its middle.
#[derive(Debug, Clone, Copy)]
pub struct Ring {
    pub half: [f64; 2],
    pub z: f64,
    pub at: [f64; 2],
}

pub fn ring(x: f64, y: f64, z: f64) -> Ring {
    Ring { half: [x, y], z, at: [0.0; 2] }
}

impl Ring {
    pub fn by(self, x: f64, y: f64) -> Ring {
        Ring { at: [x, y], ..self }
    }
}

pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn times(a: P3, by: f64) -> P3 {
    a.map(|v| v * by)
}

pub fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn unit(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l < 1e-9 { [0.0, 0.0, 1.0] } else { times(a, 1.0 / l) }
}

impl Face {
    /// Turns to its left, for who has its normal towards them.
    pub fn way(&self) -> P3 {
        let [a, b, c, d] = self.at;
        add(cross(sub(b, a), sub(c, a)), cross(sub(c, a), sub(d, a)))
    }

    pub fn is_triangle(&self) -> bool {
        self.at[2] == self.at[3]
    }
}

impl Mesh {
    fn face(&mut self, mat: Mat, at: [P3; 4], normal: [P3; 4]) {
        let mut f = Face { mat, at, normal };
        let way = f.way();
        if dot(way, way) < 1e-4 {
            return;
        }
        if dot(way, normal.into_iter().fold([0.0; 3], add)) < 0.0 {
            // A triangle stays one: its last two are the same.
            let turn = if f.is_triangle() { [1, 0, 2, 2] } else { [3, 2, 1, 0] };
            (f.at, f.normal) = (turn.map(|i| at[i]), turn.map(|i| normal[i]));
        }
        self.faces.push(f);
    }

    /// Flat, its corners one after the other either way.
    pub fn quad(&mut self, mat: Mat, at: [P3; 4], normal: P3) {
        self.face(mat, at, [unit(normal); 4]);
    }

    /// Seen from both sides.
    pub fn sheet(&mut self, mat: Mat, at: [P3; 4]) {
        let n = unit(add(cross(sub(at[1], at[0]), sub(at[2], at[0])), cross(sub(at[2], at[0]), sub(at[3], at[0]))));
        self.face(mat, at, [n; 4]);
        self.face(mat, at, [times(n, -1.0); 4]);
    }

    pub fn cube(&mut self, mat: Mat, low: P3, high: P3) {
        self.cube_but(mat, low, high, 0);
    }

    /// Without the sides nobody sees.
    pub fn cube_but(&mut self, mat: Mat, [x0, y0, z0]: P3, [x1, y1, z1]: P3, but: u8) {
        let sides = [
            (WEST, [[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]], [-1.0, 0.0, 0.0]),
            (EAST, [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]], [1.0, 0.0, 0.0]),
            (SOUTH, [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], [0.0, -1.0, 0.0]),
            (NORTH, [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], [0.0, 1.0, 0.0]),
            (UNDER, [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]], [0.0, 0.0, -1.0]),
            (OVER, [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], [0.0, 0.0, 1.0]),
        ];
        for (side, at, normal) in sides {
            if but & side == 0 {
                self.quad(mat, at, normal);
            }
        }
    }

    /// The inside of a box open on top, or on the sides of `but`.
    pub fn hollow(&mut self, mat: Mat, low: P3, high: P3, but: u8) {
        let from = self.faces.len();
        self.cube_but(mat, low, high, but);
        for f in &mut self.faces[from..] {
            let (at, normal) = (f.at, f.normal);
            (f.at, f.normal) = ([3, 2, 1, 0].map(|i| at[i]), normal.map(|n| times(n, -1.0)));
        }
    }

    /// A box whose edges are cut off and take the light as if round.
    pub fn bevel(&mut self, mat: Mat, low: P3, high: P3, by: f64) {
        let by = by.min((0..3).map(|i| (high[i] - low[i]) * 0.49).fold(f64::MAX, f64::min));
        let axis = |i: usize, s: f64| {
            let mut n = [0.0; 3];
            n[i] = s;
            n
        };
        // The corner of the face along `i` on side `s`, at the signs of the other two.
        let point = |i: usize, sign: [f64; 3]| -> P3 {
            std::array::from_fn(|k| {
                let (edge, pull) = if sign[k] > 0.0 { (high[k], -by) } else { (low[k], by) };
                if k == i { edge } else { edge + pull }
            })
        };
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            for s in [-1.0, 1.0] {
                let at = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| {
                    let mut sign = [0.0; 3];
                    (sign[i], sign[j], sign[k]) = (s, a, b);
                    point(i, sign)
                });
                self.quad(mat, at, axis(i, s));
                // The edge between this face and the one along `j`.
                for t in [-1.0, 1.0] {
                    let sign = |c: f64| {
                        let mut sign = [0.0; 3];
                        (sign[i], sign[j], sign[k]) = (s, t, c);
                        sign
                    };
                    let at = [point(i, sign(-1.0)), point(i, sign(1.0)), point(j, sign(1.0)), point(j, sign(-1.0))];
                    self.face(mat, at, [axis(i, s), axis(i, s), axis(j, t), axis(j, t)]);
                }
            }
        }
        for n in 0..8 {
            let sign = [0, 1, 2].map(|i| if n >> i & 1 == 1 { 1.0 } else { -1.0 });
            let at = [0, 1, 2].map(|i| point(i, sign));
            self.face(mat, [at[0], at[1], at[2], at[2]], [axis(0, sign[0]), axis(1, sign[1]), axis(2, sign[2]), axis(2, sign[2])]);
        }
    }

    /// Rings one over the other, joined: round for `square` 2, nearer to a box above it. Going up
    /// they are seen from outside, going down from inside. A ring of no width closes an end.
    pub fn rings(&mut self, mat: Mat, rings: &[Ring], square: f64, sides: usize) {
        let point = |r: &Ring, i: usize| -> P3 {
            let a = (i as f64 + 0.5) / sides as f64 * std::f64::consts::TAU;
            let (s, c) = a.sin_cos();
            let part = |v: f64| v.signum() * v.abs().powf(2.0 / square);
            [r.at[0] + r.half[0] * part(c), r.at[1] + r.half[1] * part(s), r.z]
        };
        // For each stretch and side, which way it looks.
        let flat = |k: usize, i: usize| {
            let (a, b) = (&rings[k], &rings[k + 1]);
            let (p, q) = (point(a, i), point(a, i + 1));
            let (r, s) = (point(b, i), point(b, i + 1));
            unit(cross(sub(add(q, s), add(p, r)), sub(add(r, s), add(p, q))))
        };
        let round = |k: usize, i: usize, near: Option<usize>| {
            let own = unit(add(flat(k, i + sides - 1), flat(k, i)));
            // An edge sharper than this stays one.
            let other = near.map(|n| unit(add(flat(n, i + sides - 1), flat(n, i)))).filter(|o| dot(*o, own) > 0.7);
            other.map_or(own, |o| unit(add(o, own)))
        };
        for k in 0..rings.len().saturating_sub(1) {
            for i in 0..sides {
                let (below, above) = (k.checked_sub(1), (k + 2 < rings.len()).then_some(k + 1));
                let at = [point(&rings[k], i), point(&rings[k], i + 1), point(&rings[k + 1], i + 1), point(&rings[k + 1], i)];
                let normal = [round(k, i, below), round(k, i + 1, below), round(k, i + 1, above), round(k, i, above)];
                // One end is a point: what is left is a triangle.
                let small = |r: &Ring| r.half[0].abs() + r.half[1].abs() < 1e-6;
                if small(&rings[k + 1]) {
                    self.face(mat, [at[0], at[1], at[2], at[2]], [normal[0], normal[1], normal[2], normal[2]]);
                } else if small(&rings[k]) {
                    self.face(mat, [at[0], at[2], at[3], at[3]], [normal[0], normal[2], normal[3], normal[3]]);
                } else {
                    self.face(mat, at, normal);
                }
            }
        }
    }

    /// A round thing standing at a point: radius and height, from the bottom up.
    pub fn lathe(&mut self, mat: Mat, at: [f64; 2], outline: &[(f64, f64)], sides: usize) {
        let rings: Vec<Ring> = outline.iter().map(|&(r, z)| ring(r, r, z).by(at[0], at[1])).collect();
        self.rings(mat, &rings, 2.0, sides);
    }

    /// A bent rod through points, closed at both ends.
    pub fn rod(&mut self, mat: Mat, points: &[P3], r: f64, sides: usize) {
        let n = points.len();
        let way = |k: usize| unit(sub(points[(k + 1).min(n - 1)], points[k.saturating_sub(1)]));
        let first = way(0);
        let mut side = unit(cross(first, if first[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] }));
        let mut around: Vec<Vec<(P3, P3)>> = Vec::with_capacity(n);
        for (k, p) in points.iter().enumerate() {
            let d = way(k);
            // Carried along, so that it does not twist.
            side = unit(sub(side, times(d, dot(side, d))));
            let other = cross(d, side);
            around.push((0..sides).map(|i| {
                let (s, c) = (i as f64 / sides as f64 * std::f64::consts::TAU).sin_cos();
                let out = add(times(side, c), times(other, s));
                (add(*p, times(out, r)), out)
            }).collect());
        }
        for w in around.windows(2) {
            for i in 0..sides {
                let j = (i + 1) % sides;
                let c = [w[0][i], w[0][j], w[1][j], w[1][i]];
                self.face(mat, c.map(|c| c.0), c.map(|c| c.1));
            }
        }
        for (k, out) in [(0, times(first, -1.0)), (n - 1, way(n - 1))] {
            self.cap(mat, &around[k].iter().map(|c| c.0).collect::<Vec<_>>(), out);
        }
    }

    /// A flat outline without hollows.
    pub fn cap(&mut self, mat: Mat, p: &[P3], normal: P3) {
        let mut i = 1;
        while i + 1 < p.len() {
            let last = (i + 2).min(p.len() - 1);
            self.quad(mat, [p[0], p[i], p[i + 1], p[last]], normal);
            i += 2;
        }
    }

    /// A leaf from a point, `turn` to the left from the front and `up` from level, both in degrees:
    /// it bends down by `bend` degrees over its length, and its middle is a little higher than its
    /// edges. `shape`: how wide it is along it.
    pub fn leaf(&mut self, mat: Mat, from: P3, [turn, up, bend]: [f64; 3], long: f64, wide: f64, shape: &[f64]) {
        let (s, c) = turn.to_radians().sin_cos();
        let (out, side) = ([s, -c, 0.0], [c, s, 0.0]);
        let n = shape.len() - 1;
        let (mut at, mut ways) = (vec![from], Vec::new());
        for k in 0..n {
            let (s, c) = (up - bend * (k as f64 + 0.5) / n as f64).to_radians().sin_cos();
            let way = [out[0] * c, out[1] * c, s];
            ways.push(way);
            at.push(add(at[k], times(way, long / n as f64)));
        }
        let normal = |k: usize| unit(cross(side, unit(add(ways[k.saturating_sub(1)], ways[k.min(n - 1)]))));
        for k in 0..n {
            for half in [-1.0, 1.0] {
                let edge = |k: usize| add(add(at[k], times(side, half * wide * 0.5 * shape[k])), times(normal(k), -FOLD * wide * shape[k]));
                let light = |k: usize| unit(add(normal(k), times(side, half * FOLD * 2.0)));
                let (mut p, mut m) = ([at[k], edge(k), edge(k + 1), at[k + 1]], [light(k), light(k), light(k + 1), light(k + 1)]);
                if shape[k] < 1e-6 {
                    (p, m) = ([p[0], p[2], p[3], p[3]], [m[0], m[2], m[3], m[3]]);
                } else if shape[k + 1] < 1e-6 {
                    (p[2], m[2]) = (p[3], m[3]);
                }
                self.face(mat, p, m);
                self.face(mat, p, m.map(|v| times(v, -1.0)));
            }
        }
    }

    /// One bumps into this box.
    pub fn bump(&mut self, low: P3, high: P3) {
        self.boxes.push([low, high]);
    }

    /// Another one put into this one, turned to the left and moved.
    pub fn with(&mut self, other: &Mesh, at: P3, turn: f64) {
        let (s, c) = turn.to_radians().sin_cos();
        let spin = |p: P3| [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]];
        self.faces.extend(other.faces.iter().map(|f| Face { mat: f.mat, at: f.at.map(|p| add(spin(p), at)), normal: f.normal.map(spin) }));
    }

    /// Lowest and highest corner of what is seen.
    pub fn bounds(&self) -> [P3; 2] {
        let all = self.faces.iter().flat_map(|f| f.at);
        all.fold([[f64::MAX; 3], [f64::MIN; 3]], |[l, h], p| [[0, 1, 2].map(|i| l[i].min(p[i])), [0, 1, 2].map(|i| h[i].max(p[i]))])
    }
}
