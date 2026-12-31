//! The parts of the game the script commands do not give: the full map's app, the fog over it, the
//! story's icons, and the task a ped creation returns. Known layouts of build 1.0.2.1 only: the
//! engine installs the client on that build alone, and every site is compared byte for byte before
//! its feature is used; a mismatch or a fault turns that feature off, nothing else.
//!
//! The addresses and the methods come from VI:MP (GPL-3.0: `client/mapreveal.h`,
//! `client/freeroam.h`, `client/host/spawn.cpp`, the last adapted there from ViceHook, MIT,
//! Copyright (c) 2026 Ethan Aldrich). See CREDITS.md.

use std::collections::HashMap;
use std::ffi::c_void;

use larp_weather::game::read;

use crate::atlas::{Atlas, Tables};
use crate::natives::Entity;

unsafe extern "C" {
    fn larp_online_call(f: *mut c_void, args: *const u64, out: *mut u64) -> i32;
    fn larp_online_call10(f: *mut c_void, args: *const u64, out: *mut u64) -> i32;
    fn larp_online_call_f32(f: *mut c_void, a: u64, b: u32, c: f32) -> i32;
    fn larp_online_write_f32(at: *mut f32, v: f32) -> i32;
    fn larp_online_write_u32(at: *mut u32, v: u32) -> i32;
    fn larp_online_story_blips(pool_at: usize, ids: *mut u32, max: i32) -> i32;
    fn larp_online_missions_off(size_at: usize, groups_at: usize) -> i32;
}

pub(crate) struct Site {
    pub(crate) name: &'static str,
    pub(crate) rva: usize,
    pub(crate) bytes: &'static [u8],
}

const UI_APP_INIT: usize = 0x4EC_8B40;
const IS_MAP_ACTIVE: usize = 0x4EC_8A80;
const PARAMS_INIT: usize = 0x230_9DB0;
const LAUNCH_UI_APP: usize = 0x230_98C0;
const UI_APP_MANAGER: usize = 0x999_ABD8;
/// The "map" app's name hash.
const MAP_APP: u64 = 0x8646_B488;

const MAP_SITES: [Site; 4] = [
    Site { name: "UI_APP_INIT", rva: UI_APP_INIT, bytes: &[0xE9, 0x1B, 0, 0, 0, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC] },
    Site {
        name: "IS_MAP_ACTIVE",
        rva: IS_MAP_ACTIVE,
        bytes: &[
            0x48, 0x83, 0xEC, 0x28, 0xE8, 0xB7, 0, 0, 0, 0xE8, 0xC2, 0, 0, 0, 0x0F, 0xB7, 0x50, 0x28, 0x48, 0x8B, 0x48, 0x20,
        ],
    },
    Site {
        name: "UI_APP_PARAMS_INIT",
        rva: PARAMS_INIT,
        bytes: &[
            0x48, 0x89, 0xC8, 0xC5, 0xF8, 0x57, 0xC0, 0x48, 0xC7, 0x41, 0x10, 0, 0, 0, 0, 0xC5, 0xF8, 0x11, 0x01, 0x89, 0x51,
            0x18, 0xC3,
        ],
    },
    Site {
        name: "LAUNCH_UI_APP",
        rva: LAUNCH_UI_APP,
        bytes: &[
            0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x70, 0x89, 0xD0, 0x8A, 0x94, 0x24, 0xB0, 0, 0, 0, 0x8A, 0x9C, 0x24, 0xB8, 0,
            0, 0,
        ],
    },
];

/// The game's strong handles: `(holder, object)` and `(holder)`.
const PIN: usize = 0x381_A110;
const UNPIN: usize = 0x205_D410;
const TASK_SITES: [Site; 2] = [
    Site {
        name: "PIN",
        rva: PIN,
        bytes: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x89, 0xD7],
    },
    Site {
        name: "UNPIN",
        rva: UNPIN,
        bytes: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x83, 0x39, 0],
    },
];

/// `mov rcx, [the blip pool]`.
const BLIP_POOL: usize = 0x7BC_6828;
const BLIP_SITES: [Site; 1] =
    [Site { name: "BLIP_POOL", rva: 0xC1_C166, bytes: &[0x48, 0x8B, 0x0D, 0xBB, 0xA6, 0xFA, 0x06] }];
/// The game's own lookup of the places on the map, reading both.
const PLACES_SIZE: usize = 0x9E2_5070;
const PLACES_GROUPS: usize = 0x9E2_5078;
const PLACE_SITES: [Site; 2] = [
    Site { name: "PLACES_SIZE", rva: 0x2F0_4FE9, bytes: &[0x8B, 0x15, 0x81, 0, 0xF2, 0x06] },
    Site { name: "PLACES_GROUPS", rva: 0x2F0_4FF6, bytes: &[0x48, 0x8B, 0x05, 0x7B, 0, 0xF2, 0x06] },
];

/// The map's volumes: the table's capacity and the table (16-byte entries, the id first, 0: empty).
const FOG_CAPACITY: usize = 0xAB5_D228;
const FOG_TABLE: usize = 0xAB5_D230;
const FOG_MAP: u64 = 0x3654_8962;
/// `(b, map)`
const FOW_SHOULD_UPDATE: u64 = 0x0815_AC2C_9CD5_5EF4;
/// `(volume id, map)`
const FOW_REVEAL_VOLUME: u64 = 0xD914_996C_7138_7FF6;
/// `(blip, modifier)`
const BLIP_ADD_MODIFIER: u64 = 0x40E9_21D0_99D2_C9B5;
const MODIFIER_HIDDEN: u64 = 0xB946_AEF0;

const FOG_AFTER_MS: u64 = 2_000;
const FOG_AGAIN_MS: u64 = 5 * 60 * 1000;
const FOG_PER_FRAME: u32 = 256;
const ICONS_EVERY_MS: u64 = 2_000;

/// The task types of the creations, as their records' hashes (the token differs per script program).
pub const PED_TASK_TYPE: u64 = 0x50C4_00F3_3D4A_0D55;
pub const VEHICLE_TASK_TYPE: u64 = 0xB160_382E_3F59_FF92;
pub const OBJECT_TASK_TYPE: u64 = 0x5A67_CA80_1EB4_3EC7;
const TOKENS_KEPT: usize = 16;
const TASK_FRAMES: u32 = 300;

/// What a ped creation has come to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PedTask {
    Waiting,
    Done(Entity),
    Refused,
}

struct Pending {
    /// The strong handle, written by the game: its address must not change while pinned.
    holder: Box<[u64; 4]>,
    frames: u32,
}

/// A script command run by its id: `None` when it is not bound or faulted.
pub type Command<'a> = &'a mut dyn FnMut(u64, &[u64]) -> Option<[u64; 4]>;

pub struct Title {
    base: usize,
    size: usize,
    map: bool,
    tasks: bool,
    blips: bool,
    places: bool,
    fog: bool,
    /// The tokens found: (program, task type, token).
    tokens: Vec<(usize, u64, u64)>,
    pending: HashMap<u32, Pending>,
    next_ticket: u32,
    up_since: Option<u64>,
    /// The entry the running fog pass is at, or when the last one ended.
    fog_at: Option<u32>,
    fog_done: Option<u64>,
    fog_ids: u32,
    icons_at: u64,
    icons_hidden: u32,
    missions_off: u32,
    atlas: Atlas,
    players: crate::whereabouts::Dots,
    machines: crate::machines::Machines,
}

/// See [`Title::no_script`]: the script runs again once it is dropped.
pub struct NoScript {
    slot: *mut usize,
    was: usize,
}

impl Drop for NoScript {
    fn drop(&mut self) {
        // SAFETY: the slot of the thread this was made on, which it cannot leave (a raw pointer).
        unsafe { self.slot.write(self.was) };
    }
}

impl Title {
    /// The image at `base`, `size` bytes, checked site by site.
    pub fn at(base: usize, size: usize) -> Title {
        let good = |sites: &[Site], what: &str| {
            let bad = sites.iter().find(|s| !same(base + s.rva, s.bytes));
            if let Some(s) = bad {
                tracing::warn!("online: {} is not what build 1.0.2.1 has there: {what} off", s.name);
            }
            bad.is_none()
        };
        let map = good(&MAP_SITES, "the map key");
        let blips = good(&BLIP_SITES, "hiding the story's icons");
        let places = good(&PLACE_SITES, "taking the missions off the map");
        Title {
            base,
            size,
            map,
            tasks: good(&TASK_SITES, "bodies for the other players"),
            blips,
            places,
            fog: map,
            tokens: Vec::new(),
            pending: HashMap::new(),
            next_ticket: 1,
            up_since: None,
            fog_at: None,
            fog_done: None,
            fog_ids: 0,
            icons_at: 0,
            icons_hidden: 0,
            missions_off: 0,
            machines: crate::machines::Machines::at(base),
            players: Default::default(),
            atlas: Atlas::new(Tables {
                base,
                places: places.then_some((base + PLACES_SIZE, base + PLACES_GROUPS)),
                icons: blips.then_some(base + BLIP_POOL),
            }),
        }
    }

    pub(crate) fn base(&self) -> usize {
        self.base
    }

    fn inside(&self, p: usize) -> bool {
        (self.base..self.base + self.size).contains(&p)
    }

    /// A game function at `at`, guarded; `None` if it faulted.
    fn call(&self, at: usize, args: &[u64]) -> Option<u64> {
        guarded(self.base, at.wrapping_sub(self.base), args)
    }

    // ---- the map -------------------------------------------------------------------------------

    pub fn map_available(&self) -> bool {
        self.map
    }

    pub fn map_open(&mut self) -> bool {
        if !self.map {
            return false;
        }
        match self.call(self.base + IS_MAP_ACTIVE, &[]) {
            Some(r) => r & 0xFF != 0,
            None => {
                self.map = false;
                false
            }
        }
    }

    /// Opens the full map, without the pause menu (its entry stays greyed until the prologue was
    /// played, which it never is online).
    pub fn launch_map(&mut self) -> bool {
        #[repr(align(16))]
        struct Params([u8; 32]);
        if !self.map {
            return false;
        }
        let opened = (|| {
            self.call(self.base + UI_APP_INIT, &[])?;
            let manager = read::<usize>(self.base + UI_APP_MANAGER).filter(|&m| m >= 0x1_0000)?;
            let mut params = Params([0; 32]);
            let p = params.0.as_mut_ptr() as u64;
            self.call(self.base + PARAMS_INIT, &[p, 0])?;
            // (manager, app, sub app, params, close existing, direct)
            self.call(self.base + LAUNCH_UI_APP, &[manager as u64, MAP_APP, 0, p, 0, 0])
        })();
        if opened.is_none() {
            self.map = false;
            tracing::warn!("online: the full map could not be opened: the map key is the game's again");
        }
        opened.is_some()
    }

    /// The map kept free of the story, once a frame in freeroam: the fog lifted 2 s after the
    /// arrival and every 5 minutes (volumes loaded since), the story's icons every 2 s; then the
    /// rest of it opened ([`crate::atlas`]).
    pub fn map_upkeep(&mut self, now: u64, command: Command) {
        let since = *self.up_since.get_or_insert(now);
        if now.saturating_sub(since) >= FOG_AFTER_MS {
            self.lift_fog(now, command);
        }
        if now >= self.icons_at {
            self.icons_at = now + ICONS_EVERY_MS;
            self.hide_icons(command);
        }
        if self.places && self.blips {
            self.atlas.step(now, now.saturating_sub(since), command);
        }
    }

    /// The other players on the map ([`crate::whereabouts`]).
    pub fn show_players(&mut self, now: u64, seen: &[crate::whereabouts::Seen], command: Command) {
        self.players.step(now, seen, command);
    }

    /// The game's own place nearest to `at`, among those opened, and how far.
    pub fn place_near(&self, at: [f32; 3]) -> Option<(crate::atlas::Known, f32)> {
        self.atlas.place_near(at)
    }

    /// The game's own places with a service ([`crate::shops`]).
    pub fn spots(&self) -> &[crate::atlas::Spot] {
        self.atlas.spots()
    }

    /// The cash machines around a place.
    pub fn machines(&mut self, around: [f32; 3]) -> Vec<[f32; 3]> {
        self.machines.around(around)
    }

    /// The world went away (a loading screen): the fog is lifted again in the next one.
    pub fn world_gone(&mut self) {
        self.up_since = None;
        self.fog_at = None;
        self.fog_done = None;
        self.atlas.world_gone();
        self.players.world_gone();
    }

    fn lift_fog(&mut self, now: u64, command: Command) {
        if !self.fog || self.fog_done.is_some_and(|t| now.saturating_sub(t) < FOG_AGAIN_MS) {
            return;
        }
        let capacity = read::<u32>(self.base + FOG_CAPACITY).unwrap_or(0);
        let table = read::<usize>(self.base + FOG_TABLE).unwrap_or(0);
        if capacity == 0 || !capacity.is_power_of_two() || capacity > 1 << 22 || table < 0x1_0000 {
            self.fog_done = Some(now);
            return;
        }
        let Some(from) = self.fog_at else {
            if command(FOW_SHOULD_UPDATE, &[1, FOG_MAP]).is_none() {
                self.fog = false;
                return;
            }
            self.fog_ids = 0;
            self.fog_at = Some(0);
            return;
        };
        let to = (from + FOG_PER_FRAME).min(capacity);
        for i in from..to {
            let id = read::<u32>(table + i as usize * 16);
            if id == Some(0) {
                continue;
            }
            if id.and_then(|id| command(FOW_REVEAL_VOLUME, &[id as u64, FOG_MAP])).is_none() {
                self.fog = false;
                tracing::warn!("online: lifting the map's fog failed at entry {i}: the rest stays covered");
                return;
            }
            self.fog_ids += 1;
        }
        if to < capacity {
            self.fog_at = Some(to);
        } else {
            self.fog_at = None;
            if self.fog_done.replace(now).is_none() {
                tracing::info!("online: the map's fog lifted from {} volumes", self.fog_ids);
            }
        }
    }

    fn hide_icons(&mut self, command: Command) {
        if self.blips {
            let mut ids = [0u32; 64];
            // SAFETY: guarded walk of the pool the checked site reads; `ids` holds 64.
            let n = unsafe { larp_online_story_blips(self.base + BLIP_POOL, ids.as_mut_ptr(), ids.len() as i32) };
            if n < 0 {
                self.blips = false;
                tracing::warn!("online: the map's icons could not be read: the story's stay");
            }
            for &id in &ids[..n.max(0) as usize] {
                if command(BLIP_ADD_MODIFIER, &[id as u64, MODIFIER_HIDDEN]).is_some_and(|r| r[0] & 0xFF != 0) {
                    self.icons_hidden += 1;
                }
            }
        }
        if self.places {
            // SAFETY: guarded walk of the table the checked sites read.
            let n = unsafe { larp_online_missions_off(self.base + PLACES_SIZE, self.base + PLACES_GROUPS) };
            if n < 0 {
                self.places = false;
                tracing::warn!("online: the map's places could not be read: the missions stay in its lists");
            } else {
                self.missions_off += n as u32;
            }
        }
    }

    /// (story icons hidden, missions taken off the map), for the log.
    pub fn icons(&self) -> (u32, u32) {
        (self.icons_hidden, self.missions_off)
    }

    // ---- ped creation --------------------------------------------------------------------------

    /// The last cell of a creation command: the calling script program's own token of that
    /// command's task type.
    pub fn token_of(&mut self, task: u64) -> Option<u64> {
        if !self.tasks {
            return None;
        }
        let program = self.program()?;
        if let Some(t) = self.tokens.iter().find(|t| t.0 == program && t.1 == task) {
            return Some(t.2);
        }
        // The program's type ranges: {module, _, first token | end << 32}; a module's records are
        // 136 bytes each, the type's hash at +0x10.
        let count = read::<u32>(program + 0x144)?.min(64) as usize;
        let ranges = read::<usize>(program + 0x148)?;
        for i in 0..count {
            let Some([module, _, tokens]) = read::<[u64; 3]>(ranges + i * 24) else { continue };
            let Some(records) = read::<usize>((module as usize).wrapping_add(0x30)) else { continue };
            let (first, end) = (tokens as u32, (tokens >> 32) as u32);
            for k in 0..end.saturating_sub(first).min(1 << 17) {
                match read::<u64>(records + k as usize * 136 + 0x10) {
                    Some(t) if t == task => {
                        let token = (first + k) as u64;
                        if self.tokens.len() >= TOKENS_KEPT {
                            self.tokens.clear();
                        }
                        self.tokens.push((program, task, token));
                        return Some(token);
                    }
                    Some(_) => {}
                    None => break,
                }
            }
        }
        None
    }

    /// As long as this is held no script is running, as far as the title can tell.
    pub fn no_script(&self) -> Option<NoScript> {
        self.program()?;
        let slot = (tls_block()? + 0x1478) as *mut usize;
        // SAFETY: the calling thread's own slot, which `program` just read a live context from.
        let was = unsafe { slot.replace(0) };
        Some(NoScript { slot, was })
    }

    /// The script program running on this thread.
    fn program(&self) -> Option<usize> {
        let context = read::<usize>(tls_block()? + 0x1478).filter(|&p| p != 0)?;
        let functions = read::<usize>(context).filter(|&p| self.inside(p))?;
        let program_of = read::<usize>(functions + 0x20).filter(|&p| self.inside(p))?;
        self.call(program_of, &[context as u64]).map(|p| p as usize).filter(|&p| p >= 0x1_0000)
    }

    /// Holds the task a creation returned (the game would drop it at the end of the frame).
    pub fn hold_task(&mut self, task: u64) -> Option<u32> {
        read::<[u64; 8]>(task as usize)?;
        let mut holder = Box::new([0u64; 4]);
        self.call(self.base + PIN, &[holder.as_mut_ptr() as u64, task])?;
        if holder[0] as u32 == 0 {
            return None;
        }
        let ticket = self.next_ticket;
        self.next_ticket = self.next_ticket.wrapping_add(1).max(1);
        self.pending.insert(ticket, Pending { holder, frames: 0 });
        Some(ticket)
    }

    /// Asked once a frame until it is not `Waiting` any more.
    pub fn poll_task(&mut self, ticket: u32) -> PedTask {
        let Some(p) = self.pending.get_mut(&ticket) else { return PedTask::Refused };
        p.frames += 1;
        let (handle, frames) = (p.holder[0] as u32, p.frames);
        // Status byte at +0x12 (5: done), an error at +0x20, the entity at +0x28.
        let done = resolve(handle).and_then(read::<[u64; 8]>).filter(|q| (q[2] >> 16) & 0xFF == 5);
        let Some(q) = done else {
            if frames >= TASK_FRAMES {
                // Released while running, a task corrupts the game's heap: it stays held for good.
                if let Some(p) = self.pending.remove(&ticket) {
                    Box::leak(p.holder);
                }
                tracing::warn!("online: a ped, a vehicle or an object was not made after {TASK_FRAMES} frames");
                return PedTask::Refused;
            }
            return PedTask::Waiting;
        };
        if let Some(mut p) = self.pending.remove(&ticket) {
            let _ = self.call(self.base + UNPIN, &[p.holder.as_mut_ptr() as u64]);
        }
        if q[4] != 0 || (q[5] == 0 && q[6] == 0) { PedTask::Refused } else { PedTask::Done([q[5], q[6]]) }
    }
}

/// The function at `base + rva`, guarded; `None` if it faulted.
pub(crate) fn guarded(base: usize, rva: usize, args: &[u64]) -> Option<u64> {
    let mut a = [0u64; 6];
    a[..args.len()].copy_from_slice(args);
    let mut out = 0u64;
    // SAFETY: guarded; the callers name a function of the checked build (or of a table inside the
    // image) taking integer or pointer arguments, run on a game script thread.
    let code = unsafe { larp_online_call(base.wrapping_add(rva) as *mut c_void, a.as_ptr(), &mut out) };
    if code != 0 {
        tracing::warn!("online: a game function at +{rva:#x} faulted ({code:#010x})");
        return None;
    }
    Some(out)
}

/// [`guarded`] for a function of at most ten arguments.
pub(crate) fn guarded_10(base: usize, rva: usize, args: &[u64]) -> Option<u64> {
    let mut a = [0u64; 10];
    a[..args.len()].copy_from_slice(args);
    let mut out = 0u64;
    // SAFETY: as in `guarded`.
    let code = unsafe { larp_online_call10(base.wrapping_add(rva) as *mut c_void, a.as_ptr(), &mut out) };
    if code != 0 {
        tracing::warn!("online: a game function at +{rva:#x} faulted ({code:#010x})");
        return None;
    }
    Some(out)
}

/// [`guarded`] for a function of a pointer, an int and a float.
pub(crate) fn call_with_f32(base: usize, rva: usize, a: usize, b: u32, c: f32) -> Option<()> {
    // SAFETY: as in `guarded`.
    let code = unsafe { larp_online_call_f32(base.wrapping_add(rva) as *mut c_void, a as u64, b, c) };
    if code != 0 {
        tracing::warn!("online: a game function at +{rva:#x} faulted ({code:#010x})");
    }
    (code == 0).then_some(())
}

/// Writes game memory; `false` if that faulted. The callers just read what they replace.
pub(crate) fn write_f32(at: usize, v: f32) -> bool {
    // SAFETY: guarded; an aligned number of the game's own, changed on a game script thread.
    at % 4 == 0 && unsafe { larp_online_write_f32(at as *mut f32, v) } == 0
}

/// [`write_f32`] for a whole number.
pub(crate) fn write_u32(at: usize, v: u32) -> bool {
    // SAFETY: as in `write_f32`.
    at % 4 == 0 && unsafe { larp_online_write_u32(at as *mut u32, v) } == 0
}

/// Where a strong handle points now (the game moves its objects).
fn resolve(handle: u32) -> Option<usize> {
    let table = read::<usize>(tls_block()? + 0x1470)?;
    let slots = read::<usize>(table + 0x1610)?;
    let stride = read::<u32>(table + 0x161C)? as usize;
    let at = read::<u64>(slots + ((handle >> 4) & 0xFF_FFFF) as usize * stride)?;
    Some((at & 0x00FF_FFFF_FFFF_FFFF) as usize).filter(|&p| p != 0)
}

#[cfg(windows)]
fn tls_block() -> Option<usize> {
    larp_loader::title_tls_block()
}

#[cfg(not(windows))]
fn tls_block() -> Option<usize> {
    None
}

pub(crate) fn same(at: usize, bytes: &[u8]) -> bool {
    bytes.iter().enumerate().all(|(i, &b)| read::<u8>(at + i) == Some(b))
}

/// Whether the function at `rva` starts as the converted game (`larp-convert`) leaves one that our
/// engine takes over: a jump over its first five bytes to a stub in the image itself, the rest of
/// `bytes` as it was. It may be called as the title calls it, never patched. A mod's jump leaves
/// the image.
pub(crate) fn taken_over(base: usize, rva: usize, bytes: &[u8]) -> bool {
    let at = base + rva;
    let size = || read::<u32>(base + 0x3C).and_then(|pe| read::<u32>(base + pe as usize + 0x50));
    bytes.len() > 5
        && read::<u8>(at) == Some(0xE9)
        && same(at + 5, &bytes[5..])
        && read::<i32>(at + 1).is_some_and(|to| {
            (rva as i64 + 5 + i64::from(to)).try_into().is_ok_and(|to: u32| to >= 0x1000 && size().is_some_and(|size| to < size))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_our_engine_took_over_in_the_converted_game_is_known_and_a_mods_jump_is_not() {
        let mut image = vec![0u8; 0x3000];
        let mut put = |at: usize, b: &[u8]| {
            image[at..at + b.len()].copy_from_slice(b);
            image.as_ptr() as usize
        };
        let was = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
        put(0x3C, &0x80u32.to_le_bytes());
        put(0x80 + 0x50, &0x3000u32.to_le_bytes());
        let base = put(0x1100, &was);
        assert!(!taken_over(base, 0x1100, &was), "its own code is no jump");
        let jump = |to: i32| [&[0xE9][..], &(to - 0x1105).to_le_bytes()].concat();
        assert!(taken_over(put(0x1100, &jump(0x2000)), 0x1100, &was));
        assert!(!taken_over(put(0x1100, &jump(0x3000)), 0x1100, &was), "out of the image");
        assert!(!taken_over(put(0x1100, &jump(-0x1000)), 0x1100, &was), "out of the image");
        put(0x1100, &jump(0x2000));
        assert!(!taken_over(put(0x1106, &[0xCC]), 0x1100, &was), "other code behind it");
    }

    #[test]
    fn another_build_leaves_every_feature_off() {
        // An image of zeros as large as the farthest site read at start.
        let image = vec![0u8; UI_APP_INIT + 0x100];
        let mut t = Title::at(image.as_ptr() as usize, image.len());
        assert!(!t.map_available() && !t.tasks && !t.blips && !t.places && !t.fog);
        assert!(!t.map_open() && !t.launch_map());
        assert_eq!(t.token_of(PED_TASK_TYPE), None);
        assert_eq!(t.poll_task(7), PedTask::Refused, "a ticket never given");
        let mut asked = 0;
        t.map_upkeep(0, &mut |_, _| {
            asked += 1;
            None
        });
        t.map_upkeep(10_000, &mut |_, _| {
            asked += 1;
            None
        });
        assert_eq!(asked, 0);
    }

    extern "system" fn add(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> u64 {
        a + b * 10 + c * 100 + d * 1000 + e * 10_000 + f * 100_000
    }

    extern "system" fn faults() -> u64 {
        // SAFETY: none: the point is the access violation, caught by the guard.
        unsafe { std::ptr::read_volatile(std::hint::black_box(8) as *const u64) }
    }

    #[test]
    fn a_guarded_call_passes_six_arguments_and_survives_a_fault() {
        let t = Title::at(vec![0u8; UI_APP_INIT + 0x100].leak().as_ptr() as usize, UI_APP_INIT);
        assert_eq!(t.call(add as *const () as usize, &[1, 2, 3, 4, 5, 6]), Some(654_321));
        assert_eq!(t.call(add as *const () as usize, &[7]), Some(7));
        assert_eq!(t.call(faults as *const () as usize, &[]), None);
    }
}
