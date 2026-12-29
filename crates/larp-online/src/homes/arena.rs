//! The maps of the activities ([`Arena`]): their list, and one drawn by an administrator from above
//! as the outside of a base is ([`super::site`]).

use seventh_house::edit::Yard;
use seventh_house::heist::{self, Arena, USUAL_LASTS, USUAL_MONEY};
use seventh_house::page::{ArenaSays, Mode, Push as Tells};

use super::calls::For;
use super::page::Desk;
use super::{whereabouts, Homes};
use crate::natives::{Entity, Game};

fn says(a: &Arena) -> ArenaSays {
    ArenaSays::new(a, a.zone.first().map_or(String::new(), |c| whereabouts(*c)))
}

impl Homes {
    /// Nothing until the server gave them: that there are none is not known before.
    pub(super) fn say_arenas(&self, d: &mut Desk) {
        if let Some(all) = &self.arenas {
            d.push(&Tells::Arenas { arenas: all.iter().map(says).collect() });
        }
    }

    pub(super) fn list_arenas(&mut self, now: u64, d: &mut Desk) {
        self.calls.ask(heist::ARENAS, &(), For::Arenas, now);
        self.say_arenas(d);
        d.show(Mode::Arenas);
    }

    pub(super) fn arenas_are(&mut self, all: Vec<Arena>, d: &mut Desk) {
        self.arenas = Some(all);
        self.say_arenas(d);
    }

    /// Goes to draw this map, or a new one around the player.
    pub(super) fn build_arena(&mut self, g: &mut impl Game, ped: Entity, id: Option<i64>, d: &mut Desk) -> Result<(), String> {
        let (here, from) = self.stands(g, ped)?;
        let known = match id {
            Some(id) => Some(self.arenas.iter().flatten().find(|a| a.id == id).cloned().ok_or("cette map n'existe plus")?),
            None => None,
        };
        let yard = Yard::for_arena([here[0], here[1], here[2], from[3]], known.as_ref());
        let new = || Arena { money: USUAL_MONEY, lasts: USUAL_LASTS, ..Arena::default() };
        let arena = says(&known.unwrap_or_else(new));
        tracing::info!("online: homes: the map {} is drawn at {:.0?}", arena.id, yard.looked_at());
        d.push(&Tells::Arena { arena: arena.clone() });
        self.form = None;
        self.work(yard, from, Some(arena), d);
        Ok(())
    }

    /// The map as it is drawn, with what the page says of it.
    pub(super) fn keep_arena(&mut self, now: u64, n: u32, name: String, money: i64, lasts: u32, d: &mut Desk) {
        let Some((id, yard)) = self.works.as_ref().and_then(|w| Some((w.arena.as_ref()?.id, &w.yard))) else {
            return d.answer(n, Err("ouvre la map de nouveau".into()));
        };
        let arena = Arena { id, name: name.trim().into(), money, lasts, ..yard.arena() };
        match yard.arena_refused().or_else(|| arena.check().err()) {
            Some(why) => d.answer(n, Err(why)),
            None => self.calls.ask(heist::ARENA_PUT, &arena, For::ArenaKept { n }, now),
        }
    }
}
