//! Jason and Lucia, standing where the server says ([`seventh_house::deal`], [`crate::stand`]), with
//! what an administrator laid around them. Their circle and their list are a shop's
//! ([`crate::shops`]), and their sign is on the map with the homes'.

use std::sync::Arc;

use seventh_house::catalogue::key;
use seventh_house::deal::{self, Pair, Prop, Seen, OBJECTS};
use seventh_proto::phone::Says;
use seventh_proto::wardrobe::{JASON, LUCIA};

use crate::natives::Game;
use crate::props::{Place, Props};
use crate::stand::{far, Stands, Who, KEEP_M, MAKE_M};

/// What each does there, of the game's own scenarios: he smokes, she is on her phone. Their numbers
/// are in Kerosene's list (MIT, ACDevkit).
const DOES: [u32; 2] = [0x9C6D_D335, 0x0681_068A];
/// Nearer to each other than this, they have one circle between them.
const ONE_M: f32 = 2.5;

/// What the server said of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub pair: Pair,
    pub set: Arc<Vec<Prop>>,
    /// What is left, said when someone else bought.
    pub stock: Option<Arc<Seen>>,
}

pub(crate) fn hear(told: &mut Told, says: &Says) -> bool {
    match says.number {
        deal::PLACE => {
            let sound = |p: &[[f32; 4]; 2]| p.iter().flatten().all(|v| v.is_finite());
            told.pair = serde_json::from_str::<Pair>(&says.body).ok().flatten().filter(sound);
        }
        deal::SET => {
            let mut set: Vec<Prop> = serde_json::from_str(&says.body).unwrap_or_default();
            // One of a later list is not known here.
            set.retain(|p| usize::from(p.what) < OBJECTS.len() && p.turn.is_finite() && p.at.iter().all(|v| v.is_finite()));
            set.truncate(deal::MOST_PROPS);
            told.set = Arc::new(set);
        }
        deal::STOCK => told.stock = serde_json::from_str(&says.body).ok().map(Arc::new),
        _ => return false,
    }
    true
}

/// Where one stands to be served, and looks from: before them, or before each when they are apart.
pub(crate) fn fronts(pair: Pair) -> Vec<([f32; 3], [f32; 3])> {
    let front = |[x, y, z, h]: [f32; 4]| {
        let (sin, cos) = h.sin_cos();
        ([x, y, z], [x - sin * deal::FRONT_M, y + cos * deal::FRONT_M, z])
    };
    match pair {
        None => vec![],
        Some([a, b]) if (a[0] - b[0]).hypot(a[1] - b[1]) <= ONE_M => {
            let (sin, cos) = (a[3].sin() + b[3].sin(), a[3].cos() + b[3].cos());
            vec![front([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5, sin.atan2(cos)])]
        }
        Some(both) => both.map(front).to_vec(),
    }
}

/// The game's own object of each; while they are laid out none is solid, for the ground to be found
/// under them.
pub(crate) fn places(set: &[Prop], laid: bool) -> Vec<Place> {
    let one = |p: &Prop| {
        let o = OBJECTS.get(usize::from(p.what))?;
        Some(Place { model: key(o.model), at: p.at, turn: p.turn, solid: o.sort.is_solid() && !laid })
    };
    set.iter().filter_map(one).collect()
}

#[derive(Debug, Default)]
pub(crate) struct Deal {
    pair: Pair,
    stands: Stands,
    /// What is made of their set now.
    shown: Arc<Vec<Prop>>,
    near: bool,
    /// An administrator lays it out.
    laid: bool,
    props: Props,
}

impl Deal {
    /// Once a frame in the city. `drawn`: an administrator lays their set out, and that is seen.
    pub(crate) fn step(&mut self, g: &mut impl Game, now: u64, me: [f32; 3], told: &Told, drawn: Option<&Arc<Vec<Prop>>>) {
        if self.pair != told.pair {
            self.pair = told.pair;
            crate::atlas::set_deal(self.pair.map(|[[x, y, z, _], _]| [x, y, z]));
            let all: Vec<Who> = self.pair.iter().flatten().zip([JASON, LUCIA]).zip(DOES).map(|((at, model), does)| Who { at: *at, model, does }).collect();
            self.stands.set(g, &all);
        }
        self.stands.step(g, now, me);
        let m = self.pair.map_or(f32::MAX, |[[x, y, z, _], _]| far(me, [x, y, z]));
        let near = m <= if self.near { KEEP_M } else { MAKE_M } || drawn.is_some();
        let want = drawn.unwrap_or(&told.set);
        if (near, drawn.is_some()) != (self.near, self.laid) || near && !Arc::ptr_eq(want, &self.shown) {
            (self.near, self.laid, self.shown) = (near, drawn.is_some(), want.clone());
            self.props.set(g, now, &if near { places(want, drawn.is_some()) } else { vec![] });
        }
        self.props.step(g, now);
    }

    /// Somewhere else than in the city: nothing of them is there.
    pub(crate) fn clear(&mut self, g: &mut impl Game, now: u64) {
        self.stands.clear(g);
        if std::mem::take(&mut self.near) {
            self.props.set(g, now, &[]);
        }
        self.props.step(g, now);
    }

    /// The world went, and they with it.
    pub(crate) fn world_gone(&mut self) {
        self.stands.world_gone();
        (self.near, self.props) = (false, Props::default());
    }

    #[cfg(test)]
    pub(crate) fn there(&self, g: &crate::remotes::fake::FakeGame) -> (usize, usize) {
        (self.stands.there().iter().filter(|s| s.1.is_some()).count(), self.props.there(g))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;
    use seventh_house::deal::pair;

    const AT: [f32; 4] = [100.0, 100.0, 5.0, 0.0];

    fn says(number: u32, body: &str) -> Says {
        Says { number, ok: true, body: body.into() }
    }

    #[test]
    fn they_and_their_set_are_there_while_one_is_near() {
        let (mut g, mut d, mut now) = (FakeGame::in_world(), Deal::default(), 0);
        g.ground = Some(5.0);
        g.loaded_models.extend([JASON, LUCIA]);
        let prop = |what, x: f32| Prop { what, at: [x, 101.0, 5.0], turn: 10.0 };
        let set = |all: &[Prop]| Arc::new(all.to_vec());
        let mut told = Told { pair: pair([Some(AT), None]), set: set(&[prop(0, 101.0), prop(42, 102.0)]), stock: None };
        let mut pass = |g: &mut FakeGame, d: &mut Deal, x: f32, told: &Told, drawn: Option<&Arc<Vec<Prop>>>| {
            for _ in 0..80 {
                now += 100;
                d.step(g, now, [x, 100.0, 6.0], told, drawn);
            }
            d.there(g)
        };
        assert_eq!(pass(&mut g, &mut d, 400.0, &told, None), (0, 0), "too far");
        assert_eq!(pass(&mut g, &mut d, 110.0, &told, None), (2, 2));
        let does: Vec<u32> = d.stands.there().iter().map(|s| g.scenarios[&s.1.unwrap()].0).collect();
        assert_eq!(does, DOES, "each their own");
        // Laid out by an administrator: seen as it is drawn, then as it is.
        let drawn = set(&[prop(0, 101.0), prop(42, 102.0), prop(3, 103.0)]);
        let solid = |g: &FakeGame| g.placed.iter().filter(|(e, s)| **s && g.existing.contains(*e)).count();
        assert_eq!(solid(&g), 1, "the table");
        assert_eq!((pass(&mut g, &mut d, 110.0, &told, Some(&drawn)), solid(&g)), ((2, 3), 0));
        assert_eq!((pass(&mut g, &mut d, 110.0, &told, None), solid(&g)), ((2, 2), 1));
        told.pair = None;
        told.set = set(&[]);
        assert_eq!(pass(&mut g, &mut d, 110.0, &told, None), (0, 0));
        told = Told { pair: pair([None, Some(AT)]), set: set(&[prop(0, 101.0)]), stock: None };
        assert_eq!(pass(&mut g, &mut d, 110.0, &told, None), (2, 1));
        d.clear(&mut g, 90_000);
        (0..9).for_each(|i| d.clear(&mut g, 90_100 + i));
        assert_eq!(d.there(&g), (0, 0));
        assert_eq!(pass(&mut g, &mut d, 110.0, &told, None), (2, 1), "back in the city");
    }

    #[test]
    fn what_is_heard_of_them_is_what_is_known_here() {
        let mut t = Told::default();
        assert!(hear(&mut t, &says(deal::PLACE, "[[1.0,2.0,3.0,0.5],[2.0,2.0,3.0,0.5]]")) && t.pair.unwrap()[1][0] == 2.0);
        assert!(hear(&mut t, &says(deal::SET, r#"[{"what":0,"at":[1,2,3],"turn":0},{"what":9999,"at":[1,2,3],"turn":0}]"#)) && t.set.len() == 1);
        assert!(hear(&mut t, &says(deal::STOCK, r#"{"stock":{"weed":3}}"#)) && t.stock.as_ref().unwrap().stock.grams() == 3_000);
        assert!(hear(&mut t, &says(deal::PLACE, "null")) && t.pair.is_none());
        assert!(!hear(&mut t, &says(deal::STOCK + 1, "null")));
    }

    #[test]
    fn one_is_served_between_them_or_before_each() {
        let near = fronts(pair([Some(AT), None]));
        assert_eq!(near.len(), 1);
        assert!((near[0].1[0] - 100.55).abs() < 1e-3 && (near[0].1[1] - 101.5).abs() < 1e-3, "{near:?}");
        assert_eq!(fronts(Some([AT, [106.0, 100.0, 5.0, 1.0]])).len(), 2);
        assert!(fronts(None).is_empty());
    }
}
