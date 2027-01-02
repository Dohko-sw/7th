use super::hand::Grip;
use super::*;
use crate::page::{Chosen, Cut, Set};
use crate::uses::{LOOKS, USES};
use crate::hollow::Layer;
use crate::plan::{FINISHES, Hole, Wall};

const SOFA: &str = "prop_am_sofa_02a_3s";
const DOOR: Tool = Tool::Opening { hole: Hole::Door, style: 0, wide: 90, high: 210, sill: 0, leaf: None, frame: None };
const WINDOW: Tool = Tool::Opening { hole: Hole::Window, style: 0, wide: 120, high: 120, sill: 90, leaf: None, frame: None };

/// What one does without thinking, in any order: no error of ours, whatever was chosen or in hand.
#[test]
fn going_from_storey_to_storey_with_something_chosen_or_in_hand_never_fails() {
    for (n, of) in crate::ready::MODELS.iter().enumerate() {
        let mut e = Editor::ready(of);
        for m in e.unknown() {
            e.learn(m, Size { min: [-40, -40, 0], max: [40, 40, 90] });
        }
        let mut seed = 77 + n as u64;
        let mut any = |m: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % m
        };
        let mut ups = 0;
        for _ in 0..1_500 {
            let tools = [Tool::Select, Tool::Wall, DOOR, WINDOW, Tool::Stair { flight: crate::plan::Flight::Straight, wide: 100, ladder: false }, LADDER];
            match any(16) {
                0..=4 => e.command(Do::Storey { to: any(4) }),
                5 => e.command(Do::Tool { tool: tools[any(tools.len())] }),
                6 => e.command(Do::Under { on: any(2) == 0 }),
                7 => e.command(Do::Undo),
                8 => e.command(Do::Redo),
                9 => e.command(Do::Delete),
                10 => e.command(Do::Duplicate),
                11 => e.command(Do::StoreyAdd),
                // It tries many places: not too often.
                12 if ups < 6 && any(4) == 0 => {
                    ups += 1;
                    e.command(Do::Up { ladder: any(2) == 0, mezzanine: any(2) == 0 });
                }
                13 => e.command(Do::Set { set: Set::Flight { flight: crate::plan::Flight::Quarter, ladder: any(2) == 0 }, live: any(2) == 0 }),
                _ => {}
            }
            // Whatever a storey has is chosen in turn.
            let p = e.in_hand().is_none().then(|| e.plan().storey(e.storey())).flatten();
            if let Some(p) = p {
                let all = [
                    (p.stairs.len(), Thing::Stair(any(p.stairs.len().max(1)))),
                    (p.items.len(), Thing::Item(any(p.items.len().max(1)))),
                    (p.lights.len(), Thing::Light(any(p.lights.len().max(1)))),
                    (p.stashes.len(), Thing::Stash(any(p.stashes.len().max(1)))),
                    (p.openings.len(), Thing::Opening(any(p.openings.len().max(1)))),
                ];
                let (has, thing) = all[any(all.len())];
                e.chosen = if has > 0 { Some(thing) } else { None };
            }
            if any(2) == 0 {
                e.command(Do::Storey { to: any(4) });
            }
            e.step(0.016, &[], Mods::default());
            let (x, y) = (any(1_000) as f32 / 1_000.0, any(1_000) as f32 / 1_000.0);
            let ray = Some(e.camera.ray(x, y, 1.7));
            e.pointer(Pointer { ray, at: [x * 1.7, y], left: any(3) == 0, ..Pointer::default() });
            let _ = (e.overlay(), e.view());
        }
    }
}

#[test]
fn stairs_chosen_do_not_stay_chosen_on_another_storey_and_a_mended_editor_keeps_the_drawing() {
    let of = crate::ready::MODELS.iter().find(|m| Editor::ready(m).plan().storeys() > 1).unwrap();
    let mut e = Editor::new(Editor::ready(of).plan().clone());
    e.chosen = Some(Thing::Stair(0));
    e.command(Do::Storey { to: e.plan().storeys() - 1 });
    assert_eq!(e.chosen, None);
    e.pointer(Pointer { ray: Some(e.camera.ray(0.5, 0.5, 1.7)), at: [0.85, 0.5], left: true, ..Pointer::default() });
    let same = e.mended();
    assert_eq!((same.plan(), same.storey(), same.chosen), (e.plan(), e.storey(), None));
    assert!(same.rev() != e.rev());
}

/// Someone with a pointer, looking from above.
struct Player {
    e: Editor,
    mods: Mods,
}

impl Player {
    fn on(plan: Plan) -> Player {
        let mut e = Editor::new(plan);
        e.camera.from_top(true);
        e.camera.arrive();
        e.command(Do::Walls { walls: Walls::Up });
        e.command(Do::Grid { step: 50 });
        Player { e, mods: Mods::default() }
    }

    /// On the square, its door aside.
    fn new() -> Player {
        let mut plan = Plan::default();
        plan.openings[0].at = 100;
        Player::on(plan)
    }

    fn point(&mut self, q: [f64; 3], left: bool) {
        let eye = self.e.camera.eye();
        let d = [0, 1, 2].map(|i| q[i] - eye[i]);
        let l = d.iter().map(|c| c * c).sum::<f64>().sqrt();
        let (x, y) = self.e.camera.place(q, 1.0).unwrap_or_default();
        let ray = Some(Ray { from: eye, way: d.map(|c| c / l) });
        self.e.pointer(Pointer { ray, at: [x, y], left, mods: self.mods, ..Pointer::default() });
    }

    fn click(&mut self, q: [f64; 3]) {
        self.point(q, false);
        self.point(q, true);
        self.point(q, false);
    }

    /// Pressed at one point, let go at another, seen in between.
    fn drag_seeing(&mut self, a: [f64; 3], b: [f64; 3], see: impl Fn(&Editor)) {
        self.point(a, false);
        self.point(a, true);
        for i in 1..=4 {
            let k = i as f64 / 4.0;
            self.point([0, 1, 2].map(|j| a[j] + (b[j] - a[j]) * k), true);
        }
        see(&self.e);
        self.point(b, false);
    }

    fn drag(&mut self, a: [f64; 3], b: [f64; 3]) {
        self.drag_seeing(a, b, |_| ());
    }

    fn floor(&mut self, a: [i32; 2], b: [i32; 2]) {
        self.drag([a[0] as f64, a[1] as f64, 0.0], [b[0] as f64, b[1] as f64, 0.0]);
    }

    fn tool(&mut self, tool: Tool) {
        self.e.command(Do::Tool { tool });
    }

    fn wall(&mut self, a: [i32; 2], b: [i32; 2]) {
        self.tool(Tool::Wall);
        self.floor(a, b);
        assert_eq!(self.e.refused, None, "{a:?} {b:?}");
        self.tool(Tool::Select);
    }

    /// Takes the arrow of what is selected that points this way, by so much.
    fn pull(&mut self, way: [f64; 2], by: f64) {
        let h = self.e.handles().into_iter().find(|h| matches!(h.grip, Grip::Pull(_)) && geo::dot(h.way, way) > 0.99).expect("an arrow that way");
        let q = [h.at[0] + h.way[0] * h.size * 0.5, h.at[1] + h.way[1] * h.size * 0.5, h.at[2]];
        self.drag(q, [q[0] + way[0] * by, q[1] + way[1] * by, q[2]]);
    }

    fn areas(&self) -> Vec<i64> {
        let mut a: Vec<i64> = self.e.closed.iter().map(|c| c.area.round() as i64).collect();
        a.sort_unstable();
        a
    }

    fn plan(&self) -> &Plan {
        self.e.plan()
    }

    fn choose_wall(&mut self, q: [i32; 2]) {
        self.tool(Tool::Select);
        self.e.chosen = None;
        self.click([q[0] as f64, q[1] as f64, 280.0]);
        assert!(matches!(self.e.chosen, Some(Thing::Wall { .. })), "{:?}", self.e.chosen);
    }
}

fn item(name: &str) -> Tool {
    Tool::Item { model: crate::catalogue::key(name) }
}

#[test]
fn an_arrow_of_the_square_makes_it_larger_and_the_plan_changes_when_it_is_let_go() {
    let mut p = Player::new();
    assert_eq!(p.e.handles().iter().filter(|h| matches!(h.grip, Grip::Pull(_))).count(), 4, "the square is selected at first");
    let (rev, before) = (p.e.rev(), p.plan().clone());
    let h = p.e.handles().into_iter().find(|h| h.way[1] > 0.9 && matches!(h.grip, Grip::Pull(_))).unwrap();
    let q = [h.at[0], h.at[1] + h.size * 0.5, h.at[2]];
    p.drag_seeing(q, [q[0], q[1] + 210.0, q[2]], |e| {
        assert_eq!((e.rev(), e.plan()), (rev, &before), "not while it is dragged");
        assert!(e.overlay().lines.len() > 50 && e.view().measure == Some("2,00 m".into()), "{:?}", e.view().measure);
    });
    assert_eq!(p.areas(), [800 * 1_000]);
    assert_eq!((p.e.rev(), p.plan().walls.len(), p.plan().openings[0].at), (rev + 1, 4, 100));
    assert!(p.e.is_dirty() && matches!(p.e.chosen, Some(Thing::Room(0))), "still selected, to pull again");
    p.pull([0.0, 1.0], -400.0);
    assert_eq!(p.areas(), [800 * 600]);
    p.pull([1.0, 0.0], -5_000.0);
    assert!(p.areas()[0] > 0 && p.plan().check().is_ok(), "it stops before the other side: {:?}", p.areas());
    p.e.kept(before.clone());
    assert!(p.e.is_dirty(), "what was done while it was sent is still to be saved");
    p.e.command(Do::Undo);
    p.e.command(Do::Undo);
    p.e.command(Do::Undo);
    assert_eq!(p.plan(), &before);
    assert!(!p.e.is_dirty() && !p.e.view().undo && p.e.view().redo);
}

#[test]
fn half_a_side_pulled_makes_an_l_and_two_make_a_u() {
    let mut p = Player::new();
    p.wall([0, -400], [0, 400]);
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![320_000; 2], 7));
    p.choose_wall([-200, 400]);
    p.pull([0.0, 1.0], 300.0);
    assert_eq!(p.areas(), [320_000, 440_000]);
    // The wall between them goes: one room, an L.
    p.choose_wall([0, 0]);
    p.e.key(0x2E, Mods::default());
    assert_eq!(p.areas(), [760_000]);
    assert_eq!(p.plan().walls.len(), 6, "{:?}", p.plan().walls);
    assert_eq!(p.plan().rooms.len(), 1);
    // Three thirds, the outer ones pulled: a U.
    let mut p = Player::new();
    p.wall([-150, -400], [-150, 400]);
    p.wall([150, -400], [150, 400]);
    for x in [-300, 300] {
        p.choose_wall([x, 400]);
        p.pull([0.0, 1.0], 200.0);
    }
    for x in [-150, 150] {
        p.choose_wall([x, 0]);
        p.e.command(Do::Delete);
    }
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![640_000 + 2 * 250 * 200], 8));
    // And flat again.
    p.choose_wall([-300, 600]);
    p.pull([0.0, 1.0], -200.0);
    p.choose_wall([300, 600]);
    p.pull([0.0, 1.0], -200.0);
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![640_000], 4), "{:?}", p.plan().walls);
}

#[test]
fn rooms_drawn_share_their_walls_and_one_drawn_inside_is_a_room_of_its_own() {
    let mut p = Player::new();
    let first = p.plan().clone();
    p.tool(Tool::Room { is: Use::Other });
    p.floor([400, -200], [700, 200]);
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![120_000, 640_000], 9), "the wall between is one, cut in three on its side");
    p.floor([-200, -100], [100, 200]);
    assert_eq!(p.areas(), [90_000, 120_000, 550_000]);
    assert_eq!(p.plan().rooms.len(), 3);
    // Across the first: four walls crossed.
    p.floor([-500, 250], [-300, 350]);
    assert_eq!(p.areas().iter().sum::<i64>(), 640_000 + 120_000 + 10_000);
    // Undone and done again, one step each.
    let after = p.plan().clone();
    for _ in 0..3 {
        p.e.command(Do::Undo);
    }
    assert_eq!(p.plan(), &first);
    for _ in 0..3 {
        p.e.command(Do::Redo);
    }
    assert_eq!(p.plan(), &after);
}

#[test]
fn a_wall_that_ends_on_another_cuts_it_and_two_that_cross_make_four() {
    let mut p = Player::new();
    p.wall([-400, 0], [400, 0]);
    p.wall([0, -200], [0, 200]);
    let ends = |w: &Wall, q: [i32; 2]| w.a == q || w.b == q;
    assert_eq!(p.plan().walls.iter().filter(|w| ends(w, [0, 0])).count(), 4);
    assert_eq!(p.areas(), [320_000, 320_000], "walls that end in a room do not close one");
    // Drawn on what is there: nothing new.
    let n = p.plan().walls.len();
    p.wall([-400, 0], [400, 0]);
    assert_eq!(p.plan().walls.len(), n);
    // A door on the way: it stays, the wall does not come.
    p.tool(Tool::Wall);
    p.floor([-300, -400], [-300, -200]);
    assert_eq!(p.plan().walls.len(), n);
    p.tool(Tool::Wall);
    p.floor([10, -300], [15, -302]);
    assert_eq!(p.plan().walls.len(), n, "a hair's length is not a wall");
}

#[test]
fn a_side_pulled_on_another_room_becomes_the_wall_between() {
    let mut p = Player::new();
    p.tool(Tool::Room { is: Use::Other });
    p.floor([600, -400], [900, 400]);
    p.tool(Tool::Select);
    p.click([100.0, 100.0, 0.0]);
    p.pull([1.0, 0.0], 190.0);
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![240_000, 800_000], 7), "{:?}", p.plan().walls);
    p.pull([1.0, 0.0], -200.0);
    assert_eq!(p.areas(), [400_000 - 40_000 + 40_000, 640_000], "now it is one wall: both rooms follow");
}

#[test]
fn what_stands_against_a_wall_goes_with_it_and_what_is_in_the_way_is_pushed() {
    let mut p = Player::new();
    p.tool(item(SOFA));
    p.click([0.0, 340.0, 0.0]);
    let sofa = p.plan().items[0];
    assert_eq!((sofa.turn, sofa.at), (0, [0, 346, 0]), "its back to the north wall, flush");
    p.tool(item("prop_am_table_coffee_01a"));
    p.click([0.0, 100.0, 0.0]);
    p.tool(Tool::Select);
    p.click([-200.0, -100.0, 0.0]);
    p.pull([0.0, 1.0], 200.0);
    assert_eq!((p.plan().items[0].at, p.plan().items[1].at), ([0, 546, 0], [0, 100, 0]));
    p.click([-200.0, -100.0, 0.0]);
    p.pull([0.0, 1.0], -500.0);
    let (sofa, table) = (p.plan().items[0].at, p.plan().items[1].at);
    assert_eq!(sofa[1], 46);
    assert!(table[1] <= 60, "{table:?}");
    // Against the other walls it turns its back to them, and never goes in.
    for (q, turn) in [([-395, -100], 90), ([395, -100], -90), ([200, -395], 180)] {
        p.tool(item(SOFA));
        p.click([q[0] as f64, q[1] as f64, 0.0]);
        let i = *p.plan().items.last().unwrap();
        assert_eq!(i.turn, turn);
        let b = p.e.sizes.body(&i);
        assert!(b.corners().iter().all(|c| c[0].abs() <= 393.0 && c[1] >= -393.0), "{:?}", b.corners());
    }
}

#[test]
fn an_opening_stays_in_its_wall_beside_the_others() {
    let mut p = Player::new();
    p.tool(WINDOW);
    p.click([395.0, -390.0, 100.0]);
    let w = *p.plan().openings.last().unwrap();
    assert_eq!((w.wall, w.kind, w.sill), (1, Hole::Window, 90));
    assert!(w.at >= 60, "{w:?}");
    p.tool(DOOR);
    p.click([-300.0, -392.5, 150.0]);
    let (a, b) = (p.plan().openings[0], *p.plan().openings.last().unwrap());
    assert!(b.wall == 0 && (a.at - b.at).abs() * 2 >= a.wide + b.wide, "beside the first door: {b:?}");
    // Along its wall and on to another, in one step.
    p.tool(Tool::Select);
    let rev = p.e.rev();
    p.drag([392.5, -330.0, 150.0], [392.5, 200.0, 150.0]);
    assert_eq!((p.plan().openings[1].at, p.e.rev()), (600, rev + 1));
    // A wall full of doors takes no more.
    p.mods.shift = true;
    p.tool(DOOR);
    for i in 0..30 {
        p.click([-400.0, -390.0 + 26.0 * i as f64, 280.0]);
    }
    assert!(p.plan().openings.iter().filter(|o| o.wall == 3).count() <= 8);
    assert!(p.e.view().refused.is_some() && p.plan().check().is_ok());
    // A wall too short for its door does not get shorter.
    p.mods.shift = false;
    p.tool(Tool::Select);
    p.click([100.0, 100.0, 0.0]);
    p.pull([0.0, 1.0], -700.0);
    assert!(p.areas()[0] >= 640_000 - 800 * 50, "{:?}", p.areas());
}

/// The finish of the wall seen from the room at `q`, looking that way.
fn colour(p: &Player, q: P, way: P) -> Vec<u8> {
    let c = &p.e.closed[p.e.scene().room(q).unwrap()];
    let looks = |w: &Wall, l: bool| geo::dot(place::inward(w, l), way) < -0.9;
    c.sides.iter().filter(|s| looks(&p.plan().walls[s.0], s.1)).map(|s| if s.1 { p.plan().walls[s.0].left } else { p.plan().walls[s.0].right }).collect()
}

#[test]
fn a_wall_another_room_cuts_from_behind_is_painted_from_corner_to_corner() {
    let mut p = Player::new();
    // Two rooms behind the north wall, which is then of three pieces.
    p.tool(Tool::Room { is: Use::Other });
    p.floor([-400, 400], [-100, 700]);
    p.floor([200, 400], [400, 700]);
    let (inside, behind) = ([0.0, 0.0], [-250.0, 550.0]);
    assert_eq!(colour(&p, inside, [0.0, 1.0]).len(), 3);
    p.tool(Tool::Paint { on: Face::Wall, finish: 7, turn: 0 });
    let wall = p.plan().walls.iter().position(|w| w.a[1] == 400 && w.b[1] == 400 && (w.a[0] + w.b[0]).abs() < 200).unwrap();
    let left = place::inward(&p.plan().walls[wall], true)[1] < 0.0;
    assert_eq!(p.e.coat(Thing::Wall { wall, left }).len(), 3);
    let steps = p.e.undo.len();
    p.click([0.0, 392.0, 100.0]);
    assert_eq!((colour(&p, inside, [0.0, 1.0]), p.e.undo.len()), (vec![7; 3], steps + 1));
    assert!([[1.0, 0.0], [-1.0, 0.0], [0.0, -1.0]].iter().all(|w| colour(&p, inside, *w).iter().all(|f| *f == 0)), "that wall alone");
    assert_eq!(colour(&p, behind, [0.0, -1.0]), [0], "and that side alone");
    // Cut by hand it is two walls, each with its colour.
    p.tool(Tool::Cut);
    p.click([390.0, 0.0, 100.0]);
    assert_eq!(colour(&p, inside, [1.0, 0.0]).len(), 2);
    p.tool(Tool::Paint { on: Face::Wall, finish: 9, turn: 0 });
    p.click([392.0, 200.0, 100.0]);
    let mut two = colour(&p, inside, [1.0, 0.0]);
    two.sort_unstable();
    assert_eq!(two, [0, 9]);
    // The whole room at once, and the pot is taken up again as it was.
    p.tool(Tool::Paint { on: Face::Walls, finish: 11, turn: 0 });
    p.click([392.0, 200.0, 100.0]);
    let all = |p: &Player| [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].iter().flat_map(|w| colour(p, inside, *w)).collect::<Vec<_>>();
    assert!(all(&p).iter().all(|f| *f == 11), "{:?}", all(&p));
    p.tool(Tool::Select);
    p.e.key(b'P', Mods::default());
    assert_eq!(p.e.tool, Tool::Paint { on: Face::Walls, finish: 11, turn: 0 });
}

#[test]
fn a_room_is_drawn_for_a_use_named_dressed_and_found_again() {
    let mut p = Player::new();
    p.tool(Tool::Room { is: Use::Bedroom });
    p.floor([400, -400], [800, 0]);
    let bed = |p: &Player| p.e.scene().room([600.0, -200.0]).unwrap();
    let room = p.plan().rooms[bed(&p)];
    let look = LOOKS[crate::uses::about(Use::Bedroom).look];
    assert_eq!((room.is, room.floor, room.ceiling), (Use::Bedroom, look.floor, look.ceiling));
    let says = p.e.view().rooms;
    assert_eq!(says.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().len(), 2);
    assert_eq!((says[bed(&p)].walls, says[1 - bed(&p)].is), (Some(look.walls), Use::Other), "the one that was there is as it was");
    // A click says what the one that is there is for, and changes nothing else.
    p.tool(Tool::Room { is: Use::Living });
    let before = p.plan().walls.clone();
    p.click([0.0, 0.0, 0.0]);
    let living = p.e.scene().room([0.0, 0.0]).unwrap();
    assert_eq!((p.plan().rooms[living].is, &p.plan().walls), (Use::Living, &before));
    // From the list, with its looks; it is the one selected.
    p.e.command(Do::Room { room: living });
    assert_eq!((p.e.tool, p.e.chosen), (Tool::Select, Some(Thing::Room(living))));
    p.e.command(Do::Set { set: Set::Look { look: 2 }, live: false });
    p.e.command(Do::Set { set: Set::Use { is: Use::Bedroom }, live: false });
    let Some(Chosen::Room { room: at, says }) = p.e.view().chosen else { panic!() };
    assert_eq!((at, says.floor, says.ceiling, says.walls), (living, LOOKS[2].floor, LOOKS[2].ceiling, Some(LOOKS[2].walls)));
    let mut names: Vec<_> = p.e.view().rooms.into_iter().map(|r| r.name).collect();
    names.sort();
    assert_eq!(names, ["Chambre 1", "Chambre 2"]);
    p.e.command(Do::Set { set: Set::Look { look: 99 }, live: false });
    assert!(p.e.refused.is_some());
    p.e.command(Do::Room { room: 99 });
    // Pulled and moved, it is still that; kept and read, too.
    p.click([0.0, 0.0, 0.0]);
    p.pull([0.0, 1.0], 100.0);
    assert!(p.plan().rooms.iter().all(|r| r.is == Use::Bedroom));
    let kept = Plan::read(&serde_json::to_vec(p.e.plan()).unwrap()).unwrap();
    assert_eq!(&kept, p.e.plan());
}

#[test]
fn a_brush_paints_a_side_a_room_a_floor_and_one_stroke_is_one_step() {
    let mut p = Player::new();
    p.wall([0, -400], [0, 400]);
    p.tool(Tool::Paint { on: Face::Walls, finish: 7, turn: 0 });
    let steps = p.e.undo.len();
    p.drag([-200.0, 0.0, 0.0], [200.0, 0.0, 0.0]);
    let sides: Vec<u8> = p.e.closed.iter().flat_map(|c| &c.sides).map(|&(i, l)| if l { p.plan().walls[i].left } else { p.plan().walls[i].right }).collect();
    assert!(sides.iter().all(|f| *f == 7) && p.e.undo.len() == steps + 1);
    assert_eq!(p.plan().walls.iter().filter(|w| w.left == 0 || w.right == 0).count(), 6, "outside is not painted");
    p.tool(Tool::Paint { on: Face::Floor, finish: 9, turn: 0 });
    p.click([-200.0, 0.0, 0.0]);
    p.tool(Tool::Paint { on: Face::Ceiling, finish: 200, turn: 0 });
    p.e.camera.arrive();
    let up = p.plan().height as f64;
    p.click([-200.0, 0.0, up]);
    let room = p.e.scene().room([-200.0, 0.0]).unwrap();
    assert_eq!((p.plan().rooms[room].floor, p.plan().rooms[room].ceiling, p.plan().rooms[1 - room].floor), (9, FINISHES - 1, graph::BARE_FLOOR));
    // The eyedropper takes it up, here the ceiling's, and the floor's from over it.
    p.tool(Tool::Pick);
    p.click([-200.0, 0.0, up]);
    assert_eq!(p.e.tool, Tool::Paint { on: Face::Ceiling, finish: FINISHES - 1, turn: 0 });
    p.e.command(Do::Under { on: false });
    p.e.camera.arrive();
    p.tool(Tool::Pick);
    p.click([-200.0, 0.0, 0.0]);
    assert_eq!(p.e.tool, Tool::Paint { on: Face::Floor, finish: 9, turn: 0 });
    // A room cut in two keeps its floor on both sides.
    p.wall([-400, 0], [0, 0]);
    assert_eq!(p.plan().rooms.iter().filter(|r| r.floor == 9).count(), 2);
}

#[test]
fn an_object_is_moved_turned_raised_copied_and_taken_away() {
    let mut p = Player::new();
    p.tool(item("prop_am_table_dining_01b"));
    p.drag([0.0, 0.0, 0.0], [100.0, 0.0, 0.0]);
    assert_eq!((p.plan().items[0].at, p.plan().items[0].turn), ([0, 0, 0], 90), "the pointer turns it before it is let go");
    assert!(matches!(p.e.view().chosen, Some(Chosen::Item { turn: 90, lift: 0, .. })));
    p.e.key(b'R', Mods::default());
    p.e.key(b'R', Mods { shift: true, ..Mods::default() });
    p.e.key(b'R', Mods::default());
    assert_eq!(p.plan().items[0].turn, 105);
    // Something small goes on it.
    p.tool(item("prop_am_vase_08a"));
    p.click([10.0, 60.0, 75.0]);
    assert_eq!(p.plan().items[1].at, [10, 60, 75]);
    p.drag([10.0, 60.0, 100.0], [250.0, 250.0, 0.0]);
    assert_eq!(p.plan().items[1].at[2], 0, "and off it");
    p.e.command(Do::Set { set: Set::Lift { to: 120 }, live: true });
    assert_eq!(p.plan().items[1].at[2], 0, "a slide still held");
    p.e.command(Do::Set { set: Set::Lift { to: 130 }, live: false });
    assert_eq!(p.plan().items[1].at[2], 130);
    p.e.key(b'D', Mods { ctrl: true, ..Mods::default() });
    p.click([-250.0, -250.0, 0.0]);
    assert_eq!((p.plan().items.len(), p.plan().items[2].model), (3, p.plan().items[1].model));
    p.e.command(Do::Delete);
    assert_eq!(p.plan().items.len(), 2);
    // Outside of the rooms nothing is put.
    p.tool(item(SOFA));
    p.click([900.0, 0.0, 0.0]);
    assert_eq!((p.plan().items.len(), p.e.view().refused), (2, Some("hors des pièces".into())));
}

#[test]
fn a_lamp_brings_its_light_that_follows_it() {
    let mut p = Player::new();
    p.tool(item("prop_am_light_chandelier_01a"));
    p.click([200.0, 200.0, 0.0]);
    assert_eq!((p.plan().items[0].at, p.plan().lights.len()), ([200, 200, 280], 2));
    assert_eq!(p.plan().lights[1].at[..2], [200, 200]);
    p.e.command(Do::Set { set: Set::Height { to: 350 }, live: false });
    assert_eq!((p.plan().height, p.plan().items[0].at[2], p.plan().lights[0].at[2]), (350, 350, 320));
    p.tool(item("prop_am_walllight_02a"));
    p.click([-392.5, 100.0, 200.0]);
    let (lamp, light) = (p.plan().items[1], p.plan().lights[2]);
    assert_eq!((lamp.at, lamp.turn), ([-393, 100, 200], 90), "hung on the wall, out of it");
    assert!(light.at[0] > lamp.at[0]);
    p.e.command(Do::Delete);
    assert_eq!((p.plan().items.len(), p.plan().lights.len()), (1, 2));
    p.e.command(Do::Set { set: Set::Height { to: 200 }, live: false });
    assert_eq!(p.plan().height, 350, "too low: refused");
}

#[test]
fn a_room_moves_with_what_is_in_it_and_leaves_the_shared_wall() {
    let mut p = Player::new();
    p.tool(Tool::Room { is: Use::Other });
    p.floor([400, -400], [700, 400]);
    p.tool(item(SOFA));
    p.click([550.0, 0.0, 0.0]);
    let sofa = p.plan().items[0].at;
    p.tool(Tool::Stash);
    p.click([600.0, -300.0, 0.0]);
    p.tool(Tool::Select);
    p.click([550.0, 250.0, 0.0]);
    let h = p.e.handles().into_iter().find(|h| matches!(h.grip, Grip::MoveRoom(_))).unwrap();
    p.drag(h.at, [h.at[0] + 200.0, h.at[1] + 100.0, h.at[2]]);
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![240_000, 640_000], 8), "{:?}", p.plan().walls);
    assert_eq!(p.plan().items[0].at, [sofa[0] + 200, sofa[1] + 100, 0]);
    assert_eq!(p.plan().stashes[0].at, [800, -200]);
    assert_eq!(p.e.chosen, p.e.scene().room([750.0, 100.0]).map(Thing::Room));
    // Over the other one: it cannot, and stays.
    let before = p.plan().clone();
    let h = p.e.handles().into_iter().find(|h| matches!(h.grip, Grip::MoveRoom(_))).unwrap();
    p.drag(h.at, [h.at[0] - 500.0, h.at[1], h.at[2]]);
    assert_eq!(p.plan(), &before);
    // Taken away with what is in it.
    p.e.chosen = p.e.scene().room([750.0, 100.0]).map(Thing::Room);
    p.e.command(Do::Delete);
    assert_eq!((p.areas(), p.plan().items.len(), p.plan().stashes.len()), (vec![640_000], 0, 0));
}

#[test]
fn a_storage_point_is_placed_moved_copied_undone_and_goes_with_its_room() {
    let mut p = Player::new();
    p.tool(Tool::Stash);
    p.click([120.0, 90.0, 0.0]);
    assert_eq!((p.plan().stashes[0].at, p.e.chosen, p.e.tool), ([100, 100], Some(Thing::Stash(0)), Tool::Select), "on the grid");
    assert_eq!(p.e.view().chosen, Some(Chosen::Stash));
    assert!(p.e.overlay().labels.iter().any(|l| l.text == "Stockage"));
    p.drag([100.0, 100.0, 5.0], [-200.0, 0.0, 5.0]);
    assert_eq!(p.plan().stashes[0].at, [-200, 0]);
    // Out of the walls it cannot be.
    p.drag([-200.0, 0.0, 5.0], [900.0, 0.0, 5.0]);
    assert_eq!((p.plan().stashes[0].at, p.e.refused.is_some()), ([-200, 0], true));
    p.e.command(Do::Duplicate);
    p.click([200.0, 200.0, 0.0]);
    assert_eq!(p.plan().stashes.len(), 2);
    p.e.command(Do::Delete);
    assert_eq!(p.plan().stashes.len(), 1);
    p.e.command(Do::Undo);
    p.e.command(Do::Undo);
    p.e.command(Do::Redo);
    assert_eq!(p.plan().stashes.iter().map(|s| s.at).collect::<Vec<_>>(), [[-200, 0], [200, 200]]);
    // The wall it is against takes it along, and the storey above starts with none.
    p.tool(Tool::Stash);
    p.click([0.0, 360.0, 0.0]);
    let at = p.plan().stashes[2].at;
    p.choose_wall([0, 400]);
    p.pull([0.0, 1.0], 100.0);
    assert_eq!(p.plan().stashes[2].at, [at[0], at[1] + 100]);
    p.put(STAIRS, [250, -100]);
    p.e.command(Do::StoreyAdd);
    assert_eq!((p.plan().storeys(), p.plan().above[0].stashes.len()), (2, 0), "{:?}", p.e.refused);
    // Twenty in all.
    p.e.command(Do::Storey { to: 0 });
    p.tool(Tool::Stash);
    p.mods.shift = true;
    for i in 0..30 {
        p.click([-350.0 + 50.0 * f64::from(i % 10), -300.0 + 50.0 * f64::from(i / 10), 0.0]);
    }
    assert_eq!(p.plan().stashes.len(), crate::plan::MOST_STASHES);
    assert!(p.e.refused.as_ref().is_some_and(|w| w.contains("stockage")), "{:?}", p.e.refused);
}

#[test]
fn it_is_not_for_keeping_without_a_room_to_arrive_in() {
    let mut p = Player::new();
    assert_eq!(p.e.unfinished(), None);
    p.tool(Tool::Entry);
    p.drag([100.0, 100.0, 0.0], [0.0, 100.0, 0.0]);
    assert_eq!((p.plan().entry, p.plan().facing), ([100, 100], 90));
    p.tool(Tool::Remove);
    p.click([200.0, 400.0, 280.0]);
    assert_eq!(p.plan().walls.len(), 3);
    assert!(p.e.unfinished().is_some());
    p.click([400.0, 200.0, 280.0]);
    assert_eq!((p.plan().walls.len(), p.e.view().refused), (3, Some("il faut au moins trois murs".into())));
    p.wall([-400, 400], [400, 400]);
    assert_eq!(p.e.unfinished(), None);
}

#[test]
fn the_wall_before_the_camera_is_down_and_escape_lets_go_one_thing_at_a_time() {
    let mut e = Editor::new(Plan::default());
    // It looks north, a little to the west, and sees over the east wall.
    assert_eq!(e.down(), [true, false, false, false]);
    e.command(Do::Walls { walls: Walls::Down });
    assert_eq!(e.down(), [true; 4]);
    e.command(Do::Top { on: true });
    e.command(Do::Walls { walls: Walls::Cut });
    e.camera.arrive();
    e.step(0.016, &[], Mods::default());
    assert_eq!(e.down(), [false; 4], "from above all are seen");
    e.key(b'B', Mods::default());
    assert_eq!(e.view().tool, Tool::Wall);
    assert!(e.key(0x1B, Mods::default()) && !e.key(0x1B, Mods::default()), "then the player wants out");
    let at = e.camera.pose().at;
    for _ in 0..30 {
        e.step(0.016, b"D", Mods::default());
    }
    assert!(at != e.camera.pose().at);
}

#[test]
fn there_are_two_hundred_steps_back() {
    let mut e = Editor::new(Plan::default());
    for i in 0..STEPS as i32 + 50 {
        e.command(Do::Set { set: Set::Height { to: 250 + i % 90 }, live: false });
    }
    let last = e.plan().clone();
    let mut n = 0;
    while e.view().undo {
        e.command(Do::Undo);
        n += 1;
    }
    assert_eq!(n, STEPS);
    while e.view().redo {
        e.command(Do::Redo);
    }
    assert_eq!(e.plan(), &last);
}

/// Always the same row of numbers.
struct Dice(u64);

impl Dice {
    fn hollow(&mut self) -> Tool {
        let cut = [Cut::Square, Cut::Corners, Cut::Soft, Cut::Round, Cut::Bent][self.roll(5) as usize];
        Tool::Hollow { layer: Layer::ALL[self.roll(3) as usize], cut, up: self.roll(400) - 200, finish: None, turn: self.roll(400) - 200 }
    }

    fn roll(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 20) % n as u64) as i32
    }

    fn floor(&mut self, reach: i32) -> [f64; 3] {
        [self.roll(2 * reach) - reach, self.roll(2 * reach) - reach, self.roll(2) * self.roll(300)].map(f64::from)
    }
}

fn wander(seed: u64, turns: usize) -> Player {
    let mut p = Player::new();
    let mut d = Dice(seed);
    let all = crate::catalogue::all();
    for turn in 0..turns {
        p.mods = Mods { shift: d.roll(4) == 0, ctrl: false, alt: d.roll(4) == 0 };
        match d.roll(27) {
            24 | 25 => p.tool(d.hollow()),
            26 => {
                p.e.command([Do::Under { on: true }, Do::Under { on: false }, Do::Top { on: d.roll(2) == 0 }][d.roll(3) as usize]);
                p.e.camera.arrive();
            }
            0..=2 => p.tool(Tool::Wall),
            3 => p.tool(Tool::Room { is: Use::Other }),
            4 => p.tool(Tool::Room { is: USES[d.roll(USES.len() as i32) as usize].is }),
            5 => p.tool(Tool::Remove),
            6 => p.tool(if d.roll(2) == 0 { DOOR } else { WINDOW }),
            7 => p.tool(Tool::Paint { on: [Face::Wall, Face::Walls, Face::Floor, Face::Ceiling][d.roll(4) as usize], finish: d.roll(40) as u8, turn: 0 }),
            8 | 9 => p.tool(Tool::Item { model: all[d.roll(all.len() as i32) as usize].key }),
            10 => p.tool(Tool::Light { colour: [255; 3], power: d.roll(256) as u8, reach: d.roll(9_000) }),
            11 => p.tool(if d.roll(2) == 0 { Tool::Entry } else { Tool::Stash }),
            12 => p.tool(Tool::Pick),
            13 => p.e.command(Do::Undo),
            14 => p.e.command(Do::Redo),
            15 => p.e.command([Do::Delete, Do::Duplicate, Do::Turn { by: d.roll(800) - 400 }, Do::Centre, Do::Grid { step: [50, 25, 10, 0][d.roll(4) as usize] }][d.roll(5) as usize]),
            16 => {
                let to = d.roll(900) - 200;
                let set = [
                    Set::Height { to },
                    Set::Thick { to },
                    Set::Wide { to },
                    Set::High { to },
                    Set::Sill { to },
                    Set::Turn { to },
                    Set::Lift { to },
                    Set::Reach { to },
                    Set::Power { to: to as u8 },
                    Set::Wall { finish: to as u8 },
                    Set::Floor { finish: to as u8 },
                    Set::Style { style: to as u8, wide: to, high: to, sill: to },
                    Set::Use { is: USES[d.roll(USES.len() as i32) as usize].is },
                    Set::Look { look: d.roll(14) as usize },
                    Set::Round { to },
                    Set::Rise { to: to / 2 },
                    Set::Ceiling { finish: to as u8 },
                ][d.roll(17) as usize];
                p.e.command(Do::Set { set, live: d.roll(3) == 0 });
            }
            17 => drop(p.e.key(d.roll(256) as u8, p.mods)),
            18 => {
                // From aside, the walls cut, or from above again.
                p.e.camera.from_top(d.roll(2) == 0);
                p.e.camera.turn(d.roll(100) as f32 * 0.01, 0.0);
                p.e.camera.arrive();
                p.e.command(Do::Walls { walls: [Walls::Up, Walls::Cut, Walls::Down][d.roll(3) as usize] });
            }
            _ => p.tool(Tool::Select),
        }
        // From an arrow when there is one, else from anywhere.
        let handles = p.e.handles();
        let a = if !handles.is_empty() && d.roll(3) > 0 {
            let h = &handles[d.roll(handles.len() as i32) as usize];
            [h.at[0] + h.way[0] * h.size * 0.5, h.at[1] + h.way[1] * h.size * 0.5, h.at[2]]
        } else {
            d.floor(700)
        };
        let by = d.floor(500);
        let b = if d.roll(4) == 0 { a } else { [a[0] + by[0], a[1] + by[1], a[2]] };
        p.drag(a, b);
        let plan = p.plan();
        assert_eq!(plan.check(), Ok(()), "seed {seed} turn {turn}");
        assert_eq!(graph::neat(plan), Ok(()), "seed {seed} turn {turn}");
        assert_eq!(closed(&plan.walls).len(), plan.rooms.len(), "seed {seed} turn {turn}");
        let (_, _, _) = (p.e.view(), p.e.overlay(), p.e.in_hand());
        // What is said to the page, and what is kept, can be written and read.
        assert!(plan.write().len() < crate::plan::MOST_BYTES);
    }
    p
}

#[test]
fn a_thousand_things_done_at_random_never_break_the_plan() {
    let mut p = wander(0x7E57_1234_5678_9ABC, 1_000);
    let last = p.plan().clone();
    assert!(last != Plan::default());
    let mut back = 0;
    while p.e.view().undo {
        p.e.command(Do::Undo);
        assert_eq!(p.plan().check(), Ok(()));
        back += 1;
    }
    for _ in 0..back {
        p.e.command(Do::Redo);
    }
    assert_eq!(p.plan(), &last, "all the way back and forth");
    for seed in 1..4 {
        wander(seed * 0x1357_9BDF_0246, 200);
    }
}

impl Player {
    /// The pointer somewhere in the picture, with these buttons (left, right, middle).
    fn mouse(&mut self, x: f32, y: f32, [left, right, middle]: [bool; 3]) {
        let ray = Some(self.e.camera.ray(x, y, 1.0));
        self.e.pointer(Pointer { ray, at: [x, y], left, right, middle, mods: self.mods, wheel: 0 });
    }

    fn aim(&self) -> (f32, f32) {
        let pose = self.e.camera.pose();
        (pose.yaw, pose.pitch)
    }

    /// Takes the round handle of a corner elsewhere.
    fn corner(&mut self, from: [i32; 2], to: [i32; 2]) {
        let h = self.e.handles().into_iter().find(|h| h.grip == Grip::Corner(from)).expect("a corner there");
        self.drag(h.at, [to[0] as f64, to[1] as f64, h.at[2]]);
    }

    fn put(&mut self, tool: Tool, q: [i32; 2]) {
        self.tool(tool);
        self.click([q[0] as f64, q[1] as f64, 0.0]);
        assert_eq!(self.e.refused, None);
    }

    fn middle(&self, i: usize) -> [f64; 2] {
        self.e.sizes.body(&self.e.plan.items[i]).middle()
    }

    /// Stairs in the square, and a storey over it.
    fn upstairs() -> Player {
        let mut p = Player::new();
        p.put(STAIRS, [-200, 0]);
        p.e.command(Do::StoreyAdd);
        assert_eq!((p.e.view().refused, p.e.storey(), p.plan().storeys()), (None, 1, 2));
        p.e.camera.arrive();
        p
    }
}

const STAIRS: Tool = Tool::Stair { flight: crate::plan::Flight::Half, wide: 100, ladder: false };
const LADDER: Tool = Tool::Stair { flight: crate::plan::Flight::Straight, wide: 80, ladder: true };

fn has_wall(plan: &Plan, a: [i32; 2], b: [i32; 2]) -> bool {
    plan.walls.iter().any(|w| (w.a, w.b) == (a, b) || (w.a, w.b) == (b, a))
}

#[test]
fn a_held_button_turns_the_view_and_a_right_click_lets_go() {
    let mut p = Player::new();
    p.e.camera.from_top(false);
    p.e.camera.arrive();
    for buttons in [[false, true, false], [false, false, true]] {
        let was = p.aim();
        p.mouse(0.5, 0.5, [false; 3]);
        for i in 0..=10 {
            p.mouse(0.5 + 0.02 * i as f32, 0.5 + 0.01 * i as f32, buttons);
        }
        p.mouse(0.7, 0.6, [false; 3]);
        assert!((p.aim().0 - was.0).abs() > 20.0 && (p.aim().1 - was.1).abs() > 5.0, "{was:?} {:?}", p.aim());
        assert!(p.e.chosen.is_some(), "it only looked around");
    }
    // The left one on the floor and on the empty black.
    for (x, y) in [(0.5, 0.5), (0.02, 0.98)] {
        let was = p.aim().0;
        p.mouse(x, y, [false; 3]);
        for i in 0..=10 {
            p.mouse(x + 0.02 * i as f32, y, [true, false, false]);
        }
        p.mouse(x + 0.2, y, [false; 3]);
        assert!((p.aim().0 - was).abs() > 20.0);
        assert_eq!(p.e.chosen, Some(Thing::Room(0)), "what was selected still is");
    }
    p.tool(Tool::Wall);
    let was = p.aim();
    p.mouse(0.5, 0.5, [false; 3]);
    p.mouse(0.5, 0.5, [false, true, false]);
    p.mouse(0.501, 0.5, [false, true, false]);
    p.mouse(0.501, 0.5, [false; 3]);
    assert_eq!((p.e.tool, p.aim()), (Tool::Select, was));
}

#[test]
fn the_view_turns_while_the_pointer_goes_over_the_page() {
    let mut p = Player::new();
    p.mouse(0.5, 0.5, [false; 3]);
    p.mouse(0.5, 0.5, [false, true, false]);
    let was = p.aim().0;
    p.e.pointer(Pointer { ray: None, at: [0.7, 0.5], right: true, ..Pointer::default() });
    assert!((p.aim().0 - was).abs() > 20.0);
}

#[test]
fn shift_makes_the_keys_go_faster() {
    let far = |shift: bool| {
        let mut e = Editor::new(Plan::default());
        let was = e.camera.pose().at;
        (0..30).for_each(|_| e.step(0.016, b"Z", Mods { shift, ..Mods::default() }));
        let now = e.camera.pose().at;
        (now[0] - was[0]).hypot(now[1] - was[1])
    };
    assert!(far(false) > 1.0 && far(true) > far(false) * 2.0);
}

#[test]
fn furniture_turns_about_the_middle_of_its_box_and_comes_back() {
    let mut p = Player::new();
    let model = crate::catalogue::key(SOFA);
    // Its own point at a corner.
    p.e.learn(model, Size { min: [0, -90, 0], max: [201, 0, 80] });
    p.put(item(SOFA), [0, 0]);
    let (first, m) = (p.plan().items[0], p.middle(0));
    assert!(geo::len(m) < 1.0, "its middle is under the pointer: {m:?}");
    for _ in 0..24 {
        p.e.key(b'R', Mods::default());
        assert!(geo::far(p.middle(0), m) < 1.0);
    }
    assert_eq!(p.plan().items[0], first, "a full round");
    p.e.command(Do::Set { set: Set::Turn { to: 90 }, live: true });
    p.e.command(Do::Set { set: Set::Turn { to: 137 }, live: false });
    assert!(p.plan().items[0].turn == 137 && geo::far(p.middle(0), m) < 1.0, "by the slide");
    let h = p.e.handles().into_iter().find(|h| h.grip == Grip::Turn).unwrap();
    p.drag(h.at, [m[0] + 300.0, m[1], h.at[2]]);
    assert!(p.plan().items[0].turn == 90 && geo::far(p.middle(0), m) < 1.5, "by the ring: {:?}", p.plan().items[0]);
    // And in hand, held down and drawn away.
    p.tool(item(SOFA));
    p.drag([0.0, -200.0, 0.0], [150.0, -200.0, 0.0]);
    assert!(p.plan().items[1].turn == 90 && geo::far(p.middle(1), [0.0, -200.0]) < 1.5, "{:?}", p.middle(1));
}

#[test]
fn the_turn_the_player_gave_is_kept_against_walls_in_corners_and_in_copies() {
    let mut p = Player::new();
    let clear = |p: &Player, i: usize| {
        let c = p.e.sizes.body(&p.e.plan.items[i]).corners();
        assert!(c.iter().all(|q| q[0].abs() <= 393.5 && q[1].abs() <= 393.5), "in a wall: {c:?}");
        c
    };
    p.put(item(SOFA), [150, 0]);
    for _ in 0..3 {
        p.e.key(b'R', Mods::default());
    }
    assert_eq!(p.plan().items[0].turn, 45);
    let mut at = p.middle(0);
    for to in [[0.0, 390.0], [390.0, 0.0], [385.0, 385.0], [-385.0, -385.0], [-390.0, 100.0]] {
        p.drag([at[0], at[1], 40.0], [to[0], to[1], 40.0]);
        assert_eq!(p.plan().items[0].turn, 45, "at {to:?}");
        let c = clear(&p, 0);
        assert!(c.iter().any(|q| q[0].abs() > 391.0 || q[1].abs() > 391.0), "against the wall by its corner: {c:?}");
        at = p.middle(0);
    }
    p.e.command(Do::Undo);
    assert_eq!(p.plan().items[0].turn, 45);
    // Taken by its top it does not jump.
    let (at, top) = (p.middle(0), 79.0);
    p.point([at[0], at[1], top], false);
    p.point([at[0], at[1], top], true);
    p.point([at[0] + 50.0, at[1], top], true);
    let Some(InHand { what: Held::Item { item: held, .. }, .. }) = p.e.in_hand() else { panic!() };
    assert!(geo::far(p.e.sizes.body(&held).middle(), [at[0] + 50.0, at[1]]) <= 26.0, "{held:?} {at:?}");
    p.e.key(0x1B, Mods::default());
    p.point([0.0, 0.0, 0.0], false);
    // Turned in hand, then taken to a corner.
    p.tool(item(SOFA));
    p.point([0.0, 0.0, 0.0], false);
    p.e.key(b'R', Mods::default());
    p.click([385.0, 385.0, 0.0]);
    assert_eq!(p.plan().items[1].turn, 15);
    clear(&p, 1);
    p.e.key(b'D', Mods { ctrl: true, ..Mods::default() });
    p.click([0.0, -385.0, 0.0]);
    assert_eq!(p.plan().items[2].turn, 15);
    clear(&p, 2);
    // A new one turns its back to the wall, and then never again by itself.
    p.put(item(SOFA), [0, 380]);
    let i = p.plan().items.len() - 1;
    assert_eq!(p.plan().items[i].turn, 0);
    let at = p.middle(i);
    p.drag([at[0], at[1], 40.0], [385.0, 0.0, 40.0]);
    assert_eq!(p.plan().items[i].turn, 0);
    clear(&p, i);
}

#[test]
fn a_piece_pointed_at_a_wall_stands_before_it() {
    let mut p = Player::new();
    p.e.camera.from_top(false);
    p.e.camera.arrive();
    p.tool(item(SOFA));
    p.click([100.0, 392.0, 150.0]);
    let sofa = p.plan().items[0];
    assert_eq!((sofa.at[1], sofa.turn), (346, 0), "{sofa:?}");
}

#[test]
fn what_hangs_on_a_wall_follows_it_with_the_turn_it_was_given() {
    let mut p = Player::new();
    let hangs = |o: &&crate::catalogue::Object| o.place == crate::catalogue::Place::Wall && o.category != crate::catalogue::Category::Lighting;
    p.tool(Tool::Item { model: crate::catalogue::all().iter().find(hangs).unwrap().key });
    p.click([-392.5, 100.0, 200.0]);
    p.e.key(b'R', Mods::default());
    assert_eq!(p.plan().items[0].turn, 105);
    let q = p.plan().items[0].at.map(f64::from);
    p.drag([q[0] + 4.0, q[1], q[2]], [100.0, 392.5, 200.0]);
    let i = p.plan().items[0];
    assert_eq!(i.turn, 15, "{i:?}");
    assert!(p.e.sizes.body(&i).corners().iter().all(|c| c[1] <= 393.5));
}

#[test]
fn a_wall_is_cut_where_it_is_clicked_and_half_of_it_makes_a_step() {
    let mut p = Player::new();
    p.tool(Tool::Cut);
    p.point([100.0, 400.0, 280.0], false);
    let says: Vec<String> = p.e.overlay().labels.iter().map(|l| l.text.clone()).collect();
    assert!(says.contains(&"5,00 m".into()) && says.contains(&"3,00 m".into()), "{says:?}");
    p.click([100.0, 400.0, 280.0]);
    assert!(has_wall(p.plan(), [100, 400], [400, 400]) && has_wall(p.plan(), [100, 400], [-400, 400]));
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![640_000], 5));
    // Cut elsewhere: this one stays cut. Beside a door, never through it.
    p.click([400.0, 0.0, 280.0]);
    assert_eq!(p.plan().walls.len(), 6);
    p.click([-300.0, -400.0, 280.0]);
    let door = p.plan().openings[0];
    assert!(p.plan().walls.len() == 7 && (door.at as f32) >= door.wide as f32 * 0.5, "{door:?}");
    p.choose_wall([250, 400]);
    p.pull([0.0, 1.0], 150.0);
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![640_000 + 300 * 150], 8), "a step: {:?}", p.plan().walls);
}

#[test]
fn a_corner_nobody_uses_is_taken_away_and_the_wall_is_one_again() {
    let mut p = Player::new();
    let whole = p.plan().clone();
    p.tool(Tool::Cut);
    p.click([100.0, 400.0, 280.0]);
    p.choose_wall([-200, 400]);
    let h = p.e.handles().into_iter().find(|h| h.grip == Grip::Corner([100, 400])).unwrap();
    p.click(h.at);
    assert!(p.e.view().hints.iter().any(|h| h.what == "Réunir les deux murs"));
    p.e.key(0x2E, Mods::default());
    assert_eq!(p.plan().walls.len(), 4);
    assert!(has_wall(p.plan(), [-400, 400], [400, 400]) && p.plan().rooms == whole.rooms);
    assert!(matches!(p.e.chosen, Some(Thing::Wall { .. })));
    let h = p.e.handles().into_iter().find(|h| h.grip == Grip::Corner([400, 400])).unwrap();
    p.click(h.at);
    p.e.key(0x2E, Mods::default());
    assert!(p.e.view().refused.is_some() && p.plan().walls.len() == 4, "that one is a corner of the room");
}

#[test]
fn a_corner_is_dragged_with_its_walls_and_falls_on_slants() {
    let mut p = Player::new();
    p.put(item(SOFA), [0, 380]);
    p.tool(WINDOW);
    p.click([200.0, 392.5, 150.0]);
    p.tool(Tool::Select);
    p.click([-200.0, -100.0, 0.0]);
    let h = p.e.handles().into_iter().find(|h| h.grip == Grip::Corner([400, 400])).unwrap();
    p.drag_seeing(h.at, [600.0, 600.0, h.at[2]], |e| {
        let d = e.draft().expect("the whole house as it would be");
        assert!(d.check().is_ok() && has_wall(d, [-400, 400], [600, 600]));
        assert!(e.view().measure.unwrap().contains('°'));
    });
    assert_eq!((p.areas(), p.plan().walls.len()), (vec![800_000], 4), "{:?}", p.plan().walls);
    assert_eq!(p.e.chosen, Some(Thing::Room(0)));
    assert_eq!((p.plan().openings.len(), p.e.corner), (2, Some([600, 600])));
    let b = p.e.sizes.body(&p.plan().items[0]);
    assert!(b.turn == 0.0 && b.corners().iter().all(|q| geo::along([-400.0, 400.0], [600.0, 600.0], *q).1 < -6.0), "out of the wall: {b:?}");
    // Not on the grid, but near a slant of 15 degrees from its neighbour.
    let (from, slant) = ([-400.0, 400.0], geo::mul(geo::turned([1.0, 0.0], 30.0), 700.0));
    let near = geo::add(geo::add(from, slant), [4.0, 5.0]);
    p.corner([600, 600], geo::whole(near));
    let c = p.e.corner.unwrap();
    let d = geo::sub(geo::p(c), from);
    let level = c[0] == 400;
    assert!(level || (d[1].atan2(d[0]).to_degrees() - 30.0).abs() < 0.2, "{c:?}");
    // Across the room it does not go.
    let before = p.plan().clone();
    let from = p.e.corner.unwrap();
    p.corner(from, [-900, -900]);
    assert!(p.plan().check().is_ok() && p.plan().rooms.len() == before.rooms.len());
}

#[test]
fn a_corner_pushes_what_it_comes_upon_and_never_loses_a_door() {
    let mut p = Player::new();
    p.put(item("prop_am_table_coffee_01a"), [320, 330]);
    p.tool(Tool::Select);
    p.click([-200.0, -100.0, 0.0]);
    p.corner([400, 400], [250, 250]);
    assert_eq!(p.areas(), [640_000 - 800 * 150], "{:?}", p.plan().walls);
    let c = p.e.sizes.body(&p.plan().items[0]).corners();
    assert!(p.e.scene().room(p.middle(0)).is_some() && p.plan().walls.iter().all(|w| geo::deep(&c, &place::foot(w)) < 2.0), "{c:?}");
    // The wall of the door gets shorter down to the door's own width.
    p.corner([400, -400], [-390, -400]);
    assert!(p.plan().openings.len() == 1 && p.plan().check().is_ok());
    assert!(p.e.view().refused.is_some(), "why it went no further");
}

#[test]
fn a_wall_falls_on_slants_and_in_line_with_its_neighbours() {
    let plan = Plan::default();
    let from = [1000.0, 0.0];
    let slant = |q: geo::P| {
        let d = geo::sub(q, from);
        d[1].atan2(d[0]).to_degrees()
    };
    for a in [15.0, 30.0, 45.0, 60.0, 75.0, 105.0, 135.0] {
        let q = geo::add(from, geo::turned([337.0, 6.0], a));
        let to = place::end(&plan, &[from], q, 25, 40.0, place::Aim::Soft);
        assert!((slant(to) - a).abs() < 0.3 && geo::far(to, q) < 20.0, "{a}: {to:?} {}", slant(to));
        let free = place::end(&plan, &[from], q, 0, 40.0, place::Aim::Free);
        assert!(geo::far(free, q) < 1.0, "Alt: where it is");
    }
    let to = place::end(&plan, &[from], [1300.0, 90.0], 25, 40.0, place::Aim::Straight);
    assert_eq!(to, [1300.0, 0.0]);
    // Level with a corner that is not on the grid.
    let mut plan = Plan::default();
    plan.walls[1].b = [400, 411];
    plan.walls[2].a = [400, 411];
    let to = place::end(&plan, &[from], [1003.0, 408.0], 50, 40.0, place::Aim::Soft);
    assert_eq!(to, [1000.0, 411.0]);
}

#[test]
fn walls_are_drawn_from_corner_to_corner_until_they_close() {
    let mut p = Player::new();
    p.tool(Tool::Wall);
    let steps = p.e.undo.len();
    for q in [[600, 0], [900, 0], [1050, 150], [900, 400]] {
        p.click([q[0] as f64, q[1] as f64, 0.0]);
    }
    assert!(p.e.undo.len() == steps + 3 && p.e.chain.len() == 4, "{:?}", p.e.chain);
    p.point([700.0, 400.0, 0.0], false);
    assert!(has_wall(p.e.draft().unwrap(), [900, 400], [700, 400]), "the next is seen before it is clicked");
    // One back, and on from there.
    p.e.key(b'Z', Mods { ctrl: true, ..Mods::default() });
    assert_eq!((p.e.chain.len(), p.e.undo.len()), (3, steps + 2));
    p.click([900.0, 300.0, 0.0]);
    p.click([600.0, 0.0, 0.0]);
    assert!(p.e.chain.is_empty() && p.e.draft().is_none(), "closed on its start");
    assert_eq!(p.areas().len(), 2);
    assert!(p.plan().rooms.len() == 2 && has_wall(p.plan(), [900, 0], [1050, 150]));
    // Escape ends it with what is drawn, and Shift keeps it straight.
    p.click([-600.0, 0.0, 0.0]);
    p.mods.shift = true;
    p.click([-900.0, 70.0, 0.0]);
    p.mods.shift = false;
    assert!(has_wall(p.plan(), [-600, 0], [-900, 0]), "{:?}", p.plan().walls);
    let n = p.plan().walls.len();
    assert!(p.e.key(0x1B, Mods::default()) && p.e.chain.is_empty() && p.e.tool == Tool::Wall);
    assert_eq!((p.plan().walls.len(), p.e.draft().is_none()), (n, true));
}

#[test]
fn a_draft_is_the_whole_house_and_none_when_nothing_changes() {
    let mut p = Player::upstairs();
    assert!(p.e.draft().is_none());
    let h = p.e.handles().into_iter().find(|h| matches!(h.grip, Grip::Pull(_)) && h.way[0] > 0.9);
    assert!(h.is_none(), "nothing is selected on a new storey");
    p.click([200.0, 200.0, 305.0]);
    assert_eq!(p.e.chosen, Some(Thing::Room(0)));
    let h = p.e.handles().into_iter().find(|h| matches!(h.grip, Grip::Pull(_)) && h.way[0] > 0.9).unwrap();
    let q = [h.at[0] + h.size * 0.5, h.at[1], h.at[2] + 305.0];
    p.drag_seeing(q, [q[0] + 200.0, q[1], q[2]], |e| {
        let d = e.draft().unwrap();
        assert_eq!((d.storeys(), &d.walls), (2, &e.plan().walls));
        assert!(d.above[0].walls != e.plan().above[0].walls);
    });
    assert!(p.e.draft().is_none() && has_wall(&p.plan().storey(1).unwrap(), [600, -400], [600, 400]));
    p.point(q, false);
    let h = p.e.handles().into_iter().find(|h| matches!(h.grip, Grip::Pull(_)) && h.way[0] > 0.9).unwrap();
    let q = [h.at[0] + h.size * 0.5, h.at[1], h.at[2] + 305.0];
    p.drag_seeing(q, q, |e| assert!(e.draft().is_none()));
}

#[test]
fn a_storey_needs_stairs_starts_closed_and_undo_goes_where_the_change_was() {
    let mut p = Player::new();
    assert_eq!(p.e.view().no_storey.as_deref(), Some("place d'abord un escalier"));
    assert!(p.e.view().no_way_up);
    p.e.command(Do::StoreyAdd);
    assert_eq!((p.e.view().refused.as_deref(), p.plan().storeys()), (Some("place d'abord un escalier"), 1));
    // A room beside the first: only what is around them both goes up.
    p.wall([0, -400], [0, 400]);
    p.put(STAIRS, [-200, 0]);
    let ground = p.plan().clone();
    p.e.command(Do::StoreyAdd);
    let up = p.plan().storey(1).unwrap();
    assert_eq!((p.e.storey(), up.walls.len(), up.openings.len(), up.rooms.len(), up.lights.len()), (1, 4, 0, 1, 1), "{:?}", up.walls);
    assert_eq!((p.e.unfinished(), p.plan().check(), p.e.down().len()), (None, Ok(()), 4));
    assert_eq!((p.e.view().storey, p.e.view().storeys, p.e.view().area), (1, 2, 128.0));
    // Softly there, and what is drawn is over its floor.
    let base = p.plan().base(1) as f64;
    let was = p.e.camera.eye()[2];
    (0..22).for_each(|_| p.e.step(0.016, &[], Mods::default()));
    assert!((p.e.camera.eye()[2] - was - base).abs() < 5.0);
    p.e.camera.arrive();
    p.tool(item(SOFA));
    p.point([200.0, 200.0, base], false);
    let Some(InHand { what: Held::Item { item: sofa, .. }, good: true }) = p.e.in_hand() else { panic!("{:?}", p.e.in_hand()) };
    assert_eq!(sofa.at, [200, 200, 0], "from its own floor, as in the plan");
    assert!(p.e.overlay().lines.iter().all(|l| l.from[2] >= p.e.overlay().lines[0].from[2] - 10.0));
    p.click([200.0, 200.0, base]);
    assert_eq!((p.plan().above[0].items[0].at, p.plan().items.len()), ([200, 200, 0], 0));
    // Down by a key; then undo comes back up to what it undoes.
    p.e.chosen = None;
    p.tool(Tool::Select);
    assert!(p.e.key(0x22, Mods::default()) && p.e.storey() == 0);
    p.e.command(Do::Undo);
    assert_eq!((p.e.storey(), p.plan().above[0].items.len()), (1, 0));
    p.e.command(Do::Undo);
    assert_eq!((p.e.storey(), p.plan()), (0, &ground));
    p.e.command(Do::Redo);
    assert_eq!((p.e.storey(), p.plan().storeys()), (1, 2));
    p.e.command(Do::StoreyRemove);
    assert_eq!((p.e.storey(), p.plan()), (0, &ground));
    p.e.command(Do::Undo);
    assert_eq!((p.e.storey(), p.plan().storeys()), (1, 2));
    p.e.command(Do::Storey { to: 0 });
    p.e.command(Do::StoreyRemove);
    p.e.command(Do::StoreyRemove);
    assert!(p.plan() == &ground && p.e.view().refused.is_some());
}

#[test]
fn page_keys_raise_what_is_chosen_and_else_change_storey() {
    let mut p = Player::upstairs();
    p.e.command(Do::Storey { to: 0 });
    p.e.camera.arrive();
    p.put(item(SOFA), [200, 200]);
    p.e.key(0x21, Mods::default());
    assert_eq!((p.plan().items[0].at[2], p.e.storey()), (10, 0));
    p.e.chosen = None;
    p.e.key(0x21, Mods::default());
    p.e.key(0x21, Mods::default());
    assert_eq!(p.e.storey(), 1);
    p.tool(Tool::Entry);
    assert!(p.e.tool == Tool::Select && p.e.view().refused.is_some(), "one arrives on the ground floor");
}

#[test]
fn stairs_are_placed_turned_and_kept_out_of_walls_and_furniture() {
    use crate::plan::Flight;
    let mut p = Player::new();
    p.tool(STAIRS);
    p.point([900.0, 0.0, 0.0], false);
    assert_eq!(p.e.view().refused.as_deref(), Some("hors des pièces"));
    // Near the wall it goes against it.
    p.click([-330.0, 0.0, 0.0]);
    let s = p.plan().stairs[0];
    let west = |p: &Player| p.plan().stairs[0].corners(305).iter().map(|c| c[0]).fold(f64::MAX, f64::min);
    assert!((west(&p) + 392.5).abs() <= 1.0, "{s:?}");
    assert_eq!((p.e.chosen, p.e.tool), (Some(Thing::Stair(0)), Tool::Select));
    p.e.key(b'R', Mods::default());
    assert_eq!(p.plan().stairs[0].turn, 90);
    p.e.key(b'R', Mods { alt: true, ..Mods::default() });
    assert_eq!(p.plan().stairs[0].turn, 105);
    assert!(west(&p) > -394.0, "out of the wall");
    p.e.key(b'R', Mods { alt: true, shift: true, ..Mods::default() });
    p.e.command(Do::Set { set: Set::Flight { flight: Flight::Straight, ladder: false }, live: false });
    p.e.command(Do::Set { set: Set::Wide { to: 120 }, live: false });
    p.e.command(Do::Set { set: Set::Floor { finish: 4 }, live: false });
    assert_eq!(p.e.view().chosen, Some(Chosen::Stair { flight: Flight::Straight, wide: 120, finish: 4, turn: 90, ladder: false }));
    // Not over a piece of furniture, nor other stairs; and no furniture on them.
    let at = p.plan().stairs[0].at;
    p.tool(STAIRS);
    p.click([at[0] as f64, at[1] as f64, 0.0]);
    assert_eq!((p.plan().stairs.len(), p.e.view().refused.is_some()), (1, true));
    p.mods.alt = true;
    p.tool(item("prop_am_table_coffee_01a"));
    p.click([at[0] as f64, at[1] as f64, 0.0]);
    assert_eq!((p.plan().items.len(), p.e.view().refused.as_deref()), (0, Some("un escalier est là")));
    p.mods.alt = false;
    p.put(item("prop_am_table_coffee_01a"), [200, 200]);
    p.tool(STAIRS);
    p.click([200.0, 200.0, 0.0]);
    assert_eq!((p.plan().stairs.len(), p.e.view().refused.as_deref()), (1, Some("un meuble est sur le passage")));
}

#[test]
fn stairs_a_storey_needs_stay_and_its_hole_goes_with_them() {
    let mut p = Player::upstairs();
    // A wall over the hole: refused.
    p.tool(Tool::Wall);
    let base = p.plan().base(1) as f64;
    let n = p.plan().above[0].walls.len();
    p.drag([-200.0, -400.0, base], [-200.0, 400.0, base]);
    assert_eq!((p.plan().above[0].walls.len(), p.e.view().refused.as_deref()), (n, Some("un mur de l'étage est au-dessus de l'escalier")));
    p.tool(item(SOFA));
    p.click([-200.0, 0.0, base]);
    assert!(p.plan().above[0].items.is_empty() && p.e.view().refused.is_some(), "nothing stands over it");
    p.e.command(Do::Storey { to: 0 });
    p.e.camera.arrive();
    p.e.chosen = Some(Thing::Stair(0));
    p.e.command(Do::Delete);
    assert_eq!((p.plan().stairs.len(), p.e.view().refused.as_deref()), (1, Some("l'étage du dessus a besoin de cet escalier")));
    // Higher rooms, longer stairs, a larger hole; still a plan to keep.
    let was = p.plan().wells(1);
    p.e.command(Do::Set { set: Set::Height { to: 340 }, live: false });
    assert_eq!((p.plan().height, p.plan().check(), stairs::fit(p.plan())), (340, Ok(()), Ok(())));
    assert!(p.plan().wells(1) != was);
    // The wall they stand by pushes them.
    p.tool(Tool::Select);
    p.e.chosen = Some(Thing::Room(0));
    let was = p.plan().stairs[0].at;
    p.pull([-1.0, 0.0], -250.0);
    assert!(p.plan().stairs[0].at[0] > was[0] && stairs::fit(p.plan()).is_ok(), "{:?}", p.plan().stairs);
}

#[test]
fn stairs_come_up_in_a_room_of_the_storey_above() {
    let mut p = Player::upstairs();
    // Upstairs, the side they come up by is pulled over them: it stops before.
    let base = p.plan().base(1) as f64;
    p.click([200.0, 200.0, base]);
    let h = p.e.handles().into_iter().find(|h| matches!(h.grip, Grip::Pull(_)) && h.way[0] < -0.9).unwrap();
    let q = [h.at[0] - h.size * 0.5, h.at[1], h.at[2] + base];
    p.drag(q, [q[0] + 700.0, q[1], q[2]]);
    assert!(p.e.view().refused.is_some() && stairs::fit(p.plan()).is_ok() && p.plan().stairs.len() == 1);
    // A room beside, downstairs, with nothing over it.
    p.e.command(Do::Storey { to: 0 });
    p.e.camera.arrive();
    p.tool(Tool::Room { is: Use::Other });
    p.floor([400, -400], [1000, 400]);
    p.tool(STAIRS);
    p.click([700.0, 0.0, 0.0]);
    assert_eq!((p.plan().stairs.len(), p.e.view().refused.as_deref()), (1, Some(stairs::NOWHERE)));
    let red = p.e.overlay();
    assert!(red.lines.iter().any(|l| l.tint == Tint::Bad));
    p.tool(Tool::Select);
    let s = p.plan().stairs[0].at;
    p.e.chosen = Some(Thing::Stair(0));
    p.drag([s[0] as f64, s[1] as f64, 0.0], [700.0, 0.0, 0.0]);
    assert_eq!((p.plan().stairs[0].at, p.e.view().refused.as_deref()), (s, Some(stairs::NOWHERE)));
}

#[test]
fn a_ladder_is_placed_moved_turned_and_taken_away_like_stairs() {
    use crate::plan::Flight;
    let mut p = Player::new();
    p.tool(LADDER);
    p.click([200.0, 200.0, 0.0]);
    let s = p.plan().stairs[0];
    assert!((s.ladder, s.finish) == (true, stairs::WOOD) && s.size(305) == crate::plan::LADDER, "{s:?}");
    assert_eq!(p.e.chosen, Some(Thing::Stair(0)));
    assert_eq!(p.e.view().chosen, Some(Chosen::Stair { flight: Flight::Straight, wide: 80, finish: stairs::WOOD, turn: 0, ladder: true }));
    p.e.command(Do::Turn { by: 90 });
    assert_eq!(p.plan().stairs[0].turn, 90);
    let at = p.plan().stairs[0].at;
    p.drag([at[0] as f64, at[1] as f64 + 5.0, 0.0], [-100.0, 5.0, 0.0]);
    assert!(p.plan().stairs[0].at[0] < 0, "{:?}", p.plan().stairs);
    // No width of its own; stairs again, and back.
    p.e.command(Do::Set { set: Set::Wide { to: 120 }, live: false });
    assert_eq!(p.plan().stairs[0].wide, 80);
    p.e.command(Do::Set { set: Set::Flight { flight: Flight::Half, ladder: false }, live: false });
    assert_eq!((p.plan().stairs[0].ladder, p.plan().stairs[0].finish), (false, graph::BARE_FLOOR));
    p.e.command(Do::Set { set: Set::Flight { flight: Flight::Straight, ladder: true }, live: false });
    assert_eq!((p.plan().stairs[0].ladder, p.plan().stairs[0].finish, p.plan().stairs[0].wide), (true, stairs::WOOD, 80));
    // The storey over it: nothing stands where one steps off it.
    p.e.command(Do::StoreyAdd);
    p.e.camera.arrive();
    assert_eq!((p.plan().storeys(), p.e.storey()), (2, 1));
    let off = stairs::off(&p.plan().stairs[0], 305);
    p.tool(item(SOFA));
    p.click([off[0], off[1], p.plan().base(1) as f64]);
    assert!(p.plan().above[0].items.is_empty() && p.e.view().refused.is_some(), "{:?}", p.e.view().refused);
    p.tool(Tool::Select);
    p.e.command(Do::Storey { to: 0 });
    p.e.chosen = Some(Thing::Stair(0));
    p.e.command(Do::Delete);
    assert_eq!(p.plan().stairs.len(), 1, "the storey needs it");
    p.e.command(Do::StoreyRemove);
    p.e.chosen = Some(Thing::Stair(0));
    p.e.command(Do::Delete);
    assert!(p.plan().stairs.is_empty());
}

#[test]
fn the_edge_of_a_mezzanine_made_at_once_is_pulled_at_once() {
    for ladder in [false, true] {
        let mut p = Player::new();
        p.e.command(Do::Up { ladder, mezzanine: true });
        p.e.camera.arrive();
        assert_eq!(p.e.view().chosen.map(|c| matches!(c, Chosen::Hollow { layer: Layer::Void, .. })), Some(true));
        let was = p.plan().above[0].voids[0].clone();
        let base = p.plan().base(1) as f64;
        // A whole side is pulled by its middle.
        let knobs = p.e.handles();
        assert!(knobs.len() >= 4, "{}", knobs.len());
        let mut pulled = false;
        for h in knobs {
            for by in [[0.0, 60.0], [0.0, -60.0], [60.0, 0.0], [-60.0, 0.0]] {
                p.drag([h.at[0], h.at[1], h.at[2] + base], [h.at[0] + by[0], h.at[1] + by[1], h.at[2] + base]);
                pulled |= p.plan().above[0].voids.iter().any(|v| *v != was);
            }
        }
        assert!(pulled && stairs::fit(p.plan()).is_ok() && hollows::fit(p.plan(), &p.e.sizes).is_ok());
    }
}

#[test]
fn the_hints_say_how_one_looks_around() {
    let mut p = Player::new();
    p.e.chosen = None;
    let all = p.e.view().hints;
    for (key, what) in [("Clic droit maintenu", "Tourner"), ("Z Q S D", "Se déplacer"), ("Molette", "Zoomer")] {
        assert!(all.iter().any(|h| h.key == key && h.what == what), "{all:?}");
    }
}

/// Slanted walls, corners, cuts, stairs and storeys at random.
#[test]
fn slanted_walls_and_storeys_done_at_random_stay_whole() {
    let mut highest = 1;
    for seed in 1..=4u64 {
        let mut p = Player::upstairs();
        let mut d = Dice(seed * 0x9E37_79B9_7F4A);
        let (mut slants, mut most, mut cuts) = (0, 1, 0);
        for turn in 0..220 {
            p.e.camera.arrive();
            let base = p.e.house.base(p.e.at) as f64;
            p.mods = Mods { shift: d.roll(6) == 0, ctrl: false, alt: d.roll(3) == 0 };
            let up = |q: [f64; 3]| [q[0], q[1], q[2] + base];
            let near = |d: &mut Dice| {
                let q = d.floor(600);
                [q[0], q[1], 0.0]
            };
            match d.roll(17) {
                14..=16 => {
                    // Drawn, then one of its corners pulled.
                    p.tool(d.hollow());
                    p.e.camera.arrive();
                    let z = p.e.plane();
                    // In a room, more or less.
                    let rooms = p.e.closed.len() as i32;
                    let m = if rooms > 0 { geo::p(p.e.closed[d.roll(rooms) as usize].middle()) } else { [0.0; 2] };
                    let (a, b) = ([m[0] - 20.0 - d.roll(150) as f64, m[1] - 20.0 - d.roll(150) as f64], [m[0] + 20.0 + d.roll(150) as f64, m[1] + 20.0 + d.roll(150) as f64]);
                    p.drag(up([a[0], a[1], z]), up([b[0], b[1], z]));
                    p.tool(Tool::Select);
                    let all = p.plan().storey(p.e.at).unwrap();
                    let layer = if p.e.under { Layer::Ceiling } else if all.zones.is_empty() { Layer::Void } else { Layer::Zone };
                    if let Some(index) = all.hollows(layer).len().checked_sub(1) {
                        p.e.chosen = Some(Thing::Hollow { layer, index });
                        let handles = p.e.handles();
                        let h = &handles[d.roll(handles.len() as i32) as usize];
                        let by = near(&mut d);
                        p.drag(up(h.at), up([h.at[0] + by[0] * 0.4, h.at[1] + by[1] * 0.4, h.at[2]]));
                        cuts += 1;
                    }
                    p.e.command(Do::Under { on: false });
                    p.e.camera.arrive();
                }
                0..=2 => {
                    p.tool(Tool::Wall);
                    for _ in 0..2 + d.roll(4) {
                        p.click(up(near(&mut d)));
                    }
                }
                3 | 4 => {
                    p.tool(Tool::Cut);
                    p.click(up(near(&mut d)));
                }
                5 => {
                    let flight = [crate::plan::Flight::Straight, crate::plan::Flight::Quarter, crate::plan::Flight::Half][d.roll(3) as usize];
                    p.tool(Tool::Stair { flight, wide: 80 + d.roll(60), ladder: d.roll(3) == 0 });
                    p.e.key(b'R', p.mods);
                    p.click(up(near(&mut d)));
                }
                6 => {
                    let up = Do::Up { ladder: d.roll(2) == 0, mezzanine: d.roll(3) != 0 };
                    p.e.command([up, Do::StoreyAdd, Do::StoreyRemove, Do::Storey { to: d.roll(3) as usize }][d.roll(4) as usize].clone());
                }
                7 => p.e.command([Do::Undo, Do::Undo, Do::Redo, Do::Delete][d.roll(4) as usize]),
                8 => p.e.command(Do::Set { set: Set::Height { to: 220 + d.roll(200) }, live: false }),
                9 => {
                    let q = up(near(&mut d));
                    p.tool(item(SOFA));
                    p.click(q);
                    p.tool(Tool::Stash);
                    p.click(q);
                }
                _ => {
                    p.tool(Tool::Select);
                    p.e.chosen = (!p.e.closed.is_empty()).then(|| Thing::Room(d.roll(p.e.closed.len() as i32) as usize));
                    let handles: Vec<_> = p.e.handles().into_iter().filter(|h| matches!(h.grip, Grip::Corner(_) | Grip::Pull(_))).collect();
                    if !handles.is_empty() {
                        let h = &handles[d.roll(handles.len() as i32) as usize];
                        let q = up(h.at);
                        let q = if matches!(h.grip, Grip::Pull(_)) { [q[0] + h.way[0] * h.size * 0.5, q[1] + h.way[1] * h.size * 0.5, q[2]] } else { q };
                        let by = near(&mut d);
                        p.drag(q, [q[0] + by[0] * 0.5, q[1] + by[1] * 0.5, q[2]]);
                    }
                }
            }
            let plan = p.plan();
            let said = format!("seed {seed} turn {turn}");
            assert_eq!((plan.check(), stairs::fit(plan), hollows::fit(plan, &p.e.sizes)), (Ok(()), Ok(()), Ok(())), "{said}");
            most = most.max(plan.storeys());
            for n in 0..plan.storeys() {
                let floor = plan.storey(n).unwrap();
                assert_eq!(graph::neat(&floor), Ok(()), "{said} storey {n}");
                let closed = closed(&floor.walls);
                assert_eq!(closed.len(), floor.rooms.len(), "{said} storey {n}");
                assert!(floor.rooms.iter().all(|r| closed.iter().filter(|c| c.has(geo::p(r.at))).count() == 1), "{said} storey {n}");
                slants += floor.walls.iter().filter(|w| w.a[0] != w.b[0] && w.a[1] != w.b[1]).count();
            }
            if turn % 10 == 0 {
                // Whole, its stairs and holes too.
                let shape = crate::shape::build(plan);
                let sound = |c: &crate::shape::Corner| c.at.iter().chain(&c.normal).chain(&c.uv).all(|v| v.is_finite());
                assert!(!shape.parts.is_empty() && shape.parts.iter().flat_map(|p| &p.corners).all(sound), "{said}");
            }
            let _ = (p.e.view(), p.e.overlay(), p.e.in_hand());
        }
        highest = highest.max(most);
        assert!(slants > 100 && cuts > 5, "seed {seed}: {slants} slants, {cuts} cuts");
        let last = p.plan().clone();
        let mut back = 0;
        while p.e.view().undo {
            p.e.command(Do::Undo);
            back += 1;
        }
        (0..back).for_each(|_| p.e.command(Do::Redo));
        assert_eq!(p.plan(), &last, "seed {seed}: all the way back and forth");
    }
    assert!(highest > 1, "{highest} storeys");
}

/// Two sofas of 240 cm by 97, a width the grid never falls on.
fn two_sofas(to: [f64; 2], mods: Mods) -> Player {
    let mut p = Player::new();
    p.e.command(Do::Grid { step: 25 });
    p.e.learn(crate::catalogue::key(SOFA), Size { min: [-120, -47, 0], max: [120, 50, 85] });
    p.put(item(SOFA), [-100, 0]);
    p.tool(item(SOFA));
    p.mods = mods;
    p.click([to[0], to[1], 0.0]);
    p.tool(Tool::Select);
    p.mods = Mods::default();
    p
}

#[test]
fn a_piece_goes_against_the_one_beside_it_and_level_with_it() {
    let first = two_sofas([0.0, 200.0], Mods::default()).middle(0);
    // Beside it, a little in it or away from it, and a little before or behind it.
    for (x, y) in [(-15.0, -12.0), (0.0, 0.0), (11.0, 9.0), (-24.0, 20.0), (24.0, -20.0)] {
        let p = two_sofas([first[0] + 240.0 + x, first[1] + y], Mods::default());
        let m = p.middle(1);
        assert!((m[0] - first[0] - 240.0).abs() < 1e-6 && (m[1] - first[1]).abs() < 1e-6, "{x} {y}: {m:?} beside {first:?}");
    }
    // Behind it, one along the other.
    let p = two_sofas([first[0] + 8.0, first[1] + 105.0], Mods::default());
    let m = p.middle(1);
    assert!((m[0] - first[0]).abs() < 1e-6 && (m[1] - first[1] - 97.0).abs() < 1e-6, "{m:?}");
    // Not when the player wants it free, nor from further.
    let p = two_sofas([first[0] + 231.0, first[1] + 7.0], Mods { alt: true, ..Mods::default() });
    assert!((p.middle(1)[0] - first[0] - 231.0).abs() <= 1.0);
    let p = two_sofas([first[0] + 280.0, first[1]], Mods::default());
    assert!(p.middle(1)[0] - first[0] > 265.0);
}

#[test]
fn turned_together_two_pieces_meet_and_dragged_ones_too() {
    let mut p = two_sofas([0.0, 250.0], Mods::default());
    for i in 0..2 {
        p.e.chosen = Some(Thing::Item(i));
        p.e.command(Do::Set { set: Set::Turn { to: 90 + 180 * i as i32 }, live: false });
    }
    let (a, b) = (p.middle(0), p.middle(1));
    p.drag([b[0], b[1], 85.0], [a[0] + 104.0, a[1] + 13.0, 85.0]);
    let m = p.middle(1);
    assert!((m[0] - a[0] - 97.0).abs() <= 1.0 && (m[1] - a[1]).abs() <= 1.0, "back to back: {m:?} and {a:?}");
    // At another angle there is no side to go against.
    p.e.command(Do::Set { set: Set::Turn { to: 45 }, live: false });
    let b = p.middle(1);
    p.drag([b[0], b[1], 85.0], [a[0] + 104.0, a[1] + 13.0, 85.0]);
    assert_eq!(p.plan().items[1].turn, 45);
}

#[test]
fn beside_another_it_stays_against_the_wall_and_a_carpet_is_no_neighbour() {
    let mut p = Player::new();
    p.e.command(Do::Grid { step: 25 });
    p.e.learn(crate::catalogue::key(SOFA), Size { min: [-120, -47, 0], max: [120, 50, 85] });
    for x in [-150.0, 95.0] {
        p.tool(item(SOFA));
        p.click([x, 330.0, 0.0]);
    }
    let (a, b) = (p.middle(0), p.middle(1));
    assert!((b[0] - a[0] - 240.0).abs() < 1.0 && (b[1] - a[1]).abs() < 1.0, "{a:?} {b:?}");
    assert!(p.e.sizes.body(&p.plan().items[1]).corners().iter().any(|c| c[1] > 391.0), "off the wall");
    // Flat on the floor, it is walked on.
    let mut p = two_sofas([0.0, 200.0], Mods::default());
    let carpet = "prop_am_table_dining_01b";
    p.e.learn(crate::catalogue::key(carpet), Size { min: [-100, -100, 0], max: [100, 100, 2] });
    let m = p.middle(0);
    p.tool(item(carpet));
    p.click([m[0] + 210.0, m[1], 0.0]);
    let x = p.middle(2)[0];
    assert!((x / 25.0 - (x / 25.0).round()).abs() < 0.05, "on the grid: {x}");
}

#[test]
fn what_stands_in_the_box_of_a_corner_sofa_is_chosen_and_dragged() {
    let mut p = Player::new();
    let small = "prop_am_table_dining_01b";
    p.e.learn(crate::catalogue::key(SOFA), Size { min: [-120, -120, 0], max: [120, 120, 85] });
    p.e.learn(crate::catalogue::key(small), Size { min: [-30, -30, 0], max: [30, 30, 40] });
    p.put(item(SOFA), [0, 0]);
    p.tool(item(small));
    p.mods.alt = true;
    p.click([-40.0, -40.0, 0.0]);
    p.mods.alt = false;
    p.tool(Tool::Select);
    let chosen = |p: &Player| p.e.chosen;
    p.click([80.0, 80.0, 40.0]);
    assert_eq!(chosen(&p), Some(Thing::Item(0)), "where there is only the sofa");
    p.point([-40.0, -40.0, 40.0], false);
    assert_eq!(p.e.hover, Some(Thing::Item(1)), "the pointer shows which it would be");
    // Though the sofa is the one chosen.
    p.drag([-40.0, -40.0, 40.0], [-90.0, -40.0, 40.0]);
    assert_eq!((chosen(&p), p.middle(0)), (Some(Thing::Item(1)), [0.0, 0.0]));
    let to = p.middle(1);
    assert!(to[0] < -60.0, "{to:?}");
    // Clicked again, the other one; and that one is dragged from there.
    p.click([to[0], to[1], 40.0]);
    assert_eq!(chosen(&p), Some(Thing::Item(0)));
    p.drag([to[0], to[1], 40.0], [to[0] + 100.0, to[1], 40.0]);
    assert!(p.middle(0)[0] > 50.0 && p.middle(1) == to, "{:?}", p.middle(0));
    // Alone under the pointer, a second click changes nothing.
    p.e.command(Do::Undo);
    for _ in 0..3 {
        p.click([80.0, 80.0, 40.0]);
        assert_eq!(chosen(&p), Some(Thing::Item(0)));
    }
    p.tool(Tool::Remove);
    p.click([to[0], to[1], 40.0]);
    assert_eq!((p.plan().items.len(), p.plan().items[0].model), (1, crate::catalogue::key(SOFA)));
}

#[test]
fn what_hangs_goes_against_what_hangs_beside_it() {
    let hung = crate::catalogue::all().iter().find(|o| o.place == crate::catalogue::Place::Wall).expect("something for a wall");
    let mut p = Player::new();
    p.e.command(Do::Grid { step: 25 });
    p.e.learn(hung.key, Size { min: [-32, -35, -35], max: [32, 0, 35] });
    p.tool(item(hung.model));
    p.click([-100.0, 392.0, 160.0]);
    p.tool(item(hung.model));
    p.click([-31.0, 392.0, 168.0]);
    let [a, b] = [0, 1].map(|i| p.plan().items[i].at);
    assert_eq!(((b[0] - a[0]).abs(), b[1], b[2]), (64, a[1], a[2]), "{a:?} {b:?}");
}

#[test]
fn a_chosen_sofa_shows_the_feet_of_who_sits_there_before_it() {
    let sofa = Item { model: crate::catalogue::key(SOFA), at: [0, 200, 0], turn: 0 };
    let mut p = Player::on(Plan { items: vec![sofa], ..Plan::default() });
    let soles = |p: &Player| p.e.overlay().fills.iter().filter(|f| f.points.len() == 8).map(|f| f.points[0]).collect::<Vec<_>>();
    assert!(soles(&p).is_empty());
    p.click([0.0, 200.0, 40.0]);
    let all = soles(&p);
    assert_eq!(all.len(), 6, "three places");
    assert!(all.iter().all(|q| q[1] < 1.6), "{all:?}");
}

#[test]
fn a_door_keeps_the_finishes_and_the_way_it_is_given() {
    let mut p = Player::new();
    p.wall([0, -300], [0, 300]);
    p.tool(Tool::Opening { hole: Hole::Door, style: 5, wide: 90, high: 210, sill: 0, leaf: Some(17), frame: Some(200) });
    p.e.key(b'R', Mods::default());
    p.click([0.0, 0.0, 280.0]);
    let i = p.plan().openings.iter().position(|o| o.style == 5).unwrap();
    let o = p.plan().openings[i];
    // A finish there is not is its usual one.
    assert_eq!((o.leaf, o.frame, o.swing), (Some(17), None, Some(1)));
    assert!(matches!(p.e.view().chosen, Some(Chosen::Opening { leaf: 17, frame: crate::finish::FRAME, inner: true, swing: Some(1), .. })));
    for (set, now) in [(Set::Leaf { finish: 50 }, (Some(50), None)), (Set::Frame { finish: 5 }, (Some(50), Some(5)))] {
        p.e.command(Do::Set { set, live: false });
        assert_eq!((p.plan().openings[i].leaf, p.plan().openings[i].frame), now);
    }
    p.e.command(Do::Set { set: Set::Style { style: 2, wide: 100, high: 210, sill: 0 }, live: false });
    assert_eq!((p.plan().openings[i].leaf, p.plan().openings[i].swing), (Some(50), Some(1)));
    p.e.command(Do::Set { set: Set::Swing { to: Some(9) }, live: false });
    assert_eq!(p.plan().openings[i].swing, Some(1));
    // Closed when one comes in: said to the page, and the next one put up is as the one taken up.
    p.e.command(Do::Set { set: Set::Shut { on: true }, live: false });
    assert!(p.plan().openings[i].shut && matches!(p.e.view().chosen, Some(Chosen::Opening { shut: true, .. })));
    p.e.command(Do::Set { set: Set::Shut { on: false }, live: false });
    assert!(!p.plan().openings[i].shut);
    p.e.command(Do::Set { set: Set::Swing { to: None }, live: false });
    assert_eq!(p.plan().openings[i].swing, None);
    // The pot, on the door from above; it does nothing to a wall.
    p.e.command(Do::Walls { walls: Walls::Down });
    p.tool(Tool::Paint { on: Face::Leaf, finish: 33, turn: 0 });
    p.click([0.0, 200.0, 14.0]);
    p.click([0.0, 0.0, 14.0]);
    assert_eq!(p.plan().openings[i].leaf, Some(33));
}

#[test]
fn a_door_of_before_is_written_as_it_was() {
    let old = r#"{"wall":0,"kind":"door","style":1,"at":100,"wide":90,"sill":0,"high":210}"#;
    let o: crate::plan::Opening = serde_json::from_str(old).unwrap();
    assert_eq!((o.leaf, o.frame, o.swing, o.shut), (None, None, None, false));
    assert_eq!(serde_json::to_string(&o).unwrap(), old);
    let shut = serde_json::to_string(&crate::plan::Opening { swing: Some(1), shut: true, ..o }).unwrap();
    assert!(shut.ends_with(r#""swing":1,"shut":true}"#), "one word more, that a game from before leaves out: {shut}");
    assert!(serde_json::from_str::<crate::plan::Opening>(&shut).unwrap().shut);
}

const HOLE: Tool = Tool::Hollow { layer: Layer::Void, cut: Cut::Square, up: 0, finish: None, turn: 0 };
const RAISED: Tool = Tool::Hollow { layer: Layer::Ceiling, cut: Cut::Square, up: 40, finish: Some(20), turn: 0 };

impl Player {
    fn click_item(&mut self, model: u64, q: [i32; 2]) {
        self.put(Tool::Item { model }, q);
    }

    /// Drawn on the level one works on, of the storey one is on.
    fn cut(&mut self, tool: Tool, a: [i32; 2], b: [i32; 2]) {
        self.tool(tool);
        self.e.camera.arrive();
        let z = self.e.plane() + self.e.base();
        self.drag([a[0] as f64, a[1] as f64, z], [b[0] as f64, b[1] as f64, z]);
    }

    fn knob(&mut self, grip: Grip, to: [i32; 2]) {
        let h = self.e.handles().into_iter().find(|h| h.grip == grip).expect("a handle there");
        let z = h.at[2] + self.e.base();
        self.drag([h.at[0], h.at[1], z], [to[0] as f64, to[1] as f64, z]);
    }
}

#[test]
fn a_mezzanine_is_drawn_upstairs_against_the_walls_and_its_corners_pulled() {
    let mut p = Player::new();
    p.tool(HOLE);
    assert!(p.e.tool == Tool::Select && p.e.view().refused.unwrap().contains("étage"), "none on the ground");
    let mut p = Player::upstairs();
    // From near a corner of the room: on the faces of its walls.
    p.cut(HOLE, [380, -385], [100, 0]);
    assert_eq!(p.e.refused, None);
    let face = 400 - p.plan().above[0].walls[0].thick / 2;
    let v = p.plan().above[0].voids.clone();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].points, [[100, -face], [face, -face], [face, 0], [100, 0]]);
    assert_eq!((p.e.tool, p.e.chosen), (Tool::Select, Some(Thing::Hollow { layer: Layer::Void, index: 0 })));
    // A corner, then a new one out of a side, and round.
    p.knob(Grip::Knob(3), [50, 100]);
    assert_eq!(p.plan().above[0].voids[0].points[3], [50, 100]);
    p.knob(Grip::Between(2), [200, 200]);
    let v = &p.plan().above[0].voids[0];
    assert_eq!((v.points.len(), v.points[3]), (5, [200, 200]));
    p.e.command(Do::Set { set: Set::Round { to: 30 }, live: false });
    assert_eq!(p.plan().above[0].voids[0].round, [0, 0, 0, 30, 0], "the one that is picked");
    let Some(Chosen::Hollow { layer: Layer::Void, round: 30, corner: Some(3), corners: 5, .. }) = p.e.view().chosen else { panic!("{:?}", p.e.view().chosen) };
    assert!(p.e.key(0x2E, Mods::default()));
    assert_eq!(p.plan().above[0].voids[0].points.len(), 4, "only that corner is gone");
    p.e.command(Do::Undo);
    assert_eq!(p.plan().above[0].voids[0].points.len(), 5);
    // All of it by hand, then nothing is put over it, and it is not put where something stands.
    let base = p.e.base();
    p.tool(item(SOFA));
    p.click([250.0, -200.0, base]);
    assert!(p.e.refused.as_deref().is_some_and(|w| w.contains("mezzanine")) && p.plan().above[0].items.is_empty(), "{:?}", p.e.refused);
    p.click([-250.0, 300.0, base]);
    assert_eq!(p.plan().above[0].items.len(), 1);
    p.cut(HOLE, [-350, 200], [-100, 380]);
    assert_eq!((p.e.refused.as_deref(), p.plan().above[0].voids.len()), (Some("un meuble est là"), 1));
    let off = super::stairs::off(&p.plan().stairs[0], super::stairs::rise(p.plan())).map(|v| v as i32);
    p.cut(HOLE, [off[0] - 60, off[1] - 60], [off[0] + 60, off[1] + 60]);
    assert_eq!((p.e.refused.as_deref(), p.plan().above[0].voids.len()), (Some("l'escalier arrive ici"), 1));
    p.cut(HOLE, [200, -200], [300, 100]);
    assert_eq!((p.e.refused.as_deref(), p.plan().above[0].voids.len()), (Some("deux découpes se chevauchent"), 1));
    // Without stairs it can go away; with a wall across it, it cannot.
    p.tool(Tool::Wall);
    p.drag([150.0, -400.0, base], [150.0, 400.0, base]);
    assert!(p.e.refused.is_some() && p.plan().above[0].walls.len() == 4, "{:?}", p.e.refused);
}

#[test]
fn a_ceiling_is_cut_from_under_it_and_what_hangs_there_follows() {
    let lamp = crate::catalogue::all().iter().find(|o| o.place == crate::catalogue::Place::Ceiling).expect("something that hangs").key;
    let mut p = Player::new();
    p.click_item(lamp, [0, 0]);
    let height = p.plan().height;
    let hung = p.plan().items[0].at[2];
    p.cut(RAISED, [-150, -150], [150, 150]);
    assert_eq!(p.e.refused, None);
    assert!(p.e.view().under && p.e.camera.eye()[2] < 0.0, "looked at from under the floor");
    let c = &p.plan().ceilings;
    assert_eq!((c.len(), c[0].up, c[0].finish), (1, 40, Some(20)));
    assert_eq!(p.plan().items[0].at[2], hung + 40);
    let view = p.e.view();
    let Some(Chosen::Hollow { layer: Layer::Ceiling, up: 40, least, most, .. }) = view.chosen else { panic!("{:?}", view.chosen) };
    assert_eq!((least, most), (-80, 200));
    p.e.command(Do::Set { set: Set::Rise { to: -500 }, live: false });
    assert_eq!((p.plan().ceilings[0].up, p.plan().items[0].at[2]), (-80, (hung - 80).max(0)));
    // Painted by hand, apart from the rest of the room's.
    p.tool(Tool::Paint { on: Face::Ceiling, finish: 33, turn: 0 });
    p.e.camera.arrive();
    p.click([0.0, 0.0, height as f64]);
    assert_eq!((p.plan().ceilings[0].finish, p.plan().rooms[0].ceiling), (Some(33), Plan::default().rooms[0].ceiling));
    p.click([300.0, 300.0, height as f64]);
    assert_eq!((p.plan().ceilings[0].finish, p.plan().rooms[0].ceiling), (Some(33), 33));
    // Moved with the pointer, once it is chosen.
    p.tool(Tool::Select);
    p.click([0.0, 0.0, height as f64]);
    assert_eq!(p.e.chosen, Some(Thing::Hollow { layer: Layer::Ceiling, index: 0 }));
    let was = p.plan().ceilings[0].points[0];
    p.drag([0.0, 0.0, height as f64], [50.0, 100.0, height as f64]);
    assert_eq!(p.plan().ceilings[0].points[0], [was[0] + 50, was[1] + 100]);
    p.e.command(Do::Duplicate);
    assert_eq!((p.plan().ceilings.len(), p.e.chosen), (2, Some(Thing::Hollow { layer: Layer::Ceiling, index: 1 })), "beside it, where there is room");
    p.e.command(Do::Duplicate);
    assert!(p.plan().ceilings.len() == 2 && p.e.refused.is_some(), "there is no more");
    p.e.command(Do::Delete);
    p.e.chosen = Some(Thing::Hollow { layer: Layer::Ceiling, index: 0 });
    p.e.command(Do::Delete);
    assert!(p.plan().ceilings.is_empty());
    // A tool for the floor goes back over it.
    p.tool(Tool::Wall);
    p.e.camera.arrive();
    assert!(!p.e.view().under && p.e.camera.eye()[2] > height as f64);
    // Under another storey it only goes up into the slab.
    p.put(STAIRS, [-200, 0]);
    p.cut(Tool::Hollow { layer: Layer::Ceiling, cut: Cut::Round, up: 90, finish: None, turn: 0 }, [100, 100], [300, 300]);
    assert_eq!((p.e.refused.as_deref(), p.plan().ceilings[0].up), (None, 90));
    p.e.command(Do::StoreyAdd);
    assert_eq!((p.e.view().refused, p.plan().storeys(), p.plan().ceilings[0].up), (None, 2, 20));
}

#[test]
fn what_is_cut_goes_with_the_walls_and_the_room() {
    let mut p = Player::new();
    p.cut(RAISED, [380, -380], [200, 380]);
    let was = p.plan().ceilings[0].clone();
    p.e.command(Do::Under { on: false });
    p.e.camera.arrive();
    p.tool(Tool::Select);
    p.click([400.0, 0.0, p.plan().height as f64]);
    let h = p.e.handles().into_iter().find(|h| h.way[0] > 0.9 && matches!(h.grip, Grip::Pull(_))).unwrap();
    let from = [h.at[0] + h.size * 0.5, h.at[1], h.at[2]];
    p.drag(from, [from[0] + 100.0, from[1], from[2]]);
    let now = p.plan().ceilings[0].clone();
    let edge = |h: &Hollow| (h.points.iter().map(|q| q[0]).min(), h.points.iter().map(|q| q[0]).max());
    assert_eq!(edge(&now), (edge(&was).0, edge(&was).1.map(|x| x + 100)), "{now:?}");
}

#[test]
fn the_ready_made_flat_is_laid_out_again_as_sizes_come_until_it_is_changed() {
    let mut e = Editor::ready(crate::ready::find("flat").unwrap());
    let first = e.plan().clone();
    assert!(e.is_dirty() && e.unfinished().is_some());
    // Twice as deep as was guessed: what stands against the north wall comes forward.
    let bed = crate::catalogue::key("prop_am_bed_queen_01a");
    let at = |e: &Editor| e.plan().items.iter().find(|i| i.model == bed).unwrap().at;
    e.learn(bed, body::Size { min: [-80, -150, 0], max: [80, 150, 60] });
    e.step(0.1, &[], Mods::default());
    assert_eq!(*e.plan(), first, "not at each size that comes");
    e.step(2.0, &[], Mods::default());
    assert_eq!(at(&e)[1], 455 - 3 - 150);
    let rev = e.rev();
    for m in e.unknown() {
        e.learn(m, body::Size::guess_of(m));
    }
    e.step(0.1, &[], Mods::default());
    e.step(0.1, &[], Mods::default());
    assert_eq!((e.unfinished(), e.plan().check()), (None, Ok(())), "all known: it can be saved");
    assert!(e.is_dirty() && e.rev() == rev && e.plan().rooms.len() == 5);
    e.step(5.0, &[], Mods::default());
    assert_eq!(e.rev(), rev);

    // A model that never comes does not hold it back for ever.
    let mut e = Editor::ready(crate::ready::find("flat").unwrap());
    (0..25).for_each(|_| e.step(1.0, &[], Mods::default()));
    assert_eq!(e.unfinished(), None);
}

const PLANKS: Tool = Tool::Hollow { layer: Layer::Zone, cut: Cut::Square, up: 0, finish: Some(20), turn: 90 };

#[test]
fn a_floor_is_of_several_finishes_without_a_wall_and_each_is_painted_apart() {
    let mut p = Player::new();
    p.cut(PLANKS, [390, -390], [0, 0]);
    assert_eq!(p.e.refused, None);
    let face = 400 - p.plan().walls[0].thick / 2;
    let z = &p.plan().zones;
    assert_eq!((z.len(), z[0].finish, z[0].turn), (1, Some(20), 90));
    assert_eq!(z[0].points, [[0, -face], [face, -face], [face, 0], [0, 0]]);
    // The next one goes over it where they meet.
    p.cut(Tool::Hollow { layer: Layer::Zone, cut: Cut::Round, up: 0, finish: Some(25), turn: 0 }, [-100, -200], [200, 100]);
    assert_eq!((p.e.refused.as_deref(), p.plan().zones.len()), (None, 2));
    p.tool(Tool::Select);
    p.click([50.0, -50.0, 0.0]);
    assert_eq!(p.e.chosen, Some(Thing::Hollow { layer: Layer::Zone, index: 1 }), "the one that shows");
    let Some(Chosen::Hollow { layer: Layer::Zone, finish: 25, way: 0, .. }) = p.e.view().chosen else { panic!("{:?}", p.e.view().chosen) };
    // R turns its picture, Alt R less.
    assert!(p.e.key(b'R', Mods::default()) && p.e.key(b'R', Mods { alt: true, ..Mods::default() }));
    assert_eq!((p.plan().zones[1].turn, p.plan().zones[0].turn), (60, 90));
    // The brush: that zone alone, then the room around.
    p.tool(Tool::Paint { on: Face::Floor, finish: 33, turn: 45 });
    p.click([300.0, -300.0, 0.0]);
    assert_eq!((p.plan().zones[0].finish, p.plan().zones[0].turn, p.plan().zones[1].finish), (Some(33), 45, Some(25)));
    p.click([-300.0, 300.0, 0.0]);
    assert_eq!((p.plan().rooms[0].floor, p.plan().rooms[0].floor_turn, p.plan().zones[0].finish), (33, 45, Some(33)));
    // Taken up as it is.
    p.tool(Tool::Pick);
    p.click([50.0, -50.0, 0.0]);
    assert_eq!(p.e.tool, Tool::Paint { on: Face::Floor, finish: 25, turn: 60 });
    // Things stand on it, a wall goes through it, and it goes with its room.
    p.put(item(SOFA), [200, -200]);
    assert_eq!((p.e.refused.as_deref(), p.plan().items.len()), (None, 1));
    p.wall([150, -400], [150, 400]);
    assert_eq!((p.plan().rooms.len(), p.plan().zones.len()), (2, 2));
    assert_eq!(Plan::read(&p.plan().write()).unwrap(), *p.plan());
    p.e.chosen = Some(Thing::Hollow { layer: Layer::Zone, index: 0 });
    p.e.command(Do::Delete);
    assert_eq!(p.plan().zones.len(), 1);
}

#[test]
fn the_picture_of_a_wall_a_floor_or_a_ceiling_is_turned_and_stays_so() {
    let mut p = Player::new();
    p.click([0.0, 392.0, 100.0]);
    let Some(Thing::Wall { wall, left }) = p.e.chosen else { panic!("{:?}", p.e.chosen) };
    assert!(p.e.key(b'R', Mods::default()));
    p.e.command(Do::Set { set: Set::Wall { finish: 7 }, live: false });
    assert_eq!(p.plan().walls[wall].coat(left), crate::plan::Coat { finish: 7, turn: 45 }, "another finish goes the same way");
    assert_eq!(p.plan().walls[wall].coat(!left).turn, 0);
    let Some(Chosen::Wall { finish: 7, way: 45, .. }) = p.e.view().chosen else { panic!("{:?}", p.e.view().chosen) };
    // Still so when the wall is cut by another, on both halves.
    p.wall([0, -400], [0, 400]);
    let turned = p.plan().walls.iter().filter(|w| w.left_turn == 45 || w.right_turn == 45).count();
    assert_eq!((turned, p.plan().rooms.len()), (2, 2));
    p.tool(Tool::Select);
    p.e.command(Do::Room { room: 0 });
    p.e.command(Do::Turn { by: 90 });
    p.e.command(Do::Set { set: Set::Way { on: Face::Walls, to: 400 }, live: false });
    let says = p.e.view().rooms[0].clone();
    assert_eq!((says.ways, p.plan().rooms[1].floor_turn), ([90, 0, 40], 0));
    p.e.command(Do::Under { on: true });
    p.e.command(Do::Room { room: 0 });
    assert!(p.e.key(b'R', Mods { shift: true, ..Mods::default() }));
    assert_eq!(p.plan().rooms[0].ceiling_turn, -45);
    // The pot is turned before it is used, and taken up again as it was.
    p.tool(Tool::Paint { on: Face::Wall, finish: 9, turn: 0 });
    assert!(p.e.key(b'R', Mods::default()) && p.e.key(0x1B, Mods::default()) && p.e.key(b'P', Mods::default()));
    assert_eq!(p.e.tool, Tool::Paint { on: Face::Wall, finish: 9, turn: 45 });
}

#[test]
fn the_corners_of_a_mezzanine_go_along_the_stairs() {
    let mut p = Player::upstairs();
    let well = p.plan().wells(1)[0];
    let [low, high] = [f64::min, f64::max].map(|f| [0, 1].map(|k| well.iter().map(|q| q[k]).reduce(f).unwrap() as i32));
    // Started 13 cm out of its side: on it.
    p.cut(HOLE, [high[0] + 13, low[1] + 60], [high[0] + 200, low[1] + 200]);
    assert_eq!(p.e.refused, None);
    let least = |p: &Player| p.plan().above[0].voids[0].points.iter().map(|q| q[0]).min().unwrap();
    assert_eq!(least(&p), high[0]);
    // Moved away, then back near of it.
    let (z, at) = (p.e.base(), [f64::from(high[0]) + 100.0, f64::from(low[1]) + 130.0]);
    p.drag([at[0], at[1], z], [at[0] + 100.0, at[1], z]);
    assert_eq!(least(&p), high[0] + 100);
    p.drag([at[0] + 100.0, at[1], z], [at[0] + 10.0, at[1], z]);
    assert_eq!(least(&p), high[0]);
    // It can go under what comes up, but not where one steps off.
    p.e.command(Do::Delete);
    let off = super::stairs::off(&p.plan().stairs[0], super::stairs::rise(p.plan()))[1] as i32;
    let y = if off > (low[1] + high[1]) / 2 { [low[1] - 60, low[1] + 100] } else { [high[1] - 100, high[1] + 60] };
    p.cut(HOLE, [low[0] + 30, y[0]], [high[0] + 100, y[1]]);
    assert_eq!((p.e.refused.as_deref(), p.plan().above[0].voids.len()), (None, 1));
}

/// Units of our kitchen, near to each other along a wall: their worktops meet without a gap, and
/// things stand on them.
#[test]
fn units_of_a_kitchen_make_a_line_and_take_what_is_put_on_them() {
    let ours = |name: &str| Tool::Item { model: crate::catalogue::all().iter().find(|o| o.model == name).unwrap().key };
    let mut p = Player::new();
    for (name, x) in [("7th_kitchen_base_60_pale", 0.0), ("7th_kitchen_sink_pale", 78.0), ("7th_kitchen_hob_pale", 147.0), ("7th_kitchen_drawers_pale", -68.0)] {
        p.tool(ours(name));
        p.click([x, 355.0, 0.0]);
    }
    let bodies: Vec<_> = p.plan().items.iter().map(|i| p.e.sizes.body(i)).collect();
    let mut sides: Vec<(f64, f64)> = bodies.iter().map(|b| (b.middle()[0] - b.half_along([1.0, 0.0]), b.middle()[0] + b.half_along([1.0, 0.0]))).collect();
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(sides.len(), 4);
    assert!(sides.windows(2).all(|w| (w[0].1 - w[1].0).abs() < 1e-6), "{sides:?}");
    assert!(bodies.iter().all(|b| (b.middle()[1] - bodies[0].middle()[1]).abs() < 1e-6 && b.top() == 90.0));
    // The corner unit ends the line on both walls.
    p.tool(ours("7th_kitchen_corner_pale"));
    p.click([-345.0, 345.0, 0.0]);
    let corner = p.e.sizes.body(p.plan().items.last().unwrap());
    assert_eq!((corner.turn, corner.middle()), (0.0, [-348.0, 348.0]));
    // A tap is put on the worktop, and its size is no question to the game.
    p.tool(ours("7th_kitchen_tap"));
    p.click([0.0, 355.0, 90.0]);
    assert_eq!(p.plan().items.last().unwrap().at[2], 90);
    assert!(p.e.unknown().is_empty(), "{:?}", p.e.unknown());
    // On the wall over them, side by side.
    for x in [0.0, 72.0] {
        p.tool(ours("7th_kitchen_wall_60_pale"));
        p.click([x, 393.0, 180.0]);
    }
    let [.., a, b] = &p.plan().items[..] else { panic!() };
    assert_eq!((b.at[0] - a.at[0], b.at[2], a.at[1]), (60, a.at[2], b.at[1]));
}
