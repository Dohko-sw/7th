//! The fence, standing where the server says ([`seventh_house::yas`]), and the people who deal for him
//! in other places ([`crate::stand`]). Their circle and their list are a shop's ([`crate::shops`]), and
//! their signs are on the map with the homes'.

use seventh_house::catalogue::key;
use seventh_house::guards;
use seventh_house::yas;
use seventh_proto::phone::Says;

use crate::natives::Game;
use crate::stand::{Stands, Who};

const MODEL: &str = "cs_yasmani_cabrera";
/// What he does there: standing with a cigarette. Those of his own in the game ask for his desk.
const SMOKES: u32 = 0x53C5_566F;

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
    stands: Stands,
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

impl Fence {
    #[cfg(test)]
    pub(crate) fn is_made(&self) -> bool {
        self.stands.there().first().is_some_and(|s| s.1.is_some())
    }

    /// Once a frame in the city; `places`: where they stand now.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], places: &Places) {
        if self.places != *places {
            self.places = places.clone();
            let place = |[x, y, z, _]: [f32; 4]| [x, y, z];
            crate::atlas::set_fence(places.him.map(place), places.people.iter().copied().map(place));
            let one = |at: [f32; 4], model: u64| Who { at, model, does: SMOKES };
            // He is the first.
            let all: Vec<Who> = places.him.map(|at| one(at, key(MODEL))).into_iter().chain(places.people.iter().map(|&at| one(at, helper(at)))).collect();
            self.stands.set(g, &all);
        }
        self.stands.step(g, now, me);
    }

    /// Somewhere else than in the city: they are not there.
    pub(crate) fn clear(&mut self, g: &mut impl Game) {
        self.stands.clear(g);
    }

    /// The world went, and they with it.
    pub(crate) fn world_gone(&mut self) {
        self.stands.world_gone();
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
        let ped = f.stands.there()[0].1.unwrap();
        assert!(g.existing.contains(&ped));
        g.coords.insert(ped, [103.0, 100.0, 6.2]);
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some(AT));
        assert_eq!((f.stands.there()[0].1, g.coords[&ped]), (Some(ped), [100.0, 100.0, 6.2]), "put back, and not made twice");
        // An administrator puts him elsewhere.
        run(&mut g, &mut f, &mut now, [110.0, 100.0, 6.0], Some([120.0, 100.0, 5.0, 0.0]));
        assert!(!g.existing.contains(&ped) && f.stands.there()[0].1.is_some_and(|p| p != ped));
        let ped = f.stands.there()[0].1.unwrap();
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
            f.stands.there().into_iter().map(|(w, ped)| (w.at, ped.expect("made"))).collect::<Vec<_>>()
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
