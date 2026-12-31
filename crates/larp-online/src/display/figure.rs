//! Someone who wears what is shown: one ped of the character's look, changed piece by piece, or
//! made anew when a piece goes back to how they came.

use seventh_proto::Look;

use crate::dress::{Dresser, needs_new};
use crate::engine::PedTask;
use crate::faces::Cast;
use crate::natives::{Entity, Game};

const CAST_WAIT_MS: u64 = 25_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Making {
    Loading { look: Look, since: u64 },
    Asked { look: Look, ticket: u32 },
}

#[derive(Debug)]
struct Shown {
    ped: Entity,
    dresser: Dresser,
    /// The look they came in, once it is known.
    preset: u32,
}

#[derive(Debug, Default)]
pub(crate) struct Figure {
    making: Option<Making>,
    shown: Option<Shown>,
    failed: Option<u64>,
    late: Vec<u32>,
}

impl Figure {
    /// Every frame, whatever is wanted.
    pub fn sweep(&mut self, g: &mut impl Game) {
        self.late.retain(|t| match g.poll_ped(*t) {
            PedTask::Waiting => true,
            PedTask::Refused => false,
            PedTask::Done(e) => {
                g.delete_ped(e);
                false
            }
        });
    }

    pub fn ped(&self) -> Option<Entity> {
        self.shown.as_ref().map(|s| s.ped)
    }

    /// They wear all of `look` that they can.
    pub fn wears(&self, look: &Look) -> bool {
        self.making.is_none() && self.shown.as_ref().is_some_and(|s| s.dresser.done() && s.dresser.look() == look)
    }

    /// What of it they cannot wear.
    pub fn refuses(&self, slot: u8) -> bool {
        self.shown.as_ref().is_some_and(|s| s.dresser.refused().any(|r| r == slot))
    }

    /// Nobody of that model comes.
    pub fn failed(&self, look: &Look) -> bool {
        self.failed == Some(look.model)
    }

    /// One frame of them in `want`, standing with the middle of their body at `at`.
    pub fn step(&mut self, g: &mut impl Game, now: u64, want: &Look, at: [f32; 3], heading: f32) {
        match self.making {
            None => {}
            Some(Making::Loading { look, since }) => match g.cast(now, &look, at, heading) {
                Cast::Made { ticket, .. } => self.making = Some(Making::Asked { look, ticket }),
                Cast::Refused => self.fail(look.model, "the game would not make it"),
                Cast::Wait if now >= since + CAST_WAIT_MS => self.fail(look.model, "the model did not load"),
                Cast::Wait => {}
            },
            Some(Making::Asked { look, ticket }) => match g.poll_ped(ticket) {
                PedTask::Waiting => {}
                PedTask::Refused => self.fail(look.model, "the game refused it"),
                PedTask::Done(ped) => {
                    self.making = None;
                    g.make_passive(ped);
                    g.show_body(ped);
                    g.set_coords_no_offset(ped, at);
                    g.freeze(ped, true);
                    if let Some(old) = self.shown.replace(Shown { ped, dresser: Dresser::new(look), preset: look.preset }) {
                        g.delete_ped(old.ped);
                    }
                }
            },
        }
        if let Some(s) = &mut self.shown {
            g.set_heading(s.ped, heading);
            s.dresser.step(g, s.ped);
            g.shape(now, s.ped, &s.dresser.look().figure);
            if s.preset == 0 {
                s.preset = g.look_of(s.ped).unwrap_or(0);
            }
        }
        if self.making.is_some() || self.failed(want) {
            return;
        }
        if let Some(s) = &mut self.shown
            && !s.dresser.broken()
        {
            if s.dresser.look() == want {
                return;
            }
            let on = Look { preset: s.preset, ..*s.dresser.look() };
            if !needs_new(&on, want) {
                return s.dresser.change(*want);
            }
        }
        if g.model_valid(want.model) {
            self.making = Some(Making::Loading { look: *want, since: now });
        } else {
            self.fail(want.model, "not a model of this game");
        }
    }

    fn fail(&mut self, model: u64, why: &str) {
        (self.making, self.failed) = (None, Some(model));
        tracing::info!("online: nobody of {model:#018x} to wear what is sold: {why}");
    }

    pub fn off(&mut self, g: &mut impl Game) {
        if let Some(Making::Asked { ticket, .. }) = self.making.take() {
            self.late.push(ticket);
        }
        if let Some(s) = self.shown.take() {
            g.delete_ped(s.ped);
        }
        self.failed = None;
    }

    pub fn world_gone(&mut self) {
        *self = Figure::default();
    }

    #[cfg(test)]
    pub fn is_clean(&self) -> bool {
        self.making.is_none() && self.shown.is_none() && self.late.is_empty()
    }
}
