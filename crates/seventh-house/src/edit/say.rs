//! What the editor shows: the page's state and what is drawn over the picture.

use super::geo::{self, P, p};
use super::graph::ends;
use super::body::Body;
use super::hand::{Grip, Hold};
use super::overlay::{self, Overlay, Tint};
use super::place::foot;
use super::{Editor, Held, InHand, Thing, stairs};
use crate::act;
use crate::catalogue::{self, Place};
use super::closed::Closed;
use crate::finish;
use crate::hollow::Layer;
use crate::page::{Chosen, Count, Face, Hint, RoomSays, Tool, View};
use crate::plan::{Hole, Item, MOST_ITEMS, MOST_LIGHTS, Opening, Plan, Room, Stair, Wall};
use crate::uses::{self, Use};

impl Editor {
    /// The storey as it looks now, a slide or a drag not yet let go counted.
    fn seen(&self) -> &Plan {
        self.draft.as_ref().map_or(&self.plan, |d| &d.floor)
    }

    /// For the page: to be said again when it is not the same.
    pub fn view(&self) -> View {
        let (plan, house) = (self.seen(), self.draft().unwrap_or(&self.house));
        let own = self.closed.iter().map(|c| c.area).sum::<f64>();
        View {
            tool: self.tool,
            chosen: self.chosen.and_then(|t| self.describe(plan, t)),
            undo: !self.undo.is_empty(),
            redo: !self.redo.is_empty(),
            dirty: self.is_dirty(),
            grid: self.grid,
            walls: self.walls,
            top: self.camera.is_top(),
            under: self.is_under(),
            lit: self.lit,
            rooms: self.rooms(plan),
            storey: self.at,
            storeys: self.house.storeys(),
            no_storey: self.no_storey.map(String::from),
            no_way_up: self.no_storey == Some(super::storeys::NO_STAIRS),
            height: plan.height,
            measure: self.measure.clone(),
            refused: self.refused.clone(),
            unfinished: self.unfinished(),
            hints: self.hints(),
            items: Count { is: house.items.len() + house.above.iter().map(|s| s.items.len()).sum::<usize>(), most: MOST_ITEMS },
            lights: Count { is: house.lights.len() + house.above.iter().map(|s| s.lights.len()).sum::<usize>(), most: MOST_LIGHTS },
            area: square_metres(own + self.elsewhere),
        }
    }

    /// Whether the editor's own light is on.
    pub fn is_lit(&self) -> bool {
        self.lit
    }

    /// The rooms of the storey one is on, in their order.
    fn rooms(&self, plan: &Plan) -> Vec<RoomSays> {
        let one = |((c, room), name): ((&Closed, &Room), String)| {
            let finish = |&(i, left): &(usize, bool)| plan.walls.get(i).map(|w| w.coat(left));
            let first = c.sides.first().and_then(finish);
            let walls = first.map(|c| c.finish).filter(|f| c.sides.iter().all(|s| finish(s).is_some_and(|c| c.finish == *f)));
            let ways = [room.floor_turn, room.ceiling_turn, first.map_or(0, |c| c.turn)];
            RoomSays { name, is: room.is, area: square_metres(c.area), floor: room.floor, ceiling: room.ceiling, walls, ways }
        };
        self.closed.iter().zip(&plan.rooms).zip(uses::names(plan)).map(one).collect()
    }

    fn describe(&self, plan: &Plan, t: Thing) -> Option<Chosen> {
        Some(match t {
            Thing::Wall { wall, left } => {
                let w = plan.walls.get(wall)?;
                let coat = w.coat(left);
                Chosen::Wall { long: w.length().round() as i32, thick: w.thick, finish: coat.finish, way: coat.turn }
            }
            Thing::Room(r) => {
                Chosen::Room { room: r, says: self.rooms(plan).into_iter().nth(r)? }
            }
            Thing::Opening(i) => {
                let o = plan.openings.get(i)?;
                let inner = [true, false].iter().all(|l| self.closed.iter().any(|c| c.sides.contains(&(o.wall, *l))));
                let (leaf, frame) = (o.leaf.unwrap_or(finish::LEAF), o.frame.unwrap_or(finish::FRAME));
                Chosen::Opening { hole: o.kind, style: o.style, wide: o.wide, high: o.high, sill: o.sill, leaf, frame, inner, swing: o.swing, shut: o.shut }
            }
            Thing::Item(i) => {
                let item = plan.items.get(i)?;
                let name = catalogue::find(item.model).map_or("Objet", |o| o.name).to_string();
                Chosen::Item { model: item.model, name, turn: item.turn, lift: self.sizes.body(item).bottom().round() as i32 }
            }
            Thing::Light(i) => {
                let l = plan.lights.get(i)?;
                Chosen::Light { colour: l.colour, power: l.power, reach: l.reach, lift: l.at[2] }
            }
            Thing::Entry => Chosen::Entry { turn: plan.facing },
            Thing::Stair(i) => {
                let s = plan.stairs.get(i)?;
                Chosen::Stair { flight: s.flight, wide: s.wide, finish: s.finish, turn: s.turn, ladder: s.ladder }
            }
            Thing::Stash(_) => Chosen::Stash,
            Thing::Hollow { layer, index } => {
                let h = plan.hollows(layer).get(index)?;
                let corner = self.knob.filter(|k| *k < h.points.len());
                let round = corner.map_or_else(|| h.round.iter().copied().max().unwrap_or(0), |k| h.round_of(k));
                let (least, most) = super::hollows::rises(&self.house, self.at, plan.height);
                let coat = self.coat_of(plan, layer, h);
                Chosen::Hollow { layer, up: h.up, least, most, finish: coat.finish, way: coat.turn, round, corner, corners: h.points.len(), area: square_metres(h.area()) }
            }
        })
    }

    fn hints(&self) -> Vec<Hint> {
        let of = |all: &[(&str, &str)]| all.iter().map(|(k, w)| Hint { key: (*k).into(), what: (*w).into() }).collect();
        let free = ("Alt", "Sans la grille");
        let turn = ("Clic droit maintenu", "Tourner la vue");
        let one = self.hold == Hold::No && self.tool == Tool::Select;
        if let (true, Some(_)) = (one, self.corner) {
            return of(&[("Glisser", "Déplacer le coin"), ("Suppr", "Réunir les deux murs"), ("Échap", "Lâcher")]);
        }
        if let (true, Some(_)) = (one, self.knob) {
            return of(&[("Glisser", "Déplacer le coin"), ("Suppr", "Enlever ce coin"), ("Échap", "Lâcher")]);
        }
        match (&self.hold, self.tool) {
            (Hold::Corner { .. }, _) => of(&[free, ("Maj", "Tout droit"), ("Échap", "Annuler")]),
            (Hold::MoveStair { .. }, _) => of(&[("R", "Tourner"), free, ("Échap", "Annuler")]),
            (Hold::TurnStair { .. }, _) => of(&[("Alt", "Par 15°"), ("Échap", "Annuler")]),
            (Hold::Pull { .. } | Hold::MoveRoom { .. } | Hold::MoveStash { .. } | Hold::DrawHollow { .. } | Hold::Knob { .. } | Hold::MoveHollow { .. }, _) => of(&[free, ("Échap", "Annuler")]),
            (Hold::MoveItem { .. }, _) => of(&[("R", "Tourner"), free, ("Page ↑ ↓", "Hauteur"), ("Échap", "Annuler")]),
            (Hold::TurnItem { .. } | Hold::TurnEntry, _) => of(&[("Alt", "Angle libre"), ("Échap", "Annuler")]),
            (Hold::LiftItem { .. } | Hold::LiftLight { .. }, _) => of(&[("Alt", "Au centimètre"), ("Échap", "Annuler")]),
            (_, Tool::Select) => match self.chosen {
                None => of(&[("Clic", "Choisir"), ("Clic droit maintenu", "Tourner"), ("Z Q S D", "Se déplacer"), ("Molette", "Zoomer")]),
                Some(Thing::Wall { .. }) => of(&[("Flèches bleues", "Tirer le mur"), ("Ronds bleus", "Déplacer un coin"), ("X", "Couper"), ("R", "Tourner le motif"), ("Suppr", "Enlever"), free]),
                Some(Thing::Room(_)) => of(&[("Flèches bleues", "Tirer un côté"), ("Ronds bleus", "Déplacer un coin"), ("Croix bleue", "Déplacer la pièce"), ("R", "Tourner le motif"), turn]),
                Some(Thing::Opening(i)) if self.plan.openings.get(i).is_some_and(|o| o.kind == Hole::Door) => {
                    of(&[("Glisser", "Déplacer"), ("R", "Changer de sens"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")])
                }
                Some(Thing::Opening(_)) => of(&[("Glisser", "Déplacer"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
                Some(Thing::Item(i)) if self.covered(i) => of(&[("Glisser", "Déplacer"), ("Recliquer", "Choisir l'autre meuble"), ("R", "Tourner"), ("Page ↑ ↓", "Hauteur"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
                Some(Thing::Item(_)) => of(&[("Glisser", "Déplacer"), ("R", "Tourner"), ("Page ↑ ↓", "Hauteur"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
                Some(Thing::Light(_)) => of(&[("Glisser", "Déplacer"), ("Page ↑ ↓", "Hauteur"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
                Some(Thing::Entry) => of(&[("Glisser", "Déplacer"), ("R", "Tourner")]),
                Some(Thing::Stash(_)) => of(&[("Glisser", "Déplacer"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
                Some(Thing::Hollow { layer: Layer::Void, .. }) => of(&[("Ronds bleus", "Déplacer un coin"), ("Petits ronds", "Ajouter un coin"), ("Glisser", "Déplacer"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
                Some(Thing::Hollow { .. }) => of(&[("Ronds bleus", "Déplacer un coin"), ("Petits ronds", "Ajouter un coin"), ("Glisser", "Déplacer"), ("R", "Tourner le motif"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
                Some(Thing::Stair(_)) => of(&[("Glisser", "Déplacer"), ("R", "Tourner"), ("Ctrl D", "Dupliquer"), ("Suppr", "Enlever")]),
            },
            (_, Tool::Wall) if !self.chain.is_empty() => of(&[("Clic", "Coin suivant"), ("Maj", "Tout droit"), ("Alt", "Angle libre"), ("Ctrl Z", "Revenir d'un coin"), ("Clic droit", "Finir")]),
            (_, Tool::Wall) => of(&[("Clic", "De coin en coin"), ("Glisser", "Un seul mur"), ("Maj", "Tout droit"), ("Alt", "Angle libre"), ("Échap", "Finir")]),
            (_, Tool::Room { is: Use::Other }) => of(&[("Glisser", "Tracer une pièce"), ("Maj", "Un seul mur"), free, ("Échap", "Finir")]),
            (_, Tool::Room { .. }) => of(&[("Glisser", "Tracer la pièce"), ("Clic", "Donner ce type à une pièce"), free, ("Échap", "Finir")]),
            (_, Tool::Remove) => of(&[("Clic", "Enlever"), ("Ctrl Z", "Revenir"), ("Échap", "Finir")]),
            (_, Tool::Opening { hole: Hole::Door, .. }) => of(&[("Clic", "Poser dans le mur"), ("R", "Changer de sens"), ("Maj", "En poser plusieurs"), free, ("Échap", "Finir")]),
            (_, Tool::Opening { .. }) => of(&[("Clic", "Poser dans le mur"), ("Maj", "En poser plusieurs"), free, ("Échap", "Finir")]),
            (_, Tool::Paint { on: crate::page::Face::Wall, .. }) => of(&[("Clic", "Peindre ce mur"), ("Maj Clic", "Toute la pièce"), ("R", "Tourner le motif"), ("E", "Pipette"), ("Ctrl Z", "Revenir"), ("Échap", "Finir")]),
            (_, Tool::Paint { on: crate::page::Face::Walls, .. }) => of(&[("Clic", "Peindre toute la pièce"), ("R", "Tourner le motif"), ("E", "Pipette"), ("Ctrl Z", "Revenir"), ("Échap", "Finir")]),
            (_, Tool::Paint { .. }) => of(&[("Clic", "Peindre"), ("R", "Tourner le motif"), ("E", "Pipette"), ("Échap", "Finir")]),
            (_, Tool::Item { .. }) => of(&[("Clic", "Poser"), ("R", "Tourner"), ("Maj", "En poser plusieurs"), free, ("Page ↑ ↓", "Hauteur")]),
            (_, Tool::Light { .. }) => of(&[("Clic", "Poser"), ("Page ↑ ↓", "Hauteur"), ("Maj", "En poser plusieurs"), ("Échap", "Finir")]),
            (_, Tool::Stash) => of(&[("Clic", "Poser"), ("Maj", "En poser plusieurs"), free, ("Échap", "Finir")]),
            (_, Tool::Entry) => of(&[("Clic", "Arriver ici"), ("Glisser", "Choisir le regard"), ("Échap", "Finir")]),
            (_, Tool::Hollow { layer: Layer::Zone, .. }) => of(&[("Glisser", "Tracer la zone"), ("R", "Tourner le motif"), ("Maj", "En tracer plusieurs"), free, ("Échap", "Finir")]),
            (_, Tool::Hollow { .. }) => of(&[("Glisser", "Tracer d'un coin à l'autre"), ("Maj", "En tracer plusieurs"), free, ("Échap", "Finir")]),
            (_, Tool::Pick) => of(&[("Clic", "Reprendre le même"), ("Échap", "Finir")]),
            (_, Tool::Cut) => of(&[("Clic", "Couper le mur ici"), free, ("Échap", "Finir")]),
            (_, Tool::Stair { .. }) => of(&[("Clic", "Poser"), ("R", "Tourner"), ("Alt R", "Par 15°"), free, ("Échap", "Finir")]),
        }
    }

    /// What is drawn over the picture now.
    pub fn overlay(&self) -> Overlay {
        let mut o = Overlay::default();
        let plan = &self.plan;
        let walls = matches!(self.hold, Hold::Pull { .. } | Hold::Corner { .. } | Hold::MoveRoom { .. } | Hold::DrawRoom { .. }) || self.drawn_from().is_some();
        if walls || matches!(self.tool, Tool::Wall | Tool::Room { .. }) {
            grid(&mut o, self.seen());
        }
        if self.at == 0 && !self.under {
            self.arrival(&mut o);
        }
        // What comes up from below.
        for well in self.house.wells(self.at).into_iter().filter(|_| !self.under) {
            o.ring(&well.map(|q| [q[0], q[1], 1.0]), Tint::Handle, 2.0);
        }
        for (i, l) in plan.lights.iter().enumerate() {
            let c = l.at.map(f64::from);
            let tint = if self.chosen == Some(Thing::Light(i)) || self.hover == Some(Thing::Light(i)) { Tint::Chosen } else { Tint::Handle };
            bulb(&mut o, c, tint);
        }
        // The one that is moved is drawn where it goes.
        let moved = if let Hold::MoveStash { index, .. } = self.hold { Some(index) } else { None };
        for (i, s) in plan.stashes.iter().enumerate().filter(|(i, _)| moved != Some(*i) && !self.under) {
            let picked = self.chosen == Some(Thing::Stash(i)) || self.hover == Some(Thing::Stash(i));
            chest(&mut o, p(s.at), if picked { Tint::Chosen } else { Tint::Handle });
        }
        if let Some(t) = self.hover.filter(|t| Some(*t) != self.chosen) {
            match self.tool {
                Tool::Paint { on, .. } => self.brush(&mut o, t, on),
                Tool::Remove => self.outline(&mut o, t, Tint::Gone),
                _ => self.outline(&mut o, t, Tint::Hover),
            }
        }
        if self.hold == Hold::No {
            if let Some(t) = self.chosen {
                self.outline(&mut o, t, Tint::Chosen);
            }
        }
        if walls {
            self.change(&mut o);
        }
        if self.under {
            for i in (0..plan.ceilings.len()).filter(|_| self.hold == Hold::No) {
                let t = Thing::Hollow { layer: Layer::Ceiling, index: i };
                if self.chosen != Some(t) && self.hover != Some(t) {
                    self.outline(&mut o, t, Tint::Handle);
                }
            }
        }
        // The others, for the next one to go along them.
        if matches!((self.tool, self.chosen), (Tool::Hollow { layer: Layer::Zone, .. }, _) | (_, Some(Thing::Hollow { layer: Layer::Zone, .. }))) {
            for i in 0..plan.zones.len() {
                let t = Thing::Hollow { layer: Layer::Zone, index: i };
                if self.chosen != Some(t) && self.hover != Some(t) {
                    self.outline(&mut o, t, Tint::Handle);
                }
            }
        }
        if let (Some(h), Hold::DrawHollow { .. } | Hold::Knob { .. } | Hold::MoveHollow { .. }) = (&self.tried, &self.hold) {
            let (z, tint) = (self.just_off(), if self.refused.is_some() { Tint::Bad } else { Tint::Good });
            o.ring(&h.outline().iter().map(|q| [q[0], q[1], z]).collect::<Vec<_>>(), tint, 4.0);
            if let Some(q) = self.last.ray.and_then(|r| r.level(self.plane())) {
                let off = self.size_at(q);
                if let Some(says) = &self.measure {
                    o.label([q[0], q[1], z + off * 1.5], says.clone(), Tint::Chosen);
                }
                if let Some(why) = &self.refused {
                    o.label([q[0], q[1], z + off * 0.7], why.clone(), Tint::Bad);
                }
            }
        }
        if self.camera.is_top() || matches!(self.tool, Tool::Room { .. }) {
            for (i, (c, name)) in self.closed.iter().zip(uses::names(plan)).enumerate() {
                if self.chosen != Some(Thing::Room(i)) {
                    let [x, y] = p(c.middle());
                    o.label([x, y, 3.0], name, Tint::Hover);
                }
            }
        }
        self.cutting(&mut o);
        if let Some(hand) = &self.ghost {
            self.shadow(&mut o, hand);
        }
        if let (Some(q), false) = (self.start, self.tool == Tool::Entry) {
            o.circle([q[0], q[1], self.just_off()], 9.0, Tint::Held, 3.0);
        }
        let under = self.last.ray.filter(|_| self.hold == Hold::No).and_then(|r| self.handle_at(&r));
        for h in self.handles() {
            let tint = if under.as_ref() == Some(&h) { Tint::Held } else { Tint::Handle };
            match &h.grip {
                Grip::Lift => o.rise(h.at, self.eye(), 1.0, h.size, tint),
                Grip::Turn => {
                    if let Some(Thing::Item(i)) = self.chosen {
                        let b = self.sizes.body(&plan.items[i]);
                        let m = b.middle();
                        o.circle([m[0], m[1], b.bottom() + 2.0], self.ring(&b), Tint::Handle, 2.5);
                    }
                    if let Some(Thing::Stair(i)) = self.chosen {
                        let b = Body::of_stair(&plan.stairs[i], stairs::rise(plan));
                        o.circle([b.at[0], b.at[1], 2.0], self.ring(&b), Tint::Handle, 2.5);
                    }
                    o.arrow([h.at[0], h.at[1], h.at[2]], h.way, h.size * 0.6, tint);
                }
                Grip::MoveRoom(_) => {
                    for turn in [0.0, 90.0, 180.0, 270.0] {
                        let way = geo::turned(h.way, turn);
                        let q = geo::add([h.at[0], h.at[1]], geo::mul(way, h.size * 0.12));
                        o.arrow([q[0], q[1], h.at[2]], way, h.size * 0.5, tint);
                    }
                }
                Grip::Corner(q) => {
                    let picked = self.corner == Some(*q);
                    o.knob(h.at, h.size * 0.17, if picked { Tint::Chosen } else { tint });
                    if picked {
                        o.circle(h.at, h.size * 0.28, Tint::Held, 2.5);
                    }
                }
                Grip::Knob(k) => {
                    let picked = self.knob == Some(*k);
                    o.knob(h.at, h.size * 0.17, if picked { Tint::Chosen } else { tint });
                    if picked {
                        o.circle(h.at, h.size * 0.28, Tint::Held, 2.5);
                    }
                }
                Grip::Between(_) => o.knob(h.at, h.size * 0.09, tint),
                Grip::Pull(_) => o.arrow(h.at, h.way, h.size, tint),
            }
        }
        o.lift(self.base());
        o
    }

    /// What the brush would paint: edges only, for the colour under them to be seen.
    fn brush(&self, o: &mut Overlay, t: Thing, on: Face) {
        let plan = &self.plan;
        for (wall, left) in if matches!(on, Face::Wall | Face::Walls) { self.coat(t) } else { Vec::new() } {
            let w = &plan.walls[wall];
            let off = geo::mul(super::place::inward(w, left), w.thick as f64 * 0.5 + 0.5);
            let (a, b, high) = (geo::add(p(w.a), off), geo::add(p(w.b), off), self.scene().wall_height(wall));
            o.ring(&[[a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], high], [a[0], a[1], high]], Tint::Hover, 3.0);
        }
        match (t, on) {
            (Thing::Room(r), Face::Floor | Face::Ceiling) => {
                self.outline(o, t, Tint::Hover);
                // The ceiling is not shown in here.
                if let (Face::Ceiling, false, Some(c), Some(room)) = (on, self.under, self.closed.get(r), self.seen().rooms.get(r)) {
                    let [x, y] = p(c.middle());
                    o.label([x, y, 3.0], format!("Plafond : {}", finish::get(room.ceiling).name), Tint::Chosen);
                }
            }
            (Thing::Stair(_) | Thing::Opening(_) | Thing::Hollow { .. }, _) => self.outline(o, t, Tint::Hover),
            _ => {}
        }
    }

    /// Where a wall would be cut, and how long both halves would be.
    fn cutting(&self, o: &mut Overlay) {
        let Some(mark) = self.mark else { return };
        let w = &self.plan.walls[mark.wall];
        let tint = if mark.why.is_some() { Tint::Bad } else { Tint::Good };
        let (a, b) = ends(w);
        let q = mark.at(&self.plan);
        let high = self.scene().wall_height(mark.wall);
        let off = geo::mul(geo::left(geo::unit(geo::sub(b, a))), w.thick as f64 * 0.5 + 3.0);
        let (l, r) = (geo::add(q, off), geo::sub(q, off));
        let ring = [[l[0], l[1], 0.0], [r[0], r[1], 0.0], [r[0], r[1], high], [l[0], l[1], high]];
        o.fill(ring, tint, 0.5);
        o.ring(&ring, tint, 4.0);
        for end in [a, b] {
            let m = geo::mul(geo::add(end, q), 0.5);
            o.label([m[0], m[1], high + 12.0], overlay::metres(geo::far(end, q)), tint);
        }
        if let Some(why) = mark.why {
            o.label([q[0], q[1], high + 40.0], why.into(), tint);
        }
    }

    /// The room stairs take, with an arrow the way one goes up.
    fn flight(&self, o: &mut Overlay, s: &Stair, tint: Tint) {
        let rise = stairs::rise(&self.plan);
        let foot = s.corners(rise).map(|q| [q[0], q[1], 1.5]);
        o.fill(foot, tint, 0.25);
        o.ring(&foot, tint, 3.0);
        let way: Vec<_> = stairs::way(s, rise).iter().map(|q| [q[0], q[1], 3.0]).collect();
        for w in way.windows(2) {
            o.line(w[0], w[1], tint, 3.0);
        }
        if let [.., from, to] = way[..] {
            let (from, to) = ([from[0], from[1]], [to[0], to[1]]);
            let u = geo::unit(geo::sub(to, from));
            let size = (s.wide as f64 * 0.6).min(geo::far(from, to));
            let q = geo::sub(to, geo::mul(u, size));
            o.arrow([q[0], q[1], 3.0], u, size, tint);
        }
    }

    /// Where one arrives, and the way they look.
    fn arrival(&self, o: &mut Overlay) {
        let plan = self.seen();
        let q = p(plan.entry);
        let picked = self.chosen == Some(Thing::Entry) || self.tool == Tool::Entry;
        let tint = if picked { Tint::Chosen } else { Tint::Handle };
        o.circle([q[0], q[1], 2.0], 22.0, tint, 2.5);
        o.arrow([q[0], q[1], 2.0], geo::turned([0.0, 1.0], plan.facing as f64), 44.0, tint);
        if picked {
            o.label([q[0], q[1], 40.0], "Arrivée".into(), Tint::Chosen);
        }
    }

    /// Just off the level one works on, on the side it is seen from.
    fn just_off(&self) -> f64 {
        if self.under { self.plane() - 1.5 } else { 1.5 }
    }

    fn outline(&self, o: &mut Overlay, t: Thing, tint: Tint) {
        let plan = &self.plan;
        match t {
            Thing::Wall { wall, left } => {
                let w = &plan.walls[wall];
                let high = self.scene().wall_height(wall);
                o.block(foot(w), 0.0, high, tint, 2.0);
                // The side itself.
                let n = super::place::inward(w, left);
                let off = geo::mul(n, w.thick as f64 * 0.5 + 0.5);
                let (a, b) = (geo::add(p(w.a), off), geo::add(p(w.b), off));
                o.fill([[a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], high], [a[0], a[1], high]], tint, 0.22);
                if tint == Tint::Chosen {
                    long(o, w, high + 12.0, tint);
                }
            }
            Thing::Room(r) => {
                let Some(c) = self.closed.get(r) else { return };
                for line in std::iter::once(&c.outline).chain(&c.holes) {
                    let points: Vec<_> = line.iter().map(|q| [q[0] as f64, q[1] as f64, self.just_off()]).collect();
                    o.ring(&points, tint, 3.0);
                }
                if self.under {
                    return;
                }
                if tint == Tint::Chosen {
                    let q = c.middle();
                    // Over the arrows that move it.
                    let off = self.size_at(p(q)) * 1.6;
                    let (at, z) = if self.camera.is_top() { (geo::add(p(q), geo::mul(self.camera.ahead(), off)), 3.0) } else { (p(q), off) };
                    let area = overlay::area(c.area);
                    let named = plan.rooms.get(r).is_some_and(|r| r.is != Use::Other);
                    let says = uses::names(plan).into_iter().nth(r).filter(|_| named).map_or(area.clone(), |n| format!("{n} · {area}"));
                    o.label([at[0], at[1], z], says, tint);
                    for &(i, _) in c.sides.iter().filter(|(i, _)| plan.walls[*i].length() >= 60.0) {
                        long(o, &plan.walls[i], self.scene().wall_height(i) + 12.0, tint);
                    }
                }
            }
            Thing::Opening(i) => hole(o, plan, &plan.openings[i], tint),
            Thing::Item(i) => {
                o.body(&self.sizes.body(&plan.items[i]), tint);
                if tint == Tint::Chosen {
                    self.places(o, &plan.items[i]);
                }
            }
            Thing::Light(i) => {
                let l = &plan.lights[i];
                let c = l.at.map(f64::from);
                bulb(o, c, tint);
                o.line(c, [c[0], c[1], 0.0], tint, 1.5);
                if tint == Tint::Chosen {
                    o.circle([c[0], c[1], 2.0], l.reach as f64, tint, 1.0);
                }
            }
            Thing::Stair(i) => self.flight(o, &plan.stairs[i], tint),
            Thing::Stash(i) => chest(o, p(plan.stashes[i].at), tint),
            Thing::Hollow { layer, index } => {
                let (h, z) = (&plan.hollows(layer)[index], self.just_off());
                let line: Vec<_> = h.outline().iter().map(|q| [q[0], q[1], z]).collect();
                o.ring(&line, tint, if tint == Tint::Handle { 1.5 } else { 3.0 });
                if tint == Tint::Handle {
                    return;
                }
                for piece in h.pieces() {
                    o.fill(piece.iter().map(|q| [q[0], q[1], z]), tint, 0.15);
                }
                if tint == Tint::Chosen {
                    let q = h.inside();
                    let name = match layer {
                        Layer::Void => "Vide",
                        Layer::Zone => finish::get(self.coat_of(plan, layer, h).finish).name,
                        Layer::Ceiling if h.up < 0 => "Faux plafond",
                        Layer::Ceiling => "Découpe",
                    };
                    let high = if h.up == 0 { String::new() } else { format!(" · {} {}", if h.up > 0 { "+" } else { "-" }, overlay::metres(f64::from(h.up.abs()))) };
                    o.label([q[0], q[1], z], format!("{name} · {}{high}", overlay::area(h.area())), tint);
                }
            }
            Thing::Entry => o.circle([plan.entry[0] as f64, plan.entry[1] as f64, 2.0], 26.0, tint, 3.0),
        }
    }

    /// The walls that would be, or the wall and the room refused as they are drawn.
    fn change(&self, o: &mut Overlay) {
        match &self.draft {
            Some(super::Draft { floor: new, .. }) => {
                for w in new.walls.iter().filter(|w| !self.plan.walls.contains(w)) {
                    let high = new.height as f64;
                    o.block(foot(w), 0.0, high, Tint::Good, 2.0);
                    o.fill(foot(w).map(|q| [q[0], q[1], 1.0]), Tint::Good, 0.45);
                    long(o, w, high + 12.0, Tint::Good);
                }
                for d in new.openings.iter().filter(|d| !self.plan.openings.contains(d) || !self.plan.walls.contains(&new.walls[d.wall])) {
                    hole(o, new, d, Tint::Good);
                }
            }
            None => {
                let ring: Vec<P> = match (&self.hold, self.start) {
                    (Hold::DrawWall { .. } | Hold::No, Some(to)) => self.drawn_from().map(|from| vec![from, to]).unwrap_or_default(),
                    (Hold::DrawRoom { from }, Some(to)) => vec![*from, [to[0], from[1]], to, [from[0], to[1]]],
                    (Hold::MoveRoom { room, by, .. }, _) => {
                        let c = self.closed.get(*room);
                        c.map(|c| c.outline.iter().map(|q| geo::add(p(*q), p(*by))).collect()).unwrap_or_default()
                    }
                    _ => Vec::new(),
                };
                let points: Vec<_> = ring.iter().map(|q| [q[0], q[1], 2.0]).collect();
                let tint = if self.refused.is_some() { Tint::Bad } else { Tint::Good };
                o.ring(&points, tint, 4.0);
            }
        }
        if let Hold::Corner { to, .. } = self.hold {
            o.knob([to[0] as f64, to[1] as f64, 18.0], self.size_at(p(to)) * 0.17, Tint::Held);
        }
        // What is being measured, at the point: how long, and at which angle.
        if let (Some(says), Hold::Corner { to, .. }) = (&self.measure, &self.hold) {
            o.label([to[0] as f64, to[1] as f64, 60.0], says.clone(), Tint::Chosen);
        } else if let (Some(says), Some(_), Some(to)) = (&self.measure, self.drawn_from(), self.start) {
            o.label([to[0], to[1], 60.0], says.clone(), Tint::Chosen);
        }
        if let (Some(why), Some(q)) = (&self.refused, self.last.ray.and_then(|r| r.level(0.0))) {
            o.label([q[0], q[1], 40.0], why.clone(), Tint::Bad);
        }
    }

    /// Where one uses an object, by the feet of who does: they need room before them.
    fn places(&self, o: &mut Overlay, item: &Item) {
        for s in act::spots(item, &self.sizes.of(item.model)) {
            let (at, way) = (s.at.map(f64::from), geo::turned([0.0, -1.0], s.turn as f64));
            let (ahead, z) = match s.does.held() {
                act::Held::Seat => (65.0, item.at[2] as f64),
                act::Held::Flat => (85.0, at[2]),
                act::Held::Low => (40.0, at[2]),
                act::Held::Floor => (0.0, 0.0),
            };
            let q = geo::add([at[0], at[1]], geo::mul(way, ahead));
            o.feet([q[0], q[1], z + 2.0], way, Tint::Handle);
        }
    }

    fn shadow(&self, o: &mut Overlay, hand: &InHand) {
        let tint = if hand.good { Tint::Good } else { Tint::Bad };
        match &hand.what {
            Held::Item { item, .. } => {
                let b = self.sizes.body(item);
                o.body(&b, tint);
                let c = b.corners();
                o.fill(c.map(|q| [q[0], q[1], 1.0]), tint, 0.3);
                self.places(o, item);
                // How high it is, when it is not on the floor.
                let hung = catalogue::find(item.model).is_some_and(|m| m.place != Place::Floor);
                if hung && b.bottom() > 5.0 {
                    let m = b.middle();
                    o.line([m[0], m[1], 0.0], [m[0], m[1], b.bottom()], tint, 1.5);
                    o.label([m[0], m[1], b.bottom() * 0.5], overlay::metres(b.bottom()), tint);
                }
            }
            Held::Light { light, .. } => {
                let c = light.at.map(f64::from);
                bulb(o, c, tint);
                o.line(c, [c[0], c[1], 0.0], tint, 1.5);
                o.circle([c[0], c[1], 2.0], light.reach as f64, tint, 1.0);
            }
            Held::Stair { stair, .. } => self.flight(o, stair, tint),
            Held::Stash { stash, .. } => chest(o, p(stash.at), tint),
            Held::Opening { opening, .. } => {
                hole(o, &self.plan, opening, tint);
                // What is left of the wall on both sides.
                let w = &self.plan.walls[opening.wall];
                let (a, b) = ends(w);
                let u = geo::unit(geo::sub(b, a));
                let (s0, s1) = ((opening.at - opening.wide / 2) as f64, (opening.at + opening.wide / 2) as f64);
                for (from, to) in [(0.0, s0), (s1, geo::far(a, b))] {
                    if to - from > 20.0 {
                        let q = geo::add(a, geo::mul(u, (from + to) * 0.5));
                        o.label([q[0], q[1], 30.0], overlay::metres(to - from), Tint::Chosen);
                    }
                }
            }
        }
    }
}

fn square_metres(cm2: f64) -> f32 {
    (cm2 * 1e-3).round() as f32 * 0.1
}

/// How long a wall is, over its middle.
fn long(o: &mut Overlay, w: &Wall, z: f64, tint: Tint) {
    let q = geo::mul(geo::add(p(w.a), p(w.b)), 0.5);
    o.label([q[0], q[1], z], overlay::metres(w.length() as f64), tint);
}

fn hole(o: &mut Overlay, plan: &Plan, h: &Opening, tint: Tint) {
    let Some(w) = plan.walls.get(h.wall) else { return };
    let (a, b) = ends(w);
    let u = geo::unit(geo::sub(b, a));
    let half = h.wide as f64 * 0.5;
    let cut = Wall { a: geo::whole(geo::add(a, geo::mul(u, h.at as f64 - half))), b: geo::whole(geo::add(a, geo::mul(u, h.at as f64 + half))), ..*w };
    let (low, high) = (h.sill as f64, (h.sill + h.high) as f64);
    o.block(foot(&cut), low, high, tint, 2.5);
    let (c, d) = ends(&cut);
    o.fill([[c[0], c[1], low], [d[0], d[1], low], [d[0], d[1], high], [c[0], c[1], high]], tint, 0.25);
}

/// The mark of a light, that has nothing to be seen by.
fn bulb(o: &mut Overlay, c: [f64; 3], tint: Tint) {
    let r = 11.0;
    let top = [c[0], c[1], c[2] + r];
    let low = [c[0], c[1], c[2] - r];
    let around = [[c[0] + r, c[1], c[2]], [c[0], c[1] + r, c[2]], [c[0] - r, c[1], c[2]], [c[0], c[1] - r, c[2]]];
    o.ring(&around, tint, 2.0);
    for q in around {
        o.line(q, top, tint, 2.0);
        o.line(q, low, tint, 2.0);
    }
}

/// The mark of a storage point: a small chest, the ring one stands in, and its name.
fn chest(o: &mut Overlay, q: P, tint: Tint) {
    let foot = [[-20.0, -13.0], [20.0, -13.0], [20.0, 13.0], [-20.0, 13.0]].map(|d| geo::add(q, d));
    o.block(foot, 1.0, 26.0, tint, 2.0);
    // Its lid.
    o.ring(&foot.map(|c| [c[0], c[1], 17.0]), tint, 1.5);
    o.fill(foot.map(|c| [c[0], c[1], 26.0]), tint, 0.3);
    o.circle([q[0], q[1], 2.0], 34.0, tint, 2.0);
    o.label([q[0], q[1], 44.0], "Stockage".into(), tint);
}

/// The floor's lines, each metre, around the plan.
fn grid(o: &mut Overlay, plan: &Plan) {
    let ends = || plan.walls.iter().flat_map(|w| [w.a, w.b]);
    let side = |i: usize| {
        let (low, high) = (ends().map(|e| e[i]).min().unwrap_or(0), ends().map(|e| e[i]).max().unwrap_or(0));
        (low.div_euclid(100) - 3, high.div_euclid(100) + 4)
    };
    let ((x0, x1), (y0, y1)) = (side(0), side(1));
    let m = |v: i32| v as f64 * 100.0;
    for x in x0..=x1 {
        o.line([m(x), m(y0), 0.5], [m(x), m(y1), 0.5], Tint::Grid, 1.0);
    }
    for y in y0..=y1 {
        o.line([m(x0), m(y), 0.5], [m(x1), m(y), 0.5], Tint::Grid, 1.0);
    }
}
