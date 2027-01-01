//! Where the deliveries of loot go ([`seventh_house::haul`]): the list of the points, where an
//! administrator adds one where they stand, moves one there, or takes one away.

use seventh_house::haul::{self, Drop};
use seventh_house::page::{DropSays, Mode, Push as Tells};

use super::calls::For;
use super::page::Desk;
use super::{whereabouts, Homes};
use crate::natives::{Entity, Game};

impl Homes {
    pub(super) fn list_drops(&mut self, now: u64, d: &mut Desk) {
        self.calls.ask(haul::DROPS, &(), For::Drops { n: 0 }, now);
        d.show(Mode::Drops);
    }

    /// The nearest first; `me`: where the player is.
    pub(super) fn say_drops(&self, all: &[Drop], me: Option<[f32; 3]>, d: &mut Desk) {
        let far = |p: &Drop| me.map_or(0, |m| (p.at[0] - m[0]).hypot(p.at[1] - m[1]).round() as i32);
        let mut drops: Vec<DropSays> = all.iter().map(|p| DropSays { id: p.id, place: whereabouts(p.at), far: far(p) }).collect();
        drops.sort_by_key(|p| p.far);
        d.push(&Tells::Drops { drops });
    }

    /// A new point where the player stands, or this one moved there.
    pub(super) fn put_drop(&mut self, g: &mut impl Game, now: u64, ped: Entity, n: u32, id: Option<i64>, d: &mut Desk) {
        match self.stands(g, ped) {
            Ok(([x, y, z, _], _)) => self.calls.ask(haul::DROP_PUT, &Drop { id: id.unwrap_or(0), at: [x, y, z] }, For::Drops { n }, now),
            Err(why) => d.answer(n, Err(why)),
        }
    }
}
