//! 7th online in the engine (`LARP_ONLINE=1`, build 1.0.2.1 only): installs `larp_online` next to
//! `spawn_spot`, whose `PLAYER_PED_ID` detour gives the client its per-frame tick on a script
//! thread, and wires the overlay (`larp_ingame_ui::ext`), the camera (`hooks::latest_camera`) and
//! the keys (`larp_hle` GameInput and `WM_CHAR`) to it. Nothing here runs otherwise.

use crate::spawn_spot::{Native, call_native};

/// Verified 1.0.2.1 handler (the same `bench_route` uses): `RENDER_SCRIPT_CAMS(render, ease,
/// ease_time, p3, p4, p5)`.
const RENDER_SCRIPT_CAMS: Native = Native { rva: 0x3CD5EE0, cells: 6 };

/// `LARP_ONLINE` is on: the client wants the `PLAYER_PED_ID` detour.
pub fn wanted() -> bool {
    larp_online::config::enabled(std::env::var("LARP_ONLINE").ok().as_deref())
}

/// The detour's fast path: whether the client ticks.
#[inline]
pub fn active() -> bool {
    larp_online::active()
}

/// From `spawn_spot::player_ped_id_detour`, on the live script thread.
pub fn on_script_tick() {
    // SAFETY: called from the PLAYER_PED_ID detour on a game script thread.
    unsafe { larp_online::on_script_tick() };
}

fn camera() -> Option<larp_online::ui::CameraPose> {
    crate::hooks::latest_camera().map(|c| larp_online::ui::CameraPose {
        matrix: c.matrix,
        fov_degrees: c.fov_degrees,
        aspect: c.aspect,
    })
}

/// Installs the online client, after `spawn_spot::install` (its detour is the tick) and before the
/// title runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !wanted() {
        return;
    }
    if blake3_hex != crate::spawn_spot::BUILD_1021_BLAKE3 {
        tracing::warn!("online: LARP_ONLINE=1 but this is not build 1.0.2.1: online mode off");
        return;
    }
    let cfg = match larp_online::Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("online: {e}: online mode off");
            return;
        }
    };
    let orig = crate::spawn_spot::original_player_ped_id();
    if orig == 0 {
        tracing::warn!("online: the PLAYER_PED_ID detour is not installed: no tick, online mode off");
        return;
    }
    let Some(img) = larp_weather::game::Image::at(base) else {
        tracing::warn!("online: no PE image at the title base: online mode off");
        return;
    };
    let map = larp_weather::game::scan_natives(&img);
    tracing::info!("online: {} script commands bound by id", map.len());
    let cams_off: Box<dyn FnMut() + Send> = Box::new(move || {
        // SAFETY: run by the client's tick on a game script thread; the argument cells follow
        // the command's parameter list, as bench_route's own call does.
        let _ = unsafe { call_native(base, RENDER_SCRIPT_CAMS, &[0, 0, 0, 1, 0, 0]) };
    });
    if let Err(e) = larp_online::install(cfg, map, orig, Some(cams_off)) {
        tracing::warn!("online: {e}: online mode off");
        return;
    }
    larp_online::ui::set_camera_source(camera);
    larp_ingame_ui::ext::register(larp_online::ui::active, larp_online::ui::paint);
    larp_hle::modules::gameinput::set_online_hooks(
        larp_online::ui::on_keys,
        larp_online::ui::on_char,
        larp_online::ui::chat_open,
    );
    tracing::info!("online: overlay, camera and key hooks registered");
}
