//! The title's memory: read under a guard, written only where the region says it may be. And the
//! bytes of its functions, compared before any is called or changed.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

pub(super) use larp_weather::game::read as get;

unsafe extern "C" {
    fn larp_online_call10(f: *mut c_void, args: *const u64, out: *mut u64) -> i32;
    fn larp_online_solo_write(at: *mut c_void, from: *const c_void, n: i32) -> i32;
}

/// A function of the title by its first bytes (`??`: any).
pub(super) struct Code {
    pub(super) name: &'static str,
    pub(super) rva: usize,
    pub(super) bytes: &'static str,
}

impl Code {
    pub(super) fn holds(&self, base: usize) -> bool {
        self.bytes.split_ascii_whitespace().enumerate().all(|(i, b)| {
            b == "??" || (u8::from_str_radix(b, 16).ok()).is_some_and(|b| get::<u8>(base + self.rva + i) == Some(b))
        })
    }

    /// [`Code::holds`], or our engine's own in its place in the converted game: for one that is only
    /// called.
    pub(super) fn callable(&self, base: usize) -> bool {
        let bytes: Option<Vec<u8>> = self.bytes.split_ascii_whitespace().map(|b| u8::from_str_radix(b, 16).ok()).collect();
        self.holds(base) || bytes.is_some_and(|b| crate::engine::taken_over(base, self.rva, &b))
    }

    /// Calls it with at most ten integers or pointers; `None`: it faulted.
    ///
    /// # Safety
    /// Its bytes were compared, and the arguments are those it takes: on a script thread, or where
    /// the title itself calls it.
    pub(super) unsafe fn call(&self, base: usize, args: &[u64]) -> Option<u64> {
        let mut a = [0u64; 10];
        a[..args.len()].copy_from_slice(args);
        let mut out = 0;
        // SAFETY: the caller's; a fault comes back as a code.
        let code = unsafe { larp_online_call10((base + self.rva) as *mut c_void, a.as_ptr(), &mut out) };
        if code != 0 {
            tracing::warn!("online: home: {} at +{:#x} faulted ({code:#010x})", self.name, self.rva);
            return None;
        }
        Some(out)
    }
}

pub(super) type R<T> = Result<T, String>;

/// [`get`], or where it could not be read.
pub(super) fn at<T: Copy + Default>(a: usize) -> R<T> {
    get(a).ok_or_else(|| format!("unreadable game memory at {a:#x}"))
}

/// Whether all of it may be written: committed memory of the title's heaps, or (`image`) the
/// read-write data of its image. Never code, never what is read-only or guarded.
#[cfg(windows)]
pub(super) fn writable(at: usize, len: usize, image: bool) -> bool {
    use windows_sys::Win32::System::Memory::*;
    let Some(end) = at.checked_add(len).filter(|_| at >= 0x1_0000 && len != 0) else { return false };
    let mut here = at;
    while here < end {
        // SAFETY: a question about an address, answered in our own structure.
        let mut m: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let n = unsafe { VirtualQuery(here as *const c_void, &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) };
        let heap = matches!(m.Type, MEM_PRIVATE | MEM_MAPPED)
            && m.Protect & (PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY) != 0;
        let data = image && m.Type == MEM_IMAGE && m.Protect & (PAGE_READWRITE | PAGE_WRITECOPY) != 0;
        // The title's image is laid out by our own loader: its data is private memory there.
        if n == 0 || m.State != MEM_COMMIT || m.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0 || !(heap || data) {
            return false;
        }
        here = m.BaseAddress as usize + m.RegionSize;
    }
    true
}

#[cfg(not(windows))]
pub(super) fn writable(_at: usize, _len: usize, _image: bool) -> bool {
    false
}

pub(super) fn may_write(what: &str, at: usize, len: usize, align: usize) -> R<()> {
    if at % align != 0 || !writable(at, len, true) {
        return Err(format!("the {what} at {at:#x} ({len} bytes) cannot be written"));
    }
    Ok(())
}

/// Writes bytes where [`writable`] says so; `false`: nothing was, or it faulted half way.
pub(super) fn put_bytes(at: usize, bytes: &[u8]) -> bool {
    // SAFETY: the region was just looked at and the copy is guarded.
    writable(at, bytes.len(), true)
        && unsafe { larp_online_solo_write(at as *mut c_void, bytes.as_ptr().cast(), bytes.len() as i32) } == 0
}

/// Whether what lies there is exactly this; not when it cannot be read.
pub(super) fn holds(at: usize, bytes: &[u8]) -> bool {
    let mut there = vec![0u8; bytes.len()];
    let Ok(n) = i32::try_from(bytes.len()) else { return false };
    // SAFETY: into memory of ours of that length; a fault on the title's side comes back as a code.
    unsafe { larp_online_solo_write(there.as_mut_ptr().cast(), at as *const c_void, n) == 0 && there == bytes }
}

/// What lies there, whole; `None`: it cannot be read.
pub(super) fn copy(at: usize, len: usize) -> Option<Vec<u8>> {
    let mut there = vec![0u8; len];
    let n = i32::try_from(len).ok()?;
    // SAFETY: as in `holds`.
    (unsafe { larp_online_solo_write(there.as_mut_ptr().cast(), at as *const c_void, n) } == 0).then_some(there)
}

pub(super) fn put<T: Copy>(at: usize, v: T) -> bool {
    // SAFETY: the bytes of a plain number or array of them, all of them set.
    put_bytes(at, unsafe { std::slice::from_raw_parts((&raw const v).cast(), size_of::<T>()) })
}

pub(super) fn set<T: Copy>(what: &str, at: usize, v: T) -> R<()> {
    if put(at, v) { Ok(()) } else { Err(format!("the {what} at {at:#x} could not be written")) }
}

/// One of the title's bitmaps, 32 bits a word, checked whole.
#[derive(Clone, Copy)]
pub(super) struct Bits(usize);

impl Bits {
    pub(super) fn new(at: usize, bits: u32) -> R<Bits> {
        may_write("stream bitmap", at, bits.div_ceil(32) as usize * 4, 4)?;
        Ok(Bits(at))
    }

    pub(super) fn read(self, i: usize) -> R<bool> {
        Ok(at::<u32>(self.0 + (i >> 5) * 4)? & (1 << (i & 31)) != 0)
    }

    pub(super) fn set(self, i: usize, on: bool) {
        // SAFETY: a word inside the range `new` checked (the callers' indices lie in the table it
        // was made for), changed atomically as the title does.
        let word = unsafe { &*((self.0 + (i >> 5) * 4) as *const AtomicU32) };
        if on {
            word.fetch_or(1 << (i & 31), Ordering::SeqCst);
        } else {
            word.fetch_and(!(1 << (i & 31)), Ordering::SeqCst);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn only_memory_that_may_be_written_is() {
        let mut ours = [0u32; 4];
        let at = ours.as_mut_ptr() as usize;
        assert!(put(at + 4, 7u32));
        assert_eq!(get::<u32>(at + 4), Some(7));
        assert_eq!(copy(at, 8), Some(vec![0, 0, 0, 0, 7, 0, 0, 0]));
        assert_eq!(copy(0x10, 8), None);
        assert!(!put(writable as *const () as usize, 0u8), "code");
        static FIXED: [u8; 64] = [1; 64];
        assert!(!put(FIXED.as_ptr() as usize, 0u8), "read-only data");
        assert!(!put(8, 0u8));
        assert!(holds(at, &[0, 0, 0, 0, 7, 0, 0, 0]) && !holds(at, &[1; 8]) && !holds(8, &[0; 8]));
        assert!(!writable(usize::MAX - 4, 16, true));
    }

    #[test]
    fn a_pattern_holds_only_on_its_own_bytes() {
        let code = [0xE9u8, 1, 2, 3, 4, 0xCC];
        let at = code.as_ptr() as usize;
        assert!(Code { name: "x", rva: 0, bytes: "E9 ?? ?? ?? ?? CC" }.holds(at));
        assert!(!Code { name: "x", rva: 0, bytes: "E9 ?? ?? ?? ?? CD" }.holds(at));
        assert!(!Code { name: "x", rva: 0, bytes: "zz" }.holds(at));
    }
}
