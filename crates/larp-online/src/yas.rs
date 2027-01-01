//! The fence, standing where the server says ([`seventh_house::yas`]): each game makes its own, at
//! the same place, and he is nobody's to hurt or to move. His circle and his list are a shop's
//! ([`crate::shops`]), and his sign is on the map with the homes'.

use seventh_house::catalogue::key;
use seventh_house::yas;
use seventh_proto::phone::Says;

use crate::engine::PedTask;
use crate::natives::{As, Entity, Game};

const MODEL: &str = "cs_yasmani_cabrera";
/// What he does there: standing with a cigarette. Those of his own in the game ask for his desk.
const SMOKES: u32 = 0x53C5_566F;
/// He is made from this near, and goes past the other.
const MAKE_M: f32 = 80.0;
const KEEP_M: f32 = 110.0;
const LOOK_EVERY_MS: u64 = 500;
const AGAIN_MS: u64 = 5_000;
/// Without ground under him by then, he stands at the height that was said.
const GROUND_MS: u64 = 5_000;
/// Pushed this far, he is put back.
const OFF_M: f32 = 0.7;
/// The middle of a body above the ground.
const HALF_M: f32 = 1.0;

#[derive(Debug, Default)]
pub(crate) struct Fence {
    at: Option<[f32; 4]>,
    ped: Option<Entity>,
    task: Option<u32>,
    next: u64,
    /// The model was asked for.
    asked: Option<u64>,
    acts_at: u64,
    /// Being made, and not wanted any more.
    doomed: Vec<u32>,
}

pub(crate) fn hear(fence: &mut Option<[f32; 4]>, says: &Says) -> bool {
    if says.number == yas::PLACE {
        *fence = serde_json::from_str(&says.body).ok().filter(|at: &[f32; 4]| at.iter().all(|v| v.is_finite()));
    }
    says.number == yas::PLACE
}

fn far(a: [f32; 3], [x, y, z, _]: [f32; 4]) -> f32 {
    (a[0] - x).hypot(a[1] - y).max((a[2] - z).abs() * 0.5)
}

impl Fence {
    #[cfg(test)]
    pub(crate) fn is_made(&self) -> bool {
        self.ped.is_some()
    }

    /// Once a frame in the city; `at`: where he stands now.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], at: Option<[f32; 4]>) {
        if self.at != at {
            self.clear(g);
            self.at = at;
            crate::atlas::set_fence(at.map(|[x, y, z, _]| [x, y, z]));
        }
        self.doomed.retain(|t| match g.poll_ped(*t) {
            PedTask::Waiting => true,
            PedTask::Done(e) => {
                g.delete_ped(e);
                false
            }
            PedTask::Refused => false,
        });
        let Some(at) = self.at else { return };
        if let Some(task) = self.task {
            match g.poll_ped(task) {
                PedTask::Waiting => {}
                PedTask::Refused => (self.task, self.next) = (None, now + AGAIN_MS),
                PedTask::Done(e) => {
                    (self.task, self.asked, self.ped, self.acts_at) = (None, None, Some(e), now);
                    g.show_body(e);
                    g.make_passive(e);
                    tracing::info!("online: the fence stands at {at:?}");
                }
            }
            return;
        }
        if now < self.next {
            return;
        }
        self.next = now + LOOK_EVERY_MS;
        let m = far(me, at);
        match self.ped {
            Some(_) if m > KEEP_M => self.clear(g),
            Some(ped) if !g.entity_exists(ped) => self.ped = None,
            Some(ped) => self.stands(g, now, ped, at),
            None if m <= MAKE_M => self.make(g, now, at),
            None => {}
        }
    }

    fn make(&mut self, g: &mut impl Game, now: u64, [x, y, z, h]: [f32; 4]) {
        let since = *self.asked.get_or_insert(now);
        let model = key(MODEL);
        let floor = g.ground([x, y, z + 1.0]).filter(|f| (f - z).abs() <= 2.0);
        let Some(z) = floor.or((now.saturating_sub(since) >= GROUND_MS).then_some(z)) else { return };
        if !g.request_model(model) {
            return;
        }
        self.task = g.start_ped(model, As::Any, [x, y, z + HALF_M], h);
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
            if !g.in_scenario(ped, SMOKES) {
                g.scenario(ped, SMOKES, None, false);
            }
        }
    }

    /// Somewhere else than in the city: he is not there.
    pub(crate) fn clear(&mut self, g: &mut impl Game) {
        self.doomed.extend(self.task.take());
        if let Some(ped) = self.ped.take() {
            g.delete_ped(ped);
        }
        self.asked = None;
    }

    /// The world went, and he with it.
    pub(crate) fn world_gone(&mut self) {
        *self = Fence { at: self.at, ..Fence::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    const AT: [f32; 4] = [100.0, 100.0, 5.0, 1.0];

    fn run(g: &mut FakeGame, f: &mut Fence, now: &mut u64, me: [f32; 3], at: Option<[f32; 4]>) {
        for _ in 0..80 {
            *now += 100;
            f.step(g, *now, me, at);
        }
    }

    #[test]
    fn one_of_him_stands_there_while_one_is_near() {
        let (mut g, mut f, mut now) = (FakeGame::in_world(), Fence::default(), 0);
        g.ground = Some(5.2);
        g.loaded_models.insert(key(MODEL));
        run(&mut g, &mut f, &mut now, [400.0, 100.0, 6.0], Some(AT));
        assert!(f.ped.is_none(), "too far");
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some(AT));
        let ped = f.ped.unwrap();
        assert!(g.existing.contains(&ped));
        g.coords.insert(ped, [103.0, 100.0, 6.2]);
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some(AT));
        assert_eq!((f.ped, g.coords[&ped]), (Some(ped), [100.0, 100.0, 6.2]), "put back, and not made twice");
        // An administrator puts him elsewhere.
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some([120.0, 100.0, 5.0, 0.0]));
        assert!(!g.existing.contains(&ped) && f.ped.is_some_and(|p| p != ped));
        let ped = f.ped.unwrap();
        run(&mut g, &mut f, &mut now, [900.0, 100.0, 6.0], Some([120.0, 100.0, 5.0, 0.0]));
        assert!(!g.existing.contains(&ped) && f.ped.is_none());
    }

    #[test]
    fn where_he_is_comes_from_the_server() {
        let mut at = None;
        let says = |number, body: &str| Says { number, ok: true, body: body.into() };
        assert!(hear(&mut at, &says(yas::PLACE, "[1.0,2.0,3.0,0.5]")) && at == Some([1.0, 2.0, 3.0, 0.5]));
        assert!(!hear(&mut at, &says(yas::PLACE + 1, "[]")) && at.is_some());
    }
}
