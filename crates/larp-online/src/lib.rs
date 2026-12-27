//! 7th online, the game side: joins the server named by `LARP_ONLINE_SERVER`, teleports the player
//! to the spawn the server sends, keeps the police away, shows the other players' peds, name tags
//! and chat. See `docs/online.md` ("Game client").
//!
//! Nothing here runs unless the engine calls [`install`], which it does only when `LARP_ONLINE=1`
//! and the build is 1.0.2.1. Two threads take part:
//!
//! - the network thread ([`net`]): the UDP socket and the protocol `Client`, publishing what it
//!   knows under a mutex ([`net::Shared`]) and taking orders ([`net::Outgoing`]) from a channel;
//! - the game's script threads: `spawn_spot`'s `PLAYER_PED_ID` detour calls [`on_script_tick`]
//!   on every call of that command, and the first call of each frame (one elected script thread,
//!   never two ticks at once) runs one step of the state machine ([`tick`]), which calls script
//!   commands through `larp_weather`'s guarded [`larp_weather::game::Natives`].
//!
//! The overlay ([`ui`]) is painted by the in-game overlay's pass through a hook the engine
//! registers; keys and typed characters arrive through two more hooks.

#![cfg_attr(not(windows), allow(dead_code))]

pub mod config;
pub mod natives;
pub mod net;
pub mod remotes;
pub mod tick;
pub mod ui;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

pub use config::Config;

/// Milliseconds on a monotonic clock shared by every thread of this crate.
pub fn now_ms() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

struct Runtime {
    machine: tick::Machine,
    game: natives::GameNatives,
    shared: Arc<Mutex<net::Shared>>,
    tx: std::sync::mpsc::Sender<net::Outgoing>,
    out: Vec<net::Outgoing>,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static TICKING: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);
static RUNTIME: Mutex<Option<Runtime>> = Mutex::new(None);
static SHARED: OnceLock<Arc<Mutex<net::Shared>>> = OnceLock::new();
static TX: OnceLock<std::sync::mpsc::Sender<net::Outgoing>> = OnceLock::new();

/// Whether the client is installed and ticking (one relaxed load: the detour's fast path).
#[inline]
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// What the network thread knows, for the overlay.
pub fn shared() -> Option<&'static Arc<Mutex<net::Shared>>> {
    SHARED.get()
}

/// Our own last position, if the tick knows it (a try-lock: the render thread never waits on the
/// tick).
pub fn my_position() -> Option<[f32; 3]> {
    RUNTIME.try_lock().ok().and_then(|g| g.as_ref().and_then(|rt| rt.machine.my_pos))
}

/// Sends an order to the network thread (a chat line, say).
pub fn send(o: net::Outgoing) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(o);
    }
}

/// Starts the client: binds the script commands it uses from `map` (each id's handler address, as
/// `larp_weather::game::scan_natives` gives them), starts the network thread and arms the tick.
/// `player_ped_id` is the address that runs `PLAYER_PED_ID` as it was before the detours (the
/// trampoline), so the tick's own calls of it do not re-enter the detour chain; `0` leaves the
/// scanned handler in place.
///
/// Missing commands are logged; the features that need them are skipped, nothing else stops.
pub fn install(
    cfg: Config,
    mut map: HashMap<u64, usize>,
    player_ped_id: usize,
    script_cams_off: Option<Box<dyn FnMut() + Send>>,
) -> Result<(), String> {
    if ACTIVE.load(Ordering::SeqCst) || RUNTIME.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        return Err("already installed".into());
    }
    if player_ped_id != 0 {
        map.insert(natives::id::PLAYER_PED_ID.hash, player_ped_id);
    }
    let missing = natives::missing(|h| map.contains_key(&h));
    if missing.is_empty() {
        tracing::info!("online: all {} script commands the client uses are bound", natives::ALL.len());
    } else {
        tracing::warn!("online: script commands not found ({}): {}", missing.len(), missing.join(", "));
    }
    for essential in [&natives::id::PLAYER_PED_ID, &natives::id::GET_FRAME_COUNT, &natives::id::GET_ENTITY_COORDS] {
        if !map.contains_key(&essential.hash) {
            return Err(format!("{} is not bound: the client cannot run", essential.name));
        }
    }
    let mut game = natives::GameNatives::new(larp_weather::game::Natives::new(map));
    if let Some(f) = script_cams_off {
        game.set_script_cams_off(f);
    }
    let (shared, tx) = net::start(&cfg)?;
    let machine = tick::Machine::new(&cfg);
    let _ = SHARED.set(shared.clone());
    let _ = TX.set(tx.clone());
    *RUNTIME.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(Runtime { machine, game, shared, tx, out: Vec::with_capacity(8) });
    ui::reset();
    ACTIVE.store(true, Ordering::SeqCst);
    tracing::info!(
        "online: client armed: server {}, character {:?}, fallback model {:#018x}, {}, remote peds {}",
        cfg.server,
        cfg.name,
        cfg.model,
        if cfg.only_kept {
            format!("an empty world: every script ended but ours and {} kept", cfg.keep.len())
        } else {
            format!("{} script(s) to end every frame (the story's included)", cfg.kill.len())
        },
        if cfg.peds { "on" } else { "off (LARP_ONLINE_PEDS=1 to try)" }
    );
    Ok(())
}

/// Stops the tick for good (after a panic in it); the network thread carries on so the overlay
/// still shows the connection.
pub fn stop(why: &str) {
    if !STOPPED.swap(true, Ordering::SeqCst) {
        ACTIVE.store(false, Ordering::SeqCst);
        tracing::warn!("online: the game tick stopped: {why}");
    }
}

/// One call of `PLAYER_PED_ID` on a game script thread. The first call of each frame (one elected
/// thread) runs a step of the state machine; the others return at once. Never two at a time.
///
/// # Safety
/// Must run on a game script thread, inside a script command handler.
pub unsafe fn on_script_tick() {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    if TICKING.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        return;
    }
    let r = catch_unwind(AssertUnwindSafe(|| {
        let mut guard = RUNTIME.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(rt) = guard.as_mut() {
            let now = now_ms();
            {
                let shared = rt.shared.lock().unwrap_or_else(|e| e.into_inner());
                rt.machine.step(&mut rt.game, now, &shared, &mut rt.out);
            }
            for o in rt.out.drain(..) {
                let _ = rt.tx.send(o);
            }
            if rt.game.faults_spent() {
                drop(guard);
                stop("20 faults in script commands");
            }
        }
    }));
    TICKING.store(false, Ordering::Release);
    if r.is_err() {
        stop("a panic in the tick");
    }
}
