//! The bags on the ground ([`seventh_house::sack::LAY`]): one takes one's own off from the F5 menu,
//! all who are near see it lie there, and the key puts it back on. The server says which there are.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use seventh_house::sack::{self, GROUND_M, Lay, Lying, Wear};
use seventh_proto::goods::ARTICLES;

use super::*;
use crate::atlas::{Kind, Mark};
use seventh_house::catalogue::key;
use crate::props::{Place, Props};

/// The player wants theirs off, said in the F5 menu.
static WISH: AtomicBool = AtomicBool::new(false);
/// Their size and the ground under them are waited for this long.
const SIZE_MS: u64 = 4_000;

pub(crate) fn wish() {
    WISH.store(true, Ordering::Relaxed);
}

/// The server's words, as a sentence.
pub(super) fn sentence(why: &str) -> String {
    let mut c = why.chars();
    let first = c.next().map_or(String::new(), |f| f.to_uppercase().collect());
    format!("{first}{}{}", c.as_str(), if why.ends_with(['.', '!', '?']) { "" } else { "." })
}

fn model(of: &Lying) -> u64 {
    let name = of.bag.sold().name;
    key(ARTICLES.iter().find(|a| a.0 == name).map_or(ARTICLES[18].1, |a| a.1))
}

#[derive(Default)]
pub(super) struct Laid {
    all: Vec<Lying>,
    /// Since when each is known, and where it stands once its size and its ground are.
    stands: BTreeMap<i64, (u64, Option<Place>)>,
    props: Props,
}

impl Laid {
    pub fn told(&mut self, all: Vec<Lying>) {
        let mine = all.iter().filter(|l| l.own).map(|l| Mark { id: -l.id, sign: (Kind::Heap, [l.at[0], l.at[1], l.at[2]], "Ton sac".into()) });
        crate::atlas::set_bags(mine.collect());
        self.stands.retain(|id, _| all.iter().any(|l| l.id == *id));
        self.all = all;
    }

    /// Every frame in the streets.
    pub fn step(&mut self, g: &mut impl Game, now: u64) {
        for l in &self.all {
            let (since, place) = self.stands.entry(l.id).or_insert((now, None));
            if place.is_some() {
                continue;
            }
            // Far off there is no ground yet.
            let Some(z) = g.ground([l.at[0], l.at[1], l.at[2] + 0.5]) else { continue };
            let model = model(l);
            let size = if g.load_model(model) { g.model_size(model) } else { None };
            if size.is_some() || now >= *since + SIZE_MS {
                let low = size.map_or(0.0, |s| s.0[2]);
                *place = Some(Place { model, at: [l.at[0], l.at[1], z - low], turn: l.at[3].to_degrees(), solid: false });
            }
        }
        let want: Vec<Place> = self.stands.values().filter_map(|s| s.1).collect();
        self.props.set(g, now, &want);
        self.props.step(g, now);
    }

    pub fn world_gone(&mut self) {
        (self.stands, self.props) = Default::default();
    }

    /// The one at the player's feet they may put on.
    fn at(&self, pos: [f32; 3]) -> Option<&Lying> {
        let far = |l: &Lying| (0..3).map(|k| (l.at[k] - pos[k]).powi(2)).sum::<f32>();
        self.all.iter().filter(|l| l.may && far(l) < (GROUND_M * 0.8).powi(2)).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    #[cfg(test)]
    pub fn there(&self, g: &crate::remotes::fake::FakeGame) -> usize {
        self.props.there(g)
    }
}

impl Homes {
    /// What the F5 menu asked for.
    pub(super) fn lay_wished(&mut self, g: &mut impl Game, ped: Entity, online: bool, now: u64) {
        if !WISH.swap(false, Ordering::Relaxed) || !online {
            return;
        }
        if self.step != Step::Out || self.works.is_some() {
            tell("Ici, range ton sac dans le stockage.");
        } else if g.vehicle_of(ped).is_some() {
            tell("Descends d'abord du véhicule.");
        } else {
            self.calls.ask(sack::LAY, &Lay { at: None }, For::Laid { lays: true }, now);
        }
    }

    /// The key beside a bag on the ground.
    pub(super) fn at_laid(&mut self, pos: [f32; 3], now: u64, acted: bool, net: &Shared, d: &mut Desk) -> Option<String> {
        if net.kit.bag.is_some() || d.mode() != Mode::None || self.loot_opens() || self.calls.waits(&For::Laid { lays: false }) {
            return None;
        }
        let l = self.bags.at(pos)?;
        if !acted {
            return Some(if l.own { "Reprendre ton sac".into() } else { format!("Prendre le sac de {}", l.who) });
        }
        self.calls.ask(sack::WEAR, &Wear { sack: l.id, at: None }, For::Laid { lays: false }, now);
        None
    }
}
