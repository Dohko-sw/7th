//! Who sells: the people the game stands behind its counters, and where one stands to be served
//! by them. The tables of places have a shop's door; its circle belongs inside, in front of the
//! seller ([`crate::shops`], [`crate::circle`]). So the first one seen at a shop gives the place,
//! which is kept in a file for the next time.
//!
//! The models are facts from Kerosene's list of people (MIT, by way of FasterMP): see CREDITS.md.

use std::path::PathBuf;
use std::sync::OnceLock;

use crate::atlas::Kind;
use crate::circle::Point;
use crate::crowd::{self, Near};
use crate::natives::Game;

/// Someone is a shop's when this near its point, on the same floor or the next.
const SHOP_M: f32 = 40.0;
const HIGH_M: f32 = 8.0;
/// Another point of the same shop, once its seller is known.
const TWICE_M: f32 = 12.0;
/// Still for this long: at their counter, not on their way.
const STILL_MS: u64 = 2_500;
const STILL_M: f32 = 0.3;
/// One who moves about their shop floor, no further than this for so long, is at work too.
const ROUND_MS: u64 = 12_000;
const ROUND_M: f32 = 6.0;
/// Seen this far from where they were: the shop has another counter now.
const ELSEWHERE_M: f32 = 1.5;
/// A person's middle over their feet.
const FEET_M: f32 = 1.0;
/// In front of a seller without a counter that can be felt.
const FRONT_M: f32 = 1.9;
/// From the far edge of the counter to the middle of the circle.
const ROOM_M: f32 = 0.9;

const SELLERS: &[(Kind, &[u64])] = &[
    (
        Kind::Bank,
        &[
            0x3E75_EEB1_4349_3024, 0xB51F_DE13_738C_9B82, 0x0D68_D46C_A7D2_123C, 0x366D_01B9_D5DC_AED6, 0xD8FD_A990_E6DB_F97A,
            0x8844_F05E_3A71_64C4, 0x5353_77DE_8A24_9DB3, 0x1E94_DC2A_BBB2_1C57,
        ],
    ),
    (
        Kind::Guns,
        &[
            0x8566_2203_04C8_BF4F, 0xFA25_FE0C_DAF5_B302, 0xF2AE_901F_B13E_0D9D, 0x4FA0_7D23_0E61_9966, 0x76B3_12E0_07E2_F9A3,
        ],
    ),
    (
        Kind::Grocery,
        &[
            0xDA82_F898_AF0D_7473, 0x730B_C1AC_DBE1_80FD, 0xCC2C_BFF9_3FF0_6366, 0x4DDB_8050_9ECA_7DE7, 0xE20B_19E5_DA02_6C07,
            0xB699_F687_3437_CD94, 0x6D3A_69E9_DF2C_549D, 0xCBBE_9E40_7F67_D2CC, 0x89CE_90F5_A669_ABBC, 0xDF0E_54B4_C4DB_2A5C,
        ],
    ),
    (
        Kind::Fuel,
        &[
            0x365B_C2CC_B8FA_F1F3, 0x8E71_7F7A_58C0_10DD, 0xF3BF_D142_4BB6_885D,
        ],
    ),
    (
        Kind::Liquor,
        &[
            0x7D02_3DCE_2FE1_1E84, 0x2F79_2E16_FB6D_07AE, 0x73D7_FFFC_4F4E_5175, 0xD9D3_4D3F_7770_4724,
        ],
    ),
    (
        Kind::Clothes,
        &[
            0xCD5B_239E_95B8_1ACA, 0x3630_7801_35C9_757B, 0x4915_467C_3777_D901, 0xC394_5D13_1277_EC66, 0xBD85_9722_76A8_29D0,
            0x1C05_EF40_5FEA_8E1E, 0x558D_2301_9654_6703, 0x2047_5260_A0FE_9FC9, 0xCF4C_4762_DD48_829D, 0xC55B_5468_D13F_E2B0,
            0xB15D_1E8A_56DE_ADC4, 0x0027_32C4_9A2B_3B85, 0x0114_A9D1_B1D6_1380, 0x4E83_5491_B139_47AA, 0xBBA8_930A_C186_4120,
            0xFFFE_E4DE_EF28_B002,
        ],
    ),
    (
        Kind::Barber,
        &[
            0x6682_1D02_7DF1_FDD5, 0x0F63_5103_CE08_A16E, 0xB747_753B_2FBF_1328, 0x31F0_E37A_A564_2885, 0x279F_F7CC_9C10_FA63,
            0xCA46_EB5E_7789_EC94, 0x34AF_2EEC_FA13_BBAE, 0x169A_8EDE_5ED1_776C, 0x5952_94E4_6B1F_419D, 0xD15A_D83E_E428_E0AA,
            0x54E1_6A91_A831_001B,
        ],
    ),
    (
        Kind::Tattoo,
        &[
            0xB608_BB40_91FE_D0AE, 0x28FC_1DEF_4A21_11AD, 0xFD64_655B_804D_799A, 0x27EE_3EDA_A23E_CD4D, 0x81FD_0F04_8194_2361,
            0x367C_9DDC_7CF0_5BF8, 0xF3A2_5086_EBB6_3A46, 0x318F_BB8F_DCF6_FAD3, 0x3DA9_A030_E633_0EDB, 0x157C_70FC_0C08_6DBD,
            0xF231_45D9_A139_1B2F, 0xD5B7_E2A0_AB55_97FC, 0xC798_011F_1E71_C908, 0x11CB_1835_6731_8E60, 0x2BFD_8093_6B3E_D544,
            0x09AE_5D2A_FA7E_F221, 0xD9EC_690E_FA21_F902, 0x0539_29FA_B942_5EB9, 0xDA16_2339_95D6_0885,
        ],
    ),
    (
        Kind::Food,
        &[
            0x229B_0612_A269_2328, 0x8D7F_2218_D217_8BB4, 0x843F_168C_33E0_997E, 0x90A5_5E11_2132_3549, 0xF09E_B89E_2DC6_2AAC,
            0xD845_5942_FCEB_3A27, 0xE620_41BB_5DB6_D006, 0xC18F_69DF_9F38_F949, 0xA20B_FADA_649F_3D76, 0xAB72_526C_1C8E_2FF1,
            0xB761_C4BF_CFC3_0751, 0xAA0D_C366_EF7F_DBED, 0xDBEA_F8E2_CEF1_7144, 0x8D09_B19A_C63A_62BE, 0x1A9C_D06F_70F4_C96F,
            0x6C28_AF9B_8FFF_9529, 0xA889_70AB_D623_0A33, 0x6E0F_A757_0CE4_1CF6, 0x4795_797C_F029_0574, 0x7E75_7DD4_BCD5_2A43,
            0xA07C_8B5F_4D11_9282, 0x271C_0AC4_5525_3A38, 0xBBFE_50E1_3F90_82D8, 0x2185_B6EF_7870_5188, 0x4740_6721_E06C_575F,
            0xB7CD_C72B_A413_E96E, 0x83B0_03FF_E45A_E0EC,
        ],
    ),
    (
        Kind::Bar,
        &[
            0x5167_0CEC_4D9F_01BE, 0xFDD9_ED0F_BD17_6350, 0xAC97_ADED_D3E5_3F90, 0x84AB_AC11_7236_888E, 0xA143_D8FB_75A6_9473,
            0xAAB6_87C6_C46C_BB55, 0xCEE5_DA99_4D27_1F5E, 0x8C68_41A3_A768_B1A7, 0x97E7_DFC2_839B_9C16, 0x3BB1_FE94_AD3D_B056,
            0xE2BD_8703_AE59_1682, 0x87E7_7BD9_C803_74F1, 0x301A_E436_7F49_1EE3, 0xF1A4_A15A_3C5F_920C, 0x5BB4_67FE_3674_0E23,
            0x253F_301D_EA35_B4AC, 0xB876_5C72_61FD_163C,
        ],
    ),
];

/// A counter: what is sold there, where its seller stands and where one is served.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seller {
    pub kind: Kind,
    pub by: [f32; 3],
    pub stand: [f32; 3],
}

#[derive(Debug, Default)]
pub(crate) struct Sellers {
    known: Option<Vec<Seller>>,
    /// Seen near by: the game's id, where, since when; then where and when they were first seen.
    watched: Vec<(u32, [f32; 3], u64, [f32; 3], u64)>,
}

static FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn keep_in(file: PathBuf) {
    let _ = FILE.set(file);
}

pub(crate) fn sells(model: u64) -> Option<Kind> {
    SELLERS.iter().find(|s| s.1.contains(&model)).map(|s| s.0)
}

/// Whether someone of ours stands behind the counter of such a place.
pub(crate) fn has_seller(kind: Kind) -> bool {
    SELLERS.iter().any(|s| s.0 == kind)
}

/// A petrol station's shop is a grocery, a restaurant has a bar.
fn alike(a: Kind, b: Kind) -> bool {
    let group = |k| match k {
        Kind::Grocery | Kind::Fuel | Kind::Liquor => 1,
        Kind::Food | Kind::Bar => 2,
        _ => 0,
    };
    a == b || (group(a) != 0 && group(a) == group(b))
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn near(a: [f32; 3], b: [f32; 3], m: f32) -> bool {
    flat(a, b) <= m && (a[2] - b[2]).abs() <= HIGH_M
}

fn read(text: &str) -> Vec<Seller> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let i: usize = w.next()?.parse().ok()?;
            let v: Vec<f32> = w.map_while(|w| w.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
            let [a, b, c, x, y, z] = v[..] else { return None };
            Some(Seller { kind: SELLERS.get(i)?.0, by: [a, b, c], stand: [x, y, z] })
        })
        .collect()
}

/// The kind by its line in [`SELLERS`], whose order is therefore not to change.
fn write(known: &[Seller]) -> String {
    let line = |s: &Seller| {
        let i = SELLERS.iter().position(|k| k.0 == s.kind)?;
        let ([a, b, c], [x, y, z]) = (s.by, s.stand);
        Some(format!("{i} {a:.2} {b:.2} {c:.2} {x:.2} {y:.2} {z:.2}\n"))
    };
    known.iter().filter_map(line).collect()
}

impl Sellers {
    #[cfg(test)]
    pub(crate) fn with(kind: Kind, at: [f32; 3]) -> Sellers {
        Sellers { known: Some(vec![Seller { kind, by: at, stand: at }]), ..Sellers::default() }
    }

    fn known(&mut self) -> &mut Vec<Seller> {
        self.known.get_or_insert_with(|| {
            FILE.get().and_then(|f| std::fs::read_to_string(f).ok()).map_or_else(Vec::new, |t| read(&t))
        })
    }

    /// Looks at who is around; whether a counter was found.
    pub(crate) fn look(&mut self, g: &mut impl Game, now: u64, people: &[Near]) -> bool {
        let here: Vec<(&Near, Kind)> = people
            .iter()
            .filter(|n| n.kind == crowd::Kind::Person && !n.player && !n.dead && n.ride.is_none())
            .filter_map(|n| Some((n, sells(n.model)?)))
            .collect();
        self.watched.retain(|w| here.iter().any(|(n, _)| n.id == w.0));
        let mut found = false;
        for (n, kind) in here {
            let since = match self.watched.iter_mut().find(|w| w.0 == n.id) {
                Some(w) if flat(w.1, n.pos) <= STILL_M => w.2,
                Some(w) => {
                    if flat(w.3, n.pos) > ROUND_M {
                        (w.3, w.4) = (n.pos, now);
                    }
                    (w.1, w.2) = (n.pos, now);
                    now
                }
                None => {
                    self.watched.push((n.id, n.pos, now, n.pos, now));
                    now
                }
            };
            let first = self.watched.iter().find(|w| w.0 == n.id).map_or(now, |w| w.4);
            if now.saturating_sub(since) < STILL_MS && now.saturating_sub(first) < ROUND_MS {
                continue;
            }
            // One counter of a kind in a shop: the first seen, until someone else is there and it
            // is empty.
            let known = self.known();
            let old = known.iter().position(|s| alike(s.kind, kind) && near(s.by, n.pos, 0.5 * SHOP_M));
            if let Some(i) = old {
                let by = known[i].by;
                let served = people.iter().any(|o| flat(o.pos, by) <= ELSEWHERE_M && sells(o.model).is_some());
                if served {
                    continue;
                }
            }
            let stand = stand(g, n.pos, n.heading.to_radians());
            let new = Seller { kind, by: n.pos, stand };
            tracing::info!("online: a seller of the {kind:?} ({:#018x}) at {:?}, turned to {:.0}: served at {stand:?}", n.model, n.pos, n.heading);
            let known = self.known();
            match old {
                Some(i) => known[i] = new,
                None => known.push(new),
            }
            found = true;
        }
        if found
            && let Some(f) = FILE.get()
            && let Err(e) = std::fs::write(f, write(self.known()))
        {
            tracing::warn!("online: the sellers' places are not kept: {e}");
        }
        found
    }

    /// Each counter goes to the nearest shop that sells such things; one with none is a shop.
    pub(crate) fn place(&mut self, points: &mut Vec<Point>) {
        for s in self.known().clone() {
            let fits = |p: &Point| p.stand.is_none() && alike(p.kind, s.kind) && near(p.at, s.by, SHOP_M);
            let best = (0..points.len())
                .filter(|&i| fits(&points[i]))
                .min_by(|&a, &b| flat(points[a].at, s.by).total_cmp(&flat(points[b].at, s.by)));
            match best {
                Some(i) => {
                    points[i].stand = Some(s.stand);
                    let p = points[i];
                    points.retain(|o| *o == p || o.stand.is_some() || o.kind != p.kind || !near(o.at, p.at, TWICE_M));
                }
                None => points.push(Point { kind: s.kind, at: s.by, stand: Some(s.stand) }),
            }
        }
    }
}

/// Where a customer of someone `at`, facing `heading` (radians), stands: past what is raised in
/// front of them, on their floor.
fn stand(g: &mut impl Game, at: [f32; 3], heading: f32) -> [f32; 3] {
    let feet = at[2] - FEET_M;
    let floor = g.ground([at[0], at[1], at[2]]).filter(|z| (z - feet).abs() <= 0.6).unwrap_or(feet);
    let spot = |turn: f32, far: f32| {
        let (sin, cos) = (heading + turn).sin_cos();
        [at[0] - sin * far, at[1] + cos * far, floor]
    };
    let mut over = |p: [f32; 3]| g.ground([p[0], p[1], floor + 1.6]).map(|z| z - floor);
    // Straight ahead first: they may have turned a little.
    for turn in [0.0f32, 30.0, -30.0, 60.0, -60.0].map(f32::to_radians) {
        let raised = (0..10).map(|i| 0.4 + 0.2 * i as f32).filter(|&far| over(spot(turn, far)).is_some_and(|h| (0.5..1.5).contains(&h))).last();
        if let Some(far) = raised {
            let p = spot(turn, far + ROOM_M);
            if over(p).is_some_and(|h| h.abs() <= 0.35) {
                return p;
            }
        }
    }
    let level = [FRONT_M, 1.5, 2.4].into_iter().find(|&far| over(spot(0.0, far)).is_some_and(|h| h.abs() <= 0.35));
    spot(0.0, level.unwrap_or(FRONT_M))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const DOOR: [f32; 3] = [100.0, 200.0, 5.0];
    const BY: [f32; 3] = [112.0, 200.0, 6.0];

    fn someone(id: u32, model: u64, pos: [f32; 3]) -> Near {
        Near {
            handle: [id as u64, 0],
            id,
            kind: crowd::Kind::Person,
            model,
            pos,
            heading: 90.0,
            mission: true,
            player: false,
            dead: false,
            train: false,
            ride: None,
        }
    }

    fn model(kind: Kind) -> u64 {
        SELLERS.iter().find(|s| s.0 == kind).unwrap().1[0]
    }

    fn door(kind: Kind) -> Point {
        Point { kind, at: DOOR, stand: None }
    }

    #[test]
    fn a_model_sells_one_kind_of_thing() {
        let mut all: Vec<u64> = SELLERS.iter().flat_map(|s| s.1).copied().collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert!(all.len() == n && n > 60 && !all.contains(&0));
        assert!(has_seller(Kind::Guns) && !has_seller(Kind::Machine) && !has_seller(Kind::Paint));
    }

    #[test]
    fn the_circle_goes_from_the_door_to_the_front_of_the_seller() {
        let (mut g, mut s) = (FakeGame::default(), Sellers::default());
        g.ground = Some(5.0);
        let people = [someone(1, model(Kind::Guns), BY), someone(2, 0x1234, [103.0, 200.0, 6.0])];
        assert!(!s.look(&mut g, 0, &people) && !s.look(&mut g, 1000, &people), "they may be on their way");
        assert!(s.look(&mut g, 3000, &people) && !s.look(&mut g, 4000, &people), "once");
        // Facing 90 degrees is facing the lower x.
        let mut points = vec![door(Kind::Guns), door(Kind::Barber), Point { at: [104.0, 203.0, 5.0], ..door(Kind::Guns) }];
        s.place(&mut points);
        assert_eq!(points.len(), 2, "one circle a shop");
        let stand = points.iter().find(|p| p.kind == Kind::Guns).unwrap().stand.unwrap();
        assert!(flat(stand, [112.0 - FRONT_M, 200.0, 0.0]) < 0.01 && stand[2] == 5.0, "{stand:?}");
        assert_eq!(points.iter().find(|p| p.kind == Kind::Barber).unwrap().stand, None);
    }

    #[test]
    fn one_is_served_on_the_other_side_of_the_counter() {
        let mut g = FakeGame::default();
        (g.ground, g.counter) = (Some(5.0), Some((110.2, 111.3, 1.0)));
        let p = stand(&mut g, BY, 90f32.to_radians());
        assert!((108.8..109.8).contains(&p[0]) && (p[1] - 200.0).abs() < 0.01 && p[2] == 5.0, "{p:?}");
        // Turned a little away from it, still across it.
        let p = stand(&mut g, BY, 70f32.to_radians());
        assert!(p[0] < 110.2 && p[2] == 5.0, "{p:?}");
    }

    #[test]
    fn someone_who_walks_or_is_no_seller_moves_nothing() {
        let (mut g, mut s) = (FakeGame::default(), Sellers::default());
        for i in 0..10 {
            let on = [BY[0] + i as f32, BY[1], BY[2]];
            let dead = Near { dead: true, ..someone(3, model(Kind::Guns), BY) };
            assert!(!s.look(&mut g, i * 1000, &[someone(1, model(Kind::Guns), on), someone(2, 0x1234, BY), dead]));
        }
    }

    #[test]
    fn a_shop_the_tables_do_not_have_is_one_and_the_second_seller_adds_none() {
        let (mut g, mut s) = (FakeGame::default(), Sellers::default());
        let people = [someone(1, model(Kind::Grocery), BY), someone(2, model(Kind::Liquor), [114.0, 200.0, 6.0])];
        s.look(&mut g, 0, &people);
        s.look(&mut g, 3000, &people);
        let mut points = Vec::new();
        s.place(&mut points);
        assert_eq!(points.iter().map(|p| (p.kind, p.at)).collect::<Vec<_>>(), [(Kind::Grocery, BY)]);
        // A petrol station's own point takes it, as what it is.
        let mut points = vec![door(Kind::Fuel)];
        s.place(&mut points);
        assert!(points.len() == 1 && points[0].kind == Kind::Fuel && points[0].stand.is_some());
        // The counter moves when nobody is at the old one any more.
        let moved = [someone(5, model(Kind::Grocery), [118.0, 200.0, 6.0])];
        s.look(&mut g, 4000, &moved);
        assert!(s.look(&mut g, 7000, &moved));
        assert_eq!(s.known().len(), 1);
    }

    #[test]
    fn what_is_kept_is_read_again() {
        let all = [Seller { kind: Kind::Tattoo, by: BY, stand: [1.5, -2.25, 3.0] }];
        assert_eq!(read(&write(&all)), all);
        assert!(read("99 1 2 3 4 5 6\nx\n0 1 2 3\n").is_empty());
    }
}
