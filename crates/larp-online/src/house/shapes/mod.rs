//! Shapes of our own in the title: models under keys of ours, filled with our corners while the
//! title loads them, solid, each wearing one finish. The port of what FasterMP does for a model
//! "by key" (GPL-3.0, `mods/sixm/src/own_models`, by its authors), cut to one part, one picture and
//! boxes, and with one change: a key is never given back, it takes another shape at its next load.
//!
//! Every function called and every place changed is compared with the bytes of build 1.0.2.1
//! first; any difference turns the whole of it off, with a line that says which.

pub(super) mod blocks;
pub(super) mod bounds;
pub(crate) mod doors;
mod fit;
mod hook;
pub(super) mod indoors;
mod keys;
mod live;
mod mem;
mod patch;
mod picture;
pub(crate) mod rooms;
pub(super) mod signals;
mod solid;

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use seventh_house::finish::Picture;
use seventh_house::shape::Skin;

pub(super) use blocks::{Blocks, Made, Room, drawn_as};
#[cfg(test)]
pub(super) use blocks::tests::{places, stock};
use hook::Seen;

pub(super) const CELLS: usize = hook::CELLS;
pub(super) const TEMPLATE: u64 = keys::TEMPLATE;

/// What the scene asks of the title for the walls: a few cells, each a key that takes one part
/// after another.
pub(super) trait Works {
    fn supported(&mut self) -> Result<(), String>;
    fn key(&self, cell: usize) -> u64;
    /// `Ok(false)`: the template is not known yet; it must be asked for.
    fn open(&mut self, cell: usize) -> Result<bool, String>;
    /// What an open cell that is out takes at its next load.
    fn give(&mut self, cell: usize, blocks: Arc<Blocks>);
    fn picture(&mut self, skin: Skin, picture: Picture);
    /// A new frame: what is counted by frame starts again.
    fn frame(&mut self, now: u64);
    /// The model is loaded: its boxes, its collision, its picture. `Ok(false)`: not all of it yet.
    fn dress(&mut self, cell: usize) -> Result<bool, String>;
    /// For the log, when a load does not end.
    fn how_far(&self, cell: usize) -> String;
    /// It is still as `dress` left it.
    fn dressed(&self, cell: usize) -> bool;
    /// Nothing uses the model any more: whether it is out.
    fn out(&mut self, cell: usize) -> Result<bool, String>;
    /// The template's corners, known once a model of ours was loaded: blocks are made over them.
    fn stock(&self) -> Option<Arc<[u8]>>;
    /// Other corners and faces of the same counts in a dressed model, that nothing sent to the card
    /// may still draw. After an error it may hold half of each.
    fn rewrite(&mut self, cell: usize, made: &Made) -> Result<(), String>;
}

static IMAGE: OnceLock<(usize, usize)> = OnceLock::new();

/// Where the title is. Nothing is read or changed yet.
pub(super) fn at(base: usize, size: usize) {
    let _ = IMAGE.set((base, size));
}

/// Checks everything this uses and puts the two hooks in, the first time; says once in the log
/// what came of it.
pub(super) fn supported() -> Result<(), String> {
    static ANSWER: OnceLock<Result<(), String>> = OnceLock::new();
    ANSWER
        .get_or_init(|| {
            let &(base, size) = IMAGE.get().ok_or("the title is not known")?;
            let r = check(base, size).and_then(|()| hook::install(base, size));
            match &r {
                Ok(()) => tracing::info!("online: home: shapes on: every site is build 1.0.2.1's, both hooks are in"),
                Err(why) => tracing::warn!("online: home: shapes off, nothing changed in the title: {why}"),
            }
            r
        })
        .clone()
}

const CODE_END: usize = 0x5F4_0966;
const DATA_END: usize = 0xABC_D218;

fn check(base: usize, size: usize) -> Result<(), String> {
    if size < DATA_END {
        return Err("the title's image is smaller than build 1.0.2.1's".into());
    }
    // All of them are only called.
    let sites = keys::SITES.iter().chain(&picture::SITES).chain([&&solid::MAKE_ARCHETYPE]);
    if let Some(s) = sites.copied().find(|s| !s.callable(base)) {
        return Err(format!("{} is not what build 1.0.2.1 has there", s.name));
    }
    hook::sites_hold(base)?;
    let code = base + 0x1000..base + CODE_END;
    if !solid::vtables_hold(base, code.clone()) || !picture::vtables_hold(base, code) {
        return Err("a table of the title's is not where build 1.0.2.1 has it".into());
    }
    if crate::clothes::Held::take(base).is_none() {
        return Err("the title's lock is not what build 1.0.2.1 has".into());
    }
    Ok(())
}

#[derive(Default)]
struct Cell {
    made: Option<keys::Made>,
    blocks: Option<Arc<Blocks>>,
    bound: Option<solid::Bound>,
    /// The drawable it was dressed as, and its picture.
    worn: Option<(usize, picture::Worn)>,
    /// Where the corners and the faces of that drawable are written ([`live`]).
    spots: Option<[live::Spot; 2]>,
}

/// [`Works`] in the title itself.
#[derive(Default)]
pub(crate) struct Title {
    base: usize,
    cells: Vec<Cell>,
    /// Pictures that wait to be made, and the views of those made.
    pictures: HashMap<Skin, Picture>,
    views: HashMap<Skin, usize>,
    old: solid::Old,
    now: u64,
    freed_at: u64,
    /// A picture is made this frame already: each takes some milliseconds.
    drew: bool,
    /// A key could not be made half way: none is tried again.
    broken: Option<String>,
    told: bool,
    /// Failures the log has whole.
    said: std::collections::HashSet<String>,
    crowded: bool,
}

/// Memory as it is, for the log.
fn words(from: usize, len: usize) -> String {
    let word = |i: usize| mem::get::<u64>(from + i).map_or("?".into(), |v| format!("{v:x}"));
    (0..len).step_by(8).map(word).collect::<Vec<_>>().join(" ")
}

impl Title {
    /// `step`: what it was at when it failed.
    fn put_on(&mut self, cell: usize, step: &mut &'static str) -> Result<bool, String> {
        let base = self.base;
        let c = &mut self.cells[cell];
        let (Some(made), Some(blocks)) = (c.made, c.blocks.clone()) else { return Err("a cell without its key".into()) };
        let Some(drawable) = made.drawable(base) else { return Ok(false) };
        let (seen, length) = hook::seen(cell);
        if seen != Seen::Whole {
            // The slot is filled inside the title's place: what it shows by now is the outcome.
            return Err(format!("our corners did not go in: {}", seen.text()));
        }
        let Some(&view) = self.views.get(&blocks.skin) else {
            if self.drew {
                return Ok(false);
            }
            self.drew = true;
            let p = self.pictures.get(&blocks.skin).ok_or("a finish without its picture")?;
            *step = "the making of the picture";
            let start = std::time::Instant::now();
            let view = picture::make(base, self.views.len(), p)?;
            let side = p.side;
            self.pictures.remove(&blocks.skin);
            self.views.insert(blocks.skin, view);
            tracing::info!(
                "online: home: picture {} made for {:?}: {} px in {:.1} ms",
                self.views.len(),
                blocks.skin,
                side,
                start.elapsed().as_secs_f32() * 1000.0
            );
            return Ok(false);
        };
        c.spots = None;
        *step = "the boxes";
        let fitted = fit::fit(base..base + CODE_END.max(DATA_END), made.info, drawable, &blocks, length)?;
        *step = "the collision";
        if !blocks.solids.is_empty() {
            if c.bound.is_none() {
                c.bound = Some(solid::Bound::new(base, &blocks).ok_or("its collision could not be built")?);
            }
            solid::install(base, made.info, drawable, c.bound.as_mut().expect("just made"))?;
        }
        *step = "the picture";
        // Still there: what was before it is known, and is not read again as the template's.
        if !c.worn.is_some_and(|(d, w)| d == drawable && w.holds()) {
            c.worn = Some((drawable, picture::wear(base, drawable, view)?));
        }
        if !std::mem::replace(&mut self.told, true) {
            tracing::info!("online: home: the first shape is loaded, fitted, solid and wears its picture ({fitted})");
        }
        Ok(true)
    }
}

impl Works for Title {
    fn supported(&mut self) -> Result<(), String> {
        supported()?;
        self.base = IMAGE.get().map_or(0, |i| i.0);
        Ok(())
    }

    fn key(&self, cell: usize) -> u64 {
        keys::key(cell)
    }

    fn open(&mut self, cell: usize) -> Result<bool, String> {
        while self.cells.len() <= cell {
            self.cells.push(Cell::default());
        }
        if self.cells[cell].made.is_some() {
            return Ok(true);
        }
        if let Some(why) = &self.broken {
            return Err(why.clone());
        }
        if !keys::template_known(self.base)? {
            return Ok(false);
        }
        match keys::make(self.base, cell) {
            Ok(made) => {
                hook::route(cell, made.slot);
                if keys::made() == 1 {
                    tracing::info!("online: home: the title knows our first key, on its slot {}", made.slot);
                }
                self.cells[cell].made = Some(made);
                Ok(true)
            }
            Err(why) => {
                let why = format!("key {} was not made: {why}", cell + 1);
                self.broken = Some(why.clone());
                Err(why)
            }
        }
    }

    fn give(&mut self, cell: usize, blocks: Arc<Blocks>) {
        hook::give(cell, blocks.clone());
        self.cells[cell].blocks = Some(blocks);
    }

    fn picture(&mut self, skin: Skin, picture: Picture) {
        if !self.views.contains_key(&skin) {
            self.pictures.insert(skin, picture);
        }
    }

    fn frame(&mut self, now: u64) {
        (self.now, self.drew) = (now, false);
        if now.saturating_sub(self.freed_at) >= 5_000 {
            self.freed_at = now;
            let left = self.old.free(self.base, now);
            if left >= 200 && !std::mem::replace(&mut self.crowded, true) {
                tracing::warn!("online: home: {left} old collisions are still held by the title: their memory is not given back");
            }
        }
    }

    fn dress(&mut self, cell: usize) -> Result<bool, String> {
        let mut step = "its load";
        let r = self.put_on(cell, &mut step);
        r.map_err(|why| {
            let why = format!("{step} of a part: {why}");
            // All there is to know of it, once.
            if self.said.insert(why.clone()) {
                let (cell_no, base) = (cell + 1, self.base);
                let made = self.cells.get(cell).and_then(|c| c.made);
                let (info, drawable) = made.map_or((0, 0), |m| (m.info, m.drawable(base).unwrap_or(0)));
                tracing::warn!(
                    "online: home: {why} | key {cell_no}, {}, title at {base:#x}, info {info:#x}: {}; drawable {drawable:#x}: {}{}",
                    self.how_far(cell),
                    words(info, 0xC0),
                    words(drawable, 0xD8),
                    picture::way(drawable)
                );
            }
            why
        })
    }

    fn how_far(&self, cell: usize) -> String {
        let c = &self.cells[cell];
        let there = c.made.is_some_and(|m| m.drawable(self.base).is_some());
        let worn = if c.worn.is_some() { "dressed, but no object was made of it" } else { "not dressed" };
        format!("{}, its slot {}, {worn}", hook::seen(cell).0.text(), if there { "filled" } else { "empty" })
    }

    fn dressed(&self, cell: usize) -> bool {
        let c = &self.cells[cell];
        c.worn.is_some_and(|(d, w)| c.made.is_some_and(|m| m.drawable(self.base) == Some(d)) && w.holds())
    }

    fn out(&mut self, cell: usize) -> Result<bool, String> {
        let c = &mut self.cells[cell];
        let Some(made) = c.made else { return Ok(true) };
        if let Some((drawable, worn)) = c.worn {
            // Only on the shape it was put on: another may lie there by now.
            if made.drawable(self.base) == Some(drawable) {
                worn.off(self.base)?;
            }
            c.worn = None;
        }
        c.spots = None;
        if !made.out(self.base)? {
            return Ok(false);
        }
        if let Some(b) = c.bound.take() {
            self.old.keep(self.now, b);
        }
        Ok(true)
    }

    fn stock(&self) -> Option<Arc<[u8]>> {
        hook::stock()
    }

    fn rewrite(&mut self, cell: usize, made: &Made) -> Result<(), String> {
        if !self.dressed(cell) {
            return Err("a part is no longer as it was dressed".into());
        }
        let title = live::At::new(self.base)?;
        let c = &mut self.cells[cell];
        let spots = match c.spots {
            Some(s) => s,
            None => {
                let drawable = c.worn.map(|w| w.0).ok_or("a part that is not dressed")?;
                let corners = fit::corners_of(drawable)?.1;
                let find = |[c, f]: [(usize, &[u8]); 2]| {
                    if c.0 != corners {
                        return Err("the loaded model has other corners than those of its load".to_owned());
                    }
                    Ok([live::Spot::find(c.0, c.1)?, live::Spot::find(f.0, f.1)?])
                };
                *c.spots.insert(hook::handed(cell, find).ok_or("its load did not come whole")??)
            }
        };
        spots[0].write(&title, &made.corners)?;
        spots[1].write(&title, &made.faces)
    }
}

impl Drop for Title {
    fn drop(&mut self) {
        // The title may still use them.
        self.cells.iter_mut().filter_map(|c| c.bound.take()).for_each(std::mem::forget);
        self.old.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_another_build_everything_stays_off_and_the_first_difference_is_named() {
        assert!(check(0x10_0000, 0x1000).unwrap_err().contains("smaller"));
        let image = vec![0u8; DATA_END];
        let why = check(image.as_ptr() as usize, image.len()).unwrap_err();
        assert!(why.contains("the model lookup"), "{why}");
        assert!(image.iter().all(|&b| b == 0), "nothing written");
    }
}
