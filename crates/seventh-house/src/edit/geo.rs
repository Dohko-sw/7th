//! Points and lines on the floor, in centimetres.

pub type P = [f64; 2];

pub fn p(i: [i32; 2]) -> P {
    [i[0] as f64, i[1] as f64]
}

/// On whole centimetres. What is out of a number's reach ends at its limit: nothing overflows.
pub fn whole(q: P) -> [i32; 2] {
    [q[0].round() as i32, q[1].round() as i32]
}

pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

pub fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}

pub fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Above 0 when `b` turns left of `a`.
pub fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub fn len(a: P) -> f64 {
    a[0].hypot(a[1])
}

pub fn far(a: P, b: P) -> f64 {
    len(sub(a, b))
}

pub fn unit(a: P) -> P {
    let l = len(a);
    if l < 1e-9 { [1.0, 0.0] } else { mul(a, 1.0 / l) }
}

/// A quarter turn to the left.
pub fn left(a: P) -> P {
    [-a[1], a[0]]
}

/// `a` turned to the left by so many degrees.
pub fn turned(a: P, degrees: f64) -> P {
    let (s, c) = degrees.to_radians().sin_cos();
    [a[0] * c - a[1] * s, a[0] * s + a[1] * c]
}

/// Degrees in -180 (left out) to 180.
pub fn round_turn(degrees: f64) -> f64 {
    let t = degrees.rem_euclid(360.0);
    if t > 180.0 { t - 360.0 } else { t }
}

/// Where `q` falls on the line from `a` to `b`: how far along from `a`, how far left of it.
pub fn along(a: P, b: P, q: P) -> (f64, f64) {
    let u = unit(sub(b, a));
    let d = sub(q, a);
    (dot(d, u), cross(u, d))
}

/// How far `q` is from the segment.
pub fn away(a: P, b: P, q: P) -> f64 {
    let (s, _) = along(a, b, q);
    far(q, add(a, mul(unit(sub(b, a)), s.clamp(0.0, far(a, b)))))
}

/// Where two lines meet, each by a point and a direction; `None` when they run side by side.
pub fn meet(a: P, u: P, b: P, v: P) -> Option<P> {
    let k = cross(u, v);
    if k.abs() < 1e-6 * len(u) * len(v) {
        return None;
    }
    Some(add(a, mul(u, cross(sub(b, a), v) / k)))
}

/// Twice nothing for a line gone out and back; above 0 when the points turn left.
pub fn area(points: &[[i32; 2]]) -> f64 {
    let n = points.len();
    (0..n).map(|i| cross(p(points[i]), p(points[(i + 1) % n]))).sum::<f64>() * 0.5
}

/// A segment gone along twice counts for nothing.
pub fn inside(points: &[[i32; 2]], q: P) -> bool {
    let n = points.len();
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (p(points[i]), p(points[(i + 1) % n]));
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

/// How deep two convex shapes are in one another; 0 or less when they are apart. Their points turn
/// the same way.
pub fn deep(a: &[P], b: &[P]) -> f64 {
    let ways = |s: &[P]| (0..s.len()).map(|i| left(unit(sub(s[(i + 1) % s.len()], s[i])))).collect::<Vec<P>>();
    let span = |s: &[P], n: P| s.iter().map(|q| dot(*q, n)).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)));
    let over = |n: P| {
        let ((a0, a1), (b0, b1)) = (span(a, n), span(b, n));
        (a1 - b0).min(b1 - a0)
    };
    ways(a).into_iter().chain(ways(b)).map(over).fold(f64::MAX, f64::min)
}

/// Whether `q` is in a triangle, by more than `edge` from its sides.
pub fn within(t: [P; 3], q: P, edge: f64) -> bool {
    let turns = cross(sub(t[1], t[0]), sub(t[2], t[0])).signum();
    (0..3).all(|i| {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        far(a, b) > 1e-6 && along(a, b, q).1 * turns > edge
    })
}

/// Nearest multiple of `step`; as it is when there is no step.
pub fn snap(v: f64, step: i32) -> f64 {
    if step <= 1 { v.round() } else { (v / step as f64).round() * step as f64 }
}
