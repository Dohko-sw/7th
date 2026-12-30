//! What is the same for everyone in the world: the hour, the weather, and where the players are.

use crate::{R, W};

/// The weathers the game takes, by their script names (FasterMP, GPL-3.0, found them in the game).
pub const WEATHERS: [(&str, u32); 9] = [
    ("sunny", 0x614A_1F91),
    ("clear", 0x36A8_3D84),
    ("clouds", 0x30FD_AF5C),
    ("overcast", 0xBB89_8D2D),
    ("fog", 0xD61B_DE01),
    ("drizzle", 0x995C_7F44),
    ("rain", 0x54A6_9840),
    ("thunder", 0xB677_829F),
    ("hurricane", 0x320D_0951),
];

const DAY_S: u64 = 86_400;

/// KIND_SKY: the hour and the weather, from which each game goes on by the shared clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sky {
    /// The shared clock, and the second of the game's day it was then.
    pub clock: u32,
    pub second: u32,
    /// A minute of the game lasts so many ms.
    pub minute_ms: u32,
    /// The weather goes from the one to the other since then on the shared clock, for so many ms.
    pub from: u32,
    pub to: u32,
    pub since: u32,
    pub lasts: u32,
}

impl Sky {
    pub fn encode(&self) -> Vec<u8> {
        let all = [self.clock, self.second, self.minute_ms, self.from, self.to, self.since, self.lasts];
        all.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    pub fn decode(b: &[u8]) -> Option<Sky> {
        let mut r = R(b);
        let mut one = || r.u32();
        let sky = Sky { clock: one()?, second: one()?, minute_ms: one()?, from: one()?, to: one()?, since: one()?, lasts: one()? };
        let known = |w: u32| WEATHERS.iter().any(|k| k.1 == w);
        (sky.minute_ms > 0 && u64::from(sky.second) < DAY_S && known(sky.from) && known(sky.to)).then_some(sky)
    }

    /// The second of the game's day at `t` of the shared clock.
    pub fn second_at(&self, t: u32) -> u32 {
        let went = i64::from(crate::tdiff(t, self.clock)) * 60 / i64::from(self.minute_ms);
        (i64::from(self.second) + went).rem_euclid(DAY_S as i64) as u32
    }

    /// How far the weather has changed at `t`, 0 to 1.
    pub fn part_at(&self, t: u32) -> f32 {
        if self.from == self.to || self.lasts == 0 {
            return 1.0;
        }
        (crate::tdiff(t, self.since) as f32 / self.lasts as f32).clamp(0.0, 1.0)
    }
}

/// KIND_WHERE: where the other players are, however far.
#[derive(Debug, Clone, PartialEq)]
pub struct Whereabouts {
    pub net: u16,
    pub name: String,
    pub pos: [f32; 3],
}

pub fn encode_where(all: &[Whereabouts]) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.u16(all.len() as u16);
    for p in all {
        w.u16(p.net);
        w.str(&p.name);
        p.pos.iter().for_each(|v| w.f32(*v));
    }
    w.0
}

pub fn decode_where(b: &[u8]) -> Option<Vec<Whereabouts>> {
    let mut r = R(b);
    let n = r.u16()?;
    (0..n).map(|_| Some(Whereabouts { net: r.u16()?, name: r.str()?, pos: [r.f32()?, r.f32()?, r.f32()?] })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_has_the_same_hour_and_weather() {
        let s = Sky { clock: u32::MAX - 999, second: 86_340, minute_ms: 2_000, from: WEATHERS[1].1, to: WEATHERS[6].1, since: 5_000, lasts: 30_000 };
        assert_eq!(Sky::decode(&s.encode()), Some(s));
        assert_eq!((s.second_at(s.clock), s.second_at(0), s.second_at(1_000)), (86_340, 86_370, 0), "past midnight and past the clock's end");
        assert_eq!((s.part_at(0), s.part_at(20_000), s.part_at(90_000)), (0.0, 0.5, 1.0));
        assert_eq!(Sky { from: s.to, ..s }.part_at(0), 1.0);
        for bad in [Sky { minute_ms: 0, ..s }, Sky { second: 86_400, ..s }, Sky { to: 5, ..s }] {
            assert_eq!(Sky::decode(&bad.encode()), None);
        }
        assert_eq!(Sky::decode(&s.encode()[..27]), None);
    }

    #[test]
    fn the_players_places_round_trip() {
        let all: Vec<_> = (0..40).map(|i| Whereabouts { net: i, name: format!("Zoë {i}"), pos: [i as f32, -4_000.5, 12.0] }).collect();
        let b = encode_where(&all);
        assert_eq!(decode_where(&b), Some(all));
        assert_eq!((decode_where(&encode_where(&[])), decode_where(&b[..b.len() - 1])), (Some(vec![]), None));
    }
}
