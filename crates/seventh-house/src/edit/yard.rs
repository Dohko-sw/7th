//! What a home has outside, drawn on the ground of the world from above: its grounds, its door, the
//! circle one puts a vehicle away on, the place one comes out at and its parking places. The camera is the editor's,
//! in centimetres from a point of the world; how high the ground is, the client says. The maps of
//! the activities are drawn with it too, with other things to place ([`super::arena`]).

use serde::{Deserialize, Serialize};

use super::camera::{Camera, Pose};
use super::geo::{self, P};
use super::overlay::{Fill, Label, Line, Overlay, Tint};
use super::ray::Ray;
use super::{vk, Mods, Pointer, FAST};
use crate::talk::{self, Leaf, Site, CORNERS, MOST_CHESTS, MOST_DOORS, MOST_FLATS, MOST_SPOTS, NO_SHELL};

/// The circle of the garage, in metres; and where a vehicle comes out or is parked, wide and long.
pub const GARAGE_RING_M: f32 = 2.5;
const PLACE_CM: [f64; 2] = [260.0, 560.0];
/// What a vehicle takes of it: two of these may not meet, unless one is this much over the other.
const VEHICLE_CM: [f64; 2] = [220.0, 500.0];
const LEVEL: f64 = 220.0;
/// A corner's post, and the fence between two.
const POST: f64 = 220.0;
/// How high the post of a door of the world is.
const DOOR_CM: f64 = 200.0;
/// The posts of a gate.
const GATE: f64 = 320.0;
/// Over the ground, for a line to be seen on it.
pub(super) const OVER: f64 = 12.0;
/// What is so near the pointer is taken, in parts of the camera's distance.
const TAKES: f64 = 0.018;
/// Pulled further than this from where it was put, a thing turns to the pointer.
const TURNS: f64 = 90.0;
/// The ground is looked for from this much over where it is thought to be, so as not to find a roof.
const FROM_OVER: f64 = 250.0;
const FOLLOWS_EVERY: f32 = 0.12;
const KEPT: usize = 60;
/// Farther than this the camera does not fly.
const VISITS: f64 = 40_000.0;
/// Along the look to a roof: how far apart it is looked for, and how often at least and at most.
const LOOKS_EVERY: f64 = 200.0;
const LOOKS: (f64, f64) = (8.0, 60.0);
/// What is higher than the look by this is in its way; by the other one, it is a wall.
const IN_THE_WAY: f64 = 10.0;
const WALL: f64 = 60.0;

/// What is being placed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    #[default]
    Zone,
    /// The doors of the world that whoever lives there locks and opens.
    Doors,
    Door,
    Garage,
    Exit,
    /// The parking places.
    Spots,
    /// The flats: which there are. What one has is placed at `Doors`, `Way` and `Chest`, for it.
    Flats,
    /// The way into a flat's own interior.
    Way,
    /// A storage point in the world: a flat's or, for none, everyone's who lives there.
    Chest,
    /// The name, the price, the interior: the page's.
    Sale,
    /// A map's: where each team starts, the money, the ways out, and the page's own.
    Defence,
    Attack,
    /// The other starts: of a third and a fourth team, and of who plays alone.
    More,
    Loot,
    Outs,
    /// The places to hold.
    Points,
    /// A track's: where the cars start, and what they drive through, in its order.
    Start,
    Gates,
    Settings,
    /// Where the deliveries go.
    Drops,
    /// The objects around Jason and Lucia.
    Things,
}

/// Something one places at a step, once or more.
#[derive(Debug)]
pub(super) struct Kind {
    pub step: Step,
    /// Numbered when there may be several.
    pub name: &'static str,
    pub most: usize,
    pub form: Form,
    /// How far its arrow goes, and half its width.
    pub arrow: Option<(f64, f64)>,
    pub turns: bool,
    /// Put down, it looks towards whoever looks at it; else ahead.
    pub towards: bool,
    /// On what is seen under the pointer, a roof too; else on the ground under it.
    pub roofs: bool,
    /// Its name is written in this, else as it is drawn itself.
    pub ink: Option<Tint>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Form {
    Ring(f64),
    /// Wide and long.
    Block([f64; 2]),
    /// So long, and as wide as each says by itself.
    Bar(f64),
    /// As big as the object each is ([`super::things`]).
    Thing,
}

const DOOR: usize = 0;
const GARAGE: usize = 1;
const EXIT: usize = 2;
const SPOTS: usize = 3;
const WAY: usize = 4;
const CHEST: usize = 5;
const BASE: [Kind; 6] = [
    Kind { step: Step::Door, name: "Porte", most: 1, form: Form::Ring(110.0), arrow: Some((190.0, 28.0)), turns: true, towards: true, roofs: false, ink: None },
    Kind { step: Step::Garage, name: "Garage", most: 1, form: Form::Ring(GARAGE_RING_M as f64 * 100.0), arrow: None, turns: true, towards: true, roofs: false, ink: None },
    Kind { step: Step::Exit, name: "Sortie des véhicules", most: 1, form: Form::Block(PLACE_CM), arrow: Some((235.0, 75.0)), turns: true, towards: false, roofs: false, ink: None },
    // A car park may be on a roof.
    Kind { step: Step::Spots, name: "Place", most: MOST_SPOTS, form: Form::Block(PLACE_CM), arrow: Some((235.0, 75.0)), turns: true, towards: false, roofs: true, ink: Some(Tint::Held) },
    Kind { step: Step::Way, name: "Entrée", most: MOST_FLATS, form: Form::Ring(110.0), arrow: Some((190.0, 28.0)), turns: true, towards: true, roofs: true, ink: None },
    Kind { step: Step::Chest, name: "Stockage", most: MOST_FLATS + MOST_CHESTS, form: Form::Ring(60.0), arrow: None, turns: false, towards: true, roofs: true, ink: None },
];

/// What the page asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Do {
    /// For everyone who lives there.
    Step { step: Step },
    /// For this flat alone.
    Of { flat: u8, step: Step },
    /// One flat more, chosen; and one less, with all it has.
    AddFlat,
    DropFlat { flat: u8 },
    /// The interior behind a flat's way in.
    Shell { flat: u8, shell: i64 },
    Undo,
    Redo,
    /// What is chosen, else the last corner or point.
    Delete,
    /// All that this step placed.
    Clear,
    /// Every door of the grounds.
    All,
    /// The thing of this step, in degrees to the left.
    Turn { by: i32 },
    Centre,
    Top { on: bool },
    /// A track comes back to its start, or ends at its last gate.
    Round { on: bool },
    /// The gate picked, in metres more.
    Widen { by: i32 },
    /// To this one of those of the step, from 1.
    See { n: usize },
    /// Each click lays down one more of this object; `None`: a click takes what is there.
    Hold { what: Option<u16> },
    /// The object picked, or in hand, in centimetres.
    Raise { by: i32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub step: Step,
    pub corners: usize,
    /// The grounds are whole: the last corner is joined to the first.
    pub closed: bool,
    /// Of the grounds, in square metres.
    pub area: i64,
    /// Doors of the world on the grounds, and how many of them are picked.
    pub found: usize,
    pub keys: usize,
    pub door: bool,
    pub garage: bool,
    pub exit: bool,
    /// How many parking places.
    pub spots: usize,
    /// How many storage points everyone shares.
    pub chests: usize,
    /// The flat something is placed for; 0: none.
    pub flat: u8,
    pub flats: Vec<FlatView>,
    /// Vehicles would stand in each other: what is drawn in red is to be moved.
    pub crowded: bool,
    pub undo: bool,
    pub redo: bool,
    pub dirty: bool,
    pub top: bool,
    /// Why it cannot be kept as it is.
    pub refused: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlatView {
    pub n: u8,
    pub doors: usize,
    pub way: bool,
    pub shell: i64,
    pub chest: bool,
}

/// A place on the ground and a turn, in centimetres and degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Spot {
    pub(super) at: [f64; 3],
    pub(super) turn: f64,
    /// The flat it is of; 0: none.
    pub(super) flat: u8,
    /// Of a gate; 0: as its kind is.
    pub(super) wide: f64,
    /// The object it is, where it is one.
    pub(super) what: u16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Drawn {
    pub zone: Vec<[f64; 3]>,
    pub closed: bool,
    /// Those of each kind.
    pub spots: Vec<Vec<Spot>>,
    /// The doors that are picked, where they are in the world, and the flat each is of; 0: none.
    doors: Vec<(Leaf, u8)>,
    /// The number of each flat, and its interior.
    flats: Vec<(u8, i64)>,
    /// Of a track: whether it comes back to its start.
    pub(super) round: bool,
}

/// What the pointer has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Held {
    Corner(usize),
    /// One of those of this step, and how far its middle is from where it was taken.
    Spot(usize, [f64; 3]),
    /// Just put there: it turns to the pointer.
    Turning(usize),
    /// The ground itself, taken there.
    Ground(P),
}

pub struct Yard {
    pub camera: Camera,
    /// The point of the world all of it is counted from, in metres.
    origin: [f64; 3],
    /// What there is to place.
    kinds: &'static [Kind],
    /// The doors of the world that were seen so far.
    known: Vec<Leaf>,
    step: Step,
    /// What is placed is for this one; 0: for none.
    flat: u8,
    pub(super) now: Drawn,
    kept: Drawn,
    before: Vec<Drawn>,
    after: Vec<Drawn>,
    pub(super) held: Option<Held>,
    /// As it was when something was taken.
    taken: Option<Drawn>,
    /// A corner, or one of the things of this step.
    pub(super) chosen: Option<usize>,
    pub(super) hover: Option<[f64; 3]>,
    pub(super) last: Pointer,
    follows: f32,
    /// How often something was let go too near another one, and did not stay.
    pub(super) turned_away: u32,
    pub(super) things: super::things::Things,
}

fn flat(q: [f64; 3]) -> P {
    [q[0], q[1]]
}

/// The turn of who goes from one to the other, in degrees.
pub(super) fn turn_of(from: [f64; 3], to: [f64; 3]) -> f64 {
    (from[0] - to[0]).atan2(to[1] - from[1]).to_degrees()
}

/// Why something is refused, as a sentence.
pub(super) fn sentence(why: &str) -> String {
    let mut c = why.chars();
    format!("{}{}.", c.next().map(char::to_uppercase).into_iter().flatten().collect::<String>(), c.as_str())
}

impl Kind {
    /// Whether this is on the one there.
    fn holds(&self, s: &Spot, q: [f64; 3]) -> bool {
        let to = geo::sub(flat(q), flat(s.at));
        match self.form {
            Form::Ring(r) => geo::len(to) <= r,
            Form::Block([w, l]) => {
                let ahead = geo::turned([0.0, 1.0], s.turn);
                geo::dot(to, ahead).abs() <= l * 0.5 && geo::cross(to, ahead).abs() <= w * 0.5
            }
            Form::Bar(l) => {
                let ahead = geo::turned([0.0, 1.0], s.turn);
                geo::dot(to, ahead).abs() <= l * 0.5 && geo::cross(to, ahead).abs() <= s.wide * 0.5
            }
            Form::Thing => false,
        }
    }
}

/// Whether vehicles on these two would stand in each other.
fn meet(a: &Spot, b: &Spot) -> bool {
    let sides = |s: &Spot| {
        let ahead = geo::turned([0.0, 1.0], s.turn);
        [geo::mul(geo::left(ahead), VEHICLE_CM[0] * 0.5), geo::mul(ahead, VEHICLE_CM[1] * 0.5)]
    };
    let (of_a, of_b, to) = (sides(a), sides(b), geo::sub(flat(b.at), flat(a.at)));
    let all = || of_a.iter().chain(&of_b);
    // Apart when seen so along one of their sides.
    let apart = |way: &P| geo::dot(to, *way).abs() >= all().map(|s| geo::dot(*s, *way).abs()).sum::<f64>();
    (a.at[2] - b.at[2]).abs() < LEVEL && !all().any(apart)
}

impl Yard {
    /// Around this place, `[x, y, z, heading]` in the world, with what is there already.
    pub fn new(at: [f32; 4], door: Option<[f32; 4]>, site: &Site) -> Yard {
        let mut places = [door, site.garage, site.exit].map(|p| p.into_iter().collect()).to_vec();
        places.extend([site.spots.clone(), vec![], vec![]]);
        let mut y = Yard::with(at, &BASE, &site.zone, places);
        y.now.doors = site.doors.iter().map(|d| (*d, site.flat_of(d.id).unwrap_or(0))).collect();
        y.now.flats = site.flats.iter().map(|f| (f.n, f.shell)).collect();
        let level = |c: [f32; 3]| [c[0], c[1], c[2], 0.0];
        let ways = site.flats.iter().filter_map(|f| Some((WAY, f.way?, f.n)));
        let chests = site.flats.iter().filter_map(|f| Some((CHEST, level(f.chest?), f.n)));
        for (kind, p, flat) in ways.chain(chests).chain(site.chests.iter().map(|c| (CHEST, level(*c), 0))) {
            let s = Spot { at: y.of_world([p[0], p[1], p[2]]), turn: f64::from(p[3]).to_degrees(), flat, wide: 0.0, what: 0 };
            y.now.spots[kind].push(s);
        }
        y.know(&site.doors);
        y.is_kept();
        y
    }

    /// The places of each kind are in the kinds' order.
    pub(super) fn with(at: [f32; 4], kinds: &'static [Kind], zone: &[[f32; 3]], places: Vec<Vec<[f32; 4]>>) -> Yard {
        let origin = [0, 1, 2].map(|k| f64::from(at[k]));
        let mut y = Yard {
            camera: Camera::outside(f64::from(at[3]).to_degrees()),
            origin,
            kinds,
            known: vec![],
            step: Step::Zone,
            flat: 0,
            now: Drawn::default(),
            kept: Drawn::default(),
            before: vec![],
            after: vec![],
            held: None,
            taken: None,
            chosen: None,
            hover: None,
            last: Pointer::default(),
            follows: 0.0,
            turned_away: 0,
            things: Default::default(),
        };
        let spot = |p: [f32; 4]| Spot { at: y.of_world([p[0], p[1], p[2]]), turn: f64::from(p[3]).to_degrees(), flat: 0, wide: 0.0, what: 0 };
        y.now = Drawn {
            zone: zone.iter().map(|c| y.of_world(*c)).collect(),
            closed: !zone.is_empty(),
            spots: places.into_iter().map(|all| all.into_iter().map(spot).collect()).collect(),
            ..Drawn::default()
        };
        y.kept = y.now.clone();
        y
    }

    pub(super) fn of_world(&self, q: [f32; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| (f64::from(q[k]) - self.origin[k]) * 100.0)
    }

    pub(super) fn world(&self, q: [f64; 3]) -> [f32; 3] {
        [0, 1, 2].map(|k| (self.origin[k] + q[k] * 0.01) as f32)
    }

    fn place(&self, s: Spot) -> [f32; 4] {
        let [x, y, z] = self.world(s.at);
        [x, y, z, geo::round_turn(s.turn).to_radians() as f32]
    }

    pub fn pose(&self) -> Pose {
        Pose { at: self.world(self.camera.eye()), ..self.camera.pose() }
    }

    /// The point looked at: the world has to be there around it.
    pub fn looked_at(&self) -> [f32; 3] {
        self.world(self.camera.looked_at())
    }

    pub fn step_now(&self) -> Step {
        self.step
    }

    /// The places of a kind, in the world.
    pub(super) fn places(&self, kind: usize) -> Vec<[f32; 4]> {
        self.now.spots[kind].iter().map(|s| self.place(*s)).collect()
    }

    /// The corners of the grounds in the world, once they are whole.
    pub(super) fn zone(&self) -> Vec<[f32; 3]> {
        if self.now.closed { self.now.zone.iter().map(|c| self.world(*c)).collect() } else { vec![] }
    }

    pub fn door(&self) -> Option<[f32; 4]> {
        self.places(DOOR).pop()
    }

    /// Where it is in the world: its door or, for a house one walks into, the middle of its grounds.
    pub fn stands(&self) -> Option<[f32; 4]> {
        self.door().or_else(|| {
            let zone = self.zone();
            let middle = |k: usize| zone.iter().map(|c| c[k]).sum::<f32>() / zone.len() as f32;
            (!zone.is_empty()).then(|| [middle(0), middle(1), middle(2), 0.0])
        })
    }

    pub fn site(&self) -> Site {
        let mut site = Site {
            zone: self.zone(),
            garage: self.places(GARAGE).pop(),
            exit: self.places(EXIT).pop(),
            spots: self.places(SPOTS),
            walk_in: self.door().is_none(),
            ..Site::default()
        };
        // The grounds may have changed since they were picked.
        let doors: Vec<(Leaf, u8)> = self.now.doors.iter().filter(|d| site.has_door(d.0.at)).copied().collect();
        site.doors = doors.iter().map(|d| d.0).collect();
        let chest = |s: &Spot| self.world(s.at);
        site.chests = self.now.spots[CHEST].iter().filter(|s| s.flat == 0).map(chest).collect();
        let flat = |&(n, shell): &(u8, i64)| {
            let way = self.of_flat(WAY, n).map(|s| self.place(s));
            talk::Flat {
                n,
                doors: doors.iter().filter(|d| d.1 == n).map(|d| d.0.id).collect(),
                shell: if way.is_some() { shell } else { NO_SHELL },
                way,
                chest: self.of_flat(CHEST, n).map(|s| chest(&s)),
            }
        };
        site.flats = self.now.flats.iter().map(flat).collect();
        site
    }

    /// The only one of a kind a flat has.
    fn of_flat(&self, kind: usize, n: u8) -> Option<Spot> {
        self.now.spots[kind].iter().find(|s| s.flat == n).copied()
    }

    /// Whether the things of this kind are each of a flat, or of none.
    fn is_shared(&self, kind: usize) -> bool {
        matches!(self.kinds[kind].step, Step::Way | Step::Chest)
    }

    /// Whether this one is for what is being placed: those of the other flats stay as they are.
    fn is_of_step(&self, kind: usize, s: &Spot) -> bool {
        !self.is_shared(kind) || s.flat == self.flat
    }

    /// Doors of the world that are loaded, whether on the grounds or not.
    pub fn know(&mut self, doors: &[Leaf]) {
        for d in doors {
            if !self.known.iter().any(|k| k.id == d.id) {
                self.known.push(*d);
            }
        }
    }

    /// Those on the grounds, and whether each is picked, for which flat.
    fn doors(&self) -> Vec<(Leaf, Option<u8>)> {
        let site = Site { zone: self.zone(), ..Site::default() };
        let picked = |d: &Leaf| self.now.doors.iter().find(|p| p.0.id == d.id).map(|p| p.1);
        self.known.iter().filter(|d| site.has_door(d.at)).map(|d| (*d, picked(d))).collect()
    }

    /// The one the pointer is on.
    fn door_under(&self, ray: Ray) -> Option<Leaf> {
        let wide = (self.camera.distance() * TAKES * 1.4).max(50.0);
        let off = |d: &Leaf| {
            let foot = self.of_world(d.at);
            let from = |h: f64| {
                let to = [foot[0] - ray.from[0], foot[1] - ray.from[1], foot[2] + h - ray.from[2]];
                let long: f64 = (0..3).map(|k| ray.way[k] * ray.way[k]).sum();
                let t = (0..3).map(|k| to[k] * ray.way[k]).sum::<f64>() / long;
                (0..3).map(|k| (to[k] - ray.way[k] * t).powi(2)).sum::<f64>().sqrt()
            };
            (0..=4).map(|i| from(f64::from(i) * DOOR_CM * 0.25)).fold(f64::INFINITY, f64::min)
        };
        let all = self.doors().into_iter().map(|(d, _)| (off(&d), d)).filter(|(far, _)| *far <= wide);
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, d)| d)
    }

    pub(super) fn not_closed(&self) -> Option<String> {
        (!self.now.closed && !self.now.zone.is_empty()).then(|| "La zone n'est pas fermée : clique sur son premier point.".into())
    }

    /// Whether a vehicle there, of this kind and number, would stand in another one.
    fn is_crowded(&self, kind: usize, i: Option<usize>, s: &Spot) -> bool {
        if self.kinds[kind].step == Step::Drops {
            return self.is_too_near(i, s);
        }
        let block = |k: usize| matches!(self.kinds[k].form, Form::Block(_));
        let others = (0..self.kinds.len()).filter(|k| block(*k)).flat_map(|k| self.now.spots[k].iter().enumerate().map(move |(j, o)| ((k, Some(j)), o)));
        block(kind) && others.into_iter().any(|(is, o)| is != (kind, i) && meet(s, o))
    }

    fn crowded(&self) -> bool {
        self.now.spots[SPOTS].iter().enumerate().any(|(i, s)| self.is_crowded(SPOTS, Some(i), s))
    }

    /// Why it cannot be kept as it is.
    pub fn refused(&self) -> Option<String> {
        if self.crowded() {
            return Some("Deux véhicules se toucheraient : écarte ce qui est en rouge.".into());
        }
        if let Some(why) = self.not_closed() {
            return Some(why);
        }
        let Some(at) = self.stands() else { return Some("Il manque l'entrée, ou la zone autour de la maison.".into()) };
        self.site().check(at).err().map(|why| sentence(&why))
    }

    /// Of the grounds, in square metres.
    pub(super) fn area(&self) -> i64 {
        let z = &self.now.zone;
        let twice: f64 = (0..z.len()).map(|i| geo::cross(flat(z[i]), flat(z[(i + 1) % z.len()]))).sum();
        if self.now.closed { (twice.abs() * 0.5 / 10_000.0).round() as i64 } else { 0 }
    }

    pub(super) fn may_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub(super) fn may_redo(&self) -> bool {
        !self.after.is_empty()
    }

    pub(super) fn is_dirty(&self) -> bool {
        self.now != self.kept
    }

    pub fn view(&self) -> View {
        let has = |kind: usize| !self.now.spots[kind].is_empty();
        let doors = self.doors();
        View {
            found: doors.len(),
            keys: doors.iter().filter(|d| d.1.is_some()).count(),
            step: self.step,
            corners: self.now.zone.len(),
            closed: self.now.closed,
            area: self.area(),
            door: has(DOOR),
            garage: has(GARAGE),
            exit: has(EXIT),
            spots: self.now.spots[SPOTS].len(),
            chests: self.now.spots[CHEST].iter().filter(|s| s.flat == 0).count(),
            flat: self.flat,
            flats: self.now.flats.iter().map(|&(n, shell)| FlatView {
                n,
                doors: doors.iter().filter(|d| d.1 == Some(n)).count(),
                way: self.of_flat(WAY, n).is_some(),
                shell,
                chest: self.of_flat(CHEST, n).is_some(),
            }).collect(),
            crowded: self.crowded(),
            undo: self.may_undo(),
            redo: self.may_redo(),
            dirty: self.is_dirty(),
            top: self.camera.is_top(),
            refused: self.refused(),
        }
    }

    // ---- what the player does ------------------------------------------------------------------

    /// The kind this step places.
    fn kind(&self) -> Option<usize> {
        self.kinds.iter().position(|k| k.step == self.step)
    }

    pub(super) fn has_step(&self, step: Step) -> bool {
        self.kinds.iter().any(|k| k.step == step)
    }

    /// The one chosen, if there is one.
    pub(super) fn chosen_now(&self) -> Option<usize> {
        let k = self.kind()?;
        self.chosen.filter(|i| *i < self.now.spots[k].len())
    }

    /// The one chosen at this step, if it is the one being placed.
    pub(super) fn picked_of(&self, step: Step) -> Option<usize> {
        if self.step == step { self.picked() } else { None }
    }

    /// The one a command is for: the one chosen, else the last.
    fn picked(&self) -> Option<usize> {
        let Some(k) = self.kind() else {
            let n = self.now.zone.len();
            return self.chosen.filter(|i| *i < n).or(n.checked_sub(1));
        };
        let all = &self.now.spots[k];
        self.chosen.filter(|i| *i < all.len()).or_else(|| all.iter().rposition(|s| self.is_of_step(k, s)))
    }

    fn held_spot(&mut self, i: usize) -> Option<&mut Spot> {
        let kind = self.kind()?;
        self.now.spots[kind].get_mut(i)
    }

    pub(super) fn change(&mut self, f: impl FnOnce(&mut Drawn)) {
        let was = self.now.clone();
        f(&mut self.now);
        self.changed(was);
    }

    fn changed(&mut self, was: Drawn) {
        if was != self.now {
            self.before.push(was);
            if self.before.len() > KEPT {
                self.before.remove(0);
            }
            self.after.clear();
        }
    }

    pub fn command(&mut self, what: Do) {
        self.let_go();
        let kind = self.kind();
        let step = self.step;
        let picked = self.picked();
        let own = self.flat;
        let shared = kind.is_some_and(|k| self.is_shared(k));
        match what {
            Do::Step { step } => (self.step, self.chosen, self.flat) = (step, None, 0),
            Do::Of { flat, step } => {
                if self.now.flats.iter().any(|f| f.0 == flat) {
                    (self.step, self.chosen, self.flat) = (step, None, flat);
                }
            }
            Do::AddFlat => {
                let free = (1..=u8::MAX).find(|n| !self.now.flats.iter().any(|f| f.0 == *n));
                if let Some(n) = free.filter(|_| self.now.flats.len() < MOST_FLATS) {
                    self.change(|d| {
                        d.flats.push((n, NO_SHELL));
                        d.flats.sort_unstable();
                    });
                    // Its doors first, where there are some.
                    let step = if self.doors().is_empty() { Step::Flats } else { Step::Doors };
                    (self.step, self.chosen, self.flat) = (step, None, n);
                }
            }
            Do::DropFlat { flat } => {
                self.change(|d| {
                    d.flats.retain(|f| f.0 != flat);
                    d.doors.retain(|p| p.1 != flat || flat == 0);
                    d.spots.iter_mut().for_each(|all| all.retain(|s| s.flat != flat || flat == 0));
                });
                (self.step, self.chosen, self.flat) = (Step::Flats, None, 0);
            }
            Do::Shell { flat, shell } => self.change(|d| {
                if let Some(f) = d.flats.iter_mut().find(|f| f.0 == flat) {
                    f.1 = shell;
                }
            }),
            Do::Undo | Do::Redo => {
                let (from, to) = if what == Do::Undo { (&mut self.before, &mut self.after) } else { (&mut self.after, &mut self.before) };
                if let Some(d) = from.pop() {
                    to.push(std::mem::replace(&mut self.now, d));
                }
                self.chosen = None;
                if self.flat != 0 && !self.now.flats.iter().any(|f| f.0 == self.flat) {
                    (self.step, self.flat) = (Step::Flats, 0);
                }
            }
            Do::Delete => {
                self.chosen = None;
                self.change(|d| match (kind, picked) {
                    (Some(k), Some(i)) => drop(d.spots[k].remove(i)),
                    (None, Some(i)) if step == Step::Zone => {
                        d.zone.remove(i);
                        d.closed &= d.zone.len() >= *CORNERS.start();
                    }
                    _ => {}
                });
            }
            Do::Clear => self.change(|d| match kind {
                Some(k) => d.spots[k].retain(|s| shared && s.flat != own),
                None if step == Step::Doors => d.doors.retain(|p| p.1 != own),
                None if step == Step::Zone => (d.zone, d.closed) = (vec![], false),
                None => {}
            }),
            Do::All => {
                let all = self.doors().into_iter().map(|d| (d.0, d.1.unwrap_or(own))).take(MOST_DOORS).collect();
                self.change(|d| d.doors = all);
            }
            Do::Hold { what } => self.hold_thing(what),
            Do::Raise { by } if self.is_things() => self.raise_thing(f64::from(by)),
            Do::Raise { .. } => {}
            Do::Turn { by } if self.turn_hand(f64::from(by)) => {}
            Do::Turn { by } => {
                if let (Some(k), Some(i)) = (kind.filter(|k| self.kinds[*k].turns), picked) {
                    self.change(|d| {
                        let s = &mut d.spots[k][i];
                        s.turn = geo::round_turn(s.turn + f64::from(by));
                    });
                }
            }
            Do::See { n } => {
                if let Some(s) = kind.and_then(|k| self.now.spots[k].get(n.checked_sub(1)?)).copied() {
                    self.chosen = Some(n - 1);
                    self.visit(self.world(s.at));
                }
            }
            Do::Centre if self.is_things() => self.camera.go(self.chosen_now().map_or([0.0; 2], |i| flat(self.now.spots[0][i].at))),
            Do::Centre if step == Step::Drops => self.command(Do::See { n: picked.map_or(0, |i| i + 1) }),
            Do::Centre => {
                let z = &self.now.zone;
                let n = z.len().max(1) as f64;
                let middle = z.iter().fold([0.0; 2], |a, c| geo::add(a, geo::mul(flat(*c), 1.0 / n)));
                let of_step = kind.zip(picked).map(|(k, i)| self.now.spots[k][i]);
                let to = match of_step.or(self.now.spots[DOOR].first().copied().filter(|_| z.is_empty())) {
                    Some(s) => flat(s.at),
                    None => middle,
                };
                self.camera.go(to);
            }
            Do::Top { on } => self.camera.from_top(on),
            Do::Round { on } => self.change(|d| d.round = on),
            Do::Widen { by } => {
                if let (Some(k), Some(i)) = (kind.filter(|k| matches!(self.kinds[*k].form, Form::Bar(_))), picked) {
                    self.change(|d| {
                        let s = &mut d.spots[k][i];
                        s.wide = super::track::wide(s.wide + f64::from(by) * 100.0);
                    });
                }
            }
        }
    }

    /// A key just pressed; whether it did something.
    pub fn key(&mut self, key: u8, mods: Mods) -> bool {
        match key {
            vk::ESCAPE if self.held.is_some() => {
                self.held = None;
                if let Some(was) = self.taken.take() {
                    self.now = was;
                }
            }
            vk::ESCAPE if self.is_things() => return self.empty_hand(),
            b'E' | b'F' if self.is_things() && !mods.ctrl => self.command(Do::Raise { by: if key == b'E' { 5 } else { -5 } }),
            b'Z' if mods.ctrl && !mods.shift => self.command(Do::Undo),
            b'Z' | b'Y' if mods.ctrl => self.command(Do::Redo),
            _ if mods.ctrl => return false,
            vk::DELETE | vk::BACK => self.command(Do::Delete),
            b'R' => self.command(Do::Turn { by: if mods.shift { -15 } else { 15 } }),
            b'T' => self.command(Do::Top { on: !self.camera.is_top() }),
            b'C' => self.command(Do::Centre),
            b'N' | b'B' if self.step == Step::Drops => self.command(Do::See { n: self.beside(key == b'N') }),
            _ => return false,
        }
        true
    }

    /// The time that went by, and the keys held that move the camera.
    pub fn step(&mut self, seconds: f32, held: &[u8], mods: Mods, ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) {
        let has = |keys: &[u8]| f32::from(u8::from(!mods.ctrl && held.iter().any(|k| keys.contains(k))));
        let right = has(&[vk::RIGHT, b'D']) - has(&[vk::LEFT, b'Q', b'A']);
        let ahead = has(&[vk::UP, b'Z', b'W']) - has(&[vk::DOWN, b'S']);
        if right != 0.0 || ahead != 0.0 {
            let fast = if mods.shift { FAST } else { 1.0 };
            self.camera.walk(right * fast, ahead * fast, seconds);
        }
        self.camera.step(seconds);
        self.follows -= seconds;
        if self.follows <= 0.0 {
            self.follows = FOLLOWS_EVERY;
            let at = self.camera.looked_at();
            if let Some(z) = self.height(flat(at), at[2], ground).filter(|z| (z - at[2]).abs() > 20.0) {
                self.camera.lift(z);
            }
        }
    }

    /// How high the ground is there, thought to be about so high.
    pub(super) fn height(&self, q: P, about: f64, ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) -> Option<f64> {
        let eye = self.camera.eye()[2];
        let mut from = |z: f64| ground(self.world([q[0], q[1], z])).map(|z| (f64::from(z) - self.origin[2]) * 100.0);
        from(about + FROM_OVER).or_else(|| from(eye.max(about + FROM_OVER)))
    }

    /// Where the pointer is on the ground.
    fn under(&self, ray: Ray, ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) -> Option<[f64; 3]> {
        let mut z = self.camera.looked_at()[2];
        for _ in 0..5 {
            let t = (z - ray.from[2]) / ray.way[2];
            if !(ray.way[2] < -0.02 && t > 0.0) {
                return None;
            }
            let q = flat(ray.at(t));
            let is = match self.height(q, z, ground) {
                Some(is) => is,
                // Just arrived over there, the map has yet to load: it would hang in the air.
                None if self.step == Step::Drops => return None,
                None => z,
            };
            if (is - z).abs() < 4.0 {
                return Some([q[0], q[1], is]);
            }
            z = is;
        }
        let q = ray.at((z - ray.from[2]) / ray.way[2]);
        Some([q[0], q[1], z])
    }

    /// What the look to `end`, a point of the ground, meets first: a roof, or the foot of a wall.
    fn seen(&self, ray: Ray, end: [f64; 3], ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) -> [f64; 3] {
        let far = (end[2] - ray.from[2]) / ray.way[2];
        // From as high as the eye: under a roof one has to look from under it.
        let mut fall = |t: f64| {
            let q = ray.at(t);
            ground(self.world([q[0], q[1], ray.from[2]])).map(|z| (f64::from(z) - self.origin[2]) * 100.0)
        };
        let n = (far / LOOKS_EVERY).ceil().clamp(LOOKS.0, LOOKS.1);
        let mut was = 0.0;
        for i in 1..=n as usize {
            let t = far * i as f64 / n;
            let mut over = |t: f64| fall(t).filter(|z| *z > ray.at(t)[2] + IN_THE_WAY);
            if over(t).is_none() {
                was = t;
                continue;
            }
            let (mut free, mut met) = (was, t);
            for _ in 0..9 {
                let half = (free + met) * 0.5;
                *(if over(half).is_some() { &mut met } else { &mut free }) = half;
            }
            let wall = over(met).is_some_and(|z| z > ray.at(met)[2] + WALL);
            let t = if wall { free } else { met };
            let q = ray.at(t);
            return [q[0], q[1], fall(t).unwrap_or(q[2])];
        }
        end
    }

    /// Where the pointer is and what it presses.
    pub fn pointer(&mut self, p: Pointer, ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) {
        let was = std::mem::replace(&mut self.last, p);
        let (dx, dy) = (p.at[0] - was.at[0], p.at[1] - was.at[1]);
        if p.right && was.right {
            self.camera.turn(dx, dy);
        }
        let under = p.ray.and_then(|r| self.under(r, ground));
        let roofs = !p.right && !p.middle && self.kind().is_some_and(|k| self.kinds[k].roofs);
        // What is held stays where it was taken by.
        let aim = match self.held {
            Some(Held::Spot(_, by)) if p.left && was.left => p.ray.map(|r| Ray { from: [0, 1, 2].map(|k| r.from[k] + by[k]), ..r }),
            _ => p.ray,
        };
        let end = if aim == p.ray { under } else { aim.and_then(|r| self.under(r, ground)) };
        // What is placed, or held.
        let at = match (aim, end) {
            (Some(ray), Some(end)) if roofs => Some(self.seen(ray, end, ground)),
            (Some(ray), end) if self.is_things() => self.on_things(ray, end),
            _ => end,
        };
        self.hover = at.filter(|_| !p.right);
        if self.is_things() {
            self.points_at(p.ray.filter(|_| !p.right));
        }
        if p.wheel != 0 {
            self.camera.zoom(p.wheel, under.map(flat));
        }
        let pressed = p.left && !was.left;
        if !p.left && !matches!(self.held, Some(Held::Ground(_))) || pressed {
            self.let_go();
        }
        let (Some(under), Some(q)) = (under, at) else { return };
        if p.middle {
            match self.held {
                Some(Held::Ground(from)) => self.camera.drag(from, flat(under)),
                None => self.held = Some(Held::Ground(flat(under))),
                _ => {}
            }
        } else if let Some(Held::Ground(_)) = self.held {
            self.held = None;
        }
        if pressed {
            self.press(q, ground);
        }
        // A gate has a turn of its own already: it takes a pull, not a shaken hand.
        let bar = self.kind().is_some_and(|k| matches!(self.kinds[k].form, Form::Bar(_)));
        let turns = if self.is_things() { TURNS * 0.25 } else if bar { TURNS.max(self.camera.distance() * TAKES * 2.0) } else { TURNS };
        match self.held {
            Some(Held::Corner(i)) => self.now.zone[i] = q,
            Some(Held::Spot(i, _)) => {
                let q = if self.is_things() { self.pulled(i, q) } else { q };
                if let Some(s) = self.held_spot(i).filter(|_| !pressed && p.ray != was.ray) {
                    s.at = q;
                }
            }
            Some(Held::Turning(i)) => {
                if let Some(s) = self.held_spot(i) {
                    let to = geo::sub(flat(q), flat(s.at));
                    if geo::len(to) > turns {
                        s.turn = (-to[0]).atan2(to[1]).to_degrees();
                    }
                }
            }
            _ => {}
        }
    }

    fn let_go(&mut self) {
        self.held = None;
        if let Some(was) = self.taken.take() {
            if self.step == Step::Drops && self.any_too_near() || self.is_things() && self.any_too_far() {
                (self.now, self.chosen) = (was, None);
                self.turned_away += 1;
                return;
            }
            self.changed(was);
        }
    }

    /// Something is being moved: what is drawn is not as it will be.
    pub fn holds(&self) -> bool {
        self.taken.is_some()
    }

    /// The camera over this point of the world: at once when it is far, for what is on the way not
    /// to be loaded.
    pub fn visit(&mut self, at: [f32; 3]) {
        let q = self.of_world(at);
        let far = geo::far(flat(self.camera.looked_at()), flat(q));
        self.camera.go(flat(q));
        self.camera.lift(q[2]);
        if far > VISITS {
            self.camera.arrive();
        }
    }

    pub(super) fn near(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        geo::far(flat(a), flat(b)) <= (self.camera.distance() * TAKES).max(35.0)
    }

    fn press(&mut self, q: [f64; 3], ground: &mut dyn FnMut([f32; 3]) -> Option<f32>) {
        let was = self.now.clone();
        self.chosen = None;
        if self.is_things() {
            self.press_thing(q, ground);
        } else if let Some(k) = self.kind() {
            let kind = &self.kinds[k];
            let (mut turn, wide, side) = (self.turn_at(k, q), self.put_wide(k), self.between(k, q));
            let all = &self.now.spots[k];
            let far = |s: &Spot| geo::far(flat(s.at), flat(q));
            let of = if self.is_shared(k) { self.flat } else { 0 };
            let taken = (0..all.len()).filter(|&i| self.is_of_step(k, &all[i])).filter(|&i| self.near(all[i].at, q) || kind.most > 1 && kind.holds(&all[i], q));
            let taken = taken.min_by(|a, b| far(&all[*a]).total_cmp(&far(&all[*b])));
            let room = match kind.step {
                // One in all for a flat: the one there is goes there.
                Step::Way | Step::Chest if of != 0 => true,
                Step::Chest => all.iter().filter(|s| s.flat == 0).count() < MOST_CHESTS,
                Step::Way => false,
                _ => all.len() < kind.most,
            };
            let all = &mut self.now.spots[k];
            if let Some(i) = taken {
                let by = [0, 1, 2].map(|n| all[i].at[n] - q[n]);
                (self.held, self.chosen) = (Some(Held::Spot(i, by)), Some(i));
            } else if kind.most == 1 || room {
                if kind.most == 1 {
                    // The one there is goes there.
                    all.clear();
                }
                if of != 0 {
                    all.retain(|s| s.flat != of);
                }
                // On the way between two gates: one more there.
                let i = side.map_or(all.len(), |s| s.0);
                turn = side.map_or(turn, |s| s.1);
                all.insert(i, Spot { at: q, turn, flat: of, wide, what: 0 });
                self.held = Some(if kind.turns { Held::Turning(i) } else { Held::Spot(i, [0.0; 3]) });
                self.chosen = (kind.most > 1).then_some(i);
            }
        } else if self.step == Step::Doors {
            if let Some(door) = self.last.ray.and_then(|r| self.door_under(r)) {
                let (all, flat) = (&mut self.now.doors, self.flat);
                match all.iter().position(|d| d.0.id == door.id) {
                    Some(i) if all[i].1 == flat => drop(all.remove(i)),
                    // From everyone's, or from another one, to this flat; never out of a flat by mistake.
                    Some(i) if flat != 0 => all[i].1 = flat,
                    Some(_) => {}
                    None if all.len() < MOST_DOORS => all.push((door, flat)),
                    None => {}
                }
            }
        } else if self.step == Step::Zone {
            let n = self.now.zone.len();
            let at = (0..n).find(|&i| self.near(self.now.zone[i], q));
            match at {
                Some(0) if !self.now.closed && n >= *CORNERS.start() => self.now.closed = true,
                Some(i) => {
                    (self.held, self.chosen) = (Some(Held::Corner(i)), Some(i));
                }
                None if n >= *CORNERS.end() => {}
                None if !self.now.closed => {
                    self.now.zone.push(q);
                    self.chosen = Some(n);
                    self.held = Some(Held::Corner(n));
                }
                None => {
                    // On a side: one more corner there.
                    let side = (0..n).find(|&i| {
                        let (a, b) = (flat(self.now.zone[i]), flat(self.now.zone[(i + 1) % n]));
                        let (along, off) = geo::along(a, b, flat(q));
                        off.abs() <= (self.camera.distance() * TAKES).max(35.0) && (0.0..=geo::far(a, b)).contains(&along)
                    });
                    if let Some(i) = side {
                        self.now.zone.insert(i + 1, q);
                        (self.held, self.chosen) = (Some(Held::Corner(i + 1)), Some(i + 1));
                    }
                }
            }
        }
        self.taken = Some(was);
        if self.held.is_none() {
            self.let_go();
        }
    }

    // ---- what is drawn over the picture --------------------------------------------------------

    pub fn overlay(&self) -> Overlay {
        let mut o = Overlay::default();
        if self.is_things() {
            self.things_over(&mut o);
            return o;
        }
        let up = |q: [f64; 3], h: f64| self.world([q[0], q[1], q[2] + h]);
        let mut line = |a: [f32; 3], b: [f32; 3], tint: Tint, wide: f32| o.lines.push(Line { from: a, to: b, tint, wide });
        let zone = &self.now.zone;
        let drawing = self.step == Step::Zone;
        let mut fills = vec![];
        let sides = if self.now.closed { zone.len() } else { zone.len().saturating_sub(1) };
        for i in 0..sides {
            let (a, b) = (zone[i], zone[(i + 1) % zone.len()]);
            line(up(a, OVER), up(b, OVER), Tint::Good, 3.0);
            line(up(a, POST), up(b, POST), Tint::Good, 1.5);
            fills.push(Fill { points: vec![up(a, OVER), up(b, OVER), up(b, POST), up(a, POST)], tint: Tint::Good, strong: 0.16 });
        }
        for (i, c) in zone.iter().enumerate() {
            let chosen = drawing && self.chosen == Some(i);
            line(up(*c, 0.0), up(*c, POST), if chosen { Tint::Held } else { Tint::Handle }, if chosen { 5.0 } else { 3.5 });
        }
        if let (true, false, Some(q)) = (drawing, self.now.closed, self.hover.filter(|_| self.held.is_none())) {
            let closes = zone.len() >= *CORNERS.start() && self.near(zone[0], q);
            if let Some(last) = zone.last() {
                line(up(*last, OVER), up(if closes { zone[0] } else { q }, OVER), if closes { Tint::Held } else { Tint::Hover }, 2.0);
            }
            if !closes {
                line(up(q, 0.0), up(q, POST), Tint::Hover, 2.0);
            }
        }
        let mut labels = vec![];
        if matches!(self.step, Step::Doors | Step::Flats) {
            let picks = self.step == Step::Doors;
            let over = self.last.ray.filter(|_| picks).and_then(|r| self.door_under(r));
            for (d, of) in self.doors() {
                let under = over.is_some_and(|o| o.id == d.id);
                let picked = of.is_some_and(|n| n == self.flat || !picks && n != 0);
                let tint = if picked { Tint::Chosen } else if under { Tint::Held } else { Tint::Hover };
                let foot = self.of_world(d.at);
                line(up(foot, 0.0), up(foot, DOOR_CM), tint, if picked || under { 7.0 } else { 4.0 });
                let ring = |a: u32| {
                    let a = f64::from(a) * std::f64::consts::TAU / 16.0;
                    up([foot[0] + a.cos() * 45.0, foot[1] + a.sin() * 45.0, foot[2]], OVER)
                };
                fills.push(Fill { points: (0..16).map(ring).collect(), tint, strong: if picked { 0.55 } else { 0.2 } });
                let text = match of {
                    Some(0) => "À clé".into(),
                    Some(n) => format!("Appart {n}"),
                    None => "Porte".into(),
                };
                if picked || under || of.is_some_and(|n| n != 0) {
                    labels.push(Label { at: up(foot, DOOR_CM + 30.0), text, tint });
                }
            }
        }
        let on = self.kind();
        // One more, where the pointer is.
        let ghost = on.zip(self.hover).filter(|(k, at)| {
            let (all, kind) = (&self.now.spots[*k], &self.kinds[*k]);
            let over = kind.most > 1 && all.iter().any(|s| self.is_of_step(*k, s) && (self.near(s.at, *at) || kind.holds(s, *at)));
            let most = if kind.step == Step::Chest && self.flat == 0 { MOST_CHESTS } else if self.flat != 0 { 1 } else { kind.most };
            let has = all.iter().filter(|s| self.is_of_step(*k, s)).count();
            self.held.is_none() && has < most && !over
        });
        let ghost = ghost.map(|(k, at)| {
            let turn = self.between(k, at).map_or_else(|| self.turn_at(k, at), |s| s.1);
            (k, None, Spot { at, turn, flat: self.flat, wide: self.put_wide(k), what: 0 })
        });
        let placed = self.now.spots.iter().enumerate().flat_map(|(k, all)| all.iter().enumerate().map(move |(i, s)| (k, Some(i), *s)));
        for (k, i, s) in placed.chain(ghost) {
            let kind = &self.kinds[k];
            let tint = match () {
                _ if self.is_crowded(k, i, &s) => Tint::Bad,
                _ if i.is_none() => Tint::Hover,
                _ if on == Some(k) && kind.most > 1 && self.chosen == i => Tint::Held,
                _ if on == Some(k) && self.is_of_step(k, &s) => Tint::Chosen,
                _ => Tint::Handle,
            };
            let ahead = geo::turned([0.0, 1.0], s.turn);
            let right = geo::mul(geo::left(ahead), -1.0);
            let q0 = |x: f64| geo::add(flat(s.at), geo::mul(right, x));
            let q = |x: f64, y: f64| {
                let c = geo::add(q0(x), geo::mul(ahead, y));
                up([c[0], c[1], s.at[2]], OVER)
            };
            let shape: Vec<[f32; 3]> = match kind.form {
                Form::Block(size) => {
                    let [w, l] = size.map(|v| v * 0.5);
                    vec![q(-w, -l), q(w, -l), q(w, l), q(-w, l)]
                }
                Form::Bar(l) => {
                    let (w, l) = (s.wide * 0.5, l * 0.5);
                    for x in [-w, w] {
                        line(q(x, 0.0), up([q0(x)[0], q0(x)[1], s.at[2]], GATE), tint, 5.0);
                    }
                    vec![q(-w, -l), q(w, -l), q(w, l), q(-w, l)]
                }
                Form::Thing => vec![],
                Form::Ring(r) => (0..28).map(|k| f64::from(k) * std::f64::consts::TAU / 28.0).map(|a| q(a.cos() * r, a.sin() * r)).collect(),
            };
            for k in 0..shape.len() {
                line(shape[k], shape[(k + 1) % shape.len()], tint, 3.0);
            }
            fills.push(Fill { points: shape, tint, strong: 0.22 });
            if let Some((tip, half)) = kind.arrow {
                fills.push(Fill { points: vec![q(0.0, tip), q(-half, tip - half * 1.5), q(half, tip - half * 1.5)], tint, strong: 0.9 });
            }
            if let Some(i) = i {
                let text = if s.flat != 0 {
                    format!("{} · Appart {}", kind.name, s.flat)
                } else if kind.step == Step::Chest {
                    "Stockage commun".into()
                } else if kind.step == Step::Gates {
                    let last = !self.now.round && i + 1 == self.now.spots[k].len();
                    if last { "Arrivée".into() } else { format!("{}", i + 1) }
                } else if kind.step == Step::More {
                    // After the first two, which have a step each.
                    format!("{} {}", kind.name, i + 3)
                } else if kind.most > 1 { format!("{} {}", kind.name, i + 1) } else { kind.name.into() };
                // Behind the arrow, for it to be seen.
                let at = if matches!(kind.form, Form::Block(_)) { q(0.0, -60.0) } else { up(s.at, 170.0) };
                labels.push(Label { at, text, tint: kind.ink.unwrap_or(tint) });
            }
        }
        (o.fills, o.labels) = (fills, labels);
        if self.is_track() {
            self.way_over(&mut o);
        }
        o
    }

    /// As [`Yard::put_turn`]; a gate there looks away from what is before it.
    fn turn_at(&self, kind: usize, at: [f64; 3]) -> f64 {
        let before = matches!(self.kinds[kind].form, Form::Bar(_)).then(|| self.before_last()).flatten();
        before.map_or_else(|| self.put_turn(kind), |from| turn_of(from, at))
    }

    /// How one more of these is turned when it is put down: as the last one, for a row of them.
    fn put_turn(&self, kind: usize) -> f64 {
        let last = self.now.spots[kind].last();
        let kind = &self.kinds[kind];
        if !kind.turns {
            return 0.0;
        }
        if let Some(s) = last {
            return s.turn;
        }
        let ahead = self.camera.ahead();
        let to = if kind.towards { geo::mul(ahead, -1.0) } else { ahead };
        (-to[0]).atan2(to[1]).to_degrees()
    }

    /// Its state is what the server has.
    pub fn is_kept(&mut self) {
        self.kept = self.now.clone();
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn the_doors_of_the_grounds_are_picked_with_a_click() {
        let mut h = Hands::new();
        let [x, y, z] = [AT[0], AT[1], AT[2]];
        let door = |id: u64, dx: f32, dy: f32| Leaf { id, at: [x + dx, y + dy, z + dx * 0.1] };
        let zone = vec![[x - 9.0, y - 9.0, z], [x + 9.0, y - 9.0, z], [x + 9.0, y + 9.0, z], [x - 9.0, y + 9.0, z]];
        h.0 = Yard::new(AT, Some(AT), &Site { zone, ..Site::default() });
        h.0.know(&[door(1, 0.0, 0.0), door(2, 5.0, 0.0), door(3, 60.0, 0.0)]);
        h.0.know(&[door(2, 5.0, 0.0)]);
        h.0.command(Do::Step { step: Step::Doors });
        assert_eq!((h.0.view().found, h.0.view().keys), (2, 0));
        h.click(x + 5.0, y);
        assert_eq!(h.0.site().doors, [door(2, 5.0, 0.0)]);
        assert!(h.0.overlay().labels.iter().any(|l| l.text == "À clé"));
        assert!(h.0.is_dirty());
        // Beside every door nothing happens, and the grounds stay as they are.
        h.click(x - 6.0, y - 6.0);
        h.0.command(Do::Delete);
        assert_eq!((h.0.view().keys, h.0.view().corners), (1, 4));
        h.click(x + 5.0, y);
        assert_eq!(h.0.view().keys, 0);
        h.0.command(Do::All);
        assert_eq!(h.0.site().doors.len(), 2);
        h.0.command(Do::Clear);
        assert_eq!((h.0.view().keys, h.0.view().closed), (0, true));
        h.0.command(Do::Undo);
        // Drawn again, the grounds do not have them any more.
        let kept = Yard::new(AT, Some(AT), &h.0.site());
        assert_eq!((kept.view().keys, kept.is_dirty()), (2, false));
        h.0.command(Do::Step { step: Step::Zone });
        h.0.command(Do::Clear);
        assert!(h.0.site().doors.is_empty());
    }

    #[test]
    fn flats_have_their_doors_their_way_in_and_their_storage() {
        let mut h = Hands::new();
        let [x, y, z] = [AT[0], AT[1], AT[2]];
        let door = |id: u64, dx: f32| Leaf { id, at: [x + dx, y, z + dx * 0.1] };
        let zone = vec![[x - 9.0, y - 9.0, z], [x + 9.0, y - 9.0, z], [x + 9.0, y + 9.0, z], [x - 9.0, y + 9.0, z]];
        h.0 = Yard::new(AT, None, &Site { zone, walk_in: true, ..Site::default() });
        h.0.know(&[door(1, 0.0), door(2, 5.0), door(3, -5.0)]);
        h.0.command(Do::Step { step: Step::Doors });
        h.0.command(Do::All);
        h.0.command(Do::AddFlat);
        assert_eq!((h.0.view().flat, h.0.view().step), (1, Step::Doors));
        assert!(h.0.refused().unwrap().contains("vide"));
        // One of everyone's becomes the flat's, and a second flat does not take it by a click of the first.
        h.click(x + 5.0, y);
        h.0.command(Do::AddFlat);
        h.click(x - 5.0, y);
        assert_eq!(h.0.refused(), None);
        let s = h.0.site();
        assert_eq!((s.doors.len(), s.flat_of(1), s.flat_of(2), s.flat_of(3)), (3, None, Some(1), Some(2)));
        assert!(h.0.overlay().labels.iter().any(|l| l.text == "Appart 1"));
        // Its storage: one, moved with another click; and everyone's beside it.
        h.0.command(Do::Of { flat: 1, step: Step::Chest });
        h.click(x + 3.0, y - 5.0);
        h.click(x - 3.0, y - 5.0);
        h.0.command(Do::Step { step: Step::Chest });
        h.click(x + 6.0, y - 5.0);
        let s = h.0.site();
        assert!(is(s.flats[0].chest.unwrap(), [x - 3.0, y - 5.0, z - 0.3]) && s.flats[1].chest.is_none() && s.chests.len() == 1, "{s:?}");
        assert!(h.0.overlay().labels.iter().any(|l| l.text == "Stockage commun"));
        // A way in needs an interior.
        h.0.command(Do::Of { flat: 2, step: Step::Way });
        h.click(x + 2.0, y + 5.0);
        assert!(h.0.refused().unwrap().contains("intérieur"));
        h.0.command(Do::Shell { flat: 2, shell: 7 });
        assert_eq!((h.0.refused(), h.0.site().flats[1].shell), (None, 7));
        let kept = h.0.site();
        let mut again = Yard::new(AT, None, &kept);
        assert!(!again.view().dirty && again.site().flats.len() == 2 && again.view().flats[1].way && again.view().chests == 1);
        // Emptied for one, the other keeps what it has; and a flat goes with all it has.
        h.0.command(Do::Clear);
        assert!(h.0.site().flats[1].way.is_none() && h.0.site().flats[0].chest.is_some());
        h.0.command(Do::Undo);
        h.0.command(Do::DropFlat { flat: 1 });
        let s = h.0.site();
        assert_eq!((s.flats.len(), s.flats[0].n, s.doors.len(), s.chests.len(), h.0.view().flat), (1, 2, 2, 1, 0));
        // The number that is free is given again, and undone nothing is placed for one that is gone.
        h.0.command(Do::AddFlat);
        assert_eq!(h.0.view().flat, 1);
        h.0.command(Do::Undo);
        assert_eq!((h.0.view().flat, h.0.view().step), (0, Step::Flats));
        again.command(Do::Of { flat: 9, step: Step::Way });
        assert_eq!(again.view().flat, 0);
        again.command(Do::DropFlat { flat: 9 });
        assert!(!again.view().dirty);
    }

    const AT: [f32; 4] = [1_000.0, -500.0, 12.0, 0.0];
    const ASPECT: f32 = 16.0 / 9.0;

    /// A slope up to the east, and a roof over a part of it.
    fn ground(q: [f32; 3]) -> Option<f32> {
        let z = 12.0 + (q[0] - 1_000.0) * 0.1;
        let roof = (1_005.0..1_015.0).contains(&q[0]) && q[1] > -495.0;
        [z + 8.0, z].into_iter().skip(usize::from(!roof)).find(|z| *z <= q[2])
    }

    pub struct Hands(pub Yard);

    impl Hands {
        fn new() -> Hands {
            Hands::with(Yard::new(AT, None, &Site::default()))
        }

        pub fn with(mut y: Yard) -> Hands {
            y.step(0.2, &[], Mods::default(), &mut ground);
            Hands(y)
        }

        /// The pointer over this place of the world.
        fn to(&mut self, x: f32, y: f32, left: bool) {
            self.over([x, y, 12.0 + (x - 1_000.0) * 0.1], left);
        }

        fn over(&mut self, at: [f32; 3], left: bool) {
            let q = self.0.of_world(at);
            let (px, py) = self.0.camera.place(q, ASPECT).unwrap();
            let ray = Some(self.0.camera.ray(px, py, ASPECT));
            self.0.pointer(Pointer { ray, at: [px * ASPECT, py], left, ..Pointer::default() }, &mut ground);
        }

        pub fn click(&mut self, x: f32, y: f32) {
            for left in [false, true, false] {
                self.to(x, y, left);
            }
        }

        pub fn click_at(&mut self, at: [f32; 3]) {
            for left in [false, true, false] {
                self.over(at, left);
            }
        }

        pub fn drag_at(&mut self, a: [f32; 3], b: [f32; 3]) {
            for (at, left) in [(a, false), (a, true), (b, true), (b, false)] {
                self.over(at, left);
            }
        }

        pub fn drag(&mut self, a: [f32; 2], b: [f32; 2]) {
            self.to(a[0], a[1], false);
            self.to(a[0], a[1], true);
            self.to(b[0], b[1], true);
            self.to(b[0], b[1], false);
        }
    }

    fn is(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 0.08)
    }

    #[test]
    fn grounds_are_drawn_corner_by_corner_on_the_ground_itself() {
        let mut h = Hands::new();
        for (x, y) in [(990.0, -510.0), (1_010.0, -510.0), (1_010.0, -490.0), (990.0, -490.0)] {
            h.click(x, y);
        }
        assert!(h.0.site().zone.is_empty() && h.0.refused().unwrap().contains("fermée"));
        h.click(990.0, -510.0);
        let s = h.0.site();
        assert!(s.zone.len() == 4 && h.0.view().closed, "{:?}", h.0.now);
        assert!(is(s.zone[1], [1_010.0, -510.0, 13.0]), "{:?}", s.zone[1]);
        assert!(is(s.zone[2], [1_010.0, -490.0, 13.0]), "under the roof: {:?}", s.zone[2]);
        assert!((399..=401).contains(&h.0.view().area), "{}", h.0.view().area);
        // A corner moved, one more on a side, and all of it undone.
        h.drag([1_010.0, -510.0], [1_012.0, -512.0]);
        assert!(is(h.0.site().zone[1], [1_012.0, -512.0, 13.2]));
        h.drag([990.0, -500.0], [985.0, -500.0]);
        assert!(h.0.site().zone.len() == 5 && is(h.0.site().zone[4], [985.0, -500.0, 10.5]));
        (0..2).for_each(|_| assert!(h.0.key(b'Z', Mods { ctrl: true, ..Mods::default() })));
        assert_eq!(h.0.site(), s);
        h.0.command(Do::Redo);
        assert!(is(h.0.site().zone[1], [1_012.0, -512.0, 13.2]));
    }

    #[test]
    fn a_house_one_walks_into_needs_no_door_of_ours() {
        let grounds = [(990.0, -510.0), (1_010.0, -510.0), (1_010.0, -490.0), (990.0, -490.0)];
        let zone = grounds.map(|(x, y)| [x, y, 13.0]).to_vec();
        let y = Yard::new(AT, None, &Site { zone: zone.clone(), ..Site::default() });
        assert!(y.door().is_none() && y.site().walk_in);
        assert_eq!(y.refused(), None);
        let at = y.stands().unwrap();
        assert!(is([at[0], at[1], at[2]], [1_000.0, -500.0, 13.0]), "in the middle of it: {at:?}");
        // Drawn again as it was kept; with a door it has one.
        assert!(!Yard::new(at, None, &y.site()).view().dirty);
        let with = Yard::new(AT, Some(AT), &Site { zone, ..Site::default() });
        assert!(!with.site().walk_in && with.stands() == with.door());
        assert!(Yard::new(AT, None, &Site::default()).refused().is_some(), "neither: it is nowhere");
    }

    #[test]
    fn a_thing_is_put_down_turned_to_the_pointer_and_moved() {
        let mut h = Hands::new();
        h.0.command(Do::Step { step: Step::Exit });
        h.drag([1_000.0, -500.0], [1_000.0, -495.0]);
        let e = h.0.site().exit.unwrap();
        assert!(is([e[0], e[1], e[2]], [1_000.0, -500.0, 12.0]) && e[3].abs() < 0.02, "north: {e:?}");
        h.drag([1_000.0, -500.0], [1_003.0, -500.0]);
        let e = h.0.site().exit.unwrap();
        assert!((e[0] - 1_003.0).abs() < 0.08 && e[3].abs() < 0.02, "moved, not turned: {e:?}");
        h.0.command(Do::Turn { by: 90 });
        assert!((h.0.site().exit.unwrap()[3] - std::f32::consts::FRAC_PI_2).abs() < 0.02);
        assert!(h.0.refused().unwrap().contains("entrée"));
        h.0.command(Do::Step { step: Step::Door });
        h.click(1_000.0, -505.0);
        // Left towards whoever looks: the camera looks north.
        assert!((h.0.door().unwrap()[3].abs() - std::f32::consts::PI).abs() < 0.02);
        assert!(h.0.refused().unwrap().contains("sortie"), "a way out without a garage");
        h.0.command(Do::Step { step: Step::Garage });
        h.click(996.0, -500.0);
        assert_eq!((h.0.refused(), h.0.view().dirty), (None, true));
        let again = Yard::new(AT, h.0.door(), &h.0.site());
        assert!(!again.view().dirty && again.view().garage);
        h.0.command(Do::Delete);
        assert!(h.0.site().garage.is_none() && h.0.site().exit.is_some());
    }

    #[test]
    fn parking_places_are_placed_turned_removed_and_there_again() {
        let mut h = Hands::new();
        h.0.command(Do::Step { step: Step::Door });
        h.click(1_000.0, -512.0);
        h.0.command(Do::Step { step: Step::Spots });
        // Turned to the west as the button is held; those after it stand as it does.
        h.drag([990.0, -505.0], [984.0, -505.0]);
        h.click(990.0, -502.0);
        h.click(990.0, -499.0);
        let s = h.0.site().spots;
        assert!(s.len() == 3 && s.iter().all(|p| (p[3] - std::f32::consts::FRAC_PI_2).abs() < 0.03), "{s:?}");
        assert!(is([s[1][0], s[1][1], s[1][2]], [990.0, -502.0, 11.0]), "{s:?}");
        // Taken by its end, it does not jump to the pointer, and moves as far as it is pulled.
        h.click(992.2, -502.0);
        assert_eq!(h.0.site().spots, s, "only chosen");
        h.drag([992.2, -502.0], [992.2, -508.5]);
        let p = h.0.site().spots[1];
        assert!((p[0] - 990.0).abs() < 0.1 && (p[1] + 508.5).abs() < 0.1, "{p:?}");
        assert!(h.0.key(b'R', Mods::default()));
        assert!((h.0.site().spots[1][3].to_degrees() - 105.0).abs() < 2.0, "{:?}", h.0.site().spots);
        assert_eq!((h.0.refused(), h.0.view().spots), (None, 3), "neither grounds nor a garage are needed");
        let kept = h.0.site();
        assert!(kept.zone.is_empty() && kept.garage.is_none() && kept.exit.is_none());
        let again = Yard::new(AT, h.0.door(), &kept);
        assert!(!again.view().dirty && again.view().spots == 3 && again.refused().is_none());
        assert!(again.site().spots.iter().zip(&kept.spots).all(|(a, b)| (0..4).all(|k| (a[k] - b[k]).abs() < 1e-3)));
        // The one chosen goes, then the last; and they come back.
        assert!(h.0.key(vk::DELETE, Mods::default()));
        assert_eq!(h.0.site().spots, [kept.spots[0], kept.spots[2]]);
        h.0.command(Do::Delete);
        assert_eq!(h.0.site().spots, [kept.spots[0]]);
        (0..2).for_each(|_| h.0.command(Do::Undo));
        assert_eq!(h.0.site(), kept);
        h.0.command(Do::Clear);
        assert!(h.0.site().spots.is_empty() && h.0.door().is_some());
        let labels: Vec<String> = again.overlay().labels.into_iter().map(|l| l.text).collect();
        assert_eq!(labels, ["Porte", "Place 1", "Place 2", "Place 3"]);
    }

    #[test]
    fn vehicles_never_stand_in_each_other_and_there_are_so_many_places_at_most() {
        let mut h = Hands::new();
        h.0.command(Do::Step { step: Step::Door });
        h.click(1_000.0, -512.0);
        h.0.command(Do::Step { step: Step::Garage });
        h.click(994.0, -512.0);
        h.0.command(Do::Step { step: Step::Exit });
        h.click(1_000.0, -500.0);
        h.0.command(Do::Step { step: Step::Spots });
        h.click(1_003.0, -500.0);
        assert_eq!((h.0.refused(), h.0.view().crowded), (None, false), "side by side");
        let red = |h: &Hands| h.0.overlay().fills.iter().filter(|f| f.tint == Tint::Bad).count();
        assert_eq!(red(&h), 0);
        // On the way out.
        h.drag([1_003.0, -500.0], [1_001.8, -500.0]);
        assert!(h.0.refused().unwrap().contains("rouge") && h.0.view().crowded && red(&h) >= 4, "both, with their arrows");
        h.0.command(Do::Undo);
        // One behind the other, too near then far enough.
        h.click(1_003.0, -495.7);
        assert!(h.0.view().crowded);
        h.drag([1_003.0, -495.7], [1_003.0, -494.6]);
        assert!(!h.0.view().crowded && h.0.refused().is_none());
        h.0.command(Do::Clear);
        for i in 0..9 {
            h.click(988.0 + 3.0 * i as f32, -506.0);
        }
        assert_eq!((h.0.site().spots.len(), h.0.view().spots, h.0.refused()), (MOST_SPOTS, MOST_SPOTS, None));
        // Under another one, as in a car park.
        let two = |up: f32| Site { spots: vec![[1_000.0, -500.0, 12.0, 0.0], [1_000.0, -500.0, 12.0 + up, 0.0]], ..Site::default() };
        assert!(Yard::new(AT, Some(AT), &two(3.0)).refused().is_none() && Yard::new(AT, Some(AT), &two(0.5)).refused().is_some());
    }

    #[test]
    fn a_parking_place_may_be_on_a_roof() {
        let mut h = Hands::new();
        h.0.command(Do::Step { step: Step::Spots });
        h.click_at([1_010.0, -491.0, 21.0]);
        let p = h.0.site().spots[0];
        assert!((p[0] - 1_010.0).abs() < 0.12 && (p[1] + 491.0).abs() < 0.12 && (p[2] - 21.0).abs() < 0.02, "{p:?}");
    }

    #[test]
    fn what_is_held_goes_back_with_escape_and_the_camera_goes_far() {
        let mut h = Hands::new();
        h.click(990.0, -510.0);
        h.to(990.0, -510.0, true);
        h.to(995.0, -505.0, true);
        assert!(h.0.key(vk::ESCAPE, Mods::default()) && !h.0.key(vk::ESCAPE, Mods::default()));
        assert!((h.0.world(h.0.now.zone[0])[0] - 990.0).abs() < 0.08);
        for _ in 0..600 {
            h.0.step(0.05, b"ZD", Mods { shift: true, ..Mods::default() }, &mut ground);
        }
        let at = h.0.looked_at();
        assert!(at[1] > 0.0 && at.iter().all(|v| v.is_finite()), "{at:?}");
        assert!((at[2] - (12.0 + (at[0] - 1_000.0) * 0.1)).abs() < 12.0, "on the slope: {at:?}");
        let o = h.0.overlay();
        assert!(!o.lines.is_empty() && o.lines.iter().all(|l| l.from.iter().all(|v| v.is_finite())));
    }
}
