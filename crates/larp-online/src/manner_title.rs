//! What a body can do in the title's own data, and what it is doing: the sets a body's walk is
//! taken from, the ways of walking inside a set, the moods of a face.
//!
//! A body moves by one set, known by its name. The title compares the name wanted with the set in
//! use on every update and takes the other set itself when they differ: that is how it changes a
//! body's walk as a whole, and it is all [`Manners::wear`] writes.
//!
//! Layouts of build 1.0.2.1 only, as in [`crate::clothes`]: every function that proves one is
//! compared first. A mismatch or a fault turns off the walks or the moods, never both for one.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use larp_weather::game::read;

use crate::clothes::Held;
use crate::engine::{Site, guarded, same, write_u32};
use crate::manner::{MOODS, NO_MOOD, USUAL_WALK, WALKS};
use crate::natives::Entity;

/// `(address of a handle)` -> the ped's object
const PED_OBJECT: usize = 0x526_E340;
/// `(entity id)` -> how it moves
const MOTION: usize = 0x4D9_F7C0;
/// `(entity id, *name)`: the way asked for by a script, 0 for none
const DESIRED: usize = 0x74_6EC0;
/// `(object, name)` -> whether its face has it
const HAS_MOOD: usize = 0x398_F520;
/// `(entity id)` -> its face
const FACE: usize = 0x50B_CCA0;

const fn site(name: &'static str, rva: usize, bytes: &'static [u8]) -> Site {
    Site { name, rva, bytes }
}

const PED_SITE: Site = site(
    "PED_OBJECT",
    PED_OBJECT,
    &[0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x86, 0x8F, 0x1C, 0xFB, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48, 0x89, 0xC6, 0x48, 0x8B],
);
/// Those called, and those only compared: they hold the addresses and offsets read here.
const WALK_SITES: [Site; 6] = [
    site(
        "MOTION",
        MOTION,
        &[0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D, 0, 0, 0x06, 0, 0x75, 0x3A, 0x81, 0xE1, 0xFF, 0xFF, 0x01, 0],
    ),
    site(
        "DESIRED",
        DESIRED,
        &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xD6, 0xC7, 0x02, 0, 0, 0, 0, 0xE8, 0x6D, 0x7B, 0x72, 0x04, 0x48, 0x85,
            0xC0, 0x74, 0x1D, 0x48, 0x89, 0xC1, 0xE8, 0x10, 0x7B, 0x72, 0x04, 0xBA, 0x5E, 0xDE, 0x6F, 0xD0,
        ],
    ),
    // The set in use against the name wanted.
    site(
        "WANTED_SET",
        0x87_B1A0,
        &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x8B, 0x89, 0x50, 0x01, 0, 0, 0x48, 0x8B, 0x86, 0x58, 0x01, 0, 0,
            0x48, 0x85, 0xC0, 0x74, 0x05, 0x3B, 0x48, 0x08, 0x74, 0x31, 0xE8, 0xFC, 0xD9, 0xC7, 0xFF, 0x48, 0x85, 0xC0, 0x74,
            0x27, 0x48, 0x89, 0xF1, 0x48, 0x89, 0x86, 0x58, 0x01, 0, 0,
        ],
    ),
    // Where every set is.
    site(
        "SET_BY_NAME",
        0x4F_8BC0,
        &[
            0x48, 0x8B, 0x05, 0x61, 0xD1, 0x8C, 0x09, 0x41, 0x89, 0xC8, 0x8B, 0x88, 0x40, 0x06, 0, 0, 0x48, 0x8B, 0x90, 0x48,
            0x06, 0, 0, 0xE9, 0x64, 0xEF, 0x67,
        ],
    ),
    site(
        "SET_FIND",
        0x2B7_7B40,
        &[
            0x56, 0x57, 0x85, 0xC9, 0x0F, 0x84, 0xAC, 0, 0, 0, 0x44, 0x89, 0xC0, 0x45, 0x89, 0xC1, 0x44, 0x8D, 0x51, 0xFF, 0x24,
            0x7F, 0x41, 0xC1, 0xE9, 0x07, 0xC5, 0xF9, 0x6E, 0xC0, 0xC4, 0xE2, 0x79, 0x78, 0xC0, 0x45, 0x21, 0xD1, 0x4D, 0x69,
            0xD9, 0x10, 0x01, 0, 0,
        ],
    ),
    // The ways of one set, each in turn.
    site(
        "EACH_WAY",
        0x551_22E0,
        &[
            0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x83, 0x79, 0x4C, 0, 0x74, 0x40, 0x48, 0x89, 0xD6, 0x48, 0x89, 0xCF, 0x31,
            0xDB, 0x48, 0x8B, 0x47, 0x50, 0x0F, 0xB7, 0x04, 0x58, 0x48, 0x3D, 0xFF, 0xFF, 0, 0, 0x75, 0x0D, 0x8B, 0x47, 0x4C,
            0x48, 0xFF, 0xC3, 0x48, 0x39, 0xC3, 0x72, 0xE5, 0xEB, 0x1B, 0x48, 0x8B, 0x0D, 0x47, 0x7F, 0xAF, 0x02,
        ],
    ),
];
const MOOD_SITES: [Site; 7] = [
    site(
        "HAS_MOOD",
        HAS_MOOD,
        &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x83, 0xE1, 0xF0, 0x89, 0xD6, 0x48, 0x8B, 0x41, 0x20, 0x8B, 0x88, 0x28, 0x01],
    ),
    site(
        "FACE",
        FACE,
        &[
            0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D, 0, 0, 0x06, 0, 0x75, 0x3A, 0x81, 0xE1, 0xFF, 0xFF, 0x01, 0, 0x0F, 0xAF, 0x0D,
            0x11, 0x22, 0xB0, 0x05,
        ],
    ),
    // The mood in place, with its owner and its weight.
    site(
        "FACE_MOOD",
        0x6B_0895,
        &[0x48, 0xC7, 0x86, 0xA0, 0, 0, 0, 0, 0, 0, 0, 0x48, 0x09, 0xFB, 0x48, 0x89, 0x9E, 0xE4, 0, 0, 0, 0x48, 0x8B, 0x4E],
    ),
    // The table of faces, in the order of their names.
    site(
        "FACE_SET",
        0x4D_EAE0,
        &[
            0x56, 0x85, 0xC9, 0x74, 0x5D, 0x0F, 0xB7, 0x15, 0x74, 0xFF, 0x6F, 0x07, 0x48, 0x85, 0xD2, 0x74, 0x51, 0x4C, 0x8B, 0x05,
            0x60, 0xFF, 0x6F, 0x07,
        ],
    ),
    site(
        "FACE_ENTRIES",
        0x2BC_35F0,
        &[
            0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xD6, 0x48, 0x89, 0xC8, 0x0F, 0xB7, 0x48, 0x28, 0x48, 0x85, 0xC9, 0x74,
            0x1A, 0x48, 0x8B, 0x50, 0x20, 0x44, 0x8B, 0x06, 0x31, 0xFF, 0x44, 0x39, 0x02, 0x74, 0x20, 0x48, 0xFF, 0xC7, 0x48, 0x83,
            0xC2, 0x78,
        ],
    ),
    site(
        "FACE_CHILDREN",
        0x2BC_3520,
        &[
            0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x89, 0x54, 0x24, 0x24, 0x85, 0xD2, 0x0F, 0x84,
            0x9C, 0, 0, 0, 0x48, 0x89, 0xCB, 0x89, 0xD6, 0xB1, 0x01, 0x48, 0x8D, 0x7C, 0x24, 0x24, 0xF6, 0xC1, 0x01, 0x74, 0x45,
            0x0F, 0xB7, 0x6B, 0x08,
        ],
    ),
    site(
        "FACE_PARENT",
        0x54C_D4B0,
        &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x41, 0x40, 0x48, 0x83, 0xF8, 0xFF, 0x74, 0x06, 0x48, 0x83, 0xC4, 0x20, 0x5E,
            0xC3, 0x48, 0xC7, 0x41, 0x40, 0, 0, 0, 0, 0x48, 0x89, 0xCE, 0x8B, 0x49, 0x10,
        ],
    ),
];

/// In how a body moves: the name of the set wanted, the set in use and the one behind it, and the
/// way being played.
const WANTED: usize = 0x2120;
const SETS: [usize; 2] = [0x2128, 0x2130];
const PLAYING: usize = 0x2150;
/// The store of the sets: its groups of sixteen (0x110 bytes: a byte for each place, its high bit
/// set on an empty one, then names and addresses).
const STORE: usize = 0x9DC_5D28;
const STORE_GROUPS: usize = 0x640;
const STORE_TABLE: usize = 0x648;
const GROUP: usize = 0x110;
const MOST_GROUPS: u32 = 1 << 13;
/// In a set: its name, the name of the one behind it and that one, its list (how many places, a u16
/// for each, all ones for none), the way it falls back on.
const NAME: usize = 8;
const PARENT_NAME: usize = 0x2C;
const PARENT: usize = 0x30;
const LIST_LEN: usize = 0x4C;
const LIST: usize = 0x50;
const USUAL: usize = 0x58;
/// Every way of every set, by the number in a list.
const WAYS: usize = 0x800_A260;
const WAY_COUNT: usize = 0x800_A25C;

/// Ways the title's own code asks for by name: falls, stairs and the like, no style of walking.
const NOT_STYLES: [u32; 6] = [0xCCB2_1C4E, 0xBF58_6DD7, 0x12D8_587E, 0x37F1_4CEA, 0x2F5C_693F, 0x8B5F_CAE1];

const FACES: usize = 0x7BD_EA58;
const FACE_COUNT: usize = 0x7BD_EA60;
/// Moods that lock a face or belong to a body on the ground: dead, two that only the title takes
/// off, unconscious (two), knocked out.
const NOT_MOODS: [u32; 6] = [0x89D0_343A, 0xBF51_0728, 0x65D3_16E0, 0x1B5E_E309, 0x6F4C_55A2, 0x0E16_42D7];

/// More than this and nobody reads the list.
const MOST: usize = 80;

fn ptr(at: usize) -> Option<usize> {
    read::<usize>(at).filter(|&p| p != 0)
}

/// The ways one set holds. `None`: it cannot be read.
fn ways_in(set: usize, ways: usize, count: u32) -> Option<Vec<u32>> {
    let n = read::<u32>(set + LIST_LEN)?.min(1 << 16) as usize;
    let list = read::<usize>(set + LIST)?;
    let mut out = Vec::new();
    for i in 0..if list == 0 { 0 } else { n } {
        let way = read::<u16>(list + 2 * i)?;
        if way != u16::MAX && (way as u32) < count {
            out.extend(ptr(ways + 8 * way as usize).and_then(|w| read::<u32>(w + NAME)).filter(|&n| n != 0));
        }
    }
    Some(out)
}

/// Every set of the store: its name and its address.
fn sets_of(store: usize) -> Option<HashMap<u32, usize>> {
    let groups = read::<u32>(store + STORE_GROUPS).filter(|g| (1..=MOST_GROUPS).contains(g))?;
    let table = ptr(store + STORE_TABLE)?;
    let mut out = HashMap::new();
    for g in 0..groups as usize {
        let at = table + g * GROUP;
        let used = read::<[u8; 16]>(at)?;
        for (i, _) in used.iter().enumerate().filter(|u| u.1 & 0x80 == 0) {
            let entry = at + 0x10 + 0x10 * i;
            if let (Some(name @ 1..), Some(set)) = (read::<u32>(entry), ptr(entry + 8)) {
                out.insert(name, set);
            }
        }
    }
    Some(out)
}

/// The name of the set the others behind this one end at; its own when it has none.
fn root(mut set: usize, sets: &HashMap<u32, usize>) -> Option<u32> {
    for _ in 0..16 {
        let behind = read::<u32>(set + PARENT_NAME)?;
        if behind == 0 {
            break;
        }
        let Some(next) = ptr(set + PARENT).or_else(|| sets.get(&behind).copied()) else { return Some(behind) };
        set = next;
    }
    read::<u32>(set + NAME)
}

fn place(known: &[(u32, &str)], name: u32) -> usize {
    known.iter().position(|k| k.0 == name).unwrap_or(known.len())
}

/// The sets a body can take.
#[derive(Debug, Default, PartialEq, Eq)]
struct Kin {
    /// Its own too: another body's choice may be this one's usual.
    all: Vec<u32>,
    /// Of several that fall back on the same way, only the first is another walk.
    shown: Vec<u32>,
}

/// The sets a body moving by `own` can take: those built on the same one, that have a way to fall
/// back on.
fn kin(own: u32, sets: &HashMap<u32, usize>) -> Option<Kin> {
    let from = *sets.get(&own)?;
    let family = root(from, sets)?;
    let mut names: Vec<u32> = sets.keys().copied().collect();
    names.sort_unstable_by_key(|&n| (place(&WALKS, n), n));
    names.retain(|n| *n == own || (root(sets[n], sets) == Some(family) && ptr(sets[n] + USUAL).is_some()));
    let mut seen: HashSet<usize> = ptr(from + USUAL).into_iter().collect();
    let shown = names.iter().copied().filter(|n| ptr(sets[n] + USUAL).is_some_and(|w| seen.insert(w))).collect();
    Some(Kin { all: names, shown })
}

/// The moods of a face and of those it is built on. `None`: it cannot be read.
fn moods_in(base: usize, face: u32) -> Option<Vec<u32>> {
    let table = ptr(base + FACES)?;
    let count = read::<u16>(base + FACE_COUNT)? as usize;
    let of = |name: u32| {
        let (mut lo, mut hi) = (0, count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match read::<u32>(table + 16 * mid)?.cmp(&name) {
                std::cmp::Ordering::Equal => return ptr(table + 16 * mid + 8),
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
            }
        }
        None
    };
    of(face)?;
    let (mut todo, mut seen, mut out) = (vec![face], HashSet::new(), Vec::new());
    while let Some(name) = todo.pop() {
        if name == 0 || seen.len() >= 256 || !seen.insert(name) {
            continue;
        }
        let Some(set) = of(name) else { continue };
        let entries = read::<usize>(set + 0x20)?;
        for i in 0..read::<u16>(set + 0x28)? as usize {
            out.push(read::<u32>(entries + 0x78 * i)?);
        }
        let inside = read::<usize>(set)?;
        for i in 0..read::<u16>(set + 8)? as usize {
            todo.push(read::<u32>(inside + 4 * i)?);
        }
        todo.push(read::<u32>(set + 0x10)?);
    }
    Some(out)
}

/// Those with a name first, as listed; then the others, always in the same order.
pub(crate) fn in_order(mut names: Vec<u32>, known: &[(u32, &str)], never: &[u32]) -> Vec<u32> {
    names.retain(|n| *n != 0 && !never.contains(n));
    names.sort_unstable_by_key(|&n| (place(known, n), n));
    names.dedup();
    names.truncate(MOST);
    names
}

/// How a body goes about right now, in the title's own words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Walking {
    /// The set wanted, the one in use, the way a script asked for and the one being played.
    pub wanted: u32,
    pub set: u32,
    pub desired: u32,
    pub playing: u32,
}

impl Walking {
    /// Whether the title still holds what was asked.
    pub fn holds(&self, walk: u32) -> bool {
        self.wanted == walk || self.desired == walk
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Now {
    pub walk: Option<Walking>,
    pub mood: Option<u32>,
}

/// One half: off for good after a mismatch or a fault.
struct Part {
    what: &'static str,
    on: AtomicBool,
}

impl Part {
    fn new(what: &'static str, base: usize, sites: &[Site]) -> Part {
        let bad = std::iter::once(&PED_SITE).chain(sites).find(|s| !same(base + s.rva, s.bytes));
        if let Some(s) = bad {
            tracing::warn!("online: {} is not what build 1.0.2.1 has there: no {what}", s.name);
        }
        Part { what, on: AtomicBool::new(bad.is_none()) }
    }

    fn call(&self, base: usize, rva: usize, args: &[u64]) -> Option<u64> {
        let r = guarded(base, rva, args);
        if r.is_none() && self.on.swap(false, Ordering::Relaxed) {
            tracing::warn!("online: {} off for good after that fault", self.what);
        }
        r
    }
}

/// What bodies can do, read from the title.
pub struct Manners {
    base: usize,
    walks: Part,
    moods: Part,
    /// A body walking by a set of ours: its own set, and ours.
    worn: Mutex<HashMap<Entity, (u32, u32)>>,
    /// The sets a body can take, by the name of its own.
    kin: Mutex<HashMap<u32, Arc<Kin>>>,
    /// What the log was told, once each.
    told: Mutex<BTreeSet<String>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Manners {
    pub fn at(base: usize) -> Manners {
        Manners {
            base,
            walks: Part::new("walks", base, &WALK_SITES),
            moods: Part::new("moods", base, &MOOD_SITES),
            worn: Default::default(),
            kin: Default::default(),
            told: Default::default(),
        }
    }

    /// `v`, and why there is none in the log.
    fn or_say<T>(&self, v: Option<T>, why: &'static str) -> Option<T> {
        if v.is_none() {
            self.say(format!("walks and moods: {why}"));
        }
        v
    }

    fn say(&self, line: String) {
        let mut told = lock(&self.told);
        if !told.contains(&line) {
            tracing::info!("online: {line}");
            told.insert(line);
        }
    }

    /// `f` on the ped's object, under the title's lock.
    fn ped<R>(&self, part: &Part, ped: Entity, f: impl FnOnce(usize) -> Option<R>) -> Option<R> {
        if !part.on.load(Ordering::Relaxed) {
            return None;
        }
        let _held = self.or_say(Held::take(self.base), "the title's lock is not to be had")?;
        let object = part.call(self.base, PED_OBJECT, &[(&raw const ped) as u64]).filter(|&o| o != 0);
        f(self.or_say(object, "a ped without an object")? as usize)
    }

    /// `f` on the entity's number and how it moves.
    fn motion<R>(&self, ped: Entity, f: impl FnOnce(u32, usize) -> Option<R>) -> Option<R> {
        self.ped(&self.walks, ped, |object| {
            let id = read::<u32>(object + 0x9C)?;
            let motion = self.walks.call(self.base, MOTION, &[id as u64]).filter(|&m| m != 0);
            f(id, self.or_say(motion, "a ped that does not move")? as usize)
        })
    }

    /// The name of the set the body would walk by without us.
    fn own_set(&self, ped: Entity, now: &Walking) -> u32 {
        let wanted = if now.wanted == 0 { now.set } else { now.wanted };
        match lock(&self.worn).get(&ped) {
            Some(&(own, ours)) if ours == wanted => own,
            _ => wanted,
        }
    }

    /// The sets a body whose own is `own` can take, in the order of the list.
    fn kin_of(&self, own: u32, afresh: bool) -> Option<Arc<Kin>> {
        if let Some(k) = lock(&self.kin).get(&own).filter(|_| !afresh) {
            return Some(k.clone());
        }
        let sets = ptr(self.base + STORE).and_then(sets_of);
        let sets = self.or_say(sets, "the store of the sets cannot be read")?;
        let all = self.or_say(kin(own, &sets), "the body's own set is not in the store")?;
        self.say(format!("walks: the body's own set is {own:08x}; {} of its family among {}, {} other walks", all.all.len(), sets.len(), all.shown.len()));
        let k = Arc::new(all);
        lock(&self.kin).insert(own, k.clone());
        Some(k)
    }

    /// The walks the ped can take: whole sets, and the ways with a name inside its own; `None`
    /// while they cannot be read.
    pub fn walks(&self, ped: Entity) -> Option<Vec<u32>> {
        let now = self.walking(ped)?;
        let ways = self.motion(ped, |_, motion| {
            let array = ptr(self.base + WAYS)?;
            let count = read::<u32>(self.base + WAY_COUNT)?;
            let sets = SETS.iter().filter_map(|at| ptr(motion + at));
            Some(sets.filter_map(|s| ways_in(s, array, count)).flatten().collect::<Vec<u32>>())
        });
        let mut ways = in_order(self.or_say(ways, "the ways of the body's set cannot be read")?, &[], &NOT_STYLES);
        let all = ways.len();
        let (named, other): (Vec<u32>, Vec<u32>) = ways.iter().partition(|&&w| w == USUAL_WALK || place(&WALKS, w) < WALKS.len());
        let kin = self.kin_of(self.own_set(ped, &now), true);
        let sets = kin.as_ref().map_or(&[][..], |k| &k.shown);
        let hex = |l: &[u32]| l.iter().map(|w| format!("{w:08x}")).collect::<Vec<_>>().join(" ");
        self.say(format!(
            "walks: {} by set ({}), {} by way ({}) of the {all} its set holds, not offered for want of a name: {}",
            sets.len(), hex(sets), named.len(), hex(&named), hex(&other)
        ));
        ways = named;
        ways.extend(sets.iter());
        Some(in_order(ways, &WALKS, &[USUAL_WALK]))
    }

    pub fn moods(&self, ped: Entity) -> Option<Vec<u32>> {
        self.ped(&self.moods, ped, |object| {
            let face = ptr(object + 0x20).and_then(|model| read::<u32>(model + 0x128));
            let listed = face.and_then(|f| moods_in(self.base, f));
            let by = if listed.is_some() { "its face" } else { "the names known" };
            let mut names = self.or_say(listed, "the face's own list cannot be read").unwrap_or_default();
            names.extend(MOODS.iter().map(|m| m.0));
            let mut out = Vec::new();
            for m in in_order(names, &MOODS, &NOT_MOODS) {
                // The title's own word on it.
                if m != NO_MOOD && self.moods.call(self.base, HAS_MOOD, &[object as u64, m as u64])? & 0xFF != 0 {
                    out.push(m);
                }
            }
            let hex = out.iter().map(|m| format!("{m:08x}")).collect::<Vec<_>>().join(" ");
            self.say(format!("moods: {} by {by}, face {:08x}: {hex}", out.len(), face.unwrap_or(0)));
            Some(out)
        })
    }

    fn walking(&self, ped: Entity) -> Option<Walking> {
        self.motion(ped, |id, motion| {
            let name = |at: usize| ptr(motion + at).and_then(|p| read::<u32>(p + NAME)).unwrap_or(0);
            let mut desired = 0u32;
            self.walks.call(self.base, DESIRED, &[id as u64, (&raw mut desired) as u64])?;
            Some(Walking { wanted: read(motion + WANTED)?, set: name(SETS[0]), desired, playing: name(PLAYING) })
        })
    }

    pub fn now(&self, ped: Entity) -> Now {
        let mood = self.ped(&self.moods, ped, |object| {
            let id = read::<u32>(object + 0x9C)?;
            let face = self.moods.call(self.base, FACE, &[id as u64]).filter(|&f| f != 0)? as usize;
            read::<u32>(face + 0xE4)
        });
        Now { walk: self.walking(ped), mood }
    }

    /// Whether `walk` is a set the ped can take.
    pub fn is_set(&self, ped: Entity, walk: u32) -> bool {
        let Some(now) = self.walking(ped) else { return false };
        self.kin_of(self.own_set(ped, &now), false).is_some_and(|k| k.all.contains(&walk))
    }

    /// Has the ped walk by the set of that name; `false` if it is none it can take.
    pub fn wear(&self, ped: Entity, set: u32) -> bool {
        let Some(now) = self.walking(ped).filter(|_| self.is_set(ped, set)) else { return false };
        let own = self.own_set(ped, &now);
        let mut worn = lock(&self.worn);
        // Bodies long gone.
        if worn.len() > 256 {
            worn.clear();
        }
        worn.insert(ped, (own, set));
        drop(worn);
        self.motion(ped, |_, motion| write_u32(motion + WANTED, set).then_some(())).is_some()
    }

    /// Gives the ped its own set back, if it still walks by ours.
    pub fn take_off(&self, ped: Entity) {
        let Some((own, ours)) = lock(&self.worn).remove(&ped) else { return };
        let _ = self.motion(ped, |_, motion| {
            (read::<u32>(motion + WANTED)? == ours && write_u32(motion + WANTED, own)).then_some(())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clothes::joaat;

    /// A piece of the title's memory, made by hand.
    struct Bytes(Vec<u64>);

    impl Bytes {
        fn new(len: usize) -> Bytes {
            Bytes(vec![0; len.div_ceil(8)])
        }

        fn at(&self) -> usize {
            self.0.as_ptr() as usize
        }

        fn put(&mut self, at: usize, bytes: &[u8]) {
            for (i, &b) in bytes.iter().enumerate() {
                let (word, shift) = ((at + i) / 8, (at + i) % 8 * 8);
                self.0[word] = self.0[word] & !(0xFF << shift) | (b as u64) << shift;
            }
        }

        fn u32(&mut self, at: usize, v: u32) {
            self.put(at, &v.to_le_bytes());
        }

        fn ptr(&mut self, at: usize, to: &Bytes) {
            self.put(at, &to.at().to_le_bytes());
        }
    }

    fn set(name: u32, behind: u32, usual: &Bytes) -> Bytes {
        let mut s = Bytes::new(0x120);
        s.u32(NAME, name);
        s.u32(PARENT_NAME, behind);
        s.ptr(USUAL, usual);
        s
    }

    #[test]
    fn the_sets_of_a_family_are_found_wherever_they_are() {
        let usual: Vec<Bytes> = (0..5).map(|_| Bytes::new(16)).collect();
        let (jason, casual) = (joaat("", "jason"), joaat("", "casual"));
        let sets = [
            set(jason, 100, &usual[0]),
            set(100, 0, &usual[1]),
            // On one built on the same.
            set(casual, 40, &usual[2]),
            set(40, 100, &usual[3]),
            // The same walk under another name.
            set(41, 100, &usual[3]),
            // An animal's, and one with no way to fall back on.
            set(50, 51, &usual[4]),
            Bytes::new(0x120),
        ];
        // More groups than the 256 that once emptied the list; the last ones hold them.
        let groups = 512;
        let mut table = Bytes::new(groups * GROUP);
        for g in 0..groups {
            table.put(g * GROUP, &[0x80; 16]);
        }
        let names = [jason, 100, casual, 40, 41, 50, 60];
        for (i, (s, name)) in sets.iter().zip(names).enumerate() {
            let at = (groups - 1 - i) * GROUP;
            table.put(at + 3, &[(name & 0x7F) as u8]);
            table.u32(at + 0x40, name);
            table.ptr(at + 0x48, s);
        }
        let mut store = Bytes::new(0x660);
        assert!(sets_of(store.at()).is_none(), "not there yet");
        store.u32(STORE_GROUPS, groups as u32);
        store.ptr(STORE_TABLE, &table);
        let found = sets_of(store.at()).unwrap();
        assert_eq!(found.len(), names.len());
        assert_eq!(kin(jason, &found).unwrap(), Kin { all: vec![casual, jason, 40, 41, 100], shown: vec![casual, 40, 100] });
        assert_eq!(kin(50, &found).unwrap(), Kin { all: vec![50], shown: vec![] }, "an animal does not walk as people do");
        assert_eq!(kin(7, &found), None);
        store.u32(STORE_GROUPS, u32::MAX);
        assert!(sets_of(store.at()).is_none());
    }

    #[test]
    fn the_ways_of_a_set_are_read_by_its_own_list() {
        let names = [11u32, 22, 33];
        let ways: Vec<Bytes> = names
            .iter()
            .map(|&n| {
                let mut w = Bytes::new(16);
                w.u32(NAME, n);
                w
            })
            .collect();
        let mut array = Bytes::new(24);
        (0..3).for_each(|i| array.ptr(8 * i, &ways[i]));
        let mut list = Bytes::new(16);
        for (i, v) in [2u16, u16::MAX, 0, 900].into_iter().enumerate() {
            list.put(2 * i, &v.to_le_bytes());
        }
        let mut s = Bytes::new(0x120);
        assert_eq!(ways_in(s.at(), array.at(), 3).unwrap(), [0u32; 0]);
        s.u32(LIST_LEN, 4);
        s.ptr(LIST, &list);
        assert_eq!(ways_in(s.at(), array.at(), 3).unwrap(), [33, 11]);
    }

    #[test]
    fn a_body_that_cannot_be_read_has_nothing_and_faults_nothing() {
        // An image of zeros, as another build.
        let image = vec![0u8; 0x9DD_0000];
        let m = Manners::at(image.as_ptr() as usize);
        assert_eq!((m.walks([1, 0]), m.moods([1, 0]), m.now([1, 0])), (None, None, Now::default()));
        assert!(!m.wear([1, 0], 5) && !m.is_set([1, 0], 5));
        m.take_off([1, 0]);
    }

    #[test]
    fn a_face_has_the_moods_of_those_it_is_built_on() {
        let entries = |moods: &[u32]| {
            let mut e = Bytes::new(0x78 * moods.len().max(1));
            moods.iter().enumerate().for_each(|(i, &m)| e.u32(0x78 * i, m));
            e
        };
        let lists = [entries(&[1, 2]), entries(&[3]), entries(&[4])];
        let mut inside = Bytes::new(8);
        inside.u32(0, 20);
        let mut faces: Vec<Bytes> = (0..3).map(|_| Bytes::new(0x80)).collect();
        for (i, n) in [2u16, 1, 1].into_iter().enumerate() {
            faces[i].ptr(0x20, &lists[i]);
            faces[i].put(0x28, &n.to_le_bytes());
        }
        // The first holds the second and is built on the third, which is built on the first.
        faces[0].ptr(0, &inside);
        faces[0].put(8, &1u16.to_le_bytes());
        faces[0].u32(0x10, 30);
        faces[2].u32(0x10, 10);
        let mut table = Bytes::new(48);
        for (i, name) in [10u32, 20, 30].into_iter().enumerate() {
            table.u32(16 * i, name);
            table.ptr(16 * i + 8, &faces[i]);
        }
        let mut image = Bytes::new(FACE_COUNT + 16);
        image.ptr(FACES, &table);
        image.put(FACE_COUNT, &3u16.to_le_bytes());
        let mut moods = moods_in(image.at(), 10).unwrap();
        moods.sort_unstable();
        assert_eq!(moods, [1, 2, 3, 4]);
        assert_eq!(moods_in(image.at(), 11), None);
    }

    #[test]
    fn those_with_a_name_come_first() {
        let has = in_order(vec![9, 0, USUAL_WALK, 5, WALKS[1].0, WALKS[0].0, 5], &WALKS, &[USUAL_WALK]);
        assert_eq!(has, [WALKS[0].0, WALKS[1].0, 5, 9]);
    }
}
