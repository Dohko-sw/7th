//! How a body is built: its size, and how fat and muscular each part of it is. The game keeps
//! numbers in a ped's rig that make a part bigger or smaller, and the ped's size in the spare
//! slots of its matrix. No script command reaches either. What is chosen is added to the body's
//! own value, and goes back to it when nothing is chosen any more.
//!
//! The way to them and what each number does: VI:MP and FasterMP (GPL-3.0), after KLVS and Z-ROX,
//! SixNG, Kerosene (MIT) and the Modmee character editor (GPL-3.0). See CREDITS.md. Build 1.0.2.1
//! only: every function is compared first, a fault turns it off for good.

use std::collections::HashMap;

use larp_weather::game::read;
use seventh_proto::look::{
    ARMS, BACK, BELLY, BUTT, CALVES, CHEST, FAT, FIGURE_MOST, FIGURES, HIPS, MUSCLE, NECK, SHOULDERS, SIZE, THIGHS,
};

use crate::engine::{Site, call_with_f32, guarded, same, write_f32};
use crate::natives::Entity;

/// `(address of a handle)` -> the ped
const FROM_REF: usize = 0xC5_1680;
/// `(entity id)` -> the object its parts hang on
const FROM_ID: usize = 0x4D9_FA40;
/// `(store, control, value: float)`
const SET_CONTROL: usize = 0x4F9_5310;
const SITES: [Site; 3] = [
    Site {
        name: "FROM_REF",
        rva: FROM_REF,
        bytes: &[0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48],
    },
    Site { name: "FROM_ID", rva: FROM_ID, bytes: &[0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0, 0, 0, 0x48, 0x85, 0xC0, 0x74, 0x09, 0x48, 0x8B] },
    Site {
        name: "SET_CONTROL",
        rva: SET_CONTROL,
        bytes: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x58],
    },
];
/// The kinds of the parts on the way, a u8 each: the rig, the stores in it, which store.
const TYPE_RIG: usize = 0xABC_3B18;
const TYPE_STORES: usize = 0x99A_9FE8;
const TYPE_STORE: usize = 0xA95_DF30;
const TYPES: u8 = 22;
const NO_SLOT: u8 = 0x1E;
const MOST_SLOT: u8 = 0x40;
/// The type of a body control in a store's list, and more entries than any real list has.
const BODY_CONTROL: u32 = 0x2DEE_FADD;
const MOST_LISTED: u32 = 50_000;

/// A control's value stays in here, unless the body's own is outside already.
const LEAST: f32 = -0.5;
const MOST: f32 = 1.5;
/// Beyond this it is no control's value.
const MOST_OWN: f32 = 16.0;
/// The size at either end; the game itself makes someone 0.942. Much bigger walk on bent knees.
const SMALLEST: f32 = 0.942;
const BIGGEST: f32 = 1.10;

/// A handle where the game reads it: aligned, as its own are.
#[repr(C, align(16))]
struct Ref(Entity);

const CHECK_MS: u64 = 100;
/// Set by the game more often than this within the time, a control is the game's.
const FIGHTS: u32 = 12;
const FIGHT_MS: u64 = 3_000;
/// The game made the controls anew: time for its own values to come in.
const SETTLE_MS: u64 = 500;
const FORGET_MS: u64 = 5_000;

/// Two controls, one that adds and one that takes away; or one alone, which goes both ways.
#[derive(Clone, Copy)]
struct Control(u32, u32);

/// A part: what makes it fatter, what makes it more muscular, what only its own slider moves.
struct Zone {
    part: u8,
    fat: &'static [Control],
    muscle: &'static [u32],
    own: &'static [Control],
}

const ZONES: [Zone; 10] = [
    Zone { part: NECK, fat: &[Control(0x3346_33C1, 0xEFC4_DBFF)], muscle: &[0x97D1_11CF], own: &[] },
    Zone { part: SHOULDERS, fat: &[Control(0x6D82_64CA, 0xFB03_9566)], muscle: &[0xAB82_DA7B], own: &[] },
    // The bust is only its own slider's: thinner or fatter does not change it.
    Zone { part: CHEST, fat: &[Control(0xFBC1_8785, 0x4716_4EB7)], muscle: &[0xF8CA_1901], own: &[Control(0x377B_0101, 0x48F9_0678)] },
    Zone {
        part: ARMS,
        fat: &[Control(0xC8A4_1369, 0x5A70_29E5), Control(0x7E5F_130B, 0x49C5_AC98)],
        muscle: &[0x3765_7A6B, 0xC0FD_5915, 0xA981_E727, 0x33C4_E1EA],
        own: &[],
    },
    Zone {
        part: BELLY,
        fat: &[Control(0xEFC8_58C0, 0x74A5_940E), Control(0xB0C8_1E7F, 0x9FFE_C641)],
        muscle: &[0x860A_629A, 0x3F08_8CD7],
        own: &[],
    },
    Zone { part: BACK, fat: &[Control(0x722B_3991, 0xE794_22CF)], muscle: &[0x083E_8443], own: &[] },
    Zone { part: HIPS, fat: &[Control(0x0978_BF99, 0x596B_89F1)], muscle: &[0xFC1A_AED3], own: &[Control(0x6C83_D62B, 0)] },
    Zone { part: BUTT, fat: &[Control(0xB65F_7951, 0x1D70_BFC2)], muscle: &[0x2267_FEEB], own: &[Control(0x5A50_2AE2, 0)] },
    Zone { part: THIGHS, fat: &[Control(0x525A_6395, 0x7636_CA63)], muscle: &[0x9E37_DC2E], own: &[] },
    Zone { part: CALVES, fat: &[Control(0x4C92_B04A, 0xB392_5C52)], muscle: &[0x798A_A11F], own: &[] },
];

type Figure = [i8; FIGURES];

/// What a figure adds to the body's own controls; those it leaves alone are not in it.
fn controls(f: &Figure) -> Vec<(u32, f32)> {
    let at = |i: u8| f[i as usize] as f32 / FIGURE_MOST as f32;
    let mut out = Vec::new();
    let mut add = |Control(more, less): Control, by: f32| {
        if by == 0.0 {
        } else if by < 0.0 && less != 0 {
            out.push((less, -by));
        } else {
            out.push((more, by));
        }
    };
    for z in &ZONES {
        let fat = (at(FAT) + at(z.part)).clamp(-1.0, 1.0);
        z.fat.iter().for_each(|&c| add(c, fat));
        z.muscle.iter().for_each(|&c| add(Control(c, 0), at(MUSCLE)));
        z.own.iter().for_each(|&c| add(c, at(z.part)));
    }
    out
}

/// How big: times the body's own size.
fn scale(f: &Figure) -> Option<f32> {
    let v = f[SIZE as usize] as f32 / FIGURE_MOST as f32;
    (v != 0.0).then(|| 1.0 + if v > 0.0 { v * (BIGGEST - 1.0) } else { v * (1.0 - SMALLEST) })
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4
}

/// One control held off its own value.
#[derive(Debug)]
struct Held {
    id: u32,
    by: f32,
    /// The body's own value and the one we wrote last, once read.
    known: Option<(f32, f32)>,
    fights: u32,
    since: u64,
    left: bool,
}

impl Held {
    /// What to write, when the control reads `now_on`.
    fn hold(&mut self, now_on: f32, now: u64) -> Option<f32> {
        if self.left || !now_on.is_finite() || now_on.abs() > MOST_OWN {
            return None;
        }
        let (own, ours) = *self.known.get_or_insert((now_on, now_on));
        let want = (own + self.by).clamp(own.min(LEAST), own.max(MOST));
        self.known = Some((own, want));
        if near(now_on, want) {
            return None;
        }
        // Not what we left there: the game set it.
        if !near(now_on, ours) {
            if now.saturating_sub(self.since) > FIGHT_MS || self.fights == 0 {
                (self.fights, self.since) = (0, now);
            }
            self.fights += 1;
            self.left = self.fights > FIGHTS;
            if self.left {
                return None;
            }
        }
        Some(want)
    }

    /// What to write to be rid of us.
    fn undo(&self, now_on: f32) -> Option<f32> {
        let (own, ours) = self.known.filter(|_| !self.left)?;
        (near(now_on, ours) && !near(now_on, own)).then_some(own)
    }
}

/// Where the controls of a ped are.
#[derive(Debug, Default)]
struct Store {
    at: usize,
    list: usize,
    len: u32,
    values: usize,
    places: HashMap<u32, u32>,
}

impl Store {
    fn follow(&mut self, at: usize) -> Option<()> {
        let list = pointer(at + 0x20)?;
        let len = read::<u32>(at + 0x50).filter(|n| (1..=MOST_LISTED).contains(n))?;
        self.values = pointer(at + 0x68)?;
        if (self.at, self.list, self.len) == (at, list, len) {
            return Some(());
        }
        self.at = 0;
        self.places.clear();
        for i in 0..len {
            let [id, kind, _] = read::<[u32; 3]>(list + i as usize * 12)?;
            if id != 0 && kind == BODY_CONTROL {
                self.places.insert(id, i);
            }
        }
        if self.places.is_empty() {
            return None;
        }
        (self.at, self.list, self.len) = (at, list, len);
        Some(())
    }

    fn value(&mut self, id: u32) -> Option<f32> {
        let i = *self.places.get(&id).filter(|_| self.at != 0)?;
        let e = read::<[u32; 3]>(self.list + i as usize * 12)?;
        if e[0] != id || e[1] != BODY_CONTROL {
            // Another list at the same place: read again the next time.
            self.at = 0;
            return None;
        }
        read::<f32>(self.values + (e[2] >> 16) as usize * 4)
    }
}

#[derive(Debug, Default)]
struct Worn {
    used: u64,
    next: u64,
    own_size: Option<f32>,
    held: Vec<Held>,
    store: Store,
    /// Where the controls were, and until when they settle after a move.
    was: usize,
    settles: u64,
    said: bool,
}

fn pointer(at: usize) -> Option<usize> {
    read::<usize>(at).filter(|p| (0x1_0000..0x7FFF_FFFF_FFFF).contains(p))
}

fn part_of(object: usize, kind: u8) -> Option<usize> {
    if kind >= TYPES {
        return None;
    }
    let slot = read::<[u8; 6]>(object + 0x18 + kind as usize * 6)?.into_iter().find(|&s| s != NO_SLOT)?;
    if slot < MOST_SLOT { pointer(object + 0xA0 + slot as usize * 8) } else { None }
}

/// "size - 1" of a matrix, in the spare slots of two of its rows.
fn less_one(m: &[f32; 16]) -> Option<f32> {
    (m[7].is_finite() && m[7].abs() <= 0.3 && (m[7] - m[11]).abs() <= 1e-5).then_some(m[7])
}

/// The bodies held in a shape.
pub struct Shapes {
    base: usize,
    on: bool,
    peds: HashMap<Entity, Worn>,
    swept: u64,
}

impl Shapes {
    pub fn at(base: usize) -> Shapes {
        let bad = SITES.iter().find(|s| !same(base + s.rva, s.bytes));
        if let Some(s) = bad {
            tracing::warn!("online: {} is not what build 1.0.2.1 has there: everyone has the body's own build", s.name);
        }
        Shapes { base, on: bad.is_none(), peds: HashMap::new(), swept: 0 }
    }

    pub fn world_gone(&mut self) {
        self.peds.clear();
    }

    fn call(&mut self, rva: usize, args: &[u64]) -> Option<usize> {
        let r = guarded(self.base, rva, args);
        if r.is_none() {
            self.fault();
        }
        r.map(|p| p as usize).filter(|&p| p != 0)
    }

    fn fault(&mut self) {
        if std::mem::replace(&mut self.on, false) {
            tracing::warn!("online: builds off for good after that fault");
        }
    }

    /// Holds the ped in this figure: once a frame, after it was moved (the game copies its own size
    /// back whenever it moves it).
    pub fn hold(&mut self, now: u64, ped: Entity, figure: &Figure) {
        if now.saturating_sub(self.swept) >= FORGET_MS {
            self.swept = now;
            self.peds.retain(|_, w| now.saturating_sub(w.used) < FORGET_MS);
        }
        let plain = figure.iter().all(|&v| v == 0);
        if !self.on || (plain && !self.peds.contains_key(&ped)) {
            return;
        }
        let of = Ref(ped);
        let Some(object) = self.call(FROM_REF, &[(&raw const of) as u64]) else { return };
        let Some(id) = read::<u32>(object + 0x9C).filter(|id| id & 0x3E_0000 == 0x6_0000) else { return };
        let mut w = self.peds.remove(&ped).unwrap_or_default();
        w.used = now;
        size(&mut w, object, scale(figure));
        if now >= w.next {
            w.next = now + CHECK_MS;
            self.parts(&mut w, now, id, &controls(figure));
        }
        if !(plain && w.held.is_empty() && w.own_size.is_none()) {
            self.peds.insert(ped, w);
        }
    }

    fn store_of(&mut self, id: u32) -> Option<usize> {
        let object = self.call(FROM_ID, &[id as u64])?;
        let kind = |rva: usize| read::<u8>(self.base + rva);
        let rig = part_of(object, kind(TYPE_RIG)?)?;
        let stores = pointer(part_of(pointer(rig + 8)?, kind(TYPE_STORES)?)? + 0x18)?;
        let at = read::<u8>(stores + 0xC0 + kind(TYPE_STORE)? as usize).filter(|&i| i < TYPES)?;
        pointer(stores + 0x10 + at as usize * 8)
    }

    fn set(&mut self, w: &Worn, id: u32, value: f32) {
        if self.on && call_with_f32(self.base, SET_CONTROL, w.store.at, id, value).is_none() {
            self.fault();
        }
    }

    fn parts(&mut self, w: &mut Worn, now: u64, id: u32, want: &[(u32, f32)]) {
        if want.is_empty() && w.held.is_empty() {
            return;
        }
        let Some(()) = self.store_of(id).and_then(|at| w.store.follow(at)) else { return };
        if !std::mem::replace(&mut w.said, true) {
            let there = want.iter().filter(|(c, _)| w.store.places.contains_key(c)).count();
            tracing::info!("online: a body is given its build: {there} of {} controls are there", want.len());
        }
        if w.was != w.store.at {
            if w.was != 0 {
                w.settles = now + SETTLE_MS;
                // Our value came along: the own one is still what we know. Else it is read again.
                for h in &mut w.held {
                    (h.fights, h.left) = (0, false);
                }
            }
            w.was = w.store.at;
        }
        if now < w.settles {
            return;
        }
        if std::mem::take(&mut w.settles) != 0 {
            for h in &mut w.held {
                let cur = w.store.value(h.id);
                h.known = h.known.filter(|(_, ours)| cur.is_some_and(|c| near(c, *ours)));
            }
        }
        for h in std::mem::take(&mut w.held) {
            if want.iter().any(|(id, _)| *id == h.id) {
                w.held.push(h);
            } else if let Some(v) = w.store.value(h.id).and_then(|cur| h.undo(cur)) {
                self.set(w, h.id, v);
            }
        }
        for &(id, by) in want {
            let i = w.held.iter().position(|h| h.id == id).unwrap_or_else(|| {
                w.held.push(Held { id, by, known: None, fights: 0, since: now, left: false });
                w.held.len() - 1
            });
            let Some(cur) = w.store.value(id) else { continue };
            let h = &mut w.held[i];
            if h.by != by {
                (h.by, h.left, h.fights) = (by, false, 0);
            }
            if let Some(v) = h.hold(cur, now) {
                self.set(w, id, v);
            }
        }
    }
}

/// The ped's size, times `scale` of its own; `None`: its own again.
fn size(w: &mut Worn, ped: usize, scale: Option<f32>) {
    if scale.is_none() && w.own_size.is_none() {
        return;
    }
    let Some(own) = read::<[f32; 16]>(ped + 0x40) else { return };
    let Some(is) = less_one(&own) else { return };
    let own_size = *w.own_size.get_or_insert(1.0 + is);
    let want = match scale {
        Some(s) => (own_size * s).clamp(own_size.min(SMALLEST), own_size.max(BIGGEST)),
        None => own_size,
    } - 1.0;
    // Its own matrix, and the three the game copies it from.
    let (a, b) = (pointer(ped + 0x28), pointer(ped + 0x38));
    for at in [Some(ped + 0x40), a.map(|a| a + 0x160), a.map(|a| a + 0x1E0), b.map(|b| b + 0x50)].into_iter().flatten() {
        let Some(m) = read::<[f32; 16]>(at) else { continue };
        // One that is not where the ped is belongs to something else.
        let here = (12..15).all(|i| (m[i] - own[i]).abs() <= 1.0);
        if here && less_one(&m).is_some_and(|v| (v - want).abs() > 1e-5) {
            let _ = write_f32(at + 7 * 4, want) && write_f32(at + 11 * 4, want);
        }
    }
    if scale.is_none() {
        w.own_size = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn figure(set: &[(u8, i8)]) -> Figure {
        let mut f = [0; FIGURES];
        for &(i, v) in set {
            f[i as usize] = v;
        }
        f
    }

    #[test]
    fn a_figure_asks_for_the_controls_of_its_parts() {
        assert!(controls(&figure(&[])).is_empty() && scale(&figure(&[(FAT, 5)])).is_none());
        // Thinner: the controls that take away, on every part, and nothing of the bust.
        let thin = controls(&figure(&[(FAT, -10)]));
        assert!(thin.contains(&(0x74A5_940E, 1.0)) && thin.iter().all(|c| c.1 == 1.0 && c.0 != 0x48F9_0678));
        assert_eq!(thin.len(), 12);
        // The belly on top of it is its own.
        let round = controls(&figure(&[(FAT, 5), (BELLY, 10)]));
        assert!(round.contains(&(0xEFC8_58C0, 1.0)) && round.contains(&(0x525A_6395, 0.5)));
        // A control alone goes both ways.
        assert!(controls(&figure(&[(MUSCLE, -10)])).contains(&(0x860A_629A, -1.0)));
        let ids: std::collections::HashSet<u32> =
            ZONES.iter().flat_map(|z| z.fat.iter().chain(z.own).flat_map(|c| [c.0, c.1]).chain(z.muscle.iter().copied())).filter(|&i| i != 0).collect();
        assert_eq!(ids.len(), 2 * 12 + 14 + 4);
        assert!((scale(&figure(&[(SIZE, 10)])).unwrap() - BIGGEST).abs() < 1e-6);
        assert!((scale(&figure(&[(SIZE, -10)])).unwrap() - SMALLEST).abs() < 1e-6);
    }

    #[test]
    fn a_control_is_held_off_its_own_value_and_goes_back_to_it() {
        let mut h = Held { id: 1, by: 0.5, known: None, fights: 0, since: 0, left: false };
        assert_eq!(h.hold(0.2, 0), Some(0.7));
        assert_eq!(h.hold(0.7, 100), None);
        // The game set its own again.
        assert_eq!(h.hold(0.2, 200), Some(0.7));
        h.by = 5.0;
        assert_eq!(h.hold(0.7, 300), Some(MOST));
        assert_eq!((h.undo(MOST), h.undo(0.9)), (Some(0.2), None));
        // An animation drives it: the game's.
        let wrote = (0..200).filter(|i| h.hold(0.3 + (*i as f32) * 0.001, 400 + i * 16).is_some()).count();
        assert!(h.left && wrote <= FIGHTS as usize, "{wrote}");
        assert_eq!(h.undo(MOST), None);
    }
}
