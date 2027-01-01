//! What the player's inventory holds, read from the title, and the count of one thing in it set.
//! No script command the client binds lists it.
//!
//! An inventory has 13 roots; the first is a tree of all the character has: the weapon locker with
//! each gun and its parts, the wardrobe with the clothes and whether each is worn, and beside
//! them, straight in the root, what is only counted (rounds, medical kits). The inventory goes
//! with the body: one made by us starts empty, but for the clothes the game puts there, if any.
//!
//! The layouts, the functions and the order of the calls: FasterMP (GPL-3.0,
//! `mods/sixm/src/items.rs`, `bank.rs`), seen there in the game, after VISE and Kerosene (MIT).
//! Build 1.0.2.1 only, compared byte for byte first; a function that faults turns all of it off.

use larp_weather::game::read;
use seventh_proto::things::CASH;
use seventh_proto::wardrobe;

use crate::clothes::{Held, joaat};
use crate::engine::{Site, guarded, guarded_10, same, write_u32};

/// `()` -> the player's inventory
const LOCAL_INVENTORY: usize = 0x2ED_E700;
/// `(inventory, item, parent id, slot)` -> the entry, only looked for
const FIND: usize = 0xD3_02C0;
/// `(inventory, transaction, entry, notify, reason)`: an entry whose count was written
const ENQUEUE: usize = 0x2ED_7000;
/// `(inventory id, storage)` -> bool
const READY: usize = 0x12_9270;
/// `(query, reason, flags, 0)` -> transaction
const NEW_TRANSACTION: usize = 0x2EC_2410;
/// `(query, item, amount, places, definition, 0)` -> bool
const FIND_PLACES: usize = 0x8F_8C70;
/// `(change, item, amount, place, slot, 0, reason, item id, 0, 1)`
const MAKE_CHANGE: usize = 0x2EB_A520;
/// `(transaction, change, 0)`
const ADD_CHANGE: usize = 0x15A_4F20;
/// `(change)`
const FREE_CHANGE: usize = 0xBF_E920;
/// `(query, transaction id, transaction)`: the transaction is the game's from there
const COMMIT: usize = 0xDA_ABA0;
/// `(memory of the game's)`
const FREE: usize = 0x4D9_C130;
/// `(query, transaction id, entry's id, amount, reason)`: that much of an entry out, all of it with
/// the entry. FasterMP's `bank.rs` and its `items.take`, seen there in the game.
const REMOVE: usize = 0x114_A4C0;
const NO_TRANSACTION: usize = 0xAB3_CD80;
/// 16 bytes: an item that is not there yet.
const NO_ITEM: usize = 0xABB_6900;

const READS: Site = Site { name: "LOCAL_INVENTORY", rva: LOCAL_INVENTORY, bytes: &[0x48, 0x8B, 0x05, 0x31, 0x87, 0xC7, 0x07, 0x48] };
const WRITES: [Site; 10] = [
    Site { name: "FIND", rva: FIND, bytes: &[0x48, 0x83, 0xEC, 0x38, 0x89, 0xD0, 0x48, 0x89, 0xCA, 0x48, 0x8B, 0x49, 0x10, 0x44, 0x89, 0x4C] },
    Site { name: "ENQUEUE", rva: ENQUEUE, bytes: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x58, 0x49, 0x8B, 0, 0x44] },
    Site { name: "READY", rva: READY, bytes: &[0x48, 0x89, 0xD0, 0x48, 0x85, 0xD2, 0x74, 0x0A] },
    Site { name: "NEW_TRANSACTION", rva: NEW_TRANSACTION, bytes: &[0x48, 0x83, 0xEC, 0x28, 0x89, 0xD0, 0x48, 0x8D, 0x54, 0x24, 0x27, 0x44] },
    Site { name: "FIND_PLACES", rva: FIND_PLACES, bytes: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81] },
    Site { name: "MAKE_CHANGE", rva: MAKE_CHANGE, bytes: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x48] },
    Site { name: "ADD_CHANGE", rva: ADD_CHANGE, bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x18, 0x02, 0, 0] },
    Site { name: "FREE_CHANGE", rva: FREE_CHANGE, bytes: &[0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48] },
    Site { name: "COMMIT", rva: COMMIT, bytes: &[0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xD6, 0x49, 0x8B] },
    Site { name: "FREE", rva: FREE, bytes: &[0xE9, 0x1B, 0, 0, 0, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC, 0xCC] },
];

const REMOVES: Site = Site { name: "REMOVE", rva: REMOVE, bytes: &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x58, 0x48, 0x89, 0xCF] };

// In an inventory.
const INVENTORY_ID: usize = 0x0C;
const STORAGE: usize = 0x10;
const ROOT: usize = 0x70;
const QUERY: usize = 0x198;
// In a root or an entry: what is in it.
const LIST: usize = 0x08;
const COUNT: usize = 0x10;
// In an entry.
const QUANTITY: usize = 0x18;
/// 16 bytes.
const ITEM_ID: usize = 0x20;
const INFO: usize = 0x38;
const SLOT: usize = 0x40;
const WORN: usize = 0x44;
const INFO_ITEM: usize = 0x08;
/// In a transaction: how many changes.
const CHANGES: usize = 0x16C;

/// The locker's slot for guns.
const GUN: u32 = 0x7A78_C04D;
const WARDROBE: u32 = joaat("", "wardrobe");
/// The bags for stolen goods; what is in each of them is loot.
const SACKS: u32 = 0xADD5_3A2D;
/// The locker, the car's trunk, the bags, a character: not things themselves.
const BOXES: [u32; 5] = [0x7A2B_BA25, 0x2E49_AB82, SACKS, WARDROBE, 0x4F31_C2D3];
const NO_SLOT: u32 = 0xA121_2100;
const REASON: u64 = 0xBC94_03C8;
/// The locker, a gun, its base part, the parts on that.
const DEPTH: usize = 4;
/// A whole story's inventory is some 600.
const MOST: usize = 2_048;

/// A piece of clothing the inventory has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub item: u32,
    pub slot: u32,
    /// By the inventory's mark, which is not what the body is drawn with.
    pub worn: bool,
}

/// One reading of the inventory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bag {
    /// On the body or only owned.
    pub guns: Vec<u32>,
    /// What is counted: the item, its slot, how many. Never money.
    pub stacks: Vec<(u32, u32, i64)>,
    pub pieces: Vec<Piece>,
    /// Entries in guns: their parts, which are not kept.
    pub parts: usize,
    /// What the game itself put in the bag it carries stolen goods in, and how many of those bags.
    pub loot: Vec<(u32, i64)>,
    pub sacks: usize,
}

#[derive(Default)]
struct Walk {
    bag: Bag,
    seen: usize,
    /// Where each stack is.
    at: Vec<usize>,
    /// The same of what is stolen: the item, how many, where; and of the bags.
    loot: Vec<(u32, i64, usize)>,
    sacks: Vec<(i64, usize)>,
}

impl Walk {
    /// What is in the root or the entry at `up`. `None`: something could not be read, and half a
    /// list is never taken for all of it.
    fn enter(&mut self, up: usize, holder: (u32, bool), depth: usize) -> Option<()> {
        let count = read::<u16>(up + COUNT)? as usize;
        if count == 0 {
            return Some(());
        }
        self.seen += count;
        if self.seen > MOST {
            return None;
        }
        let list = read::<usize>(up + LIST)?;
        for i in 0..count {
            let at = read::<usize>(list + 8 * i)?;
            if at < 0x1_0000 {
                continue;
            }
            let item = read::<u32>(read::<usize>(at + INFO)? + INFO_ITEM)?;
            let (slot, n, inside) = (read::<u32>(at + SLOT)?, read::<i64>(at + QUANTITY)?, read::<u16>(at + COUNT)?);
            let gun = slot == GUN;
            let stolen = holder.0 == SACKS && depth > 1 || depth == 0 && inside == 0 && seventh_house::rob::known(item).is_some();
            if stolen && n > 0 {
                match self.bag.loot.iter_mut().find(|l| l.0 == item) {
                    Some(l) => l.1 += n,
                    None => self.bag.loot.push((item, n)),
                }
                self.loot.push((item, n, at));
                continue;
            }
            if holder.0 == SACKS {
                self.bag.sacks += 1;
                self.sacks.push((n, at));
            }
            if holder.1 {
                self.bag.parts += 1;
            } else if gun {
                self.bag.guns.push(item);
            } else if holder.0 == WARDROBE || wardrobe::piece(item).is_some() {
                self.bag.pieces.push(Piece { item, slot, worn: read::<u8>(at + WORN)? & 1 != 0 });
            } else if depth == 0 && inside == 0 && n > 0 && item != 0 && item != CASH && !BOXES.contains(&item) {
                self.bag.stacks.push((item, slot, n));
                self.at.push(at);
            }
            if depth + 1 < DEPTH && inside != 0 {
                let up = if holder.0 == SACKS { SACKS } else { item };
                self.enter(at, (up, gun || holder.1), depth + 1)?;
            }
        }
        Some(())
    }
}

fn walk(inventory: usize) -> Option<Walk> {
    let mut w = Walk::default();
    let root = read::<usize>(inventory + ROOT)?;
    if root >= 0x1_0000 {
        w.enter(root, (0, false), 0)?;
    }
    Some(w)
}

/// The list the game fills with places for an item: four of its own, then the game's memory.
#[repr(C, align(16))]
struct Places {
    room: u32,
    count: u32,
    data: usize,
    own: [[u64; 7]; 4],
}
const _: () = assert!(std::mem::offset_of!(Places, data) == 0x08 && std::mem::offset_of!(Places, own) == 0x10);

#[repr(C, align(16))]
struct Changes([u8; 0x200]);

/// What the first stack of an item has to be for them all to come to `n`.
fn first(total: i64, first: i64, n: i64) -> Option<u32> {
    u32::try_from(n - (total - first)).ok()
}

/// How `n` is laid over places with room for so many each.
fn lay(mut n: i64, room: &[i64]) -> Vec<(usize, i64)> {
    let mut out = Vec::new();
    for (i, &r) in room.iter().enumerate() {
        let part = r.min(n);
        if part > 0 {
            out.push((i, part));
            n -= part;
        }
    }
    out
}

pub struct Pockets {
    base: usize,
    reads: bool,
    writes: bool,
    removes: bool,
}

impl Pockets {
    pub fn at(base: usize) -> Pockets {
        let is = |s: &Site| {
            let is = same(base + s.rva, s.bytes);
            if !is {
                tracing::warn!("online: {} is not what build 1.0.2.1 has there: the inventory is not read or not written", s.name);
            }
            is
        };
        let reads = is(&READS);
        let writes = reads && WRITES.iter().all(is);
        Pockets { base, reads, writes, removes: writes && is(&REMOVES) }
    }

    fn call(&mut self, rva: usize, args: &[u64]) -> Option<u64> {
        let r = if args.len() > 6 { guarded_10(self.base, rva, args) } else { guarded(self.base, rva, args) };
        if r.is_none() {
            tracing::warn!("online: the inventory is left alone for good after that fault");
            (self.reads, self.writes, self.removes) = (false, false, false);
        }
        r
    }

    /// Under one hold of the game's lock: it may move or free the entries once let go.
    fn inventory<R>(&mut self, f: impl FnOnce(&mut Pockets, usize) -> Option<R>) -> Option<R> {
        let _held = Held::take(self.base)?;
        let inventory = self.call(LOCAL_INVENTORY, &[])? as usize;
        if inventory < 0x1_0000 { None } else { f(self, inventory) }
    }

    /// What the player's inventory holds now; `None`: not readable now.
    pub fn read(&mut self) -> Option<Bag> {
        if !self.reads {
            return None;
        }
        self.inventory(|_, inventory| walk(inventory)).map(|w| w.bag)
    }

    /// Asks the game to have `n` of a thing in the inventory, 0 for none; booked some frames later.
    pub fn set(&mut self, item: u32, slot: u32, n: u32) -> bool {
        if !self.writes || item == 0 || item == CASH {
            return false;
        }
        if n == 0 {
            return self.removes && self.inventory(|p, inventory| p.remove(inventory, item)).unwrap_or(false);
        }
        self.inventory(|p, inventory| {
            let w = walk(inventory)?;
            let all: Vec<(usize, i64)> = w.bag.stacks.iter().zip(&w.at).filter(|(s, _)| s.0 == item).map(|(s, &at)| (at, s.2)).collect();
            if all.is_empty() { p.book(inventory, item, n as i64) } else { p.count(inventory, item, slot, n as i64, &all) }
        })
        .unwrap_or(false)
    }

    /// Another count for a stack that is there.
    fn count(&mut self, inventory: usize, item: u32, slot: u32, n: i64, all: &[(usize, i64)]) -> Option<bool> {
        let nobody = [0u64; 2];
        let slot = if slot == 0 { NO_SLOT } else { slot };
        let at = self.call(FIND, &[inventory as u64, item as u64, nobody.as_ptr() as u64, slot as u64])? as usize;
        let Some(&(_, has)) = all.iter().find(|s| s.0 == at) else { return Some(false) };
        // Both the old count and the new one fit the lower half.
        let Some(new) = first(all.iter().map(|s| s.1).sum(), has, n).filter(|_| has <= u32::MAX as i64) else { return Some(false) };
        let mut transaction = read::<u32>(self.base + NO_TRANSACTION)?;
        if !write_u32(at + QUANTITY, new) {
            return None;
        }
        self.call(ENQUEUE, &[inventory as u64, (&raw mut transaction) as u64, at as u64, 1, 0])?;
        Some(true)
    }

    /// All the stacks of an item out, each through a transaction of the game's own.
    fn remove(&mut self, inventory: usize, item: u32) -> Option<bool> {
        let w = walk(inventory)?;
        let query = read::<u64>(inventory + QUERY).filter(|&q| q >= 0x1_0000)?;
        let none = read::<u32>(self.base + NO_TRANSACTION)?;
        let mut all = true;
        for (&(_, _, n), &at) in w.bag.stacks.iter().zip(&w.at).filter(|(s, _)| s.0 == item) {
            let id = read::<[u64; 2]>(at + ITEM_ID)?;
            let mut booked = none;
            self.call(REMOVE, &[query, (&raw mut booked) as u64, id.as_ptr() as u64, n as u64, REASON])?;
            all &= booked != none;
        }
        tracing::info!("online: the inventory: {item:08x} is taken out: {}", if all { "booked" } else { "the game refused" });
        Some(all)
    }

    /// `n` of what is stolen out of the game's bag.
    pub fn take_loot(&mut self, item: u32, n: i64) -> bool {
        self.out(|w| {
            let mut left = n;
            let all = w.loot.iter().filter(|l| l.0 == item);
            all.map_while(|l| {
                let n = l.1.min(left);
                left -= n;
                (n > 0).then_some((n, l.2))
            })
            .collect()
        })
    }

    /// The game's bags off the player.
    pub fn drop_sacks(&mut self) -> bool {
        self.out(|w| w.sacks.iter().map(|s| (s.0.max(1), s.1)).collect())
    }

    /// So many of some entries out, each through a transaction of the game's own.
    fn out(&mut self, which: impl FnOnce(&Walk) -> Vec<(i64, usize)>) -> bool {
        if !self.removes {
            return false;
        }
        let done = self.inventory(|p, inventory| {
            let query = read::<u64>(inventory + QUERY).filter(|&q| q >= 0x1_0000)?;
            let none = read::<u32>(p.base + NO_TRANSACTION)?;
            let which = which(&walk(inventory)?);
            let mut all = !which.is_empty();
            for (n, at) in which {
                let id = read::<[u64; 2]>(at + ITEM_ID)?;
                let mut booked = none;
                p.call(REMOVE, &[query, (&raw mut booked) as u64, id.as_ptr() as u64, n as u64, REASON])?;
                all &= booked != none;
            }
            Some(all)
        });
        done.unwrap_or(false)
    }

    /// A stack that is not there yet, through a transaction of the game's own.
    fn book(&mut self, inventory: usize, item: u32, n: i64) -> Option<bool> {
        let (id, storage) = (read::<u32>(inventory + INVENTORY_ID)?, read::<u64>(inventory + STORAGE)?);
        let query = read::<u64>(inventory + QUERY).filter(|&q| q >= 0x1_0000)?;
        let none = read::<u32>(self.base + NO_TRANSACTION)?;
        let new = read::<[u64; 2]>(self.base + NO_ITEM)?;
        if self.call(READY, &[id as u64, storage])? & 0xFF == 0 {
            return Some(false);
        }
        let places = self.places(query, item, n)?;
        let parts = lay(n, &places.iter().map(|p| p[4] as i64).collect::<Vec<_>>());
        if parts.is_empty() {
            return Some(false);
        }
        let mut transaction = self.call(NEW_TRANSACTION, &[query, REASON, 0, 0]).filter(|&t| t >= 0x1_0000)?;
        for (i, part) in parts {
            let place = &places[i];
            let mut change = Changes([0; 0x200]);
            let change = change.0.as_mut_ptr() as u64;
            let slot = place[6] & 0xFFFF_FFFF;
            self.call(MAKE_CHANGE, &[change, item as u64, part as u64, place.as_ptr() as u64, slot, 0, REASON, new.as_ptr() as u64, 0, 1])?;
            self.call(ADD_CHANGE, &[transaction, change, 0])?;
            self.call(FREE_CHANGE, &[change])?;
        }
        let mut booked = none;
        if read::<u32>(transaction as usize + CHANGES)? != 0 {
            self.call(COMMIT, &[query, (&raw mut booked) as u64, (&raw mut transaction) as u64])?;
        }
        Some(booked != none)
    }

    /// Where the game would put `n` of an item: the records it gives, the ones it can use.
    fn places(&mut self, query: u64, item: u32, n: i64) -> Option<Vec<[u64; 7]>> {
        let mut found = Places { room: 4, count: 0, data: 0, own: [[0; 7]; 4] };
        let own = found.own.as_ptr() as usize;
        found.data = own;
        let any = self.call(FIND_PLACES, &[query, item as u64, n as u64, (&raw mut found) as u64, 0, 0])? & 0xFF != 0;
        // SAFETY: ours, and written by the call through the address it was given.
        let (count, data) = unsafe { (std::ptr::read_volatile(&found.count), std::ptr::read_volatile(&found.data)) };
        let count = if any { count.min(64) as usize } else { 0 };
        let places: Option<Vec<[u64; 7]>> = (0..count).map(|i| read(data + i * size_of::<[u64; 7]>())).collect();
        if data != own && data >= 0x1_0000 {
            self.call(FREE, &[data as u64])?;
        }
        Some(places?.into_iter().filter(|p| p[0] != 0 && p[1] != 0 && p[6] as u32 != 0).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seventh_proto::look::MASK;

    /// An entry or a root as the game lays it out, with what is in it.
    struct Entry {
        at: Box<[u64; 16]>,
        _info: Box<[u32; 4]>,
        _list: Vec<u64>,
        _inside: Vec<Entry>,
    }

    fn entry(item: u32, slot: u32, n: i64, worn: bool, inside: Vec<Entry>) -> Entry {
        let info = Box::new([0, 0, item, 0]);
        // The game leaves holes in its lists.
        let list: Vec<u64> = std::iter::once(0).chain(inside.iter().map(|e| e.at.as_ptr() as u64)).collect();
        let mut at = Box::new([0u64; 16]);
        if !inside.is_empty() {
            (at[LIST / 8], at[COUNT / 8]) = (list.as_ptr() as u64, list.len() as u64);
        }
        at[QUANTITY / 8] = n as u64;
        at[INFO / 8] = info.as_ptr() as u64;
        at[SLOT / 8] = slot as u64 | (worn as u64) << 32;
        Entry { at, _info: info, _list: list, _inside: inside }
    }

    fn read_all(root: &Entry) -> Option<Bag> {
        let mut inventory = [0u64; 64];
        inventory[ROOT / 8] = root.at.as_ptr() as u64;
        walk(inventory.as_ptr() as usize).map(|w| w.bag)
    }

    #[test]
    fn the_tree_is_told_apart_into_guns_things_and_clothes() {
        let mask = wardrobe::pieces(MASK, false).next().unwrap().item;
        let base = entry(0xBA5E, 1, 1, true, vec![entry(0x5C09E, 2, 1, true, vec![])]);
        let root = entry(0, 0, 0, false, vec![
            entry(0x7A2B_BA25, 0x5FF9_15FB, 1, false, vec![entry(0x362C_337E, GUN, 1, false, vec![base]), entry(0xF238_661C, GUN, 1, false, vec![])]),
            entry(WARDROBE, 0x3DAB_BFA7, 1, false, vec![entry(mask, 5, 1, true, vec![]), entry(0x77, 6, 1, false, vec![])]),
            entry(CASH, 9, 900, false, vec![]),
            entry(0x743D_4F54, 0xB011_7842, 33, false, vec![]),
            entry(0xADD5_3A2D, 3, 1, false, vec![]),
        ]);
        let bag = read_all(&root).unwrap();
        assert_eq!(bag.guns, [0x362C_337E, 0xF238_661C]);
        assert_eq!(bag.stacks, [(0x743D_4F54, 0xB011_7842, 33)]);
        assert_eq!(bag.pieces, [Piece { item: mask, slot: 5, worn: true }, Piece { item: 0x77, slot: 6, worn: false }]);
        assert_eq!(bag.parts, 2);
        assert_eq!(read_all(&entry(0, 0, 0, false, vec![])), Some(Bag::default()), "a new body's");
    }

    #[test]
    fn half_a_list_is_none() {
        let mut bad = entry(5, 5, 5, false, vec![]);
        bad.at[INFO / 8] = 0;
        assert_eq!(read_all(&entry(0, 0, 0, false, vec![entry(1, 1, 1, false, vec![]), bad])), None);
        assert_eq!(walk(8).map(|w| w.bag), None);
    }

    #[test]
    fn counts_are_laid_out() {
        assert_eq!((first(12, 5, 20), first(12, 5, 7), first(12, 5, 6)), (Some(13), Some(0), None));
        assert_eq!(lay(7, &[0, 5, 10]), [(1, 5), (2, 2)]);
        assert!(lay(7, &[]).is_empty());
    }

    #[test]
    fn another_build_has_no_inventory() {
        let image = vec![0u8; NO_ITEM + 64];
        let mut p = Pockets::at(image.as_ptr() as usize);
        assert!(!p.reads && !p.writes && !p.removes && p.read().is_none() && !p.set(5, 0, 2) && !p.set(5, 0, 0));
    }
}
