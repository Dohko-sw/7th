//! The cash machines of the streets: parts of the map, in no table of places. The game is asked for
//! those around the player with the query its own hiding of a model runs. Build 1.0.2.1 only.
//!
//! The query, how a part is read: FasterMP (GPL-3.0, `mods/sixm/src/map_parts.rs`, `atm.rs`); the
//! machines' models: Kerosene's object database (MIT, ACDevkit).

use std::ffi::c_void;

use crate::clothes::Held;
use crate::engine::{Site, same};

const QUERY: usize = 0x63_7630;
const QUERY_TABLE: usize = 0xAAD_4060;
const SITES: [Site; 3] = [
    Site { name: "QUERY", rva: QUERY, bytes: &[0xE9, 0x0B, 0, 0, 0, 0xCC] },
    Site { name: "QUERY_BODY", rva: 0x63_7640, bytes: &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x50] },
    // The game's own callback: a part is laid out as it reads it.
    Site {
        name: "HIDE_CALLBACK",
        rva: 0x276_1CE0,
        bytes: &[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x85, 0xC9,
        ],
    },
];
/// `prop_am_atm_bankofliberty_01a`, `prop_am_atm_conv_01a`, `prop_am_atm_generic_01a`.
const MODELS: [u64; 3] = [0x12A9_C71E_F5A2_36F6, 0xB04D_C47D_9F14_6A23, 0xBE6C_72B3_0FB3_C7AD];
/// The query takes 50 m at most.
const AROUND_M: f32 = 40.0;
const MOST: usize = 32;

unsafe extern "C" {
    fn larp_online_find(
        query: *mut c_void,
        table: *mut c_void,
        around: *const f32,
        r: f32,
        models: *const u64,
        models_n: i32,
        out: *mut [f32; 3],
        max: i32,
    ) -> i32;
}

pub(crate) struct Machines {
    base: usize,
    on: bool,
}

impl Machines {
    pub(crate) fn at(base: usize) -> Machines {
        let bad = SITES.iter().find(|s| !same(base + s.rva, s.bytes));
        if let Some(s) = bad {
            tracing::warn!("online: {} is not what build 1.0.2.1 has there: no cash machine of the streets", s.name);
        }
        Machines { base, on: bad.is_none() }
    }

    pub(crate) fn around(&mut self, at: [f32; 3]) -> Vec<[f32; 3]> {
        if !self.on || !at.iter().all(|v| v.is_finite()) {
            return Vec::new();
        }
        let Some(_held) = Held::take(self.base) else {
            self.on = false;
            return Vec::new();
        };
        let mut out = [[0f32; 3]; MOST];
        let (query, table) = ((self.base + QUERY) as *mut c_void, (self.base + QUERY_TABLE) as *mut c_void);
        // SAFETY: the checked query, called as the game calls it, guarded and under the lock the
        // commands run under; `out` holds MOST.
        let n = unsafe {
            larp_online_find(query, table, at.as_ptr(), AROUND_M, MODELS.as_ptr(), MODELS.len() as i32, out.as_mut_ptr(), MOST as i32)
        };
        if n < 0 {
            self.on = false;
            tracing::warn!("online: looking for the cash machines faulted: no more of it");
        }
        out[..n.max(0) as usize].iter().copied().filter(|p| near(*p, at)).collect()
    }
}

/// A place that reads as one: a part reaches into the sphere by its bounds.
fn near(p: [f32; 3], at: [f32; 3]) -> bool {
    p.iter().all(|v| v.is_finite()) && (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f32>().sqrt() <= AROUND_M + 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A query that gives the callback what `table` lists.
    extern "C" fn query(
        shape: *const f32,
        seen: extern "C" fn(*const u8, *mut c_void) -> u8,
        ctx: *mut c_void,
        flags: u32,
        table: *const [usize; 5],
        _: u32,
        _: u32,
        _: u32,
        last: u32,
    ) -> u64 {
        // SAFETY: the shape of the call under test and the table below.
        unsafe {
            assert_eq!((shape as usize % 16, flags, last), (0, 0x1012, 0x20));
            assert_eq!([*shape, *shape.add(4), *shape.add(8), *shape.add(11)], [-5.0, 15.0, 5.0, 10.0]);
            (*table).iter().for_each(|&p| assert_eq!(seen(p as *const u8, ctx), 1));
        }
        0
    }

    #[test]
    fn the_machines_are_picked_from_the_parts_of_the_map() {
        let info = |model: u64| [[0u64; 12].as_slice(), &[model]].concat();
        let (theirs, other) = (info(MODELS[1]), info(7));
        let mut moved = [0f32; 40];
        moved[36..39].copy_from_slice(&[1.0, 2.0, 3.0]);
        let still = [4f32, 5.0, 6.0];
        let part = |info: *const u64, a: *const f32, b: *const f32| {
            let mut p = [0usize; 32];
            (p[4], p[7], p[30]) = (info as usize, a as usize, b as usize);
            p
        };
        let none = std::ptr::null();
        let a = part(theirs.as_ptr(), moved.as_ptr(), none);
        let b = part(theirs.as_ptr(), none, still.as_ptr());
        let c = part(other.as_ptr(), moved.as_ptr(), none);
        let d = part(std::ptr::null(), moved.as_ptr(), none);
        let mut table = [0, a.as_ptr() as usize, b.as_ptr() as usize, c.as_ptr() as usize, d.as_ptr() as usize];
        let mut out = [[0f32; 3]; 4];
        let mut find = |max: i32, query: usize, table: &mut [usize; 5]| {
            // SAFETY: the test's own query and table.
            unsafe {
                larp_online_find(query as *mut c_void, table.as_mut_ptr().cast(), [5f32; 3].as_ptr(), 10.0, MODELS.as_ptr(), 3, out.as_mut_ptr(), max)
            }
        };
        let q = query as *const () as usize;
        assert_eq!(find(1, q, &mut table), 1, "no more than there is room for");
        assert_eq!(find(4, q, &mut table), 2);
        table[0] = 0x10;
        assert_eq!(find(4, q, &mut table), -1, "a fault is caught");
        assert_eq!(out[..2], [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
        assert!(near([1.0; 3], [0.0; 3]) && !near([90.0; 3], [0.0; 3]) && !near([f32::NAN; 3], [0.0; 3]));
    }
}
