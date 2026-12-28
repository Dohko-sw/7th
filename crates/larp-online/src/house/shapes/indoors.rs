//! While the player is in an interior of ours, the game gives them what it gives in a room of its
//! own that has no daylight. Ours is no room to it: it stands in the open, and nothing we make
//! stops the sun or the wind.
//!
//! - **Sun and moon.** Once a frame the game asks whether the room the view is in takes direct
//!   light from outside, and if not sets its strength to 0. The answer is ours while inside.
//! - **Wind.** Once a frame one function gives the wind's speed and direction to all that moves by
//!   it. The speed is 0 while inside. (`SET_WIND_SPEED` would not do: the game takes the greater of
//!   what it is given and the weather's.)
//!
//! Both are calls the title makes at one place each; the calls go to us, and we make them.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

use super::IMAGE;
use super::mem::{Code, R};
use super::patch;

const SUN_CALL: Code = Code {
    name: "the question whether a room has no daylight",
    rva: 0x49_6C7F,
    bytes: "E8 9C 03 00 00 84 C0 0F 85 21 02 00 00",
};
const SUN: Code = Code {
    name: "the answer whether a room has no daylight",
    rva: 0x49_7020,
    bytes: "48 83 EC 28 48 8B 05 AD D8 A7 09 48 85 C0 75 13 31 C9 8B 15 04 11 9C 09 31 C0 85 D2 79 0E 48 83",
};
/// What that answer does: the strength of the direct light is 0.
const DARK: Code = Code {
    name: "the direct light of a room without daylight",
    rva: 0x49_6EAD,
    bytes: "C7 05 95 1E 6B 0A 00 00 00 00 E9 D0 FD FF FF",
};
const WIND_CALL: Code = Code {
    name: "the call for the frame's wind",
    rva: 0xB0_CC4E,
    bytes: "E8 2D 08 00 00 C5 FA 10 07 48 8B 35 AA 82 33 09",
};
const WIND: Code = Code {
    name: "the frame's wind",
    rva: 0xB0_D480,
    bytes: "56 57 53 48 83 EC 30 C5 FA 10 05 11 39 36 09 48 8D 5C 24 20 48 89 CF 48 89 D6 C5 FA 11 01 48 89",
};

static INSIDE: AtomicBool = AtomicBool::new(false);
static SUNS: AtomicUsize = AtomicUsize::new(0);
static WINDS: AtomicUsize = AtomicUsize::new(0);

extern "win64" fn on_sun() -> u8 {
    // SAFETY: the title's own function, compared before the call came here; it takes nothing.
    let title: extern "win64" fn() -> u8 = unsafe { std::mem::transmute(SUNS.load(Acquire)) };
    let r = title();
    if INSIDE.load(Relaxed) { 1 } else { r }
}

extern "win64" fn on_wind(speed: *mut f32, direction: *mut [f32; 4]) {
    // SAFETY: as above, with the title's own two arguments.
    let title: extern "win64" fn(*mut f32, *mut [f32; 4]) = unsafe { std::mem::transmute(WINDS.load(Acquire)) };
    title(speed, direction);
    if INSIDE.load(Relaxed) {
        // SAFETY: the title's own place for the speed, that its function just wrote.
        unsafe { speed.write(0.0) };
    }
}

fn install(base: usize, size: usize) -> R<()> {
    if size < super::DATA_END {
        return Err("the title's image is smaller than build 1.0.2.1's".into());
    }
    if let Some(s) = [&SUN_CALL, &SUN, &DARK, &WIND_CALL, &WIND].into_iter().find(|s| !s.holds(base)) {
        return Err(format!("{} is not what build 1.0.2.1 has there", s.name));
    }
    let page = patch::near(base, size)?;
    let sun = patch::prepare(page, 0, base, &SUN_CALL, on_sun as *const () as usize, Some(base + SUN.rva))?;
    let wind = patch::prepare(page, 1, base, &WIND_CALL, on_wind as *const () as usize, Some(base + WIND.rva))?;
    SUNS.store(sun.original, Release);
    WINDS.store(wind.original, Release);
    patch::commit(page, &[sun, wind])
}

/// No sun, no moon and no wind from the next frame, or all of it as the game has it again. Goes
/// into the title at the first `true`, once.
pub(crate) fn indoors(on: bool) {
    static THERE: OnceLock<bool> = OnceLock::new();
    if on {
        THERE.get_or_init(|| {
            let r = IMAGE.get().ok_or_else(|| "the title is not known".to_owned()).and_then(|&(base, size)| install(base, size));
            match &r {
                Ok(()) => tracing::info!("online: home: no sun and no wind inside: on"),
                Err(why) => tracing::warn!("online: home: no sun and no wind inside: off: {why}"),
            }
            r.is_ok()
        });
    }
    INSIDE.store(on, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "win64" fn daylight() -> u8 {
        0
    }
    extern "win64" fn breeze(speed: *mut f32, direction: *mut [f32; 4]) {
        // SAFETY: the test's own two places.
        unsafe {
            *speed = 7.5;
            *direction = [0.0, 1.0, 0.0, 0.0];
        }
    }

    #[test]
    fn inside_there_is_neither_daylight_nor_wind_and_outside_both_are_the_games() {
        SUNS.store(daylight as *const () as usize, Release);
        WINDS.store(breeze as *const () as usize, Release);
        let ask = || {
            let (mut speed, mut direction) = (0.0, [0.0; 4]);
            on_wind(&mut speed, &mut direction);
            (on_sun(), speed, direction[1])
        };
        assert_eq!(ask(), (0, 7.5, 1.0));
        // Without the title it only says so, and what is asked still follows.
        indoors(true);
        assert_eq!(ask(), (1, 0.0, 1.0), "the direction stays one: it may be made a unit again");
        indoors(false);
        assert_eq!(ask(), (0, 7.5, 1.0));
    }

    #[test]
    fn the_calls_go_where_the_functions_are() {
        for (call, to) in [(&SUN_CALL, &SUN), (&WIND_CALL, &WIND)] {
            let b: Vec<u8> = call.bytes.split(' ').take(5).map(|b| u8::from_str_radix(b, 16).unwrap()).collect();
            let far = i32::from_le_bytes(b[1..].try_into().unwrap());
            assert_eq!((b[0], call.rva as i64 + 5 + i64::from(far)), (0xE8, to.rva as i64), "{}", call.name);
        }
    }

    #[test]
    fn any_other_byte_leaves_the_title_alone() {
        let image = vec![0u8; super::super::DATA_END];
        assert!(install(image.as_ptr() as usize, 4096).unwrap_err().contains("smaller"));
        assert!(install(image.as_ptr() as usize, image.len()).unwrap_err().contains("not what build"));
        assert!(image.iter().all(|b| *b == 0));
    }
}
