//! Where the character menu shows someone: a room of ours ([`crate::parlour`]) or, without it, the
//! server's spawn; the player hidden on the spot, one ped of the chosen look standing there, and a script camera on it. Everything is undone when the
//! menu closes.

use seventh_proto::Look;

use crate::dress::{Dresser, needs_new};
use crate::engine::PedTask;
use crate::faces::Cast;
use crate::natives::{Entity, Game, Shot};
use crate::tick::Trip;

/// A choice is shown once it was left alone this long: keys held down run through the list first.
const SETTLED_MS: u64 = 120;
/// The player stands once their height was the same this long; after the longest wait, all the same.
const STANDS_MS: u64 = 400;
const STANDS_AT_MOST_MS: u64 = 5_000;
const CAST_WAIT_MS: u64 = 25_000;
/// How far right of the middle the person stands, in half widths of a 16:9 picture.
pub const ASIDE: f32 = 0.27;
/// The camera's field of view, up and down.
pub const FOV: f32 = 45.0;

/// What of the person the camera frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Whole,
    Face,
    Torso,
    Legs,
    Feet,
}

impl Part {
    /// How far the camera is and how high it looks, from the middle of the body.
    fn frame(self) -> (f32, f32) {
        match self {
            Part::Whole => (3.0, -0.05),
            Part::Face => (0.95, 0.62),
            Part::Torso => (1.6, 0.30),
            Part::Legs => (1.7, -0.40),
            Part::Feet => (1.2, -0.80),
        }
    }

    /// The nearest the camera comes, in front of what sticks out most there.
    fn nearest(self) -> f32 {
        match self {
            Part::Whole | Part::Face => 0.5,
            Part::Torso | Part::Legs => 0.85,
            Part::Feet => 0.75,
        }
    }
}

/// The furthest the camera goes, whatever it frames: all of them, with room around.
const FURTHEST: f32 = 3.6;
/// The top of a tall person's head, from the middle of the body.
const HEAD: f32 = 1.0;

/// How the person is looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub part: Part,
    /// The person turned, in radians.
    pub turn: f32,
    /// Closer (below 0) or further, -1 to 1: from the nearest to the part, to all of them.
    pub zoom: f32,
}

impl View {
    /// How far the camera is and how high it looks, from the middle of the body.
    pub(crate) fn frame(self) -> (f32, f32) {
        let (far, high) = self.part.frame();
        let zoom = self.zoom.clamp(-1.0, 1.0);
        // Each notch is the same share of the distance.
        if zoom > 0.0 {
            let to = far * (FURTHEST / far).powf(zoom);
            let middle = Part::Whole.frame().1;
            return (to, high + (middle - high) * (to - far) / (FURTHEST - far));
        }
        let to = far * (self.part.nearest() / far).powf(-zoom);
        if self.part != Part::Whole {
            return (to, high);
        }
        // Closer to all of them is closer to their face, the top of the head always in the picture.
        let half = to * (FOV.to_radians() * 0.5).tan();
        (to, (HEAD - half).clamp(high, Part::Face.frame().1))
    }
}

/// What the stage shows, for the menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Someone is there (whoever was chosen last may still be on the way).
    pub ready: bool,
    /// The look being shown is on the way.
    pub busy: bool,
    /// The person shown, the look they were made in and what they were told to wear.
    pub model: u64,
    pub look: u32,
    pub on: Look,
    /// The slots, a bit each, whose piece does not go on them.
    pub refused: u32,
    /// A person who could not be shown.
    pub failed: Option<u64>,
    /// The camera holds the whole of them, from in front.
    pub posed: bool,
}

#[derive(Debug)]
struct Shown {
    ped: Entity,
    dresser: Dresser,
    looks: Vec<u32>,
    look: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Making {
    No,
    Loading { look: Look, since: u64 },
    Asked { look: Look, ticket: u32, whole: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Set {
    Closed,
    Going(Trip),
    Landing { since: u64, height: f32, still: u64 },
    /// The player hidden there; where and which way.
    Open { at: [f32; 3], heading: f32 },
}

#[derive(Debug)]
pub struct Stage {
    set: Set,
    /// The player's ped, hidden.
    hidden: Option<Entity>,
    shown: Option<Shown>,
    making: Making,
    /// The look asked for and since when.
    asked: Option<(Look, u64)>,
    /// Where the camera is on its way between two frames ([`Part::frame`]).
    camera: Option<(f32, f32)>,
    failed: Option<u64>,
    posed: bool,
}

impl Default for Stage {
    fn default() -> Self {
        Stage { set: Set::Closed, hidden: None, shown: None, making: Making::No, asked: None, camera: None, failed: None, posed: false }
    }
}

impl Stage {
    pub fn is_open(&self) -> bool {
        self.set != Set::Closed
    }

    /// The peds went with their world.
    pub fn world_gone(&mut self, g: &mut impl Game) {
        if self.is_open() {
            g.film(None);
        }
        *self = Stage::default();
    }

    /// The player gets their body and the camera back. Returns a creation still under way, for its
    /// ped to be deleted when it comes.
    pub fn close(&mut self, g: &mut impl Game) -> Option<u32> {
        if !self.is_open() {
            return None;
        }
        g.film(None);
        if let Some(s) = &self.shown {
            g.delete_ped(s.ped);
        }
        if let Some(me) = self.hidden {
            g.hide_body(me, false);
        }
        let late = match self.making {
            Making::Asked { ticket, .. } => Some(ticket),
            _ => None,
        };
        *self = Stage::default();
        late
    }

    /// Once a frame while the menu is open; `place` is where to stand (`None`: where the player is).
    /// `held`: exactly there, the player held from the start; otherwise they come down on the ground.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &mut impl Game, now: u64, me: Entity, place: Option<[f32; 4]>, held: bool, want: Option<&Look>, view: View) -> Seen {
        match self.set {
            Set::Closed => {
                if held {
                    g.hide_body(me, true);
                    self.hidden = Some(me);
                }
                self.set = match place {
                    Some(target) => Set::Going(Trip::to(target, now)),
                    None => Set::Landing { since: now, height: f32::NAN, still: now },
                };
            }
            Set::Going(mut trip) => {
                self.set = if trip.step(g, me, now).is_some() {
                    Set::Landing { since: now, height: f32::NAN, still: now }
                } else {
                    Set::Going(trip)
                };
            }
            Set::Landing { since, height, still } => {
                if let Some(at) = g.coords(me) {
                    let still = if (at[2] - height).abs() < 0.02 { still } else { now };
                    let stands = now.saturating_sub(still) >= STANDS_MS || now.saturating_sub(since) >= STANDS_AT_MOST_MS;
                    self.set = if stands {
                        g.hide_body(me, true);
                        self.hidden = Some(me);
                        Set::Open { at, heading: place.map_or_else(|| g.heading(me).unwrap_or(0.0), |p| p[3]) }
                    } else {
                        Set::Landing { since, height: at[2], still }
                    };
                }
            }
            Set::Open { at, heading } => {
                self.cast(g, now, at, heading, want);
                if let Some(s) = &mut self.shown {
                    g.set_heading(s.ped, heading + view.turn);
                    s.dresser.step(g, s.ped);
                    let look = *s.dresser.look();
                    g.shape(now, s.ped, &look.figure);
                    if s.looks.is_empty() {
                        s.looks = g.looks_of(s.ped);
                        s.look = g.look_of(s.ped).unwrap_or(look.preset);
                    }
                    let (far, high) = view.frame();
                    let c = self.camera.get_or_insert((far, high));
                    *c = (c.0 + (far - c.0) * 0.15, c.1 + (high - c.1) * 0.15);
                    self.posed = view == View::default() && (c.0 - far).abs() < 0.02 && (c.1 - high).abs() < 0.02;
                    g.film(Some(shot(at, heading, *c)));
                }
            }
        }
        self.seen()
    }

    fn seen(&self) -> Seen {
        let mut seen = Seen { failed: self.failed, busy: self.making != Making::No, posed: self.posed, ..Seen::default() };
        if let Some(s) = &self.shown {
            seen.ready = true;
            seen.busy |= !s.dresser.done();
            seen.on = *s.dresser.look();
            seen.model = seen.on.model;
            seen.look = s.look;
            seen.refused = s.dresser.refused().fold(0, |m, slot| m | 1 << slot);
        }
        seen
    }

    /// The wanted look on someone: the one there changes, or another is made and takes the place.
    fn cast(&mut self, g: &mut impl Game, now: u64, at: [f32; 3], heading: f32, want: Option<&Look>) {
        match self.making {
            Making::No => {}
            Making::Loading { look, since } => {
                match g.cast(now, &look, at, heading) {
                    Cast::Made { ticket, whole } => self.making = Making::Asked { look, ticket, whole },
                    Cast::Refused => self.fail(look.model, "the game would not make it"),
                    Cast::Wait if now.saturating_sub(since) >= CAST_WAIT_MS => self.fail(look.model, "the model did not load"),
                    Cast::Wait => {}
                }
            }
            Making::Asked { look, ticket, whole } => match g.poll_ped(ticket) {
                PedTask::Waiting => {}
                PedTask::Refused => self.fail(look.model, "the game refused it"),
                PedTask::Done(ped) => {
                    self.making = Making::No;
                    // The body with its own face: shown all the same, and said.
                    self.failed = (!whole).then_some(look.model);
                    g.make_passive(ped);
                    g.set_coords_no_offset(ped, at);
                    g.freeze(ped, true);
                    if let Some(old) = self.shown.take() {
                        g.delete_ped(old.ped);
                    }
                    self.shown = Some(Shown { ped, dresser: Dresser::new(look), looks: Vec::new(), look: 0 });
                }
            },
        }
        let Some(&want) = want else { return };
        match self.asked {
            Some((look, since)) if look == want => {
                // The first one at once; then only what is stayed on.
                if self.shown.is_some() && now.saturating_sub(since) < SETTLED_MS {
                    return;
                }
            }
            _ => {
                self.asked = Some((want, now));
                self.failed = None;
                if self.shown.is_some() {
                    return;
                }
            }
        }
        if self.making != Making::No || self.failed == Some(want.model) {
            return;
        }
        if let Some(s) = &mut self.shown
            && !s.dresser.broken()
        {
            let now_on = Look { preset: if s.dresser.look().preset == 0 { s.look } else { s.dresser.look().preset }, ..*s.dresser.look() };
            if now_on == want || *s.dresser.look() == want {
                return;
            }
            if !needs_new(&now_on, &want) {
                s.dresser.change(want);
                return;
            }
        }
        if !g.model_valid(want.model) {
            self.fail(want.model, "not a model of this game");
            return;
        }
        self.making = Making::Loading { look: want, since: now };
    }

    fn fail(&mut self, model: u64, why: &str) {
        self.making = Making::No;
        self.failed = Some(model);
        tracing::info!("online: person {model:#018x} cannot be shown: {why}");
    }
}

/// The camera in front of someone standing `at` and facing `heading` (radians), who is right of
/// the middle of the picture: the panel is on the left.
fn shot(at: [f32; 3], heading: f32, (far, high): (f32, f32)) -> Shot {
    let (sin, cos) = heading.sin_cos();
    let front = [-sin, cos];
    // Looking back at them: what is right in the picture is their left.
    let right = [-cos, -sin];
    let aside = ASIDE * (FOV.to_radians() * 0.5).tan() * (16.0 / 9.0) * far;
    Shot {
        pos: [at[0] + front[0] * far - right[0] * aside, at[1] + front[1] * far - right[1] * aside, at[2] + high],
        pitch: 0.0,
        yaw: heading.to_degrees() + 180.0,
        fov: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remotes::fake::FakeGame;
    use seventh_proto::look::{HAT, Worn};

    const PLACE: [f32; 4] = [100.0, 200.0, 30.0, 0.5];

    struct Run {
        g: FakeGame,
        s: Stage,
        now: u64,
        me: Entity,
    }

    impl Run {
        fn new() -> Run {
            let mut g = FakeGame::in_world();
            g.loaded_models.extend([5, 6]);
            let me = g.player.unwrap();
            Run { g, s: Stage::default(), now: 0, me }
        }

        fn frames(&mut self, n: u64, want: &Look) -> Seen {
            let mut seen = Seen::default();
            for _ in 0..n {
                self.now += 16;
                seen = self.s.step(&mut self.g, self.now, self.me, Some(PLACE), false, Some(want), View::default());
            }
            seen
        }
    }

    fn person(model: u64) -> Look {
        Look { model, ..Look::default() }
    }

    #[test]
    fn someone_is_shown_at_the_place_and_all_is_undone_at_the_end() {
        let mut r = Run::new();
        assert!(!r.frames(3, &person(5)).ready && r.g.created.is_empty(), "the player goes there first");
        let seen = r.frames(200, &person(5));
        assert!(seen.ready && !seen.busy && seen.model == 5);
        assert_eq!(r.g.hidden, vec![(r.me, true)]);
        let ped = r.g.created[0];
        assert_eq!(r.g.coords[&ped], [100.0, 200.0, 30.0]);
        let shot = r.g.shot.unwrap();
        // In front of them (heading 0.5) and looking at them.
        let to = [100.0 - shot.pos[0], 200.0 - shot.pos[1]];
        let look = [-shot.yaw.to_radians().sin(), shot.yaw.to_radians().cos()];
        assert!(to[0] * look[0] + to[1] * look[1] > 2.5, "{shot:?}");
        // They are right of the middle: the panel is on the left.
        assert!(to[0] * look[1] - to[1] * look[0] > 0.3);
        assert_eq!(r.s.close(&mut r.g), None);
        assert_eq!(r.g.hidden.last(), Some(&(r.me, false)));
        assert!(r.g.shot.is_none() && r.g.deleted == vec![ped] && !r.s.is_open());
    }

    #[test]
    fn the_camera_goes_from_the_face_to_all_of_them_and_never_into_them() {
        let half = |far: f32| far * (FOV.to_radians() * 0.5).tan();
        for part in [Part::Whole, Part::Face, Part::Torso, Part::Legs, Part::Feet] {
            let at = |zoom: f32| View { part, turn: 0.0, zoom }.frame();
            assert_eq!(at(0.0), part.frame());
            let steps: Vec<_> = (-8..=8).map(|n| at(n as f32 * 0.125)).collect();
            assert!(steps.windows(2).all(|w| w[0].0 < w[1].0 && (w[0].1 - w[1].1).abs() < 0.2), "{part:?} {steps:?}");
            assert!(steps[0].0 >= 0.5);
            // Furthest: head and feet, from any part.
            let (far, high) = steps[16];
            assert!(high + half(far) > HEAD && high - half(far) < -1.0, "{part:?}");
        }
        // Closer to all of them ends at the face, and the head is never cut.
        for n in 0..=8 {
            let (far, high) = View { zoom: n as f32 * -0.125, ..View::default() }.frame();
            assert!(high + half(far) > 0.8 && high <= Part::Face.frame().1, "{n}: {far} {high}");
        }
    }

    #[test]
    fn running_through_people_makes_only_the_one_stayed_on() {
        let mut r = Run::new();
        r.frames(200, &person(5));
        for i in 0..20 {
            r.frames(3, &person(if i % 2 == 0 { 7 } else { 6 }));
        }
        assert_eq!(r.g.created.len(), 1);
        let seen = r.frames(30, &person(6));
        assert_eq!((r.g.created.len(), seen.model), (2, 6));
        assert_eq!(r.g.deleted, vec![r.g.created[0]], "the one before goes when the new one is there");
        // A model that does not load leaves the last one there.
        let seen = r.frames(1_700, &person(8));
        assert_eq!((seen.failed, seen.model, seen.ready), (Some(8), 6, true));
        assert!(r.frames(30, &person(6)).failed.is_none());
        assert_eq!(r.g.created.len(), 2);
    }

    #[test]
    fn a_piece_goes_on_the_same_person_and_the_look_they_came_in_is_not_a_change() {
        let mut r = Run::new();
        r.g.preset = 0x77;
        r.g.wearable.insert(20, crate::clothes::joaat("", "hats"));
        r.frames(200, &person(5));
        let named = Look { preset: 0x77, ..person(5) };
        let seen = r.frames(60, &named);
        assert_eq!((r.g.created.len(), seen.look), (1, 0x77));
        let mut hat = named;
        hat.wear(HAT, Some(Worn { item: 20, variant: 0 }));
        let seen = r.frames(200, &hat);
        assert!(!seen.busy && seen.refused == 0);
        assert!(r.g.drawn[&r.g.created[0]].iter().any(|d| d.item == 20));
        let mut unknown = named;
        unknown.wear(HAT, Some(Worn { item: 21, variant: 0 }));
        assert_eq!(r.frames(100, &unknown).refused, 1 << HAT);
        assert_eq!(r.g.created.len(), 1);
        // Without the hat they came without: another one.
        r.frames(100, &named);
        assert_eq!(r.g.created.len(), 2);
    }
}
