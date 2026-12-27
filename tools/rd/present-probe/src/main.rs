//! Present probe: how many `Present` calls reach DXGI for each one an
//! application makes, on this machine's driver.
//!
//! Two counting layers go into the method table every DXGI swap chain
//! shares: BOTTOM is placed first, from a throwaway composition chain (as
//! the VItals mod does at load), before any window chain exists; TOP is
//! placed last, after the window chain is made (as the 7th engine does).
//! Anything the driver hooks in between (NvPresent64.dll) sits between the
//! two. The probe then presents a few hundred frames and prints both counts
//! and the first calls each layer saw.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
use std::sync::Mutex;

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

type PresentFn = unsafe extern "system" fn(*mut c_void, u32, DXGI_PRESENT) -> HRESULT;
type Present1Fn = unsafe extern "system" fn(*mut c_void, u32, DXGI_PRESENT, *const DXGI_PRESENT_PARAMETERS) -> HRESULT;

struct Layer {
    name: &'static str,
    original: [AtomicUsize; 2],
    count: [AtomicU64; 2],
}

static BOTTOM: Layer = Layer { name: "bottom", original: [AtomicUsize::new(0), AtomicUsize::new(0)], count: [AtomicU64::new(0), AtomicU64::new(0)] };
static TOP: Layer = Layer { name: "top", original: [AtomicUsize::new(0), AtomicUsize::new(0)], count: [AtomicU64::new(0), AtomicU64::new(0)] };
static EVENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LAST: AtomicU64 = AtomicU64::new(0);
static FREQ: AtomicU64 = AtomicU64::new(1);

fn now() -> u64 {
    let mut t = 0i64;
    unsafe { QueryPerformanceCounter(&mut t).ok() };
    t as u64
}

fn note(layer: &Layer, slot: usize, this: *mut c_void, sync: u32, flags: DXGI_PRESENT, hr: HRESULT, begin: u64, end: u64) {
    layer.count[slot].fetch_add(1, Relaxed);
    let previous = LAST.swap(begin, Relaxed);
    let us = |t: u64| t * 1_000_000 / FREQ.load(Relaxed);
    let mut events = EVENTS.lock().unwrap();
    if events.len() < 48 {
        events.push(format!(
            "{:<6} {:<8} this={:#x} sync={} flags={} hr={:#x} thread={} since_previous_us={} call_us={}",
            layer.name,
            ["Present", "Present1"][slot],
            this as usize,
            sync,
            flags.0,
            hr.0,
            unsafe { GetCurrentThreadId() },
            if previous == 0 { 0 } else { us(begin.saturating_sub(previous)) },
            us(end.saturating_sub(begin))
        ));
    }
}

macro_rules! hooks {
    ($layer:ident, $p:ident, $p1:ident) => {
        unsafe extern "system" fn $p(this: *mut c_void, sync: u32, flags: DXGI_PRESENT) -> HRESULT {
            let original: PresentFn = std::mem::transmute($layer.original[0].load(Acquire));
            let begin = now();
            let hr = original(this, sync, flags);
            note(&$layer, 0, this, sync, flags, hr, begin, now());
            hr
        }
        unsafe extern "system" fn $p1(this: *mut c_void, sync: u32, flags: DXGI_PRESENT, parameters: *const DXGI_PRESENT_PARAMETERS) -> HRESULT {
            let original: Present1Fn = std::mem::transmute($layer.original[1].load(Acquire));
            let begin = now();
            let hr = original(this, sync, flags, parameters);
            note(&$layer, 1, this, sync, flags, hr, begin, now());
            hr
        }
    };
}
hooks!(BOTTOM, bottom_present, bottom_present1);
hooks!(TOP, top_present, top_present1);

fn module_of(address: usize) -> String {
    let mut module = HMODULE::default();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    if unsafe { GetModuleHandleExW(flags, PCWSTR(address as *const u16), &mut module) }.is_err() {
        return format!("{address:#x} (no module)");
    }
    let mut path = [0u16; 260];
    let n = unsafe { GetModuleFileNameW(Some(module), &mut path) } as usize;
    let path = String::from_utf16_lossy(&path[..n.min(260)]);
    format!("{address:#x} ({})", path.rsplit(['\\', '/']).next().unwrap_or(&path))
}

/// `NV_SET_SLEEP_MODE_PARAMS_V1` and `NV_LATENCY_MARKER_PARAMS_V1`, as the
/// engine's `reflex.rs` lays them out.
#[repr(C)]
struct SleepMode {
    version: u32,
    low_latency: u8,
    boost: u8,
    minimum_interval_us: u32,
    use_markers: u8,
    use_min_queue_time: u8,
    reserved: [u8; 30],
}
#[repr(C)]
struct Marker {
    version: u32,
    frame: u64,
    kind: u32,
    reserved0: u64,
    reserved: [u8; 56],
}
type SetSleepModeFn = unsafe extern "C" fn(*mut c_void, *mut SleepMode) -> i32;
type SleepFn = unsafe extern "C" fn(*mut c_void) -> i32;
type SetMarkerFn = unsafe extern "C" fn(*mut c_void, *mut Marker) -> i32;

struct Reflex {
    sleep: SleepFn,
    marker: SetMarkerFn,
    frame: u64,
}

/// Turns Reflex (low latency + boost) on for `device` through NvAPI, as the
/// engine does; returns the per-frame calls.
unsafe fn reflex_on(device: *mut c_void) -> Option<Reflex> {
    let nvapi = LoadLibraryW(w!("nvapi64.dll")).ok()?;
    let query: unsafe extern "C" fn(u32) -> *mut c_void = std::mem::transmute(GetProcAddress(nvapi, s!("nvapi_QueryInterface"))?);
    let get = |id: u32| {
        let p = query(id);
        (!p.is_null()).then_some(p)
    };
    let initialize: unsafe extern "C" fn() -> i32 = std::mem::transmute(get(0x0150_E828)?);
    println!("NvAPI_Initialize: {}", initialize());
    let set: SetSleepModeFn = std::mem::transmute(get(0xAC1C_A9E0)?);
    let mut mode = SleepMode {
        version: std::mem::size_of::<SleepMode>() as u32 | (1 << 16),
        low_latency: 1,
        boost: 1,
        minimum_interval_us: 0,
        use_markers: 1,
        use_min_queue_time: 0,
        reserved: [0; 30],
    };
    println!("NvAPI_D3D_SetSleepMode(low latency, boost): {}", set(device, &mut mode));
    Some(Reflex {
        sleep: std::mem::transmute(get(0x852C_D1D2)?),
        marker: std::mem::transmute(get(0xD998_4C05)?),
        frame: 0,
    })
}

impl Reflex {
    unsafe fn mark(&self, device: *mut c_void, kind: u32) {
        let mut m = Marker { version: std::mem::size_of::<Marker>() as u32 | (1 << 16), frame: self.frame, kind, reserved0: 0, reserved: [0; 56] };
        (self.marker)(device, &mut m);
    }
}

/// `--drs`: lists the driver profile settings the driver applies to this
/// executable's name (NvAPI DRS), with the DLSS 4 flip-metering setting
/// `0xF3148C42` read on that profile and on the base profile.
const UNICODE_LEN: usize = 2048;
#[repr(C)]
struct DrsProfile {
    version: u32,
    name: [u16; UNICODE_LEN],
    gpu_support: u32,
    is_predefined: u32,
    num_apps: u32,
    num_settings: u32,
}
#[repr(C)]
struct DrsApplication {
    version: u32,
    is_predefined: u32,
    app_name: [u16; UNICODE_LEN],
    friendly_name: [u16; UNICODE_LEN],
    launcher: [u16; UNICODE_LEN],
}
#[repr(C)]
struct DrsSetting {
    version: u32,
    name: [u16; UNICODE_LEN],
    id: u32,
    kind: u32,
    location: u32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined: [u8; 4100],
    current: [u8; 4100],
}
const FLIP_METERING: u32 = 0xF314_8C42;

fn utf16(s: &[u16]) -> String {
    let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..n])
}

unsafe fn drs_report(exe: &str) -> Option<()> {
    type Session = *mut c_void;
    type Handle = *mut c_void;
    let nvapi = LoadLibraryW(w!("nvapi64.dll")).ok()?;
    let query: unsafe extern "C" fn(u32) -> *mut c_void = std::mem::transmute(GetProcAddress(nvapi, s!("nvapi_QueryInterface"))?);
    let get = |id: u32| {
        let p = query(id);
        (!p.is_null()).then_some(p)
    };
    let initialize: unsafe extern "C" fn() -> i32 = std::mem::transmute(get(0x0150_E828)?);
    initialize();
    let create: unsafe extern "C" fn(*mut Session) -> i32 = std::mem::transmute(get(0x0694_D52E)?);
    let destroy: unsafe extern "C" fn(Session) -> i32 = std::mem::transmute(get(0xDAD9_CFF8)?);
    let load: unsafe extern "C" fn(Session) -> i32 = std::mem::transmute(get(0x375D_BD6B)?);
    let find_app: unsafe extern "C" fn(Session, *const u16, *mut Handle, *mut DrsApplication) -> i32 = std::mem::transmute(get(0xEEE5_66B2)?);
    let base: unsafe extern "C" fn(Session, *mut Handle) -> i32 = std::mem::transmute(get(0xDA84_66A0)?);
    let info: unsafe extern "C" fn(Session, Handle, *mut DrsProfile) -> i32 = std::mem::transmute(get(0x61CD_6FD6)?);
    let get_setting: unsafe extern "C" fn(Session, Handle, u32, *mut DrsSetting) -> i32 = std::mem::transmute(get(0x73BF_8338)?);
    let enum_settings: unsafe extern "C" fn(Session, Handle, u32, *mut u32, *mut DrsSetting) -> i32 = std::mem::transmute(get(0xAE30_39DA)?);
    let mut session: Session = std::ptr::null_mut();
    if create(&mut session) != 0 {
        println!("drs: no session");
        return None;
    }
    println!("drs: load settings {}", load(session));
    let version = |v: u32, size: usize| size as u32 | (v << 16);
    let mut name: Vec<u16> = exe.encode_utf16().chain([0]).collect();
    let mut handles: Vec<(String, Handle)> = Vec::new();
    let mut app: Box<DrsApplication> = Box::new(std::mem::zeroed());
    app.version = version(1, std::mem::size_of::<DrsApplication>());
    let mut profile: Handle = std::ptr::null_mut();
    let found = find_app(session, name.as_mut_ptr(), &mut profile, &mut *app);
    if found == 0 {
        let mut p: Box<DrsProfile> = Box::new(std::mem::zeroed());
        p.version = version(1, std::mem::size_of::<DrsProfile>());
        info(session, profile, &mut *p);
        println!("drs: {exe} belongs to profile {:?} (predefined={}, apps={}, settings={})", utf16(&p.name), p.is_predefined, p.num_apps, p.num_settings);
        handles.push((utf16(&p.name), profile));
    } else {
        println!("drs: {exe} has no application profile (status {found})");
    }
    let mut b: Handle = std::ptr::null_mut();
    if base(session, &mut b) == 0 {
        handles.push(("<base profile>".into(), b));
    }
    for (label, h) in handles {
        let mut count = 128u32;
        let mut settings: Vec<DrsSetting> = (0..count).map(|_| std::mem::zeroed()).collect();
        for s in settings.iter_mut() {
            s.version = version(1, std::mem::size_of::<DrsSetting>());
        }
        let status = enum_settings(session, h, 0, &mut count, settings.as_mut_ptr());
        println!("drs: {label}: {} settings (status {status})", count);
        for s in settings.iter().take(count as usize) {
            let v = u32::from_le_bytes(s.current[..4].try_into().unwrap());
            println!("    {:#010x} {:<48} kind={} current={:#x} predefined={}", s.id, utf16(&s.name), s.kind, v, s.is_current_predefined);
        }
        let mut s: Box<DrsSetting> = Box::new(std::mem::zeroed());
        s.version = version(1, std::mem::size_of::<DrsSetting>());
        let status = get_setting(session, h, FLIP_METERING, &mut *s);
        let v = u32::from_le_bytes(s.current[..4].try_into().unwrap());
        println!("drs: {label}: flip metering {:#x}: status {status} name={:?} current={:#x} predefined={}", FLIP_METERING, utf16(&s.name), v, s.is_current_predefined);
    }
    destroy(session);
    Some(())
}

fn nvpresent_loaded() -> bool {
    unsafe { GetModuleHandleW(w!("NvPresent64.dll")) }.is_ok()
}

/// Puts `layer`'s entries in the chain's table; prints what was there.
unsafe fn install(chain: &IDXGISwapChain1, layer: &Layer, present: PresentFn, present1: Present1Fn) -> usize {
    let table = *(chain.as_raw() as *const *mut IDXGISwapChain1_Vtbl);
    let size = std::mem::size_of::<IDXGISwapChain1_Vtbl>();
    let mut old = PAGE_PROTECTION_FLAGS(0);
    VirtualProtect(table.cast(), size, PAGE_READWRITE, &mut old).expect("table writable");
    let slots = [
        std::ptr::addr_of_mut!((*table).base__.Present).cast::<usize>(),
        std::ptr::addr_of_mut!((*table).Present1).cast::<usize>(),
    ];
    for (i, slot) in slots.into_iter().enumerate() {
        let was = slot.read();
        layer.original[i].store(was, Release);
        println!("  {} {:<8} was {}", layer.name, ["Present", "Present1"][i], module_of(was));
        slot.write(if i == 0 { present as usize } else { present1 as usize });
    }
    let mut ignored = PAGE_PROTECTION_FLAGS(0);
    VirtualProtect(table.cast(), size, old, &mut ignored).ok();
    table as usize
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

fn pump() {
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn main() -> Result<()> {
    unsafe {
        let mut f = 0i64;
        QueryPerformanceFrequency(&mut f).ok();
        FREQ.store(f as u64, Relaxed);
        println!("NvPresent64.dll loaded at start: {}", nvpresent_loaded());
        if std::env::args().any(|a| a == "--drs") {
            let exe = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
            drs_report(&exe);
            return Ok(());
        }

        let factory: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device)?;
        let device = device.unwrap();
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
            ..Default::default()
        })?;
        println!("NvPresent64.dll loaded after the device: {}", nvpresent_loaded());
        let mut reflex = if std::env::args().any(|a| a == "--reflex") { reflex_on(device.as_raw()) } else { None };
        println!("Reflex asked: {}; NvPresent64.dll loaded after it: {}", reflex.is_some(), nvpresent_loaded());

        // The throwaway composition chain, as the VItals mod finds the table.
        let throwaway = factory.CreateSwapChainForComposition(
            &queue,
            &DXGI_SWAP_CHAIN_DESC1 {
                Width: 64,
                Height: 64,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            },
            None,
        )?;
        println!("NvPresent64.dll loaded after the composition chain: {}", nvpresent_loaded());
        println!("bottom layer goes in:");
        let table_a = install(&throwaway, &BOTTOM, bottom_present, bottom_present1);

        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("present-probe");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        });
        // `--borderless`: a popup window covering the primary monitor with
        // a three-buffer waitable chain, as the engine presents in game.
        let borderless = std::env::args().any(|a| a == "--borderless");
        let (w, h) = if borderless {
            (GetSystemMetrics(SM_CXSCREEN) as u32, GetSystemMetrics(SM_CYSCREEN) as u32)
        } else {
            (640, 360)
        };
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("present probe"),
            if borderless { WS_POPUP | WS_VISIBLE } else { WS_OVERLAPPEDWINDOW | WS_VISIBLE },
            if borderless { 0 } else { 100 },
            if borderless { 0 } else { 100 },
            w as i32,
            h as i32,
            None,
            None,
            Some(instance),
            None,
        )?;
        pump();
        println!("window {}x{} borderless={borderless} waitable={}", w, h, borderless && !std::env::args().any(|a| a == "--no-wait"));
        let mut flags = DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32;
        // `--no-wait`: the borderless chain without the waitable object.
        let waitable = borderless && !std::env::args().any(|a| a == "--no-wait");
        if waitable {
            flags |= DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32;
        }
        let chain = factory.CreateSwapChainForHwnd(
            &queue,
            hwnd,
            &DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: if borderless { 3 } else { 2 },
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: flags,
                ..Default::default()
            },
            None,
            None,
        )?;
        if waitable {
            let chain2: IDXGISwapChain2 = chain.cast()?;
            chain2.SetMaximumFrameLatency(1)?;
            let _ = chain2.GetFrameLatencyWaitableObject();
        }
        println!("NvPresent64.dll loaded after the window chain: {}", nvpresent_loaded());
        // One present before the top layer: what hooks on the first Present?
        let hr = chain.Present(0, DXGI_PRESENT_ALLOW_TEARING);
        println!("first Present hr={:#x}; NvPresent64.dll loaded after it: {}", hr.0, nvpresent_loaded());
        println!("top layer goes in:");
        let table_b = install(&chain, &TOP, top_present, top_present1);
        println!("same table for both chains: {}", table_a == table_b);
        EVENTS.lock().unwrap().clear();

        for (phase, (sync, flags)) in [(0u32, DXGI_PRESENT_ALLOW_TEARING), (1, DXGI_PRESENT(0))].into_iter().enumerate() {
            let before = [&TOP, &BOTTOM].map(|l| [l.count[0].load(Relaxed) + l.count[1].load(Relaxed)]);
            for _ in 0..240 {
                pump();
                if let Some(r) = reflex.as_mut() {
                    r.frame += 1;
                    (r.sleep)(device.as_raw());
                    r.mark(device.as_raw(), 0); // SIMULATION_START
                    r.mark(device.as_raw(), 1); // SIMULATION_END
                    r.mark(device.as_raw(), 2); // RENDERSUBMIT_START
                    r.mark(device.as_raw(), 3); // RENDERSUBMIT_END
                    r.mark(device.as_raw(), 4); // PRESENT_START
                }
                let _ = chain.Present(sync, flags);
                if let Some(r) = reflex.as_ref() {
                    r.mark(device.as_raw(), 5); // PRESENT_END
                }
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            println!("NvPresent64.dll loaded after phase {phase}: {}", nvpresent_loaded());
            let after = [&TOP, &BOTTOM].map(|l| [l.count[0].load(Relaxed) + l.count[1].load(Relaxed)]);
            println!(
                "phase {phase} (sync={sync} flags={}): 240 Presents by the app; top saw {} (Present {} / Present1 {}), bottom saw {} (Present {} / Present1 {})",
                flags.0,
                after[0][0] - before[0][0],
                TOP.count[0].load(Relaxed),
                TOP.count[1].load(Relaxed),
                after[1][0] - before[1][0],
                BOTTOM.count[0].load(Relaxed),
                BOTTOM.count[1].load(Relaxed),
            );
        }
        println!("first calls seen (both layers, in order):");
        for line in EVENTS.lock().unwrap().iter() {
            println!("  {line}");
        }
        println!("NvPresent64.dll loaded at the end: {}", nvpresent_loaded());
    }
    Ok(())
}
