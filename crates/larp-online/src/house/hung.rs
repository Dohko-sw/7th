//! The leaves of the doors inside a home one visits ([`seventh_house::shape::doors`]): objects of
//! their own, turned around their hinges each frame.
//!
//! The model of a leaf is a key like a part of the walls is, held by an object of its own that
//! nobody sees; each door's objects are made from it. A leaf is solid while it is still, and only
//! once the player is not in its way: it goes through them, and never pushes them.

use std::collections::BTreeMap;

use seventh_house::shape::doors::Leaf;

use super::*;

/// From open to closed.
const SWING_MS: u64 = 350;
/// Objects asked for in one frame.
const ASKED_A_FRAME: usize = 6;
/// The leaves are waited for this long once the walls stand; then the doors are drawn open.
pub(super) const PATIENCE_MS: u64 = 5_000;
/// So near to a leaf a body is in its way: half of one, and a little.
const BODY: f32 = 0.38;
/// Half as tall as one, around its middle.
const TALL: f32 = 1.0;
/// Without the hinges the scene of a session goes on after so many failures.
pub(super) const FAILS: u32 = 2;

/// An object: a leaf, or the handle of one.
struct Piece {
    leaf: usize,
    /// How far from the hinge it is.
    far: f32,
    /// A leaf is what one bumps into.
    wood: bool,
    /// Of the part it is made from.
    mark: u64,
    coming: Coming,
    tries: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Turn {
    /// From so much open, since then.
    Going { from: f32, since: u64 },
    /// As it is to be, but not solid: someone is in its way.
    Waits,
    Still,
}

struct Side {
    turn: Turn,
    /// How much it is open, and whether it is to be.
    open: f32,
    to: bool,
}

#[derive(Default)]
pub(super) struct Hung {
    at: [f32; 3],
    pub(super) leaves: Vec<Leaf>,
    sides: Vec<Side>,
    pieces: Vec<Piece>,
    /// Doors drawn open in the walls.
    drawn: usize,
    models: usize,
    seen: bool,
    looked: u64,
    /// One was seen to move: said once in the log.
    said: bool,
}

/// How a door is to be: as it was moved, else as the plan has it.
fn is_open(l: &Leaf, moved: &BTreeMap<u16, bool>) -> bool {
    moved.get(&l.door).copied().unwrap_or(!l.starts_shut)
}

fn eased(p: f32) -> f32 {
    p * p * (3.0 - 2.0 * p)
}

impl Hung {
    /// `marks`: of the parts of its models.
    pub(super) fn new(at: [f32; 3], leaves: Vec<Leaf>, drawn: usize, marks: &[u64]) -> Hung {
        let wood = leaves.iter().enumerate().map(|(i, l)| (i, 0.0, true, l.model));
        let handles = leaves.iter().enumerate().filter_map(|(i, l)| l.handle.map(|(m, far)| (i, far, false, m)));
        let piece = |(leaf, far, wood, model): (usize, f32, bool, usize)| Piece { leaf, far, wood, mark: marks[model], coming: Coming::Waiting, tries: 0 };
        let pieces = wood.chain(handles).map(piece).collect();
        let sides = leaves.iter().map(|_| Side { turn: Turn::Waits, open: 0.0, to: false }).collect();
        Hung { at, leaves, sides, pieces, drawn, models: marks.len(), ..Hung::default() }
    }

    /// Every leaf stands; a handle that does not come is left out.
    pub(super) fn stands(&self) -> bool {
        self.pieces.iter().all(|p| matches!(p.coming, Coming::Standing(_)) || !p.wood && p.coming == Coming::Bad)
    }

    pub(super) fn objects(self) -> impl Iterator<Item = Coming> {
        self.pieces.into_iter().map(|p| p.coming)
    }

    /// In place of those drawn in the walls before.
    pub(super) fn reveal(&mut self, g: &mut dyn Game) {
        self.seen = true;
        for p in &self.pieces {
            if let Coming::Standing(e) = p.coming {
                g.show_object(e, true);
            }
        }
        if !self.leaves.is_empty() || self.drawn > 0 {
            let doors: HashSet<u16> = self.leaves.iter().map(|l| l.door).collect();
            tracing::info!("online: home: doors: {} that move, {} object(s) of {} model(s); {} drawn open for want of keys", doors.len(), self.pieces.len(), self.models, self.drawn);
        }
    }

    /// Where a piece is, and the way it goes in radians.
    fn place(&self, p: &Piece) -> ([f32; 3], f32) {
        let (l, open) = (&self.leaves[p.leaf], self.sides[p.leaf].open);
        let at = l.at(open, p.far);
        (std::array::from_fn(|k| self.at[k] + at[k]), l.way(open))
    }

    /// Whether the player's body is where this leaf is.
    fn is_in_the_way(&self, i: usize, body: Option<[f32; 3]>) -> bool {
        let (Some(b), l) = (body, &self.leaves[i]) else { return false };
        let (sin, cos) = l.way(self.sides[i].open).sin_cos();
        let d: [f32; 3] = std::array::from_fn(|k| b[k] - self.at[k] - l.hinge[k]);
        let (along, aside) = (d[0] * cos + d[1] * sin, d[1] * cos - d[0] * sin);
        (-BODY..l.reach + BODY).contains(&along) && aside.abs() < BODY && (-TALL..l.tall + TALL).contains(&d[2])
    }

    /// One frame: `key` has the model of a part that stands. Why the leaves cannot be, if they cannot.
    pub(super) fn step(&mut self, now: u64, g: &mut dyn Game, moved: &BTreeMap<u16, bool>, key: impl Fn(u64) -> Option<u64>) -> Result<(), String> {
        self.raise(now, g, key)?;
        let body = g.player_ped().and_then(|p| g.coords(p));
        for i in 0..self.leaves.len() {
            let to = is_open(&self.leaves[i], moved);
            let s = &mut self.sides[i];
            let whole = if to { 1.0 } else { 0.0 };
            if !self.seen {
                // Nobody saw it yet: as it is to be.
                if (s.open, s.to) != (whole, to) {
                    (s.open, s.to) = (whole, to);
                    self.put(i, false, g);
                }
                continue;
            }
            if s.to != to {
                (s.to, s.turn) = (to, Turn::Going { from: s.open, since: now });
                self.put(i, false, g);
            }
            let s = &mut self.sides[i];
            if let Turn::Going { from, since } = s.turn {
                let part = (now.saturating_sub(since) as f32 / SWING_MS as f32).min(1.0);
                s.open = from + (whole - from) * eased(part);
                if part >= 1.0 {
                    (s.open, s.turn) = (whole, Turn::Waits);
                }
                self.pose(i, g);
            }
            if self.sides[i].turn == Turn::Waits && !self.is_in_the_way(i, body) {
                self.sides[i].turn = Turn::Still;
                self.put(i, true, g);
                self.say(i, g);
            }
        }
        Ok(())
    }

    fn raise(&mut self, now: u64, g: &mut dyn Game, key: impl Fn(u64) -> Option<u64>) -> Result<(), String> {
        let look = now.saturating_sub(self.looked) >= LOOK_EVERY_MS;
        if look {
            self.looked = now;
        }
        let mut asked = 0;
        for n in 0..self.pieces.len() {
            let (at, _) = self.place(&self.pieces[n]);
            let (seen, turn) = (self.seen, self.sides[self.pieces[n].leaf].turn);
            let p = &mut self.pieces[n];
            match p.coming {
                Coming::Waiting if asked < ASKED_A_FRAME => {
                    if let Some(ticket) = key(p.mark).and_then(|k| g.start_object(k, at)) {
                        p.coming = Coming::Making(ticket);
                        asked += 1;
                    }
                }
                Coming::Making(ticket) => match g.poll_ped(ticket) {
                    PedTask::Done(e) => {
                        p.coming = Coming::Standing(e);
                        let solid = p.wood && seen && turn == Turn::Still;
                        self.set(n, solid, g);
                    }
                    PedTask::Refused if p.tries + 1 < TRIES => (p.coming, p.tries) = (Coming::Waiting, p.tries + 1),
                    PedTask::Refused if p.wood => return Err("the game refused the leaf of a door".into()),
                    PedTask::Refused => p.coming = Coming::Bad,
                    PedTask::Waiting => {}
                },
                Coming::Standing(e) if look && !g.entity_exists(e) => {
                    tracing::info!("online: home: a door was taken away by the game: made again");
                    p.coming = Coming::Waiting;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn of(&self, leaf: usize) -> impl Iterator<Item = usize> + use<> {
        let those: Vec<usize> = (0..self.pieces.len()).filter(|&n| self.pieces[n].leaf == leaf).collect();
        those.into_iter()
    }

    fn set(&self, piece: usize, solid: bool, g: &mut dyn Game) {
        let (p, (at, way)) = (&self.pieces[piece], self.place(&self.pieces[piece]));
        if let Coming::Standing(e) = p.coming {
            g.place_object(e, at, way.to_degrees(), solid && p.wood);
            if !self.seen {
                g.show_object(e, false);
            }
        }
    }

    fn put(&self, leaf: usize, solid: bool, g: &mut dyn Game) {
        self.of(leaf).for_each(|n| self.set(n, solid, g));
    }

    fn pose(&self, leaf: usize, g: &mut dyn Game) {
        for n in self.of(leaf) {
            if let (Coming::Standing(e), (at, way)) = (self.pieces[n].coming, self.place(&self.pieces[n])) {
                g.pose_object(e, at, [0.0, 0.0, way]);
            }
        }
    }

    /// The first that moved, as it was asked for and as the game has it.
    fn say(&mut self, leaf: usize, g: &mut dyn Game) {
        let l = self.leaves[leaf];
        if self.said || self.sides[leaf].to != l.starts_shut {
            return;
        }
        self.said = true;
        let Some((n, Coming::Standing(e))) = self.of(leaf).next().map(|n| (n, self.pieces[n].coming)) else { return };
        let (at, way) = self.place(&self.pieces[n]);
        let (has, turn) = (g.coords(e), g.rotation(e).map(|r| r[2]));
        tracing::info!("online: home: door {} moved: its hinge asked at {at:.2?} and {way:.2} rad, the game has it at {has:.2?} and {turn:.2?}", l.door);
    }
}

impl Scene {
    /// The doors someone opened or closed, by their numbers: those of the plan shown that move go
    /// there by themselves.
    pub fn swing(&mut self, moved: &BTreeMap<u16, bool>) {
        if self.moved != *moved {
            self.moved.clone_from(moved);
        }
    }

    /// The leaves that move, as the plan has them, from its middle.
    pub fn leaves(&self) -> &[Leaf] {
        if self.hung.seen { &self.hung.leaves } else { &[] }
    }

    /// The doors stand open in the walls from now on.
    pub(super) fn unhang(&mut self, why: &str) {
        self.unhung += 1;
        self.no_hinges = true;
        tracing::warn!("online: home: the doors do not move, they are drawn open: {why}");
        if let Some(h) = self.coming.take() {
            self.drop_hung(h);
        }
        let Some(t) = &mut self.target else { return };
        t.parts.truncate(t.walls);
        t.storeys.truncate(t.walls);
        let plain = Show { view: View { hung: false, ..t.show.view.clone() }, ..t.show.clone() };
        self.want.get_or_insert(plain);
    }

    pub(super) fn drop_hung(&mut self, h: Hung) {
        h.objects().for_each(|c| self.doom(c));
    }

    pub(super) fn hung_step(&mut self, now: u64, g: &mut dyn Game) {
        if self.hung.leaves.is_empty() && self.coming.is_none() {
            return;
        }
        let stands = |mark: u64| self.cells.iter().position(|c| c.mark == mark && matches!(c.phase, Phase::Standing(_)));
        let key = |mark: u64| stands(mark).map(|i| self.works.key(i));
        let mut hung = std::mem::take(&mut self.hung);
        let mut coming = self.coming.take();
        // Those that stand and lose one later go without.
        let _ = hung.step(now, g, &self.moved, key);
        let failed = coming.as_mut().and_then(|c| c.step(now, g, &self.moved, key).err());
        (self.hung, self.coming) = (hung, coming);
        if let Some(why) = failed {
            self.unhang(&why);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{AT, Run};
    use super::*;
    use seventh_house::plan::{Opening, Wall};

    /// A wall from the south to the north with two doors, open to the west and closed, 1 and 2.
    fn plan() -> Plan {
        let mut p = Plan::default();
        p.walls.push(Wall { a: [0, -400], b: [0, 400], thick: 10, ..Wall::default() });
        let door = Opening { wall: 4, at: 300, wide: 90, high: 210, swing: Some(0), ..Opening::default() };
        p.openings.extend([door, Opening { at: 500, shut: true, ..door }]);
        p
    }

    fn view() -> View {
        View { hung: true, ..View::default() }
    }

    fn shown(plan: &Plan) -> Run {
        let mut r = Run::new();
        r.g.making_takes = 2;
        r.s.show_as(plan, AT, &view());
        r.until(State::Ready, |_| {});
        r.frames(2);
        r
    }

    fn leaf(r: &Run, door: u16) -> Entity {
        let h = &r.s.hung;
        let p = h.pieces.iter().find(|p| p.wood && h.leaves[p.leaf].door == door).unwrap();
        if let Coming::Standing(e) = p.coming { e } else { panic!("{:?}", p.coming) }
    }

    /// Where its free edge is, in centimetres from the plan's middle, and whether one bumps into it.
    /// Posed each frame in radians, it is put in its place in degrees.
    fn edge(r: &Run, door: u16) -> ([i32; 2], bool) {
        let e = leaf(r, door);
        let way = if r.g.placed[&e] { r.g.headings[&e].to_radians() } else { r.g.rotations[&e][2] };
        let at = r.g.coords[&e];
        let reach = r.s.leaves()[0].reach;
        ([at[0] - AT[0] + way.cos() * reach, at[1] - AT[1] + way.sin() * reach].map(|m| (m * 100.0).round() as i32), r.g.placed[&e])
    }

    fn moved(r: &mut Run, door: u16, open: bool) {
        let mut all = r.s.moved.clone();
        all.insert(door, open);
        r.s.swing(&all);
    }

    #[test]
    fn leaves_stand_as_drawn_and_swing_softly() {
        let mut r = shown(&plan());
        assert_eq!(r.s.leaves().len(), 2);
        // Hinged 45 cm to the south of their middle: one to the west, the other across.
        assert_eq!(edge(&r, 1), ([-93, -145], true));
        assert_eq!(edge(&r, 2), ([-5, 143], true));
        // Their models are in nobody's way.
        let hinges: Vec<Entity> = r.s.cells.iter().filter(|c| c.hinge).map(|c| if let Phase::Standing(e) = c.phase { e } else { panic!() }).collect();
        assert!(hinges.len() == 2 && hinges.iter().all(|e| r.g.unseen.contains(e) && !r.g.placed[e]));
        moved(&mut r, 1, false);
        let (e, mut ways) = (leaf(&r, 1), vec![]);
        for _ in 0..40 {
            r.frames(1);
            if let Some(turn) = r.g.rotations.get(&e).filter(|_| !r.g.placed[&e]) {
                ways.push(turn[2]);
            }
        }
        assert!((18..=24).contains(&ways.len()), "{} frames", ways.len());
        let steps: Vec<f32> = ways.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        assert!(steps.iter().all(|s| *s < 0.12) && steps[1] < 0.03, "{steps:?}");
        assert_eq!(edge(&r, 1), ([-5, -57], true));
        // Turned back half way, from where it is.
        moved(&mut r, 1, true);
        r.frames(11);
        let half = r.g.rotations[&e][2];
        moved(&mut r, 1, false);
        r.frames(1);
        assert!((r.g.rotations[&e][2] - half).abs() < 0.1);
        r.frames(40);
        assert_eq!(edge(&r, 1), ([-5, -57], true));
        r.s.clear();
        r.frames(100);
        assert_eq!((r.s.state(), r.g.existing.len()), (State::Empty, 1), "only the player");
    }

    #[test]
    fn who_comes_in_later_finds_them_as_they_were_left() {
        let mut r = Run::new();
        r.s.show_as(&plan(), AT, &view());
        moved(&mut r, 1, false);
        moved(&mut r, 2, true);
        r.until(State::Ready, |r| assert!(r.s.sides_of().iter().all(|t| !matches!(t, Turn::Going { .. }))));
        r.frames(2);
        assert_eq!((edge(&r, 1), edge(&r, 2)), (([-5, -57], true), ([-93, 55], true)));
    }

    #[test]
    fn a_leaf_goes_through_who_stands_in_its_way_and_is_solid_once_they_left() {
        let mut r = shown(&plan());
        let me = r.g.player.unwrap();
        r.g.coords.insert(me, [AT[0], AT[1] - 1.0, AT[2] + 1.0]);
        moved(&mut r, 1, false);
        r.frames(200);
        assert_eq!(edge(&r, 1), ([-5, -57], false));
        assert!(r.g.coords[&me] == [AT[0], AT[1] - 1.0, AT[2] + 1.0], "nobody is moved");
        r.g.coords.insert(me, [AT[0] + 0.6, AT[1] - 1.0, AT[2] + 1.0]);
        r.frames(1);
        assert_eq!(edge(&r, 1), ([-5, -57], true));
        // Above it, on another storey.
        r.g.coords.insert(me, [AT[0], AT[1] - 1.0, AT[2] + 4.05]);
        moved(&mut r, 1, true);
        r.frames(40);
        moved(&mut r, 1, false);
        r.frames(40);
        assert!(edge(&r, 1).1);
    }

    #[test]
    fn leaves_that_do_not_come_leave_the_doors_drawn_open() {
        let mut r = Run::new();
        let walls = shape::doors::build_hung(&plan(), DOOR_MODELS).0.parts.len() as u64;
        // The key of the first model.
        r.g.unknown_models.insert(0x5A00 + walls);
        for visit in 0..3 {
            let begin = r.now;
            r.s.show_as(&plan(), AT, &view());
            r.until(State::Ready, |r| r.s.show_as(&plan(), AT, &view()));
            let waited = r.now - begin;
            assert_eq!(waited > PATIENCE_MS, visit < FAILS as u64, "visit {visit}: {waited} ms");
            assert!(r.s.leaves().is_empty());
            assert_eq!(r.s.target.as_ref().unwrap().parts.len(), shape::build(&plan()).parts.len());
            r.s.clear();
            r.frames(100);
            assert_eq!(r.g.existing.len(), 1);
        }
    }

    #[test]
    fn a_leaf_the_game_takes_away_is_made_again_as_it_was() {
        let mut r = shown(&plan());
        moved(&mut r, 1, false);
        r.frames(40);
        r.g.existing.remove(&leaf(&r, 1));
        r.frames(60);
        assert!(r.g.existing.contains(&leaf(&r, 1)));
        assert_eq!(edge(&r, 1), ([-5, -57], true));
    }

    #[test]
    fn a_model_the_game_takes_away_comes_back_and_the_doors_stay_on_their_hinges() {
        let mut r = shown(&plan());
        for _ in 0..2 {
            let hinge = r.s.cells.iter().position(|c| c.hinge).unwrap();
            let Phase::Standing(e) = r.s.cells[hinge].phase else { panic!() };
            r.g.existing.remove(&e);
            r.g.making_takes = 400;
            r.frames(1_000);
            assert!(matches!(r.s.cells[hinge].phase, Phase::Standing(new) if new != e && r.g.unseen.contains(&new)));
            assert_eq!((r.s.state(), r.s.leaves().len(), edge(&r, 1)), (State::Ready, 2, ([-93, -145], true)));
        }
    }

    #[test]
    fn another_plan_changes_the_leaves_all_at_once_and_an_editor_has_none() {
        let mut r = shown(&plan());
        let old = [leaf(&r, 1), leaf(&r, 2)];
        let mut p = plan();
        p.openings.pop();
        r.s.show_as(&p, AT, &view());
        r.until(State::Ready, |r| assert!(!r.s.leaves().is_empty()));
        assert_eq!(r.s.leaves().len(), 1);
        r.frames(3);
        assert!(old.iter().all(|e| !r.g.existing.contains(e)) && r.g.existing.contains(&leaf(&r, 1)));
        // Another object in it touches no door.
        let kept = leaf(&r, 1);
        p.items.push(Item { model: 0x77, at: [100, 0, 0], turn: 0 });
        r.s.show_as(&p, AT, &view());
        r.until(State::Ready, |_| {});
        assert_eq!(leaf(&r, 1), kept);
        r.s.show_as(&p, AT, &View { open: true, ..View::default() });
        r.until(State::Ready, |_| {});
        assert!(r.s.leaves().is_empty());
        r.frames(100);
        assert!(!r.g.existing.contains(&kept) && r.s.cells.iter().all(|c| !c.hinge || c.phase != Phase::Loading));
    }

    #[test]
    fn a_plan_of_many_finishes_keeps_its_last_doors_drawn() {
        let mut p = Plan::default();
        // Each face of another finish, and doors of as many looks.
        for n in 0..14 {
            let x = -330 + n * 50;
            p.walls.push(Wall { a: [x, -400], b: [x, 400], thick: 8, left: (20 + n * 2) as u8, right: (21 + n * 2) as u8, ..Wall::default() });
            for (k, at) in [150, 400].into_iter().enumerate() {
                let wide = 70 + (n % 7) * 2 + k as i32 * 20;
                p.openings.push(Opening { wall: 4 + n as usize, at, wide, high: 210, leaf: Some(n as u8), swing: Some(0), ..Opening::default() });
            }
        }
        let (walls, hung) = hang(&p);
        let (most, all) = shape::doors::build_hung(&p, usize::MAX);
        println!("{} + {} of {} + {}", walls.parts.len(), hung.models.len(), most.parts.len(), all.models.len());
        assert!(walls.parts.len() + hung.models.len() <= CELLS / 2 && hung.models.len() <= DOOR_MODELS);
        assert!(hung.drawn > 0 && hung.drawn < 28 && hung.models.len() > 2, "{}", hung.drawn);
    }

    /// With our kitchens and bathrooms, a fridge open, and the walls of before still there.
    #[test]
    fn the_ready_made_interiors_keep_all_their_doors_and_keys_to_spare() {
        let mut most = 0;
        for m in seventh_house::ready::MODELS {
            let plan = m.plan(Size::guess_of);
            let fridge = floors(&plan).find_map(|(n, _, items, _)| items.iter().position(|i| made::open(i.model) != i.model).map(|i| (n, i)));
            let show = Show { plan: plan.clone(), at: AT, view: View { ajar: fridge, ..view() } };
            let (walls, hung) = hang(&show.drawn());
            let shut = hang(&plan).0;
            let keys = walls.parts.len() + hung.models.len();
            println!("{}: {} + {} keys, {} leaves, fridge {fridge:?}", m.key, walls.parts.len(), hung.models.len(), hung.leaves.len());
            assert!(hung.drawn == 0 && walls.parts.len() == shut.parts.len(), "{}", m.key);
            most = most.max(keys);
        }
        // Twice, for one in place of the other, those kept unseen, and what moves by itself.
        assert!(2 * most + SPARED + 4 <= CELLS, "{most}");
    }

    impl Scene {
        fn sides_of(&self) -> Vec<Turn> {
            self.hung.sides.iter().chain(self.coming.iter().flat_map(|c| &c.sides)).map(|s| s.turn).collect()
        }
    }
}
