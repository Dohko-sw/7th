//! The game's side of [`super`]: the two of its functions that a body's bones go through, on its
//! animation threads, and what they are given there. Nothing here waits, allocates or logs: a pose
//! is handed over in buffers made once, and a thread that cannot have one draws the game's own.
//!
//! An animation moves about 80 of a person's 560 bones; the game works out the others (muscles,
//! joints, clothes) from them, then builds the skeleton. A copy's bones are written before both
//! steps, only those an animation moves in this game too: which ones is learned by looking at what
//! the first step fills in. All of it is FasterMP's way (`mods/sixm/src/pose.rs`, GPL-3.0-or-later),
//! as are the addresses. See CREDITS.md.

use std::cell::UnsafeCell;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, AtomicU32, AtomicUsize, Ordering};

use larp_weather::game::{plausible, read};
use seventh_proto::pose::{MAX_PLACES, MAX_SHARED, Rig};

use crate::clothes::Held;
use crate::engine::{Site, guarded, same};
use crate::natives::Entity;

unsafe extern "C" {
    fn larp_online_pose_read(skeleton: usize, out: *mut f32, parents: *mut i16, max: u32) -> i32;
    fn larp_online_pose_job(job: usize, out: *mut u64) -> i32;
    fn larp_online_pose_set(skeleton: usize, frame: usize, map: usize, shared: u32, bits: *mut u64) -> i32;
    fn larp_online_pose_write(skeleton: usize, frame: usize, map: usize, pose: *const Frame, known: *const AtomicU8) -> i32;
}

/// `(job)`: works out the muscles and clothes of one part of a body from the bones an animation
/// moves; about six a body and frame.
pub const MUSCLES: usize = 0x48B_3530;
/// `(skeleton, pose data, map, defaults)`: builds the skeleton.
pub const BUILD: usize = 0x4DA_5740;
/// Eight registers kept and room taken; the first six bytes are three whole instructions.
pub const MUSCLES_BYTES: [u8; 19] =
    [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xC8, 0x00, 0x00, 0x00];
pub const BUILD_BYTES: [u8; 19] =
    [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x28, 0x01, 0x00, 0x00];

/// The trampolines of both, set by the engine once the hooks are placed; 0: not placed.
pub static ORIG_MUSCLES: AtomicUsize = AtomicUsize::new(0);
pub static ORIG_BUILD: AtomicUsize = AtomicUsize::new(0);

pub fn hooked() -> bool {
    ORIG_MUSCLES.load(Ordering::Acquire) != 0 && ORIG_BUILD.load(Ordering::Acquire) != 0
}

// ---- which bones an animation moves ----------------------------------------------------------------

/// Looked at this often before what is known of a rig counts.
const STEPS_TO_KNOW: u32 = 60;
/// A bone the game works out is an animation's again after so many steps in a row where one had it
/// (someone who lies there has their arms worked out too, for as long as that lasts).
///
/// Counted on from there: one that an animation had for so long without a break is an animation's
/// for good, for what the game works out of a body it does again at every step. What is known is
/// shared by all bodies of a kind: else the arms of everybody here would stand still while the
/// player's own are worked out (at a wheel, on the ground).
const ANIMATED: u8 = 60;
const FOR_GOOD: u8 = 250;
const UNKNOWN: u8 = 0xFF;
const WORDS: usize = MAX_SHARED / 64;

/// What is known of the bones of one kind of skeleton. Never freed: the game's threads read it.
#[derive(Debug)]
pub struct Known {
    pub rig: Rig,
    /// [`UNKNOWN`], or the steps since the game worked the bone out, up to [`FOR_GOOD`].
    bones: Box<[AtomicU8]>,
    steps: AtomicU32,
}

impl Known {
    fn new(rig: Rig) -> Known {
        Known { rig, bones: (0..rig.shared).map(|_| AtomicU8::new(UNKNOWN)).collect(), steps: AtomicU32::new(0) }
    }

    pub fn ready(&self) -> bool {
        self.steps.load(Ordering::Relaxed) >= STEPS_TO_KNOW
    }

    pub fn animated(&self, i: usize) -> bool {
        self.bones.get(i).is_some_and(|b| (ANIMATED..=FOR_GOOD).contains(&b.load(Ordering::Relaxed)))
    }

    /// A step of the game's gave bone `i` its turn, or an animation had `before` it.
    fn saw(&self, i: usize, before: bool) {
        let Some(b) = self.bones.get(i) else { return };
        let _ = b.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |was| match was {
            FOR_GOOD => None,
            _ if !before => Some(0),
            UNKNOWN => Some(ANIMATED),
            n => Some(n + 1),
        });
    }

    /// Runs the game's step and looks at what it filled in.
    fn learn(&self, at: [usize; 3], run: impl FnOnce() -> usize) -> usize {
        let set = || {
            let mut bits = [0u64; WORDS];
            // SAFETY: guarded; the running job's own data, `bits` has room for every shared bone.
            let ok = unsafe { larp_online_pose_set(at[0], at[1], at[2], self.rig.shared as u32, bits.as_mut_ptr()) };
            (ok == 1).then_some(bits)
        };
        let before = set();
        let out = run();
        if let (Some(before), Some(after)) = (before, set()) {
            for (w, (&b, &a)) in before.iter().zip(&after).enumerate() {
                let mut left = a;
                while left != 0 {
                    let i = left.trailing_zeros() as usize;
                    left &= left - 1;
                    self.saw(w * 64 + i, b >> i & 1 != 0);
                }
            }
            // Past what is asked of it nothing counts them.
            let _ = self.steps.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| (n < STEPS_TO_KNOW).then_some(n + 1));
        }
        out
    }
}

/// The kinds of skeletons met: a handful, and never more than this kept.
const MOST_KINDS: usize = 64;

/// What is known of a rig; `None`: too many were met.
pub fn known(rig: Rig) -> Option<&'static Known> {
    static ALL: Mutex<Vec<&'static Known>> = Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(k) = all.iter().find(|k| k.rig == rig) {
        return Some(k);
    }
    if all.len() >= MOST_KINDS {
        return None;
    }
    let k: &'static Known = Box::leak(Box::new(Known::new(rig)));
    all.push(k);
    Some(k)
}

// ---- the poses handed over -------------------------------------------------------------------------

pub const FRAME_TURNS: usize = 320;
pub const FRAME_PLACES: usize = 8;
const _: () = assert!(MAX_PLACES <= FRAME_PLACES);

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub bone: u32,
    pub q: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub bone: u32,
    pub at: [f32; 3],
}

/// What a copy shows in a frame (`struct larp_online_pose` of guard.c).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    skeleton: u64,
    shared: u32,
    pub turns: u32,
    pub places: u32,
    /// Beside the game's own animation, 0 to 1.
    pub weight: f32,
    pub turn: [Turn; FRAME_TURNS],
    pub place: [Place; FRAME_PLACES],
}

impl Frame {
    pub const EMPTY: Frame = Frame {
        skeleton: 0,
        shared: 0,
        turns: 0,
        places: 0,
        weight: 0.0,
        turn: [Turn { bone: 0, q: [0.0; 4] }; FRAME_TURNS],
        place: [Place { bone: 0, at: [0.0; 3] }; FRAME_PLACES],
    };

    /// One bone more, if there is room.
    pub fn turned(&mut self, bone: u16, q: [f32; 4]) {
        if let Some(t) = self.turn.get_mut(self.turns as usize) {
            *t = Turn { bone: bone as u32, q };
            self.turns += 1;
        }
    }

    pub fn placed(&mut self, bone: u16, at: [f32; 3]) {
        if let Some(p) = self.place.get_mut(self.places as usize) {
            *p = Place { bone: bone as u32, at };
            self.places += 1;
        }
    }
}

const BUFFERS: usize = 3;
const NONE: u32 = u32::MAX;

/// One copy's pose. The tick alone writes, into a buffer that is neither shown nor being read; the
/// readers count themselves in and look again whether it is still the one shown.
struct Slot {
    skeleton: AtomicUsize,
    known: AtomicPtr<Known>,
    shown: AtomicU32,
    readers: [AtomicU32; BUFFERS],
    frames: [UnsafeCell<Frame>; BUFFERS],
}

// SAFETY: a frame is written only while it is not `shown` and has no reader, by the one thread that
// writes (`Board::show`), and read only between counting in with it `shown` and counting out.
unsafe impl Sync for Slot {}

impl Slot {
    const fn new() -> Slot {
        Slot {
            skeleton: AtomicUsize::new(0),
            known: AtomicPtr::new(null_mut()),
            shown: AtomicU32::new(NONE),
            readers: [const { AtomicU32::new(0) }; BUFFERS],
            frames: [const { UnsafeCell::new(Frame::EMPTY) }; BUFFERS],
        }
    }

    fn write(&self, f: &Frame) -> bool {
        let shown = self.shown.load(Ordering::SeqCst);
        let free = (0..BUFFERS).find(|&i| i as u32 != shown && self.readers[i].load(Ordering::SeqCst) == 0);
        let Some(i) = free else { return false };
        // SAFETY: not shown, so a reader that counts itself in from now on goes away again without
        // looking; none was in; the only writer.
        unsafe { *self.frames[i].get() = *f };
        self.shown.store(i as u32, Ordering::SeqCst);
        true
    }

    fn read<R>(&self, f: impl FnOnce(&Frame) -> R) -> Option<R> {
        for _ in 0..4 {
            let i = self.shown.load(Ordering::SeqCst);
            let readers = self.readers.get(i as usize)?;
            readers.fetch_add(1, Ordering::SeqCst);
            if self.shown.load(Ordering::SeqCst) == i {
                // SAFETY: shown after we counted in: whole, and not written again before we are out.
                let out = f(unsafe { &*self.frames[i as usize].get() });
                readers.fetch_sub(1, Ordering::SeqCst);
                return Some(out);
            }
            readers.fetch_sub(1, Ordering::SeqCst);
        }
        None
    }
}

/// Copies posed at once.
pub const SLOTS: usize = 32;

/// What the game's threads are to do with whose skeleton.
pub struct Board {
    slots: [Slot; SLOTS],
    /// Slots up to the last one used.
    used: AtomicUsize,
    /// The player's own, whose bones are only learned.
    own: AtomicUsize,
    own_known: AtomicPtr<Known>,
    /// The game faulted on what we read: nothing more, ever.
    broken: AtomicBool,
    pub written: AtomicU32,
}

pub static BOARD: Board = Board::new();

impl Board {
    pub const fn new() -> Board {
        Board {
            slots: [const { Slot::new() }; SLOTS],
            used: AtomicUsize::new(0),
            own: AtomicUsize::new(0),
            own_known: AtomicPtr::new(null_mut()),
            broken: AtomicBool::new(false),
            written: AtomicU32::new(0),
        }
    }

    pub fn broken(&self) -> bool {
        self.broken.load(Ordering::Relaxed)
    }

    /// The player's own skeleton (0: none), to learn from.
    pub fn learn_from(&self, skeleton: usize, known: Option<&'static Known>) {
        self.own.store(0, Ordering::SeqCst);
        if let Some(k) = known {
            self.own_known.store(std::ptr::from_ref(k).cast_mut(), Ordering::SeqCst);
            self.own.store(skeleton, Ordering::SeqCst);
        }
    }

    /// What `skeleton` shows from now on, in `slot`. From the tick only.
    pub fn show(&self, slot: usize, skeleton: usize, known: &'static Known, f: &mut Frame) {
        let Some(s) = self.slots.get(slot) else { return };
        (f.skeleton, f.shared) = (skeleton as u64, known.rig.shared as u32);
        if s.skeleton.load(Ordering::SeqCst) != skeleton {
            s.skeleton.store(0, Ordering::SeqCst);
            s.shown.store(NONE, Ordering::SeqCst);
        }
        // With every buffer being read the one shown stays, for a frame.
        s.write(f);
        s.known.store(std::ptr::from_ref(known).cast_mut(), Ordering::SeqCst);
        s.skeleton.store(skeleton, Ordering::SeqCst);
        self.used.fetch_max(slot + 1, Ordering::SeqCst);
    }

    pub fn hide(&self, slot: usize) {
        if let Some(s) = self.slots.get(slot) {
            s.skeleton.store(0, Ordering::SeqCst);
            s.shown.store(NONE, Ordering::SeqCst);
        }
    }

    /// Whether another skeleton's pose is in this slot.
    pub fn taken(&self, slot: usize, skeleton: usize) -> bool {
        self.slots.get(slot).is_none_or(|s| ![0, skeleton].contains(&s.skeleton.load(Ordering::SeqCst)))
    }

    fn slot_of(&self, skeleton: usize) -> Option<&Slot> {
        let used = self.used.load(Ordering::Acquire).min(SLOTS);
        self.slots[..used].iter().find(|s| s.skeleton.load(Ordering::Acquire) == skeleton)
    }

    fn known_of(p: &AtomicPtr<Known>) -> Option<&'static Known> {
        // SAFETY: null or one of `known`'s, which are never freed.
        unsafe { p.load(Ordering::Acquire).as_ref() }
    }

    /// Writes what the skeleton is to show. What is known of its bones, if it is one of ours.
    fn write(&self, at: [usize; 3]) -> Option<&'static Known> {
        let slot = self.slot_of(at[0])?;
        let known = Self::known_of(&slot.known)?;
        slot.read(|f| {
            // One of the game's own bones written before it is known as such never would be known.
            if f.skeleton != at[0] as u64 || f.shared != known.rig.shared as u32 || f.weight <= 0.0 || !known.ready() {
                return;
            }
            // SAFETY: guarded; the pose data this thread builds the skeleton from, a whole frame of
            // ours and a byte for each of the `f.shared` bones.
            let n = unsafe { larp_online_pose_write(at[0], at[1], at[2], f, known.bones.as_ptr()) };
            if n < 0 {
                self.broken.store(true, Ordering::Relaxed);
            } else {
                self.written.fetch_add(1, Ordering::Relaxed);
            }
        });
        Some(known)
    }

    fn idle(&self) -> bool {
        self.broken() || self.used.load(Ordering::Acquire) == 0 && self.own.load(Ordering::Acquire) == 0
    }

    /// Around the game's step for the muscles.
    fn muscles(&self, job: usize, run: impl FnOnce() -> usize) -> usize {
        if self.idle() {
            return run();
        }
        let mut at = [0u64; 3];
        // SAFETY: guarded; `at` has room for the three.
        match unsafe { larp_online_pose_job(job, at.as_mut_ptr()) } {
            1 => {}
            0 => return run(),
            _ => {
                self.broken.store(true, Ordering::Relaxed);
                return run();
            }
        }
        let at = at.map(|v| v as usize);
        let known = self.write(at).or_else(|| {
            let ours = self.own.load(Ordering::Acquire) == at[0];
            Self::known_of(&self.own_known).filter(|_| ours)
        });
        match known {
            Some(k) => k.learn(at, run),
            None => run(),
        }
    }

    /// Before the skeleton is built: a body far off has no step for the muscles.
    fn build(&self, at: [usize; 3]) {
        if !self.idle() {
            self.write(at);
        }
    }
}

/// # Safety
/// Only as the detour of [`MUSCLES`].
pub unsafe extern "system" fn muscles_detour(job: usize) -> usize {
    let at = ORIG_MUSCLES.load(Ordering::Acquire);
    if at == 0 {
        return 0;
    }
    BOARD.muscles(job, || {
        // SAFETY: the title's own call, handed on to the function's trampoline.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(at)(job) }
    })
}

/// # Safety
/// Only as the detour of [`BUILD`].
pub unsafe extern "system" fn build_detour(skeleton: usize, frame: usize, map: usize, defaults: usize) -> usize {
    BOARD.build([skeleton, frame, map]);
    let at = ORIG_BUILD.load(Ordering::Acquire);
    if at == 0 {
        return 0;
    }
    // SAFETY: the title's own call, handed on to the function's trampoline.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, usize, usize) -> usize>(at)(skeleton, frame, map, defaults) }
}

// ---- on the tick -----------------------------------------------------------------------------------

/// The shared bones of a skeleton in the body's space, as they were last built.
#[derive(Debug, Default)]
pub struct Drawn {
    bones: Vec<[[f32; 4]; 3]>,
    parents: Vec<i16>,
    /// How many the last read gave; 0: none are built, or there are too many; below: it faulted.
    pub got: i32,
}

impl Drawn {
    /// Reads a skeleton; false: it cannot be, or it is none we can show.
    pub fn read(&mut self, skeleton: usize) -> bool {
        self.bones.resize(MAX_SHARED, [[0.0; 4]; 3]);
        self.parents.resize(MAX_SHARED, -1);
        // SAFETY: guarded; both have room for as many as asked.
        let n = unsafe { larp_online_pose_read(skeleton, self.bones.as_mut_ptr().cast(), self.parents.as_mut_ptr(), MAX_SHARED as u32) };
        self.got = n;
        self.bones.truncate(n.max(0) as usize);
        self.parents.truncate(n.max(0) as usize);
        n >= seventh_proto::pose::ROOTS as i32
    }

    pub fn len(&self) -> usize {
        self.bones.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }

    pub fn parent(&self, i: usize) -> Option<usize> {
        usize::try_from(self.parents[i]).ok()
    }

    pub fn turn(&self, i: usize) -> [f32; 4] {
        self.bones[i][0]
    }

    pub fn place(&self, i: usize) -> [f32; 3] {
        let [x, y, z, _] = self.bones[i][1];
        [x, y, z]
    }

    /// A print of what hangs on what (FNV-1a), with how many there are.
    pub fn rig(&self) -> Rig {
        let mut h = 0x811C_9DC5u32;
        let mut eat = |b: u8| h = (h ^ b as u32).wrapping_mul(0x0100_0193);
        (self.len() as u32).to_le_bytes().into_iter().for_each(&mut eat);
        self.parents.iter().flat_map(|p| p.to_le_bytes()).for_each(&mut eat);
        Rig { shared: self.len() as u16, print: h }
    }
}

/// `(address of a handle)` -> the ped
const FROM_REF: usize = 0xC5_1680;
/// `(ped)` -> its skeleton
const SKELETON: usize = 0x4E2_58A0;
const SITES: [Site; 2] = [
    Site {
        name: "FROM_REF",
        rva: FROM_REF,
        bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48],
    },
    Site { name: "SKELETON", rva: SKELETON, bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE] },
];
/// A ped's own `(ped, &place, 1, 1, at once)`, in its table of functions; and those it may be.
const SET_PLACE: usize = 0x178;
const PLACERS: [Site; 3] = [
    Site {
        name: "SET_PLACE",
        rva: 0x1A5_7430,
        bytes: &[0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x90, 0, 0, 0, 0x8A, 0x9C, 0x24, 0xD0, 0, 0],
    },
    Site {
        name: "SET_PLACE",
        rva: 0x52A_E150,
        bytes: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x58],
    },
    Site {
        name: "SET_PLACE",
        rva: 0x52A_E040,
        bytes: &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x66, 0x83, 0xB9, 0xC0, 0, 0, 0, 0x0A, 0x48],
    },
];
/// `(number of a ped)` -> where its personality is kept, or 0
const MIND: usize = 0xBB_8540;
/// `(number, personality)`: what the script command does, but for a player. One it does not know
/// changes nothing, nor does the one it has.
const SET_MIND: usize = 0xB4_B170;
const MINDS: [Site; 2] = [
    Site { name: "MIND", rva: MIND, bytes: &[0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D] },
    Site { name: "SET_MIND", rva: SET_MIND, bytes: &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xCF] },
];
/// Which of the game's personalities it is.
const WHICH: usize = 0x15C;
/// The game's number of an object says what it is: a ped here.
const NUMBER: usize = 0x9C;
const KIND: u32 = 0x3E_0000;
const PED: u32 = 0x6_0000;

/// A handle or a place where the game reads it: aligned, as its own are.
#[repr(C, align(16))]
struct Aligned<T>(T);

/// The peds' objects, for what no script command gives.
#[derive(Debug, Default)]
pub struct Bodies {
    base: usize,
    skeletons: bool,
    placers: [bool; PLACERS.len()],
    minds: bool,
}

impl Bodies {
    pub fn at(base: usize) -> Bodies {
        let there = |s: &Site| same(base + s.rva, s.bytes);
        let skeletons = SITES.iter().all(|s| {
            let ok = there(s);
            if !ok {
                tracing::warn!("online: pose: other bytes at {} (+{:#x}): no bones", s.name, s.rva);
            }
            ok
        });
        Bodies { base, skeletons, placers: std::array::from_fn(|i| there(&PLACERS[i])), minds: MINDS.iter().all(there) }
    }

    fn object(&self, ped: Entity) -> Option<usize> {
        let of = Aligned(ped);
        let object = guarded(self.base, FROM_REF, &[(&raw const of) as u64])? as usize;
        (plausible(object) && read::<u32>(object + NUMBER)? & KIND == PED).then_some(object)
    }

    pub fn skeleton(&mut self, ped: Entity) -> Option<usize> {
        if !self.skeletons {
            return None;
        }
        let object = self.object(ped)?;
        let at = guarded(self.base, SKELETON, &[object as u64]);
        // Faulted (said there): not asked again.
        self.skeletons = at.is_some();
        at.map(|a| a as usize).filter(|&a| plausible(a))
    }

    /// Gives a ped a personality, the player's own too. Whether it had another.
    pub fn personality(&mut self, ped: Entity, hash: u32) -> Option<bool> {
        if !self.skeletons || !self.minds {
            return None;
        }
        // The ped cannot go in between.
        let _held = Held::take(self.base)?;
        let number = read::<u32>(self.object(ped)? + NUMBER)?;
        // Without a place for it the game would write to none.
        let mind = guarded(self.base, MIND, &[number as u64])? as usize;
        let was = read::<u16>(plausible(mind).then_some(mind + WHICH)?)?;
        self.minds = guarded(self.base, SET_MIND, &[number as u64, hash as u64]).is_some();
        Some(read::<u16>(mind + WHICH)? != was)
    }

    /// Puts a ped somewhere near as its own walking does: its clothes, its steps and what it does
    /// go on. False: it was not.
    pub fn nudge(&mut self, ped: Entity, to: [f32; 3]) -> bool {
        if !self.skeletons || !to.iter().all(|v| v.is_finite() && v.abs() < 50_000.0) {
            return false;
        }
        let Some(object) = self.object(ped) else { return false };
        let f = read::<usize>(object).and_then(|table| read::<usize>(table + SET_PLACE));
        let Some(i) = f.and_then(|f| PLACERS.iter().position(|p| self.base + p.rva == f)).filter(|&i| self.placers[i]) else {
            return false;
        };
        let at = Aligned([to[0], to[1], to[2], 0.0]);
        let done = guarded(self.base, PLACERS[i].rva, &[object as u64, (&raw const at) as u64, 1, 1, 0]).is_some();
        self.placers[i] = done;
        done
    }
}

#[cfg(test)]
pub(crate) mod fake {
    //! A skeleton and its pose data laid out as the game's, in memory of ours.

    use super::*;

    pub(crate) struct Body {
        pub(crate) skeleton: Vec<u64>,
        bones: Vec<[[f32; 4]; 3]>,
        parents: Vec<i16>,
        _holder: Vec<u64>,
        map: Vec<[u16; 6]>,
        pub(crate) data: Vec<[u32; 4]>,
        creature: Vec<u64>,
        maps: Vec<u64>,
        job: Vec<u64>,
        n: usize,
    }

    pub(crate) const UP: [f32; 3] = [0.0, 0.0, 0.1];

    impl Body {
        /// `n` bones in one line, one tenth of a metre apart.
        pub(crate) fn new(n: usize) -> Box<Body> {
            let mut b = Box::new(Body {
                skeleton: vec![0; 0x200 / 8],
                bones: vec![[[0.0, 0.0, 0.0, 1.0], [0.0; 4], [1.0; 4]]; 2 * n + 1],
                parents: (0..n as i16).map(|i| i - 1).collect(),
                _holder: vec![0; 16],
                // Place, turn and size of each, one after the other; then two of another use.
                map: Vec::new(),
                data: vec![[u32::MAX; 4]; 3 * n],
                creature: vec![0; 16],
                maps: vec![0; 1],
                job: vec![0; 16],
                n,
            });
            for i in 0..n {
                b.bones[n + 1 + i][1] = [0.0, 0.0, 0.1 * i as f32, 0.0];
            }
            // The map begins 0x20 into its object.
            b.map = vec![[0; 6]; n + 3];
            b.skeleton[0] = b.bones.as_ptr() as u64;
            b._holder[8] = b.parents.as_ptr() as u64;
            b.skeleton[3] = b._holder.as_ptr() as u64;
            b.skeleton[0x1D0 / 8] = n as u64;
            b.skeleton[0x1D8 / 8] = n as u64;
            let map = b.map.as_mut_ptr() as usize + 0x20;
            for i in 0..n {
                for k in 0..3 {
                    // SAFETY: inside `map`, which has room for the 0x20 before it.
                    unsafe { ((map + 12 * i + 2 * k) as *mut u16).write(((3 * i + k) * 4) as u16) };
                }
            }
            b.creature[8] = b.skeleton.as_ptr() as u64;
            b.maps[0] = b.map.as_ptr() as u64;
            b.job[5] = b.data.as_ptr() as u64;
            b.job[8] = b.creature.as_ptr() as u64;
            b.job[9] = b.maps.as_ptr() as u64;
            b
        }

        pub(crate) fn at(&self) -> usize {
            self.skeleton.as_ptr() as usize
        }

        pub(crate) fn rig(&self) -> Rig {
            let mut d = Drawn::default();
            assert!(d.read(self.at()));
            d.rig()
        }

        pub(crate) fn job(&self) -> usize {
            self.job.as_ptr() as usize
        }

        pub(crate) fn places(&self) -> [usize; 3] {
            [self.at(), self.data.as_ptr() as usize, self.map.as_ptr() as usize + 0x20]
        }

        /// The bone's turn and place in the body's space.
        pub(crate) fn draw(&mut self, i: usize, q: [f32; 4], at: [f32; 3]) {
            let n = self.n;
            self.bones[n + 1 + i][0] = q;
            self.bones[n + 1 + i][1] = [at[0], at[1], at[2], 0.0];
        }

        pub(crate) fn turn(&self, i: usize) -> [f32; 4] {
            // The threads of the hooks write it.
            // SAFETY: inside `data`.
            unsafe { self.data.as_ptr().add(3 * i + 1).read_volatile() }.map(f32::from_bits)
        }

        pub(crate) fn place(&self, i: usize) -> [f32; 4] {
            // SAFETY: as in `turn`.
            unsafe { self.data.as_ptr().add(3 * i).read_volatile() }.map(f32::from_bits)
        }

        pub(crate) fn set(&mut self, i: usize, q: Option<[f32; 4]>, at: Option<[f32; 3]>) {
            self.data[3 * i + 1] = q.map_or([u32::MAX; 4], |q| q.map(f32::to_bits));
            self.data[3 * i] = at.map_or([u32::MAX; 4], |p| [p[0], p[1], p[2], 0.0].map(f32::to_bits));
        }

        /// The game's animation: it has the bones up to `moved`, the step for the muscles the rest.
        pub(crate) fn frame(&mut self, board: &Board, moved: usize) {
            for i in 0..self.n {
                self.set(i, (i < moved).then_some([0.0, 0.0, 0.0, 1.0]), (i < moved).then_some(UP));
            }
            let (data, n) = (self.data.as_mut_ptr(), self.n);
            board.muscles(self.job(), || {
                for i in moved..n {
                    // SAFETY: inside `data`, which nothing else uses now.
                    unsafe { data.add(3 * i + 1).write([0.0, 0.0, 0.0, 1.0].map(f32::to_bits)) };
                }
                7
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{Body, UP};
    use super::*;

    const REST: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    const HALF: [f32; 4] = [0.0, 0.0, 1.0, 0.0];

    fn known_now(n: usize) -> &'static Known {
        Box::leak(Box::new(Known::new(Rig { shared: n as u16, print: 1 })))
    }

    fn frame(bones: &[u16], q: [f32; 4], at: [f32; 3], weight: f32) -> Frame {
        let mut f = Frame { weight, ..Frame::EMPTY };
        bones.iter().for_each(|&b| f.turned(b, q));
        f.placed(0, at);
        f.placed(1, at);
        f
    }

    /// A body whose bones up to 20 of 30 are known as an animation's.
    fn learned() -> (Box<Board>, Box<Body>, &'static Known) {
        let (board, mut body, known) = (Box::new(Board::new()), Body::new(30), known_now(30));
        board.learn_from(body.at(), Some(known));
        for _ in 0..STEPS_TO_KNOW {
            assert!(!known.ready());
            body.frame(&board, 20);
        }
        assert!(known.ready());
        (board, body, known)
    }

    #[test]
    fn which_bones_an_animation_moves_is_learned_from_the_game() {
        let (board, mut body, known) = learned();
        assert!((0..20).all(|i| known.animated(i)) && !(20..30).any(|i| known.animated(i)));
        // One that is worked out for a while, as of someone who lies there.
        body.frame(&board, 15);
        assert!(!known.animated(17));
        (0..59).for_each(|_| body.frame(&board, 20));
        assert!(!known.animated(17));
        body.frame(&board, 20);
        assert!(known.animated(17));
        // Known as one for good after some seconds, whoever drives or lies there then; one that was
        // always worked out never is.
        (0..FOR_GOOD).for_each(|_| body.frame(&board, 20));
        (0..200).for_each(|_| body.frame(&board, 5));
        assert!((0..20).all(|i| known.animated(i)) && !(20..30).any(|i| known.animated(i)));
    }

    #[test]
    fn a_copy_shows_the_pose_and_the_bones_the_game_works_out_are_its_own() {
        let (board, mut body, known) = learned();
        board.learn_from(0, None);
        let all: Vec<u16> = (0..30).collect();
        board.show(0, body.at(), known, &mut frame(&all, HALF, [0.0, 0.3, 0.9], 1.0));
        body.frame(&board, 20);
        assert!((0..20).all(|i| body.turn(i) == HALF) && (20..30).all(|i| body.turn(i) == REST));
        assert_eq!((body.place(0), body.place(2)), ([0.0, 0.3, 0.9, 0.0], [UP[0], UP[1], UP[2], 0.0]));
        assert_eq!(board.written.load(Ordering::Relaxed), 1);
        // A body far off: the step for the muscles is left out.
        body.set(5, Some(REST), None);
        board.build(body.places());
        assert_eq!(body.turn(5), HALF);
        // Another skeleton, and this one once it is over.
        let mut other = Body::new(30);
        other.frame(&board, 20);
        assert_eq!(other.turn(5), REST);
        board.hide(0);
        body.frame(&board, 20);
        assert_eq!(body.turn(5), REST);
    }

    #[test]
    fn half_way_in_it_is_half_way_between_the_game_and_the_pose() {
        let (board, mut body, known) = learned();
        let quarter = [0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2];
        // The same turn said the other way round is no longer a way.
        board.show(3, body.at(), known, &mut frame(&[0, 1, 2, 3, 9], quarter.map(|v| -v), [0.0, 0.0, 0.3], 0.5));
        body.frame(&board, 20);
        let q = body.turn(9);
        assert!((2.0 * q[2].atan2(q[3]) - std::f32::consts::FRAC_PI_4).abs() < 1e-3, "{q:?}");
        assert!((body.place(0)[2] - 0.2).abs() < 1e-6);
        // Where the game has nothing there is nothing to go half way from.
        body.frame(&board, 8);
        assert_eq!(body.turn(9), REST, "worked out, as before");
    }

    #[test]
    fn a_place_out_of_reach_and_another_rig_are_left_alone() {
        let (board, mut body, known) = learned();
        let mut f = frame(&[0, 1, 2, 3], HALF, [0.0, 0.0, 9.0], 1.0);
        f.placed(5, [0.0, 0.0, 0.5]);
        f.placed(6, [0.0, 0.0, 0.11]);
        f.turned(4_000, HALF);
        board.show(0, body.at(), known, &mut f);
        body.frame(&board, 20);
        assert_eq!([0, 1, 5].map(|i| body.place(i)[2]), [0.1; 3]);
        assert_eq!((body.place(6)[2], body.turn(0)), (0.11, HALF));
        let other = known_now(29);
        other.steps.store(STEPS_TO_KNOW, Ordering::Relaxed);
        board.show(0, body.at(), other, &mut f);
        body.frame(&board, 20);
        assert_eq!(body.turn(0), REST);
        assert!(!board.broken());
    }

    #[test]
    fn a_fault_turns_it_off_for_good_and_the_game_goes_on() {
        let board = Box::new(Board::new());
        board.learn_from(0x10, Some(known_now(30)));
        assert_eq!(board.muscles(0x10, || 7), 7);
        assert!(board.broken());
        assert_eq!(board.muscles(0x10, || 8), 8);
        assert!(!Drawn::default().read(0x10));
    }

    #[test]
    fn threads_that_read_while_it_is_written_only_ever_see_whole_poses() {
        let slot = Slot::new();
        let stop = AtomicBool::new(false);
        let seen = AtomicU32::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    while !stop.load(Ordering::Relaxed) {
                        let whole = slot.read(|f| f.turn.iter().all(|t| t.bone == f.turns) && f.place.iter().all(|p| p.bone == f.turns));
                        if let Some(whole) = whole {
                            assert!(whole);
                            seen.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                });
            }
            let mut f = Frame::EMPTY;
            let mut written = 0;
            for i in 1..60_000u32 {
                f.turns = i;
                f.turn.iter_mut().for_each(|t| t.bone = i);
                f.place.iter_mut().for_each(|p| p.bone = i);
                written += slot.write(&f) as u32;
            }
            stop.store(true, Ordering::Relaxed);
            assert!(written > 100, "{written}");
        });
        assert!(seen.load(Ordering::Relaxed) > 100);
    }

    #[test]
    fn a_drawn_skeleton_is_read_with_its_print() {
        let mut a = Drawn::default();
        let mut body = Body::new(12);
        body.draw(3, HALF, [1.0, 2.0, 3.0]);
        assert!(a.read(body.at()));
        assert_eq!((a.len(), a.parent(0), a.parent(3), a.turn(3), a.place(3)), (12, None, Some(2), HALF, [1.0, 2.0, 3.0]));
        let mut b = Drawn::default();
        assert!(b.read(Body::new(12).at()));
        assert_eq!(a.rig(), b.rig());
        assert!(b.read(Body::new(13).at()));
        assert_ne!(a.rig(), b.rig());
        assert!(!b.read(Body::new(2).at()), "too few to be anybody");
    }

    #[test]
    fn another_build_gives_no_skeleton() {
        let image = vec![0u8; 0x52A_E200];
        let mut b = Bodies::at(image.as_ptr() as usize);
        assert_eq!((b.skeleton([1, 2]), b.nudge([1, 2], [0.0; 3])), (None, false));
    }
}
