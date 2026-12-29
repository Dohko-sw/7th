use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use larp_loader::callhook::{self, Regs};

use super::{
    A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP, VIEW, X, Y,
};
use crate::vehicle::ptr_ok;

const SHOW_PROMPT: usize = 0x00b1_e6d0;
const SHOW_PROMPT_PROLOGUE: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20];
const SHOW_WORLD_PROMPT_CALL: usize = 0x006f_c1a1;
const SHOW_WORLD_PROMPT: usize = 0x00bb_6ed0;
const CONTEXT_PASS_LAST_CALL: usize = 0x006f_ae80;
const CONTEXT_PASS_TITLE: usize = 0x006f_be30;
const LIST_PASS_LAST_CALL: usize = 0x00ca_bde9;
const LIST_PASS_END: usize = 0x006f_aec0;

const CONTROL_COUNT: usize = 0x0ab7_7bd4;
const CONTROL_TABLE: usize = 0x0ab7_7bd8;
const CONTROL_GENERATION: usize = 0x0ab7_a315;
const CONTROL_STRIDE: u64 = 0x160;
const CONTROL_SOURCE_COUNT: u64 = 0x1c;
const CONTROL_SOURCES: u64 = 0x20;
const MAX_CONTROL_SOURCES: u32 = 64;
/// The hash of the control's own name.
const CONTROL_NAME: u64 = 0x128;
/// The right stick's two axes among a control's sources, across and up / down.
const RIGHT_STICK_SOURCES: [u32; 2] = [0x3012, 0x3013];

const PROMPT_FLAGS: u64 = 0x30;
const PROMPT_USABLE: u8 = 0x06;
/// The hash of the group of controls a prompt shows in place of its own; 0 without one.
const PROMPT_GROUP: u64 = 0x68;
const PROMPT_CONTROLS: u64 = 0x6c;
const PROMPT_CONTROL_COUNT: u64 = 0x84;
const MAX_PROMPT_CONTROLS: i32 = 6;

/// The puzzles' right stick controls: lock picking, turning, fishing, and the axes the
/// title's scripts read. They want a stick held at an angle or turned round.
const PUZZLE_CONTROLS: [u32; 10] = [
    0xbd20_44f6, 0x1aaa_e62a, // INPUT_LOCKPICK_RIGHT_LR, _UD
    0x8ca2_e22a, 0xbba2_a415, // INPUT_LOCKPICK_SINGLE_STICK_LR, _UD: a vehicle's lock
    0x39ce_21f8, 0x4b91_c57f, // INPUT_MINIGAME_ROTATE_RIGHT_STICK_X, _Y
    0x4fd4_e558, 0x95f2_f193, // INPUT_MINIGAME_FISHING_RIGHT_AXIS_X, _Y
    0xa6b7_69e9, 0x27a5_ebc0, // INPUT_SCRIPT_RIGHT_AXIS_X, _Y
];
/// Those of them only a minigame listens to: live, they ask for the stick with no prompt on
/// screen, or with one drawn inside a help text, which is not followed.
const LISTENED: usize = 6;
/// How often what is listened to is looked at.
const LISTEN_EVERY_US: u64 = 100_000;

// The sources and the mappings under them, and a control's enabled bit: read by the vodka
// project's `native_actions.rs` (GPL-3.0-or-later) in this same build.
const SOURCE_GROUPS: usize = 0x0ab7_7e80;
const GROUP_STRIDE: u64 = 0x790;
const SOURCES_PER_GROUP: u64 = 16;
const SOURCE_FIRST: u64 = 0x10;
const SOURCE_STRIDE: u64 = 0x78;
/// A source's two lists of mappings: their counts and their addresses.
const SOURCE_LISTS: [(u64, u64); 2] = [(0x0c, 0x10), (0x1c, 0x20)];
const MAX_MAPPINGS: u32 = 256;
const MAPPING_CONTROL: u64 = 0x18;
const MAPPING_ACTIVE: u64 = 0x41;
const CONTROL_FLAGS: u64 = 0x158;
const CONTROL_ENABLED: u8 = 0x02;

/// INPUTGROUP_SCRIPT_RSTICK_ALL, INPUTGROUP_MINIGAME_FISHING_RSTICK_ALL.
const PUZZLE_GROUPS: [u32; 2] = [0x4979_189a, 0x7e9e_8e55];
/// INPUTGROUP_LOOK.
const LOOK_GROUPS: [u32; 1] = [0x3d35_3a34];
/// INPUT_FRONTEND_RIGHT_AXIS_X, _Y: the menus, where the mouse and the arrows already
/// do their own work.
const MENU_CONTROLS: [u32; 2] = [0x3d23_549a, 0xeb41_30df];

/// How long after the last frame that showed it a right stick prompt still counts: a
/// frame or two without it, or a slow frame, does not take the stick away.
const STICK_HOLD_US: u64 = 250_000;

/// What an on-screen prompt asks of the right stick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum StickAsk {
    /// To move it, as looking around does.
    Move,
    /// To hold it at an angle or turn it round (a puzzle).
    Place,
}

/// When a prompt last asked to move and to place the right stick (`super::now`, 0 never).
static STICK_MOVE_US: AtomicU64 = AtomicU64::new(0);
static STICK_PLACE_US: AtomicU64 = AtomicU64::new(0);
/// The prompts already named in the log.
static STICK_LOGGED: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

static BASE: AtomicUsize = AtomicUsize::new(0);
static GATHERED: AtomicU32 = AtomicU32::new(0);
static CONTEXT_PROMPTS: AtomicU32 = AtomicU32::new(0);
static LIST_PROMPTS: AtomicU32 = AtomicU32::new(0);

pub(super) fn prompted_buttons() -> u32 {
    CONTEXT_PROMPTS.load(Ordering::Relaxed) | LIST_PROMPTS.load(Ordering::Relaxed)
}

/// What the title's on-screen prompts ask of the right stick now, or asked a moment ago; a
/// minigame that listens to it asks for it too.
pub(super) fn right_stick_asked() -> Option<StickAsk> {
    let now = super::now();
    listen(now);
    stick_asked_at(
        now,
        STICK_MOVE_US.load(Ordering::Relaxed),
        STICK_PLACE_US.load(Ordering::Relaxed),
    )
}

fn stick_asked_at(now: u64, moved: u64, placed: u64) -> Option<StickAsk> {
    let recent = |at: u64| at != 0 && now.saturating_sub(at) < STICK_HOLD_US;
    if recent(placed) {
        Some(StickAsk::Place)
    } else if recent(moved) {
        Some(StickAsk::Move)
    } else {
        None
    }
}

/// Looks every [`LISTEN_EVERY_US`] whether a minigame listens to the right stick.
fn listen(now: u64) {
    static LOOKED_US: AtomicU64 = AtomicU64::new(0);
    let base = BASE.load(Ordering::Acquire);
    let last = LOOKED_US.load(Ordering::Relaxed);
    if base == 0 || last != 0 && now.saturating_sub(last) < LISTEN_EVERY_US {
        return;
    }
    LOOKED_US.store(now.max(1), Ordering::Relaxed);
    let (count, groups) = unsafe {
        (
            ((base + SOURCE_GROUPS) as *const u32).read_unaligned() & 0x0fff_ffff,
            ((base + SOURCE_GROUPS + 8) as *const u64).read_unaligned(),
        )
    };
    if let Some(name) = unsafe { Controls::of_title(base) }.listened(count, groups) {
        stick_prompt_shown(StickAsk::Place, (0, name));
    }
}

/// Has a prompt ask for the right stick now, or (`None`) no prompt ask for it any more.
#[cfg(test)]
pub(super) fn ask_right_stick(ask: Option<StickAsk>) {
    let at = |kind| if ask == Some(kind) { super::now().max(1) } else { 0 };
    STICK_MOVE_US.store(at(StickAsk::Move), Ordering::Relaxed);
    STICK_PLACE_US.store(at(StickAsk::Place), Ordering::Relaxed);
}

fn source_button(source: u32) -> u32 {
    match source {
        0x3000 => UP,
        0x3001 => RIGHT,
        0x3002 => DOWN,
        0x3003 => LEFT,
        0x3004 => Y,
        0x3005 => B,
        0x3006 => A,
        0x3007 => X,
        0x3008 => LEFT_SHOULDER,
        0x300a => LEFT_STICK,
        0x300b => RIGHT_SHOULDER,
        0x300d => RIGHT_STICK,
        0x300e => VIEW,
        0x300f => MENU,
        _ => 0,
    }
}

/// A copy of this process's own memory at `at`; `None` where there is none any more.
fn copy<const N: usize>(at: u64) -> Option<[u8; N]> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if at < 0x1_0000 || at >> 47 != 0 {
        return None;
    }
    let (mut to, mut done) = ([0u8; N], 0usize);
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, to.as_mut_ptr().cast(), N, &mut done) };
    (ok != 0 && done == N).then_some(to)
}

#[derive(Clone, Copy)]
struct Controls {
    table: u64,
    count: u32,
    generation: u8,
}

impl Controls {
    unsafe fn of_title(base: usize) -> Self {
        unsafe {
            Self {
                table: ((base + CONTROL_TABLE) as *const u64).read_unaligned(),
                count: ((base + CONTROL_COUNT) as *const u32).read_unaligned(),
                generation: ((base + CONTROL_GENERATION) as *const u8).read(),
            }
        }
    }

    /// The control's entry, its name's hash and its sources' address and count.
    unsafe fn entry(&self, control: u16, generation: u8) -> Option<(u32, u64, u32)> {
        if control == 0
            || generation == 0
            || generation != self.generation
            || u32::from(control) >= self.count
            || !ptr_ok(self.table)
        {
            return None;
        }
        let entry = self.table + u64::from(control) * CONTROL_STRIDE;
        unsafe {
            let count = ((entry + CONTROL_SOURCE_COUNT) as *const u32).read_unaligned();
            let sources = ((entry + CONTROL_SOURCES) as *const u64).read_unaligned();
            let name = ((entry + CONTROL_NAME) as *const u32).read_unaligned();
            let count = if count > MAX_CONTROL_SOURCES || !ptr_ok(sources) { 0 } else { count };
            Some((name, sources, count))
        }
    }

    unsafe fn buttons(&self, control: u16, generation: u8) -> u32 {
        let Some((_, sources, count)) = (unsafe { self.entry(control, generation) }) else {
            return 0;
        };
        (0..u64::from(count))
            .map(|i| source_button(unsafe { ((sources + i * 4) as *const u32).read_unaligned() }))
            .fold(0, |all, button| all | button)
    }

    /// What the control asks of the right stick, and its name's hash.
    unsafe fn stick(&self, control: u16, generation: u8) -> Option<(StickAsk, u32)> {
        let (name, sources, count) = unsafe { self.entry(control, generation) }?;
        if PUZZLE_CONTROLS.contains(&name) {
            return Some((StickAsk::Place, name));
        }
        let on_right_stick = (0..u64::from(count))
            .any(|i| RIGHT_STICK_SOURCES.contains(&unsafe { ((sources + i * 4) as *const u32).read_unaligned() }));
        (on_right_stick && !MENU_CONTROLS.contains(&name)).then_some((StickAsk::Move, name))
    }

    /// What the prompt asks of the right stick, with the hashes of its group and of the
    /// control that asks.
    unsafe fn prompt_stick(&self, prompt: u64) -> Option<(StickAsk, (u32, u32))> {
        if !ptr_ok(prompt) {
            return None;
        }
        unsafe {
            if ((prompt + PROMPT_FLAGS) as *const u8).read() & PROMPT_USABLE == 0 {
                return None;
            }
            let group = ((prompt + PROMPT_GROUP) as *const u32).read_unaligned();
            if PUZZLE_GROUPS.contains(&group) {
                return Some((StickAsk::Place, (group, 0)));
            }
            if LOOK_GROUPS.contains(&group) {
                return Some((StickAsk::Move, (group, 0)));
            }
            let count = ((prompt + PROMPT_CONTROL_COUNT) as *const i32).read_unaligned();
            (0..count.clamp(0, MAX_PROMPT_CONTROLS) as u64)
                .filter_map(|i| {
                    let control = prompt + PROMPT_CONTROLS + i * 4;
                    self.stick((control as *const u16).read_unaligned(), ((control + 2) as *const u8).read())
                })
                .max()
                .map(|(ask, name)| (ask, (group, name)))
        }
    }

    /// The minigame's control that is live on the right stick, by its name's hash: one of its
    /// mappings is active and no script has disabled it. Read as copies: the title may change
    /// its lists meanwhile.
    fn listened(&self, count: u32, groups: u64) -> Option<u32> {
        if count == 0 || count >= 4096 {
            return None;
        }
        let live = |mapping: u64| {
            let m = copy::<{ MAPPING_ACTIVE as usize + 1 }>(mapping)?;
            let control = u16::from_le_bytes([m[MAPPING_CONTROL as usize], m[MAPPING_CONTROL as usize + 1]]);
            if m[MAPPING_ACTIVE as usize] != 1 || u32::from(control) >= self.count {
                return None;
            }
            let entry = self.table + u64::from(control) * CONTROL_STRIDE;
            let name = u32::from_le_bytes(copy(entry + CONTROL_NAME)?);
            let [flags] = copy(entry + CONTROL_FLAGS)?;
            (flags & CONTROL_ENABLED != 0 && PUZZLE_CONTROLS[..LISTENED].contains(&name)).then_some(name)
        };
        for group in (0..u64::from(count)).map(|g| groups + g * GROUP_STRIDE) {
            let block = copy::<{ GROUP_STRIDE as usize }>(group)?;
            let u32_at = |at: u64| u32::from_le_bytes(std::array::from_fn(|i| block[at as usize + i]));
            let u64_at = |at: u64| u64::from_le_bytes(std::array::from_fn(|i| block[at as usize + i]));
            // A slot in use has the top bit of its byte clear.
            let used = (0..SOURCES_PER_GROUP).filter(|i| block[*i as usize] < 0x80);
            for source in used.map(|i| SOURCE_FIRST + i * SOURCE_STRIDE).filter(|s| RIGHT_STICK_SOURCES.contains(&u32_at(*s))) {
                for (n, list) in SOURCE_LISTS.map(|(n, list)| (u32_at(source + n), u64_at(source + list))) {
                    let n = if n > MAX_MAPPINGS { 0 } else { u64::from(n) };
                    let found = (0..n).filter_map(|m| copy(list + m * 8)).map(u64::from_le_bytes).find_map(live);
                    if found.is_some() {
                        return found;
                    }
                }
            }
        }
        None
    }

    unsafe fn prompt_buttons(&self, prompt: u64) -> u32 {
        if !ptr_ok(prompt) {
            return 0;
        }
        unsafe {
            if ((prompt + PROMPT_FLAGS) as *const u8).read() & PROMPT_USABLE == 0 {
                return 0;
            }
            let count = ((prompt + PROMPT_CONTROL_COUNT) as *const i32).read_unaligned();
            (0..count.clamp(0, MAX_PROMPT_CONTROLS) as u64)
                .map(|i| {
                    let control = prompt + PROMPT_CONTROLS + i * 4;
                    self.buttons((control as *const u16).read_unaligned(), ((control + 2) as *const u8).read())
                })
                .fold(0, |all, buttons| all | buttons)
        }
    }
}

fn gather(shown: u64, prompt: u64) {
    let base = BASE.load(Ordering::Acquire);
    if base != 0 && shown & 0xff != 0 {
        let controls = unsafe { Controls::of_title(base) };
        GATHERED.fetch_or(unsafe { controls.prompt_buttons(prompt) }, Ordering::Relaxed);
        if let Some((ask, names)) = unsafe { controls.prompt_stick(prompt) } {
            stick_prompt_shown(ask, names);
        }
    }
}

fn stick_prompt_shown(ask: StickAsk, names: (u32, u32)) {
    let last = match ask {
        StickAsk::Move => &STICK_MOVE_US,
        StickAsk::Place => &STICK_PLACE_US,
    };
    last.store(super::now().max(1), Ordering::Relaxed);
    let mut logged = STICK_LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if logged.len() < 64 && !logged.contains(&names) {
        logged.push(names);
        let (group, control) = names;
        tracing::info!(
            ?ask,
            group = format_args!("{group:#010x}"),
            control = format_args!("{control:#010x}"),
            "controls: a prompt asks for the right stick"
        );
    }
}

fn publish(pass: &AtomicU32) {
    pass.store(GATHERED.swap(0, Ordering::Relaxed), Ordering::Relaxed);
}

unsafe extern "C" fn prompt_shown(regs: *mut Regs) {
    let regs = unsafe { &*regs };
    gather(regs.rdx, regs.r8);
}

unsafe extern "C" fn world_prompt_shown(regs: *mut Regs) {
    let regs = unsafe { &*regs };
    gather(regs.r8, regs.rdx);
}

unsafe extern "C" fn context_pass_done(_: *mut Regs) {
    publish(&CONTEXT_PROMPTS);
}

unsafe extern "C" fn list_pass_done(_: *mut Regs) {
    publish(&LIST_PROMPTS);
}

/// Follows which pad buttons, and whether the right stick, the title's on-screen
/// prompts ask for.
///
/// # Safety
/// `base` is the mapped image of the known title build and no title thread runs yet.
pub unsafe fn install(base: usize) {
    let placed = unsafe {
        callhook::redirect_call(base + CONTEXT_PASS_LAST_CALL, base + CONTEXT_PASS_TITLE, context_pass_done)
            .and_then(|()| callhook::redirect_call(base + LIST_PASS_LAST_CALL, base + LIST_PASS_END, list_pass_done))
            .and_then(|()| {
                callhook::redirect_call(base + SHOW_WORLD_PROMPT_CALL, base + SHOW_WORLD_PROMPT, world_prompt_shown)
            })
            .and_then(|()| callhook::hook_entry(base + SHOW_PROMPT, &SHOW_PROMPT_PROLOGUE, prompt_shown))
    };
    match placed {
        Ok(()) => {
            BASE.store(base, Ordering::Release);
            tracing::info!("vehicle controls: the handbrake key answers on-screen prompts, the mouse those of the right stick");
        }
        Err(e) => tracing::warn!(error = %e, "vehicle controls: prompts not followed, the handbrake key stays a handbrake and the mouse the camera"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENERATION: u8 = 7;

    struct Title {
        table: Vec<u64>,
        _sources: Vec<Vec<u32>>,
    }

    impl Title {
        fn new(controls: &[&[u32]]) -> Self {
            let stride = CONTROL_STRIDE as usize / 8;
            let sources: Vec<Vec<u32>> = controls.iter().map(|sources| sources.to_vec()).collect();
            let mut table = vec![0u64; stride * (controls.len() + 1)];
            for (i, sources) in sources.iter().enumerate() {
                let entry = stride * (i + 1);
                table[entry + 3] = (sources.len() as u64) << 32;
                table[entry + 4] = sources.as_ptr() as u64;
            }
            Self { table, _sources: sources }
        }

        fn named(mut self, control: usize, name: u32) -> Self {
            self.table[(CONTROL_STRIDE as usize * control + CONTROL_NAME as usize) / 8] = u64::from(name);
            self
        }

        fn controls(&self) -> Controls {
            Controls {
                table: self.table.as_ptr() as u64,
                count: (self.table.len() as u64 * 8 / CONTROL_STRIDE) as u32,
                generation: GENERATION,
            }
        }
    }

    fn prompt(flags: u8, controls: &[(u16, u8)]) -> [u32; 0x98 / 4] {
        let mut prompt = [0u32; 0x98 / 4];
        prompt[PROMPT_FLAGS as usize / 4] = u32::from(flags);
        for (i, &(control, generation)) in controls.iter().enumerate() {
            prompt[PROMPT_CONTROLS as usize / 4 + i] = u32::from(control) | u32::from(generation) << 16;
        }
        prompt[PROMPT_CONTROL_COUNT as usize / 4] = controls.len() as u32;
        prompt
    }

    #[test]
    fn a_prompt_asks_for_the_pad_buttons_its_controls_are_mapped_to() {
        let title = Title::new(&[&[0x1020, 0x3007], &[0x3006], &[0x3009, 0x300b], &[0x1041]]);
        let asks = |flags, controls: &[(u16, u8)]| {
            let prompt = prompt(flags, controls);
            unsafe { title.controls().prompt_buttons(prompt.as_ptr() as u64) }
        };
        assert_eq!(asks(2, &[(1, GENERATION)]), X);
        assert_eq!(asks(4, &[(1, GENERATION)]), X);
        assert_eq!(asks(2, &[(1, GENERATION), (2, GENERATION)]), X | A);
        assert_eq!(asks(2, &[(3, GENERATION)]), RIGHT_SHOULDER);
        assert_eq!(asks(2, &[(4, GENERATION)]), 0);
        assert_eq!(asks(1, &[(1, GENERATION)]), 0);
        assert_eq!(asks(2, &[]), 0);
        assert_eq!(asks(2, &[(1, GENERATION - 1), (1, 0), (0, GENERATION), (5, GENERATION)]), 0);
        assert_eq!(unsafe { title.controls().prompt_buttons(0) }, 0);
    }

    #[test]
    fn a_prompt_asks_for_the_right_stick_by_its_axes_its_name_or_its_group() {
        let title = Title::new(&[&[0x1020, 0x3012], &[0x3010, 0x3011], &[0x3013], &[], &[0x3012], &[0x300d]])
            .named(3, PUZZLE_CONTROLS[1])
            .named(4, PUZZLE_CONTROLS[0])
            .named(5, MENU_CONTROLS[0]);
        let asks = |flags, group: u32, controls: &[(u16, u8)]| {
            let mut prompt = prompt(flags, controls);
            prompt[PROMPT_GROUP as usize / 4] = group;
            unsafe { title.controls().prompt_stick(prompt.as_ptr() as u64) }.map(|(ask, _)| ask)
        };
        let g = GENERATION;
        // Any control on the axes, unless it is the menus'.
        assert_eq!(asks(2, 0, &[(1, g)]), Some(StickAsk::Move));
        assert_eq!(asks(2, 0, &[(5, g)]), None);
        // A puzzle's by its name, whether or not its sources are listed, before any other.
        assert_eq!(asks(2, 0, &[(3, g)]), Some(StickAsk::Place));
        assert_eq!(asks(2, 0, &[(4, g)]), Some(StickAsk::Place));
        assert_eq!(asks(2, 0, &[(1, g), (3, g), (1, g)]), Some(StickAsk::Place));
        // By group, with no control of its own.
        assert_eq!(asks(2, PUZZLE_GROUPS[0], &[]), Some(StickAsk::Place));
        assert_eq!(asks(2, LOOK_GROUPS[0], &[]), Some(StickAsk::Move));
        assert_eq!(asks(2, 0x1234, &[]), None);
        // Not the left stick, the right stick's click, a prompt that is off, or an old control.
        assert_eq!(asks(2, 0, &[(2, g), (6, g)]), None);
        assert_eq!(asks(1, PUZZLE_GROUPS[0], &[(3, g)]), None);
        assert_eq!(asks(2, 0, &[(3, g - 1), (0, g), (7, g)]), None);
        assert!(unsafe { title.controls().prompt_stick(0) }.is_none());
    }

    #[test]
    fn a_live_lock_pick_asks_for_the_right_stick_without_a_prompt() {
        let title = Title::new(&[&[], &[], &[]]).named(1, 0xa987_235f).named(2, PUZZLE_CONTROLS[2]).named(3, PUZZLE_CONTROLS[6]);
        let mut table = title.table.clone();
        let flags = |control: u64| ((control * CONTROL_STRIDE + CONTROL_FLAGS) / 8) as usize;
        for control in 1..=3 {
            table[flags(control)] |= u64::from(CONTROL_ENABLED);
        }
        let mapping = |control: u16| {
            let mut m = [0u8; 0x48];
            m[MAPPING_CONTROL as usize..][..2].copy_from_slice(&control.to_le_bytes());
            m[MAPPING_ACTIVE as usize] = 1;
            m
        };
        let mut mappings = [mapping(1), mapping(2), mapping(3)];
        let list: Vec<u64> = mappings.iter().map(|m| m.as_ptr() as u64).collect();
        // One group with one source in use, the second: the right stick across.
        let source = |code: u32| {
            let mut block = vec![0u8; GROUP_STRIDE as usize];
            block[..16].fill(0xff);
            block[1] = 0;
            let at = (SOURCE_FIRST + SOURCE_STRIDE) as usize;
            block[at..at + 4].copy_from_slice(&code.to_le_bytes());
            block[at + 0x1c..at + 0x20].copy_from_slice(&3u32.to_le_bytes());
            block[at + 0x20..at + 0x28].copy_from_slice(&(list.as_ptr() as u64).to_le_bytes());
            block
        };
        let heard = |table: &[u64], block: &[u8]| {
            let controls = Controls { table: table.as_ptr() as u64, count: 4, generation: GENERATION };
            controls.listened(1, block.as_ptr() as u64)
        };
        let across = source(RIGHT_STICK_SOURCES[0]);
        assert_eq!(heard(&table, &across), Some(PUZZLE_CONTROLS[2]));
        assert_eq!(heard(&table, &source(0x3010)), None, "the left stick");
        // Disabled by a script; then its mapping no longer active. The scripts' own axes, live
        // all the time, never count.
        let mut off = table.clone();
        off[flags(2)] = 0;
        assert_eq!(heard(&off, &across), None);
        mappings[1][MAPPING_ACTIVE as usize] = 0;
        std::hint::black_box(&mut mappings);
        assert_eq!(heard(&table, &across), None);
    }

    #[test]
    fn a_right_stick_prompt_counts_a_moment_after_it_was_last_shown() {
        let shown = 1_000_000;
        assert_eq!(stick_asked_at(shown, 0, 0), None);
        assert_eq!(stick_asked_at(100, 0, 0), None, "never asked, just after the start");
        assert_eq!(stick_asked_at(shown + 100_000, shown, 0), Some(StickAsk::Move));
        assert_eq!(stick_asked_at(shown + 100_000, shown + 90_000, shown), Some(StickAsk::Place));
        assert_eq!(stick_asked_at(shown + STICK_HOLD_US, shown, shown), None);
    }

    #[test]
    fn every_pad_button_source_names_one_distinct_button() {
        let buttons: Vec<u32> = (0x3000..0x3014).map(source_button).filter(|&button| button != 0).collect();
        assert_eq!(buttons.len(), 14);
        assert_eq!(buttons.iter().fold(0, |all, button| all | button), 0x3fff);
        assert!(buttons.iter().all(|button| button.is_power_of_two()));
    }

    #[test]
    fn a_finished_pass_replaces_only_its_own_prompts() {
        let show = |buttons| GATHERED.fetch_or(buttons, Ordering::Relaxed);
        assert_eq!(prompted_buttons(), 0);
        show(X);
        assert_eq!(prompted_buttons(), 0);
        unsafe { context_pass_done(std::ptr::null_mut()) };
        assert_eq!(prompted_buttons(), X);
        show(B);
        unsafe { list_pass_done(std::ptr::null_mut()) };
        assert_eq!(prompted_buttons(), X | B);
        unsafe { context_pass_done(std::ptr::null_mut()) };
        assert_eq!(prompted_buttons(), B);
        unsafe { list_pass_done(std::ptr::null_mut()) };
        assert_eq!(prompted_buttons(), 0);
    }
}
