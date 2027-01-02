//! `/maison`: an interior shown to one player alone, to see that the shapes work before there are
//! homes to enter. `/maison` again brings them back; `/maison autre`, inside, changes the plan
//! around them. To be removed with its few lines in `tick.rs` and `ui.rs`.

use std::sync::atomic::{AtomicU8, Ordering};

use seventh_house::Plan;
use seventh_house::plan::{Flight, Hole, Item, Light, Opening, Room, Stair, Storey, Wall};
use seventh_house::talk::VOID;

use super::scene::{Scene, State, entry};
use crate::natives::{Entity, Game};

const GO: u8 = 1;
const OTHER: u8 = 2;
static ASKED: AtomicU8 = AtomicU8::new(0);

pub(crate) fn ask() {
    ASKED.store(GO, Ordering::Relaxed);
}

pub(crate) fn ask_other() {
    ASKED.store(OTHER, Ordering::Relaxed);
}

fn say(text: String) {
    crate::shops::tell_player(&text);
}

/// Feet to the middle of a body.
const BODY_M: f32 = 1.0;
/// Held still that long once there: the title takes a moment to know the floor.
const HELD_MS: u64 = 1_500;
const RETRY_MS: u64 = 500;
const TRIES: u8 = 8;
const NEAR_M: f32 = 3.0;
/// Further than that from the interior, one is no longer in it: a death, a teleport.
const OUT_M: f32 = 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Step {
    #[default]
    Nowhere,
    Building,
    /// On the way in, held still.
    Entering { tries: u8, next: u64 },
    Settling { since: u64 },
    Inside,
}

#[derive(Default)]
pub struct Probe {
    step: Step,
    /// Where they stood.
    home: [f32; 4],
    plan: Plan,
    other: bool,
}

impl Probe {
    /// The player is in there, or on the way: the server is not told where they are, so that the
    /// place it keeps for them stays the one they left.
    pub fn away(&self) -> bool {
        !matches!(self.step, Step::Nowhere | Step::Building)
    }

    /// Nothing of it stands, nor is asked for.
    pub fn is_idle(&self) -> bool {
        self.step == Step::Nowhere && ASKED.load(Ordering::Relaxed) == 0
    }

    pub fn world_gone(&mut self, scene: &mut Option<Scene>) {
        self.step = Step::Nowhere;
        if let Some(s) = scene {
            s.clear();
        }
    }

    /// One frame in freeroam. `Some`: the player must be brought back there.
    /// `scene`: the only one, which the homes have while nobody is here.
    pub fn step(&mut self, scene: &mut Option<Scene>, g: &mut impl Game, now: u64, ped: Entity) -> Option<[f32; 4]> {
        self.run(scene, ASKED.swap(0, Ordering::Relaxed), g, now, ped)
    }

    fn run(&mut self, scene: &mut Option<Scene>, asked: u8, g: &mut impl Game, now: u64, ped: Entity) -> Option<[f32; 4]> {
        let mut back = false;
        match (asked, self.step) {
            (0, _) => {}
            (GO, Step::Nowhere) => self.start(scene, g, ped),
            (GO, Step::Building) => {
                tracing::info!("online: home: called off while it was built");
                say("Maison annulée.".into());
                self.stop(scene);
            }
            (GO, _) => back = true,
            (_, Step::Inside) => {
                self.other = !self.other;
                self.plan = plan(self.other);
                tracing::info!("online: home: the other plan is asked for, the player inside");
                if let Some(s) = scene {
                    s.show(&self.plan, VOID);
                }
            }
            _ => say("Entre d'abord avec /maison.".into()),
        }
        let state = match scene {
            Some(s) if self.step != Step::Nowhere => {
                s.tick(now, g);
                s.state()
            }
            _ => return None,
        };
        let (floor, facing) = entry(&self.plan, VOID);
        let spot = [floor[0], floor[1], floor[2] + BODY_M];
        let off = g.coords(ped).map(|p| (0..3).map(|a| (p[a] - spot[a]).powi(2)).sum::<f32>().sqrt());
        match self.step {
            Step::Nowhere => {}
            Step::Building => match state {
                State::Ready => {
                    tracing::info!("online: home: ready: the player goes in");
                    g.freeze(ped, true);
                    self.step = Step::Entering { tries: 0, next: now };
                }
                State::Failed(why) => {
                    say(format!("Maison impossible : {why}"));
                    self.stop(scene);
                }
                _ => {}
            },
            Step::Entering { tries, .. } if tries > 0 && off.is_some_and(|d| d <= NEAR_M) => {
                self.step = Step::Settling { since: now };
            }
            Step::Entering { tries, next } if now >= next => {
                if tries >= TRIES {
                    tracing::warn!("online: home: the player could not be put inside after {tries} tries");
                    say("Maison : impossible de t'y déplacer.".into());
                    back = true;
                } else {
                    g.set_coords_no_offset(ped, spot);
                    g.set_heading(ped, facing);
                    self.step = Step::Entering { tries: tries + 1, next: now + RETRY_MS };
                }
            }
            Step::Settling { since } if now.saturating_sub(since) >= HELD_MS => {
                if state == State::Ready {
                    g.freeze(ped, false);
                    tracing::info!("online: home: the player is let go on the floor");
                    say("Tu es dans la maison. /maison pour sortir, /maison autre pour changer le plan.".into());
                    self.step = Step::Inside;
                } else if now.saturating_sub(since) >= 10 * HELD_MS {
                    tracing::warn!("online: home: the walls did not stay ({state:?}): the player goes back");
                    say("Maison : les murs n'ont pas tenu.".into());
                    back = true;
                }
            }
            Step::Inside => {
                if off.is_some_and(|d| d > OUT_M) {
                    // Through the floor, most likely: the one thing this is there to find out.
                    let fell = g.coords(ped).is_some_and(|p| (p[0] - spot[0]).hypot(p[1] - spot[1]) < OUT_M);
                    tracing::warn!("online: home: the player is out of it: {}", if fell { "they fell through the floor" } else { "moved elsewhere" });
                    if fell {
                        say("Maison : tu es passé à travers le sol.".into());
                        back = true;
                    } else {
                        self.stop(scene);
                    }
                }
            }
            _ => {}
        }
        if !back {
            return None;
        }
        tracing::info!("online: home: the player goes back to where they stood");
        g.freeze(ped, false);
        self.stop(scene);
        Some(self.home)
    }

    fn start(&mut self, scene: &mut Option<Scene>, g: &mut impl Game, ped: Entity) {
        let Some(at) = g.coords(ped) else { return };
        if g.vehicle_of(ped).is_some() {
            return say("Descends d'abord de ton véhicule.".into());
        }
        self.home = [at[0], at[1], at[2], g.heading(ped).unwrap_or(0.0)];
        let built = scene.get_or_insert_with(Scene::new);
        if let Err(why) = built.supported() {
            return say(format!("Maison impossible : {why}"));
        }
        self.other = false;
        self.plan = plan(false);
        tracing::info!("online: home: /maison from {at:?}");
        say("La maison se construit...".into());
        built.show(&self.plan, VOID);
        self.step = Step::Building;
    }

    fn stop(&mut self, scene: &mut Option<Scene>) {
        self.step = Step::Nowhere;
        if let Some(s) = scene {
            s.clear();
        }
    }
}

/// The first plan with a wall and an arch across it, a slanted wall, a window, two lamps and three
/// of the game's objects (cash machines: the only keys of objects this tree is sure of). `other`:
/// the wall moved, other finishes, an object moved and one gone, and stairs along the east wall to
/// a second storey.
fn plan(other: bool) -> Plan {
    let mut p = Plan::default();
    let y = if other { 200 } else { 100 };
    let across = p.walls.len();
    let (left, right) = if other { (31, 9) } else { (12, 8) };
    p.rooms[0].floor = if other { 20 } else { 18 };
    p.rooms.push(Room { at: [0, 300], floor: 23, ceiling: 1, ..Default::default() });
    p.walls.push(Wall { a: [-400, y], b: [400, y], thick: 12, left, right, ..Default::default() });
    p.walls.push(Wall { a: [-400, -150], b: [-250, 0], thick: 10, left: 1, right: 1, ..Default::default() });
    p.openings.push(Opening { wall: across, kind: Hole::Arch, style: 0, at: 400, wide: 140, sill: 0, high: 220, ..Opening::default() });
    p.openings.push(Opening { wall: 1, kind: Hole::Window, style: 0, at: if other { 700 } else { 250 }, wide: 140, sill: 90, high: 120, ..Opening::default() });
    p.lights.push(Light { at: [0, 300, 240], colour: [160, 190, 255], power: 40, reach: 700 });
    let item = |model, at, turn| Item { model, at, turn };
    p.items = vec![
        item(0x12A9_C71E_F5A2_36F6, if other { [-340, -300, 0] } else { [250, -100, 0] }, 90),
        item(0xB04D_C47D_9F14_6A23, if other { [-200, 330, 0] } else { [200, 330, 0] }, 0),
    ];
    if !other {
        p.items.push(item(0xBE6C_72B3_0FB3_C7AD, [-300, 300, 0], 45));
        return p;
    }
    p.stairs = vec![Stair { at: [342, -79], turn: 0, flight: Flight::Straight, wide: 100, finish: 16, ladder: false }];
    let mut above = Plan { height: 260, ..Plan::default() };
    above.walls.iter_mut().for_each(|w| w.left = 8);
    above.walls.push(Wall { a: [-400, 280], b: [400, 280], thick: 12, left: 6, right: 8, ..Default::default() });
    above.openings = vec![
        Opening { wall: 4, kind: Hole::Arch, style: 0, at: 300, wide: 140, sill: 0, high: 210, ..Opening::default() },
        Opening { wall: 3, kind: Hole::Window, style: 1, at: 400, wide: 160, sill: 90, high: 120, ..Opening::default() },
    ];
    above.rooms = vec![Room { at: [0, 0], floor: 19, ceiling: 1, ..Default::default() }, Room { at: [0, 340], floor: 28, ceiling: 1, ..Default::default() }];
    above.lights = vec![Light { at: [0, 0, 230], colour: [255, 226, 190], power: 50, reach: 900 }];
    above.items = vec![item(0xBE6C_72B3_0FB3_C7AD, [-200, -200, 0], 45)];
    p.above = vec![Storey::from(above)];
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::house::scene::tests::fake;
    use crate::remotes::fake::FakeGame;

    fn frames(p: &mut Probe, s: &mut Option<Scene>, g: &mut FakeGame, now: &mut u64, n: usize) -> Option<[f32; 4]> {
        (0..n).find_map(|_| {
            *now += 16;
            let ped = g.player.unwrap();
            p.run(s, 0, g, *now, ped)
        })
    }

    /// Frames until the player is inside and what was asked for stands.
    fn settle(p: &mut Probe, s: &mut Option<Scene>, g: &mut FakeGame, now: &mut u64) {
        let start = std::time::Instant::now();
        while p.step != Step::Inside || s.as_ref().is_some_and(|s| s.state() != State::Ready) {
            assert_eq!(frames(p, s, g, now, 1), None);
            assert!(start.elapsed().as_secs() < 60, "{:?}", p.step);
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
    }

    #[test]
    fn one_goes_in_changes_the_plan_and_comes_back_where_they_stood() {
        let mut g = FakeGame::in_world();
        let ped = g.player.unwrap();
        let (mut p, mut s) = (Probe::default(), Some(fake().0));
        let mut now = 1_000;
        assert_eq!(p.run(&mut s, GO, &mut g, now, ped), None);
        assert!(!p.away());
        settle(&mut p, &mut s, &mut g, &mut now);
        assert!(p.away() && g.coords[&ped][0] > 21_000.0);
        assert_eq!(p.run(&mut s, OTHER, &mut g, now, ped), None);
        settle(&mut p, &mut s, &mut g, &mut now);
        assert_eq!(p.run(&mut s, GO, &mut g, now, ped), Some([0.0, 0.0, 10.0, 0.0]));
        assert!(!p.away());
        for _ in 0..200 {
            now += 16;
            s.as_mut().unwrap().tick(now, &mut g);
        }
        assert_eq!(g.existing.len(), 1, "nothing left but the player");
    }

    #[test]
    fn one_who_falls_through_is_brought_back() {
        let mut g = FakeGame::in_world();
        let ped = g.player.unwrap();
        let (mut p, mut s) = (Probe::default(), Some(fake().0));
        let mut now = 1_000;
        p.run(&mut s, GO, &mut g, now, ped);
        settle(&mut p, &mut s, &mut g, &mut now);
        g.coords.get_mut(&ped).unwrap()[2] = 100.0;
        assert_eq!(frames(&mut p, &mut s, &mut g, &mut now, 1), Some([0.0, 0.0, 10.0, 0.0]));
    }

    #[test]
    fn without_a_title_nobody_moves() {
        let mut g = FakeGame::in_world();
        let ped = g.player.unwrap();
        let (mut p, mut s) = (Probe::default(), None);
        assert_eq!(p.run(&mut s, GO, &mut g, 0, ped), None);
        assert_eq!((p.step, g.coords[&ped]), (Step::Nowhere, [0.0, 0.0, 10.0]));
    }

    #[test]
    fn both_plans_are_within_the_rules_and_differ() {
        for other in [false, true] {
            plan(other).check().unwrap();
        }
        assert_eq!((plan(false).storeys(), plan(true).storeys()), (1, 2));
    }
}
