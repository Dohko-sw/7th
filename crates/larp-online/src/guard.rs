//! The game's check of itself: no mod is loaded while it plays online. The engine loads none
//! then (`LARP_ONLINE=1` is a clean launch); this looks at what is in the process all the same,
//! every 15 s, and tells the server, which decides. Its own thread: Windows may make it wait
//! while a library loads.
//!
//! What it says to the server is the file name of a mod, or that there is none. Other programs'
//! libraries (overlays, recorders) are none of its business: they are in this game's log only.
//! It stops an honest player's forgotten mod; a changed game says what it likes, and that is
//! what the server's own checks are for (`online/server/src/guard.rs`).

use std::path::Path;

/// How often the process is looked at. The server waits for two minutes.
#[cfg(windows)]
const EVERY: std::time::Duration = std::time::Duration::from_secs(15);

/// The folders of `bin` the engine loads libraries from.
const OUR_FOLDERS: [&str; 5] = ["d3d12", "dlss", "streamline", "fsr", "xess"];
/// The libraries beside the engine that are its own.
const OUR_FILES: [&str; 13] = [
    "larp_hal.dll",
    "larp_runtime.dll",
    "sdl3.dll",
    "msvcp140.dll",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "dstorage.dll",
    "dstoragecore.dll",
    "dxcompiler.dll",
    "dxil.dll",
    "d3d12sdklayers.dll",
    "winpixeventruntime.dll",
    "gfsdk_aftermath_lib.x64.dll",
];
/// Mod loaders and tools known by name, wherever they are loaded from.
const KNOWN: [&str; 7] = ["vise_", "vise-", "vicehook", "scripthook", "speedhack-", "vehdebug-", "vitals.asi"];

/// Whether the loaded file `path` is a mod, for an engine in the folder `bin`.
pub fn is_mod(path: &Path, bin: &Path) -> bool {
    let lower = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_start_matches(r"\\?\").to_lowercase();
    let (path, bin) = (lower(path), lower(bin));
    let name = path.rsplit('\\').next().unwrap_or("");
    if name.ends_with(".asi") || KNOWN.iter().any(|k| name.starts_with(k)) {
        return true;
    }
    let bin = bin.trim_end_matches('\\');
    if let Some(inside) = path.strip_prefix(bin).and_then(|p| p.strip_prefix('\\')) {
        return match inside.split_once('\\') {
            Some((folder, _)) => !OUR_FOLDERS.contains(&folder),
            None => !(name.ends_with(".exe") || name.starts_with("nvngx_") || OUR_FILES.contains(&name)),
        };
    }
    let mods_beside = bin.rsplit_once('\\').is_some_and(|(root, _)| path.starts_with(&format!("{root}\\mods\\")));
    mods_beside || path.contains(r"\appdata\local\larp\mods\")
}

/// Starts the check; it ends with the game.
#[cfg(windows)]
pub fn start(tx: std::sync::mpsc::Sender<crate::net::Outgoing>) {
    use crate::net::Outgoing;
    use seventh_proto::{REPORT_CLEAN, REPORT_MOD};

    let Some(bin) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) else {
        tracing::warn!("online: the engine's folder is not known: no check of the mods");
        return;
    };
    let spawned = std::thread::Builder::new().name("7th-online-check".into()).spawn(move || {
        let mut said = std::collections::HashSet::new();
        loop {
            let mut report = Outgoing::Report { kind: REPORT_CLEAN, text: String::new() };
            for path in loaded() {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if is_mod(&path, &bin) {
                    if said.insert(path.clone()) {
                        tracing::warn!("online: {} is a mod: not allowed online", path.display());
                    }
                    report = Outgoing::Report { kind: REPORT_MOD, text: name };
                } else if foreign(&path, &bin) && said.insert(path.clone()) {
                    tracing::info!("online: {name} is loaded by another program");
                }
            }
            if tx.send(report).is_err() {
                break;
            }
            std::thread::sleep(EVERY);
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("online: the check of the mods did not start: {e}");
    }
}

/// From neither Windows, nor an installed program, nor us.
#[cfg(windows)]
fn foreign(path: &Path, bin: &Path) -> bool {
    let p = path.to_string_lossy().to_lowercase();
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
    !p.starts_with(&windows) && !p.contains(r"\program files") && !path.starts_with(bin)
}

/// The files of the modules loaded in this process.
#[cfg(windows)]
fn loaded() -> Vec<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut modules: Vec<HMODULE> = vec![std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    let bytes = (modules.len() * size_of::<HMODULE>()) as u32;
    // SAFETY: our own buffer and its length in bytes; the pseudo handle needs no closing.
    if unsafe { K32EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), bytes, &mut needed) } == 0 {
        return Vec::new();
    }
    modules.truncate(needed as usize / size_of::<HMODULE>());
    modules
        .into_iter()
        .filter_map(|m| {
            let mut name = [0u16; 1024];
            // SAFETY: our own buffer and its length; a module gone meanwhile gives 0.
            let n = unsafe { GetModuleFileNameW(m, name.as_mut_ptr(), name.len() as u32) } as usize;
            (n > 0).then(|| std::ffi::OsString::from_wide(&name[..n]).into())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(path: &str) -> bool {
        is_mod(Path::new(path), Path::new(r"C:\Game\7th\bin"))
    }

    #[test]
    fn what_the_engine_loads_itself_is_no_mod() {
        for p in [
            r"C:\Game\7th\bin\7th.exe",
            r"C:\Game\7th\bin\SDL3.dll",
            r"C:\Game\7th\bin\7th-natif.exe",
            r"C:\Game\7th\bin\larp_hal.dll",
            r"C:\Game\7th\bin\larp_runtime.dll",
            r"\\?\C:\Game\7th\bin\D3D12\D3D12Core.dll",
            r"C:\Game\7th\bin\streamline\sl.interposer.dll",
            r"C:\Game\7th\bin\nvngx_dlss.dll",
            r"C:\GAME\7TH\BIN\vcruntime140.dll",
        ] {
            assert!(!found(p), "{p}");
        }
    }

    #[test]
    fn windows_drivers_overlays_and_recorders_are_no_mods() {
        for p in [
            r"C:\Windows\System32\XINPUT1_4.dll",
            r"C:\Windows\System32\DriverStore\FileRepository\nv\nvwgf2umx.dll",
            r"C:\Program Files (x86)\Steam\gameoverlayrenderer64.dll",
            r"C:\Users\Ana\AppData\Local\Medal\recorder\hook.dll",
            r"D:\game\bink2w64.dll",
        ] {
            assert!(!found(p), "{p}");
        }
    }

    #[test]
    fn mods_are_found_wherever_they_come_from() {
        for p in [
            r"C:\Game\7th\bin\xinput1_4.dll",
            r"C:\Game\7th\bin\vise_core.dll",
            r"C:\Game\7th\bin\dxgi.dll",
            r"C:\Game\7th\bin\plugins\vise-menu.asi",
            r"C:\Game\7th\bin\mods\anything.dll",
            r"C:\Game\7th\mods\VItals.asi",
            r"C:\Game\7th\mods\menu.dll",
            r"C:\Users\Ana\AppData\Local\larp\mods\menu.dll",
            r"D:\elsewhere\trainer.ASI",
            r"C:\Game\7th\mods\larp_runtime.dll",
            r"C:\Program Files\Cheat Engine\speedhack-x86_64.dll",
        ] {
            assert!(found(p), "{p}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn this_process_lists_its_modules_and_has_no_mod() {
        let all = loaded();
        assert!(all.iter().any(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("kernel32.dll"))), "{all:?}");
        assert!(!all.iter().any(|p| is_mod(p, Path::new(r"C:\Game\7th\bin"))), "{all:?}");
    }
}
