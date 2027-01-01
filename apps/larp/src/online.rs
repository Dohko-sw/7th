//! 7th online in the engine (`LARP_ONLINE=1`, build 1.0.2.1 only): installs `larp_online` next to
//! `spawn_spot`, whose `PLAYER_PED_ID` detour gives the client its per-frame tick on a script
//! thread, and wires the overlay (`larp_ingame_ui::ext`), the camera (`hooks::latest_camera`) and
//! the keys (`larp_hle` GameInput and `WM_CHAR`) to it. Four more detours, placed before the title
//! runs and checked byte for byte: every script's look at whether it must end (the tick goes on
//! when the story's scripts, which call `PLAYER_PED_ID` most, are gone), the start of a script (the
//! story does not start again) and the game's two ways of stopping its clock (one player's pause
//! menu does not freeze the others). Sites from VI:MP and FasterMP (GPL-3.0). Then those of what is
//! for one player alone (`larp_online::solo`): the choice of a protagonist, the criminal profile,
//! the focus's bar. Nothing here runs otherwise.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::bench_route::{
    CREATE_CAMERA_WITH_PARAMS, DESTROY_CAM, SCRIPTED_CAMERA, SET_CAM_ACTIVE, SET_CAM_COORD, SET_CAM_ROT, rot_cells,
    validate_created_cam,
};
use crate::spawn_spot::{Native, NativeContext, NativeFn, call_native, float_bits, vector_cells};
use larp_online::pose::title as pose;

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

struct Hook {
    name: &'static str,
    /// What does not work without it.
    without: &'static str,
    rva: usize,
    /// The function's first bytes; the first `displaced` of them move to the trampoline.
    bytes: &'static [u8],
    displaced: usize,
    rip_relative: &'static [usize],
    to: fn() -> usize,
    original: &'static AtomicUsize,
}

static ORIG_EXIT_ASKED: AtomicUsize = AtomicUsize::new(0);
static ORIG_START_SCRIPT: AtomicUsize = AtomicUsize::new(0);
static ORIG_PAUSE_BITS: AtomicUsize = AtomicUsize::new(0);
static ORIG_SCRIPT_PAUSE: AtomicUsize = AtomicUsize::new(0);

const HOOKS: [Hook; 4] = [
    Hook {
        name: "IS_THREAD_EXIT_REQUESTED",
        without: "the tick depends on PLAYER_PED_ID alone",
        rva: 0x446_0600,
        bytes: &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE, 0x78, 0x2C],
        displaced: 6,
        rip_relative: &[],
        to: || exit_asked_detour as *const () as usize,
        original: &ORIG_EXIT_ASKED,
    },
    Hook {
        name: "START_NEW_SCRIPT_WITH_NAME_HASH",
        without: "the story may start again and is ended each time",
        rva: 0x3DD_F420,
        bytes: &[0x56, 0x48, 0x83, 0xEC, 0x30, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE],
        displaced: 5,
        rip_relative: &[],
        to: || start_script_detour as *const () as usize,
        original: &ORIG_START_SCRIPT,
    },
    Hook {
        name: "the pause bits",
        without: "the pause menu stops the world, the watchdog starts it again",
        rva: 0x222_6990,
        bytes: &[0x08, 0x0D, 0xE2, 0xF8, 0x21, 0x05, 0xC3, 0xCC, 0xCC, 0xCC, 0xCC],
        displaced: 6,
        rip_relative: &[2],
        to: || pause_bits_detour as *const () as usize,
        original: &ORIG_PAUSE_BITS,
    },
    Hook {
        name: "the script pause",
        without: "a script can stop the world, the watchdog starts it again",
        rva: 0x222_6A50,
        bytes: &[0xC6, 0x05, 0x23, 0xF8, 0x21, 0x05, 0x01, 0xC6, 0x05, 0x1D, 0xF8, 0x21, 0x05, 0x00, 0xC3],
        displaced: 7,
        rip_relative: &[2],
        to: || script_pause_detour as *const () as usize,
        original: &ORIG_SCRIPT_PAUSE,
    },
];

/// The first bytes of a script command that takes a place for two registers and 0x28 or 0x38.
const COMMAND_28: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE, 0x78];
const COMMAND_38: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE, 0x78];

/// Detours of script commands that give nothing back and do nothing online, and their hooks.
macro_rules! story_commands {
    ($count:literal: $(($detour:ident, $original:ident, $rva:literal, $bytes:expr, $what:ident, $name:literal, $without:literal)),+ $(,)?) => {
        $(
            static $original: AtomicUsize = AtomicUsize::new(0);

            unsafe extern "system" fn $detour(ctx: *mut c_void) {
                // SAFETY: the title's own call on its script thread; the command has no result.
                unsafe {
                    if is_call(ctx) && larp_online::solo::refuses(larp_online::solo::Story::$what) {
                        return;
                    }
                    run_original(&$original, ctx);
                }
            }
        )+
        const STORY_HOOKS: [Hook; $count] = [$(Hook {
            name: $name,
            without: $without,
            rva: $rva,
            bytes: $bytes,
            displaced: 6,
            rip_relative: &[],
            to: || $detour as *const () as usize,
            original: &$original,
        }),+];
    };
}

// The only ways the title starts a switch of its protagonists (they reach title+0x265AD80, +0x265B230
// and +0x265BAD0, which nothing else calls), and the only ones that feed the criminal profile
// (+0x28493D0, +0x2848550) and the couple's relationship (+0x2852070, +0x2852360).
story_commands!(7:
    (switch_to_ped_detour, ORIG_SWITCH_TO_PED, 0x446_3300, COMMAND_28, Switch, "a switch between two bodies", "a switch is stopped once it runs"),
    (switch_places_detour, ORIG_SWITCH_PLACES, 0x446_2F30, COMMAND_28, Switch, "a switch between two places", "a switch is stopped once it runs"),
    (switch_near_detour, ORIG_SWITCH_NEAR, 0x446_2E90, COMMAND_28, Switch, "a switch between two near bodies", "a switch is stopped once it runs"),
    (profile_event_detour, ORIG_PROFILE_EVENT, 0x44F_C1C0, COMMAND_38, Profile, "the criminal profile's events", "the profile moves"),
    (profile_change_detour, ORIG_PROFILE_CHANGE, 0x44F_C170, COMMAND_28, Profile, "the criminal profile's changes", "the profile moves"),
    (bond_event_detour, ORIG_BOND_EVENT, 0x44F_C0D0, COMMAND_28, Relationship, "the relationship's events", "the relationship moves"),
    (bond_change_detour, ORIG_BOND_CHANGE, 0x44F_C120, COMMAND_28, Relationship, "the relationship's changes", "the relationship moves"),
);

static ORIG_WHO: AtomicUsize = AtomicUsize::new(0);

/// `(player) -> name`: which of the game's own people a player is.
const WHO_HOOK: Hook = Hook {
    name: "who the player is",
    without: "the game's own shops do not know the player",
    rva: 0x450_0A90,
    bytes: COMMAND_28,
    displaced: 6,
    rip_relative: &[],
    to: || who_detour as *const () as usize,
    original: &ORIG_WHO,
};

unsafe extern "system" fn who_detour(ctx: *mut c_void) {
    // SAFETY: the title's own call on its script thread; a call has a place for the result, which
    // the command wrote just before.
    unsafe {
        run_original(&ORIG_WHO, ctx);
        if is_call(ctx) {
            let ret = (*(ctx as *const NativeContext)).ret;
            if !ret.is_null() && *ret as u32 == 0 {
                *ret = larp_online::solo::taken_for(0) as i32 as i64 as u64;
            }
        }
    }
}

static ORIG_ADD_TAB: AtomicUsize = AtomicUsize::new(0);
static ORIG_SHOW_WIDGET: AtomicUsize = AtomicUsize::new(0);
static ORIG_HUD_RULE: AtomicUsize = AtomicUsize::new(0);

/// The interface's: a tab added to its bar, a widget shown, a rule of the HUD answered.
const SCREEN_HOOKS: [Hook; 3] = [
    Hook {
        name: "the adding of a tab",
        without: "the map keeps its page about the two characters",
        rva: 0x2A2_F910,
        bytes: &[
            0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x89, 0x10, 0x03, 0x00, 0x00,
            0x48, 0x89, 0xD7,
        ],
        displaced: 6,
        rip_relative: &[],
        to: || add_tab_detour as *const () as usize,
        original: &ORIG_ADD_TAB,
    },
    Hook {
        name: "the showing of a widget",
        without: "the map keeps its page about the two characters",
        rva: 0x66_A2E0,
        bytes: &[
            0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0xBA, 0x01, 0x00, 0x00, 0x00, 0x48, 0x89, 0xCE, 0xC6, 0x81, 0x55, 0x01, 0x00, 0x00,
            0x01,
        ],
        displaced: 6,
        rip_relative: &[],
        to: || show_widget_detour as *const () as usize,
        original: &ORIG_SHOW_WIDGET,
    },
    Hook {
        name: "the HUD's rules",
        without: "the focus's bar may show",
        rva: 0x4DD_A160,
        bytes: &[0x48, 0x8B, 0x01, 0x4C, 0x8D, 0x05, 0x36, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x40, 0x38, 0x4C, 0x39, 0xC0, 0x0F, 0x84],
        displaced: 10,
        rip_relative: &[6],
        to: || hud_rule_detour as *const () as usize,
        original: &ORIG_HUD_RULE,
    },
];

/// What a body's bones go through, on the title's animation threads: both or neither
/// ([`larp_online::pose`]).
const POSE_HOOKS: [Hook; 2] = [
    Hook {
        name: "the working out of muscles",
        without: "the others' animations are not shown, they only walk",
        rva: pose::MUSCLES,
        bytes: &pose::MUSCLES_BYTES,
        displaced: 6,
        rip_relative: &[],
        to: || pose::muscles_detour as *const () as usize,
        original: &pose::ORIG_MUSCLES,
    },
    Hook {
        name: "the building of a skeleton",
        without: "the others' animations are not shown, they only walk",
        rva: pose::BUILD,
        bytes: &pose::BUILD_BYTES,
        displaced: 6,
        rip_relative: &[],
        to: || pose::build_detour as *const () as usize,
        original: &pose::ORIG_BUILD,
    },
];

unsafe extern "system" fn add_tab_detour(bar: usize, item: usize) {
    let at = ORIG_ADD_TAB.load(Ordering::Acquire);
    if at != 0 {
        // SAFETY: the title's own call, handed on to the function's trampoline.
        unsafe {
            let add = std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize)>(at);
            larp_online::solo::add_tab(bar, item, || add(bar, item));
        }
    }
}

unsafe extern "system" fn show_widget_detour(widget: usize) -> u64 {
    let at = ORIG_SHOW_WIDGET.load(Ordering::Acquire);
    // SAFETY: the title's own call. A page is hidden only when the bar can be kept off it.
    unsafe {
        if at == 0 || ORIG_ADD_TAB.load(Ordering::Acquire) != 0 && larp_online::solo::hides_tab(widget) {
            return 0;
        }
        let answer = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> u64>(at)(widget);
        larp_online::solo::enter_map();
        answer
    }
}

unsafe extern "system" fn hud_rule_detour(rule: usize, facts: usize) -> u64 {
    let at = ORIG_HUD_RULE.load(Ordering::Acquire);
    if at == 0 || larp_online::solo::hides_bar(rule) {
        return 0;
    }
    // SAFETY: the title's own call, handed on to the function's trampoline.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize) -> u64>(at)(rule, facts) }
}

/// Runs the script command `original` (a trampoline) as the title called it.
///
/// # Safety
/// From the command's own detour, with the context it was given.
unsafe fn run_original(original: &AtomicUsize, ctx: *mut c_void) {
    let at = original.load(Ordering::Acquire);
    if at != 0 {
        // SAFETY: the trampoline of a script command, stored before its detour could run.
        let f: NativeFn = unsafe { std::mem::transmute(at) };
        unsafe { f(ctx) };
    }
}

/// `argc` below 0 asks a command for its id: not a call.
unsafe fn is_call(ctx: *mut c_void) -> bool {
    // SAFETY: a command's context, as the title passes it.
    !ctx.is_null() && unsafe { (*(ctx as *const NativeContext)).argc } >= 0
}

unsafe extern "system" fn exit_asked_detour(ctx: *mut c_void) {
    // SAFETY: the title's own call on its script thread.
    unsafe {
        run_original(&ORIG_EXIT_ASKED, ctx);
        if larp_online::active() && is_call(ctx) {
            larp_online::on_script_tick();
            if larp_online::solo::follows_map() {
                larp_online::solo::map_input(larp_hle::mapmouse::map_input());
            }
        }
    }
}

unsafe extern "system" fn start_script_detour(ctx: *mut c_void) {
    // SAFETY: the title's own call on its script thread; a call has its first argument (the
    // script's hash) and a place for the result.
    unsafe {
        if is_call(ctx) {
            let c = &*(ctx as *const NativeContext);
            if c.argc >= 1 && !c.args.is_null() && !c.ret.is_null() && larp_online::gate::refuses(*c.args as u32) {
                // No thread: the script was not started.
                *c.ret = 0;
                return;
            }
        }
        run_original(&ORIG_START_SCRIPT, ctx);
    }
}

unsafe extern "system" fn pause_bits_detour(bits: u8) {
    // Bit 0 is the pause menu's.
    let bits = if larp_online::gate::holds_pause() { bits & 0xFE } else { bits };
    let at = ORIG_PAUSE_BITS.load(Ordering::Acquire);
    if at != 0 && bits != 0 {
        // SAFETY: the trampoline of this one-instruction function, which only reads `cl`.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(u8)>(at)(bits) };
    }
}

unsafe extern "system" fn script_pause_detour() {
    let at = ORIG_SCRIPT_PAUSE.load(Ordering::Acquire);
    if at != 0 && !larp_online::gate::holds_pause() {
        // SAFETY: the trampoline of this function, which takes nothing.
        unsafe { std::mem::transmute::<usize, unsafe extern "system" fn()>(at)() };
    }
}

/// What the game asks before a phone may come out, and before its camera may: `(ped) -> bool`.
/// Online both answer no, for the client's own phone to take its place. The addresses and the
/// method are FasterMP's (GPL-3.0, `mods/sixm/src/game_phone/stock.rs`). See CREDITS.md.
const PHONE_CHECKS: [(&str, usize, u8); 2] = [("the phone", 0x4C2_2CC0, 0x20), ("the phone's camera", 0x4C2_2C80, 0x1D)];
/// Both functions' first bytes; the last one, a jump's length, is each one's own.
const PHONE_CHECK: [u8; 25] = [
    0x48, 0x83, 0xEC, 0x38, 0x48, 0x8B, 0x01, 0x48, 0x8B, 0x49, 0x08, 0x48, 0x89, 0x44, 0x24, 0x28, 0x48, 0x89, 0x4C, 0x24,
    0x30, 0x48, 0x85, 0xC0, 0x74,
];
/// `xor eax, eax; ret; nop`, over the first instruction.
const ANSWER_NO: [u8; 4] = [0x31, 0xC0, 0xC3, 0x90];

/// Makes the check at `at` answer no, if it is the one known.
///
/// # Safety
/// `at` is mapped code of at least 26 bytes that no thread runs yet.
unsafe fn refuse(at: usize, last: u8) -> Result<(), String> {
    // SAFETY: the caller's promise.
    let there = unsafe { std::slice::from_raw_parts(at as *const u8, PHONE_CHECK.len() + 1) };
    if there[..PHONE_CHECK.len()] != PHONE_CHECK || there[PHONE_CHECK.len()] != last {
        return Err("other bytes there".into());
    }
    // SAFETY: the first instruction, whole, in a function called with its return address on top.
    unsafe { larp_loader::patch(at, &PHONE_CHECK[..ANSWER_NO.len()], &ANSWER_NO) }.map_err(|e| e.to_string())
}

fn phone_off(base: usize) {
    for (name, rva, last) in PHONE_CHECKS {
        // SAFETY: the mapped image of the build checked by hash, before the title runs.
        match unsafe { refuse(base + rva, last) } {
            Ok(()) => tracing::info!("online: {name} of the game is off"),
            Err(e) => tracing::warn!("online: {name} of the game stays ({e})"),
        }
    }
}

fn place_hooks(base: usize) {
    for h in HOOKS.iter().chain(&STORY_HOOKS).chain([&WHO_HOOK]).chain(&SCREEN_HOOKS).chain(&POSE_HOOKS) {
        let target = base + h.rva;
        // SAFETY: the mapped image of the build checked by hash; a site is within its code.
        let same = unsafe { std::slice::from_raw_parts(target as *const u8, h.bytes.len()) } == h.bytes;
        let placed = if same {
            // SAFETY: before the title runs; whole instructions, their one rip-relative operand named.
            unsafe { larp_loader::detour(target, &h.bytes[..h.displaced], h.rip_relative, (h.to)(), h.original) }
                .map_err(|e| e.to_string())
        } else {
            Err("other bytes there".to_string())
        };
        match placed {
            Ok(()) => tracing::info!("online: hook on {} placed", h.name),
            Err(e) => tracing::warn!("online: no hook on {} ({e}): {}", h.name, h.without),
        }
    }
    tracing::info!("online: pose: {}", if pose::hooked() { "both hooks are in place" } else { "off: a hook is missing (see above)" });
}

fn keys(d: &larp_hle::modules::gameinput::OnlineDown) -> larp_hle::modules::gameinput::OnlineKeys {
    use larp_hle::modules::gameinput::LastInput;
    use larp_online::pad::Held;
    let device = match d.last {
        None | Some(LastInput::KeyboardMouse) => Held::Keys,
        Some(LastInput::PlayStationPad) => Held::PlayStation,
        Some(LastInput::Pad | LastInput::SteamPad) => Held::Pad,
    };
    let k = larp_online::ui::on_keys(larp_online::ui::Down {
        keys: d.keys,
        map: d.map,
        menu: d.menu,
        phone: d.phone,
        admin: d.admin,
        go: d.go,
        wheel: d.wheel,
        act: d.act,
        hud: d.hud,
        pad: d.pad,
        device,
    });
    larp_hle::modules::gameinput::OnlineKeys { all: k.all, map: k.map, back: k.back, menu: k.menu, panel: k.panel, act: k.act, admin: k.admin, fly: k.fly, stir: k.stir, pad: k.pad }
}

/// The client's script camera, for the character menu.
#[derive(Default)]
struct Film {
    cam: u64,
    /// Once it could not be made: the game's own camera stays.
    refused: bool,
}

impl Film {
    /// Held at `shot`, or the game's camera back.
    ///
    /// # Safety
    /// On a game script thread, `base` that of the checked build.
    unsafe fn hold(&mut self, base: usize, shot: Option<larp_online::natives::Shot>) {
        // SAFETY: the argument cells follow each command's parameter list, as bench_route's calls.
        let call = |native: Native, args: &[u64]| unsafe { call_native(base, native, args) };
        let Some(s) = shot else {
            let _ = call(RENDER_SCRIPT_CAMS, &[0, 0, 0, 1, 0, 0]);
            if self.cam != 0 {
                let _ = call(SET_CAM_ACTIVE, &[self.cam, 0]);
                let _ = call(DESTROY_CAM, &[self.cam, 0]);
            }
            *self = Film::default();
            return;
        };
        let (p, r) = (vector_cells(s.pos), rot_cells(s.pitch, s.yaw));
        if self.cam != 0 {
            let _ = call(SET_CAM_COORD, &[self.cam, p[0], p[1], 0]);
            let _ = call(SET_CAM_ROT, &[self.cam, r[0], r[1], 2, 0]);
        } else if !self.refused {
            let fov = float_bits(s.fov.unwrap_or(larp_online::stage::FOV));
            let made = call(CREATE_CAMERA_WITH_PARAMS, &[SCRIPTED_CAMERA, p[0], p[1], r[0], r[1], fov, 1, 2]);
            match validate_created_cam(made.map(|out| out[0])) {
                Ok(cam) => {
                    self.cam = cam;
                    let _ = call(SET_CAM_ACTIVE, &[cam, 1]);
                    let _ = call(RENDER_SCRIPT_CAMS, &[1, 0, 0, 1, 0, 0]);
                }
                Err(e) => {
                    self.refused = true;
                    tracing::warn!("online: {e}: the character menu has the game's camera");
                }
            }
        }
    }
}

/// The overlay's pass. The settings panel opens where the character menu is: it goes first.
fn paint(p: &mut larp_online::ui::Painter) {
    larp_online::ui::paint(p, larp_gpu::overlay::ingame::is_open());
}

/// The character menu's, the phone's or the homes' page's.
fn menu_open() -> bool {
    larp_online::menu::is_open() || larp_online::phone::is_open() || larp_online::homes::page::is_open() || larp_online::showcase::is_open()
}

fn menu(i: &larp_hle::modules::gameinput::OnlineMenuInput) {
    if !larp_online::menu::is_open() && larp_online::homes::page::is_open() {
        let mouse = i.pointer.map(|(x, y, left)| larp_online::homes::page::Mouse { x, y, left, right: i.buttons[0], middle: i.buttons[1] });
        return larp_online::homes::page::input(i.keys, mouse, i.wheel);
    }
    let ours = larp_online::menu::Input {
        keys: i.keys,
        pointer: i.pointer.map(|(x, y, left)| larp_online::menu::Pointer { x, y, left }),
        wheel: i.wheel,
        turn: i.turn,
    };
    if larp_online::menu::is_open() {
        larp_online::menu::input(ours);
    } else if larp_online::showcase::is_open() {
        larp_online::showcase::input(ours);
    } else {
        larp_online::phone::input(i.keys, i.phone, i.pointer, i.wheel);
    }
}

fn camera() -> Option<larp_online::ui::CameraPose> {
    crate::hooks::latest_camera().map(|c| larp_online::ui::CameraPose {
        matrix: c.matrix,
        fov_degrees: c.fov_degrees,
        aspect: c.aspect,
    })
}

/// The phone's page is in `phone` beside the engine, the homes' in `home`; what the browser keeps
/// goes with the online profile.
#[cfg(windows)]
fn phone_setup() {
    let bin = std::env::current_exe().ok().and_then(|e| e.parent().map(std::path::Path::to_path_buf));
    match (bin, larp_core::config::Config::load()) {
        (Some(bin), Ok(c)) => {
            larp_online::circle::keep_in(c.data_dir.join("online-circles.txt"));
            larp_online::sellers::keep_in(c.data_dir.join("online-sellers.txt"));
            larp_online::homes::studio::keep_in(&c.data_dir);
            let page = |name: &str| larp_online::phone::Setup {
                page: bin.join(name),
                profile: c.data_dir.join(format!("{name}-web")),
                window: larp_hle::modules::gameinput::mouse::game_window,
            };
            larp_online::phone::set_up(page("phone"));
            larp_online::homes::page::set_up(page("home"));
        }
        _ => tracing::warn!("online: no phone: its folders are not known"),
    }
}

#[cfg(not(windows))]
fn phone_setup() {}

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
    let mut film = Film::default();
    let film: larp_online::natives::Camera = Box::new(move |shot| {
        // SAFETY: run by the client's tick on a game script thread; the build was checked above.
        unsafe { film.hold(base, shot) }
    });
    phone_setup();
    if let Err(e) = larp_online::install(cfg, map, (img.base, img.size as usize), orig, Some(film)) {
        tracing::warn!("online: {e}: online mode off");
        return;
    }
    larp_hle::modules::lifecycle::log_at_exit(larp_online::leave);
    place_hooks(base);
    phone_off(base);
    larp_online::ui::set_camera_source(camera);
    larp_online::photo::set_camera(photo);
    larp_ingame_ui::ext::register(larp_online::ui::active, paint);
    larp_hle::modules::gameinput::set_online_hooks(larp_hle::modules::gameinput::OnlineHooks {
        keys,
        chars: larp_online::ui::on_char,
        open: larp_online::ui::chat_open,
        menu_open,
        menu,
        admin: larp_online::homes::is_admin,
    });
    tracing::info!("online: overlay, camera and key hooks registered");
}

/// What Discord shows.
pub fn presence() -> seventh_presence::Now {
    larp_online::presence()
}

/// A photo of a character or a home, cut out of the next frame shown.
fn photo(path: &std::path::Path, f: larp_online::photo::Frame, most: usize) -> bool {
    larp_gpu::hdrshot::portrait(larp_gpu::hdrshot::Portrait {
        path: path.to_path_buf(),
        centre: f.centre,
        width: f.width,
        top: f.top,
        bottom: f.bottom,
        most,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_hook_moves_whole_instructions_of_its_checked_bytes() {
        for h in HOOKS.iter().chain(&STORY_HOOKS).chain([&WHO_HOOK]).chain(&SCREEN_HOOKS).chain(&POSE_HOOKS) {
            assert!((5..=19).contains(&h.displaced) && h.displaced < h.bytes.len(), "{}", h.name);
            assert!(h.rip_relative.iter().all(|at| at + 4 <= h.displaced), "{}", h.name);
        }
    }

    #[test]
    fn the_phone_check_answers_no_and_other_code_is_left_alone() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of ours; once refused, the check returns at its first instructions.
        unsafe {
            let page = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
            assert_ne!(page, 0);
            let mut code = PHONE_CHECK.to_vec();
            code.push(0x20);
            std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
            assert!(refuse(page, 0x1D).is_err());
            assert_eq!(std::slice::from_raw_parts(page as *const u8, code.len()), code, "untouched");
            refuse(page, 0x20).unwrap();
            let check: unsafe extern "system" fn(u64) -> u64 = std::mem::transmute(page);
            assert_eq!(check(7), 0);
            assert!(refuse(page, 0x20).is_err(), "once");
        }
    }

    /// The game's two pause functions, copied to a page of ours with their variables: held, the
    /// menu's pause does nothing and the other bits pass; let go, all is as it was.
    #[test]
    fn the_pause_is_held_and_the_other_bits_pass() {
        use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};
        // SAFETY: a page of ours, holding two whole functions of the title's and their variables.
        unsafe {
            let page = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize;
            assert_ne!(page, 0);
            let cell = |i: usize| (page + 2048 + i) as *mut u8;
            let place = |h: &Hook, code: usize, operands: &[(usize, usize, usize)]| {
                let mut bytes = h.bytes.to_vec();
                for &(at, end, i) in operands {
                    let to = i32::try_from(cell(i) as i64 - (code + end) as i64).unwrap();
                    bytes[at..at + 4].copy_from_slice(&to.to_le_bytes());
                }
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), code as *mut u8, bytes.len());
                larp_loader::detour(code, &bytes[..h.displaced], h.rip_relative, (h.to)(), h.original).unwrap();
            };
            place(&HOOKS[2], page, &[(2, 6, 0)]);
            place(&HOOKS[3], page + 64, &[(2, 7, 1), (9, 14, 2)]);
            let set_bits: unsafe extern "system" fn(u8) = std::mem::transmute(page);
            let script_pause: unsafe extern "system" fn() = std::mem::transmute(page + 64);
            cell(2).write(9);
            larp_online::gate::hold_pause(true);
            set_bits(0b101);
            script_pause();
            assert_eq!([cell(0).read(), cell(1).read(), cell(2).read()], [0b100, 0, 9]);
            larp_online::gate::hold_pause(false);
            set_bits(1);
            script_pause();
            assert_eq!([cell(0).read(), cell(1).read(), cell(2).read()], [0b101, 1, 0]);
        }
    }
}
