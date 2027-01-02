//! What furniture is good for: the places where one sits, lies or stands at each object of the
//! catalogue, told by its model alone, and what the game has a body do there. The animations are
//! the game's own "scenarios"; their numbers are in Kerosene's list (MIT, ACDevkit), by way of
//! FasterMP. The game has none for a shower: [`SHOWER`] is the closest, someone who rubs their arms
//! and shoulders.

use serde::{Deserialize, Serialize};

use crate::catalogue;
use crate::edit::Size;
use crate::made::uses::{self, EATS};
use crate::plan::{Hole, Item, Opening, Wall};

pub mod seat;

/// What one does at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    Sit,
    Lie,
    Sleep,
    Wash,
    Look,
    Lean,
    Train,
    Dance,
    /// At a tap.
    Hands,
    Drink,
    /// Nowhere in particular: what one has in hand.
    Eat,
    Bath,
    /// These two open a screen, and hold nobody.
    Cook,
    Fridge,
}

/// How the body is held there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Its hips on a seat.
    Seat,
    /// Sitting on a floor, its legs before it.
    Low,
    /// Its back on a mattress.
    Flat,
    /// On the floor of the storey, whatever it does there.
    Floor,
}

impl Does {
    /// What the key does.
    pub fn verb(self) -> &'static str {
        match self {
            Does::Sit => "S'asseoir",
            Does::Lie => "S'allonger",
            Does::Sleep => "Dormir",
            Does::Wash => "Prendre une douche",
            Does::Look => "Se regarder dans le miroir",
            Does::Lean => "S'accouder",
            Does::Train => "S'entraîner",
            Does::Dance => "Danser",
            Does::Hands => "Se laver les mains",
            Does::Drink => "Boire",
            Does::Eat => "Manger",
            Does::Bath => "Prendre un bain",
            Does::Cook => "Cuisiner",
            Does::Fridge => "Ouvrir le frigo",
        }
    }

    /// What the same key does once there.
    pub fn end(self) -> &'static str {
        match self {
            Does::Sit | Does::Lie | Does::Sleep => "Se lever",
            Does::Wash => "Sortir de la douche",
            Does::Bath => "Sortir du bain",
            _ => "Arrêter",
        }
    }

    /// For who furnishes.
    fn says(self) -> &'static str {
        match self {
            Does::Sit => "On peut s'y asseoir",
            Does::Lie => "On peut s'y allonger",
            Does::Sleep => "On peut y dormir",
            Does::Wash => "On peut y prendre une douche",
            Does::Look => "On peut s'y regarder",
            Does::Lean => "On peut s'y accouder",
            Does::Train => "On peut s'y entraîner",
            Does::Dance => "On peut danser devant",
            Does::Hands => "On peut s'y laver les mains",
            Does::Drink => "On peut y boire",
            Does::Eat => "On peut y manger",
            Does::Bath => "On peut y prendre un bain",
            Does::Cook => "On peut y cuisiner ce qu'il y a dans le frigo",
            Does::Fridge => "Il s'ouvre : on y range à boire et à manger",
        }
    }

    pub fn held(self) -> Held {
        match self {
            Does::Sit => Held::Seat,
            Does::Bath => Held::Low,
            Does::Lie | Does::Sleep => Held::Flat,
            _ => Held::Floor,
        }
    }

    /// Opens a screen: the body stays the player's.
    pub fn opens(self) -> bool {
        matches!(self, Does::Cook | Does::Fridge)
    }
}

/// One of the game's scenarios, by its number for a woman and for a man; 0: there is none.
#[derive(Debug, PartialEq, Eq)]
pub struct Move {
    /// For the log.
    pub name: &'static str,
    pub female: u32,
    pub male: u32,
}

impl Move {
    pub fn of(&self, male: bool) -> Option<u32> {
        Some(if male { self.male } else { self.female }).filter(|h| *h != 0)
    }
}

pub(crate) const fn both(name: &'static str, hash: u32) -> Move {
    Move { name, female: hash, male: hash }
}

pub(crate) const fn her(name: &'static str, female: u32) -> Move {
    Move { name, female, male: 0 }
}

pub(crate) const fn his(name: &'static str, male: u32) -> Move {
    Move { name, female: 0, male }
}

// The first of each is what one does at first.
static CHAIR: [Move; 5] = [
    both("chair", 0x3168_E410),
    both("chair 2", 0xCE25_30B4),
    both("chair slumped", 0xBC8E_CB21),
    both("chair bored", 0x037D_369F),
    both("chair read book", 0x0F8B_1DBB),
];
static ARMCHAIR: [Move; 4] = [
    both("armchair", 0x1EDC_8D07),
    both("armchair bored", 0x1E09_70E9),
    both("sofa middle watch tv", 0xA16B_AC02),
    both("chair read book", 0x0F8B_1DBB),
];
static OFFICE: [Move; 3] = [both("officechair", 0xBC6C_3E39), both("officechair at table", 0xCEDD_B381), both("chair at desk computer", 0xEA94_426F)];
static STOOL: [Move; 3] = [both("bar stool", 0x6AA8_ED08), both("bar stool 2", 0xCAC6_16B9), both("bar stool 3", 0x1A75_1DE6)];
static LOW: [Move; 1] = [both("chair no back", 0x27CE_4DE8)];
static BENCH: [Move; 4] = [
    both("bench", 0xD764_A948),
    both("bench 2", 0x4867_E9C3),
    both("bench bored", 0xF8E3_AE4C),
    both("bench feet up", 0x051A_B0CF),
];
static BENCH_NO_BACK: [Move; 3] = [both("bench no back", 0x1A1B_46E1), both("bench no back 2", 0x7CFB_B958), both("bench no back read book", 0x0A14_3E92)];
static SOFA_LEFT: [Move; 3] = [both("sofa left", 0x6E4D_81EE), both("sofa left bored", 0x29CA_37CC), both("sofa middle watch tv", 0xA16B_AC02)];
static SOFA_MIDDLE: [Move; 3] = [both("sofa middle", 0xDCB8_1ADD), both("sofa middle bored", 0x966C_6544), both("sofa middle watch tv", 0xA16B_AC02)];
static SOFA_RIGHT: [Move; 3] = [both("sofa right", 0xE401_DEB2), both("sofa right bored", 0x3934_354A), both("sofa right watch tv", 0x2ED3_9A75)];
static DECK: [Move; 1] = [both("beach chair", 0x3A7A_D3F6)];
static WEIGHTS_BENCH: [Move; 2] = [both("bench no back", 0x1A1B_46E1), his("bench curls", 0xCE5D_1B62)];
static BED: [Move; 5] = [
    both("ground sleep pillow", 0xCFA7_64BC),
    both("ground on back", 0xC244_946D),
    both("ground on left", 0x6F79_7360),
    both("ground on right", 0x26BC_B2F2),
    both("ground facedown sleep", 0xCCB8_0502),
];
static CABANA_LEFT: [Move; 3] = [both("cabana left on back", 0x4563_1E3C), both("cabana left on left", 0x0279_8CD9), both("cabana left on right", 0x0EC4_A567)];
static CABANA_RIGHT: [Move; 3] = [both("cabana right on back", 0x56DD_3291), both("cabana right on left", 0x77B2_2742), both("cabana right on right", 0xF2B9_D1CF)];
static LOUNGER: [Move; 5] = [
    both("beach chair sunbathe", 0x1817_1368),
    both("beach chair sunbathe 2", 0xDE4B_0E24),
    both("beach chair read book", 0x1623_19AD),
    both("beach chair flat faceup", 0xAED6_A34C),
    both("beach chair flat facedown", 0x256E_182A),
];
pub(crate) static SHOWER: [Move; 2] = [both("apply sun lotion", 0x663E_823F), both("wait", 0x2780_0188)];
pub(crate) static MIRROR: [Move; 3] = [both("mirror tall", 0x9A39_4245), her("mirror over sink", 0x1F80_8E07), both("mirror selfie", 0x4902_EAC8)];
pub(crate) static COUNTER: [Move; 2] = [both("lean counter", 0xE713_B2CA), both("lean counter texting", 0xBCD3_62C5)];
static MAT: [Move; 5] = [
    both("yoga", 0xEF7C_9ECA),
    both("situps", 0x30CF_8238),
    both("meditate", 0x49A7_A885),
    her("stretch", 0x6559_1ABB),
    his("stretch arms", 0xD9FB_3C93),
];
static BARBELL: [Move; 3] = [his("barbell curls", 0xF468_EA13), her("stretch", 0x6559_1ABB), his("stretch arms", 0xD9FB_3C93)];
static DUMBBELL: [Move; 3] = [his("dumbbell raises", 0xEC7A_3741), her("stretch", 0x6559_1ABB), his("dumbbell shrug", 0x21DB_11A2)];
static DANCES: [Move; 4] = [both("dance hiphop", 0x2D4B_22B4), both("dance techno", 0x7785_B0CE), both("dance rock", 0x6BDD_E801), both("dance latin", 0x562C_B17D)];

/// How a place is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Known {
    /// From the object's size alone.
    #[default]
    Guessed,
    /// The height alone was measured in the game.
    Height,
    Measured,
    /// Told exactly by who made the object: never measured.
    Stated,
}

/// What a seat has around the hips of who sits there, in centimetres along the way one looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Room {
    /// How far behind them the front face of its back is, at their height and at the shoulders';
    /// `None`: it has no back. Of a bed, the head of it.
    pub back: Option<[i32; 2]>,
    /// The top of that back, over the seat.
    pub top: i32,
    /// How far before them the seat ends; 0: not known.
    pub front: i32,
    /// How far before them what fills the room under the seat begins; `None`: there is room for feet.
    pub base: Option<i32>,
    pub known: Known,
}

/// A place at an object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub does: Does,
    /// Where the seat or the mattress carries the body, in centimetres; on the floor, where one
    /// stands.
    pub at: [i32; 3],
    /// Which way one looks, sitting up when lying: 0 as an object's front (y below 0), degrees to
    /// the left.
    pub turn: i32,
    pub moves: &'static [Move],
    pub room: Room,
}

/// Sorts of furniture, as their places are found.
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    /// One seat with a back.
    Seat(&'static [Move]),
    /// A seat without a back: all of its height.
    Block(&'static [Move]),
    Stool,
    Deck,
    /// So many side by side; 0: as many as go in its width.
    Sofa(i32),
    Bench,
    BenchNoBack,
    WeightBench,
    Bed,
    Cabana,
    Lounger,
    /// Stood in.
    Shower,
    /// Done on it.
    Mat,
    /// Stood before, at so many centimetres, looking at it.
    Before(Does, i32, &'static [Move]),
    Counter,
}

/// How models begin, after `prop_am_`: the first that fits counts.
const SORTS: [(&str, Sort); 31] = [
    ("sofa_corner_", Sort::Sofa(3)),
    ("sofa_ratan_corner_", Sort::Sofa(3)),
    ("sofa_", Sort::Sofa(0)),
    ("chair_arm_", Sort::Seat(&ARMCHAIR)),
    ("chair_leather_", Sort::Seat(&ARMCHAIR)),
    ("chair_barber_", Sort::Seat(&ARMCHAIR)),
    ("chair_office_", Sort::Seat(&OFFICE)),
    ("chair_stool_", Sort::Stool),
    ("stool_", Sort::Block(&LOW)),
    ("swissball_", Sort::Block(&LOW)),
    ("chair_deck_", Sort::Deck),
    ("chair_", Sort::Seat(&CHAIR)),
    ("bench_int_", Sort::BenchNoBack),
    ("bench_wood_", Sort::BenchNoBack),
    ("bench_", Sort::Bench),
    ("weight_bench_", Sort::WeightBench),
    ("bed_", Sort::Bed),
    ("mattress_", Sort::Bed),
    ("lounger_bed_", Sort::Cabana),
    ("lounger_", Sort::Lounger),
    ("beach_shower_", Sort::Shower),
    ("gym_mat_", Sort::Mat),
    ("yogamat_", Sort::Mat),
    ("jewel_mirror_", Sort::Before(Does::Look, 55, &MIRROR)),
    ("barbell_", Sort::Before(Does::Train, 45, &BARBELL)),
    ("dumbbell_", Sort::Before(Does::Train, 45, &DUMBBELL)),
    ("dj_desk_", Sort::Before(Does::Dance, 100, &DANCES)),
    ("stereo_", Sort::Before(Does::Dance, 100, &DANCES)),
    ("counter_", Sort::Counter),
    ("fridge_", Sort::Before(Does::Fridge, 45, &EATS)),
    ("hotel_fridge_", Sort::Before(Does::Fridge, 45, &EATS)),
];

fn sort(model: &str) -> Option<Sort> {
    let name = model.strip_prefix("prop_am_")?;
    SORTS.iter().find(|s| name.starts_with(s.0)).map(|s| s.1)
}

/// Whether anything can be done at an object of this model.
pub fn is_used(model: u64) -> bool {
    catalogue::find(model).is_some_and(|o| sort(o.model).is_some() || !uses::spots(o.model).is_empty())
}

/// The animation of each seat of a sofa, from the left.
fn sofa(i: usize, n: usize) -> &'static [Move] {
    match i {
        _ if n == 1 => &ARMCHAIR,
        0 => &SOFA_LEFT,
        i if i == n - 1 => &SOFA_RIGHT,
        _ => &SOFA_MIDDLE,
    }
}

/// How many seats the model's name says.
fn named(model: &str) -> Option<i32> {
    model.rsplit('_').next()?.strip_suffix('s')?.parse().ok()
}

/// From the front face of a back to the hips: half a pelvis, and clothes.
const BEFORE_BACK: i32 = 20;
/// From the hips to the seat's front edge at most, or the feet do not reach the floor before it.
const THIGH: i32 = 42;

/// The places of an object, from its own point and turned with it: x to its left as it looks, y
/// behind it. For [`Held::Floor`] the height is not said: the floor's.
fn own(model: &str, size: &Size) -> Vec<Spot> {
    let Some(sort) = sort(model) else { return uses::spots(model) };
    let (low, high) = (size.min, size.max);
    let [wide, deep, tall] = [0, 1, 2].map(|k| high[k] - low[k]);
    let [mid_x, mid_y] = [0, 1].map(|k| (low[k] + high[k]) / 2);
    // Feet above the object's lowest point.
    let at = |x: i32, y: i32, z: i32| [x, y, low[2] + z];
    let spot = |does, at, moves| Spot { does, at, turn: 0, moves, room: Room::default() };
    let half = |least: i32, most: i32| (tall / 2).clamp(least, most).min(tall);
    let seat = |least: i32, most: i32| (tall * 53 / 100).clamp(least, most).min(tall);
    // A chair's back is thin. A sofa's, its cushions with it, takes a third of its depth, and what
    // is under the seat is full: one sits far enough forward for the feet to be before it.
    let sits = |x: i32, z: i32, deep: i32, soft: bool, moves| {
        let thick = if soft { (deep * 33 / 100).clamp(15, 38) } else { (deep * 12 / 100).clamp(5, 12) };
        let from = (thick + BEFORE_BACK).max(deep - THIGH).min(deep - 18);
        let front = deep - from;
        let room = Room { back: Some([from - thick, from - thick + 2]), top: tall - z, front, base: soft.then_some(front - 5), known: Known::Guessed };
        Spot { room, ..spot(Does::Sit, at(x, high[1] - from, z), moves) }
    };
    // Side by side along the width, from the left as one sits there, arms left out.
    let along = |n: i32, arms: i32| {
        let room = wide - 2 * arms;
        (0..n).map(move |i| mid_x + room / 2 - room * (2 * i + 1) / (2 * n))
    };
    let bench = |z: i32| along((wide / 60).max(1), 5).map(|x| sits(x, z, deep, false, &BENCH)).collect();
    let two = |does, y: i32, z: i32, moves: [&'static [Move]; 2]| {
        let n = if wide >= 120 { 2 } else { 1 };
        along(n, 0).zip(moves).map(|(x, m)| spot(does, at(x, y, z), m)).collect()
    };
    // Lying, the head is towards the back and the hips a good metre before it.
    let hips = high[1] - (deep / 2).max(100).min(deep - 20);
    match sort {
        Sort::Seat(moves) => vec![sits(mid_x, seat(42, 48), deep.min(100), *moves == ARMCHAIR[..], moves)],
        Sort::Block(moves) => vec![spot(Does::Sit, at(mid_x, mid_y, tall), moves)],
        Sort::Stool => {
            // One higher than a bar's has a back.
            let seat = if tall > 82 { (tall * 72 / 100).clamp(60, 80) } else { tall };
            vec![spot(Does::Sit, at(mid_x, mid_y, seat), if seat < 55 { &LOW } else { &STOOL })]
        }
        Sort::Deck => vec![spot(Does::Sit, at(mid_x, mid_y + deep / 10, 35.min(tall)), &DECK)],
        Sort::Sofa(n) => {
            let n = if n > 0 { n } else { named(model).unwrap_or((wide / 85).max(1)) };
            // Of one with a corner, only the side along its back is known to be a seat.
            along(n, (wide / 11).clamp(8, 20)).enumerate().map(|(i, x)| sits(x, seat(40, 48), deep.min(100), true, sofa(i, n as usize))).collect()
        }
        Sort::Bench => bench(seat(42, 48)),
        // One that is high has a back after all.
        Sort::BenchNoBack if tall > 62 => bench(45),
        Sort::BenchNoBack => along((wide / 60).max(1), 5).map(|x| spot(Does::Sit, at(x, mid_y, tall), &BENCH_NO_BACK)).collect(),
        Sort::WeightBench => vec![spot(Does::Sit, at(mid_x, low[1] + 35.min(deep / 2), half(38, 46)), &WEIGHTS_BENCH)],
        // What is higher than a mattress is the head of the bed.
        Sort::Bed => two(Does::Sleep, hips, if tall > 70 { half(45, 60) } else { tall }, [&BED, &BED]),
        Sort::Cabana => two(Does::Lie, hips, half(35, 45), [&CABANA_LEFT, &CABANA_RIGHT]),
        Sort::Lounger => vec![spot(Does::Lie, at(mid_x, hips, if tall > 45 { half(30, 38) } else { tall }), &LOUNGER)],
        Sort::Shower => vec![spot(Does::Wash, [mid_x, mid_y - deep / 8, 0], &SHOWER)],
        Sort::Mat => vec![Spot { turn: if wide > deep { 90 } else { 0 }, ..spot(Does::Train, [mid_x, mid_y, 0], &MAT) }],
        Sort::Before(does, far, moves) => vec![Spot { turn: 180, ..spot(does, [mid_x, low[1] - far, 0], moves) }],
        Sort::Counter => along((wide / 90).max(1), 0).map(|x| Spot { turn: 180, ..spot(Does::Lean, [x, low[1] - 25, 0], &COUNTER) }).collect(),
    }
}

/// Every object of use, by its key and its model.
#[cfg(test)]
pub(crate) fn all_used() -> impl Iterator<Item = (u64, &'static str)> {
    catalogue::all().iter().filter(|o| is_used(o.key)).map(|o| (o.key, o.model))
}

/// The places of an object where it stands on its storey: `at` from the plan's own point and the
/// storey's floor, `turn` as an object's.
pub fn spots(item: &Item, size: &Size) -> Vec<Spot> {
    catalogue::find(item.model).map_or(Vec::new(), |o| stand(item, own(o.model, size)))
}

/// The places given from an object's own point, as [`seat::Found`] has them, where it stands.
pub fn stand(item: &Item, mut all: Vec<Spot>) -> Vec<Spot> {
    let (sin, cos) = (item.turn as f64).to_radians().sin_cos();
    for s in &mut all {
        let [x, y] = [s.at[0] as f64, s.at[1] as f64];
        let up = s.at[2] + if s.does.held() == Held::Floor { 0 } else { item.at[2] };
        s.at = [item.at[0] + (x * cos - y * sin).round() as i32, item.at[1] + (x * sin + y * cos).round() as i32, up];
        s.turn = crate::edit::round_turn((s.turn + item.turn) as f64) as i32;
    }
    all
}

/// Whether a wall of the storey stands between two points, with no way through it there.
pub fn walled(walls: &[Wall], openings: &[Opening], from: [i32; 2], to: [i32; 2]) -> bool {
    let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    let way = |a: [i32; 2], b: [i32; 2]| [(b[0] - a[0]) as f64, (b[1] - a[1]) as f64];
    let go = way(from, to);
    walls.iter().enumerate().any(|(i, w)| {
        let (along, there) = (way(w.a, w.b), way(from, w.a));
        let all = cross(go, along);
        // How far along the way, and along the wall, they meet: 0 to 1 of each.
        let (k, m) = (cross(there, along) / all, cross(there, go) / all);
        if all == 0.0 || !(0.0..=1.0).contains(&k) || !(0.0..=1.0).contains(&m) {
            return false;
        }
        let at = m * along[0].hypot(along[1]);
        !openings.iter().any(|o| o.wall == i && o.kind != Hole::Window && (at - o.at as f64).abs() < o.wide as f64 / 2.0)
    })
}

/// What can be done at an object, in one line for who furnishes; `None`: nothing.
pub fn says(model: u64) -> Option<String> {
    let o = catalogue::find(model)?;
    let all = own(o.model, &Size::guess_of(model));
    let does = all.first()?.does;
    let n = all.iter().filter(|s| s.does == does).count();
    let places = if n > 1 { format!(" : {n} places") } else { String::new() };
    let also = all.iter().find(|s| s.does != does).map_or("", |s| match s.does {
        Does::Drink => " et y boire",
        Does::Look => " et se regarder",
        _ => "",
    });
    Some(format!("{}{places}{also}", does.says()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::{all, find, key};

    fn at(model: &str) -> Vec<Spot> {
        own(model, &Size::guess_of(key_of(model)))
    }

    fn key_of(model: &str) -> u64 {
        all().iter().find(|o| o.model == model).unwrap().key
    }

    #[test]
    fn all_that_is_called_a_seat_or_a_bed_can_be_used() {
        let seats = ["Canapé", "Grand canapé", "Fauteuil", "Chaise", "Tabouret", "Banc", "Banquette", "Transat"];
        let beds = ["Lit", "Grand lit", "Matelas", "Bain de soleil"];
        let is = |name: &str, words: &[&str]| words.iter().any(|w| name == *w || name.strip_prefix(w).is_some_and(|r| r.starts_with(' ')));
        let mut n = (0, 0);
        for o in all() {
            let does = at(o.model).first().map(|s| s.does.held());
            if is(o.name, &seats) {
                assert_eq!(does, Some(Held::Seat), "{o:?}");
                n.0 += 1;
            } else if is(o.name, &beds) {
                assert_eq!(does, Some(Held::Flat), "{o:?}");
                n.1 += 1;
            }
            assert_eq!(does.is_some(), is_used(o.key) && says(o.key).is_some(), "{o:?}");
        }
        assert!(n.0 > 190 && n.1 > 30, "{n:?}");
        for not in ["prop_am_dog_bed_01a", "prop_am_bedtray_01a", "prop_am_bedpillow_01b", "prop_am_workbench_metal_01a", "prop_am_birdbath_01a", "prop_am_light_floor_arc_01a"] {
            assert!(find(key(not)).is_some() && !is_used(key(not)), "{not}");
        }
        assert!(all().iter().any(|o| o.name.contains("Douche") && at(o.model)[0].does == Does::Wash));
    }

    #[test]
    fn a_place_is_in_its_object_or_just_before_it_at_a_height_one_sits_at() {
        for o in all() {
            let size = Size::guess_of(o.key);
            let spots = own(o.model, &size);
            for s in &spots {
                let out = |k: usize| (size.min[k] - s.at[k]).max(s.at[k] - size.max[k]);
                match s.does.held() {
                    Held::Seat => {
                        assert!(out(0) <= 0 && out(1) <= 0 && (30..=80).contains(&s.at[2]) && s.at[2] <= size.max[2], "{} {s:?}", o.model);
                    }
                    Held::Flat => {
                        // Room for the head behind the hips, and for the knees before them.
                        assert!(out(0) <= -30 && size.max[1] - s.at[1] >= 85 && s.at[1] - size.min[1] >= 45, "{} {s:?}", o.model);
                        assert!((20..=65).contains(&s.at[2]) && s.at[2] <= size.max[2], "{} {s:?}", o.model);
                    }
                    // In a bath: its back at one end, its legs along it.
                    Held::Low => assert!(s.at[2] < 20 && out(0) <= -35 && out(1) <= -30, "{} {s:?}", o.model),
                    Held::Floor => assert!((0..=5).contains(&s.at[2]) && out(0) <= 0 && out(1) <= 100, "{} {s:?}", o.model),
                }
            }
            for (i, a) in spots.iter().enumerate() {
                let near = |b: &Spot| (a.at[0] - b.at[0]).abs() < 45 && (a.does == b.does || a.at != b.at);
                assert!(!spots[..i].iter().any(near), "{}: no one sits on another's knees", o.model);
            }
            // Someone of either sex always has something to do there, first of all.
            for male in [false, true] {
                assert!(spots.iter().all(|s| s.moves.iter().any(|m| m.of(male).is_some())), "{}", o.model);
            }
        }
    }

    #[test]
    fn a_wall_is_between_but_not_where_a_door_is() {
        let wall = Wall { a: [-400, 0], b: [400, 0], thick: 15, left: 0, right: 0, ..Default::default() };
        let hole = |kind| Opening { wall: 0, kind, style: 0, at: 400, wide: 100, sill: 0, high: 210, ..Opening::default() };
        let is = |holes: &[Opening], from, to| walled(&[wall], holes, from, to);
        assert!(is(&[], [0, -50], [0, 50]) && !is(&[], [0, -50], [90, -20]) && !is(&[], [0, -50], [90, -50]));
        assert!(!is(&[], [450, -50], [450, 50]), "around its end");
        assert!(!is(&[hole(Hole::Door)], [0, -50], [30, 50]) && is(&[hole(Hole::Door)], [70, -50], [70, 50]));
        assert!(is(&[hole(Hole::Window)], [0, -50], [0, 50]));
    }

    #[test]
    fn a_sofa_seats_as_many_as_it_says_the_left_one_on_the_left() {
        for (model, n) in [
            ("prop_am_sofa_03a_1s", 1),
            ("prop_am_sofa_02a_2s", 2),
            ("prop_am_sofa_01a_3s", 3),
            ("prop_am_sofa_39a_4s", 4),
            ("prop_am_sofa_38a_l", 3),
            ("prop_am_sofa_corner_01a", 3),
            ("prop_am_bench_01a", 2),
            ("prop_am_bed_queen_01a", 2),
        ] {
            assert_eq!(at(model).len(), n, "{model}");
        }
        let three = at("prop_am_sofa_01a_3s");
        // Looking to y below 0, the left hand is at x above 0.
        assert!(three[0].at[0] > 40 && three[1].at[0].abs() <= 1 && three[2].at[0] < -40, "{three:?}");
        assert_eq!((three[0].moves, three[2].moves), (&SOFA_LEFT[..], &SOFA_RIGHT[..]));
        assert_eq!(says(key("prop_am_sofa_01a_3s")).as_deref(), Some("On peut s'y asseoir : 3 places"));
        assert_eq!(says(key("prop_am_chair_wood_01a")).as_deref(), Some("On peut s'y asseoir"));
        assert_eq!(says(key("prop_am_bedtray_01a")), None);
    }

    #[test]
    fn a_kitchen_and_a_bathroom_of_ours_are_used_where_they_are_drawn() {
        let says = |model: &str| says(key_of(model)).unwrap_or_default();
        assert_eq!(says("7th_kitchen_sink_pale"), "On peut s'y laver les mains et y boire");
        assert_eq!(says("7th_bath_basin"), "On peut s'y laver les mains et se regarder");
        assert_eq!(says("7th_bath_tub"), "On peut y prendre un bain");
        assert_eq!(says("7th_bath_toilet"), "On peut s'y asseoir");
        assert_eq!(says("7th_bath_bidet"), "");
        assert!(says("7th_kitchen_fridge").starts_with("Il s'ouvre") && says("prop_am_fridge_01a").starts_with("Il s'ouvre"));
        // What is stood before is outside of its boxes, what is sat on is under the body.
        for o in crate::made::objects() {
            for s in at(o.model) {
                let boxes = &crate::made::mesh(o.key).unwrap().boxes;
                let inside = |z: f64| boxes.iter().any(|[a, b]| (0..2).all(|k| a[k] - 10.0 < s.at[k] as f64 && (s.at[k] as f64) < b[k] + 10.0) && a[2] < z && z < b[2]);
                assert_eq!(s.at[2] > 0, inside(s.at[2] as f64 - 2.0), "{} {s:?}", o.model);
                assert!(!inside(s.at[2] as f64 + 12.0), "{} {s:?}", o.model);
            }
        }
        // The shower's tray is stood on, wherever it is.
        let shower = key_of("7th_bath_shower");
        assert_eq!(spots(&Item { model: shower, at: [0; 3], turn: 90 }, &Size::guess_of(shower))[0].at, [4, 8, 4]);
    }

    #[test]
    fn a_guess_leaves_room_for_the_back_and_the_feet() {
        for o in all() {
            for s in at(o.model) {
                let r = s.room;
                if r.known == Known::Stated {
                    continue;
                }
                let Some([hips, shoulders]) = r.back else { continue };
                assert!(hips >= BEFORE_BACK && shoulders >= hips && (18..=THIGH).contains(&r.front), "{} {s:?}", o.model);
                // The back is in the object, and a sofa's is as thick as sofas have it.
                let behind = Size::guess_of(o.key).max[1] - s.at[1] - hips;
                let soft = r.base.is_some();
                assert!(behind >= if soft { 12 } else { 4 } && soft == (s.moves == sofa(0, 1)) | o.model.contains("sofa"), "{} {s:?}", o.model);
            }
        }
    }

    #[test]
    fn a_place_turns_and_rises_with_its_object() {
        let model = key("prop_am_chair_wood_01a");
        let size = Size::guess_of(model);
        let still = own("prop_am_chair_wood_01a", &size)[0];
        let item = |turn, z| Item { model, at: [300, 200, z], turn };
        let s = spots(&item(0, 0), &size)[0];
        assert_eq!((s.at, s.turn), ([300 + still.at[0], 200 + still.at[1], still.at[2]], 0));
        // A quarter to the left: what was behind it is at x below 0.
        let s = spots(&item(90, 40), &size)[0];
        assert_eq!((s.at, s.turn), ([300 - still.at[1], 200 + still.at[0], still.at[2] + 40], 90));
        // Who looks at an object stands on the floor before it, even with it on a table.
        let mirror = key("prop_am_jewel_mirror_01a");
        let s = spots(&Item { model: mirror, at: [0, 0, 80], turn: 180 }, &Size::guess_of(mirror))[0];
        assert!(s.at[2] == 0 && s.at[1] > 50 && s.turn == 0, "{s:?}");
    }

    #[test]
    fn a_seat_is_where_the_real_object_has_it() {
        // Its own point at a corner, and a lower seat than the catalogue's guess.
        let size = Size { min: [0, 0, 0], max: [230, 100, 70] };
        let s = own("prop_am_sofa_01a_3s", &size);
        assert!(s.iter().all(|s| (0..230).contains(&s.at[0]) && s.at[1] == THIGH && s.at[2] == 40), "{s:?}");
        let bed = own("prop_am_bed_queen_01a", &Size { min: [-90, -110, 0], max: [90, 110, 50] });
        assert!(bed.len() == 2 && bed.iter().all(|s| s.at[2] == 50 && s.at[1] == 0), "{bed:?}");
    }
}
