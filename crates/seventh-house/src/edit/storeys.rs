//! The storeys of the house: from one to another, one more, one less.

use super::closed::{Closed, closed};
use super::hand::Hold;
use super::{Editor, graph, stairs};
use crate::page::Tool;
use crate::plan::{Light, MOST_LIGHTS, MOST_STOREYS, Plan, SLAB};

pub const NO_STAIRS: &str = "place d'abord un escalier";

/// What a storey starts from: the walls around the one below, whole, its finishes, and a light.
fn over(below: &Plan, rooms: &[Closed]) -> Plan {
    let looks = |w: usize| [true, false].map(|l| rooms.iter().any(|c| c.sides.contains(&(w, l))));
    let walls = below.walls.iter().enumerate().filter(|(i, _)| looks(*i)[0] != looks(*i)[1]).map(|(_, w)| *w).collect();
    let mut new = Plan { walls, openings: Vec::new(), rooms: Vec::new(), items: Vec::new(), lights: Vec::new(), stairs: Vec::new(), stashes: Vec::new(), ceilings: Vec::new(), voids: Vec::new(), zones: Vec::new(), ..below.clone() };
    graph::merge(&mut new, &[]);
    let rooms = graph::settle(below, &mut new);
    if let Some(c) = rooms.iter().max_by(|a, b| a.area.total_cmp(&b.area)) {
        let [x, y] = c.middle();
        new.lights.push(Light { at: [x, y, new.height - 30], colour: [255, 236, 210], power: 50, reach: 900 });
    }
    new
}

/// The house with a storey over its last one.
pub(super) fn one_more(house: &Plan) -> Option<Plan> {
    let n = house.storeys();
    let mut below = house.storey(n - 1)?;
    let mut new = over(&below, &closed(&below.walls));
    let lights = house.lights.len() + house.above.iter().map(|s| s.lights.len()).sum::<usize>();
    if lights >= MOST_LIGHTS {
        new.lights.clear();
    }
    let mut house = house.clone();
    // What went up in the last ceiling has a slab over it now.
    below.ceilings.iter_mut().for_each(|h| h.up = h.up.min(SLAB - 5));
    below.lights.iter_mut().for_each(|l| l.at[2] = l.at[2].min(below.height));
    below.items.iter_mut().for_each(|i| i.at[2] = i.at[2].min(below.height));
    house.put(n - 1, below);
    house.put(n, new);
    Some(house)
}

impl Editor {
    /// The storey one is on, 0 the ground's: what [`Editor::down`] and the places in lists that
    /// [`Editor::in_hand`] says are of.
    pub fn storey(&self) -> usize {
        self.at
    }

    /// How high its floor is over the ground's.
    pub(super) fn base(&self) -> f64 {
        self.house.base(self.at) as f64
    }

    pub(super) fn go(&mut self, to: usize) {
        self.drop_hold();
        self.refused = None;
        if to == self.at || to >= self.house.storeys() {
            return;
        }
        // What was chosen is a place in the lists of the storey one leaves.
        (self.at, self.chosen) = (to, None);
        if to > 0 && self.tool == Tool::Entry {
            self.tool = Tool::Select;
        }
        self.load();
        self.lower();
    }

    /// Up or down by one, with nothing in hand; whether that is what the key is for now.
    pub(super) fn climb(&mut self, up: bool) -> bool {
        use super::Thing;
        let raises = matches!(self.tool, Tool::Item { .. } | Tool::Light { .. }) || matches!(self.chosen, Some(Thing::Item(_) | Thing::Light(_)));
        if raises || self.hold != Hold::No {
            return false;
        }
        if let Some(to) = if up { Some(self.at + 1) } else { self.at.checked_sub(1) } {
            self.go(to);
        }
        true
    }

    /// Why there cannot be one storey more now.
    pub(super) fn no_storey(house: &Plan) -> Option<&'static str> {
        let (walls, stairs) = house.above.last().map_or((&house.walls, &house.stairs), |s| (&s.walls, &s.stairs));
        if house.storeys() >= MOST_STOREYS {
            Some("c'est déjà le dernier étage possible")
        } else if stairs.is_empty() {
            Some(NO_STAIRS)
        } else {
            closed(walls).is_empty().then_some("ferme d'abord une pièce au dernier étage")
        }
    }

    pub(super) fn add_storey(&mut self) {
        self.drop_hold();
        if let Some(why) = Self::no_storey(&self.house) {
            self.refused = Some(why.into());
            return;
        }
        let n = self.house.storeys();
        let Some(house) = one_more(&self.house) else { return };
        match house.check().and_then(|()| stairs::fit(&house).map_err(String::from)) {
            Ok(()) => self.keep_house(house, n, n),
            Err(why) => self.refused = Some(why),
        }
    }

    /// The last one, and all that is in it.
    pub(super) fn remove_storey(&mut self) {
        self.drop_hold();
        let mut house = self.house.clone();
        if house.above.pop().is_none() {
            self.refused = Some("il ne reste que le rez-de-chaussée".into());
            return;
        }
        let last = house.storeys();
        self.keep_house(house, last, self.at.min(last - 1));
    }
}
