//! Jason and Lucia, who sell every drug there is to whoever comes to them with a bag and cash: where
//! an administrator put them, what lies around them, how much they still have for everyone together.
//! The server decides all of it (`online/server/src/deal.rs`, `online/server/src/core/deal.rs`).
//! See `docs/online-loot.md`.

use serde::{Deserialize, Serialize};

use crate::loot::{fits, Kit, Load, Loot, ROB};

/// [`Pair`], said by the server to each game that knows of them.
pub const PLACE: u32 = ROB + 0x90_0000;
/// What lies around them, a list of [`Prop`].
pub const SET: u32 = PLACE + 1;
/// [`Seen`], to those who stand there when it changes.
pub const STOCK: u32 = PLACE + 2;

/// [`Seen`].
pub const SEE: &str = "deal.see";
/// [`Buy`]; answers [`Seen`].
pub const BUY: &str = "deal.buy";
/// An administrator's, with [`Who`]: one of them stands where they stand, and looks where they look.
pub const PUT: &str = "admin.deal";
/// An administrator's: both go, and what lies around them.
pub const AWAY: &str = "admin.deal.away";
/// An administrator's: all that lies around them from now on, a list of [`Prop`].
pub const DRESS: &str = "deal.set";
/// In front of a refusal that is to be shown as it is.
pub const WHY: &str = "deal: ";
pub const NO_BAG: &str = "Il te faut un sac";

/// They deal with who is this near to one of them.
pub const NEAR_M: f32 = 6.0;
/// Where one stands, in front of them.
pub const FRONT_M: f32 = 1.5;
/// Between the two, side by side.
pub const BESIDE_M: f32 = 1.1;
/// One put farther from the other than this takes them along: they are at one place.
pub const TOGETHER_M: f32 = 12.0;
/// What lies around them is no farther.
pub const SET_M: f32 = 30.0;
pub const MOST_PROPS: usize = 64;

// ---- the trade: all its numbers ----------------------------------------------------------------

/// What they ask, in hundredths of the price of the loot. A delivery pays 110 ([`crate::haul`]).
pub const ASKS: i64 = 85;
/// Of each drug they have at most about so many dollars at its price,
const WORTH: i64 = 12_500;
/// and no more than so many.
const MOST_EACH: i64 = 100;
/// From nothing left of one to all of it, for everyone together.
pub const AGAIN_S: i64 = 6 * 3_600;
/// At once.
pub const MOST_AT_ONCE: u32 = 200;

pub const DRUGS: [Loot; 16] = [
    Loot::Weed,
    Loot::Joint,
    Loot::VapeOil,
    Loot::Coke,
    Loot::CutCoke,
    Loot::HalfCoke,
    Loot::CokeBag,
    Loot::Crystal,
    Loot::Pills,
    Loot::Ecstasy,
    Loot::Molly,
    Loot::Steroids,
    Loot::Acid,
    Loot::AcidBag,
    Loot::Shrooms,
    Loot::Drank,
];

/// What one costs.
pub const fn asks(what: Loot) -> i64 {
    (what.info().price * ASKS + 99) / 100
}

/// How many they have when nobody bought for long.
pub const fn full(what: Loot) -> u32 {
    let n = WORTH / what.info().price;
    (if n > MOST_EACH { MOST_EACH } else { n }) as u32
}

/// What is left of `n` counted at `at`, and since when the next one is on its way, in seconds.
pub fn again(what: Loot, n: u32, at: i64, now: i64) -> (u32, i64) {
    let full = i64::from(full(what));
    let came = (now - at).max(0).saturating_mul(full) / AGAIN_S;
    if i64::from(n) + came >= full { (full as u32, now) } else { (n + came as u32, at + came * AGAIN_S / full) }
}

/// What they still have, for everyone together.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub stock: Load,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Buy {
    pub what: Loot,
    pub n: u32,
    /// By card: refused.
    #[serde(default)]
    pub card: bool,
}

/// As many as one can take: of what is left, in their bag, with what they have in hand.
pub fn most(what: Loot, kit: &Kit, left: u32, cash: i64) -> u32 {
    let paid = (cash.max(0) / asks(what)).min(MOST_AT_ONCE.into()) as u32;
    fits(what, kit.room_left()).min(left).min(paid)
}

/// Why they do not sell `n` of it to whoever has this on them; the money is another matter.
pub fn refused(what: Loot, n: u32, kit: &Kit, left: u32) -> Option<String> {
    if !DRUGS.contains(&what) || n == 0 || n > MOST_AT_ONCE {
        return Some("Ils n'en vendent pas".into());
    }
    if kit.bag.is_none() {
        return Some(NO_BAG.into());
    }
    if left == 0 {
        return Some("Il n'en reste plus, reviens plus tard".into());
    }
    if left < n {
        return Some(format!("Il n'en reste que {left}"));
    }
    let room = fits(what, kit.room_left());
    match room {
        0 => Some("Ton sac est plein".into()),
        r if r < n => Some(format!("Ton sac n'en prend plus que {r}")),
        _ => None,
    }
}

// ---- where they are ----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    Jason = 0,
    Lucia = 1,
}

/// Jason's place, then Lucia's: x, y, z of the ground and the heading in radians. `None`: they are
/// nowhere.
pub type Pair = Option<[[f32; 4]; 2]>;

/// Both, of those that were put: the other stands beside, Lucia on Jason's right.
pub fn pair(put: [Option<[f32; 4]>; 2]) -> Pair {
    let beside = |[x, y, z, h]: [f32; 4], m: f32| [x + h.cos() * m, y + h.sin() * m, z, h];
    match put {
        [Some(j), Some(l)] => Some([j, l]),
        [Some(j), None] => Some([j, beside(j, BESIDE_M)]),
        [None, Some(l)] => Some([beside(l, -BESIDE_M), l]),
        [None, None] => None,
    }
}

/// An object around them: its place in [`OBJECTS`], where its origin is, and how it is turned to the
/// left, in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Prop {
    pub what: u16,
    pub at: [f32; 3],
    pub turn: f32,
}

/// Goes with them: as it lay around `was`, it lies around `now`.
pub fn carried(p: Prop, was: [f32; 4], now: [f32; 4]) -> Prop {
    let (s, c) = (now[3] - was[3]).sin_cos();
    let (x, y) = (p.at[0] - was[0], p.at[1] - was[1]);
    let at = [now[0] + x * c - y * s, now[1] + x * s + y * c, now[2] + p.at[2] - was[2]];
    Prop { at, turn: (p.turn + (now[3] - was[3]).to_degrees()).rem_euclid(360.0), ..p }
}

/// Whether that can lie around them, or why not.
pub fn check(set: &[Prop], around: [f32; 4]) -> Result<(), &'static str> {
    if set.len() > MOST_PROPS {
        return Err("Il y a trop d'objets");
    }
    let near = |p: &Prop| (0..3).map(|i| (p.at[i] - around[i]).powi(2)).sum::<f32>().sqrt() <= SET_M;
    if !set.iter().all(|p| p.turn.is_finite() && p.at.iter().all(|v| v.is_finite()) && near(p)) {
        return Err("Un objet est trop loin d'eux");
    }
    if set.iter().any(|p| usize::from(p.what) >= OBJECTS.len()) {
        return Err("Un objet n'existe pas");
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    Drugs,
    Tools,
    Money,
    Tables,
    Crates,
}

impl Sort {
    /// One does not walk through it.
    pub const fn is_solid(self) -> bool {
        matches!(self, Sort::Tables | Sort::Crates)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Object {
    pub sort: Sort,
    pub name: &'static str,
    /// The game's own name of it.
    pub model: &'static str,
    /// Wide and deep, about, in centimetres, until the game says it.
    pub size: [u16; 2],
}

const fn o(sort: Sort, name: &'static str, model: &'static str, wide: u16, deep: u16) -> Object {
    Object { sort, name, model, size: [wide, deep] }
}

/// What can lie around them. Only ever added to: the place in it is what is kept.
pub const OBJECTS: [Object; 61] = [
    o(Sort::Drugs, "Sachet d'herbe", "prop_am_com_drugs_weed_bagged_01a", 25, 20),
    o(Sort::Drugs, "Petit sachet d'herbe", "prop_am_weed_bag_01a", 12, 10),
    o(Sort::Drugs, "Pain de cocaïne marqué", "prop_am_com_drugs_coke_bagged_mymy_01a", 25, 18),
    o(Sort::Drugs, "Pain de cocaïne", "prop_am_com_drugs_coke_bagged_01a", 25, 18),
    o(Sort::Drugs, "Pain de cocaïne entamé", "prop_am_com_drugs_coke_bagged_01b", 25, 18),
    o(Sort::Drugs, "Ballot de cocaïne", "prop_am_coke_bale_01a", 60, 45),
    o(Sort::Drugs, "Sachet de coke", "prop_am_coke_bag_01a", 10, 8),
    o(Sort::Drugs, "Lignes sur un miroir", "prop_am_coke_mirror_01a", 25, 20),
    o(Sort::Drugs, "Champignons", "prop_am_com_drugs_mushrooms_bagged_01a", 20, 16),
    o(Sort::Drugs, "Sachet de pilules", "prop_am_com_drugs_pharma_bagged_01a", 20, 16),
    o(Sort::Drugs, "Flacon de pilules", "prop_am_com_pills_bottle_02a", 8, 8),
    o(Sort::Drugs, "Plaquette de pilules", "prop_am_pill_packet_01a", 12, 8),
    o(Sort::Drugs, "Cristaux", "prop_am_crack_ingredient_01a", 15, 15),
    o(Sort::Drugs, "Joint", "prop_am_joint_01a", 8, 4),
    o(Sort::Drugs, "Gobelet de Purple Drank", "prop_am_cup_polystyrene_01a", 10, 10),
    o(Sort::Tools, "Bang", "prop_am_bong_01a", 15, 15),
    o(Sort::Tools, "Autre bang", "prop_am_bong_02a", 15, 15),
    o(Sort::Tools, "Pipe à crack", "prop_am_coke_crackpipe_01a", 12, 5),
    o(Sort::Tools, "Pipe à herbe", "prop_am_weed_pipe_01a", 12, 5),
    o(Sort::Tools, "Moulin à herbe", "prop_am_weed_grinder_01a", 8, 8),
    o(Sort::Tools, "Papier à rouler", "prop_am_rollingpapers_01a", 8, 5),
    o(Sort::Tools, "Seringue", "prop_am_rub_drugs_syringe_01a", 12, 4),
    o(Sort::Tools, "Sachets à fermeture", "prop_am_bags_resealable_01a", 20, 15),
    o(Sort::Tools, "Sachet vide", "prop_am_drug_bag_empty_01a", 12, 10),
    o(Sort::Tools, "Film plastique", "prop_am_plastic_wrap_01a", 35, 10),
    o(Sort::Tools, "Ruban adhésif", "prop_am_tool_tape_01a", 12, 12),
    o(Sort::Tools, "Gants en latex", "prop_am_gloves_latex_01a", 22, 14),
    o(Sort::Tools, "Masque", "prop_am_dust_mask_01a", 15, 12),
    o(Sort::Tools, "Bidon d'acide", "prop_am_container_sulfuricacid_01a", 25, 20),
    o(Sort::Tools, "Bidon d'ammoniaque", "prop_am_container_ammonia_01a", 20, 15),
    o(Sort::Tools, "Décapant", "prop_am_container_paintstripper_01a", 18, 12),
    o(Sort::Tools, "Réchaud", "prop_am_camping_stove_01a", 40, 30),
    o(Sort::Tools, "Briquet", "prop_am_lighter_01a", 8, 3),
    o(Sort::Tools, "Cendrier", "prop_am_ashtray_01a", 14, 14),
    o(Sort::Tools, "Talkie-walkie", "prop_am_radio_comms_01a", 8, 5),
    o(Sort::Money, "Petit tas de billets", "prop_am_com_cash_pile_used_01a", 25, 20),
    o(Sort::Money, "Tas de billets", "prop_am_com_cash_pile_used_02a", 35, 25),
    o(Sort::Money, "Gros tas de billets", "prop_am_com_cash_pile_used_03a", 45, 35),
    o(Sort::Money, "Montagne de billets", "prop_am_com_cash_pile_used_04a", 60, 45),
    o(Sort::Money, "Rouleau de billets", "prop_am_com_cash_roll_pocket_01a", 8, 8),
    o(Sort::Money, "Liasse de billets", "prop_am_com_cash_pile_pocket_01a", 16, 8),
    o(Sort::Money, "Enveloppe de billets", "prop_am_com_cash_envelope_pocket_01a", 22, 12),
    o(Sort::Tables, "Table pliante", "prop_am_table_plastic_folding_01a", 180, 75),
    o(Sort::Tables, "Table en plastique", "prop_am_table_plastic_01a", 90, 90),
    o(Sort::Tables, "Table en métal", "prop_am_metal_table_01a", 150, 70),
    o(Sort::Tables, "Établi", "prop_am_tool_table_01a", 150, 70),
    o(Sort::Tables, "Chaise pliante", "prop_am_chair_fold_01a", 48, 50),
    o(Sort::Tables, "Chaise en plastique", "prop_am_chair_plastic_01a", 58, 58),
    o(Sort::Tables, "Glacière", "prop_am_ice_cooler_01a", 60, 40),
    o(Sort::Tables, "Projecteur de chantier", "prop_am_worklight_01a", 60, 60),
    o(Sort::Crates, "Caisse en bois", "prop_am_crate_wood_01a", 80, 60),
    o(Sort::Crates, "Caisse en métal", "prop_am_crate_metal_01a", 80, 60),
    o(Sort::Crates, "Caisse en plastique", "prop_am_crate_plastic_01a", 60, 40),
    o(Sort::Crates, "Caisse militaire", "prop_am_military_crate_01a", 100, 60),
    o(Sort::Crates, "Carton", "prop_am_box_cardboard_01a", 50, 40),
    o(Sort::Crates, "Pile de cartons", "prop_am_box_cardboard_pile_01a", 100, 80),
    o(Sort::Crates, "Palette", "prop_am_pallet_01a", 120, 100),
    o(Sort::Crates, "Mallette à arme", "prop_am_guncase_01a", 90, 35),
    o(Sort::Crates, "Sac de sport", "prop_am_con_bag_player_duffle_01a", 70, 35),
    o(Sort::Crates, "Sac à dos", "prop_am_backpack_01a", 40, 30),
    o(Sort::Crates, "Fût en plastique", "prop_am_barrel_plastic_01a", 60, 60),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loot::{Bag, KG};

    #[test]
    fn they_sell_every_drug_for_less_than_a_delivery_pays() {
        for d in DRUGS {
            let price = d.info().price;
            assert!(asks(d) >= price * 85 / 100 && asks(d) <= price && full(d) > 0, "{d:?}");
        }
        assert_eq!((asks(Loot::Coke), asks(Loot::Weed), asks(Loot::Joint)), (1_530, 425, 17));
        let others = Loot::ALL.into_iter().filter(|l| !DRUGS.contains(l)).count();
        assert_eq!((others, DRUGS.len() + others), (5, Loot::ALL.len()), "all but what is stolen");
        // All of it, bought and delivered: what everyone together can make of it in six hours.
        let [whole, paid]: [i64; 2] = [|d: Loot| d.info().price, asks].map(|f| DRUGS.iter().map(|&d| f(d) * i64::from(full(d))).sum());
        assert_eq!((whole, whole * 110 / 100 - paid), (182_190, 45_482));
    }

    #[test]
    fn what_was_sold_comes_back_with_time_and_never_more_than_all_of_it() {
        let (d, all) = (Loot::Weed, full(Loot::Weed));
        assert_eq!(all, 25);
        assert_eq!(again(d, 0, 0, AGAIN_S / 25 - 1), (0, 0));
        assert_eq!(again(d, 0, 0, AGAIN_S / 25), (1, AGAIN_S / 25));
        assert_eq!(again(d, 0, 0, AGAIN_S), (25, AGAIN_S));
        assert_eq!(again(d, 24, 0, i64::MAX / 100), (25, i64::MAX / 100));
        assert_eq!(again(d, 7, 500, 20), (7, 500), "a clock set back");
        // Asked every second or once, it is the same.
        let (mut n, mut at) = (0, 0);
        for now in 0..AGAIN_S / 2 {
            (n, at) = again(d, n, at, now);
        }
        assert!(n == 12 || n == 13, "{n}");
    }

    #[test]
    fn nothing_without_a_bag_nor_more_than_it_takes() {
        let none = Kit::default();
        let mut kit = Kit { bag: Some(Bag::Small), ..Kit::default() };
        let why = |k: &Kit, what, n, left| refused(what, n, k, left).unwrap_or_default();
        assert_eq!(why(&none, Loot::Weed, 1, 9), NO_BAG);
        assert_eq!(why(&kit, Loot::Weed, 15, 25), "");
        assert_eq!(why(&kit, Loot::Weed, 16, 25), "Ton sac n'en prend plus que 15");
        assert_eq!(why(&kit, Loot::Weed, 5, 4), "Il n'en reste que 4");
        assert!(why(&kit, Loot::Weed, 5, 0).contains("plus tard"));
        for (what, n) in [(Loot::Gold, 1), (Loot::Weed, 0), (Loot::Weed, 201)] {
            assert!(why(&kit, what, n, 999).contains("vendent pas"), "{what:?} {n}");
        }
        assert_eq!([most(Loot::Weed, &kit, 25, 1_000_000), most(Loot::Weed, &kit, 9, 1_000_000), most(Loot::Weed, &kit, 25, 849)], [15, 9, 1]);
        kit.load.add(Loot::Bills, 15);
        assert_eq!((why(&kit, Loot::Joint, 1, 9), most(Loot::Joint, &kit, 9, 999)), ("Ton sac est plein".into(), 0));
        assert_eq!(kit.load.grams(), 15 * KG);
    }

    #[test]
    fn the_one_who_was_not_put_stands_beside_the_other() {
        let j = [10.0, 20.0, 3.0, 0.0];
        let both = pair([Some(j), None]).unwrap();
        assert_eq!(both, [j, [11.1, 20.0, 3.0, 0.0]]);
        let back = pair([None, Some(both[1])]).unwrap();
        assert!(back[0].iter().zip(j).all(|(a, b)| (a - b).abs() < 1e-4));
        assert_eq!((pair([None; 2]), pair([Some(j), Some([1.0; 4])])), (None, Some([j, [1.0; 4]])));
    }

    #[test]
    fn what_lies_around_them_goes_with_them() {
        let p = Prop { what: 3, at: [11.0, 20.0, 3.5], turn: 350.0 };
        let (was, now) = ([10.0, 20.0, 3.0, 0.0], [100.0, 200.0, 30.0, std::f32::consts::FRAC_PI_2]);
        let q = carried(p, was, now);
        assert!([100.0, 201.0, 30.5].iter().zip(q.at).all(|(a, b)| (a - b).abs() < 1e-3) && (q.turn - 80.0).abs() < 1e-3, "{q:?}");
        let back = carried(q, now, was);
        assert!(p.at.iter().zip(back.at).all(|(a, b)| (a - b).abs() < 1e-3));
    }

    #[test]
    fn a_set_is_near_them_and_made_of_what_there_is() {
        let at = |x: f32| Prop { what: 0, at: [x, 0.0, 0.0], turn: 0.0 };
        assert_eq!(check(&[at(1.0); MOST_PROPS], [0.0; 4]), Ok(()));
        assert!(check(&[at(1.0); MOST_PROPS + 1], [0.0; 4]).is_err());
        assert!(check(&[at(1.0), at(31.0)], [0.0; 4]).is_err() && check(&[at(f32::NAN)], [0.0; 4]).is_err());
        assert!(check(&[Prop { what: OBJECTS.len() as u16, ..at(0.0) }], [0.0; 4]).is_err());
        let mut names: Vec<&str> = OBJECTS.iter().map(|o| o.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), OBJECTS.len());
        let all = serde_json::to_string(&vec![Prop { what: 60, at: [-12_345.67, -12_345.67, -123.45], turn: 359.99 }; MOST_PROPS]).unwrap();
        assert!(all.len() < 5_000, "{}", all.len());
        assert_eq!(serde_json::to_string(&Buy { what: Loot::HalfCoke, n: 5, card: false }).unwrap(), r#"{"what":"half_coke","n":5,"card":false}"#);
    }
}
