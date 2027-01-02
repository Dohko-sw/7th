//! What lies around Jason and Lucia ([`crate::deal`]): an administrator lays it out from above, with
//! the real objects seen at once, in their own game until it is kept.

use std::sync::Arc;

use seventh_house::catalogue::key;
use seventh_house::deal::{self, Prop, OBJECTS};
use seventh_house::edit::Yard;

use super::calls::For;
use super::page::Desk;
use super::site::Of;
use super::{Homes, SIZES_A_FRAME};
use crate::deal::Told;
use crate::natives::{Entity, Game};

impl Homes {
    /// Goes to lay it out, from where they are.
    pub(super) fn build_things(&mut self, g: &mut impl Game, ped: Entity, told: &Told, d: &mut Desk) -> Result<(), String> {
        let [at, _] = told.pair.ok_or("place d'abord Jason ou Lucia")?;
        let (_, from) = self.stands(g, ped)?;
        let yard = Yard::for_things(at, &told.set);
        tracing::info!("online: homes: the {} objects around Jason and Lucia are laid out", told.set.len());
        self.form = None;
        self.laid = told.set.clone();
        self.work(yard, from, Of::Things, d);
        Ok(())
    }

    /// Each frame of it: how big they are is asked, and what is to be seen follows.
    pub(super) fn lay_things(&mut self, g: &mut impl Game) {
        let Some(w) = self.works.as_mut().filter(|w| matches!(w.of, Of::Things)) else { return };
        for what in w.yard.unmeasured().into_iter().take(SIZES_A_FRAME) {
            if let Some(size) = OBJECTS.get(usize::from(what)).and_then(|o| g.model_size(key(o.model))) {
                w.yard.measure(what, size);
            }
        }
        let seen = w.yard.things_seen();
        if *self.laid != seen {
            self.laid = Arc::new(seen);
        }
    }

    /// What is laid out now instead of what everyone sees; `None`: nobody does in this game.
    pub(crate) fn things_laid(&self) -> Option<&Arc<Vec<Prop>>> {
        self.works.as_ref().filter(|w| matches!(w.of, Of::Things)).map(|_| &self.laid)
    }

    pub(super) fn keep_things(&mut self, now: u64, n: u32, d: &mut Desk) {
        match self.works.as_ref().filter(|w| matches!(w.of, Of::Things)) {
            None => d.answer(n, Err("ouvre le décor de nouveau".into())),
            Some(w) => self.calls.ask(deal::DRESS, &w.yard.things(), For::ThingsKept { n }, now),
        }
    }
}
