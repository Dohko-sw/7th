//! The wheel and pedals of a vehicle, read from the one driven here and pressed in the copies of
//! the others'. Each vehicle has a store of its controls that everything drives it through: the
//! player, the game's own drivers, the scripts. Someone who only sits at the wheel, as in a copy,
//! has the handbrake pulled in it every frame (`+0x185DA30`: zeros, and the handbrake), so a copy
//! was dragged along with its wheels locked. A forced write goes before all the others.
//!
//! The store, its keys and its functions: FasterMP's `carinput.rs`, GPL-3.0-or-later (portions of it
//! from GotTwoApples by TideOPL), the same as in VI:MP's `client/animsync.h`, GPL-3.0-or-later. The
//! engine and gearbox, for the log: VI:MP's `client/drivetrainread.h`. Each site is compared with
//! build 1.0.2.1 before use; a mismatch or a fault turns this off, nothing else.

use std::collections::HashMap;

use larp_weather::game::read;
use seventh_proto::Drive;

use crate::clothes::Held;
use crate::engine::{Site, guarded, same, write_f32, write_u32};
use crate::natives::Entity;

/// `(the entity)` -> the vehicle's object.
const VEHICLE: usize = 0xD3_5050;
/// `(the vehicle's number)` -> its controls, its gearbox, its engines.
const CONTROLS: usize = 0x4EC_2D10;
const GEARBOX: usize = 0x505_6860;
const ENGINES: usize = 0x505_72A0;
/// `(controls, the value to fill, key)`
const FETCH: usize = 0x4EC_2DA0;
/// `(the vehicle's number, key, the value, flags)`
const STORE: usize = 0x163_1990;
/// `(the entity, key's hash, on)`
const ENABLE: usize = 0x382_6C90;

/// A component by a vehicle's number: they all begin alike.
const BY_NUMBER: &[u8] = &[0x89, 0xC8, 0x25, 0, 0, 0x3E, 0, 0x3D, 0, 0, 0x04, 0, 0x75, 0x3A, 0x81, 0xE1];
const SITES: [Site; 5] = [
    Site {
        name: "VEHICLE_OF_ENTITY",
        rva: VEHICLE,
        bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x76, 0x22, 0x70, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48],
    },
    Site { name: "VEHICLE_CONTROLS", rva: CONTROLS, bytes: BY_NUMBER },
    Site {
        name: "CONTROL_FETCH",
        rva: FETCH,
        bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89, 0xD6, 0x4C, 0x89, 0xC2, 0x4C],
    },
    Site {
        name: "CONTROL_STORE",
        rva: STORE,
        bytes: &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x58, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x40, 0xC4, 0xC1, 0x78, 0x28],
    },
    Site {
        name: "CONTROL_ENABLE",
        rva: ENABLE,
        bytes: &[0x56, 0x53, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x8B, 0x01, 0x48, 0x8B, 0x49, 0x08, 0x48, 0x89, 0x44],
    },
];
const GEAR_SITES: [Site; 2] = [
    Site { name: "VEHICLE_GEARBOX", rva: GEARBOX, bytes: BY_NUMBER },
    Site { name: "VEHICLE_ENGINES", rva: ENGINES, bytes: BY_NUMBER },
];

/// Steering, throttle, brake and handbrake, in the order of [`Drive::parts`].
const KEYS: [u32; 4] = [0x74D5_E091, 0xEA01_51DC, 0x0E83_633C, 0x281E_61A5];
/// Before the player's, the game's drivers' and the scripts' writes.
const FORCED: u32 = 0x2_0000;

/// The game's driver at the wheel of a copy adds some steering to ours, at most about this much
/// (0.29 seen by FasterMP): it is taken off. The pedals come back as written.
const ADDED: f32 = 0.3;
const OFF_BY: f32 = 0.03;
/// Frames of pedals that do not come back: the keys are enabled, then the vehicle is left alone.
const MISSES: u32 = 120;

fn key64(hash: u32) -> u64 {
    (hash as u64) << 32
}

#[repr(C, align(16))]
struct Ref(Entity);

/// A control as the game passes it: a number and its kind (0: a float).
#[repr(C, align(16))]
struct Value(f32, u32, [u32; 2]);

/// A copy whose pedals are pressed here.
#[derive(Debug, Default)]
struct Pressed {
    wrote: Option<[f32; 4]>,
    added: f32,
    misses: u32,
    enabled: bool,
    given_up: bool,
}

/// How a vehicle runs, for the log.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Running {
    pub drive: Drive,
    /// Of the wheels as the engine turns them through the gear it is in, rad/s.
    pub wheels: Option<f32>,
}

pub(crate) struct Pedals {
    base: usize,
    on: bool,
    gears: bool,
    pressed: HashMap<Entity, Pressed>,
    said: (bool, bool),
}

impl Pedals {
    pub(crate) fn at(base: usize) -> Pedals {
        let good = |sites: &[Site], what: &str| {
            let bad = sites.iter().find(|s| !same(base + s.rva, s.bytes));
            if let Some(s) = bad {
                tracing::warn!("online: {} is not what build 1.0.2.1 has there: {what} off", s.name);
            }
            bad.is_none()
        };
        let on = good(&SITES, "the wheel and pedals of the others' vehicles");
        Pedals { base, on, gears: on && good(&GEAR_SITES, "the wheels' speed in the log"), pressed: HashMap::new(), said: (false, false) }
    }

    /// `None`: it faulted, and this is off from now on.
    fn call(&mut self, rva: usize, args: &[u64]) -> Option<u64> {
        let r = guarded(self.base, rva, args);
        if r.is_none() && std::mem::take(&mut self.on) {
            tracing::warn!("online: the wheel and pedals of the others' vehicles are off");
        }
        r
    }

    /// The vehicle's number and its controls, of a car or a motorbike. With the lock held.
    fn controls(&mut self, car: Entity) -> Option<(u32, usize)> {
        let at = Ref(car);
        let object = self.call(VEHICLE, &[&at as *const Ref as u64])? as usize;
        if object < 0x1_0000 || !wheeled(object) {
            return None;
        }
        let number = read::<u32>(object + 0x9C).filter(|n| n & 0x3E_0000 == 0x4_0000)?;
        let store = self.call(CONTROLS, &[number as u64])? as usize;
        (store >= 0x1_0000).then_some((number, store))
    }

    fn fetch(&mut self, store: usize, key: u32) -> Option<f32> {
        let mut out = Value(f32::NAN, 0, [0; 2]);
        self.call(FETCH, &[store as u64, &mut out as *mut Value as u64, key64(key)])?;
        // SAFETY: ours; read again as the game wrote it through the pointer.
        let (v, kind) = unsafe { (std::ptr::read_volatile(&out.0), std::ptr::read_volatile(&out.1)) };
        (kind & 0xFF == 0 && v.is_finite()).then_some(v)
    }

    fn all(&mut self, store: usize) -> Option<[f32; 4]> {
        let mut r = [0.0; 4];
        for (v, key) in r.iter_mut().zip(KEYS) {
            *v = self.fetch(store, key)?;
        }
        Some(r)
    }

    /// What the vehicle is driven with now.
    pub(crate) fn read(&mut self, car: Entity) -> Option<Drive> {
        if !self.on {
            return None;
        }
        let _held = Held::take(self.base)?;
        let (_, store) = self.controls(car)?;
        let [steer, gas, brake, hand] = self.all(store)?;
        if !std::mem::replace(&mut self.said.0, true) {
            tracing::info!("online: the wheel and pedals of the vehicles here are read and sent");
        }
        Some(Drive::of(steer, gas, brake, hand > 0.0))
    }

    /// Drives a copy with these for this frame; `None`: let go, once, for whoever drives it next.
    pub(crate) fn press(&mut self, car: Entity, drive: Option<Drive>) {
        if !self.on {
            return;
        }
        let Some(drive) = drive else { return self.release(car) };
        let mut p = self.pressed.remove(&car).unwrap_or_default();
        if !p.given_up
            && let Some(_held) = Held::take(self.base)
            && let Some((number, store)) = self.controls(car)
        {
            self.look_back(car, store, &mut p);
            if !p.given_up {
                let mut v = drive.parts();
                v[0] = (v[0] - p.added).clamp(-1.0, 1.0);
                self.write(number, store, v);
                p.wrote = Some(v);
                if self.on && !std::mem::replace(&mut self.said.1, true) {
                    tracing::info!("online: the others' vehicles are driven with their drivers' wheel and pedals");
                }
            }
        }
        self.pressed.insert(car, p);
    }

    /// The feet off, once: what was written last stays in the store until something else is.
    pub(crate) fn release(&mut self, car: Entity) {
        let Some(p) = self.pressed.remove(&car) else { return };
        if p.wrote.is_some()
            && self.on
            && let Some(_held) = Held::take(self.base)
            && let Some((number, store)) = self.controls(car)
        {
            self.write(number, store, [0.0; 4]);
        }
    }

    /// The vehicle is gone.
    pub(crate) fn forget(&mut self, car: Entity) {
        self.pressed.remove(&car);
    }

    /// Whether what was written last is what the vehicle has.
    fn look_back(&mut self, car: Entity, store: usize, p: &mut Pressed) {
        // Taken at the vehicle's next step, which one that stands makes about once a second.
        if p.wrote.is_none() || KEYS.iter().any(|&k| waiting(store, k).is_some()) {
            return;
        }
        let Some(have) = self.all(store) else { return };
        if !p.settle(have) {
            return;
        }
        if std::mem::replace(&mut p.enabled, true) {
            p.given_up = true;
            tracing::info!("online: a copy does not take its driver's wheel and pedals: {:?} for {have:?}", p.wrote);
            return;
        }
        let at = Ref(car);
        for key in KEYS {
            self.call(ENABLE, &[&at as *const Ref as u64, key as u64, 1]);
        }
    }

    fn write(&mut self, number: u32, store: usize, v: [f32; 4]) {
        let mut waits = false;
        for (key, v) in KEYS.into_iter().zip(v) {
            // A forced write that waits refuses the next: it is given the new value where it is.
            if let Some(at) = waiting(store, key) {
                write_f32(at, v);
                waits = true;
                continue;
            }
            let value = Value(v, 0, [0; 2]);
            self.call(STORE, &[number as u64, key64(key), &value as *const Value as u64, FORCED as u64]);
        }
        // Taken at the next step instead of up to 0.8 s later (bit 0 of the byte at +0xF9).
        if waits && let Some(flags) = read::<u32>(store + 0xF8) {
            write_u32(store + 0xF8, flags | 0x100);
        }
    }

    pub(crate) fn running(&mut self, car: Entity) -> Option<Running> {
        if !self.on {
            return None;
        }
        let _held = Held::take(self.base)?;
        let (number, store) = self.controls(car)?;
        let [steer, gas, brake, hand] = self.all(store)?;
        Some(Running { drive: Drive::of(steer, gas, brake, hand > 0.0), wheels: self.wheels(number) })
    }

    fn wheels(&mut self, number: u32) -> Option<f32> {
        if !self.gears {
            return None;
        }
        let gearbox = self.call(GEARBOX, &[number as u64]).filter(|&p| p >= 0x1_0000)? as usize + 0x10;
        let engines = self.call(ENGINES, &[number as u64]).filter(|&p| p >= 0x1_0000)? as usize;
        let engine = read::<f32>(read::<usize>(engines + 0xF0)? + 0x34)?;
        let gear = read::<i32>(gearbox + 0xC4).filter(|g| (0..16).contains(g))?;
        let ratio = read::<f32>(read::<usize>(gearbox + 0x28)? + gear as usize * 4)?;
        let through = ratio * read::<f32>(gearbox + 0x78)?;
        Some(engine / through).filter(|w| w.is_finite() && through != 0.0)
    }
}

impl Pressed {
    /// `have`: what the vehicle has of `wrote`. True: it has not taken it for long.
    fn settle(&mut self, have: [f32; 4]) -> bool {
        let Some(want) = self.wrote else { return false };
        let steer = have[0] - want[0];
        if steer.abs() <= ADDED {
            self.added += (steer - self.added) * 0.3;
        }
        let taken = have[1..].iter().zip(&want[1..]).all(|(a, b)| (a - b).abs() <= OFF_BY);
        self.misses = if taken { 0 } else { self.misses + 1 };
        let late = self.misses >= MISSES;
        if late {
            self.misses = 0;
        }
        late
    }
}

/// A car, a quad or a motorbike, by its model's kind and its class: the others are steered some
/// other way.
fn wheeled(object: usize) -> bool {
    let kind = read::<usize>(object + 0x20).filter(|&m| m >= 0x1_0000).and_then(|m| read::<u8>(m + 0x1DC));
    read::<u8>(object + 0x30) == Some(2) && matches!(kind, Some(0 | 2 | 7)) && read::<u8>(object + 0xFA).is_some_and(|c| c <= 6)
}

/// Where the value of our write of `key` is, while the store has not taken it.
fn waiting(store: usize, key: u32) -> Option<usize> {
    const EACH: usize = 0x18;
    let count = read::<u32>(store + 0x5C)?.min(64) as usize;
    let list = read::<usize>(store + 0x60).filter(|&p| p >= 0x1_0000)?;
    let ours = |at: &usize| {
        read::<u64>(*at) == Some(key64(key)) && read::<u32>(at + 12) == Some(0) && read::<u32>(at + 16) == Some(FORCED)
    };
    (0..count).map(|i| list + i * EACH).find(ours).map(|at| at + 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_build_leaves_it_off() {
        let image = vec![0u8; ENGINES + 0x100];
        let mut p = Pedals::at(image.as_ptr() as usize);
        assert!(!p.on && !p.gears);
        assert_eq!((p.read([1, 1]), p.running([1, 1])), (None, None));
        p.press([1, 1], Some(Drive::default()));
        p.press([1, 1], None);
        assert!(p.pressed.is_empty());
    }

    #[test]
    fn a_write_that_waits_is_found_by_its_key_and_only_ours() {
        let entry = |key: u32, v: f32, flags: u32| [0u32, key, v.to_bits(), 0, flags, 0];
        let list: Vec<u32> = [entry(KEYS[3], 1.0, 1), entry(KEYS[1], 0.5, FORCED), entry(KEYS[3], 0.0, FORCED)].concat();
        let list: Vec<u64> = list.chunks(2).map(|c| c[0] as u64 | (c[1] as u64) << 32).collect();
        let mut store = vec![0u64; 0x20];
        store[0x58 / 8] = 3 << 32;
        store[0x60 / 8] = list.as_ptr() as u64;
        let at = store.as_ptr() as usize;
        assert_eq!(waiting(at, KEYS[3]), Some(list.as_ptr() as usize + 2 * 0x18 + 8));
        assert_eq!(waiting(at, KEYS[0]), None);
        let gas = waiting(at, KEYS[1]).unwrap();
        assert_eq!(read::<f32>(gas), Some(0.5));
        assert!(write_f32(gas, -1.0));
        assert_eq!(read::<f32>(gas), Some(-1.0));
    }

    #[test]
    fn what_the_game_adds_to_the_steering_is_taken_off_and_pedals_not_taken_are_noticed() {
        let mut p = Pressed { wrote: Some([0.2, 1.0, 0.0, 0.0]), ..Pressed::default() };
        for _ in 0..30 {
            assert!(!p.settle([0.4, 1.0, 0.0, 0.0]));
        }
        assert!((p.added - 0.2).abs() < 0.01 && p.misses == 0);
        // The idle driver's handbrake is still what the car has.
        let late = (0..MISSES).filter(|_| p.settle([0.4, 0.0, 0.0, 1.0])).count();
        assert_eq!((late, p.misses), (1, 0));
    }
}
