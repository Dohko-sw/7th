//! What our own furniture is good for. Its sizes are exactly known, so each place is said here as
//! it is, in the piece's own centimetres, and nothing of it is guessed or measured.

use super::bath::{BATH_FLOOR, SEAT, TRAY};
use crate::act::{COUNTER, Does, Known, MIRROR, Move, Room, SHOWER, Spot, both, her, his};

/// How far from a front one stands to use what is behind it.
const BEFORE: i32 = 28;

static TOILET: [Move; 2] = [both("chair no back", 0x27CE_4DE8), both("chair", 0x3168_E410)];
/// The back against the end of the bath, the legs along it.
static BATH: [Move; 2] = [both("ground back on wall", 0x928D_0B65), both("ground back on wall 2", 0xFF57_ED99)];
/// The hands at work on something before the belly: the game has no one at a tap.
static HANDS: [Move; 2] = [both("clean bar", 0xBAE8_0858), both("inspect", 0xA178_4D18)];
pub static DRINKS: [Move; 1] = [both("stand drink", 0x68AA_60CB)];
pub static EATS: [Move; 1] = [both("stand eat sandwich", 0xA399_EA23)];
pub static COOKS: [Move; 3] = [his("chop veggies", 0x16A3_A5B3), her("clean bar", 0xBAE8_0858), both("inspect", 0xA178_4D18)];

/// The places of one of ours, from its own point; the first of those at one point is what the key
/// does, another is for the second key.
pub(crate) fn spots(model: &str) -> Vec<Spot> {
    let told = Room { known: Known::Stated, ..Room::default() };
    let spot = |does, at, turn, moves| Spot { does, at, turn, moves, room: told };
    // The cistern is its back, and the bowl fills what is under it.
    let bowl = Room { back: Some([20, 20]), top: 80 - SEAT as i32, front: 29, base: Some(20), known: Known::Stated };
    // Towards it, before its front.
    let front = |does, x: i32, y: i32, moves| spot(does, [x, y - BEFORE, 0], 180, moves);
    let is = |name: &str| model.strip_prefix("7th_").is_some_and(|m| m.starts_with(name));
    match () {
        _ if is("kitchen_sink") => vec![front(Does::Hands, 0, -30, &HANDS), front(Does::Drink, 0, -30, &DRINKS)],
        _ if is("kitchen_hob") => vec![front(Does::Cook, 0, -30, &COOKS)],
        _ if is("kitchen_fridge") => vec![front(Does::Fridge, -6, -44, &EATS)],
        _ if is("kitchen_island") => [40, -40].map(|x| spot(Does::Lean, [x, -45 - 25, 0], 180, &COUNTER[..])).to_vec(),
        _ if is("bath_toilet") => vec![Spot { room: bowl, ..spot(Does::Sit, [0, -4, SEAT as i32], 0, &TOILET) }],
        _ if is("bath_basin") => vec![front(Does::Hands, 0, -23, &HANDS), front(Does::Look, 0, -23, &MIRROR)],
        _ if is("bath_vanity") => vec![front(Does::Hands, 0, -24, &HANDS), front(Does::Look, 0, -24, &MIRROR)],
        _ if is("bath_mirror") => vec![spot(Does::Look, [0, -68, 0], 180, &MIRROR)],
        _ if is("bath_cabinet") => vec![spot(Does::Look, [0, -70, 0], 180, &MIRROR)],
        // The head to the west, the feet under the taps.
        _ if is("bath_tub") => vec![spot(Does::Bath, [-42, 0, BATH_FLOOR as i32], 90, &BATH)],
        _ if is("bath_shower") => vec![spot(Does::Wash, [8, -4, TRAY as i32], 0, &SHOWER)],
        _ => Vec::new(),
    }
}
