//! One launcher window at a time. The first process holds a named mutex for
//! as long as it runs; a second one finds the mutex taken, brings the first
//! window forward and quits before drawing anything. The `--play` child
//! never takes the slot: it has no window.
use anyhow::Result;

/// The slot's name: per session (`Local\`), so two Windows users on one
/// machine each get their own launcher.
#[cfg(windows)]
#[cfg(not(debug_assertions))]
const SLOT: windows::core::PCWSTR = windows::core::w!("Local\\SeventhLauncherGuiV1");
/// A build under test opens beside the installed launcher.
#[cfg(debug_assertions)]
const SLOT: windows::core::PCWSTR = windows::core::w!("Local\\SeventhLauncherGuiDebug");
/// The window's title, the one `app::run` sets, so the second process can
/// find the first one's window without knowing its class name.
pub const WINDOW_TITLE: &str = "7th";

/// Held by the running launcher; dropping it frees the slot.
pub struct Slot {
    #[cfg(windows)]
    _handle: std::os::windows::io::OwnedHandle,
}

/// A launcher started by the one it replaces (an update) waits for it to
/// close, else it would find the slot taken and bring the old one forward.
pub fn wait_for_replaced() {
    const VAR: &str = "LMB_GUI_RESTART_PID";
    let pid = std::env::var(VAR).ok().and_then(|v| v.parse::<u32>().ok());
    // SAFETY: called first thing in `main`, before any other thread exists.
    // The game started later must not inherit the variable.
    unsafe { std::env::remove_var(VAR) };
    #[cfg(windows)]
    if let Some(pid) = pid.filter(|&pid| pid != std::process::id()) {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
        // SAFETY: the handle OpenProcess returns is owned here, waited on, then closed on drop.
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                let _owned = OwnedHandle::from_raw_handle(handle.0);
                WaitForSingleObject(handle, 30_000);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = pid;
}

/// `Ok(Some)` when this process is the launcher; `Ok(None)` when another
/// window already is, in which case that window has been brought forward.
pub fn claim() -> Result<Option<Slot>> {
    #[cfg(windows)]
    {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows::Win32::System::Threading::CreateMutexW;
        // SAFETY: CreateMutexW takes no pointers of ours besides the static
        // name; the handle it returns is owned here and closed on drop.
        let (handle, taken) = unsafe {
            let handle = CreateMutexW(None, false, SLOT)?;
            let taken = GetLastError() == ERROR_ALREADY_EXISTS;
            (OwnedHandle::from_raw_handle(handle.0), taken)
        };
        if taken {
            focus_existing();
            return Ok(None);
        }
        Ok(Some(Slot { _handle: handle }))
    }
    #[cfg(not(windows))]
    {
        Ok(Some(Slot {}))
    }
}

/// Brings the first launcher's window forward: it may still be creating its
/// window when the second process starts, hence the short retry.
#[cfg(windows)]
fn focus_existing() {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    use windows::core::HSTRING;
    let title = HSTRING::from(WINDOW_TITLE);
    for _ in 0..40 {
        // SAFETY: plain user32 calls on a window handle we only read.
        unsafe {
            if let Ok(hwnd) = FindWindowW(None, &title) {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}
