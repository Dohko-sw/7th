//! What the pointer goes through, in centimetres from the plan's middle.

use super::geo::{self, P};
use crate::talk::VOID;

/// `way` is of length 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    pub from: [f64; 3],
    pub way: [f64; 3],
}

impl Ray {
    /// From a point and a direction of the world, in metres.
    pub fn of_world(from: [f32; 3], way: [f32; 3]) -> Option<Ray> {
        let w = way.map(f64::from);
        let l = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
        let ok = from.iter().chain(&way).all(|c| c.is_finite()) && l > 1e-6;
        ok.then(|| Ray { from: plan(from), way: w.map(|c| c / l) })
    }

    /// As it is seen from a floor so much higher.
    pub fn over(self, base: f64) -> Ray {
        Ray { from: [self.from[0], self.from[1], self.from[2] - base], ..self }
    }

    pub fn at(&self, t: f64) -> [f64; 3] {
        [0, 1, 2].map(|i| self.from[i] + self.way[i] * t)
    }

    /// Where it comes on the level `z`, no further than what an interior can be.
    pub fn level(&self, z: f64) -> Option<P> {
        let t = (z - self.from[2]) / self.way[2];
        let q = self.at(t);
        (self.way[2].abs() > 1e-3 && t > 0.0 && q[0].abs() < 1e5 && q[1].abs() < 1e5).then_some([q[0], q[1]])
    }

    /// How high it goes over a point, seen on the upright plane through it that faces the ray.
    pub fn height(&self, q: P) -> Option<f64> {
        let n = [self.way[0], self.way[1]];
        if geo::len(n) < 0.05 {
            return None;
        }
        let n = geo::unit(n);
        let t = geo::dot(geo::sub(q, [self.from[0], self.from[1]]), n) / geo::dot([self.way[0], self.way[1]], n);
        (t > 0.0).then(|| self.at(t)[2])
    }

    /// How far it passes from a point.
    pub fn misses(&self, q: [f64; 3]) -> f64 {
        let d = [0, 1, 2].map(|i| q[i] - self.from[i]);
        let t = (0..3).map(|i| d[i] * self.way[i]).sum::<f64>().max(0.0);
        (0..3).map(|i| (d[i] - self.way[i] * t).powi(2)).sum::<f64>().sqrt()
    }

    /// Where it goes into a box from outside, and by the face across which axis.
    pub fn enters(&self, lo: [f64; 3], hi: [f64; 3]) -> Option<(f64, usize)> {
        let (mut t0, mut t1, mut face) = (0.0, f64::MAX, None);
        for i in 0..3 {
            if self.way[i].abs() < 1e-9 {
                if self.from[i] < lo[i] || self.from[i] > hi[i] {
                    return None;
                }
                continue;
            }
            let (a, b) = ((lo[i] - self.from[i]) / self.way[i], (hi[i] - self.from[i]) / self.way[i]);
            if a.min(b) > t0 {
                (t0, face) = (a.min(b), Some(i));
            }
            t1 = t1.min(a.max(b));
        }
        face.filter(|_| t0 <= t1).map(|f| (t0, f))
    }
}

/// A point of the world in the plan's centimetres, and back.
pub fn plan(q: [f32; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| (q[i] as f64 - VOID[i] as f64) * 100.0)
}

pub fn world(q: [f64; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| (VOID[i] as f64 + q[i] * 0.01) as f32)
}
