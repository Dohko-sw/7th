//! What of ours moves by itself: the object in hand in the editor, the door of a fridge that is
//! open, what stands on its shelves. Each is a model of ours with one part, turned and moved as any
//! object is. It takes a key only as long as it is there, and never stops a home from being shown:
//! one that fails is left out, with why in the log.

use seventh_house::made::Mesh;
use seventh_house::shape::alone;

use super::*;

/// Of the editor's hand ([`Scene::ghost`]); the others are [`crate::homes`]' own.
pub(crate) const HAND: u64 = 1;

pub(super) struct Mover {
    id: u64,
    /// What it shows: the same for the same look.
    stamp: u64,
    part: Arc<Blocks>,
    mark: u64,
    at: [f32; 3],
    /// Degrees, to the left.
    turn: f32,
    shown: Option<([f32; 3], f32)>,
    bad: bool,
}

/// Different from any part's in a home.
fn mark(id: u64, geo: u64) -> u64 {
    (id ^ 0x3A0E_0000_0000_0000).wrapping_mul(0x100_0000_01B3) ^ geo
}

impl Scene {
    /// Shows a thing of ours there from now on, or moves it; `look` is asked for what it is made of
    /// when `stamp` is not the one before.
    pub(crate) fn mover(&mut self, id: u64, stamp: u64, look: impl FnOnce() -> Mesh, at: [f32; 3], turn: f32) {
        if let Some(m) = self.movers.iter_mut().find(|m| m.id == id && m.stamp == stamp) {
            (m.at, m.turn) = (at, turn);
            return;
        }
        self.still(id);
        let mesh = look();
        if mesh.faces.is_empty() {
            return;
        }
        match Blocks::new(alone(&mesh)) {
            Ok(b) => self.movers.push(Mover { id, stamp, mark: mark(id, b.geo), part: Arc::new(b), at, turn, shown: None, bad: false }),
            Err(why) => tracing::warn!("online: home: a thing of ours that moves is not drawn: {why}"),
        }
    }

    /// It is no longer there.
    pub(crate) fn still(&mut self, id: u64) {
        self.movers.retain(|m| m.id != id);
    }

    /// Whether it is seen.
    pub(crate) fn moves(&self, id: u64) -> bool {
        self.movers.iter().any(|m| m.id == id && m.shown.is_some())
    }

    /// Once a frame, after the walls.
    pub(super) fn movers_step(&mut self, now: u64, g: &mut dyn Game) {
        if self.movers.is_empty() || self.whole.is_empty() {
            return;
        }
        if !self.skins.contains(&Skin::Made) {
            self.skins.insert(Skin::Made);
            self.works.picture(Skin::Made, Skin::Made.picture());
        }
        for k in 0..self.movers.len() {
            if self.movers[k].bad {
                continue;
            }
            if let Err(why) = self.move_one(k, now, g) {
                tracing::warn!("online: home: a thing of ours that moves is left out: {why}");
                let m = &mut self.movers[k];
                // Its cell goes: nothing wants it any more.
                (m.bad, m.mark, m.shown) = (true, 0, None);
            }
        }
    }

    fn move_one(&mut self, k: usize, now: u64, g: &mut dyn Game) -> Result<(), String> {
        let (mark, at, turn) = (self.movers[k].mark, self.movers[k].at, self.movers[k].turn);
        let there = |c: &Cell| c.mark == mark && !matches!(c.phase, Phase::New | Phase::Out | Phase::Leaving { .. });
        let i = match self.cells.iter().position(there) {
            Some(i) => i,
            None => {
                // The walls that come have the keys first.
                let Some(i) = self.spare(false) else { return Ok(()) };
                if !self.works.open(i)? {
                    return self.ask_template(now, g);
                }
                self.works.give(i, self.movers[k].part.clone());
                let c = &mut self.cells[i];
                (c.phase, c.mark, c.at, c.since, c.tries, c.leaving) = (Phase::Loading, mark, at, now, 0, false);
                // As one of `live`'s, it is neither spared nor on its way out with a storey.
                (c.geo, c.live, c.storey, c.seen) = (0, true, 0, false);
                i
            }
        };
        self.cells[i].at = at;
        self.raise(i, now, g)?;
        let c = &mut self.cells[i];
        let Phase::Standing(e) = c.phase else {
            self.movers[k].shown = None;
            return Ok(());
        };
        let m = &mut self.movers[k];
        if !c.seen {
            g.show_object(e, true);
            (c.seen, m.shown) = (true, None);
        }
        if m.shown != Some((at, turn)) {
            g.place_object(e, at, turn, false);
            m.shown = Some((at, turn));
        }
        Ok(())
    }

    /// The marks of their parts: these are not the walls' business.
    pub(super) fn moving(&self) -> HashSet<u64> {
        self.movers.iter().filter(|m| !m.bad).map(|m| m.mark).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{AT, Run};
    use super::*;
    use seventh_house::made::{self, FRIDGE};

    fn fridge(x: i32) -> Item {
        Item { model: FRIDGE, at: [x, 0, 0], turn: 0 }
    }

    /// Keys in the world now, seen or not.
    fn keys(r: &Run) -> usize {
        r.s.cells.iter().filter(|c| matches!(c.phase, Phase::Standing(_))).count()
    }

    #[test]
    fn furniture_of_ours_stands_in_the_walls_and_asks_nothing_of_the_game() {
        let mut r = Run::new();
        let mut p = Plan::default();
        p.items = vec![fridge(0), Item { model: 0x77, at: [200, 0, 0], turn: 0 }, fridge(-200)];
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        assert!(!r.g.models.values().any(|m| *m == FRIDGE), "no object of the game is asked for");
        assert_eq!(r.s.props.len(), 1);
        let parts = r.s.target.as_ref().unwrap().parts.len();
        // One moved: that part alone is made again, and the walls stay.
        let gives = r.works.0.lock().unwrap().gives;
        p.items[0].at[0] = 50;
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        assert_eq!(r.s.target.as_ref().unwrap().parts.len(), parts);
        let again = r.works.0.lock().unwrap().gives - gives;
        assert!((1..=2).contains(&again), "its part, and the one with the boxes: {again}");
    }

    #[test]
    fn one_in_hand_follows_the_pointer_and_leaves_no_key() {
        let mut r = Run::new();
        r.s.show(&Plan::default(), AT);
        r.until(State::Ready, |_| {});
        r.frames(80);
        let before = keys(&r);
        r.s.ghost(FRIDGE, AT, 0.0);
        r.frames(30);
        assert!(r.s.moves(HAND));
        assert_eq!(keys(&r), before + 1);
        let gives = r.works.0.lock().unwrap().gives;
        for n in 1..20 {
            r.s.ghost(FRIDGE, [AT[0] + n as f32, AT[1], AT[2]], 90.0);
            r.frames(1);
        }
        let e = r.s.cells.iter().find(|c| c.live).and_then(|c| if let Phase::Standing(e) = c.phase { Some(e) } else { None }).unwrap();
        assert_eq!(r.g.coords[&e], [AT[0] + 19.0, AT[1], AT[2]]);
        assert_eq!(r.works.0.lock().unwrap().gives, gives, "moved, never made again");
        // An object of the game's instead, then nothing.
        r.s.ghost(0x99, AT, 0.0);
        r.frames(100);
        assert!(!r.s.moves(HAND));
        assert_eq!(keys(&r), before);
        r.s.ghost(made::open(FRIDGE), AT, 0.0);
        r.frames(30);
        r.s.clear();
        r.frames(200);
        assert_eq!((r.s.state(), r.g.existing.len()), (State::Empty, 1), "only the player");
    }

    #[test]
    fn a_plan_that_changes_under_it_neither_hides_nor_keeps_it() {
        let mut r = Run::new();
        r.s.show(&Plan::default(), AT);
        r.until(State::Ready, |_| {});
        r.s.mover(7, 1, || made::mesh(FRIDGE).unwrap().clone(), AT, 0.0);
        r.frames(30);
        let mut p = Plan::default();
        p.items = vec![fridge(40)];
        r.s.show(&p, AT);
        r.until(State::Ready, |_| {});
        r.frames(5);
        assert!(r.s.moves(7) && r.s.cells.iter().any(|c| c.live && c.seen));
        // Another look of the same thing takes its place.
        r.s.mover(7, 2, || made::mesh(made::open(FRIDGE)).unwrap().clone(), AT, 0.0);
        r.frames(100);
        assert!(r.s.moves(7));
        assert_eq!(r.s.cells.iter().filter(|c| c.live && matches!(c.phase, Phase::Standing(_))).count(), 1);
        r.s.still(7);
        r.frames(100);
        assert_eq!(r.s.cells.iter().filter(|c| c.live && matches!(c.phase, Phase::Standing(_))).count(), 0);
        assert_eq!(r.s.state(), State::Ready);
    }

    #[test]
    fn one_that_fails_leaves_the_home_as_it_is() {
        let mut r = Run::new();
        r.s.show(&Plan::default(), AT);
        r.until(State::Ready, |_| {});
        r.works.0.lock().unwrap().refuses = true;
        r.s.ghost(FRIDGE, AT, 0.0);
        r.frames(100);
        assert!(!r.s.moves(HAND));
        assert_eq!(r.s.state(), State::Ready);
    }
}
