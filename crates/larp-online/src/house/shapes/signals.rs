//! The traffic lights of every player are at the same point of their cycle. The title gives them
//! one clock of their own, set once a frame from the game's timer, which counts from the start of
//! each game: here it is the server's. (Found by FasterMP, `traffic_lights.rs`, GPL-3.0.)

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::*};
use std::sync::OnceLock;

use super::IMAGE;
use super::mem::{Code, R};
use super::patch;

/// `mov eax, [timer]; mov [lights], eax; ret`, the whole of it.
const SET_CLOCK: Code = Code {
    name: "the clock of the traffic lights",
    rva: 0x220_CBB0,
    bytes: "8B 05 8A 23 9B 08 89 05 B8 85 74 08 C3",
};
const TIMER: usize = 0x220_CBB6 + 0x89B_238A;
const LIGHTS: usize = 0x220_CBBC + 0x874_85B8;

static BASE: AtomicUsize = AtomicUsize::new(0);
static SHARED: AtomicBool = AtomicBool::new(false);
/// The server's clock is ours and this.
static OFFSET: AtomicI64 = AtomicI64::new(0);

fn clock(own: u32) -> u32 {
    if SHARED.load(Acquire) { (crate::now_ms() as i64 + OFFSET.load(Relaxed)) as u32 } else { own }
}

extern "win64" fn on_clock() -> u32 {
    let base = BASE.load(Acquire);
    // SAFETY: the two places the title's own function reads and writes, whose bytes were compared.
    unsafe {
        let now = clock(((base + TIMER) as *const u32).read_volatile());
        ((base + LIGHTS) as *mut u32).write_volatile(now);
        now
    }
}

fn install(base: usize, size: usize) -> R<()> {
    if size < super::DATA_END {
        return Err("the title's image is smaller than build 1.0.2.1's".into());
    }
    let page = patch::near(base, size)?;
    // Ours does the whole of it: nothing goes on after the jump.
    let site = patch::prepare(page, 0, base, &SET_CLOCK, on_clock as *const () as usize, Some(base + SET_CLOCK.rva))?;
    BASE.store(base, Release);
    patch::commit(page, &[site])
}

/// By the server's clock from the next frame (`offset`: from ours to it), or by the game's again.
/// Goes into the title at the first one, once.
pub(crate) fn signals(offset: Option<i64>) {
    static THERE: OnceLock<()> = OnceLock::new();
    if let Some(offset) = offset {
        OFFSET.store(offset, Relaxed);
        THERE.get_or_init(|| {
            let r = IMAGE.get().ok_or_else(|| "the title is not known".to_owned()).and_then(|&(base, size)| install(base, size));
            match &r {
                Ok(()) => tracing::info!("online: the traffic lights go by the server's clock"),
                Err(why) => tracing::warn!("online: the traffic lights go by this game's own clock: {why}"),
            }
        });
    }
    SHARED.store(offset.is_some(), Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_servers_clock_or_the_games() {
        // The places the bytes compared speak of.
        assert_eq!((TIMER, LIGHTS), (0xABB_EF40, 0xA95_5174));
        assert_eq!(clock(1234), 1234);
        OFFSET.store(5_000_000_000, Relaxed);
        SHARED.store(true, Release);
        let at = clock(1234).wrapping_sub(5_000_000_000u64 as u32);
        SHARED.store(false, Release);
        assert!(at < 10_000_000, "{at}");
    }
}
