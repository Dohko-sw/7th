//! Once a minute, where the process's CPU time went: its user and kernel
//! time since the last line, and the threads that used the most of it
//! (`cpu_minute_summary`, target `cpu_telemetry`), so a long session says
//! which thread burns a core, by the name the thread was given. The
//! layer's threads are named (`larp-...`); the title's are not, and come
//! as `tid<n>`.
//!
//! `LARP_CPU_TELEMETRY=0` turns the line off. The census runs on a thread
//! of its own, started for it, so the frame that claims the minute pays a
//! thread start and nothing else.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

/// The threads shown by name on one line.
const TOP: usize = 12;

struct Census {
    at: Instant,
    /// user + kernel 100 ns units, by thread.
    threads: HashMap<u32, u64>,
    /// The process's user and kernel 100 ns units.
    process: [u64; 2],
}

static LAST: Mutex<Option<Census>> = Mutex::new(None);

pub(crate) fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        !matches!(
            larp_core::switch::word_in(
                "LARP_CPU_TELEMETRY",
                std::env::var_os("LARP_CPU_TELEMETRY").as_deref(),
                &["0", "off", "false", "no", "1", "on", "true", "yes"]
            ),
            Some("0" | "off" | "false" | "no")
        )
    })
}

/// Takes the minute's census on a thread of its own and writes the line,
/// given a census before it.
pub(crate) fn minute() {
    let _ = std::thread::Builder::new().name("larp-cpu-census".into()).spawn(|| {
        let now = take();
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(before) = last.as_ref() {
            say(before, &now);
        }
        *last = Some(now);
    });
}

fn say(before: &Census, now: &Census) {
    let elapsed_ms = now.at.saturating_duration_since(before.at).as_millis() as u64;
    let [user, kernel] = [0, 1].map(|i| now.process[i].saturating_sub(before.process[i]) / 10_000);
    let mut deltas: Vec<(u32, u64)> = now
        .threads
        .iter()
        .map(|(&tid, &total)| (tid, total.saturating_sub(before.threads.get(&tid).copied().unwrap_or(0)) / 10_000))
        .filter(|&(_, ms)| ms > 0)
        .collect();
    deltas.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut named_ms = 0;
    let mut unnamed_ms = 0;
    let mut top = Vec::with_capacity(TOP);
    for &(tid, ms) in &deltas {
        let name = crate::stall::name_of(tid);
        if name.is_empty() { unnamed_ms += ms } else { named_ms += ms }
        if top.len() < TOP {
            top.push((name, tid, ms));
        }
    }
    tracing::info!(target: "cpu_telemetry",
        elapsed_ms,
        process_cores = format_args!("{:.2}", cores(user + kernel, elapsed_ms)),
        user_ms = user,
        kernel_ms = kernel,
        threads = now.threads.len(),
        named_ms,
        unnamed_ms,
        top = top_line(&top),
        "cpu_minute_summary");
}

/// CPU seconds per wall second: 1.00 is one core busy the whole time.
fn cores(cpu_ms: u64, elapsed_ms: u64) -> f64 {
    if elapsed_ms == 0 { 0.0 } else { cpu_ms as f64 / elapsed_ms as f64 }
}

/// `name=ms` pairs, the busiest first, names without spaces and unnamed
/// threads as `tid<n>`.
fn top_line(top: &[(String, u32, u64)]) -> String {
    top.iter()
        .map(|(name, tid, ms)| {
            let shown = if name.is_empty() { format!("tid{tid}") } else { name.replace([' ', '='], "_") };
            format!("{shown}={ms}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn filetime_units(f: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

fn take() -> Census {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetProcessTimes, GetThreadTimes, OpenThread,
        THREAD_QUERY_LIMITED_INFORMATION,
    };
    let at = Instant::now();
    let mut threads = HashMap::new();
    let mut process = [0; 2];
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: plain system calls with live output storage; every handle
    // opened here is closed here.
    unsafe {
        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        if GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) != 0 {
            process = [filetime_units(user), filetime_units(kernel)];
        }
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot != INVALID_HANDLE_VALUE {
            let pid = GetCurrentProcessId();
            let mut entry: THREADENTRY32 = std::mem::zeroed();
            entry.dwSize = size_of::<THREADENTRY32>() as u32;
            let mut more = Thread32First(snapshot, &mut entry) != 0;
            while more {
                if entry.th32OwnerProcessID == pid {
                    let handle = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, entry.th32ThreadID);
                    if !handle.is_null() {
                        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
                        if GetThreadTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) != 0 {
                            threads.insert(entry.th32ThreadID, filetime_units(user) + filetime_units(kernel));
                        }
                        CloseHandle(handle);
                    }
                }
                entry.dwSize = size_of::<THREADENTRY32>() as u32;
                more = Thread32Next(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
    }
    Census { at, threads, process }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_busiest_first_and_unnamed_threads_by_id() {
        let top = vec![
            ("larp-frame-pacer".to_string(), 10, 612),
            (String::new(), 4242, 300),
            ("gameinput: poll".to_string(), 11, 12),
        ];
        assert_eq!(top_line(&top), "larp-frame-pacer=612 tid4242=300 gameinput:_poll=12");
        assert_eq!(top_line(&[]), "");
    }

    #[test]
    fn cores_are_cpu_seconds_per_wall_second() {
        assert_eq!(cores(60_000, 60_000), 1.0);
        assert_eq!(cores(30_000, 60_000), 0.5);
        assert_eq!(cores(5, 0), 0.0);
    }

    #[test]
    fn a_census_of_this_process_sees_this_thread() {
        let before = take();
        let spin_until = Instant::now() + std::time::Duration::from_millis(30);
        let mut x = 0u64;
        while Instant::now() < spin_until {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        }
        std::hint::black_box(x);
        let now = take();
        // SAFETY: plain call.
        let me = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
        assert!(now.threads.contains_key(&me), "this thread is in the census");
        assert!(now.process[0] + now.process[1] >= before.process[0] + before.process[1]);
        assert!(!now.threads.is_empty());
    }
}
