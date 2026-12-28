//! Fights between players. A hit is decided where it is seen: on the game of who strikes, whose
//! copy of the other loses health. It says so in one HIT event, the server checks it and passes it
//! on to the one struck alone, and their game does it to their own body. The shape of it is
//! VI:MP's and FasterMP's (GPL-3.0-or-later). See CREDITS.md.
//!
//! An older game or server knows no event 20 and drops it.

/// [`Hit`]; from who strikes to the server, and from the server to who is struck.
pub const EVENT_HIT: u8 = 20;

/// What the game calls bare hands.
pub const UNARMED: u32 = 0x5595_784F;
/// The most one hit takes: more than a full body has, as a shot at the head does.
pub const MOST_DAMAGE: u16 = 250;
/// Nobody is hurt by another player this long after coming back to life or into the world.
pub const SAFE_MS: u64 = 3_000;

/// What is swung, not fired (VI:MP's `client/combat.h`).
const MELEE: [u32; 18] = [
    UNARMED, 0xA271_9263, 0x29E4_8687, 0xA856_495A, 0xE957_8D10, 0xD39B_ACD9, 0x673F_E88A, 0xDFD9_E0BA, 0x6B99_2EEE, 0x1F1A_340C,
    0x8D61_85FC, 0x3DEF_9F33, 0x3BB4_EDF6, 0xED6E_6008, 0xE107_D85A, 0x25DC_BACC, 0x44B3_E022, 0xF575_FF13,
];

pub fn is_melee(weapon: u32) -> bool {
    weapon == 0 || MELEE.contains(&weapon)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Blow,
    Shot,
}

/// One blow, or what one shot did to one player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub victim: u16,
    pub weapon: u32,
    pub damage: u16,
    pub kind: Kind,
    /// It knocks them down.
    pub down: bool,
}

impl Hit {
    pub fn encode(&self) -> Vec<u8> {
        let mut v = self.victim.to_le_bytes().to_vec();
        v.extend(self.weapon.to_le_bytes());
        v.extend(self.damage.to_le_bytes());
        v.extend([(self.kind == Kind::Shot) as u8, self.down as u8]);
        v
    }

    pub fn decode(d: &[u8]) -> Option<Hit> {
        let d: &[u8; 10] = d.try_into().ok()?;
        let kind = match d[8] {
            0 => Kind::Blow,
            1 => Kind::Shot,
            _ => return None,
        };
        let damage = u16::from_le_bytes([d[6], d[7]]);
        (damage > 0 && d[9] <= 1).then_some(Hit {
            victim: u16::from_le_bytes([d[0], d[1]]),
            weapon: u32::from_le_bytes([d[2], d[3], d[4], d[5]]),
            damage,
            kind,
            down: d[9] == 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_goes_there_and_back_and_a_broken_one_is_none() {
        let hit = Hit { victim: 513, weapon: 0x362C_337E, damage: 34, kind: Kind::Shot, down: true };
        let d = hit.encode();
        assert_eq!((d.len(), Hit::decode(&d)), (10, Some(hit)));
        let mut long = d.clone();
        long.push(0);
        let changed = |i: usize, to: u8| {
            let mut d = d.clone();
            d[i] = to;
            d
        };
        for bad in [long, d[..9].to_vec(), changed(6, 0), changed(8, 2), changed(9, 2)] {
            assert_eq!(Hit::decode(&bad), None, "{bad:?}");
        }
    }

    #[test]
    fn hands_and_blades_are_swung() {
        assert!(is_melee(0) && is_melee(UNARMED) && is_melee(0x6B99_2EEE));
        assert!(!is_melee(0x362C_337E));
    }
}
