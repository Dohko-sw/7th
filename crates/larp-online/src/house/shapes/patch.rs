//! Puts a jump over code of the title while the game runs: unlike `larp-loader`'s detours, which
//! go in before it does. The other threads are held for the write, and none may be inside the
//! bytes it covers (after FasterMP's `entry_hook.rs`, GPL-3.0, which does not look).

use super::mem::{Code, R};

/// `jmp [rip+0]`, followed by the address.
const FAR: [u8; 6] = [0xFF, 0x25, 0, 0, 0, 0];
const SLOT: usize = 64;

fn far(to: usize) -> [u8; 14] {
    let mut b = [0u8; 14];
    b[..6].copy_from_slice(&FAR);
    b[6..].copy_from_slice(&(to as u64).to_le_bytes());
    b
}

/// A relay to a hook, and the instructions its jump covers with the way back to the title.
pub(super) struct Ready {
    at: usize,
    was: [u8; 5],
    jump: [u8; 5],
    /// Runs the function as it was.
    pub(super) original: usize,
}

/// `site`'s first five bytes are whole instructions that lie anywhere (or a jump or a call of their
/// own, that is not run again: `original` then goes where `past` says). A call stays one.
pub(super) fn prepare(page: usize, n: usize, base: usize, site: &Code, hook: usize, past: Option<usize>) -> R<Ready> {
    if !site.holds(base) {
        return Err(format!("{} is not what build 1.0.2.1 has there", site.name));
    }
    let at = base + site.rva;
    let was: [u8; 5] = super::mem::at(at)?;
    let relay = page + n * SLOT;
    let original = past.unwrap_or(relay + 16);
    let mut code = Vec::with_capacity(SLOT);
    code.extend_from_slice(&far(hook));
    code.resize(16, 0xCC);
    code.extend_from_slice(&was);
    code.extend_from_slice(&far(at + 5));
    // SAFETY: a slot of our own fresh page (`near`), written before anything can run it.
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), relay as *mut u8, code.len()) };
    let to = i32::try_from(relay as i64 - (at + 5) as i64).map_err(|_| "our page is too far from the title".to_owned())?;
    let mut jump = [if was[0] == 0xE8 { 0xE8 } else { 0xE9 }, 0, 0, 0, 0];
    jump[1..].copy_from_slice(&to.to_le_bytes());
    Ok(Ready { at, was, jump, original })
}

#[cfg(windows)]
mod os {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_CONTROL_AMD64, FlushInstructionCache, GetThreadContext};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Memory::*;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT,
        THREAD_SUSPEND_RESUME,
    };

    use super::super::mem::R;
    use super::Ready;

    /// A page of ours a 32-bit jump of the title reaches.
    pub(in super::super) fn near(base: usize, size: usize) -> R<usize> {
        const GRANULE: usize = 0x1_0000;
        let above = (base + size).next_multiple_of(GRANULE);
        for k in 0..1usize << 14 {
            for hint in [base.checked_sub((k + 1) * GRANULE), Some(above + k * GRANULE)].into_iter().flatten() {
                // SAFETY: a fresh allocation at a free address, or null.
                let p = unsafe { VirtualAlloc(hint as *const c_void, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
                if !p.is_null() {
                    return Ok(p as usize);
                }
            }
        }
        Err("no free page near the title".into())
    }

    #[repr(C, align(16))]
    struct Context(CONTEXT);

    /// Every other thread of the process, held.
    fn hold(held: &mut Vec<HANDLE>) -> bool {
        // SAFETY: the system's list of threads, read into our own structure; a handle of each.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snap == INVALID_HANDLE_VALUE {
                return false;
            }
            let (me, us) = (GetCurrentThreadId(), GetCurrentProcessId());
            let mut e: THREADENTRY32 = std::mem::zeroed();
            e.dwSize = size_of::<THREADENTRY32>() as u32;
            let mut more = Thread32First(snap, &mut e);
            // No allocation from the first one held on: it may own the heap's lock.
            while more != 0 && held.len() < held.capacity() {
                if e.th32OwnerProcessID == us && e.th32ThreadID != me {
                    let t = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, 0, e.th32ThreadID);
                    if !t.is_null() {
                        if SuspendThread(t) == u32::MAX {
                            CloseHandle(t);
                        } else {
                            held.push(t);
                        }
                    }
                }
                more = Thread32Next(snap, &mut e);
            }
            CloseHandle(snap);
            more == 0
        }
    }

    /// Whether one of them is about to run the rest of an instruction under a jump.
    fn inside(held: &[HANDLE], ready: &[Ready]) -> bool {
        held.iter().any(|&t| {
            // SAFETY: a held thread's registers, into our own aligned structure.
            let mut c: Context = unsafe { std::mem::zeroed() };
            c.0.ContextFlags = CONTEXT_CONTROL_AMD64;
            let known = unsafe { GetThreadContext(t, &mut c.0) } != 0;
            !known || ready.iter().any(|r| (r.at + 1..r.at + 5).contains(&(c.0.Rip as usize)))
        })
    }

    /// All the jumps, or none.
    pub(in super::super) fn commit(page: usize, ready: &[Ready]) -> R<()> {
        let mut old = 0;
        // SAFETY: our own page, whose code is written.
        unsafe {
            if VirtualProtect(page as *const c_void, 4096, PAGE_EXECUTE_READ, &mut old) == 0 {
                return Err("our page cannot be made runnable".into());
            }
            FlushInstructionCache(GetCurrentProcess(), page as *const c_void, 4096);
        }
        let mut why = "";
        for _ in 0..50 {
            let mut held: Vec<HANDLE> = Vec::with_capacity(4096);
            let all = hold(&mut held);
            let free = all && !inside(&held, ready);
            let mut done = 0;
            if free {
                for r in ready {
                    // SAFETY: five bytes of the title's code, compared by `prepare`, that no thread
                    // is inside of; given their protection back.
                    unsafe {
                        if VirtualProtect(r.at as *const c_void, 5, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                            break;
                        }
                        if std::ptr::read_unaligned(r.at as *const [u8; 5]) == r.was {
                            std::ptr::copy_nonoverlapping(r.jump.as_ptr(), r.at as *mut u8, 5);
                            done += 1;
                        }
                        VirtualProtect(r.at as *const c_void, 5, old, &mut old);
                        FlushInstructionCache(GetCurrentProcess(), r.at as *const c_void, 5);
                    }
                }
                if done != ready.len() {
                    for r in &ready[..done] {
                        // SAFETY: as above, the bytes that were there.
                        unsafe {
                            if VirtualProtect(r.at as *const c_void, 5, PAGE_EXECUTE_READWRITE, &mut old) != 0 {
                                std::ptr::copy_nonoverlapping(r.was.as_ptr(), r.at as *mut u8, 5);
                                VirtualProtect(r.at as *const c_void, 5, old, &mut old);
                                FlushInstructionCache(GetCurrentProcess(), r.at as *const c_void, 5);
                            }
                        }
                    }
                }
            }
            for &t in &held {
                // SAFETY: the threads held above, each let go once.
                unsafe {
                    ResumeThread(t);
                    CloseHandle(t);
                }
            }
            if free {
                return if done == ready.len() { Ok(()) } else { Err("the title's code could not be changed".into()) };
            }
            why = if all { "a thread is always inside the title's place function" } else { "the threads could not be listed" };
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Err(why.into())
    }
}

#[cfg(windows)]
pub(super) use os::{commit, near};

#[cfg(not(windows))]
pub(super) fn near(_base: usize, _size: usize) -> R<usize> {
    Err("only on Windows".into())
}

#[cfg(not(windows))]
pub(super) fn commit(_page: usize, _ready: &[Ready]) -> R<()> {
    Err("only on Windows".into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows_sys::Win32::System::Memory::*;

    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

    extern "win64" fn hooked(a: usize) -> usize {
        // SAFETY: the copy of the stand-in's own start.
        let f: extern "win64" fn(usize) -> usize = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
        f(a) + 1000
    }

    #[test]
    fn a_hook_goes_in_while_others_run_and_the_function_stays_callable() {
        // push rbx; push rbx; push rbx; push rbx; push rbx; add rsp, 40; lea rax, [rcx+1]; ret
        const CODE: [u8; 14] = [0x53, 0x53, 0x53, 0x53, 0x53, 0x48, 0x83, 0xC4, 0x28, 0x48, 0x8D, 0x41, 0x01, 0xC3];
        // SAFETY: a page of the test's own, run as the function its bytes are.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        unsafe { std::ptr::copy_nonoverlapping(CODE.as_ptr(), at as *mut u8, CODE.len()) };
        let f: extern "win64" fn(usize) -> usize = unsafe { std::mem::transmute(at) };
        assert_eq!(f(1), 2);
        let others: Vec<_> = (0..3).map(|_| std::thread::spawn(move || (0..200_000).all(|i| matches!(f(i) - i, 1 | 1001)))).collect();
        let page = near(at, 4096).unwrap();
        let site = Code { name: "stand-in", rva: 0, bytes: "53 53 53 53 53 48" };
        let ready = prepare(page, 0, at, &site, hooked as *const () as usize, None).unwrap();
        ORIGINAL.store(ready.original, Ordering::Release);
        commit(page, &[ready]).unwrap();
        assert_eq!(f(1), 1002);
        assert!(others.into_iter().all(|t| t.join().unwrap()));
        assert!(prepare(page, 1, at, &site, 0, None).is_err(), "its bytes are no longer the title's");
    }

    static CALLED: AtomicUsize = AtomicUsize::new(0);

    extern "win64" fn instead(a: usize) -> usize {
        // SAFETY: the stand-in's own second function.
        let f: extern "win64" fn(usize) -> usize = unsafe { std::mem::transmute(CALLED.load(Ordering::Acquire)) };
        f(a) * 10
    }

    #[test]
    fn a_call_comes_to_us_and_goes_back_to_what_follows_it() {
        // sub rsp, 40; call +8; add rax, 1; add rsp, 40; ret; then: lea rax, [rcx+2]; ret
        const CODE: [u8; 23] = [
            0x48, 0x83, 0xEC, 0x28, 0xE8, 0x09, 0, 0, 0, 0x48, 0x83, 0xC0, 0x01, 0x48, 0x83, 0xC4, 0x28, 0xC3, 0x48, 0x8D, 0x41, 0x02,
            0xC3,
        ];
        // SAFETY: a page of the test's own, run as the function its bytes are.
        let at = unsafe { VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        unsafe { std::ptr::copy_nonoverlapping(CODE.as_ptr(), at as *mut u8, CODE.len()) };
        let f: extern "win64" fn(usize) -> usize = unsafe { std::mem::transmute(at) };
        assert_eq!(f(1), 4);
        let page = near(at, 4096).unwrap();
        let site = Code { name: "stand-in", rva: 4, bytes: "E8 09 00 00 00 48" };
        let ready = prepare(page, 0, at, &site, instead as *const () as usize, Some(at + 18)).unwrap();
        CALLED.store(ready.original, Ordering::Release);
        commit(page, &[ready]).unwrap();
        assert_eq!(f(1), 31);
    }
}
