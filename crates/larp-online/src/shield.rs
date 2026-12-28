//! What keeps a copy of someone's vehicle whole: only its owner's game says what happens to it
//! ([`crate::condition`]). Not being hurt is not enough: a copy that cannot be hurt still loses its
//! doors and wheels, bends and burns. The switches are those FasterMP puts on its copies
//! (`world.rs`, GPL-3.0-or-later), the proofs those of ViceLink (`vehicles.rs`, GPL-3.0-or-later),
//! after a copy of theirs that crashed on one side only killed its passenger.

use crate::natives::{Id, id};

/// Fire, explosions, collisions and the rest, without bullets (1) and blows (16): a vehicle that
/// cannot be hurt has none of those either.
const PROOFS: u64 = 0xEE;
/// Of the player beside someone: a collision, and only that.
pub(crate) const COLLISION: u64 = 8;

/// What is asked of the game to put it on or take it off: the command, and what follows the vehicle.
pub(crate) fn orders(on: bool) -> [(&'static Id, Vec<u64>); 7] {
    let (yes, no) = (on as u64, !on as u64);
    [
        (&id::SET_VEHICLE_CAN_BREAK, vec![no]),
        (&id::SET_VEHICLE_WHEELS_CAN_BREAK, vec![no]),
        (&id::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED, vec![no]),
        (&id::SET_VEHICLE_STRONG, vec![yes]),
        (&id::SET_DISABLE_VEHICLE_ENGINE_FIRES, vec![yes]),
        (&id::SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE, vec![yes]),
        (&id::SET_ENTITY_PROOFS, vec![yes * PROOFS, 0]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_switch_goes_back() {
        for ((a, on), (b, off)) in orders(true).into_iter().zip(orders(false)) {
            assert_eq!((a.hash, on.len() + 2, off.len() + 2), (b.hash, a.cells, b.cells), "{}", a.name);
            assert_ne!(on[0], off[0], "{}", a.name);
        }
        assert_eq!(orders(false)[6].1, [0, 0], "no proof left");
    }
}
