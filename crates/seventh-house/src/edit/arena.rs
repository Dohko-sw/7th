//! The map of an activity ([`Arena`]), drawn from above with the tool of the bases ([`super::yard`]):
//! its zone, where each team starts, the places of the money, the ways out and the points to hold.
//! Which activities are played on it follows from what it has.

use serde::{Deserialize, Serialize};

use super::overlay::Tint;
use super::yard::{sentence, Form, Kind, Step, Yard};
use crate::heist::{Arena, LOOTS, OUTS, POINTS, Playable, STARTS};

/// Each team starts in rows around its place, as wide as this.
const TEAM: Form = Form::Ring(220.0);
const TEAM_ARROW: Option<(f64, f64)> = Some((330.0, 75.0));
/// White: there are many names, over any ground.
const INK: Option<Tint> = Some(Tint::Held);

const DEFENCE: usize = 0;
const ATTACK: usize = 1;
const LOOT: usize = 2;
const OUT: usize = 3;
const MORE: usize = 4;
const POINT: usize = 5;
const KINDS: [Kind; 6] = [
    Kind { step: Step::Defence, name: "Défenseurs", most: 1, form: TEAM, arrow: TEAM_ARROW, turns: true, towards: false, roofs: true, ink: INK },
    Kind { step: Step::Attack, name: "Attaquants", most: 1, form: TEAM, arrow: TEAM_ARROW, turns: true, towards: false, roofs: true, ink: INK },
    Kind { step: Step::Loot, name: "Argent", most: *LOOTS.end(), form: Form::Ring(80.0), arrow: None, turns: false, towards: false, roofs: true, ink: INK },
    Kind { step: Step::Outs, name: "Sortie", most: *OUTS.end(), form: Form::Ring(120.0), arrow: None, turns: false, towards: false, roofs: true, ink: INK },
    Kind { step: Step::More, name: "Départ", most: *STARTS.end() - 2, form: TEAM, arrow: TEAM_ARROW, turns: true, towards: false, roofs: true, ink: INK },
    Kind { step: Step::Points, name: "Point", most: *POINTS.end(), form: Form::Ring(crate::heist::HOLD_M as f64 * 100.0), arrow: None, turns: false, towards: false, roofs: true, ink: INK },
];

/// What the page shows of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub step: Step,
    pub corners: usize,
    /// The zone is whole: the last corner is joined to the first.
    pub closed: bool,
    /// Of the zone, in square metres.
    pub area: i64,
    pub defence: bool,
    pub attack: bool,
    pub loot: usize,
    pub outs: usize,
    pub more: usize,
    pub points: usize,
    /// What can be played on it as it is, and what the others lack.
    pub plays: Vec<Playable>,
    pub undo: bool,
    pub redo: bool,
    pub dirty: bool,
    pub top: bool,
    /// Why it cannot be kept as it is.
    pub refused: Option<String>,
}

impl Yard {
    /// To draw a map: a new one around this place, `[x, y, z, heading]` in the world, or the one
    /// there is, from its first corner.
    pub fn for_arena(at: [f32; 4], known: Option<&Arena>) -> Yard {
        let Some(a) = known else { return Yard::with(at, &KINDS, &[], vec![vec![]; KINDS.len()]) };
        let points = |all: &[[f32; 3]]| all.iter().map(|p| [p[0], p[1], p[2], 0.0]).collect();
        let from = a.zone.first().map_or(at, |c| [c[0], c[1], c[2], at[3]]);
        let mut y = Yard::with(from, &KINDS, &a.zone, vec![vec![a.defence], vec![a.attack], points(&a.loot), points(&a.outs), a.more.clone(), points(&a.points)]);
        y.command(super::YardDo::Centre);
        y
    }

    /// The places of the map: the rest of it is not drawn. A team without one starts at 0.
    pub fn arena(&self) -> Arena {
        let points = |kind| self.places(kind).iter().map(|p| [p[0], p[1], p[2]]).collect();
        let start = |kind| self.places(kind).pop().unwrap_or_default();
        Arena { zone: self.zone(), defence: start(DEFENCE), attack: start(ATTACK), loot: points(LOOT), outs: points(OUT), more: self.places(MORE), points: points(POINT), ..Arena::default() }
    }

    /// Why the map cannot be played as it is drawn.
    pub fn arena_refused(&self) -> Option<String> {
        let has = |kind: usize| !self.now.spots[kind].is_empty();
        match () {
            _ if self.now.zone.is_empty() => Some("Il manque la zone.".into()),
            _ if !self.now.closed => self.not_closed(),
            _ if !has(DEFENCE) => Some("Il manque le départ des défenseurs.".into()),
            _ if !has(ATTACK) => Some("Il manque le départ des attaquants.".into()),
            _ => {
                let a = self.arena();
                let none = || Some("Ajoute un tas d'argent et une sortie, ou d'autres départs.".to_string()).filter(|_| a.playable().iter().all(|p| p.teams == 0));
                a.check_places().err().map(|why| sentence(&why)).or_else(none)
            }
        }
    }

    pub fn arena_view(&self) -> View {
        let n = |kind: usize| self.now.spots[kind].len();
        View {
            step: self.step_now(),
            corners: self.now.zone.len(),
            closed: self.now.closed,
            area: self.area(),
            defence: n(DEFENCE) > 0,
            attack: n(ATTACK) > 0,
            loot: n(LOOT),
            outs: n(OUT),
            more: n(MORE),
            points: n(POINT),
            plays: self.arena().playable(),
            undo: self.may_undo(),
            redo: self.may_redo(),
            dirty: self.is_dirty(),
            top: self.camera.is_top(),
            refused: self.arena_refused(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::yard::tests::Hands;
    use super::super::{vk, Mods, YardDo};
    use super::*;

    const AT: [f32; 4] = [1_000.0, -500.0, 12.0, 0.0];

    fn hands() -> Hands {
        Hands::with(Yard::for_arena(AT, None))
    }

    fn to(h: &mut Hands, step: Step) {
        h.0.command(YardDo::Step { step });
    }

    fn square(h: &mut Hands) {
        for (x, y) in [(985.0, -512.0), (1_015.0, -512.0), (1_015.0, -488.0), (985.0, -488.0), (985.0, -512.0)] {
            h.click(x, y);
        }
    }

    fn is(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 0.12)
    }

    #[test]
    fn a_map_is_drawn_step_by_step_and_says_what_is_missing() {
        let mut h = hands();
        let missing = |h: &Hands, what: &str| assert!(h.0.arena_refused().unwrap().contains(what), "{what}: {:?}", h.0.arena_refused());
        missing(&h, "manque la zone");
        h.click(985.0, -512.0);
        missing(&h, "pas fermée");
        h.0.command(YardDo::Undo);
        square(&mut h);
        missing(&h, "défenseurs");
        to(&mut h, Step::Defence);
        h.drag([990.0, -505.0], [986.0, -505.0]);
        missing(&h, "attaquants");
        to(&mut h, Step::Attack);
        h.click(1_000.0, -509.0);
        // Two starts are enough for two teams that fight.
        let plays = |h: &Hands, name: &str| h.0.arena_view().plays.into_iter().find(|p| p.name == name).unwrap();
        assert!(h.0.arena_refused().is_none() && plays(&h, "Affrontement").teams == 2);
        assert_eq!(plays(&h, "Braquage").lacks.as_deref(), Some("Il manque un tas d'argent"));
        to(&mut h, Step::Loot);
        h.click(992.0, -500.0);
        assert_eq!(plays(&h, "Braquage").lacks.as_deref(), Some("Il manque une sortie"));
        to(&mut h, Step::Outs);
        h.click(985.0, -500.0);
        assert!(plays(&h, "Braquage").teams == 2 && plays(&h, "Le magot").lacks.as_deref() == Some("Il manque 2 départs"));
        to(&mut h, Step::More);
        h.click(1_003.0, -506.0);
        h.click(990.0, -492.0);
        let labels: Vec<String> = h.0.overlay().labels.into_iter().map(|l| l.text).collect();
        assert!(labels.contains(&"Départ 4".into()), "{labels:?}");
        to(&mut h, Step::Points);
        h.click(1_000.0, -498.0);
        assert_eq!((plays(&h, "Le magot").teams, plays(&h, "Contrôle").teams), (1, 4), "{:?}", h.0.arena());
        let a = h.0.arena();
        assert_eq!((h.0.arena_refused(), a.zone.len(), a.loot.len(), a.outs.len()), (None, 4, 1, 1));
        assert!((a.defence[3] - std::f32::consts::FRAC_PI_2).abs() < 0.03, "to the west: {:?}", a.defence);
        assert!(a.attack[3].abs() < 0.02, "ahead of the camera: {:?}", a.attack);
        let v = h.0.arena_view();
        assert!(v.closed && v.defence && v.attack && v.dirty && v.area == 720, "{v:?}");
        // A way out far from the line is refused.
        to(&mut h, Step::Outs);
        h.drag([985.0, -500.0], [965.0, -500.0]);
        missing(&h, "au bord");

        let again = Yard::for_arena([0.0; 4], Some(&a));
        assert!(!again.arena_view().dirty && again.arena_refused().is_none());
        let b = again.arena();
        assert!(b.more == a.more && a.more.len() == 2 && is(b.points[0], a.points[0]));
        assert!(is(b.loot[0], a.loot[0]) && is(b.zone[2], a.zone[2]) && (b.defence[3] - a.defence[3]).abs() < 1e-4);
    }

    #[test]
    fn points_are_added_up_to_the_most_dragged_and_removed() {
        let mut h = hands();
        to(&mut h, Step::Loot);
        let at = |i: usize| (986.0 + 4.0 * (i % 4) as f32, -506.0 + 5.0 * (i / 4) as f32);
        for i in 0..9 {
            h.click(at(i).0, at(i).1);
        }
        h.click(1_002.0, -509.0);
        assert_eq!(h.0.arena().loot.len(), 8, "no more than that");
        // One pressed is taken, not another put there.
        h.drag([990.0, -506.0], [990.0, -510.0]);
        assert_eq!(h.0.arena().loot.len(), 8);
        assert!(is(h.0.arena().loot[1], [990.0, -510.0, 11.0]), "{:?}", h.0.arena().loot[1]);
        // It is the one removed, then the last.
        assert!(h.0.key(vk::DELETE, Mods::default()));
        assert!(h.0.arena().loot.iter().all(|p| !is(*p, [990.0, -510.0, 11.0])));
        let before = h.0.arena().loot;
        h.0.key(vk::DELETE, Mods::default());
        assert_eq!(h.0.arena().loot, before[..6]);
        h.0.command(YardDo::Undo);
        assert_eq!(h.0.arena().loot, before);
        h.0.command(YardDo::Turn { by: 90 });
        h.0.command(YardDo::Clear);
        assert!(h.0.arena().loot.is_empty());
        h.0.command(YardDo::Undo);
        assert_eq!(h.0.arena().loot, before, "turning a point is nothing to undo");
        to(&mut h, Step::Outs);
        h.click(990.0, -505.0);
        assert_eq!((h.0.arena().outs.len(), h.0.arena().loot.len()), (1, 7), "each step has its own");
        let labels: Vec<String> = h.0.overlay().labels.into_iter().map(|l| l.text).collect();
        assert!(labels.contains(&"Argent 7".into()) && labels.contains(&"Sortie 1".into()), "{labels:?}");
    }

    #[test]
    fn a_place_is_where_it_is_seen_a_roof_too() {
        let mut h = hands();
        to(&mut h, Step::Loot);
        // The roof is 8 m over the slope, from 1005 to 1015 and north of -495.
        h.click_at([1_010.0, -491.0, 21.0]);
        assert!(is(h.0.arena().loot[0], [1_010.0, -491.0, 21.0]), "{:?}", h.0.arena().loot);
        // Its wall, seen from the south: the foot of it.
        h.click_at([1_010.0, -495.0, 17.0]);
        let foot = h.0.arena().loot[1];
        assert!(is(foot, [1_010.0, -495.0, 13.0]), "{foot:?}");
        // The zone stays on the ground.
        to(&mut h, Step::Zone);
        h.click_at([1_010.0, -491.0, 21.0]);
        let c = h.0.now.zone[0];
        assert!(c[2] < 200.0, "{c:?}");
    }
}
