//! Other corners and faces in a model of ours that is loaded, without the streamer: what makes walls
//! follow the pointer.
//!
//! The title writes a buffer between its own lock and unlock, and so does this: the lock gives the
//! memory, and the unlock is what our engine listens to (`larp_gpu::wcheap`, `bufobj`): it takes the
//! bytes up to the card ahead of the next submission. They go on the copy queue there, in no order
//! with the lists the card still runs. So **a model is only written while nothing sent to the card
//! may still draw it**: hidden, and for some frames (`scene::live`).
//!
//! A buffer is one of ours only if its memory holds, byte for byte, what the title was handed when it
//! loaded the model; that is looked at before the first write, and its address, its length and its
//! first bytes before each.

use super::mem::{Code, R, at, get, holds, put_bytes};

/// `(lock) -> byte`, `(lock)`: from `larp-game`'s table for this build. Our engine is in place of the
/// first and in front of the second, so either starts as in the file or with a jump.
const LOCK: Code = Code { name: "the lock of a buffer", rva: 0x512_1690, bytes: "41 57 41 56 41 55" };
const UNLOCK: Code = Code { name: "the unlock of a buffer", rva: 0x4E8_ABE0, bytes: "49 89 C8 48 8B 49 10" };
/// In a lock, by words of 8 bytes: the memory it gives, how much (4 bytes), the buffer, and the mode in
/// the word's fifth byte: 2 is to write.
const MEMORY: usize = 0;
const SIZE: usize = 3;
const BUFFER: usize = 6;
const MODE: (usize, u64) = (7, 2 << 32);
/// Of a buffer object: the count, the stride (12 bits), the flags, the memory.
const COUNT: usize = 8;
const STRIDE: usize = 0xC;
const FLAGS: usize = 0x10;
const WHERE: usize = 0x18;
/// Its memory is its own (bit 2), from the heap the processor writes (0 or 1 in the first two bits),
/// and it is no texture: what our engine takes up to the card at an unlock.
fn written_by_us(flags: u16) -> bool {
    flags & 4 != 0 && flags & 3 <= 1 && flags & 0x1F80 != 0x980
}
/// The first bytes, that are the same whatever is in a room: the counts of the faces.
const HEAD: usize = 12;

#[repr(C, align(16))]
pub(super) struct Lock([u64; 8]);

/// The title's two functions.
pub(super) trait Locks {
    /// `None`: it faulted.
    fn lock(&self, l: &mut Lock) -> Option<bool>;
    fn unlock(&self, l: &mut Lock) -> Option<()>;
}

/// The title at this address.
pub(super) struct At(usize);

impl At {
    pub(super) fn new(base: usize) -> R<At> {
        let starts = |c: &Code| c.holds(base) || get::<u8>(base + c.rva) == Some(0xE9) || get::<[u8; 2]>(base + c.rva) == Some([0xFF, 0x25]);
        match [&LOCK, &UNLOCK].into_iter().find(|c| !starts(c)) {
            Some(c) => Err(format!("{} is not what build 1.0.2.1 has there", c.name)),
            None => Ok(At(base)),
        }
    }
}

impl Locks for At {
    fn lock(&self, l: &mut Lock) -> Option<bool> {
        // SAFETY: its start was looked at; it takes one lock, ours, whose buffer is alive, as our
        // engine itself calls it (`baked_v2::read`). It answers in one byte.
        unsafe { LOCK.call(self.0, &[l.0.as_mut_ptr() as u64]) }.map(|r| r & 0xFF != 0)
    }

    fn unlock(&self, l: &mut Lock) -> Option<()> {
        // SAFETY: as above, the lock it gave.
        unsafe { UNLOCK.call(self.0, &[l.0.as_mut_ptr() as u64]) }.map(|_| ())
    }
}

/// A buffer of a loaded model of ours that may be written.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    buffer: usize,
    memory: usize,
    len: usize,
    head: [u8; HEAD],
}

impl Spot {
    /// `handed`: what the title was given for it when it loaded.
    pub(super) fn find(buffer: usize, handed: &[u8]) -> R<Spot> {
        let head = handed.first_chunk().copied().ok_or("no bytes were handed for a buffer")?;
        let s = Spot { buffer, memory: at(buffer + WHERE)?, len: handed.len(), head };
        s.still()?;
        let flags = at::<u16>(buffer + FLAGS)?;
        if !written_by_us(flags) {
            return Err(format!("a buffer of ours has other flags than one that is written: {flags:#x}"));
        }
        if !holds(s.memory, handed) {
            return Err("the memory of a buffer does not hold what the title was handed".into());
        }
        Ok(s)
    }

    fn still(&self) -> R<()> {
        let len = at::<u32>(self.buffer + COUNT)? as usize * usize::from(at::<u16>(self.buffer + STRIDE)? & 0xFFF);
        if at::<usize>(self.buffer + WHERE)? != self.memory || len != self.len || at::<[u8; HEAD]>(self.memory)? != self.head {
            return Err("a buffer of ours is no longer the same".into());
        }
        Ok(())
    }

    /// Nothing the card was sent may still read it.
    pub(super) fn write(&self, title: &impl Locks, bytes: &[u8]) -> R<()> {
        if bytes.len() != self.len || !bytes.starts_with(&self.head) {
            return Err("other counts than those the title knows".into());
        }
        self.still()?;
        let mut l = Lock([0; 8]);
        l.0[BUFFER] = self.buffer as u64;
        l.0[MODE.0] = MODE.1;
        if !title.lock(&mut l).ok_or("the lock of a buffer faulted")? {
            return Err("the title did not lock a buffer of ours".into());
        }
        let given = l.0[MEMORY] as usize == self.memory && l.0[SIZE] as u32 as usize == self.len;
        let done = given && put_bytes(self.memory, bytes);
        // Whatever came of it: what is locked is unlocked.
        title.unlock(&mut l).ok_or("the unlock of a buffer faulted")?;
        match (given, done) {
            (true, true) => Ok(()),
            (true, false) => Err("the memory of a buffer cannot be written".into()),
            _ => Err("the title locked other memory than the buffer's".into()),
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A buffer object over some memory, and the title's two functions as they are for one.
    struct Fake {
        object: Vec<u64>,
        memory: Vec<u64>,
        refuses: bool,
        elsewhere: bool,
        open: Cell<i32>,
        unlocks: Cell<u32>,
    }

    impl Fake {
        fn new(bytes: &[u8]) -> Fake {
            assert!(bytes.len().is_multiple_of(8));
            let memory: Vec<u64> = bytes.as_chunks::<8>().0.iter().map(|b| u64::from_le_bytes(*b)).collect();
            let object = vec![0, (bytes.len() / 4) as u64 | 0xF004 << 32, 4, memory.as_ptr() as u64, 0, 0];
            Fake { object, memory, refuses: false, elsewhere: false, open: Cell::new(0), unlocks: Cell::new(0) }
        }

        fn at(&self) -> usize {
            self.object.as_ptr() as usize
        }

        fn bytes(&self) -> Vec<u8> {
            self.memory.iter().flat_map(|w| w.to_le_bytes()).collect()
        }
    }

    impl Locks for Fake {
        fn lock(&self, l: &mut Lock) -> Option<bool> {
            assert_eq!((l.0[BUFFER] as usize, l.0[MODE.0] >> 32 & 0xFF), (self.at(), 2));
            if self.refuses {
                return Some(false);
            }
            self.open.set(self.open.get() + 1);
            l.0[MEMORY] = self.object[3] + if self.elsewhere { 16 } else { 0 };
            l.0[SIZE] = (self.memory.len() * 8) as u64;
            Some(true)
        }

        fn unlock(&self, _: &mut Lock) -> Option<()> {
            self.open.set(self.open.get() - 1);
            self.unlocks.set(self.unlocks.get() + 1);
            Some(())
        }
    }

    fn bytes(fill: u8) -> Vec<u8> {
        let mut b = vec![fill; 64];
        b[..HEAD].fill(9);
        b
    }

    #[test]
    fn a_buffer_takes_other_bytes_between_the_titles_lock_and_unlock() {
        let f = Fake::new(&bytes(1));
        let s = Spot::find(f.at(), &bytes(1)).unwrap();
        for fill in 2..5 {
            s.write(&f, &bytes(fill)).unwrap();
            assert_eq!((f.bytes(), f.open.get(), f.unlocks.get()), (bytes(fill), 0, u32::from(fill) - 1));
        }
    }

    #[test]
    fn whatever_is_not_as_it_was_is_refused_with_nothing_written_and_nothing_left_locked() {
        assert!(Spot::find(Fake::new(&bytes(1)).at(), &bytes(2)).is_err(), "it does not hold what was handed");
        assert!(Spot::find(8, &bytes(1)).is_err());
        let mut f = Fake::new(&bytes(1));
        for flags in [0, 6, 0x984] {
            f.object[2] = flags;
            assert!(Spot::find(f.at(), &bytes(1)).unwrap_err().contains("other flags"));
        }
        let mut f = Fake::new(&bytes(1));
        let s = Spot::find(f.at(), &bytes(1)).unwrap();
        assert!(s.write(&f, &bytes(2)[..32]).is_err(), "another length");
        assert!(s.write(&f, &[7; 64]).is_err(), "other counts");
        f.refuses = true;
        assert!(s.write(&f, &bytes(2)).unwrap_err().contains("did not lock"));
        (f.refuses, f.elsewhere) = (false, true);
        assert!(s.write(&f, &bytes(2)).unwrap_err().contains("other memory"));
        f.elsewhere = false;
        assert_eq!((f.bytes(), f.open.get()), (bytes(1), 0));
        // The title let the model go and put another there.
        f.memory[0] = 0;
        assert!(s.write(&f, &bytes(2)).unwrap_err().contains("no longer the same"));
        f.object[1] += 1;
        assert!(s.write(&f, &bytes(2)).is_err());
    }

    #[test]
    fn the_two_functions_are_called_where_they_start_as_known_or_with_a_jump() {
        let mut image = vec![0u8; LOCK.rva + 16];
        assert!(At::new(image.as_ptr() as usize).is_err());
        image[LOCK.rva..LOCK.rva + 6].copy_from_slice(&[0x41, 0x57, 0x41, 0x56, 0x41, 0x55]);
        assert!(At::new(image.as_ptr() as usize).is_err_and(|e| e.contains("unlock")));
        image[UNLOCK.rva] = 0xE9;
        assert!(At::new(image.as_ptr() as usize).is_ok());
        image[LOCK.rva..LOCK.rva + 2].copy_from_slice(&[0xFF, 0x25]);
        assert!(At::new(image.as_ptr() as usize).is_ok());
    }
}
