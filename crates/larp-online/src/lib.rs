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
//!   on every call of that command (and a second detour on every script's look at whether it must
//!   end, so the tick lives on when the story's scripts are gone), and the first call of each frame (one elected script thread,
//!   never two ticks at once) runs one step of the state machine ([`tick`]), which calls script
//!   commands through `larp_weather`'s guarded [`larp_weather::game::Natives`].
//!
//! What the engine's detours ask from other places (may this script start, may the game pause) is
//! in [`gate`]; the check that no mod is loaded is in [`guard`]; what the game's script commands do
//! not give is in [`engine`] and, for clothes, [`clothes`].
//!
//! Who the player is gets decided in the game: the character menu ([`menu`], painted by
//! [`menu_paint`]) shows a body on a stage ([`stage`]) dressed piece by piece ([`dress`]).
//!
//! In the world, a panel on the left ([`hub`], painted by [`hub_paint`]) has the walks and moods
//! ([`manner`]), the player's group and its invitations.
//!
//! What only makes sense for one player (slow motion, the focus, the choice of a protagonist, the
//! criminal profile) is off online: [`solo`].
//!
//! What the others' bodies do, bone by bone, is in [`pose`]; what they hold, in [`arms`].
//!
//! What the character owns ([`things`]) is read from the game's inventory ([`bag`]), kept by the
//! server and given back; what its menu takes off or puts on follows on the body ([`marks`]).
//!
//! The phone ([`phone`]) is a web page at the bottom right, on its own thread.
//!
//! The overlay ([`ui`]) is painted by the in-game overlay's pass through a hook the engine
//! registers; keys and typed characters arrive through two more hooks.

#![cfg_attr(not(windows), allow(dead_code))]

pub mod admin;
mod admin_paint;
pub mod arms;
mod atlas;
mod atlas_places;
pub mod bag;
pub mod body;
pub mod cars;
mod cash;
pub mod crowd;
pub mod street;
pub mod chest;
pub mod clothes;
pub mod condition;
pub mod config;
pub mod deeds;
pub mod dress;
pub mod engine;
pub mod faces;
pub mod fight;
pub mod film;
mod fittings;
mod finder;
pub mod gate;
pub mod heist;
mod heist_paint;
pub mod race;
pub mod haul;
mod haul_paint;
mod tow;
mod race_paint;
mod rob;
mod rob_paint;
pub mod yas;
pub mod deal;
mod props;
mod stand;
pub mod raid;
mod raid_paint;
pub mod tablet;
pub mod homes;
pub mod house;
mod grasp;
pub mod guard;
pub(crate) mod gunshop;
mod guest;
pub mod hub;
pub mod hub_paint;
pub mod keep;
mod legend;
mod letter;
mod look;
pub mod manner;
pub mod manner_title;
pub mod marks;
pub mod sack;
pub mod wear;
pub mod menu;
pub mod menu_paint;
pub(crate) mod relief;
mod start_paint;
pub mod display;
pub mod showcase;
mod showcase_paint;
pub mod natives;
pub mod net;
pub mod pedals;
pub mod pad;
mod parlour;
pub mod phone;
pub mod rank;
pub mod remotes;
pub mod ride;
pub mod photo;
pub mod pose;
pub mod powers;
mod pictos;
pub mod shape;
mod shield;
pub mod circle;
mod rings;
pub mod sellers;
mod machines;
pub mod shops;
pub mod shops_paint;
pub mod sky;
pub mod solo;
pub mod stage;
pub mod things;
mod theft;
pub mod tick;
mod typist;
pub mod ui;
pub mod walk;
pub mod wallet;
pub mod whereabouts;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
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

/// What Discord shows of the player.
pub fn presence() -> seventh_presence::Now {
    SHARED.get().map_or(seventh_presence::Now::Joining, |s| s.lock().unwrap_or_else(|e| e.into_inner()).presence())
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
/// scanned handler in place. `image` is the game's base address and size.
///
/// Missing commands are logged; the features that need them are skipped, nothing else stops.
pub fn install(
    cfg: Config,
    mut map: HashMap<u64, usize>,
    image: (usize, usize),
    player_ped_id: usize,
    camera: Option<natives::Camera>,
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
    let game = natives::GameNatives::new(
        larp_weather::game::Natives::new(map),
        engine::Title::at(image.0, image.1),
        clothes::Clothes::at(image.0),
        wallet::Wallet::at(image.0),
        bag::Pockets::at(image.0),
        faces::Tailor::at(image.0),
        shape::Shapes::at(image.0),
        manner::Manners::at(image.0),
        solo::Solo::at(image.0),
        crowd::Crowd::at(image.0, image.1),
        pose::title::Bodies::at(image.0),
        camera,
    );
    house::at(image.0, image.1);
    let (shared, tx) = net::start(&cfg)?;
    let machine = tick::Machine::new(&cfg);
    menu::FIRST.store(cfg.character, Ordering::Relaxed);
    gate::set_rule(gate::Rule::of(&cfg));
    solo::person_off(!cfg.person);
    #[cfg(windows)]
    guard::start(tx.clone());
    phone::start(shared.clone(), tx.clone());
    homes::page::start();
    let _ = SHARED.set(shared.clone());
    let _ = TX.set(tx.clone());
    *RUNTIME.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(Runtime { machine, game, shared, tx, out: Vec::with_capacity(8) });
    ui::reset();
    ACTIVE.store(true, Ordering::SeqCst);
    tracing::info!(
        "online: client armed: {}, remote peds {}",
        if cfg.only_kept {
            format!("an empty world: {} scripts kept, no other once it is up", cfg.keep.len())
        } else {
            format!("{} script(s) ended and not started again (the story's included)", cfg.kill.len())
        },
        if cfg.peds { "on" } else { "off (LARP_ONLINE_PEDS=0)" }
    );
    Ok(())
}

/// Tells the server this player leaves, when the game closes: without it the server counts and
/// shows them until its own timeout. Waits a moment for the BYE to go out.
pub fn leave() {
    if let Some(tx) = TX.get() {
        // The thread ends once it said it, and the channel with it.
        for _ in 0..30 {
            if tx.send(net::Outgoing::Bye).is_err() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// Stops the tick for good (after a panic in it); the network thread carries on so the overlay
/// still shows the connection.
pub fn stop(why: &str) {
    if !STOPPED.swap(true, Ordering::SeqCst) {
        ACTIVE.store(false, Ordering::SeqCst);
        gate::hold_pause(false);
        // Whatever of ours has the screen and the keys would have them for ever.
        menu::close();
        phone::close();
        homes::page::give_back();
        showcase::close();
        tracing::warn!("online: the game tick stopped: {why}");
    }
}

/// One call of a detoured script command on a game script thread. The first call of each frame (one elected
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
        // One bad frame is not the end of the evening; one after the other is.
        static BAD_FRAMES: AtomicU32 = AtomicU32::new(0);
        const MOST: u32 = 20;
        let n = BAD_FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
        if n >= MOST {
            let _ = catch_unwind(AssertUnwindSafe(|| {
                let mut guard = RUNTIME.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(rt) = guard.as_mut() {
                    rt.machine.let_go(&mut rt.game);
                }
            }));
            stop("a panic in the tick");
        } else {
            tracing::error!("online: a panic in the tick ({n} of {MOST}): the next frame goes on");
        }
    }
}
