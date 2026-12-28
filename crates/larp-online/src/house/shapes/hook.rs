//! Our corners and faces in place of the template's, while the title loads a model of ours.
//!
//! Two hooks, after FasterMP's `slots.rs` and `hook.rs` (GPL-3.0). The drawable store's place
//! function says which slot is being filled on this thread; every buffer of the file then passes
//! a plain jump to the function that makes its resource. In a slot of ours, the template's corner
//! block and face block are swapped for ours there: the title is handed our bytes as a source, so
//! it allocates, copies and owns them, and the part's counts beside its buffers are ours.
//!
//! A slot that is not ours costs one load and one compare a buffer.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use sha2::{Digest, Sha256};

use super::blocks::{Blocks, Made, blank};
use super::mem::{Code, R, get, put, put_bytes, writable};
use super::patch;

/// `place(store, slot, resource)` of the drawable store.
const PLACE: Code = Code { name: "the drawable store's place", rva: 0x54_BB90, bytes: "41 56 56 57 53 48 81 EC 38 02 00 00" };
/// A jump to [`MAKE`], filled with traps.
const SITE: Code =
    Code { name: "the jump to the buffer maker", rva: 0x4EC_54F0, bytes: "E9 2B 87 1A FB CC CC CC CC CC CC CC CC CC CC CC" };
/// `make(buffer, init)`.
const MAKE: usize = 0x6_DC20;
/// The template's two blocks of its finest level, by length and content.
const CORNERS: (usize, [u8; 32]) = (1232, hex("a3c7490e5f300e6dd050267cb4935472066225e6803a4ae617bdb01acce3048f"));
const FACES: (usize, [u8; 32]) = (224, hex("861d643cd33648a7466b8dfcc6dcf0ec75c843cc58900eae0f37b977caf4c7a9"));
const MOST: usize = 256 << 20;

const fn hex(s: &str) -> [u8; 32] {
    const fn digit(b: u8) -> u8 {
        if b <= b'9' { b - b'0' } else { b - b'a' + 10 }
    }
    let (s, mut out, mut i) = (s.as_bytes(), [0; 32], 0);
    while i < 32 {
        out[i] = digit(s[2 * i]) << 4 | digit(s[2 * i + 1]);
        i += 1;
    }
    out
}

/// Slots of ours at once.
pub(super) const CELLS: usize = 128;
const NONE: u32 = u32::MAX;

/// How far a load of ours came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Seen {
    Nothing,
    CornersIn,
    Whole,
    OtherCorners,
    Unread,
    NotMade,
    NoTable,
    NoPictureStarts,
    Stride,
    FacesRefused,
    Panicked,
}

impl Seen {
    const ALL: [Seen; 11] = [
        Seen::Nothing,
        Seen::CornersIn,
        Seen::Whole,
        Seen::OtherCorners,
        Seen::Unread,
        Seen::NotMade,
        Seen::NoTable,
        Seen::NoPictureStarts,
        Seen::Stride,
        Seen::FacesRefused,
        Seen::Panicked,
    ];

    pub(super) fn text(self) -> &'static str {
        match self {
            Seen::Nothing => "the title has not placed our slot",
            Seen::CornersIn => "our corners are in, the faces have not come",
            Seen::Whole => "whole",
            Seen::OtherCorners => "the template's corners are not those expected",
            Seen::Unread => "the title's block could not be read",
            Seen::NotMade => "our block could not be made over the template's",
            Seen::NoTable => "the part's table or planes were not found beside its corners",
            Seen::NoPictureStarts => "the starts of the picture's planes were not found",
            Seen::Stride => "our block's length does not fit the buffer's stride",
            Seen::FacesRefused => "our faces were refused over our corners: left empty",
            Seen::Panicked => "our hook panicked",
        }
    }
}

/// What the title is handed in place of its own `init`: a source and its length, no memory.
struct Handed {
    bytes: Vec<u8>,
    init: [u64; 6],
}

impl Handed {
    fn new(bytes: Vec<u8>) -> Handed {
        let init = [bytes.as_ptr() as u64, bytes.len() as u64, 0, 0, 0, 0];
        Handed { bytes, init }
    }
}

struct Grown {
    corners: Handed,
    faces: Handed,
    /// The template's faces, all points.
    blank: OnceLock<Option<Handed>>,
    counts: [u32; 3],
    stock_corners: u32,
}

/// What goes in a slot.
pub(super) struct Work {
    blocks: Arc<Blocks>,
    grown: OnceLock<Option<Grown>>,
    seen: AtomicU32,
    /// The title's buffer objects that took our corners and our faces.
    buffers: [AtomicUsize; 2],
}

/// The template's corners as the title had them, checked by their hash.
static STOCK: OnceLock<Arc<[u8]>> = OnceLock::new();

pub(super) fn stock() -> Option<Arc<[u8]>> {
    STOCK.get().cloned()
}

impl Work {
    fn new(blocks: Arc<Blocks>) -> Work {
        Work { blocks, grown: OnceLock::new(), seen: AtomicU32::new(Seen::Nothing as u32), buffers: [const { AtomicUsize::new(0) }; 2] }
    }

    fn see(&self, s: Seen) {
        self.seen.store(s as u32, Ordering::Release);
    }
}

struct Route {
    slot: AtomicU32,
    work: AtomicPtr<Work>,
}

static ROUTES: [Route; CELLS] =
    [const { Route { slot: AtomicU32::new(NONE), work: AtomicPtr::new(std::ptr::null_mut()) } }; CELLS];
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static MAKER: AtomicUsize = AtomicUsize::new(0);
static BASE: AtomicUsize = AtomicUsize::new(0);
/// Threads inside a place of ours, and what they no longer need once none is.
static INSIDE: AtomicUsize = AtomicUsize::new(0);
static OLD: Mutex<Vec<Box<Work>>> = Mutex::new(Vec::new());
static PANICKED: AtomicBool = AtomicBool::new(false);

/// The corners of ours that went in on this thread: whose, their buffer, its table and planes, and
/// where the picture's starts are.
#[derive(Clone, Copy, Default)]
struct Last {
    work: usize,
    buffer: usize,
    table: usize,
    planes: usize,
    pictures: [usize; 2],
    found: Table,
}

thread_local! {
    /// The route being placed on this thread.
    static LOADING: Cell<u32> = const { Cell::new(NONE) };
    static LAST: Cell<Last> = const { Cell::new(Last { work: 0, buffer: 0, table: 0, planes: 0, pictures: [0; 2], found: Table::NONE }) };
}

/// Both hooks, checked first and put in together; or why not. Once is enough.
pub(super) fn install(base: usize, size: usize) -> R<()> {
    for c in [&PLACE, &SITE] {
        if !c.holds(base) {
            return Err(format!("{} is not what build 1.0.2.1 has there", c.name));
        }
    }
    let page = patch::near(base, size)?;
    let place = patch::prepare(page, 0, base, &PLACE, on_place as *const () as usize, None)?;
    let make = patch::prepare(page, 1, base, &SITE, on_make as *const () as usize, Some(base + MAKE))?;
    ORIGINAL.store(place.original, Ordering::Release);
    MAKER.store(make.original, Ordering::Release);
    BASE.store(base, Ordering::Release);
    patch::commit(page, &[place, make])
}

pub(super) fn sites_hold(base: usize) -> R<()> {
    match [&PLACE, &SITE].into_iter().find(|c| !c.holds(base)) {
        Some(c) => Err(format!("{} is not what build 1.0.2.1 has there", c.name)),
        None => Ok(()),
    }
}

/// Cell `n` is this slot from now on.
pub(super) fn route(n: usize, slot: u32) {
    ROUTES[n].slot.store(slot, Ordering::Release);
}

/// What cell `n`'s next load takes. Its slot is empty and nothing asks for it.
pub(super) fn give(n: usize, blocks: Arc<Blocks>) {
    let work = Box::new(Work::new(blocks));
    let old = ROUTES[n].work.swap(Box::into_raw(work), Ordering::SeqCst);
    let mut kept = OLD.lock().unwrap_or_else(|e| e.into_inner());
    if !old.is_null() {
        // SAFETY: made by `Box::into_raw` just above in an earlier call, and swapped out once.
        kept.push(unsafe { Box::from_raw(old) });
    }
    // A thread that took the pointer is counted before it takes it.
    if INSIDE.load(Ordering::SeqCst) == 0 {
        kept.clear();
    }
}

/// How far cell `n`'s last load came, with the length of the corners it was given.
pub(super) fn seen(n: usize) -> (Seen, usize) {
    INSIDE.fetch_add(1, Ordering::SeqCst);
    // SAFETY: counted inside: `give` keeps what it took out meanwhile.
    let r = unsafe { ROUTES[n].work.load(Ordering::Acquire).as_ref() }.map_or((Seen::Nothing, 0), |w| {
        let len = w.grown.get().and_then(Option::as_ref).map_or(0, |g| g.corners.bytes.len());
        (Seen::ALL[(w.seen.load(Ordering::Acquire) as usize).min(Seen::ALL.len() - 1)], len)
    });
    INSIDE.fetch_sub(1, Ordering::SeqCst);
    r
}

/// The two buffer objects of cell `n`'s last load and the bytes each was given: corners, then faces.
/// `None`: it did not come whole.
pub(super) fn handed<T>(n: usize, look: impl FnOnce([(usize, &[u8]); 2]) -> T) -> Option<T> {
    INSIDE.fetch_add(1, Ordering::SeqCst);
    // SAFETY: as in `seen`.
    let r = unsafe { ROUTES[n].work.load(Ordering::Acquire).as_ref() }.and_then(|w| {
        let g = w.grown.get()?.as_ref()?;
        let at = w.buffers.each_ref().map(|b| b.load(Ordering::Acquire));
        (w.seen.load(Ordering::Acquire) == Seen::Whole as u32 && !at.contains(&0))
            .then(|| look([(at[0], &g.corners.bytes[..]), (at[1], &g.faces.bytes[..])]))
    });
    INSIDE.fetch_sub(1, Ordering::SeqCst);
    r
}

extern "win64" fn on_place(store: usize, slot: u32, resource: usize) -> usize {
    // SAFETY: the copy of the function's start, stored before the hook went in.
    let place: extern "win64" fn(usize, u32, usize) -> usize = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    let route = ROUTES.iter().position(|r| r.slot.load(Ordering::Relaxed) == slot & 0x3F_FFFF).map_or(NONE, |n| n as u32);
    if route == NONE && LOADING.get() == NONE {
        return place(store, slot, resource);
    }
    INSIDE.fetch_add(1, Ordering::SeqCst);
    let (before, last) = (LOADING.replace(route), LAST.replace(Last::default()));
    let r = place(store, slot, resource);
    LOADING.set(before);
    LAST.set(last);
    INSIDE.fetch_sub(1, Ordering::SeqCst);
    r
}

extern "win64" fn on_make(buffer: usize, init: usize, c: usize, d: usize) -> usize {
    // SAFETY: the function the title's jump went to, with what the title gave it.
    let make: extern "win64" fn(usize, usize, usize, usize) -> usize = unsafe { std::mem::transmute(MAKER.load(Ordering::Acquire)) };
    let route = LOADING.get();
    if route == NONE || PANICKED.load(Ordering::Relaxed) {
        return make(buffer, init, c, d);
    }
    let ours = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: this thread is counted inside (`on_place`), so the work outlives the call.
        let work = unsafe { ROUTES[route as usize].work.load(Ordering::SeqCst).as_ref() }?;
        look(work, buffer, init)
    }))
    .unwrap_or_else(|_| {
        PANICKED.store(true, Ordering::Relaxed);
        None
    });
    make(buffer, ours.unwrap_or(init), c, d)
}

/// The `init` for this buffer when it is one of the template's two blocks.
fn look(work: &Work, buffer: usize, init: usize) -> Option<usize> {
    let [source, _, memory] = get::<[usize; 3]>(init)?;
    let count = get::<u32>(buffer + 8)? as usize;
    let stride = usize::from(get::<u16>(buffer + 12)? & 0xFFF);
    let len = count * stride;
    if memory == 0 || source != 0 || len == 0 || len > MOST || (len != CORNERS.0 && len != FACES.0) {
        return None;
    }
    let mut block = [0u8; CORNERS.0];
    let block = &mut block[..len];
    for (i, b) in block.chunks_exact_mut(16).enumerate() {
        match get::<[u8; 16]>(memory + 16 * i) {
            Some(v) => b.copy_from_slice(&v),
            None => {
                work.see(Seen::Unread);
                return None;
            }
        }
    }
    let sha: [u8; 32] = Sha256::digest(&*block).into();
    let ours = work as *const Work as usize;
    if len == CORNERS.0 {
        if sha != CORNERS.1 {
            if Seen::Nothing as u32 == work.seen.load(Ordering::Relaxed) {
                work.see(Seen::OtherCorners);
            }
            return None;
        }
        STOCK.get_or_init(|| Arc::from(&*block));
        return match corners(work, ours, buffer, stride, block) {
            Ok(init) => {
                work.buffers[0].store(buffer, Ordering::Release);
                work.see(Seen::CornersIn);
                Some(init)
            }
            Err(why) => {
                work.see(why);
                None
            }
        };
    }
    let last = LAST.get();
    if sha != FACES.1 || last.work != ours {
        return None;
    }
    LAST.set(Last::default());
    let grown = work.grown.get()?.as_ref()?;
    if let Some(init) = faces(grown, &last, buffer, stride, block) {
        work.buffers[1].store(buffer, Ordering::Release);
        work.see(Seen::Whole);
        return Some(init);
    }
    // Never the template's faces over our corners.
    work.see(Seen::FacesRefused);
    let none = grown.blank.get_or_init(|| blank(block).map(Handed::new)).as_ref()?;
    Some(none.init.as_ptr() as usize)
}

fn corners(work: &Work, id: usize, buffer: usize, stride: usize, block: &[u8]) -> Result<usize, Seen> {
    let grown = work
        .grown
        .get_or_init(|| {
            let Made { corners, faces, counts, stock_corners } = work.blocks.over(block).ok()?;
            Some(Grown { corners: Handed::new(corners), faces: Handed::new(faces), blank: OnceLock::new(), counts, stock_corners })
        })
        .as_ref()
        .ok_or(Seen::NotMade)?;
    let len = grown.corners.bytes.len();
    if !len.is_multiple_of(stride) || !writable(buffer + 8, 4, false) {
        return Err(Seen::Stride);
    }
    let (table, planes, found) = locate(buffer, grown.stock_corners).ok_or(Seen::NoTable)?;
    let pictures = picture_starts(planes, grown.stock_corners).ok_or(Seen::NoPictureStarts)?;
    // The buffer's own box, before the title makes it from the buffer; some have none, and the
    // title's next object there.
    if get::<usize>(buffer + 0x50).is_some_and(|v| !in_image(v)) {
        super::fit::hold(buffer + 0x50, work.blocks.low, work.blocks.high, false);
    }
    if !put(buffer + 8, (len / stride) as u32) {
        return Err(Seen::Stride);
    }
    LAST.set(Last { work: id, buffer, table, planes, pictures, found });
    Ok(grown.corners.init.as_ptr() as usize)
}

fn in_image(p: usize) -> bool {
    let base = BASE.load(Ordering::Relaxed);
    (base..base + (1 << 30)).contains(&p)
}

/// The faces' half: only once the buffer names the planes the corners were matched with, and
/// nothing changed them since. The table and planes are written last.
fn faces(grown: &Grown, last: &Last, buffer: usize, stride: usize, block: &[u8]) -> Option<usize> {
    let word = |i: usize| u32::from_le_bytes([block[i], block[i + 1], block[i + 2], block[i + 3]]);
    let [k, t, n] = grown.counts;
    let len = grown.faces.bytes.len();
    let stock = Table::of(word(0) ^ 0x8000_0000, word(4), word(8));
    let now = Table::read(last.table, last.planes)?;
    let corner_bytes = get::<u32>(last.buffer + 8)? as usize * usize::from(get::<u16>(last.buffer + 12)? & 0xFFF);
    let whole = len.is_multiple_of(stride)
        && get::<usize>(last.buffer + 0x40)? == last.planes
        && (now == stock || now == last.found)
        && corner_bytes == grown.corners.bytes.len()
        && [0, 1].map(|i| get::<u32>(last.pictures[i])) == pictures_at(grown.stock_corners).map(Some)
        && [(last.table + 8, 8), (last.planes + 0x10, 4), (last.planes + 0x60, 4), (last.pictures[0], 4), (last.pictures[1], 4), (buffer + 8, 4)]
            .iter()
            .all(|&(at, n)| writable(at, n, false));
    if !whole {
        return None;
    }
    let to = Table::of(k, t, n);
    let mut row = [0u8; 8];
    row[..2].copy_from_slice(&(k as u16).to_le_bytes());
    row[2..4].copy_from_slice(&(t as u16).to_le_bytes());
    row[4..].copy_from_slice(&(t >> 16 | n << 8).to_le_bytes());
    let starts = pictures_at(n);
    let done = put_bytes(last.table + 8, &row)
        && put(last.planes + 0x10, to.normals)
        && put(last.planes + 0x60, to.surface)
        && put(last.pictures[0], starts[0])
        && put(last.pictures[1], starts[1])
        && put(buffer + 8, (len / stride) as u32);
    done.then_some(grown.faces.init.as_ptr() as usize)
}

/// A part's counts, and where its planes say its normals and surface start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Table {
    clusters: u32,
    faces: u32,
    corners: u32,
    normals: u32,
    surface: u32,
}

impl Table {
    const NONE: Table = Table { clusters: 0, faces: 0, corners: 0, normals: 0, surface: 0 };

    fn of(clusters: u32, faces: u32, corners: u32) -> Table {
        Table { clusters, faces, corners, normals: 0x80 + 8 * corners, surface: 0x80 + 12 * corners }
    }

    fn read(table: usize, planes: usize) -> Option<Table> {
        Some(Table {
            clusters: u32::from(get::<u16>(table + 8)?),
            faces: get::<u32>(table + 10)? & 0xFF_FFFF,
            corners: get::<u32>(table + 12)? >> 8,
            normals: get(planes + 0x10)?,
            surface: get(planes + 0x60)?,
        })
    }

    /// Whether it is that of a part of `n` corners. A model of several levels counts a few more in
    /// its table than in its block.
    fn holds(&self, n: u32) -> bool {
        let want = Table::of(self.clusters, self.faces, n);
        (self.normals, self.surface) == (want.normals, want.surface)
            && (1..=2048).contains(&self.clusters)
            && (n..=n + n / 8 + 16).contains(&self.corners)
    }
}

/// From a corner buffer: its planes before it and its table after it, where they were measured.
const PLACES: [(usize, usize); 6] =
    [(0x590, 0x1F0), (0x4B0, 0x1B0), (0x7B0, 0x130), (0x710, 0x180), (0x570, 0x1F0), (0x460, 0x1F0)];

/// The table and planes of the part whose corners `v` holds: the table is the one the buffer names
/// and the planes the only ones there with this part's numbers; otherwise none.
fn locate(v: usize, n: u32) -> Option<(usize, usize, Table)> {
    // The part before the buffer names it back.
    if get::<usize>(v.checked_sub(0x48)?)? != v {
        return None;
    }
    let table = get::<usize>(v + 0x28)?.checked_sub(0x20)?;
    let mut found = None;
    for (before, after) in PLACES {
        let Some(planes) = v.checked_sub(before).filter(|_| table == v + after) else { continue };
        let Some(t) = Table::read(table, planes).filter(|t| t.holds(n) && t.corners == n) else { continue };
        if found.replace((table, planes, t)).is_some() {
            return None;
        }
    }
    if found.is_some() {
        return found;
    }
    if !(0x40..=0x1000).contains(&table.checked_sub(v)?) {
        return None;
    }
    let want = Table::of(0, 0, n);
    let mut planes = (0x100..=0x5000usize)
        .step_by(0x10)
        .filter_map(|b| v.checked_sub(b))
        .filter(|&p| get::<u32>(p + 0x10) == Some(want.normals) && get::<u32>(p + 0x60) == Some(want.surface));
    let (p, more) = (planes.next()?, planes.next());
    let t = Table::read(table, p).filter(|t| t.holds(n) && more.is_none())?;
    Some((table, p, t))
}

/// Where the picture's two planes start in a block of `n` corners.
fn pictures_at(n: u32) -> [u32; 2] {
    [0x80 + 16 * n, 0x80 + 20 * n]
}

/// Where the planes keep those: each once in their first bytes, and there.
fn picture_starts(planes: usize, n: u32) -> Option<[usize; 2]> {
    let mut at = [0; 2];
    for (k, want) in pictures_at(n).into_iter().enumerate() {
        let mut all = (0..0x40).map(|i| planes + 4 * i).filter(|&a| get::<u32>(a) == Some(want));
        at[k] = all.next().filter(|&a| a == planes + 0x70 + 4 * k)?;
        if all.next().is_some() {
            return None;
        }
    }
    Some(at)
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::blocks::tests::{parts, stock, stock_faces};
    use super::*;

    /// A part as the title lays it out while it loads: planes, buffer, table, in one block.
    struct Part {
        memory: Vec<u64>,
        v: usize,
        planes: usize,
        table: usize,
    }

    fn part(n: u32, (before, after): (usize, usize)) -> Part {
        let mut memory = vec![0u64; 0x2000];
        let v = (memory.as_mut_ptr() as usize + 0x5800) & !0xF;
        let p = Part { memory, v, planes: v - before, table: v + after };
        assert!(put(v - 0x48, v) && put(v + 0x28, p.table + 0x20) && put(v + 0x40, p.planes));
        assert!(put(p.table + 8, 1u16) && put(p.table + 10, 1u16) && put(p.table + 12, n << 8));
        assert!(put(p.planes + 0x10, 0x80 + 8 * n) && put(p.planes + 0x60, 0x80 + 12 * n));
        assert!(put(p.planes + 0x70, 0x80 + 16 * n) && put(p.planes + 0x74, 0x80 + 20 * n));
        assert!(!p.memory.is_empty());
        p
    }

    fn work() -> Work {
        let blocks = Arc::new(Blocks::new(parts().remove(0)).unwrap());
        Work::new(blocks)
    }

    #[test]
    fn both_halves_go_in_and_the_table_counts_them() {
        for place in [PLACES[0], PLACES[3], (0x9C0, 0x4B0)] {
            let (w, p) = (work(), part(46, place));
            assert!(put(p.v + 8, 308u32) && put(p.v + 12, 0xF004u16));
            let init = corners(&w, 1, p.v, 4, &stock()).unwrap();
            let g = w.grown.get().unwrap().as_ref().unwrap();
            assert_eq!(get::<[u64; 3]>(init), Some([g.corners.bytes.as_ptr() as u64, g.corners.bytes.len() as u64, 0]));
            assert_eq!(get::<u32>(p.v + 8), Some(g.corners.bytes.len() as u32 / 4));
            assert_eq!(Table::read(p.table, p.planes), Some(Table::of(1, 1, 46)), "nothing of the part changes with the corners alone");
            let other = [0u32, 0, 56, 4];
            let b = other.as_ptr() as usize;
            let init = faces(g, &LAST.get(), b, 4, &stock_faces()).unwrap();
            assert_eq!(get::<u64>(init + 8), Some(g.faces.bytes.len() as u64));
            let [k, t, n] = g.counts;
            assert_eq!(Table::read(p.table, p.planes), Some(Table::of(k, t, n)));
            assert_eq!(get::<[u32; 2]>(p.planes + 0x70), Some(pictures_at(n)));
            assert_eq!(get::<u32>(b + 8), Some(g.faces.bytes.len() as u32 / 4));
        }
    }

    #[test]
    fn a_part_that_is_not_the_buffers_own_is_left_alone() {
        let w = work();
        let refused = |p: &Part| corners(&w, 1, p.v, 4, &stock()).unwrap_err();
        let p = part(46, PLACES[0]);
        assert!(put(p.v - 0x48, 0usize));
        assert_eq!(refused(&p), Seen::NoTable, "no part names the buffer");
        assert_eq!(refused(&part(47, PLACES[0])), Seen::NoTable, "another count");
        let p = part(46, (0x9C0, 0x4B0));
        assert!(put(p.planes + 0x110, 0x80 + 8 * 46u32) && put(p.planes + 0x160, 0x80 + 12 * 46u32));
        assert_eq!(refused(&p), Seen::NoTable, "two planes that could be its own");
        let p = part(46, PLACES[0]);
        assert!(put(p.planes + 0x80, 0x80 + 16 * 46u32));
        assert_eq!(refused(&p), Seen::NoPictureStarts);
        assert_eq!(corners(&w, 1, part(46, PLACES[0]).v, 7, &stock()), Err(Seen::Stride));
    }

    #[test]
    fn faces_are_refused_once_anything_moved() {
        let w = work();
        let p = part(46, PLACES[1]);
        assert!(put(p.v + 12, 4u16));
        corners(&w, 1, p.v, 4, &stock()).unwrap();
        let g = w.grown.get().unwrap().as_ref().unwrap();
        let other = [0u32, 0, 56, 4];
        let b = other.as_ptr() as usize;
        assert!(put(p.v + 0x40, p.planes + 16));
        assert!(faces(g, &LAST.get(), b, 4, &stock_faces()).is_none(), "the buffer names other planes");
        assert!(put(p.v + 0x40, p.planes) && put(p.table + 8, 9u16));
        assert!(faces(g, &LAST.get(), b, 4, &stock_faces()).is_none(), "the table changed");
        assert_eq!(get::<u32>(b + 8), Some(56), "and nothing was written");
    }

    #[test]
    fn the_hash_of_a_block_is_read_from_its_hexadecimal() {
        assert_eq!(CORNERS.1[..3], [0xa3, 0xc7, 0x49]);
        assert_eq!(FACES.1[31], 0xa9);
    }
}
