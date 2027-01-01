//! The maps of the activities ([`Arena`]): their list, and one drawn by an administrator from above
//! as the outside of a base is ([`super::site`]). The tracks of the races too.

use seventh_house::edit::Yard;
use seventh_house::heist::{self, Arena, USUAL_LASTS, USUAL_MONEY};
use seventh_house::page::{ArenaSays, Mode, Push as Tells, TrackSays};
use seventh_house::race::{self, Track, USUAL_LAPS, USUAL_PRIZE};

use super::calls::For;
use super::page::Desk;
use super::site::Of;
use super::{whereabouts, Homes};
use crate::cash::Money;
use crate::natives::{Entity, Game};

fn says(a: &Arena) -> ArenaSays {
    ArenaSays::new(a, a.zone.first().map_or(String::new(), |c| whereabouts(*c)))
}

fn track_says(t: &Track) -> TrackSays {
    TrackSays::new(t, whereabouts([t.start[0], t.start[1], t.start[2]]))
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
        self.form = None;
        self.work(yard, from, Of::Map(arena), d);
        Ok(())
    }

    /// The piles of money of the map being drawn, where they were put.
    pub(super) fn money_drawn(&self) -> Vec<Money> {
        let map = self.works.as_ref().filter(|w| matches!(w.of, Of::Map(_))).map(|w| w.yard.arena());
        map.map_or_else(Vec::new, |a| a.loot.iter().map(|at| Money::Pile(*at, 1.0)).collect())
    }

    /// The map as it is drawn, with what the page says of it.
    pub(super) fn keep_arena(&mut self, now: u64, n: u32, name: String, money: i64, lasts: u32, d: &mut Desk) {
        let Some((id, yard)) = self.works.as_ref().and_then(|w| if let Of::Map(a) = &w.of { Some((a.id, &w.yard)) } else { None }) else {
            return d.answer(n, Err("ouvre la map de nouveau".into()));
        };
        let arena = Arena { id, name: name.trim().into(), money, lasts, ..yard.arena() };
        match yard.arena_refused().or_else(|| arena.check().err()) {
            Some(why) => d.answer(n, Err(why)),
            None => self.calls.ask(heist::ARENA_PUT, &arena, For::ArenaKept { n }, now),
        }
    }

    pub(super) fn say_tracks(&self, d: &mut Desk) {
        if let Some(all) = &self.tracks {
            d.push(&Tells::Tracks { tracks: all.iter().map(track_says).collect() });
        }
    }

    pub(super) fn list_tracks(&mut self, now: u64, d: &mut Desk) {
        self.calls.ask(race::TRACKS, &(), For::Tracks, now);
        self.say_tracks(d);
        d.show(Mode::Tracks);
    }

    pub(super) fn tracks_are(&mut self, all: Vec<Track>, d: &mut Desk) {
        self.tracks = Some(all);
        self.say_tracks(d);
    }

    /// Goes to draw this track, or a new one from where the player is.
    pub(super) fn build_track(&mut self, g: &mut impl Game, ped: Entity, id: Option<i64>, d: &mut Desk) -> Result<(), String> {
        let (here, from) = self.stands(g, ped)?;
        let known = match id {
            Some(id) => Some(self.tracks.iter().flatten().find(|t| t.id == id).cloned().ok_or("ce circuit n'existe plus")?),
            None => None,
        };
        let yard = Yard::for_track([here[0], here[1], here[2], from[3]], known.as_ref());
        let track = match &known {
            Some(t) => track_says(t),
            None => TrackSays::new(&Track { laps: USUAL_LAPS, prize: USUAL_PRIZE, closed: true, ..Track::default() }, String::new()),
        };
        tracing::info!("online: homes: the track {} is drawn at {:.0?}", track.id, yard.looked_at());
        self.form = None;
        self.work(yard, from, Of::Track(track), d);
        Ok(())
    }

    /// The track as it is drawn, with what the page says of it.
    pub(super) fn keep_track(&mut self, now: u64, n: u32, name: String, laps: u8, prize: i64, d: &mut Desk) {
        let drawn = self.works.as_ref().and_then(|w| if let Of::Track(t) = &w.of { Some((t.id, &w.yard)) } else { None });
        let Some((id, yard)) = drawn else { return d.answer(n, Err("ouvre le circuit de nouveau".into())) };
        let track = Track { id, name: name.trim().into(), laps, prize, ..yard.track() };
        match yard.track_refused().or_else(|| track.check().err()) {
            Some(why) => d.answer(n, Err(why)),
            None => self.calls.ask(race::TRACK_PUT, &track, For::TrackKept { n }, now),
        }
    }
}
