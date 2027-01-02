//! Furniture of our own, for what the game has no object of: a kitchen that is one, a bathroom,
//! plants. Each is drawn by code ([`mesh`]) in the colours of one sheet ([`paint`]), and is in the
//! catalogue as the game's objects are, under a key no object of the game has.
//!
//! In a home they are part of what [`crate::shape`] draws: all of a storey's in one part, so one
//! costs no more than thirty. A game that does not know a key of ours leaves the object out, as it
//! does one of another build; a server keeps it as any other.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::catalogue::{Category, Object, Place};

mod bath;
pub mod draw;
pub mod kitchen;
pub mod mesh;
pub mod paint;
mod plants;
pub mod stock;
pub mod uses;

use kitchen::{OAK, PALE};
pub use mesh::Mesh;

pub use bath::{BATH_FLOOR, SEAT, TRAY};

/// Ours start with this, then the model's own number.
const OURS: u64 = 0x7B0C_A5A0_0000_0000;
const HEAD: u64 = 0xFFFF_FFFF_0000_0000;
/// A fridge without its door: never in a plan, only in what is drawn of it while it is open.
const OPEN: u64 = 1 << 31;

/// More than these, and a plan full of them would be too much to draw.
pub const MOST_FACES: usize = 1_700;

struct Model {
    /// The same for ever: plans have it.
    n: u32,
    model: &'static str,
    name: &'static str,
    category: Category,
    place: Place,
    size: [i32; 3],
    draw: fn(&mut Mesh),
}

const fn of(n: u32, model: &'static str, name: &'static str, category: Category, place: Place, size: [i32; 3], draw: fn(&mut Mesh)) -> Model {
    Model { n, model, name, category, place, size, draw }
}

use Category::{Bathroom, Decoration, Kitchen};
use Place::{Ceiling, Floor, Small, Wall};

/// Only ever added to: a number that was given is never another thing.
static LIST: &[Model] = &[
    of(1, "7th_kitchen_base_60_pale", "Meuble bas 60 cm, blanc", Kitchen, Floor, [60, 60, 90], |m| kitchen::base(m, PALE, 60.0)),
    of(2, "7th_kitchen_base_60_oak", "Meuble bas 60 cm, chêne", Kitchen, Floor, [60, 60, 90], |m| kitchen::base(m, OAK, 60.0)),
    of(3, "7th_kitchen_base_80_pale", "Meuble bas 80 cm, blanc", Kitchen, Floor, [80, 60, 90], |m| kitchen::base(m, PALE, 80.0)),
    of(4, "7th_kitchen_base_80_oak", "Meuble bas 80 cm, chêne", Kitchen, Floor, [80, 60, 90], |m| kitchen::base(m, OAK, 80.0)),
    of(5, "7th_kitchen_drawers_pale", "Meuble à tiroirs, blanc", Kitchen, Floor, [60, 60, 90], |m| kitchen::drawers(m, PALE, 60.0)),
    of(6, "7th_kitchen_drawers_oak", "Meuble à tiroirs, chêne", Kitchen, Floor, [60, 60, 90], |m| kitchen::drawers(m, OAK, 60.0)),
    of(7, "7th_kitchen_corner_pale", "Meuble d'angle, blanc", Kitchen, Floor, [90, 90, 90], |m| kitchen::corner(m, PALE)),
    of(8, "7th_kitchen_corner_oak", "Meuble d'angle, chêne", Kitchen, Floor, [90, 90, 90], |m| kitchen::corner(m, OAK)),
    of(9, "7th_kitchen_sink_pale", "Évier et robinet, blanc", Kitchen, Floor, [80, 60, 90], |m| kitchen::sink(m, PALE)),
    of(10, "7th_kitchen_sink_oak", "Évier et robinet, chêne", Kitchen, Floor, [80, 60, 90], |m| kitchen::sink(m, OAK)),
    of(11, "7th_kitchen_hob_pale", "Plaque et four, blanc", Kitchen, Floor, [60, 60, 90], |m| kitchen::hob(m, PALE)),
    of(12, "7th_kitchen_hob_oak", "Plaque et four, chêne", Kitchen, Floor, [60, 60, 90], |m| kitchen::hob(m, OAK)),
    of(13, "7th_kitchen_tall_pale", "Colonne de cuisine, blanche", Kitchen, Floor, [60, 60, 210], |m| kitchen::tall(m, PALE)),
    of(14, "7th_kitchen_tall_oak", "Colonne de cuisine, chêne", Kitchen, Floor, [60, 60, 210], |m| kitchen::tall(m, OAK)),
    of(15, "7th_kitchen_wall_60_pale", "Meuble haut 60 cm, blanc", Kitchen, Wall, [60, 36, 70], |m| kitchen::wall(m, PALE, 60.0)),
    of(16, "7th_kitchen_wall_60_oak", "Meuble haut 60 cm, chêne", Kitchen, Wall, [60, 36, 70], |m| kitchen::wall(m, OAK, 60.0)),
    of(17, "7th_kitchen_wall_80_pale", "Meuble haut 80 cm, blanc", Kitchen, Wall, [80, 36, 70], |m| kitchen::wall(m, PALE, 80.0)),
    of(18, "7th_kitchen_wall_80_oak", "Meuble haut 80 cm, chêne", Kitchen, Wall, [80, 36, 70], |m| kitchen::wall(m, OAK, 80.0)),
    of(19, "7th_kitchen_hood", "Hotte", Kitchen, Wall, [60, 48, 80], kitchen::hood),
    of(20, "7th_kitchen_island_pale", "Îlot de cuisine, blanc", Kitchen, Floor, [160, 90, 90], |m| kitchen::island(m, PALE)),
    of(21, "7th_kitchen_island_oak", "Îlot de cuisine, chêne", Kitchen, Floor, [160, 90, 90], |m| kitchen::island(m, OAK)),
    of(22, "7th_kitchen_dishwasher", "Lave-vaisselle", Kitchen, Floor, [60, 60, 90], kitchen::dishwasher),
    of(23, "7th_kitchen_washer", "Lave-linge", Kitchen, Floor, [60, 60, 86], kitchen::washer),
    of(FRIDGE_N, "7th_kitchen_fridge", "Frigo à remplir", Kitchen, Floor, [70, 68, 190], |m| kitchen::fridge(m, false)),
    of(25, "7th_kitchen_tap", "Robinet de cuisine", Kitchen, Small, [14, 24, 32], kitchen::lone_tap),
    of(26, "7th_kitchen_fruit", "Coupe de fruits", Kitchen, Small, [28, 28, 15], kitchen::fruit),
    of(40, "7th_bath_toilet", "Toilettes", Bathroom, Floor, [38, 68, 80], bath::toilet),
    of(41, "7th_bath_bidet", "Bidet", Bathroom, Floor, [38, 56, 40], bath::bidet),
    of(42, "7th_bath_basin", "Lavabo sur colonne", Bathroom, Floor, [56, 46, 86], bath::washbasin),
    of(43, "7th_bath_vanity", "Meuble vasque et miroir", Bathroom, Floor, [80, 48, 188], bath::vanity),
    of(44, "7th_bath_vanity_low", "Meuble vasque", Bathroom, Floor, [80, 48, 86], bath::vanity_low),
    of(45, "7th_bath_cabinet", "Armoire de toilette à miroir", Bathroom, Wall, [76, 15, 70], bath::cabinet),
    of(46, "7th_bath_mirror", "Miroir mural", Bathroom, Wall, [60, 3, 90], bath::mirror),
    of(47, "7th_bath_mirror_round", "Miroir rond", Bathroom, Wall, [70, 3, 70], bath::round_mirror),
    of(48, "7th_bath_tub", "Baignoire", Bathroom, Floor, [170, 76, 58], bath::bath),
    of(49, "7th_bath_tub_oval", "Baignoire ovale", Bathroom, Floor, [170, 80, 62], bath::oval_bath),
    of(50, "7th_bath_shower", "Douche", Bathroom, Floor, [90, 90, 206], bath::shower),
    of(51, "7th_bath_towels", "Sèche-serviettes", Bathroom, Wall, [50, 10, 90], bath::towel_rail),
    of(52, "7th_bath_basket", "Panier à linge", Bathroom, Floor, [44, 38, 62], bath::basket),
    of(53, "7th_bath_mat", "Tapis de bain", Bathroom, Floor, [80, 50, 2], bath::mat),
    of(54, "7th_bath_paper", "Papier toilette", Bathroom, Wall, [16, 12, 12], bath::paper),
    of(55, "7th_bath_soap", "Savon et brosses à dents", Bathroom, Small, [20, 10, 18], bath::soap),
    of(70, "7th_plant_monstera", "Grande plante à feuilles larges", Decoration, Floor, [120, 120, 116], plants::monstera),
    of(71, "7th_plant_palm", "Palmier d'intérieur", Decoration, Floor, [130, 130, 200], plants::palm),
    of(72, "7th_plant_snake", "Plante à longues feuilles", Decoration, Floor, [36, 36, 80], plants::snake),
    of(73, "7th_plant_cactus", "Grand cactus", Decoration, Floor, [42, 36, 124], plants::cactus),
    of(74, "7th_plant_ficus", "Petit arbre en pot", Decoration, Floor, [90, 90, 182], plants::ficus),
    of(75, "7th_plant_hanging", "Plante suspendue", Decoration, Ceiling, [46, 46, 98], plants::hanging),
    of(76, "7th_plant_small", "Petite plante verte", Decoration, Small, [28, 28, 26], plants::small),
    of(77, "7th_plant_cactus_small", "Petit cactus", Decoration, Small, [14, 14, 22], plants::small_cactus),
    of(78, "7th_plant_aloe", "Aloès", Decoration, Small, [26, 26, 32], plants::aloe),
    of(79, "7th_plant_herbs", "Herbes de cuisine", Decoration, Small, [46, 20, 26], plants::herbs),
    of(80, "7th_plant_flowers", "Bouquet de fleurs", Decoration, Small, [28, 28, 46], plants::flowers),
    of(81, "7th_plant_planter", "Jardinière fleurie", Decoration, Floor, [100, 30, 60], plants::planter),
    of(82, "7th_plant_bamboo", "Bambou en pot", Decoration, Floor, [70, 70, 180], plants::bamboo),
];

const FRIDGE_N: u32 = 24;
pub const FRIDGE: u64 = OURS | FRIDGE_N as u64;

/// Whether the key is one of ours, be it one of a newer program.
pub fn is_ours(key: u64) -> bool {
    key & HEAD == OURS
}

/// The same object as it is while it is open, or itself.
pub fn open(key: u64) -> u64 {
    if key == FRIDGE { key | OPEN } else { key }
}

/// For the catalogue.
pub(crate) fn objects() -> impl Iterator<Item = Object> {
    LIST.iter().map(|m| Object { key: OURS | u64::from(m.n), model: m.model, name: m.name, category: m.category, place: m.place, size: m.size })
}

/// What it looks like; None for a key of a newer program, or none of ours.
pub fn mesh(key: u64) -> Option<&'static Mesh> {
    static ALL: OnceLock<HashMap<u64, Mesh>> = OnceLock::new();
    let all = || {
        let drawn = |draw: &dyn Fn(&mut Mesh)| {
            let mut m = Mesh::default();
            draw(&mut m);
            m
        };
        let mut all: HashMap<u64, Mesh> = LIST.iter().map(|m| (OURS | u64::from(m.n), drawn(&m.draw))).collect();
        all.insert(FRIDGE | OPEN, drawn(&|m| kitchen::fridge(m, true)));
        all
    };
    ALL.get_or_init(all).get(&key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::{self, find};
    use crate::plan::{Item, Plan};

    #[test]
    fn each_is_built_in_the_room_it_says_it_takes() {
        for o in objects() {
            let m = mesh(o.key).unwrap_or_else(|| panic!("{} is not drawn", o.model));
            assert!((10..=MOST_FACES).contains(&m.faces.len()), "{}: {} faces", o.model, m.faces.len());
            let [low, high] = m.bounds();
            let [w, d, h] = o.size.map(f64::from);
            let (from, to) = match o.place {
                Place::Floor | Place::Small => ([-w / 2.0, -d / 2.0, 0.0], [w / 2.0, d / 2.0, h]),
                Place::Wall => ([-w / 2.0, -d, -h / 2.0], [w / 2.0, 0.0, h / 2.0]),
                Place::Ceiling => ([-w / 2.0, -d / 2.0, -h], [w / 2.0, d / 2.0, 0.0]),
            };
            // A tap stands over its worktop; the leaves of a large plant give way.
            let over = if o.model.contains("sink") { 32.0 } else if o.category == Bathroom { 20.0 } else { 3.0 };
            let leaf = if o.category == Decoration && o.place == Floor { 42.0 } else { 4.0 };
            for i in 0..3 {
                let more = if i == 2 { over } else { leaf };
                assert!(low[i] >= from[i] - if i == 2 { 1.0 } else { leaf } && high[i] <= to[i] + more, "{} along {i}: {low:?} {high:?} for {from:?} {to:?}", o.model);
                assert!(high[i] - low[i] >= (to[i] - from[i]) * 0.6, "{} along {i}: smaller than it says", o.model);
            }
            // Nothing is through the wall it stands against, or under the floor.
            if o.category == Kitchen || o.category == Bathroom {
                assert!(high[1] <= to[1] + 0.1, "{}: {}", o.model, high[1]);
            }
            for [a, b] in &m.boxes {
                assert!((0..3).all(|i| a[i] < b[i] && a[i] >= from[i] - 1.0 && b[i] <= to[i] + 1.0), "{}: {a:?} {b:?}", o.model);
            }
            assert!(m.boxes.len() <= 5);
            for f in &m.faces {
                assert!(f.at.iter().chain(&f.normal).flatten().all(|v| v.is_finite()));
                assert!(f.normal.iter().all(|n| (mesh::dot(*n, *n) - 1.0).abs() < 1e-6), "{}", o.model);
                // Turns to its left for who has its light towards them.
                let n = f.normal.into_iter().fold([0.0; 3], mesh::add);
                assert!(mesh::dot(f.way(), n) >= 0.0, "{}", o.model);
            }
        }
    }

    /// Through the middle of it in many directions, one comes out as often as one goes in, but for
    /// sides against a wall, on the floor or on a worktop: no hole shows the room behind it.
    #[test]
    fn what_stands_free_is_closed() {
        for model in ["7th_kitchen_washer", "7th_bath_tub", "7th_bath_tub_oval", "7th_bath_bidet"] {
            let m = mesh(catalogue::all().iter().find(|o| o.model == model).unwrap().key).unwrap();
            let [low, high] = m.bounds();
            for k in 0..200 {
                let (a, b) = (f64::from(k).sin() * 0.45, f64::from(k * 7).cos() * 0.45);
                let at = [(low[0] + high[0]) * 0.5 + a * (high[0] - low[0]), (low[1] + high[1]) * 0.5 + b * (high[1] - low[1])];
                // Straight down: the first thing met looks up.
                let first = m.faces.iter().filter_map(|f| {
                    let edge = |p: mesh::P3, q: mesh::P3| (q[0] - p[0]) * (at[1] - p[1]) - (q[1] - p[1]) * (at[0] - p[0]);
                    let side = [0, 1, 2, 3].map(|i| edge(f.at[i], f.at[(i + 1) % 4]));
                    let in_it = side.iter().all(|v| *v >= 0.0) || side.iter().all(|v| *v <= 0.0);
                    let z = f.at.iter().map(|p| p[2]).sum::<f64>() / 4.0;
                    in_it.then_some((z, f.way()[2]))
                }).max_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((z, up)) = first {
                    assert!(up > -1e-6, "{model}: seen from above at {at:?}, {z} looks down");
                }
            }
        }
    }

    #[test]
    fn a_plan_with_them_comes_back_the_same_and_older_programs_take_it() {
        let items: Vec<Item> = objects().enumerate().map(|(i, o)| Item { model: o.key, at: [i as i32 * 10 - 250, 0, 0], turn: 30 }).collect();
        let p = Plan { items, ..Default::default() };
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Plan>(&text).unwrap(), p);
        // What a server of before looks at: some model, in its place. No finish of theirs is new.
        assert!(p.check().is_ok(), "{:?}", p.check());
        assert!(p.items.iter().all(|i| i.model != 0));
        // One of a newer program than this is taken too, and draws nothing.
        let newer = OURS | 999;
        assert!(is_ours(newer) && mesh(newer).is_none() && find(newer).is_none());
        let p = Plan { items: vec![Item { model: newer, at: [0; 3], turn: 0 }], ..Default::default() };
        assert!(p.check().is_ok() && !crate::shape::build(&p).parts.is_empty());
    }

    #[test]
    fn no_object_of_the_game_has_a_key_of_ours_and_no_number_is_given_twice() {
        assert!(catalogue::games().iter().all(|o| !is_ours(o.key)));
        let mut all: Vec<u32> = LIST.iter().map(|m| m.n).collect();
        all.dedup();
        assert_eq!(all.len(), LIST.len());
        assert!(LIST.windows(2).all(|w| w[0].n < w[1].n), "in order, each once");
        assert_eq!(find(FRIDGE).unwrap().model, "7th_kitchen_fridge");
        assert!(mesh(open(FRIDGE)).is_some() && open(FRIDGE) != FRIDGE && open(7) == 7);
    }
}
