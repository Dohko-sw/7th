//! Where the deliveries of loot go ([`seventh_house::haul`]): an administrator places all the points
//! in one view over the whole map. They are kept by themselves as they are placed, all at once.

use seventh_house::edit::Yard;
use seventh_house::haul::{self, Drop};
use seventh_house::page::Push as Tells;

use super::calls::For;
use super::page::Desk;
use super::site::Of;
use super::{refuse, Homes};
use crate::natives::{Entity, Game};
use crate::relief::Relief;
use serde_json::Value;

/// What changed is sent once nothing did for so long; what was refused, so long after.
const SENDS_MS: u64 = 1_200;
const AGAIN_MS: u64 = 6_000;

#[derive(Default)]
pub(super) struct Survey {
    /// The shore of the map, to see where one is on it: read once.
    relief: Relief,
    /// What the server has.
    there: Vec<Drop>,
    /// What was there at the last look, and when it is to be sent.
    last: Vec<Drop>,
    send_at: u64,
    /// The question of the page that waits for them to be there.
    page: Option<u32>,
    /// The player knows that it does not go through.
    told: bool,
}

fn same(a: &[Drop], b: &[Drop]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| super::near(a.at, b.at) < 0.05)
}

impl Homes {
    pub(super) fn open_drops(&mut self, now: u64, n: u32) {
        self.calls.ask(haul::DROPS, &(), For::Drops { n }, now);
    }

    /// The points there are came: to the drawing, from where the player is.
    pub(super) fn build_drops(&mut self, g: &mut impl Game, ped: Option<Entity>, all: Vec<Drop>, d: &mut Desk) -> Result<(), String> {
        if self.draws_outside() || self.away() {
            return Err("réessaie dans un instant".into());
        }
        let (here, from) = self.stands(g, ped.ok_or("attends d'être arrivé")?)?;
        let yard = Yard::for_drops([here[0], here[1], here[2], from[3]], &all);
        tracing::info!("online: homes: the {} drop points are drawn", all.len());
        self.form = None;
        (self.survey.last, self.survey.there) = (all.clone(), all);
        (self.survey.send_at, self.survey.page, self.survey.told) = (0, None, false);
        self.work(yard, from, Of::Drops { saved: true }, d);
        self.say_chart(d);
        Ok(())
    }

    pub(super) fn say_chart(&self, d: &mut Desk) {
        let whole = self.survey.relief.is_whole();
        if whole && matches!(&self.works, Some(w) if matches!(w.of, Of::Drops { .. })) {
            let coast = self.survey.relief.drawing.coast.iter().map(|l| l.map(|v| v.round() as i32)).collect();
            d.push(&Tells::Chart { coast });
        }
    }

    /// Each frame of the drawing: the shore is read on, and what changed is sent.
    pub(super) fn survey(&mut self, g: &mut impl Game, now: u64, d: &mut Desk) {
        let Some(w) = self.works.as_mut().filter(|w| matches!(w.of, Of::Drops { .. })) else { return };
        let s = &mut self.survey;
        let mut whole = false;
        if !s.relief.is_whole() {
            s.relief.step(|x, y| g.far_height(x, y));
            whole = s.relief.is_whole();
        }
        if !w.yard.holds() {
            let drops = w.yard.drops();
            if !same(&drops, &s.last) {
                s.send_at = if s.page.is_some() { 0 } else { now + SENDS_MS };
                s.last = drops;
            }
            let saved = same(&s.last, &s.there);
            w.of = Of::Drops { saved };
            // One at a time: a refused one that is sent again would undo the next.
            if saved {
                s.page.take().into_iter().for_each(|n| d.answer(n, Ok(Value::Null)));
            } else if self.hello && now >= s.send_at && !self.calls.waits(&For::DropsKept) {
                self.calls.ask(haul::DROPS_PUT, &s.last, For::DropsKept, now);
            }
        }
        if whole {
            self.say_chart(d);
        }
    }

    /// The page wants them kept before it leaves: it is answered once they are.
    pub(super) fn keep_drops(&mut self, n: u32, d: &mut Desk) {
        if !self.works.as_ref().is_some_and(|w| matches!(w.of, Of::Drops { .. })) {
            d.answer(n, Err("ouvre les points de nouveau".into()));
        } else if !self.hello {
            d.answer(n, Err("le serveur ne répond pas".into()));
        } else {
            (self.survey.page, self.survey.send_at) = (Some(n), 0);
        }
    }

    pub(super) fn drops_are_kept(&mut self, all: Vec<Drop>) {
        (self.survey.there, self.survey.told) = (all, false);
    }

    pub(super) fn drops_failed(&mut self, now: u64, why: String, d: &mut Desk) {
        self.survey.send_at = now + AGAIN_MS;
        let page = self.survey.page.take();
        if page.is_some() || !std::mem::replace(&mut self.survey.told, true) {
            refuse(d, page.unwrap_or(0), why);
        }
    }

    /// The view goes over this place of the map.
    pub(super) fn survey_at(&mut self, g: &mut impl Game, x: f32, y: f32) {
        let fine = [x, y].iter().all(|v| v.is_finite() && v.abs() < 12_000.0);
        if let Some(w) = self.works.as_mut().filter(|w| fine && matches!(w.of, Of::Drops { .. })) {
            let z = g.far_height(x, y).filter(|z| z.is_finite()).unwrap_or(0.0).max(0.0);
            w.yard.visit([x, y, z]);
        }
    }
}
