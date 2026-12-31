//! Small colour photos for the menus, in one process-wide sheet of cells.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The size of a photo, in pixels.
pub const WIDE: usize = 320;
pub const TALL: usize = 200;
pub const BYTES: usize = WIDE * TALL * 4;
/// The side of the texture that holds every photo.
pub const SHEET: u32 = 2048;
const ACROSS: usize = SHEET as usize / WIDE;
pub const CELLS: usize = ACROSS * (SHEET as usize / TALL);
/// A photo drawn in one of the last frames is never replaced: that frame can
/// still be on its way to the screen.
pub const KEPT_FRAMES: u64 = 4;

/// The revision before any photo.
pub const NOTHING: u64 = 0;

struct Cell {
    key: Option<u64>,
    /// Empty until a photo is put here.
    rgba: Vec<u8>,
    revision: u64,
    /// Order of the last use, put or drawn.
    used: u64,
    /// The frame that drew it last.
    drawn: Option<u64>,
}

/// What the software renderer reads the photos from.
pub struct Store {
    cells: Vec<Cell>,
    revision: u64,
    uses: u64,
    frame: u64,
}

static STORE: Mutex<Store> = Mutex::new(Store::new());

pub(crate) fn lock() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Stores a photo of `WIDE` by `TALL` opaque sRGB pixels under `key`, in place
/// of the one that has this key already. When the sheet is full it takes the
/// place of the photo drawn the longest ago. False if the size is wrong or if
/// every photo is on the screen.
pub fn put(key: u64, rgba: &[u8]) -> bool {
    lock().put(key, rgba)
}

pub fn has(key: u64) -> bool {
    lock().find(key).is_some()
}

/// Forgets every photo and gives their memory back.
pub fn drop_all() {
    lock().drop_all();
}

/// Changes each time a photo is put.
pub fn revision() -> u64 {
    lock().revision
}

/// A new frame of the interface begins.
pub(crate) fn next_frame() {
    lock().frame += 1;
}

/// The photo's place in the sheet, in texels, and marks it as drawn.
pub(crate) fn draw(key: u64) -> Option<[u16; 4]> {
    lock().draw(key)
}

pub struct Changed<'a> {
    /// The cell's top left corner in the sheet.
    pub origin: [u32; 2],
    pub rgba: &'a [u8],
}

/// Calls `f` with the current revision and the photos put after `since`. The
/// store stays locked meanwhile.
pub fn changed_since<R>(since: u64, f: impl FnOnce(u64, &[Changed]) -> R) -> R {
    let store = lock();
    let changed: Vec<Changed> = store
        .cells
        .iter()
        .enumerate()
        .filter(|(_, c)| c.key.is_some() && c.revision > since)
        .map(|(i, c)| Changed {
            origin: origin(i).map(|v| v as u32),
            rgba: &c.rgba,
        })
        .collect();
    f(store.revision, &changed)
}

fn origin(cell: usize) -> [usize; 2] {
    [cell % ACROSS * WIDE, cell / ACROSS * TALL]
}

impl Store {
    pub(crate) const fn new() -> Self {
        Self {
            cells: Vec::new(),
            revision: NOTHING,
            uses: 0,
            frame: 0,
        }
    }

    fn find(&self, key: u64) -> Option<usize> {
        self.cells.iter().position(|c| c.key == Some(key))
    }

    /// An empty cell first, then a new one, then the one used the longest ago.
    fn free(&mut self) -> Option<usize> {
        let frame = self.frame;
        let open = |c: &Cell| c.drawn.is_none_or(|d| frame.saturating_sub(d) >= KEPT_FRAMES);
        let empty = self.cells.iter().position(|c| c.key.is_none() && open(c));
        if empty.is_some() {
            return empty;
        }
        if self.cells.len() < CELLS {
            self.cells.push(Cell {
                key: None,
                rgba: Vec::new(),
                revision: NOTHING,
                used: 0,
                drawn: None,
            });
            return Some(self.cells.len() - 1);
        }
        let cells = self.cells.iter().enumerate();
        cells
            .filter(|(_, c)| open(c))
            .min_by_key(|(_, c)| c.used)
            .map(|(i, _)| i)
    }

    fn put(&mut self, key: u64, rgba: &[u8]) -> bool {
        if rgba.len() != BYTES {
            return false;
        }
        let Some(i) = self.find(key).or_else(|| self.free()) else {
            return false;
        };
        self.revision += 1;
        self.uses += 1;
        let cell = &mut self.cells[i];
        if cell.key != Some(key) {
            cell.drawn = None;
        }
        cell.key = Some(key);
        cell.revision = self.revision;
        cell.used = self.uses;
        cell.rgba.clear();
        cell.rgba.extend_from_slice(rgba);
        true
    }

    fn drop_all(&mut self) {
        // The cells keep the frame that drew them last, so that a new photo
        // does not land under a frame that still shows the old one.
        for cell in &mut self.cells {
            cell.key = None;
            cell.rgba = Vec::new();
        }
    }

    fn draw(&mut self, key: u64) -> Option<[u16; 4]> {
        let i = self.find(key)?;
        self.uses += 1;
        self.cells[i].used = self.uses;
        self.cells[i].drawn = Some(self.frame);
        let [x, y] = origin(i);
        Some([x, y, x + WIDE, y + TALL].map(|v| v as u16))
    }

    /// The colour of a texel of the sheet, black where there is no photo.
    pub(crate) fn texel(&self, x: usize, y: usize) -> [u8; 3] {
        let (column, row) = (x / WIDE, y / TALL);
        if column >= ACROSS {
            return [0; 3];
        }
        let at = (y % TALL * WIDE + x % WIDE) * 4;
        match self.cells.get(row * ACROSS + column).and_then(|c| c.rgba.get(at..at + 3)) {
            Some(c) => [c[0], c[1], c[2]],
            None => [0; 3],
        }
    }
}

/// Tests that use the process-wide store run one at a time.
#[cfg(test)]
pub(crate) fn one_test_at_a_time() -> MutexGuard<'static, ()> {
    static TESTS: Mutex<()> = Mutex::new(());
    TESTS.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(v: u8) -> Vec<u8> {
        vec![v; BYTES]
    }

    fn full() -> Store {
        let mut s = Store::new();
        for key in 0..CELLS as u64 {
            assert!(s.put(key, &plain(key as u8)));
        }
        s
    }

    #[test]
    fn a_photo_of_the_wrong_size_is_refused() {
        let mut s = Store::new();
        assert!(!s.put(1, &[]));
        assert!(!s.put(1, &vec![0; BYTES - 4]));
        assert!(!s.put(1, &vec![0; BYTES + 4]));
        assert_eq!((s.revision, s.cells.len(), s.find(1)), (0, 0, None));
        assert!(s.put(1, &plain(9)));
        assert_eq!((s.revision, s.find(1)), (1, Some(0)));
    }

    #[test]
    fn the_sheet_holds_sixty_photos_side_by_side() {
        assert_eq!(CELLS, 60);
        let mut s = full();
        let mut seen: Vec<[u16; 4]> = (0..60).map(|k| s.draw(k).unwrap()).collect();
        for (k, r) in seen.iter().enumerate() {
            assert!(u32::from(r[2]) <= SHEET && u32::from(r[3]) <= SHEET);
            let last = [usize::from(r[2]) - 1, usize::from(r[3]) - 1];
            assert_eq!(s.texel(usize::from(r[0]), usize::from(r[1])), [k as u8; 3]);
            assert_eq!(s.texel(last[0], last[1]), [k as u8; 3]);
        }
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 60);
        assert_eq!(s.texel(2047, 0), [0; 3]);
        assert_eq!(s.texel(0, 2047), [0; 3]);
    }

    #[test]
    fn a_full_sheet_replaces_the_photo_drawn_the_longest_ago() {
        let mut s = full();
        for key in 0..60 {
            s.draw(key);
            s.frame += 1;
        }
        s.draw(0);
        s.frame += KEPT_FRAMES;
        assert!(s.put(100, &plain(1)));
        assert_eq!((s.find(1), s.find(100)), (None, Some(1)));
        assert!(s.find(0).is_some());
        // The new one was never drawn, yet it is not the next to go.
        assert!(s.put(101, &plain(1)));
        assert!(s.find(100).is_some() && s.find(2).is_none());
    }

    #[test]
    fn a_photo_of_the_last_frames_is_never_replaced() {
        let mut s = full();
        (0..60).for_each(|k| {
            s.draw(k);
        });
        s.frame += KEPT_FRAMES - 1;
        let revision = s.revision;
        assert!(!s.put(100, &plain(1)));
        assert_eq!(s.revision, revision);
        assert!((0..60).all(|k| s.find(k).is_some()));
        assert!(s.put(7, &plain(3)), "a photo can always replace itself");
        s.frame += 1;
        assert!(s.put(100, &plain(1)));
    }

    #[test]
    fn dropped_photos_leave_their_place_once_their_last_frame_is_past() {
        let mut s = full();
        s.draw(0);
        s.drop_all();
        assert!((0..60).all(|k| s.find(k).is_none() && s.draw(k).is_none()));
        assert!(s.cells.iter().all(|c| c.rgba.capacity() == 0));
        assert!(s.put(5, &plain(2)));
        assert_eq!(s.find(5), Some(1));
        s.frame += KEPT_FRAMES;
        assert!(s.put(6, &plain(2)));
        assert_eq!(s.find(6), Some(0));
    }

    #[test]
    fn only_the_photos_put_since_a_revision_are_listed() {
        let _one = one_test_at_a_time();
        drop_all();
        let before = revision();
        assert!(put(1, &plain(10)) && put(2, &plain(20)));
        let list = |since| changed_since(since, |rev, c| (rev, c.iter().map(|c| c.rgba[0]).collect::<Vec<_>>()));
        assert_eq!(list(before), (before + 2, vec![10, 20]));
        assert!(put(1, &plain(30)));
        assert_eq!(list(before + 2), (before + 3, vec![30]));
        assert_eq!(list(before + 3), (before + 3, vec![]));
        assert!(has(1) && has(2) && !has(3));
        drop_all();
        assert_eq!(list(0), (before + 3, vec![]));
        assert!(!has(1));
    }
}
