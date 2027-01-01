//! Money one sees: piles of bundles on the ground, and bags of it, made of the game's own objects.
//! The activities' ([`crate::heist`]), and those of a map while an administrator draws it. Nothing
//! of them is solid, and they are only in this game: what is there is said by who asks for them.

use seventh_house::catalogue::key;

use crate::house::scene::{Coming, gone, step};
use crate::natives::{Entity, Game};

const BUNDLE: &str = "prop_am_com_cash_pile_used_01a";
const BAG: &str = "prop_am_con_bag_player_duffle_01a";
/// A bundle whose size the game does not say is taken for this, in metres.
const BUNDLE_M: ([f32; 3], [f32; 3]) = ([-0.09, -0.04, 0.0], [0.09, 0.04, 0.04]);
/// A pile is about so wide and deep, in no more rows than that, and so many layers high.
const PILE_M: [f32; 2] = [0.8, 0.5];
const ROWS: usize = 4;
const LAYERS: usize = 3;
/// All the piles together have no more objects than this.
const MOST: usize = 260;
/// From the middle of a pile to the bag by it.
const BY_M: f32 = 0.75;
/// What is asked for has to stay the same for so long: one dragged about is not made on its way.
const STILL_MS: u64 = 250;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Money {
    /// On the ground at this place; how much of it is left, 0 to 1.
    Pile([f32; 3], f32),
    Bag([f32; 3]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    model: u64,
    at: [f32; 3],
    turn: f32,
}

#[derive(Debug)]
struct Thing {
    place: Place,
    coming: Coming,
    seen: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Cash {
    asked: Vec<Money>,
    since: u64,
    /// What `asked` comes to, once it is known.
    want: Option<Vec<Place>>,
    things: Vec<Thing>,
    doomed: Vec<(Option<u32>, Option<Entity>)>,
}

/// The bundles of a pile, the lowest first, each in its place from the middle of it.
fn bundles(size: ([f32; 3], [f32; 3]), rows: usize) -> Vec<([f32; 3], f32)> {
    let (low, high) = size;
    let is: [f32; 3] = std::array::from_fn(|k| (high[k] - low[k]).clamp(0.02, 1.0));
    let many = |k: usize| ((PILE_M[k] / is[k]).ceil() as usize).clamp(1, rows);
    let (nx, ny) = (many(0), many(1));
    let mut all = Vec::new();
    for layer in 0..LAYERS {
        let (Some(x), Some(y)) = (nx.checked_sub(layer).filter(|n| *n > 0), ny.checked_sub(layer).filter(|n| *n > 0)) else { break };
        for i in 0..x * y {
            let (a, b) = ((i % x) as f32 - (x - 1) as f32 * 0.5, (i / x) as f32 - (y - 1) as f32 * 0.5);
            // By hand: none quite as the one beside it.
            let askew = ((i * 7 + layer * 5) % 11) as f32 - 5.0;
            all.push(([a * is[0] * 1.06, b * is[1] * 1.08, layer as f32 * is[2] - low[2]], askew * 1.6));
        }
    }
    all
}

fn places(asked: &[Money], size: ([f32; 3], [f32; 3])) -> Vec<Place> {
    let piles = asked.iter().filter(|m| matches!(m, Money::Pile(..))).count();
    let rows = (1..=ROWS).rev().find(|r| bundles(size, *r).len() * piles <= MOST).unwrap_or(1);
    let all = bundles(size, rows);
    let (bundle, bag) = (key(BUNDLE), key(BAG));
    let mut want = Vec::new();
    for m in asked {
        match *m {
            Money::Pile(at, left) => {
                let n = ((all.len() as f32 * left.clamp(0.0, 1.0)).ceil() as usize).min(all.len());
                want.extend(all[..n].iter().map(|(by, turn)| Place { model: bundle, at: std::array::from_fn(|k| at[k] + by[k]), turn: *turn }));
                want.push(Place { model: bag, at: [at[0] + BY_M, at[1], at[2]], turn: 20.0 });
            }
            Money::Bag(at) => want.push(Place { model: bag, at, turn: 0.0 }),
        }
    }
    want
}

impl Cash {
    /// How many of its things stand in this game.
    #[cfg(test)]
    pub(crate) fn there(&self, g: &crate::remotes::fake::FakeGame) -> usize {
        self.things.iter().filter(|t| matches!(t.coming, Coming::Standing(e) if g.existing.contains(&e))).count()
    }

    /// What is to be there from now on.
    pub(crate) fn set(&mut self, now: u64, all: Vec<Money>) {
        if self.asked != all {
            (self.asked, self.since, self.want) = (all, now, None);
        }
    }

    pub(crate) fn step(&mut self, g: &mut dyn Game, now: u64) {
        self.doomed.retain_mut(|(ticket, entity)| gone(g, ticket, entity) == Some(false));
        if self.want.is_none() {
            if self.asked.is_empty() {
                self.want = Some(Vec::new());
            } else if now.saturating_sub(self.since) >= STILL_MS {
                let bundle = key(BUNDLE);
                let size = if g.load_model(bundle) { g.model_size(bundle) } else { None };
                self.want = Some(places(&self.asked, size.unwrap_or(BUNDLE_M)));
            }
            let Some(want) = &self.want else { return };
            let (stay, go): (Vec<Thing>, Vec<Thing>) = std::mem::take(&mut self.things).into_iter().partition(|t| want.contains(&t.place));
            self.things = stay;
            for p in want {
                if !self.things.iter().any(|t| t.place == *p) {
                    self.things.push(Thing { place: *p, coming: Coming::Loading(now), seen: false });
                }
            }
            self.doomed.extend(go.into_iter().filter_map(|t| match t.coming {
                Coming::Making(ticket) => Some((Some(ticket), None)),
                Coming::Standing(e) => Some((None, Some(e))),
                _ => None,
            }));
        }
        for t in &mut self.things {
            step(&mut t.coming, t.place.model, t.place.at, t.place.turn, false, now, g);
            if let (Coming::Standing(e), false) = (t.coming, t.seen) {
                g.show_from_afar(e);
                t.seen = true;
            }
        }
    }

    /// The world went, and all that was in it.
    pub(crate) fn world_gone(&mut self) {
        *self = Cash::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;

    fn there(g: &FakeGame, c: &Cash) -> usize {
        c.there(g)
    }

    #[test]
    fn a_pile_is_a_heap_of_bundles_that_goes_down_with_the_money() {
        let all = bundles(BUNDLE_M, ROWS);
        assert_eq!(all.len(), 16 + 9 + 4);
        assert!(all.iter().all(|(at, _)| at[0].abs() < 0.5 && at[1].abs() < 0.3 && (0.0..0.2).contains(&at[2])));
        // Each layer is on the one below.
        assert!(all[0].0[2] < all[16].0[2] && all[16].0[2] < all[25].0[2]);
        let count = |left: f32| places(&[Money::Pile([5.0, 5.0, 1.0], left)], BUNDLE_M).len();
        assert_eq!((count(1.0), count(0.5), count(0.001)), (30, 16, 2));
        let many: Vec<Money> = (0..12).map(|i| Money::Pile([i as f32 * 9.0, 0.0, 0.0], 1.0)).collect();
        assert!(places(&many, BUNDLE_M).len() <= MOST + 12);
        // One large object by itself is a pile too.
        assert_eq!(bundles(([-0.5, -0.5, 0.0], [0.5, 0.5, 0.5]), ROWS).len(), 1);
    }

    #[test]
    fn what_stays_is_not_made_again_and_what_goes_is_taken_away() {
        let (mut g, mut c) = (FakeGame::in_world(), Cash::default());
        let pile = |left: f32| Money::Pile([5.0, 5.0, 1.0], left);
        let run = |g: &mut FakeGame, c: &mut Cash, from: u64| (0..40).for_each(|i| c.step(g, from + i * 16));
        c.set(1_000, vec![pile(1.0)]);
        c.step(&mut g, 1_010);
        assert!(c.things.is_empty(), "it may be on its way still");
        run(&mut g, &mut c, 1_300);
        assert_eq!(there(&g, &c), 30);
        let first = g.next_handle;
        c.set(3_000, vec![pile(0.5), Money::Bag([9.0, 9.0, 1.0])]);
        run(&mut g, &mut c, 3_300);
        assert_eq!((there(&g, &c), g.next_handle - first, g.deleted.len()), (17, 1, 14));
        c.set(5_000, vec![]);
        run(&mut g, &mut c, 5_000);
        assert!(c.things.is_empty() && c.doomed.is_empty() && g.deleted.len() == 31);
    }
}
