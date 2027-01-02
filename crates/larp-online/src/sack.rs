//! The player's bag for loot, and the boots of vehicles: what the menu and the screen of a storage
//! say of them, and which boot one stands at. The server holds and counts it all
//! ([`seventh_house::sack`]).

use seventh_house::loot::{KG, Kit, Loot, trailers, trunk};
use seventh_house::sack::{BOOT, trips};
use seventh_proto::condition::C_WRECK;

use crate::crowd::{Kind, Near};
use crate::natives::{Entity, Game};

/// Grams in kilos, as one reads them: `12`, `0,3`, `1 500`.
pub(crate) fn kilos(grams: i64) -> String {
    let grams = grams.max(0) as u64;
    let whole = crate::ui::spaced(grams / KG as u64);
    match grams % KG as u64 / 100 {
        0 => whole,
        tenth => format!("{whole},{tenth}"),
    }
}

/// `12 / 30 kg`.
pub(crate) fn filled(used: i64, room: i64) -> String {
    format!("{} / {} kg", kilos(used), kilos(room))
}

/// What is in the bag, and how much it takes.
pub(crate) fn of_kit(kit: &Kit) -> String {
    kit.bag.map_or("Aucun".into(), |b| filled(kit.load.grams(), b.room()))
}

/// The vehicle one came with, when what is stored does not go in it at once.
pub(crate) fn too_much(stored: i64, model: u64) -> Option<String> {
    let room = trunk(model);
    let n = trips(stored, room);
    let trailer = if trailers(stored) > 1 { format!("{} remorques", trailers(stored)) } else { "une remorque".into() };
    match n {
        _ if stored <= 0 => None,
        0 => Some(format!("Il reste {} kg : ce véhicule n'a pas de coffre, prends-en un autre ou {trailer}.", kilos(stored))),
        1 => None,
        n => Some(format!("Il reste {} kg : {n} voyages avec ce véhicule, ou {trailer}.", kilos(stored))),
    }
}

/// On foot this near behind a vehicle, beside its middle line: as [`crate::theft`] has it, with room
/// for a long boot lid.
const BEHIND_M: f32 = 1.9;
const ASIDE_M: f32 = 1.3;
const AROUND_M: f32 = 12.0;
/// A vehicle slower than this stands.
const STANDS: f32 = 0.5;
const LOOK_MS: u64 = 250;
/// What the game says of a door anyone opens.
const UNLOCKED: [i32; 2] = [0, 1];

/// The boot one stands at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Boot {
    pub car: Entity,
    pub net: u16,
    pub model: u64,
}

/// Looks for a boot a few times a second.
#[derive(Debug, Default)]
pub(crate) struct Boots {
    at: u64,
    here: Option<Boot>,
    /// The last vehicle one drove, and its model: its boot opens whatever its doors say.
    pub drove: Option<(Entity, u64)>,
}

impl Boots {
    /// `uses`: the one in use, which stays as long as one stands there. `net_of`: the server's number
    /// of a vehicle, without which there is nothing to open.
    pub fn step(&mut self, g: &mut impl Game, now: u64, ped: Entity, pos: [f32; 3], uses: Option<Boot>, net_of: impl Fn(Entity) -> Option<u16>) -> Option<Boot> {
        if let Some(car) = g.vehicle_of(ped) {
            if now >= self.at {
                self.at = now + LOOK_MS;
                let drives = g.in_seat(car, -1) == Some(ped);
                self.drove = g.model_of(car).filter(|_| drives).map(|m| (car, m)).or(self.drove);
            }
            self.here = None;
        } else if now >= self.at {
            self.at = now + LOOK_MS;
            self.here = self.look(g, pos, uses, net_of);
        }
        self.here
    }

    fn look(&self, g: &mut impl Game, pos: [f32; 3], uses: Option<Boot>, net_of: impl Fn(Entity) -> Option<u16>) -> Option<Boot> {
        let near = g.streets(pos, AROUND_M)?;
        let theirs = |car: Entity| self.drove.is_some_and(|d| d.0 == car) || uses.is_some_and(|b| b.car == car);
        let cars = near.iter().filter(|n| n.kind == Kind::Vehicle && !n.train && !n.dead && trunk(n.model) > 0);
        cars.filter_map(|n| Some(Boot { car: n.handle, net: net_of(n.handle)?, model: n.model }).filter(|_| at_boot(g, n, pos) && opens(g, n.handle, theirs(n.handle)))).next()
    }
}

/// Whether `pos` is right behind it, and it stands.
fn at_boot(g: &mut impl Game, car: &Near, pos: [f32; 3]) -> bool {
    let (Some((min, max)), Some(at)) = (g.model_size(car.model), g.coords(car.handle)) else { return false };
    let heading = g.heading(car.handle).unwrap_or(car.heading).to_radians();
    let d = [pos[0] - at[0], pos[1] - at[1]];
    let ahead = [-heading.sin(), heading.cos()];
    let along = d[0] * ahead[0] + d[1] * ahead[1];
    let across = d[0] * ahead[1] - d[1] * ahead[0];
    let back = min[1].min(-0.5);
    (back - BEHIND_M..back + 0.3).contains(&along)
        && across.abs() < ASIDE_M.max((max[0] - min[0]) * 0.5)
        && (pos[2] - at[2]).abs() < 2.5
        && g.velocity(car.handle).is_none_or(|v| v.iter().map(|v| v * v).sum::<f32>() < STANDS * STANDS)
}

/// A closed one is for the crowbar ([`crate::theft`]), but for whom it belongs to.
fn opens(g: &mut impl Game, car: Entity, theirs: bool) -> bool {
    let state = g.condition(car, 0, None).unwrap_or_default();
    let open = (state.open | state.doors_off) & 1 << BOOT != 0;
    !state.is(C_WRECK) && (theirs || open || g.door_lock(car).is_some_and(|l| UNLOCKED.contains(&l)))
}

/// The drawing of a kind of loot on the page.
pub(crate) fn kind(what: Loot) -> &'static str {
    match what {
        Loot::Bills => "cash",
        Loot::Jewel | Loot::Gem => "gem",
        Loot::Watch => "watch",
        Loot::Gold => "gold",
        Loot::Weed | Loot::Joint | Loot::VapeOil => "weed",
        Loot::Coke | Loot::HalfCoke | Loot::CutCoke | Loot::CokeBag | Loot::Crystal => "powder",
        Loot::Pills | Loot::Acid | Loot::AcidBag | Loot::Drank | Loot::Shrooms | Loot::Steroids | Loot::Ecstasy | Loot::Molly => "drug",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_read_as_one_says_them() {
        assert_eq!([0, 340, 999, 12_000, 1_500_000, -5].map(kilos), ["0", "0,3", "0,9", "12", "1 500", "0"]);
        assert_eq!(filled(12_000, 30_000), "12 / 30 kg");
        assert_eq!(of_kit(&Kit::default()), "Aucun");
    }

    #[test]
    fn too_much_for_one_vehicle_says_how_often_it_has_to_come() {
        let of = |class: &str| seventh_house::vehicles::all().into_iter().find(|v| v.2 == class).unwrap().0;
        let off_road = of("Tout-terrain");
        assert_eq!(too_much(640 * KG, off_road).unwrap(), "Il reste 640 kg : 3 voyages avec ce véhicule, ou une remorque.");
        assert_eq!((too_much(250 * KG, off_road), too_much(0, off_road)), (None, None));
        assert!(too_much(12_000 * KG, off_road).unwrap().ends_with("ou 3 remorques."));
        assert!(too_much(KG, of("Motos et vélos")).unwrap().contains("pas de coffre"));
    }
}
