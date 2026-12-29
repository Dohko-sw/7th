//! What is drawn over the picture: in the world, in metres, for the client to bring to the screen.

use super::body::Body;
use super::geo::{self, P};
use super::ray::world;

/// What something drawn says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    /// The grid while something is drawn.
    Grid,
    /// Under the pointer.
    Hover,
    /// Selected, and measures.
    Chosen,
    /// An arrow or a ring to take, and the one under the pointer or held.
    Handle,
    Held,
    /// What is being done can be, or not.
    Good,
    Bad,
    /// What will go under the sledgehammer.
    Gone,
}

impl Tint {
    /// Red, green, blue, and how much of it: the online mode's white and blues.
    pub fn rgba(self) -> [u8; 4] {
        match self {
            Tint::Grid => [255, 255, 255, 38],
            Tint::Hover => [249, 249, 249, 210],
            Tint::Chosen => [116, 176, 255, 255],
            Tint::Handle => [61, 139, 255, 235],
            Tint::Held => [255, 255, 255, 255],
            Tint::Good => [116, 176, 255, 230],
            Tint::Bad | Tint::Gone => [255, 92, 86, 235],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub tint: Tint,
    /// In pixels of a 1080-line screen.
    pub wide: f32,
}

/// Flat and convex: a fan of triangles from its first point.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub points: Vec<[f32; 3]>,
    pub tint: Tint,
    /// Of the tint's own, 0 to 1.
    pub strong: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub at: [f32; 3],
    pub text: String,
    pub tint: Tint,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlay {
    /// Drawn first.
    pub fills: Vec<Fill>,
    pub lines: Vec<Line>,
    pub labels: Vec<Label>,
}

impl Overlay {
    /// All of it, drawn for a floor, over the one so much higher.
    pub(super) fn lift(&mut self, base: f64) {
        let up = |q: &mut [f32; 3]| q[2] += (base * 0.01) as f32;
        self.fills.iter_mut().flat_map(|f| &mut f.points).for_each(up);
        self.lines.iter_mut().for_each(|l| (up(&mut l.from), up(&mut l.to)).0);
        self.labels.iter_mut().for_each(|l| up(&mut l.at));
    }

    pub fn line(&mut self, a: [f64; 3], b: [f64; 3], tint: Tint, wide: f32) {
        self.lines.push(Line { from: world(a), to: world(b), tint, wide });
    }

    pub fn fill(&mut self, points: impl IntoIterator<Item = [f64; 3]>, tint: Tint, strong: f32) {
        self.fills.push(Fill { points: points.into_iter().map(world).collect(), tint, strong });
    }

    pub fn ring(&mut self, points: &[[f64; 3]], tint: Tint, wide: f32) {
        for i in 0..points.len() {
            self.line(points[i], points[(i + 1) % points.len()], tint, wide);
        }
    }

    pub fn label(&mut self, at: [f64; 3], text: String, tint: Tint) {
        self.labels.push(Label { at: world(at), text, tint });
    }

    /// The edges of an upright block.
    pub fn block(&mut self, foot: [P; 4], low: f64, high: f64, tint: Tint, wide: f32) {
        let up = |z: f64| foot.map(|c| [c[0], c[1], z]);
        self.ring(&up(low), tint, wide);
        self.ring(&up(high), tint, wide);
        for c in foot {
            self.line([c[0], c[1], low], [c[0], c[1], high], tint, wide);
        }
    }

    pub fn body(&mut self, b: &Body, tint: Tint) {
        self.block(b.corners(), b.bottom(), b.top(), tint, 2.0);
        // Its front.
        let front = geo::turned([0.0, -1.0], b.turn);
        let c = geo::add(b.at, geo::mul(front, b.reach(front)));
        let side = geo::left(front);
        let z = b.bottom() + 1.0;
        let tip = geo::add(c, geo::mul(front, 14.0));
        let foot = [geo::add(c, geo::mul(side, 9.0)), geo::sub(c, geo::mul(side, 9.0))];
        self.fill([[tip[0], tip[1], z], [foot[0][0], foot[0][1], z], [foot[1][0], foot[1][1], z]], tint, 0.9);
    }

    /// An arrow lying flat, `size` long, from `at` on.
    pub fn arrow(&mut self, at: [f64; 3], way: P, size: f64, tint: Tint) {
        let side = geo::left(way);
        let q = |f: f64, s: f64| {
            let c = geo::add([at[0], at[1]], geo::add(geo::mul(way, f * size), geo::mul(side, s * size)));
            [c[0], c[1], at[2]]
        };
        self.shape(q, tint);
    }

    /// An arrow standing up, seen from `eye`.
    pub fn rise(&mut self, at: [f64; 3], eye: [f64; 3], up: f64, size: f64, tint: Tint) {
        let side = geo::left(geo::unit(geo::sub([eye[0], eye[1]], [at[0], at[1]])));
        let q = |f: f64, s: f64| [at[0] + side[0] * s * size, at[1] + side[1] * s * size, at[2] + f * size * up];
        self.shape(q, tint);
    }

    fn shape(&mut self, q: impl Fn(f64, f64) -> [f64; 3], tint: Tint) {
        let shaft = [q(0.0, -0.13), q(0.0, 0.13), q(0.5, 0.13), q(0.5, -0.13)];
        let head = [q(0.45, -0.38), q(1.0, 0.0), q(0.45, 0.38)];
        self.fill(shaft, tint, 1.0);
        self.fill(head, tint, 1.0);
        let edge = [shaft[0], shaft[1], q(0.45, 0.13), head[2], head[1], head[0], q(0.45, -0.13)];
        self.ring(&edge, Tint::Held, 1.5);
    }

    /// A round handle.
    pub fn knob(&mut self, at: [f64; 3], radius: f64, tint: Tint) {
        let points: Vec<_> = (0..12)
            .map(|i| {
                let c = geo::turned([radius, 0.0], i as f64 * 30.0);
                [at[0] + c[0], at[1] + c[1], at[2]]
            })
            .collect();
        self.fill(points.iter().copied(), tint, 1.0);
        self.ring(&points, Tint::Held, 2.0);
    }

    /// The soles of someone who stands there and looks that way.
    pub fn feet(&mut self, at: [f64; 3], way: P, tint: Tint) {
        // Ahead and aside of the middle, for the left one.
        const SOLE: [P; 8] = [[-13.0, 6.0], [-15.0, 10.0], [-11.0, 14.0], [8.0, 16.0], [14.0, 12.0], [14.0, 7.0], [8.0, 5.0], [-9.0, 5.0]];
        let side = geo::left(way);
        for foot in [1.0, -1.0] {
            let q = |c: P| geo::add([at[0], at[1]], geo::add(geo::mul(way, c[0]), geo::mul(side, c[1] * foot)));
            let points = SOLE.map(|c| [q(c)[0], q(c)[1], at[2]]);
            self.fill(points, tint, 0.9);
            self.ring(&points, Tint::Held, 1.5);
        }
    }

    pub fn circle(&mut self, at: [f64; 3], radius: f64, tint: Tint, wide: f32) {
        let points: Vec<_> = (0..32)
            .map(|i| {
                let c = geo::turned([radius, 0.0], i as f64 * 11.25);
                [at[0] + c[0], at[1] + c[1], at[2]]
            })
            .collect();
        self.ring(&points, tint, wide);
    }
}

/// "4,50 m".
pub fn metres(cm: f64) -> String {
    format!("{:.2} m", cm * 0.01).replace('.', ",")
}

/// "105°".
pub fn degrees(d: f64) -> String {
    format!("{}°", d.round())
}

/// "12,3 m²", from square centimetres.
pub fn area(cm2: f64) -> String {
    format!("{:.1} m²", cm2 * 1e-4).replace('.', ",")
}
