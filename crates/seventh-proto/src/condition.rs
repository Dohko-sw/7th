//! The state a vehicle is in, beside where it is: doors, damage, lights, horn, siren
//! ([`crate::NODE_CONDITION`]). A node of its own, so a game that does not know it ignores it.
//!
//! What is worth sending and the health in steps of 1/250 are from ReVIved-MP
//! (<https://github.com/ReVIvedMP/ReVIved-MP>) by way of VI:MP, both GPL-3.0-or-later.

/// Doors, wheels and windows by the game's index: 0 to 5.
pub const PARTS: u8 = 6;
pub const WHOLE: u8 = 250;

pub const C_LIGHTS: u16 = 1 << 0;
pub const C_HIGH_BEAMS: u16 = 1 << 1;
/// Both: the hazard lights.
pub const C_LEFT: u16 = 1 << 2;
pub const C_RIGHT: u16 = 1 << 3;
pub const C_HORN: u16 = 1 << 4;
pub const C_SIREN: u16 = 1 << 5;
pub const C_SIREN_HEARD: u16 = 1 << 6;
pub const C_ENGINE: u16 = 1 << 7;
pub const C_ROOF_DOWN: u16 = 1 << 8;
pub const C_FIRE: u16 = 1 << 9;
pub const C_WRECK: u16 = 1 << 10;

/// Health steps under this are not worth telling.
const HEALTH_STEP: u8 = 8;
/// The dirt goes in 16 steps.
pub const DIRT_STEPS: u8 = 15;
const SIZE: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Condition {
    /// Bit = the door, the wheel or the window.
    pub open: u8,
    pub doors_off: u8,
    pub tyres: u8,
    pub windows: u8,
    pub body: u8,
    pub engine: u8,
    pub flags: u16,
    pub dirt: u8,
}

impl Default for Condition {
    fn default() -> Condition {
        Condition { open: 0, doors_off: 0, tyres: 0, windows: 0, body: WHOLE, engine: WHOLE, flags: 0, dirt: 0 }
    }
}

impl Condition {
    pub fn is(&self, flag: u16) -> bool {
        self.flags & flag != 0
    }

    pub fn encode(&self) -> Vec<u8> {
        let [a, b] = self.flags.to_le_bytes();
        vec![self.open, self.doors_off, self.tyres, self.windows, self.body, self.engine, a, b, self.dirt]
    }

    /// Longer data (a later version's) is read as far as it is known.
    pub fn decode(d: &[u8]) -> Option<Condition> {
        let d = d.get(..SIZE).filter(|_| d.len() <= 64)?;
        let bits = (1 << PARTS) - 1;
        Some(Condition {
            open: d[0] & bits,
            doors_off: d[1] & bits,
            tyres: d[2] & bits,
            windows: d[3] & bits,
            body: d[4].min(WHOLE),
            engine: d[5].min(WHOLE),
            flags: u16::from_le_bytes([d[6], d[7]]),
            dirt: d[8].min(DIRT_STEPS),
        })
    }

    /// Worth telling the others after `last`.
    pub fn differs(&self, last: &Condition) -> bool {
        let far = |a: u8, b: u8| a.abs_diff(b) >= HEALTH_STEP;
        far(self.body, last.body)
            || far(self.engine, last.engine)
            || Condition { body: last.body, engine: last.engine, ..*self } != *last
    }
}

/// A health of 0 to 1 as it is sent.
pub fn health(v: f32) -> u8 {
    if v.is_nan() { WHOLE } else { (v.clamp(0.0, 1.0) * WHOLE as f32).round() as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_condition_goes_there_and_back() {
        let c = Condition { open: 1, tyres: 0x21, body: 100, flags: C_HORN | C_WRECK, dirt: 7, ..Condition::default() };
        let mut d = c.encode();
        assert_eq!(Condition::decode(&d), Some(c));
        d.push(9);
        assert_eq!(Condition::decode(&d), Some(c), "a later version's");
        assert_eq!(Condition::decode(&d[..8]), None);
        assert_eq!(Condition::decode(&[0; 65]), None);
        assert_eq!(Condition::decode(&[0xFF; 9]).unwrap().open, 0x3F);
    }

    #[test]
    fn a_scratch_is_not_worth_telling() {
        let c = Condition::default();
        assert!(!Condition { body: 245, ..c }.differs(&c));
        assert!(Condition { body: 240, ..c }.differs(&c));
        assert!(Condition { flags: C_HORN, ..c }.differs(&c));
        assert_eq!((health(1.4), health(-1.0), health(0.5), health(f32::NAN)), (250, 0, 125, 250));
    }
}
