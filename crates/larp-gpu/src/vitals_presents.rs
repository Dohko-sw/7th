//! The native swap chain's Presents, watched for the VItals benchmark.
//!
//! VItals attaches our frame facts ([`crate::vitals`]) to a Present of its own
//! only when the record's `begin` lies within 2 ms of that Present's begin,
//! and it times the Presents of the native DXGI swap chain through the method
//! table every DXGI swap chain shares. Behind Streamline's proxy, DLSS Frame
//! Generation presents that native chain from its own pacer, at its own
//! times: a record timed at our call on the proxy matches by chance. So where
//! the VItals mod is loaded (or `LARP_VITALS_PRESENTS=1`), this module puts
//! its own entries in the same two slots of that table, `Present` and
//! `Present1`, and hands every successful Present of the native chain, with
//! its `begin` and `end`, to [`crate::vitals::native_present`]. The entries
//! call what was there before, so the VItals hook and ours wrap each other
//! whichever was first. Nothing is patched unless asked for, and never twice.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dxgi::{
    DXGI_PRESENT, DXGI_PRESENT_PARAMETERS, DXGI_PRESENT_TEST, IDXGISwapChain, IDXGISwapChain1, IDXGISwapChain1_Vtbl,
    IDXGISwapChain3,
};
use windows::core::{GUID, HRESULT, IUnknown, Interface};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

type PresentFn = unsafe extern "system" fn(*mut c_void, u32, DXGI_PRESENT) -> HRESULT;
type Present1Fn = unsafe extern "system" fn(*mut c_void, u32, DXGI_PRESENT, *const DXGI_PRESENT_PARAMETERS) -> HRESULT;

static INSTALLED: AtomicBool = AtomicBool::new(false);
static ORIGINAL_PRESENT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PRESENT1: AtomicUsize = AtomicUsize::new(0);
/// The window presented to; a Present on an unknown chain is ours if its
/// output window is this one.
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// Swap chains whose Presents count (the native chain, and whatever other
/// interface pointer presents to our window).
static WATCHED: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
/// Swap chains that present elsewhere (an overlay's, a probe's).
static REJECTED: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

/// What the entries saw, by [`outcome`]: Presents of our chain that were
/// timed, Presents of another chain, nested calls (one entry reached through
/// the other), and calls that failed or only tested (`DXGI_PRESENT_TEST`).
static SEEN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
const OUTCOMES: [&str; 4] = ["ours", "other chain", "nested", "untimed"];
/// Presents still to be described one by one in the log once frame
/// generation shows two images per frame, so what VItals pairs up can be
/// told apart from what reaches these entries.
static TRACE_LEFT: AtomicU32 = AtomicU32::new(TRACED);
const TRACED: u32 = 24;
static LAST_BEGIN: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// `Present` may call `Present1` inside itself: only the outer call counts.
    static IN_PRESENT: Cell<bool> = const { Cell::new(false) };
}

/// Streamline's proxies answer this interface id with the native interface
/// they wrap (Streamline programming guide, "Getting the native interface").
const NATIVE_INTERFACE: GUID = GUID::from_u128(0xADEC44E2_61F0_45C3_AD9F_1B37379284FF);

/// Whether to watch: the ring is open, and either `LARP_VITALS_PRESENTS` says
/// so or the VItals mod is loaded in this process.
pub(crate) fn wanted(env: Option<&str>, vitals_loaded: impl FnOnce() -> bool) -> bool {
    match env.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "false" | "no") => false,
        Some("1" | "on" | "true" | "yes") => true,
        _ => vitals_loaded(),
    }
}

/// The file name of the module holding `address`, for the log.
fn module_of(address: usize) -> String {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
        GetModuleHandleExW,
    };
    let mut module = std::ptr::null_mut();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: a lookup by address; the handle's count is left unchanged.
    if unsafe { GetModuleHandleExW(flags, address as *const u16, &mut module) } == 0 {
        return format!("{address:#x} (no module)");
    }
    let mut path = [0u16; 260];
    // SAFETY: the buffer is as long as said.
    let n = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
    let path = String::from_utf16_lossy(&path[..n.min(path.len())]);
    format!("{address:#x} ({})", path.rsplit(['\\', '/']).next().unwrap_or(&path))
}

/// What the entries saw so far, as [`SEEN`] counts them.
pub(crate) fn seen() -> [u64; 4] {
    std::array::from_fn(|i| SEEN[i].load(Relaxed))
}

/// Which of [`SEEN`] a call falls under.
pub(crate) fn outcome(nested: bool, counted: bool, ours: bool) -> usize {
    match (nested, counted, ours) {
        (true, _, _) => 2,
        (false, false, _) => 3,
        (false, true, true) => 0,
        (false, true, false) => 1,
    }
}

fn module_loaded(name: &str) -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: a NUL-terminated wide string; the handle is not kept.
    !unsafe { GetModuleHandleW(wide.as_ptr()) }.is_null()
}

/// Called once the swap chain presenting to `hwnd` is made. `swap_chain` may
/// be Streamline's proxy; the native chain under it is the one watched.
pub(crate) fn watch(swap_chain: &IDXGISwapChain3, hwnd: HWND) {
    if !crate::vitals::on() {
        return;
    }
    if !wanted(std::env::var("LARP_VITALS_PRESENTS").ok().as_deref(), || module_loaded("VItals.asi")) {
        return;
    }
    WINDOW.store(hwnd.0 as usize, Release);
    let proxied = crate::slfg::live();
    let Some(native) = native_chain(swap_chain, proxied) else {
        tracing::warn!("vitals: the native swap chain was not found under Streamline's proxy; frame facts stay timed at our own Present");
        return;
    };
    let raw = native.as_raw();
    if !WATCHED.iter().any(|w| w.load(Relaxed) == raw as usize) {
        // The newest chain takes the first slot; an older pointer may still present once more.
        WATCHED[1].store(WATCHED[0].load(Relaxed), Relaxed);
        WATCHED[0].store(raw as usize, Release);
    }
    if INSTALLED.swap(true, AcqRel) {
        return;
    }
    // SAFETY: a live swap chain of DXGI's own (checked below to carry the
    // `IDXGISwapChain1` methods in the one table).
    match unsafe { install(&native) } {
        Ok(table) => {
            crate::vitals::presents_watched();
            tracing::info!(
                table = format_args!("{table:#x}"),
                proxied,
                present_was = module_of(ORIGINAL_PRESENT.load(Relaxed)),
                present1_was = module_of(ORIGINAL_PRESENT1.load(Relaxed)),
                "vitals: the native swap chain's Presents are watched for the VItals benchmark (its facts follow frame generation's presents)"
            );
        }
        Err(why) => {
            tracing::warn!(why, "vitals: the native swap chain's Presents are not watched; frame facts stay timed at our own Present");
        }
    }
}

/// The DXGI swap chain under `swap_chain`: itself unless it is Streamline's
/// proxy, then the native interface the proxy answers for.
fn native_chain(swap_chain: &IDXGISwapChain3, proxied: bool) -> Option<IUnknown> {
    if !proxied {
        return swap_chain.cast::<IUnknown>().ok();
    }
    let mut out: *mut c_void = std::ptr::null_mut();
    // SAFETY: QueryInterface with an interface id Streamline documents; a
    // non-null answer is an owned reference.
    if unsafe { swap_chain.query(&NATIVE_INTERFACE, &mut out) }.is_ok() && !out.is_null() {
        // SAFETY: owned, as any QueryInterface answer.
        return Some(unsafe { IUnknown::from_raw(out) });
    }
    crate::slfg::native_interface(swap_chain.as_raw()).map(|raw| {
        // SAFETY: Streamline's `slGetNativeInterface` answer; the proxy keeps
        // the native chain alive, and we add our own reference to be safe.
        unsafe { IUnknown::from_raw_borrowed(&raw) }.cloned()
    })?
}

/// Puts our entries in the chain's method table. Returns the table's address.
unsafe fn install(native: &IUnknown) -> Result<usize, &'static str> {
    let Ok(chain) = native.cast::<IDXGISwapChain1>() else {
        return Err("the native swap chain has no IDXGISwapChain1");
    };
    if chain.as_raw() != native.as_raw() {
        return Err("the native swap chain's IDXGISwapChain1 is another object");
    }
    // SAFETY: a COM object's first word is its method table.
    let table = unsafe { *(chain.as_raw() as *const *mut IDXGISwapChain1_Vtbl) };
    if table.is_null() {
        return Err("the native swap chain has no method table");
    }
    let size = size_of::<IDXGISwapChain1_Vtbl>();
    let mut old = 0;
    // SAFETY: the table is read-only memory of DXGI's; made writable for the two swaps.
    if unsafe { VirtualProtect(table.cast(), size, PAGE_READWRITE, &mut old) } == 0 {
        return Err("the method table cannot be made writable");
    }
    // SAFETY: entries of the live table, swapped one at a time against what
    // was read a moment before, so another hook placed meanwhile is kept.
    let placed = unsafe {
        let present = &*std::ptr::addr_of!((*table).base__.Present).cast::<AtomicUsize>();
        let present1 = &*std::ptr::addr_of!((*table).Present1).cast::<AtomicUsize>();
        swap_entry(present, &ORIGINAL_PRESENT, present_hook as PresentFn as usize)
            && swap_entry(present1, &ORIGINAL_PRESENT1, present1_hook as Present1Fn as usize)
    };
    // SAFETY: restoring the protection read above.
    unsafe { VirtualProtect(table.cast(), size, old, &mut old) };
    if !placed {
        return Err("the method table changed while being written");
    }
    Ok(table as usize)
}

fn swap_entry(slot: &AtomicUsize, original: &AtomicUsize, hook: usize) -> bool {
    for _ in 0..4 {
        let was = slot.load(Acquire);
        if was == hook {
            return true;
        }
        original.store(was, Release);
        if slot.compare_exchange(was, hook, AcqRel, Acquire).is_ok() {
            return true;
        }
    }
    false
}

/// Whether `this` presents to our window.
fn watched(this: *mut c_void) -> bool {
    let raw = this as usize;
    if raw == 0 {
        return false;
    }
    if WATCHED.iter().any(|w| w.load(Relaxed) == raw) {
        return true;
    }
    if REJECTED.iter().any(|r| r.load(Relaxed) == raw) {
        return false;
    }
    // SAFETY: `this` is the swap chain DXGI called us for, live for the call.
    let ours = unsafe { IDXGISwapChain::from_raw_borrowed(&this) }
        .and_then(|chain| unsafe { chain.GetDesc() }.ok())
        .is_some_and(|desc| desc.OutputWindow.0 as usize == WINDOW.load(Relaxed));
    let remember = if ours { &WATCHED[..] } else { &REJECTED[..] };
    for slot in remember {
        if slot.compare_exchange(0, raw, AcqRel, Relaxed).is_ok() {
            break;
        }
    }
    ours
}

/// Times the outer call; a Present that succeeded on our window is reported.
fn timed(this: *mut c_void, slot: &'static str, sync: u32, flags: DXGI_PRESENT, call: impl FnOnce() -> HRESULT) -> HRESULT {
    let nested = IN_PRESENT.with(|in_present| in_present.replace(true));
    let begin = vitals_host::now();
    let hr = call();
    let end = vitals_host::now();
    if !nested {
        IN_PRESENT.with(|in_present| in_present.set(false));
    }
    let counted = counts(hr, flags);
    let ours = !nested && counted && watched(this);
    let which = outcome(nested, counted, ours);
    SEEN[which].fetch_add(1, Relaxed);
    if ours {
        crate::vitals::native_present(begin, end);
    }
    trace(which, this, slot, sync, flags, hr, begin, end);
    hr
}

/// Describes one of the first [`TRACED`] calls made while frame generation
/// shows two images per frame.
#[allow(clippy::too_many_arguments)]
fn trace(which: usize, this: *mut c_void, slot: &'static str, sync: u32, flags: DXGI_PRESENT, hr: HRESULT, begin: u64, end: u64) {
    let previous = LAST_BEGIN.swap(begin, Relaxed);
    if crate::slfg::shown_per_frame() < 2 {
        return;
    }
    let left = TRACE_LEFT.load(Relaxed);
    if left == 0 || TRACE_LEFT.compare_exchange(left, left - 1, Relaxed, Relaxed).is_err() {
        return;
    }
    let us = |ticks: u64| ticks.saturating_mul(1_000_000) / vitals_host::frequency().max(1);
    tracing::info!(
        n = TRACED - left + 1,
        slot,
        this = format_args!("{:#x}", this as usize),
        sync,
        flags = flags.0,
        hr = format_args!("{:#x}", hr.0),
        thread = ?std::thread::current().id(),
        outcome = OUTCOMES[which],
        since_previous_us = if previous == 0 { 0 } else { us(begin.saturating_sub(previous)) },
        call_us = us(end.saturating_sub(begin)),
        "vitals: a native Present seen under frame generation"
    );
}

/// As VItals counts: a plain success that was not a `DXGI_PRESENT_TEST`.
pub(crate) fn counts(hr: HRESULT, flags: DXGI_PRESENT) -> bool {
    hr.0 == 0 && flags.0 & DXGI_PRESENT_TEST.0 == 0
}

unsafe extern "system" fn present_hook(this: *mut c_void, sync_interval: u32, flags: DXGI_PRESENT) -> HRESULT {
    // SAFETY: the entry that was in the table, of this slot's type.
    let original: PresentFn = unsafe { std::mem::transmute(ORIGINAL_PRESENT.load(Acquire)) };
    timed(this, "Present", sync_interval, flags, || unsafe { original(this, sync_interval, flags) })
}

unsafe extern "system" fn present1_hook(
    this: *mut c_void,
    sync_interval: u32,
    flags: DXGI_PRESENT,
    parameters: *const DXGI_PRESENT_PARAMETERS,
) -> HRESULT {
    // SAFETY: the entry that was in the table, of this slot's type.
    let original: Present1Fn = unsafe { std::mem::transmute(ORIGINAL_PRESENT1.load(Acquire)) };
    timed(this, "Present1", sync_interval, flags, || unsafe { original(this, sync_interval, flags, parameters) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `DXGI_STATUS_OCCLUDED`: a success that is not `S_OK`.
    const OCCLUDED: HRESULT = HRESULT(0x087A_0001);

    #[test]
    fn the_watch_is_wanted_with_the_vitals_mod_unless_the_variable_says() {
        assert!(wanted(None, || true));
        assert!(!wanted(None, || false));
        assert!(wanted(Some("1"), || false));
        assert!(wanted(Some(" on "), || false));
        assert!(!wanted(Some("0"), || true));
        assert!(!wanted(Some("off"), || true));
        assert!(wanted(Some("maybe"), || true));
    }

    #[test]
    fn a_present_counts_as_vitals_counts_it() {
        assert!(counts(HRESULT(0), DXGI_PRESENT(0)));
        assert!(counts(HRESULT(0), DXGI_PRESENT(0x200)));
        assert!(!counts(HRESULT(0), DXGI_PRESENT_TEST));
        assert!(!counts(OCCLUDED, DXGI_PRESENT(0)));
        assert!(!counts(HRESULT(-1), DXGI_PRESENT(0)));
    }

    #[test]
    fn an_entry_is_swapped_once_and_keeps_what_was_there() {
        let slot = AtomicUsize::new(0x1000);
        let original = AtomicUsize::new(0);
        assert!(swap_entry(&slot, &original, 0x2000));
        assert_eq!((slot.load(Relaxed), original.load(Relaxed)), (0x2000, 0x1000));
        // Asked again: already ours, and the original is kept.
        assert!(swap_entry(&slot, &original, 0x2000));
        assert_eq!(original.load(Relaxed), 0x1000);
    }

    #[test]
    fn only_the_outer_present_of_a_thread_is_timed() {
        // Pending records are counted through the ring only when it is open;
        // here the nesting itself is checked.
        let outer = timed(std::ptr::null_mut(), "Present", 0, DXGI_PRESENT(0), || {
            assert!(IN_PRESENT.with(|c| c.get()));
            let inner = timed(std::ptr::null_mut(), "Present1", 0, DXGI_PRESENT(0), || HRESULT(0));
            // The inner call left the flag for the outer one.
            assert!(IN_PRESENT.with(|c| c.get()));
            inner
        });
        assert_eq!(outer, HRESULT(0));
        assert!(!IN_PRESENT.with(|c| c.get()));
    }

    #[test]
    fn every_call_falls_under_one_outcome() {
        assert_eq!(OUTCOMES[outcome(false, true, true)], "ours");
        assert_eq!(OUTCOMES[outcome(false, true, false)], "other chain");
        assert_eq!(OUTCOMES[outcome(true, true, true)], "nested");
        assert_eq!(OUTCOMES[outcome(true, false, false)], "nested");
        assert_eq!(OUTCOMES[outcome(false, false, true)], "untimed");
        // A null chain is nobody's: an outer call on it is another chain's, the inner one nested.
        let before = seen();
        let _ = timed(std::ptr::null_mut(), "Present", 0, DXGI_PRESENT(0), || {
            timed(std::ptr::null_mut(), "Present1", 0, DXGI_PRESENT(0), || HRESULT(0))
        });
        let after = seen();
        assert!(after[1] >= before[1] + 1, "{before:?} {after:?}");
        assert!(after[2] >= before[2] + 1, "{before:?} {after:?}");
    }
}
