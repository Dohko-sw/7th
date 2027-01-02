//! The deliveries of loot, the one way to sell it: what leaves a storage in vehicles or behind rented
//! trucks, or goes in the bag of who has it, for one of the fence's drop points, and may be taken on
//! the way by anyone. Where the points are is shown to nobody but who delivers there. Here is what both ends say and the
//! rules both know; they are kept by `online/server/src/core/haul.rs`. See `docs/online-loot.md`.

use serde::{Deserialize, Serialize};

use crate::catalogue::key;
use crate::loot::{Load, HAUL};

/// What the phone and the game ask.
pub const GET: &str = "haul.get";
pub const MAKE: &str = "haul.make";
/// One more of the trucks that are paid for, for whoever asks.
pub const TRUCK: &str = "haul.truck";
pub const STOP: &str = "haul.stop";
/// The game made what [`BUILD`] said.
pub const MADE: &str = "haul.made";
/// A bag's worth of a heap on the ground.
pub const PICK: &str = "haul.pick";
/// The drop points, for administrators; and all of them as they are from now on, instead of those
/// there were.
pub const DROPS: &str = "haul.drops";
pub const DROPS_PUT: &str = "haul.drops.put";

/// The numbers of what the server says by itself: [`Now`] or null, every [`Sign`], a [`Build`].
pub const NOW: u32 = HAUL;
pub const SIGNS: u32 = HAUL + 1;
pub const BUILD: u32 = HAUL + 2;
/// What the game asks by itself has the numbers from here on.
pub const ASKS: u32 = HAUL + 16;

/// At the wheel, standing, this near the door of the storage, for so long: it is loaded. A truck
/// waits on a road, which may be a little way off.
pub const LOAD_M: f32 = 30.0;
pub const TRUCK_M: f32 = 160.0;
pub const LOAD_MS: u64 = 4_000;
/// The same at a drop point.
pub const DROP_M: f32 = 9.0;
pub const DROP_MS: u64 = 5_000;
/// No drop point nearer than this to the storage is chosen, while there is one farther.
pub const LEAST_M: f32 = 2_500.0;
/// The others know of it this long after it left, and where it was this often: a ping, which the map
/// shows for so long.
pub const HIDDEN_MS: u64 = 30_000;
pub const SIGN_MS: u64 = 15_000;
pub const PING_MS: u64 = 5_000;
/// A load not delivered by then falls where it is, and lies there this long.
pub const LASTS_MS: u64 = 30 * 60_000;
pub const LIES_MS: u64 = 10 * 60_000;
/// Nobody of the side that sends it is there for so long: it goes back.
pub const ALONE_MS: u64 = 3 * 60_000;
/// Nothing was loaded for so long: the rest stays in the storage.
pub const IDLE_MS: u64 = 15 * 60_000;
/// One takes from a heap this near.
pub const PICK_M: f32 = 3.0;
/// In hundredths of the price of the loot, as the group's perks make it.
pub const PAYS: i64 = 110;
/// How many vehicles one delivery fills at most, trucks or not.
pub const MOST: u32 = 12;

pub const TRUCKS: [&str; 3] = ["hauler", "phantom3", "packer"];
pub const TRAILERS: [&str; 2] = ["trailers", "trailerbox"];

pub fn truck(n: usize) -> u64 {
    key(TRUCKS[n % TRUCKS.len()])
}

pub fn trailer(n: usize) -> u64 {
    key(TRAILERS[n % TRAILERS.len()])
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    /// The vehicles the players bring.
    #[default]
    Own,
    Truck,
    /// What the player has on them, from wherever they are.
    Bag,
}

/// What pays the trucks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pay {
    Cash,
    #[default]
    Card,
    Group,
}

/// [`MAKE`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub load: Load,
    #[serde(default)]
    pub by: By,
    #[serde(default)]
    pub pay: Pay,
}

/// A sort of loot of a storage, for the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    pub what: crate::loot::Loot,
    pub name: String,
    pub n: u32,
    pub grams: i64,
    /// What one brings when it is delivered.
    pub price: i64,
}

/// The vehicle there that would take it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ride {
    pub name: String,
    pub room: i64,
}

/// The storage the player is at, and may take from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Store {
    pub home: i64,
    pub name: String,
    /// Of a group: what it brings goes to the group.
    pub base: bool,
    pub kinds: Vec<Kind>,
    pub ride: Option<Ride>,
    /// What a trailer takes, and what one costs with its truck.
    pub trailer: i64,
    pub rent: i64,
    pub most: u32,
    pub cash: i64,
    pub card: i64,
    /// The group's money, for who may spend it.
    pub group: Option<i64>,
}

/// The answer to [`GET`], [`MAKE`], [`TRUCK`] and [`STOP`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sight {
    pub store: Option<Store>,
    pub on: Option<Going>,
    /// What the player has in their bag.
    #[serde(default)]
    pub bag: Vec<Kind>,
}

/// The delivery of the player's side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Going {
    pub from: String,
    pub by: By,
    /// Who made it, and whether the player may end it.
    pub who: String,
    pub may_stop: bool,
    /// Still in the storage, in grams.
    pub waits: i64,
    /// Trucks paid for that nobody took yet.
    pub trucks: u32,
    pub lots: Vec<Part>,
}

/// What one vehicle of it carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub grams: i64,
    pub value: i64,
    pub is: Is,
    /// Who drives it.
    pub who: Option<String>,
    /// Until it falls, or is lost, in milliseconds.
    pub left: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Is {
    /// A truck that is not loaded yet.
    Empty,
    Goes,
    /// Nobody is at its wheel.
    Stands,
    /// In the hands of others.
    Taken,
    /// On the ground.
    Lies,
}

/// What a player of a delivery is to do now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Bring a vehicle to the storage.
    #[default]
    Bring,
    /// Their truck is being made.
    Comes,
    /// Get in the truck.
    Board,
    /// Stand still: it is being loaded.
    Load,
    Drive,
    /// On the point: stand still.
    Drop,
    /// Someone of their side drives.
    Follow,
    /// It stands there, or others have it.
    Fetch,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Now {
    pub step: Step,
    pub at: Option<[f32; 3]>,
    pub grams: i64,
    pub value: i64,
    /// Until it falls.
    pub left: Option<u64>,
    /// Standing still, until it is loaded or delivered.
    pub wait: Option<u64>,
    /// Strangers close to the load.
    pub near: u8,
    /// It is not theirs: they are stealing it.
    pub thief: bool,
}

/// Something of a delivery on the map, for whoever is told.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sign {
    pub id: i64,
    pub at: [f32; 3],
    /// On the ground, for anyone: how many grams.
    #[serde(default)]
    pub heap: Option<i64>,
    /// Of the player's side.
    #[serde(default)]
    pub own: bool,
}

/// What a game makes in the world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Build {
    pub lot: i64,
    /// None: a trailer whose truck is gone.
    pub truck: Option<u64>,
    pub trailer: Option<u64>,
    pub at: [f32; 4],
    /// On a road around there; else right there.
    pub road: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub lot: i64,
    pub truck: Option<u16>,
    pub trailer: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pick {
    pub lot: i64,
}

/// Where the fence's people wait.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Drop {
    #[serde(default)]
    pub id: i64,
    pub at: [f32; 3],
}

pub const MOST_DROPS: usize = 17;
/// Two of them are never nearer than this.
pub const APART_M: f32 = 300.0;

/// Whether these may be all the drop points there are.
pub fn check_drops(all: &[Drop]) -> Result<(), String> {
    if all.len() > MOST_DROPS {
        return Err(format!("il y a {MOST_DROPS} points de livraison au maximum"));
    }
    if !all.iter().all(|d| d.at.iter().all(|v| v.is_finite() && v.abs() < 20_000.0)) {
        return Err("un point est hors de la carte".into());
    }
    if all.iter().enumerate().any(|(i, a)| all[..i].iter().any(|b| flat(a.at, b.at) < APART_M)) {
        return Err(format!("deux points sont à moins de {APART_M} m l'un de l'autre"));
    }
    Ok(())
}

pub fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// On the point, whatever the height of a truck's middle over the ground.
pub fn on_drop(at: [f32; 3], drop: [f32; 3]) -> bool {
    flat(at, drop) <= DROP_M && (at[2] - drop[2]).abs() < 8.0
}

/// One far enough from `from`, as `n` falls; the farthest when none is.
pub fn far_drop(all: &[Drop], from: [f32; 3], n: usize) -> Option<[f32; 3]> {
    let fine: Vec<&Drop> = all.iter().filter(|d| flat(d.at, from) >= LEAST_M).collect();
    if fine.is_empty() {
        return all.iter().max_by(|a, b| flat(a.at, from).total_cmp(&flat(b.at, from))).map(|d| d.at);
    }
    Some(fine[n % fine.len()].at)
}

/// What is paid for a load worth this much.
pub fn pays(worth: i64) -> i64 {
    worth * PAYS / 100
}

/// The experience of each who delivers this much money's worth.
pub fn xp(value: i64) -> u32 {
    (150 + value.max(0) / 500).min(900) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::Loot;

    #[test]
    fn the_models_are_those_of_the_game() {
        assert_eq!([0, 1, 2].map(truck), [0xa2d9_8d0b_ff75_babb, 0xefa1_6c1f_c306_c197, 0xd9df_b2a3_3dcc_6cd0]);
        assert!([0, 1, 2].iter().all(|&n| crate::loot::trunk(truck(n)) > 0), "the dealer's list has them");
        assert_eq!([trailer(0), trailer(1), trailer(2)], [0xfe29_572e_616c_25ad, 0x8ab3_b730_a31f_a764, trailer(0)]);
    }

    #[test]
    fn a_far_point_is_chosen_while_there_is_one() {
        let all: Vec<Drop> = (0..MOST_DROPS).map(|i| Drop { id: i as i64 + 1, at: [1_200.0 * i as f32, 0.0, 5.0] }).collect();
        for Drop { at: from, .. } in &all {
            let to: Vec<_> = (0..all.len()).filter_map(|n| far_drop(&all, *from, n)).collect();
            assert!(to.iter().all(|t| flat(*t, *from) >= LEAST_M));
            assert!(to.iter().any(|t| *t != to[0]));
        }
        assert_eq!(far_drop(&[], [0.0; 3], 3), None);
        let near = [Drop { id: 1, at: [10.0, 0.0, 0.0] }, Drop { id: 2, at: [900.0, 0.0, 0.0] }];
        assert_eq!(far_drop(&near, [0.0; 3], 7), Some([900.0, 0.0, 0.0]), "the farthest when none is far");
    }

    #[test]
    fn there_are_so_many_points_and_each_is_apart() {
        let at = |x: f32| Drop { id: 0, at: [x, 0.0, 5.0] };
        let mut all: Vec<Drop> = (0..MOST_DROPS).map(|i| at(APART_M * i as f32)).collect();
        assert_eq!((check_drops(&[]), check_drops(&all)), (Ok(()), Ok(())));
        all.push(at(-9_000.0));
        assert!(check_drops(&all).unwrap_err().contains("17"));
        assert!(check_drops(&[at(0.0), at(299.0)]).unwrap_err().contains("300 m"));
        assert!(check_drops(&[at(f32::NAN)]).is_err() && check_drops(&[at(30_000.0)]).is_err());
    }

    #[test]
    fn one_is_on_a_point_or_not() {
        let drop = [100.0, 100.0, 10.0];
        assert!(on_drop([106.0, 104.0, 12.0], drop));
        assert!(!on_drop([108.0, 106.0, 12.0], drop) && !on_drop([100.0, 100.0, 30.0], drop), "beside it, and on the bridge over it");
    }

    #[test]
    fn a_delivery_pays_a_tenth_more_than_the_price() {
        assert_eq!((pays(90_000), pays(0)), (99_000, 0));
        assert_eq!((xp(0), xp(100_000), xp(10_000_000)), (150, 350, 900));
    }

    #[test]
    fn what_is_said_reads_as_it_was_written() {
        let o: Order = serde_json::from_str(r#"{"load":{"bills":3}}"#).unwrap();
        assert_eq!((o.load.n(Loot::Bills), o.by, o.pay), (3, By::Own, Pay::Card));
        let n = Now { step: Step::Drive, at: Some([1.0, 2.0, 3.0]), left: Some(5), ..Now::default() };
        assert_eq!(serde_json::from_str::<Now>(&serde_json::to_string(&n).unwrap()).unwrap(), n);
        let s: Sign = serde_json::from_str(r#"{"id":4,"at":[1,2,3]}"#).unwrap();
        assert_eq!((s.heap, s.own), (None, false));
        assert!(const { ASKS < crate::loot::RAID && BUILD < ASKS });
    }
}
