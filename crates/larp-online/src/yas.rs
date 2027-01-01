//! The fence, standing where the server says ([`seventh_house::yas`]), and the people who deal for him
//! in other places: each game makes its own, at the same places, and they are nobody's to hurt or to
//! move. Their circle and their list are a shop's ([`crate::shops`]), and their signs are on the map
//! with the homes'.

use seventh_house::catalogue::key;
use seventh_house::guards;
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

/// Where they stand: x, y, z of the ground and the heading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    /// The one and only.
    pub him: Option<[f32; 4]>,
    /// Those who deal for him.
    pub people: Vec<[f32; 4]>,
}

impl Places {
    pub(crate) fn all(&self) -> impl Iterator<Item = [f32; 4]> + '_ {
        self.him.into_iter().chain(self.people.iter().copied())
    }
}

#[derive(Debug, Default)]
pub(crate) struct Fence {
    places: Places,
    stands: Vec<Stand>,
    /// Being made, and not wanted any more.
    doomed: Vec<u32>,
}

#[derive(Debug, Default)]
struct Stand {
    at: [f32; 4],
    model: u64,
    ped: Option<Entity>,
    task: Option<u32>,
    next: u64,
    /// The model was asked for.
    asked: Option<u64>,
    acts_at: u64,
}

pub(crate) fn hear(places: &mut Places, says: &Says) -> bool {
    let sound = |at: &[f32; 4]| at.iter().all(|v| v.is_finite());
    match says.number {
        yas::PLACE => places.him = serde_json::from_str(&says.body).ok().filter(sound),
        yas::PEOPLE => {
            places.people = serde_json::from_str(&says.body).unwrap_or_default();
            places.people.retain(sound);
            places.people.truncate(yas::MOST_PEOPLE);
        }
        _ => return false,
    }
    true
}

/// Who deals for him there: one of those who keep a gang's base, the same in every game.
fn helper(at: [f32; 4]) -> u64 {
    let all = guards::kit(1).models;
    all[(at[0].to_bits() ^ at[1].to_bits()).count_ones() as usize % all.len()]
}

fn far(a: [f32; 3], [x, y, z, _]: [f32; 4]) -> f32 {
    (a[0] - x).hypot(a[1] - y).max((a[2] - z).abs() * 0.5)
}

impl Fence {
    #[cfg(test)]
    pub(crate) fn is_made(&self) -> bool {
        self.stands.first().is_some_and(|s| s.ped.is_some())
    }

    /// Once a frame in the city; `places`: where they stand now.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], places: &Places) {
        if self.places != *places {
            self.places = places.clone();
            let place = |[x, y, z, _]: [f32; 4]| [x, y, z];
            crate::atlas::set_fence(places.him.map(place), places.people.iter().copied().map(place));
            let him = places.him.map(|at| (at, key(MODEL)));
            let mut want: Vec<_> = him.into_iter().chain(places.people.iter().map(|&at| (at, helper(at)))).collect();
            // Who stays where they are is not made again.
            for mut s in std::mem::take(&mut self.stands) {
                match want.iter().position(|w| *w == (s.at, s.model)) {
                    Some(i) => {
                        want.remove(i);
                        self.stands.push(s);
                    }
                    None => s.clear(g, &mut self.doomed),
                }
            }
            self.stands.extend(want.into_iter().map(|(at, model)| Stand { at, model, ..Stand::default() }));
            // He is the first.
            self.stands.sort_by_key(|s| s.model != key(MODEL));
        }
        self.doomed.retain(|t| match g.poll_ped(*t) {
            PedTask::Waiting => true,
            PedTask::Done(e) => {
                g.delete_ped(e);
                false
            }
            PedTask::Refused => false,
        });
        for s in &mut self.stands {
            s.step(g, now, me, &mut self.doomed);
        }
    }

    /// Somewhere else than in the city: they are not there.
    pub(crate) fn clear(&mut self, g: &mut impl Game) {
        self.stands.iter_mut().for_each(|s| s.clear(g, &mut self.doomed));
    }

    /// The world went, and they with it.
    pub(crate) fn world_gone(&mut self) {
        self.stands.iter_mut().for_each(|s| *s = Stand { at: s.at, model: s.model, ..Stand::default() });
        self.doomed.clear();
    }
}

impl Stand {
    fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], doomed: &mut Vec<u32>) {
        let at = self.at;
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
            Some(_) if m > KEEP_M => self.clear(g, doomed),
            Some(ped) if !g.entity_exists(ped) => self.ped = None,
            Some(ped) => self.stands(g, now, ped, at),
            None if m <= MAKE_M => self.make(g, now, at),
            None => {}
        }
    }

    fn make(&mut self, g: &mut impl Game, now: u64, [x, y, z, h]: [f32; 4]) {
        let since = *self.asked.get_or_insert(now);
        let model = self.model;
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

    fn clear(&mut self, g: &mut impl Game, doomed: &mut Vec<u32>) {
        doomed.extend(self.task.take());
        if let Some(ped) = self.ped.take() {
            g.delete_ped(ped);
        }
        self.asked = None;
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
            f.step(g, *now, me, &Places { him: at, people: vec![] });
        }
    }

    #[test]
    fn one_of_him_stands_there_while_one_is_near() {
        let (mut g, mut f, mut now) = (FakeGame::in_world(), Fence::default(), 0);
        g.ground = Some(5.2);
        g.loaded_models.insert(key(MODEL));
        run(&mut g, &mut f, &mut now, [400.0, 100.0, 6.0], Some(AT));
        assert!(!f.is_made(), "too far");
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some(AT));
        let ped = f.stands[0].ped.unwrap();
        assert!(g.existing.contains(&ped));
        g.coords.insert(ped, [103.0, 100.0, 6.2]);
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some(AT));
        assert_eq!((f.stands[0].ped, g.coords[&ped]), (Some(ped), [100.0, 100.0, 6.2]), "put back, and not made twice");
        // An administrator puts him elsewhere.
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some([120.0, 100.0, 5.0, 0.0]));
        assert!(!g.existing.contains(&ped) && f.stands[0].ped.is_some_and(|p| p != ped));
        let ped = f.stands[0].ped.unwrap();
        run(&mut g, &mut f, &mut now, [900.0, 100.0, 6.0], Some([120.0, 100.0, 5.0, 0.0]));
        assert!(!g.existing.contains(&ped) && !f.is_made());
    }

    #[test]
    fn his_people_stand_where_they_are_put_and_he_stays_when_one_goes() {
        let (mut g, mut f, mut now) = (FakeGame::in_world(), Fence::default(), 0);
        g.ground = Some(5.0);
        let (a, b) = ([120.0, 100.0, 5.0, 0.0], [100.0, 130.0, 5.0, 2.0]);
        assert!(helper(a) != key(MODEL) && guards::kit(1).models.contains(&helper(b)));
        g.loaded_models.extend([key(MODEL), helper(a), helper(b)]);
        let mut pass = |g: &mut FakeGame, f: &mut Fence, people: &[[f32; 4]]| {
            for _ in 0..80 {
                now += 100;
                f.step(g, now, [110.0, 100.0, 6.0], &Places { him: Some(AT), people: people.to_vec() });
            }
            f.stands.iter().map(|s| (s.at, s.ped.expect("made"))).collect::<Vec<_>>()
        };
        let all = pass(&mut g, &mut f, &[a, b]);
        assert_eq!(all.iter().map(|s| s.0).collect::<Vec<_>>(), [AT, a, b]);
        assert_eq!(pass(&mut g, &mut f, &[b]), [all[0], all[2]], "the two others are the same as before");
        assert!(!g.existing.contains(&all[1].1));
        f.clear(&mut g);
        assert!(all.iter().all(|s| !g.existing.contains(&s.1)));
    }

    #[test]
    fn where_he_is_comes_from_the_server() {
        let mut at = Places::default();
        let says = |number, body: &str| Says { number, ok: true, body: body.into() };
        assert!(hear(&mut at, &says(yas::PLACE, "[1.0,2.0,3.0,0.5]")) && at.him == Some([1.0, 2.0, 3.0, 0.5]));
        assert!(hear(&mut at, &says(yas::PEOPLE, "[[4.0,5.0,6.0,0.0],[7.0,8.0,9.0,1.0]]")));
        assert_eq!((at.all().count(), at.people.len()), (3, 2));
        assert!(hear(&mut at, &says(yas::PEOPLE, "[]")) && at.people.is_empty() && at.him.is_some());
        assert!(!hear(&mut at, &says(yas::PEOPLE + 1, "[]")));
    }
}
