//! People who stand where the server says: each game makes its own, at the same places, and they are
//! nobody's to hurt or to move. The fence and his people ([`crate::yas`]), Jason and Lucia
//! ([`crate::deal`]).

use crate::engine::PedTask;
use crate::natives::{As, Entity, Game};

/// One is made from this near, and goes past the other.
pub(crate) const MAKE_M: f32 = 80.0;
pub(crate) const KEEP_M: f32 = 110.0;
const LOOK_EVERY_MS: u64 = 500;
const AGAIN_MS: u64 = 5_000;
/// Without ground under them by then, they stand at the height that was said.
const GROUND_MS: u64 = 5_000;
/// Pushed this far, one is put back.
const OFF_M: f32 = 0.7;
/// The middle of a body above the ground.
const HALF_M: f32 = 1.0;

/// Someone to be there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Who {
    /// x, y, z of the ground and the heading.
    pub at: [f32; 4],
    pub model: u64,
    /// The game's scenario they play.
    pub does: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Stands {
    all: Vec<Stand>,
    /// Being made, and not wanted any more.
    doomed: Vec<u32>,
}

#[derive(Debug, Default)]
struct Stand {
    who: Who,
    ped: Option<Entity>,
    task: Option<u32>,
    next: u64,
    /// The model was asked for.
    asked: Option<u64>,
    acts_at: u64,
}

pub(crate) fn far(a: [f32; 3], [x, y, z]: [f32; 3]) -> f32 {
    (a[0] - x).hypot(a[1] - y).max((a[2] - z).abs() * 0.5)
}

impl Stands {
    /// Those who are to be there from now on. Who stays where they are is not made again.
    pub(crate) fn set(&mut self, g: &mut impl Game, want: &[Who]) {
        let mut had = std::mem::take(&mut self.all);
        for who in want {
            let same = had.iter().position(|s| s.who == *who);
            self.all.push(same.map_or_else(|| Stand { who: *who, ..Stand::default() }, |i| had.remove(i)));
        }
        had.iter_mut().for_each(|s| s.clear(g, &mut self.doomed));
    }

    /// Once a frame in the city.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3]) {
        self.doomed.retain(|t| match g.poll_ped(*t) {
            PedTask::Waiting => true,
            PedTask::Done(e) => {
                g.delete_ped(e);
                false
            }
            PedTask::Refused => false,
        });
        for s in &mut self.all {
            s.step(g, now, me, &mut self.doomed);
        }
    }

    /// Somewhere else than in the city: they are not there.
    pub(crate) fn clear(&mut self, g: &mut impl Game) {
        self.all.iter_mut().for_each(|s| s.clear(g, &mut self.doomed));
    }

    /// The world went, and they with it.
    pub(crate) fn world_gone(&mut self) {
        self.all.iter_mut().for_each(|s| *s = Stand { who: s.who, ..Stand::default() });
        self.doomed.clear();
    }

    #[cfg(test)]
    pub(crate) fn there(&self) -> Vec<(Who, Option<Entity>)> {
        self.all.iter().map(|s| (s.who, s.ped)).collect()
    }
}

impl Stand {
    fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], doomed: &mut Vec<u32>) {
        let at = self.who.at;
        if let Some(task) = self.task {
            match g.poll_ped(task) {
                PedTask::Waiting => {}
                PedTask::Refused => (self.task, self.next) = (None, now + AGAIN_MS),
                PedTask::Done(e) => {
                    (self.task, self.asked, self.ped, self.acts_at) = (None, None, Some(e), now);
                    g.show_body(e);
                    g.make_passive(e);
                    tracing::info!("online: {:#018x} stands at {at:?}", self.who.model);
                }
            }
            return;
        }
        if now < self.next {
            return;
        }
        self.next = now + LOOK_EVERY_MS;
        let m = far(me, [at[0], at[1], at[2]]);
        match self.ped {
            Some(_) if m > KEEP_M => self.clear(g, doomed),
            Some(ped) if !g.entity_exists(ped) => self.ped = None,
            Some(ped) => self.stands(g, now, ped, at),
            None if m <= MAKE_M => self.make(g, now, at),
            None => {}
        }
    }

    fn make(&mut self, g: &mut impl Game, now: u64, [x, y, z, h]: [f32; 4]) {
        let since = *self.asked.get_or_insert(now);
        let floor = g.ground([x, y, z + 1.0]).filter(|f| (f - z).abs() <= 2.0);
        let Some(z) = floor.or((now.saturating_sub(since) >= GROUND_MS).then_some(z)) else { return };
        if !g.request_model(self.who.model) {
            return;
        }
        self.task = g.start_ped(self.who.model, As::Any, [x, y, z + HALF_M], h);
        if self.task.is_none() {
            self.next = now + AGAIN_MS;
        }
    }

    fn stands(&mut self, g: &mut impl Game, now: u64, ped: Entity, at: [f32; 4]) {
        if g.coords(ped).is_some_and(|p| (p[0] - at[0]).hypot(p[1] - at[1]) > OFF_M) {
            let z = g.ground([at[0], at[1], at[2] + 1.0]).filter(|f| (f - at[2]).abs() <= 2.0).unwrap_or(at[2]);
            g.set_coords_no_offset(ped, [at[0], at[1], z + HALF_M]);
            g.set_heading(ped, at[3]);
            self.acts_at = now;
        }
        if now >= self.acts_at {
            self.acts_at = now + AGAIN_MS;
            if !g.in_scenario(ped, self.who.does) {
                g.scenario(ped, self.who.does, None, false);
            }
        }
    }

    fn clear(&mut self, g: &mut impl Game, doomed: &mut Vec<u32>) {
        doomed.extend(self.task.take());
        if let Some(ped) = self.ped.take() {
            g.delete_ped(ped);
        }
        self.asked = None;
    }
}
