//! The room an object takes: a box around it, turned with it.

use std::collections::HashMap;

use super::geo::{self, P, p};
use super::ray::Ray;
use crate::catalogue::{self, Category, Place};
use crate::made;
use crate::plan::{Item, Light, Stair};

/// An object's box around the point it is placed by, not turned, in centimetres. Its front looks
/// to the south (y below 0), its back stands against walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub min: [i32; 3],
    pub max: [i32; 3],
}

impl Size {
    /// Before the game says better.
    pub fn guess_of(model: u64) -> Size {
        catalogue::find(model).map_or(Size::guess(Place::Floor, [60, 60, 80]), |o| Size::guess(o.place, o.size))
    }

    /// Standing on its point, on the floor or hanging from a wall's.
    fn guess(place: Place, [wide, deep, high]: [i32; 3]) -> Size {
        let (w, d) = (wide / 2, deep / 2);
        match place {
            Place::Floor | Place::Small => Size { min: [-w, -d, 0], max: [w, d, high] },
            Place::Wall => Size { min: [-w, -deep, -high / 2], max: [w, 0, high / 2] },
            Place::Ceiling => Size { min: [-w, -d, -high], max: [w, d, 0] },
        }
    }
}

/// The sizes of the objects: the game's own once the client said them, else the catalogue's guess.
#[derive(Debug, Clone, Default)]
pub struct Sizes(HashMap<u64, Size>);

impl Sizes {
    pub fn learn(&mut self, model: u64, size: Size) {
        if (0..3).all(|i| size.min[i] < size.max[i] && size.min[i] > -5_000 && size.max[i] < 5_000) {
            self.0.insert(model, size);
        }
    }

    pub fn knows(&self, model: u64) -> bool {
        // Of ours, the catalogue's is no guess.
        self.0.contains_key(&model) || made::is_ours(model)
    }

    pub fn of(&self, model: u64) -> Size {
        self.0.get(&model).copied().unwrap_or_else(|| Size::guess_of(model))
    }

    pub fn body(&self, item: &Item) -> Body {
        Body { at: p([item.at[0], item.at[1]]), z: item.at[2] as f64, turn: item.turn as f64, size: self.of(item.model) }
    }
}

/// Whether the light is the lamp's own: it goes where the lamp goes.
pub fn lights(lamp: &Item, light: &Light) -> bool {
    let near = geo::far(p([lamp.at[0], lamp.at[1]]), p([light.at[0], light.at[1]])) <= 40.0;
    near && (lamp.at[2] - light.at[2]).abs() <= 250 && catalogue::find(lamp.model).is_some_and(|o| o.category == Category::Lighting)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    pub at: P,
    pub z: f64,
    pub turn: f64,
    pub size: Size,
}

impl Body {
    /// The room stairs take on their floor, `rise` up to the next.
    pub fn of_stair(s: &Stair, rise: i32) -> Body {
        let [w, l] = s.size(rise).map(|v| (v + 1) / 2);
        Body { at: p(s.at), z: 0.0, turn: s.turn as f64, size: Size { min: [-w, -l, 0], max: [w, l, rise] } }
    }

    /// Its four corners on the floor, turning left.
    pub fn corners(&self) -> [P; 4] {
        let (a, b) = (self.size.min, self.size.max);
        [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]].map(|c| geo::add(self.at, geo::turned(p(c), self.turn)))
    }

    pub fn bottom(&self) -> f64 {
        self.z + self.size.min[2] as f64
    }

    pub fn top(&self) -> f64 {
        self.z + self.size.max[2] as f64
    }

    /// From its point to the middle of its box.
    fn off(&self) -> P {
        let (a, b) = (self.size.min, self.size.max);
        geo::turned([(a[0] + b[0]) as f64 * 0.5, (a[1] + b[1]) as f64 * 0.5], self.turn)
    }

    pub fn middle(&self) -> P {
        geo::add(self.at, self.off())
    }

    /// Puts it with the middle of its box there: a model's own point can be at its edge.
    pub fn put(&mut self, middle: P) {
        self.at = geo::sub(middle, self.off());
    }

    /// How far it goes from its point in a direction (of length 1).
    pub fn reach(&self, way: P) -> f64 {
        self.corners().iter().map(|c| geo::dot(geo::sub(*c, self.at), way)).fold(f64::MIN, f64::max)
    }

    /// Half of how deep it is along a direction.
    pub fn half_along(&self, way: P) -> f64 {
        (self.reach(way) + self.reach(geo::mul(way, -1.0))) * 0.5
    }

    fn volume(&self) -> f64 {
        (0..3).map(|i| (self.size.max[i] - self.size.min[i]) as f64).product()
    }

    /// Whether it stands in the box of a larger one: before a corner sofa, under a table.
    pub fn stands_in(&self, large: &Body) -> bool {
        let q = geo::turned(geo::sub(self.middle(), large.at), -large.turn);
        let inside = (0..2).all(|i| q[i] > large.size.min[i] as f64 && q[i] < large.size.max[i] as f64);
        inside && self.bottom() < large.top() - 2.0 && self.top() > large.bottom() + 2.0 && self.volume() < large.volume() * 0.7
    }

    /// How far along the ray it is, and whether the ray comes on its top.
    pub fn hit(&self, ray: &Ray) -> Option<(f64, bool)> {
        let from = geo::turned(geo::sub([ray.from[0], ray.from[1]], self.at), -self.turn);
        let way = geo::turned([ray.way[0], ray.way[1]], -self.turn);
        let r = Ray { from: [from[0], from[1], ray.from[2] - self.z], way: [way[0], way[1], ray.way[2]] };
        // Thin things are easier to point at a little larger than they are.
        let grow = |i: usize| ((8 - (self.size.max[i] - self.size.min[i])) as f64 * 0.5).max(0.0);
        let lo = [0, 1, 2].map(|i| self.size.min[i] as f64 - grow(i));
        let hi = [0, 1, 2].map(|i| self.size.max[i] as f64 + grow(i));
        r.enters(lo, hi).map(|(t, face)| (t, face == 2 && r.way[2] < 0.0))
    }
}
