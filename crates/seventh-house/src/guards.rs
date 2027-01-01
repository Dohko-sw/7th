//! The guards of a group's base: how many, where each stands, and what they are. All of it follows
//! from the base and from the group's reputation, so that the server and every game find the same.

use crate::talk::Site;

/// Nobody has more than this.
pub const MOST: usize = 16;
/// Beside the door, and before it.
const BESIDE_M: f32 = 1.8;
const BEFORE_M: f32 = 0.9;
/// Within the edge of the grounds.
const INSIDE_M: f32 = 2.0;
/// None stands nearer than this to the door, or to where vehicles pass.
const CLEAR_M: f32 = 4.5;

/// Where one stands, on the ground, and which way they look (radians, as [`Site`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Post {
    pub at: [f32; 3],
    pub heading: f32,
}

/// What the guards of a tier are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kit {
    /// The people they are, one after the other.
    pub models: &'static [u64],
    pub weapon: u32,
    /// In hundredths.
    pub accuracy: i32,
}

const PISTOL: u32 = 0x362C_337E;
const MACHINE_PISTOL: u32 = 0x241C_85A2;
const RIFLE: u32 = 0x9B87_7501;

/// Some of the neighbourhood, at first.
const GANG: &[u64] = &[0xbc50_b64d_025b_33b9, 0x738d_7dea_1347_ccc9, 0x7048_25b7_38d5_9ad6, 0x724a_bb11_bf7f_968f];
/// Then those who do this alone.
const GUARDS: &[u64] = &[0xb878_414f_80df_5b42, 0x6ee1_5340_10e2_4b98, 0x760b_4753_9ccb_62ef];
/// Then people in suits.
const SUITS: &[u64] = &[
    0x0cf7_d6e4_2b58_5a9f,
    0x60ef_4825_ce79_bdfe,
    0xafc1_af61_fa61_5800,
    0xb872_8e14_ed85_61c8,
    0x4c52_6f3b_ba2d_8444,
    0x89ea_2441_b3e2_733e,
    0x338c_29cb_996d_7d58,
    0xf634_49a8_e51d_b6a3,
];

/// `tier`: as [`crate::talk::TIERS`], from 1.
pub fn kit(tier: u8) -> Kit {
    let (models, weapon, accuracy) = match tier {
        0 | 1 => (GANG, PISTOL, 12),
        2 => (GANG, PISTOL, 18),
        3 => (GUARDS, PISTOL, 24),
        4 => (GUARDS, MACHINE_PISTOL, 24),
        5 => (SUITS, MACHINE_PISTOL, 30),
        6 => (SUITS, MACHINE_PISTOL, 38),
        _ => (SUITS, RIFLE, 45),
    };
    Kit { models, weapon, accuracy }
}

/// What they hold and how well they aim, for a player.
pub fn arms(tier: u8) -> String {
    let k = kit(tier);
    let weapon = match k.weapon {
        PISTOL => "Pistolet",
        MACHINE_PISTOL => "Pistolet-mitrailleur",
        _ => "Fusil d'assaut",
    };
    format!("{weapon}, précision {} %", k.accuracy)
}

/// How large its grounds are, in m².
pub fn area(zone: &[[f32; 3]]) -> f32 {
    let next = |i: usize| zone[(i + 1) % zone.len()];
    (zone.iter().enumerate().map(|(i, a)| a[0] * next(i)[1] - next(i)[0] * a[1]).sum::<f32>() / 2.0).abs()
}

fn how_many(site: Option<&Site>, tier: u8, more: usize) -> usize {
    let size = match site.filter(|s| s.zone.len() >= 3).map(|s| area(&s.zone)) {
        None => 2,
        Some(a) if a < 500.0 => 3,
        Some(a) if a < 1_500.0 => 4,
        Some(a) if a < 4_000.0 => 6,
        Some(_) => 8,
    };
    (size + tier.saturating_sub(1) as usize / 2 + more).min(MOST)
}

/// `door`: as in [`crate::talk::Home`]. `more`: those the group added ([`crate::perks::guards`]).
pub fn posts(door: [f32; 4], site: Option<&Site>, tier: u8, more: usize) -> Vec<Post> {
    let most = how_many(site, tier, more);
    let ahead = |h: f32| [-h.sin(), h.cos()];
    let right = |h: f32| [h.cos(), h.sin()];
    let beside = |p: [f32; 4], along: f32, side: f32| {
        let (a, r) = (ahead(p[3]), right(p[3]));
        Post { at: [p[0] + a[0] * along + r[0] * side, p[1] + a[1] * along + r[1] * side, p[2]], heading: p[3] }
    };
    let mut all = vec![beside(door, BEFORE_M, BESIDE_M), beside(door, BEFORE_M, -BESIDE_M)];
    let passes: Vec<[f32; 4]> = site.into_iter().flat_map(|s| [s.garage, s.exit]).flatten().collect();
    if let Some(g) = site.and_then(|s| s.garage) {
        // On the side away from where the vehicles come out.
        let sides = [3.5, -3.5].map(|side| beside(g, 0.0, side));
        let clear = |p: &Post| site.and_then(|s| s.exit).map_or(0.0, |e| (e[0] - p.at[0]).hypot(e[1] - p.at[1]));
        all.push(if clear(&sides[0]) >= clear(&sides[1]) { sides[0] } else { sides[1] });
    }
    let Some(site) = site.filter(|s| s.zone.len() >= 3) else {
        // No grounds: the others before the door, two by two.
        let rows = (1..).flat_map(|n| [1.0, -1.0].map(|side| beside(door, BEFORE_M + 2.0 * n as f32, side * (BESIDE_M + 0.6 * n as f32))));
        all.extend(rows.take(more));
        all.truncate(most);
        return all;
    };
    all.truncate(most);
    let zone = &site.zone;
    let edges: Vec<([f32; 3], [f32; 3], f32)> = (0..zone.len())
        .map(|i| (zone[i], zone[(i + 1) % zone.len()]))
        .map(|(a, b)| (a, b, (b[0] - a[0]).hypot(b[1] - a[1])))
        .collect();
    let round: f32 = edges.iter().map(|e| e.2).sum();
    let on = |along: f32| {
        let mut left = along.rem_euclid(round);
        let &(a, b, long) = edges.iter().find(|e| if left <= e.2 { true } else { left -= e.2; false }).unwrap_or(&edges[0]);
        let t = if long > 0.0 { (left / long).clamp(0.0, 1.0) } else { 0.0 };
        let p: [f32; 3] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
        let across = [(b[1] - a[1]) / long.max(0.01), -(b[0] - a[0]) / long.max(0.01)];
        [1.0, -1.0].map(|s| [across[0] * s, across[1] * s]).into_iter().find_map(|out| {
            let at = [p[0] - out[0] * INSIDE_M, p[1] - out[1] * INSIDE_M, p[2]];
            site.holds(at).then(|| Post { at, heading: (-out[0]).atan2(out[1]) })
        })
    };
    let more = most - all.len();
    for i in 0..more {
        let from = (i as f32 + 0.5) / more as f32 * round;
        let free = |p: &Post| {
            let off = |q: &[f32]| (q[0] - p.at[0]).hypot(q[1] - p.at[1]);
            off(&door) >= CLEAR_M && passes.iter().all(|q| off(q) >= CLEAR_M) && all.iter().all(|q| off(&q.at) >= 3.0)
        };
        let found = (0..8).filter_map(|k| on(from + k as f32 * 3.0)).find(free);
        all.extend(found);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOOR: [f32; 4] = [20.0, 1.0, 5.0, 0.0];

    fn yard(x: f32, y: f32) -> Site {
        let zone = vec![[0.0, 0.0, 5.0], [x, 0.0, 5.0], [x, y, 6.0], [0.0, y, 6.0]];
        Site { zone, garage: Some([8.0, 6.0, 5.0, 0.0]), exit: Some([12.0, 9.0, 5.0, 0.0]), ..Site::default() }
    }

    #[test]
    fn larger_grounds_and_a_better_name_have_more_of_them() {
        assert_eq!([0, 2, 4, 6].map(|more| posts(DOOR, None, 1, more).len()), [2, 4, 6, 8]);
        let n = |x: f32, y: f32, tier| posts(DOOR, Some(&yard(x, y)), tier, 0).len();
        assert_eq!([n(30.0, 15.0, 1), n(40.0, 30.0, 1), n(60.0, 50.0, 1), n(100.0, 80.0, 1)], [3, 4, 6, 8]);
        assert_eq!([n(100.0, 80.0, 3), n(100.0, 80.0, 5), n(100.0, 80.0, 7)], [9, 10, 11]);
        let more = [0, 2, 4, 6].map(|more| posts(DOOR, Some(&yard(60.0, 50.0)), 1, more).len());
        assert_eq!(more, [6, 8, 10, 12]);
        assert!((1..=7).all(|t| posts(DOOR, Some(&yard(300.0, 300.0)), t, 6).len() <= MOST));
        assert_eq!((arms(1), arms(7)), ("Pistolet, précision 12 %".into(), "Fusil d'assaut, précision 45 %".into()));
    }

    #[test]
    fn they_stand_on_the_grounds_look_out_and_leave_the_way_free() {
        let site = yard(100.0, 80.0);
        // Drawn one way round or the other.
        let mut back = site.clone();
        back.zone.reverse();
        for site in [site, back] {
            let all = posts(DOOR, Some(&site), 7, 4);
            for p in &all {
                assert!(site.holds(p.at), "{p:?}");
                let off = |q: [f32; 4]| (q[0] - p.at[0]).hypot(q[1] - p.at[1]);
                assert!(off(site.exit.unwrap()) >= 3.0 && off(site.garage.unwrap()) >= 3.0, "{p:?}");
            }
            // Those of the edge.
            for p in &all[3..] {
                let (s, c) = p.heading.sin_cos();
                assert!(!site.holds([p.at[0] - s * 3.0, p.at[1] + c * 3.0, 0.0]), "looks out: {p:?}");
            }
            for (i, a) in all.iter().enumerate() {
                assert!(all[i + 1..].iter().all(|b| (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]) >= 2.9));
            }
        }
    }

    #[test]
    fn grounds_that_are_a_line_or_a_point_break_nothing() {
        for zone in [vec![[1.0, 1.0, 0.0]; 4], vec![[0.0, 0.0, 0.0], [9.0, 0.0, 0.0], [4.0, 0.0, 0.0]]] {
            let site = Site { zone, ..Site::default() };
            assert!((1..=7).all(|t| posts(DOOR, Some(&site), t, 6).iter().all(|p| p.at.iter().all(|v| v.is_finite()))));
        }
    }

    #[test]
    fn the_first_are_of_the_street_and_the_last_wear_suits() {
        assert_eq!(kit(1).models, GANG);
        assert_eq!(kit(7).models, SUITS);
        assert!((1..7).all(|t| kit(t).accuracy <= kit(t + 1).accuracy));
        assert_eq!(kit(200), kit(7));
    }
}
