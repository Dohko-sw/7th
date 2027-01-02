//! The plan of an interior. Lengths are whole centimetres from the plan's middle, x to the east, y
//! to the north, z up from the floor; angles are degrees, turning to the left.
//!
//! [`Plan`]'s own lists are its ground floor; [`Plan::above`] has the storeys over it, from the
//! lowest, each with heights from its own floor. [`Plan::storey`] gives any of them as a plan of one
//! floor and [`Plan::put`] takes it back, so what works on one floor works on each. A plan of one
//! floor is written as it was before there were storeys.

use serde::{Deserialize, Serialize};

use crate::hollow::{self, Hollow, Layer};
use crate::uses::Use;

pub const MOST_WALLS: usize = 160;
pub const MOST_OPENINGS: usize = 80;
pub const MOST_ROOMS: usize = 40;
pub const MOST_ITEMS: usize = 300;
pub const MOST_LIGHTS: usize = 32;
/// The ground floor among them. The limits above are for all of them together.
pub const MOST_STOREYS: usize = 4;
pub const MOST_STAIRS: usize = 8;
/// Cut in ceilings and in floors.
pub const MOST_HOLLOWS: usize = 24;
/// Parts of floors with a finish of their own.
pub const MOST_ZONES: usize = 40;
/// They all open the same storage: this many are for a large base.
pub const MOST_STASHES: usize = 20;
/// From a ceiling to the floor above it.
pub const SLAB: i32 = 25;
/// How wide a flight of stairs is.
pub const FLIGHTS: std::ops::RangeInclusive<i32> = 80..=200;
/// The highest step, and how deep each is.
pub const RISER: i32 = 18;
pub const TREAD: i32 = 26;
/// What a ladder takes of the floor, and of the one above: whoever climbs it has room in it.
pub const LADDER: [i32; 2] = [70, 90];
/// The furthest from the middle anything is.
pub const REACH: i32 = 3_000;
pub const HEIGHTS: std::ops::RangeInclusive<i32> = 220..=600;
pub const THICK: std::ops::RangeInclusive<i32> = 8..=50;
/// The shortest wall.
pub const SHORTEST: f32 = 20.0;
/// How many finishes (colours, wood, tiles) there are, for walls, floors and ceilings alike.
///
/// There were 32 up to 0.9.8.2: such a game does not show a plan that has one of the others.
pub const FINISHES: u8 = 72;
/// The largest plan, as JSON.
pub const MOST_BYTES: usize = 96 << 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// From the floor to the ceiling.
    pub height: i32,
    pub walls: Vec<Wall>,
    pub openings: Vec<Opening>,
    pub rooms: Vec<Room>,
    pub items: Vec<Item>,
    pub lights: Vec<Light>,
    /// Where one arrives, on the floor, and the way they look.
    /// Always on the ground floor.
    pub entry: [i32; 2],
    pub facing: i32,
    /// From the ground floor to the one above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stairs: Vec<Stair>,
    /// Where the storage of the home is opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stashes: Vec<Stash>,
    /// Where the ceiling is higher or lower.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ceilings: Vec<Hollow>,
    /// Where there is no floor: what is left of it is a mezzanine. None in the ground's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voids: Vec<Hollow>,
    /// Where the floor has another finish, without a wall around it. An older game shows the
    /// room's own there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Hollow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub above: Vec<Storey>,
}

/// A floor over the ground's. Its lists are as the plan's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Storey {
    pub height: i32,
    pub walls: Vec<Wall>,
    pub openings: Vec<Opening>,
    pub rooms: Vec<Room>,
    pub items: Vec<Item>,
    pub lights: Vec<Light>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stairs: Vec<Stair>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stashes: Vec<Stash>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ceilings: Vec<Hollow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voids: Vec<Hollow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Hollow>,
}

/// A finish and how much it is turned to the left, in degrees: which way its boards go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Coat {
    pub finish: u8,
    pub turn: i32,
}

/// Furniture that opens the storage as a point does.
pub const CHESTS: [&str; 2] = ["prop_am_tool_topchest_01a", "prop_am_locker_02b"];

/// A point of the floor where one opens the home's storage. What is in it is the home's, not the
/// point's: taking one away loses nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stash {
    pub at: [i32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flight {
    Straight,
    /// Two flights at a right angle, turning to the left, and a square landing.
    Quarter,
    /// Two flights side by side, turning to the left, and a landing as wide as both.
    Half,
}

/// Stairs from a floor to the one above. How long they are comes from how high they go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stair {
    /// The middle of the rectangle they take on the floor ([`Stair::size`]).
    pub at: [i32; 2],
    /// Around z; at 0 the first step is to the south and one goes up to the north.
    pub turn: i32,
    pub flight: Flight,
    /// Of one flight.
    pub wide: i32,
    pub finish: u8,
    /// It is a ladder, whose bottom is to the south and whose top is at the north side: its size is
    /// always [`LADDER`]. A program that does not know of them has the stairs the other words say.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ladder: bool,
}

/// A wall between two points of its middle line. Walls that share a point are joined.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wall {
    pub a: [i32; 2],
    pub b: [i32; 2],
    pub thick: i32,
    /// The finish on the left and on the right, going from `a` to `b`.
    pub left: u8,
    pub right: u8,
    /// How much each is turned.
    #[serde(default, skip_serializing_if = "hollow::is_zero")]
    pub left_turn: i32,
    #[serde(default, skip_serializing_if = "hollow::is_zero")]
    pub right_turn: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hole {
    #[default]
    Door,
    Window,
    /// Nothing in it.
    Arch,
}

/// A hole in a wall and what fills it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    /// Which of the plan's walls.
    pub wall: usize,
    pub kind: Hole,
    pub style: u8,
    /// Its middle, from the wall's `a`.
    pub at: i32,
    pub wide: i32,
    /// From the floor to its bottom.
    pub sill: i32,
    pub high: i32,
    /// The finish of a door itself; [`crate::finish::LEAF`] without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf: Option<u8>,
    /// That of what goes around; [`crate::finish::FRAME`] without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u8>,
    /// How a door between two rooms stands open, one of [`SWINGS`]; without, there is only its
    /// frame. 1 more: hinged at its other end. 2 more: in the other room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swing: Option<u8>,
    /// Such a door is closed when one comes in, and opened by hand. A game from before shows it open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shut: bool,
}

/// The ways a door can open.
pub const SWINGS: u8 = 4;

/// The finishes of the closed room around a point, and what it is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub at: [i32; 2],
    pub floor: u8,
    pub ceiling: u8,
    #[serde(default, skip_serializing_if = "hollow::is_zero")]
    pub floor_turn: i32,
    #[serde(default, skip_serializing_if = "hollow::is_zero")]
    pub ceiling_turn: i32,
    #[serde(default, skip_serializing_if = "Use::is_other")]
    pub is: Use,
}

/// One of the game's own objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// The game's 64-bit key of the model, in hexadecimal in JSON: a page's numbers are too small.
    #[serde(with = "key")]
    pub model: u64,
    pub at: [i32; 3],
    /// Around z.
    pub turn: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Light {
    pub at: [i32; 3],
    pub colour: [u8; 3],
    /// From 1 to 100.
    pub power: u8,
    /// How far it goes.
    pub reach: i32,
}

pub(crate) mod key {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(k: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{k:016x}"))
    }

    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<u64, D::Error> {
        let s = String::deserialize(d)?;
        let hex = !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_hexdigit());
        hex.then(|| u64::from_str_radix(&s, 16).ok()).flatten().ok_or_else(|| serde::de::Error::custom("not a model's key"))
    }
}

impl Stair {
    /// How many steps there are to go up so much, the floor above being the last one.
    pub fn steps(rise: i32) -> i32 {
        (rise + RISER - 1) / RISER
    }

    /// The rectangle it takes on the floor before it is turned, x then y: a hole of the same size is
    /// left in the floor above. With two flights, the first has the steps left over.
    pub fn size(&self, rise: i32) -> [i32; 2] {
        if self.ladder {
            return LADDER;
        }
        let n = Stair::steps(rise);
        let (first, second) = (n - n / 2, n / 2);
        match self.flight {
            Flight::Straight => [self.wide, n * TREAD],
            Flight::Quarter => [self.wide + second * TREAD, self.wide + first * TREAD],
            Flight::Half => [2 * self.wide + 10, self.wide + first * TREAD],
        }
    }

    /// The corners of that rectangle in the plan, to the left from the one at the south west.
    pub fn corners(&self, rise: i32) -> [[f64; 2]; 4] {
        let [w, l] = self.size(rise).map(|v| f64::from(v) * 0.5);
        let (s, c) = f64::from(self.turn).to_radians().sin_cos();
        let at = self.at.map(f64::from);
        [[-w, -l], [w, -l], [w, l], [-w, l]].map(|[x, y]| [at[0] + x * c - y * s, at[1] + x * s + y * c])
    }
}

impl Storey {
    /// As a plan of one floor.
    fn plan(&self, entry: [i32; 2], facing: i32) -> Plan {
        let s = self.clone();
        Plan {
            height: s.height,
            walls: s.walls,
            openings: s.openings,
            rooms: s.rooms,
            items: s.items,
            lights: s.lights,
            entry,
            facing,
            stairs: s.stairs,
            stashes: s.stashes,
            ceilings: s.ceilings,
            voids: s.voids,
            zones: s.zones,
            above: Vec::new(),
        }
    }
}

impl From<Plan> for Storey {
    fn from(p: Plan) -> Storey {
        Storey { height: p.height, walls: p.walls, openings: p.openings, rooms: p.rooms, items: p.items, lights: p.lights, stairs: p.stairs, stashes: p.stashes, ceilings: p.ceilings, voids: p.voids, zones: p.zones }
    }
}

impl Default for Plan {
    /// The square one starts from: 8 m by 8 m, a door to the south, a light in the middle.
    fn default() -> Plan {
        let c = [[-400, -400], [400, -400], [400, 400], [-400, 400]];
        let wall = |i: usize| Wall { a: c[i], b: c[(i + 1) % 4], thick: 15, left: 0, right: 0, ..Wall::default() };
        Plan {
            height: 280,
            walls: (0..4).map(wall).collect(),
            openings: vec![Opening { wall: 0, kind: Hole::Door, style: 0, at: 400, wide: 100, sill: 0, high: 210, ..Opening::default() }],
            rooms: vec![Room { at: [0, 0], floor: 18, ceiling: 0, ..Room::default() }],
            items: Vec::new(),
            lights: vec![Light { at: [0, 0, 250], colour: [255, 236, 210], power: 50, reach: 900 }],
            entry: [0, -280],
            facing: 0,
            stairs: Vec::new(),
            stashes: Vec::new(),
            ceilings: Vec::new(),
            voids: Vec::new(),
            zones: Vec::new(),
            above: Vec::new(),
        }
    }
}

impl Wall {
    pub fn length(&self) -> f32 {
        ((self.b[0] - self.a[0]) as f32).hypot((self.b[1] - self.a[1]) as f32)
    }

    /// What its left side wears, or its right one.
    pub fn coat(&self, left: bool) -> Coat {
        if left { Coat { finish: self.left, turn: self.left_turn } } else { Coat { finish: self.right, turn: self.right_turn } }
    }

    pub fn wear(&mut self, left: bool, c: Coat) {
        *(if left { &mut self.left } else { &mut self.right }) = c.finish;
        *(if left { &mut self.left_turn } else { &mut self.right_turn }) = c.turn;
    }
}

impl Plan {
    /// How many floors it has, the ground's among them.
    pub fn storeys(&self) -> usize {
        1 + self.above.len()
    }

    /// How high a storey's floor is over the ground's; past the last, that of one more.
    pub fn base(&self, storey: usize) -> i32 {
        let heights = std::iter::once(self.height).chain(self.above.iter().map(|s| s.height));
        heights.take(storey).map(|h| h + SLAB).sum()
    }

    /// Where its storage is opened, from its middle, in metres: the points, and the furniture that
    /// serves as one ([`CHESTS`]).
    pub fn storages(&self) -> Vec<[f32; 3]> {
        let keys = CHESTS.map(crate::catalogue::key);
        let m = |cm: i32| cm as f32 / 100.0;
        let storeys = std::iter::once((&self.stashes, &self.items)).chain(self.above.iter().map(|s| (&s.stashes, &s.items)));
        let all = storeys.enumerate().flat_map(|(n, (points, items))| {
            let up = m(self.base(n));
            let furniture = items.iter().filter(|i| keys.contains(&i.model)).map(move |i| [m(i.at[0]), m(i.at[1]), up + m(i.at[2])]);
            points.iter().map(move |s| [m(s.at[0]), m(s.at[1]), up]).chain(furniture).collect::<Vec<_>>()
        });
        all.collect()
    }

    /// One storey as a plan of one floor, 0 the ground's. The entry stays the ground floor's.
    pub fn storey(&self, storey: usize) -> Option<Plan> {
        match storey {
            0 => Some(Plan { above: Vec::new(), ..self.clone() }),
            n => self.above.get(n - 1).map(|s| s.plan(self.entry, self.facing)),
        }
    }

    /// Puts back a storey that [`Plan::storey`] gave; one past the last is a new one. The entry is
    /// taken from the ground floor only.
    pub fn put(&mut self, storey: usize, floor: Plan) {
        match storey {
            0 => *self = Plan { above: std::mem::take(&mut self.above), ..floor },
            n if n - 1 < self.above.len() => self.above[n - 1] = floor.into(),
            _ => self.above.push(floor.into()),
        }
    }

    /// What is drawn on its floor, or in its ceiling.
    pub fn hollows(&self, layer: Layer) -> &Vec<Hollow> {
        match layer {
            Layer::Ceiling => &self.ceilings,
            Layer::Void => &self.voids,
            Layer::Zone => &self.zones,
        }
    }

    pub fn hollows_mut(&mut self, layer: Layer) -> &mut Vec<Hollow> {
        match layer {
            Layer::Ceiling => &mut self.ceilings,
            Layer::Void => &mut self.voids,
            Layer::Zone => &mut self.zones,
        }
    }

    /// The ceiling over a point of its floor.
    pub fn ceiling_at(&self, q: [f64; 2]) -> i32 {
        self.height + self.ceilings.iter().find(|h| hollow::holds(&h.outline(), q)).map_or(0, |h| h.up)
    }

    /// The highest its ceiling goes.
    pub fn top(&self) -> i32 {
        self.height + self.ceilings.iter().map(|h| h.up.clamp(0, *hollow::RISES.end())).max().unwrap_or(0)
    }

    /// How many storage points there are, on all the storeys.
    pub fn points(&self) -> usize {
        self.stashes.len() + self.above.iter().map(|s| s.stashes.len()).sum::<usize>()
    }

    /// The holes in a storey's floor, one for each stairs that comes up to it.
    pub fn wells(&self, storey: usize) -> Vec<[[f64; 2]; 4]> {
        self.coming(storey).into_iter().map(|w| w.0).collect()
    }

    /// The same with the finish of each of those stairs.
    pub fn coming(&self, storey: usize) -> Vec<([[f64; 2]; 4], u8)> {
        let (height, stairs) = match storey {
            0 => return Vec::new(),
            1 => (self.height, &self.stairs),
            n => match self.above.get(n - 2) {
                Some(s) => (s.height, &s.stairs),
                None => return Vec::new(),
            },
        };
        stairs.iter().map(|s| (s.corners(height + SLAB), s.finish)).collect()
    }

    /// From JSON, and only if it is a plan the game can show.
    pub fn read(json: &[u8]) -> Result<Plan, String> {
        if json.len() > MOST_BYTES {
            return Err("plan trop lourd".into());
        }
        let p: Plan = serde_json::from_slice(json).map_err(|_| "plan illisible".to_string())?;
        p.check().map(|()| p)
    }

    pub fn write(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// Why it cannot be kept or shown, for the person who draws it.
    pub fn check(&self) -> Result<(), String> {
        let all = |own: usize, of: fn(&Storey) -> usize| own + self.above.iter().map(of).sum::<usize>();
        for (n, most, what) in [
            (self.storeys(), MOST_STOREYS, "étages"),
            (all(self.walls.len(), |s| s.walls.len()), MOST_WALLS, "murs"),
            (all(self.openings.len(), |s| s.openings.len()), MOST_OPENINGS, "portes et fenêtres"),
            (all(self.rooms.len(), |s| s.rooms.len()), MOST_ROOMS, "pièces"),
            (all(self.items.len(), |s| s.items.len()), MOST_ITEMS, "meubles"),
            (all(self.lights.len(), |s| s.lights.len()), MOST_LIGHTS, "lumières"),
            (all(self.stairs.len(), |s| s.stairs.len()), MOST_STAIRS, "escaliers"),
            (all(self.ceilings.len() + self.voids.len(), |s| s.ceilings.len() + s.voids.len()), MOST_HOLLOWS, "découpes"),
            (all(self.zones.len(), |s| s.zones.len()), MOST_ZONES, "zones de sol"),
            (self.points(), MOST_STASHES, "points de stockage"),
        ] {
            if n > most {
                return Err(format!("trop de {what} : {most} au plus"));
            }
        }
        self.check_floor()?;
        if !self.voids.is_empty() {
            return Err("il n'y a pas de vide sous le rez-de-chaussée".into());
        }
        // Under another floor there is only its slab to go up into.
        let mut under = std::iter::once(&self.ceilings).chain(self.above.iter().map(|s| &s.ceilings)).take(self.above.len());
        if under.any(|c| c.iter().any(|h| h.up > SLAB - 5)) {
            return Err(format!("sous un étage, un plafond monte de {} cm au plus", SLAB - 5));
        }
        let mut below = &self.stairs;
        for s in &self.above {
            if below.is_empty() {
                return Err("il faut un escalier pour monter à l'étage".into());
            }
            s.plan(self.entry, self.facing).check_floor()?;
            below = &s.stairs;
        }
        Ok(())
    }

    /// [`Plan::check`] for its own lists alone.
    fn check_floor(&self) -> Result<(), String> {
        let err = |s: &str| Err(s.to_string());
        if self.walls.len() < 3 {
            return err("il faut au moins trois murs");
        }
        let inside = |v: &[i32]| v.iter().all(|c| (-REACH..=REACH).contains(c));
        let above = |z: i32| (0..=self.top()).contains(&z);
        let turn = |d: i32| (-360..=360).contains(&d);
        if !HEIGHTS.contains(&self.height) {
            return err("hauteur de plafond impossible");
        }
        if !inside(&self.entry) || !turn(self.facing) {
            return err("arrivée hors du logement");
        }
        for w in &self.walls {
            if !inside(&w.a) || !inside(&w.b) || !THICK.contains(&w.thick) || w.length() < SHORTEST {
                return err("un mur est trop court ou trop loin");
            }
            if w.left >= FINISHES || w.right >= FINISHES || !turn(w.left_turn) || !turn(w.right_turn) {
                return err("revêtement inconnu");
            }
        }
        for (i, o) in self.openings.iter().enumerate() {
            let Some(w) = self.walls.get(o.wall) else { return err("une ouverture n'a plus de mur") };
            let sized = (40..=600).contains(&o.wide) && (40..=600).contains(&o.high) && o.sill >= 0;
            // In whole numbers first: nothing below can overflow.
            if !sized || !(0..=2 * 3 * REACH).contains(&o.at) || o.sill > self.height || o.sill + o.high > self.height {
                return err("une ouverture ne tient pas dans son mur");
            }
            let half = o.wide as f32 * 0.5;
            if (o.at as f32) < half || o.at as f32 + half > w.length() + 0.5 {
                return err("une ouverture ne tient pas dans son mur");
            }
            if [o.leaf, o.frame].iter().flatten().any(|f| *f >= FINISHES) {
                return err("revêtement inconnu");
            }
            if o.swing.is_some_and(|s| s >= SWINGS) {
                return err("une porte s'ouvre d'une façon inconnue");
            }
            let meets = |p: &Opening| p.wall == o.wall && (p.at - o.at).abs() * 2 < p.wide + o.wide;
            if self.openings[..i].iter().any(meets) {
                return err("deux ouvertures se chevauchent");
            }
        }
        for r in &self.rooms {
            if !inside(&r.at) || r.floor >= FINISHES || r.ceiling >= FINISHES || !turn(r.floor_turn) || !turn(r.ceiling_turn) {
                return err("revêtement inconnu");
            }
        }
        if self.items.iter().any(|i| !inside(&i.at[..2]) || !above(i.at[2]) || !turn(i.turn) || i.model == 0) {
            return err("un meuble est hors du logement");
        }
        let lit = |l: &Light| inside(&l.at[..2]) && above(l.at[2]) && (1..=100).contains(&l.power) && (50..=3_000).contains(&l.reach);
        if !self.lights.iter().all(lit) {
            return err("une lumière est hors du logement");
        }
        if !self.stashes.iter().all(|s| inside(&s.at)) {
            return err("un point de stockage est hors du logement");
        }
        for h in self.ceilings.iter().chain(&self.voids).chain(&self.zones) {
            h.check()?;
            if h.finish.is_some_and(|f| f >= FINISHES) || !turn(h.turn) {
                return err("revêtement inconnu");
            }
        }
        if self.ceilings.iter().any(|h| !hollow::RISES.contains(&h.up) || self.height + h.up < hollow::HEADROOM) {
            return err("ce plafond est trop haut ou trop bas");
        }
        for s in &self.stairs {
            // In whole numbers first: nothing below can overflow.
            if !inside(&s.at) || !turn(s.turn) || !FLIGHTS.contains(&s.wide) || s.finish >= FINISHES {
                return err("un escalier est hors du logement");
            }
            if s.corners(self.height + SLAB).iter().flatten().any(|c| c.abs() > f64::from(REACH)) {
                return err("un escalier est hors du logement");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_square_is_a_plan_and_comes_back() {
        let mut p = Plan::default();
        p.items.push(Item { model: u64::MAX, at: [100, -50, 0], turn: 90 });
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()));
        assert!(String::from_utf8(p.write()).unwrap().contains(r#""model":"ffffffffffffffff""#));
    }

    fn stair() -> Stair {
        Stair { at: [200, 0], turn: 90, flight: Flight::Half, wide: 90, finish: 5, ladder: false }
    }

    #[test]
    fn a_plan_of_one_floor_is_written_as_before_and_an_old_one_is_read() {
        let old = String::from_utf8(Plan::default().write()).unwrap();
        assert!(!old.contains("above") && !old.contains("stairs") && !old.contains("stashes"));
        assert_eq!(Plan::read(old.as_bytes()), Ok(Plan::default()));
    }

    #[test]
    fn storage_points_are_a_list_more_that_an_older_game_leaves_out() {
        let mut p = Plan { stairs: vec![stair()], above: vec![Storey::from(Plan::default())], ..Plan::default() };
        let before = String::from_utf8(p.write()).unwrap();
        (p.stashes, p.above[0].stashes) = (vec![Stash { at: [100, -50] }], vec![Stash { at: [0, 200] }]);
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()));
        assert_eq!(p.storey(1).unwrap().stashes, [Stash { at: [0, 200] }]);
        let now = String::from_utf8(p.write()).unwrap();
        assert_eq!(now.replace(r#","stashes":[{"at":[100,-50]}]"#, "").replace(r#","stashes":[{"at":[0,200]}]"#, ""), before);
        // As they did not know this list, nobody knows the next one: it is not a fault.
        assert_eq!(Plan::read(before.replacen('{', r#"{"later":[{"at":[1,2]}],"#, 1).as_bytes()).unwrap().stairs, p.stairs);
        p.stashes = vec![Stash { at: [0; 2] }; MOST_STASHES];
        assert!(p.check().unwrap_err().contains("stockage"), "the limit is for all the storeys");
        p.stashes = vec![Stash { at: [0, REACH + 1] }];
        assert!(p.check().is_err());
    }

    #[test]
    fn storeys_come_back_and_each_is_a_plan_of_one_floor() {
        let mut p = Plan { stairs: vec![stair()], ..Plan::default() };
        let up = Plan { height: 300, stairs: vec![], openings: vec![], ..Plan::default() };
        p.put(1, up.clone());
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()));
        assert_eq!((p.storeys(), p.base(0), p.base(1), p.base(2)), (2, 0, 305, 630));
        assert_eq!(p.storey(1), Some(up));
        let ground = p.storey(0).unwrap();
        assert!(ground.above.is_empty() && ground.stairs.len() == 1 && p.storey(2).is_none());
        let was = p.clone();
        p.put(0, ground);
        assert_eq!(p, was);
        assert_eq!((p.wells(0).len(), p.wells(1).len(), p.wells(2).len(), p.wells(9).len()), (0, 1, 0, 0));
    }

    #[test]
    fn stairs_take_a_rectangle_that_turns_about_its_middle() {
        let s = Stair { flight: Flight::Straight, turn: 0, ..stair() };
        assert_eq!((Stair::steps(305), s.size(305)), (17, [90, 17 * TREAD]));
        assert_eq!(s.corners(305)[0], [155.0, -221.0]);
        let round = Stair { turn: 90, ..s }.corners(305);
        assert!((round[0][0] - 421.0).abs() < 1e-6 && (round[0][1] + 45.0).abs() < 1e-6, "{round:?}");
    }

    #[test]
    fn who_does_not_know_ladders_reads_stairs_there() {
        let ladder = Stair { ladder: true, flight: Flight::Straight, wide: 80, ..stair() };
        let p = Plan { stairs: vec![ladder], above: vec![Storey::from(Plan::default())], ..Plan::default() };
        assert_eq!(Plan::read(&p.write()), Ok(p.clone()));
        assert_eq!((ladder.size(305), ladder.size(600)), (LADDER, LADDER));
        // An older program drops the word it does not know.
        let old = String::from_utf8(p.write()).unwrap().replace(r#","ladder":true"#, "");
        let read = Plan::read(old.as_bytes()).unwrap();
        assert_eq!(read.stairs, [Stair { ladder: false, ..ladder }]);
        assert!(!String::from_utf8(read.write()).unwrap().contains("ladder"), "and stairs are written as they were");
    }

    #[test]
    fn a_storey_without_stairs_or_too_many_of_anything_is_refused() {
        let up = || Storey::from(Plan::default());
        let mut p = Plan { above: vec![up()], ..Plan::default() };
        assert!(p.check().unwrap_err().contains("escalier"));
        p.stairs = vec![stair()];
        assert_eq!(p.check(), Ok(()));
        p.above.push(up());
        assert!(p.check().is_err(), "none from the first to the second");
        p.above[0].stairs = vec![stair()];
        assert_eq!(p.check(), Ok(()));
        p.above[1].items = vec![Item { model: 5, at: [0; 3], turn: 0 }; MOST_ITEMS];
        assert_eq!(p.check(), Ok(()));
        p.items.push(Item { model: 5, at: [0; 3], turn: 0 });
        assert!(p.check().is_err(), "the limits are for all of it");
        p.items.clear();
        p.above[1].height = 10;
        assert!(p.check().is_err());
        p.above = vec![Storey { stairs: vec![stair()], ..up() }; MOST_STOREYS];
        assert!(p.check().is_err());
        for bad in [Stair { at: [REACH, 0], ..stair() }, Stair { at: [i32::MIN; 2], ..stair() }, Stair { wide: 10, ..stair() }] {
            assert!(Plan { stairs: vec![bad], ..Plan::default() }.check().is_err());
        }
    }

    #[test]
    fn what_cannot_be_shown_is_refused() {
        type Spoil = fn(&mut Plan);
        let bad: &[Spoil] = &[
            |p| p.walls.truncate(2),
            |p| p.walls[0].a = p.walls[0].b,
            |p| p.walls[1].b[0] = i32::MAX,
            |p| p.walls[1].left = FINISHES,
            |p| p.height = 100,
            |p| p.openings[0].wall = 9,
            |p| p.openings[0].at = 20,
            |p| p.openings[0].at = i32::MAX,
            |p| p.openings[0].sill = i32::MAX,
            |p| p.openings[0].high = 400,
            |p| p.openings.push(p.openings[0]),
            |p| p.entry[1] = i32::MIN,
            |p| p.items = vec![Item { model: 5, at: [0, 0, 900], turn: 0 }],
            |p| p.items = vec![Item { model: 5, at: [0; 3], turn: 0 }; MOST_ITEMS + 1],
            |p| p.lights[0].power = 0,
        ];
        for (i, spoil) in bad.iter().enumerate() {
            let mut p = Plan::default();
            spoil(&mut p);
            assert!(Plan::read(&p.write()).is_err(), "{i}");
        }
        assert!(Plan::read(b"{}").is_err() && Plan::read(&vec![b' '; MOST_BYTES + 1]).is_err());
    }
}
