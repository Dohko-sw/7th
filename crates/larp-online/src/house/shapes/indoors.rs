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
//! - **The other wind.** The weather writes its speed at two places: for the one above, and for what
//!   the graphics card moves (hair, clothes, leaves), which some of the game's questions about the
//!   wind read too. That one has two layers of noise and gusts of its own, all of them speeds. All
//!   are 0 while inside. None of it asks where the player is: under the map it blows the same.
//!
//! All are calls the title makes; the calls go to us, and we make them.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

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

/// The weather's two calls that give the wind its angle and its speed.
const WEATHER_CALLS: [Code; 2] = [
    Code {
        name: "the weather's call for its wind",
        rva: 0x6E_748A,
        bytes: "E8 F1 03 00 00 8B 05 FB EC 45 0A 41 BE FF FF FF",
    },
    Code {
        name: "the settled weather's call for its wind",
        rva: 0x1D9_0776,
        bytes: "E8 05 71 95 FE 48 8B 05 36 57 DB 08 48 8B 44 30",
    },
];
const WEATHER: Code = Code {
    name: "the weather's wind",
    rva: 0x6E_7880,
    bytes: "56 48 83 EC 50 C5 F8 29 7C 24 40 C5 F8 29 74 24 30 48 8D 74 24 20 C5 F8 28 F1 C5 F8 28 C8 C5 F8",
};
/// Where it keeps the speed for the graphics card.
const WEATHER_STORE: Code = Code {
    name: "where the weather's wind is kept",
    rva: 0x6E_78CE,
    bytes: "C5 FA 11 35 F6 86 90 09 C5 F8 28 C6 C5 F8 28 74 24 30 48 83 C4 50 5E E9",
};
const GUSTS_CALL: Code = Code {
    name: "the call for the frame's gusts",
    rva: 0xB0_BFEF,
    bytes: "E8 EC 03 00 00 E8 77 00 00 00 E8 92 00 00 00 8A",
};
const GUSTS: Code = Code {
    name: "the frame's gusts",
    rva: 0xB0_C3E0,
    bytes: "56 57 48 81 EC 98 00 00 00 C5 78 29 84 24 80 00 00 00 C5 F8 29 7C 24 70 C5 F8 29 74 24 60 E8 1D 1B 00 00 E8",
};
const GUST_COUNT: Code = Code {
    name: "the count of the gusts",
    rva: 0xB0_C408,
    bytes: "83 3D 8D 3C 4E 09 00 C5 F8 28 F0 74 32 31 F6 48",
};
const SWAY_STORE: Code = Code {
    name: "where the sway in the wind is kept",
    rva: 0x546_E2F9,
    bytes: "C5 FA 11 05 CF 1C B8 04",
};
const NOISE_STORE: Code = Code {
    name: "where the noise of the wind is kept",
    rva: 0x546_E352,
    bytes: "C5 FA 11 05 7A 1C B8 04",
};

/// The speed for the frame's wind, and the one for the graphics card.
const SPEEDS: [usize; 2] = [0x9E7_0DA0, 0x9FE_FFCC];
/// How far things sway, and the speeds of the two layers of noise: written anew just before the gusts.
const NOISE: [usize; 3] = [0x9FE_FFD0, 0x9FE_FFD4, 0x9FE_FFD8];
const GUSTS_NOW: usize = 0x9FF_009C;

static INSIDE: AtomicBool = AtomicBool::new(false);
/// The title's, once the calls are ours.
static BASE: AtomicUsize = AtomicUsize::new(0);
static WEATHERS: AtomicUsize = AtomicUsize::new(0);
static GUSTERS: AtomicUsize = AtomicUsize::new(0);
/// The speed the weather last gave, as bits; and whether 0 stands in its place.
static BLOWS: AtomicU32 = AtomicU32::new(0);
static STILL: AtomicBool = AtomicBool::new(false);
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
    let title: extern "win64" fn(*mut f32, *mut [f32; 4]) =
        unsafe { std::mem::transmute(WINDS.load(Acquire)) };
    title(speed, direction);
    if INSIDE.load(Relaxed) {
        // SAFETY: the title's own place for the speed, that its function just wrote.
        unsafe { speed.write(0.0) };
    }
}

extern "win64" fn on_weather(angle: f32, speed: f32) {
    // SAFETY: as above, with the title's own two arguments.
    let title: extern "win64" fn(f32, f32) = unsafe { std::mem::transmute(WEATHERS.load(Acquire)) };
    BLOWS.store(speed.to_bits(), Relaxed);
    title(angle, if INSIDE.load(Relaxed) { 0.0 } else { speed });
}

/// Once a frame, after the weather and before anything is given to the graphics card.
extern "win64" fn on_gusts() {
    let base = BASE.load(Acquire);
    let speeds = SPEEDS.map(|a| (base + a) as *mut f32);
    // SAFETY: the title's own plain numbers, whose places the compared code writes and reads, on the
    // thread that does both; and its own function, that takes nothing.
    unsafe {
        if INSIDE.load(Relaxed) {
            // The weather does not give it each frame when it is held: what it gave before is there.
            if !STILL.swap(true, Relaxed) && speeds[1].read() != 0.0 {
                BLOWS.store(speeds[1].read().to_bits(), Relaxed);
            }
            speeds.iter().for_each(|s| s.write(0.0));
            NOISE
                .iter()
                .for_each(|a| ((base + a) as *mut f32).write(0.0));
            ((base + GUSTS_NOW) as *mut u32).write(0);
            return;
        }
        if STILL.swap(false, Relaxed) {
            speeds
                .iter()
                .for_each(|s| s.write(f32::from_bits(BLOWS.load(Relaxed))));
        }
        let title: extern "win64" fn() = std::mem::transmute(GUSTERS.load(Acquire));
        title();
    }
}

fn install(base: usize, size: usize) -> R<()> {
    if size < super::DATA_END {
        return Err("the title's image is smaller than build 1.0.2.1's".into());
    }
    let sites = [
        &SUN_CALL,
        &SUN,
        &DARK,
        &WIND_CALL,
        &WIND,
        &WEATHER,
        &WEATHER_STORE,
        &GUSTS_CALL,
        &GUSTS,
        &GUST_COUNT,
        &SWAY_STORE,
        &NOISE_STORE,
    ];
    if let Some(s) = sites
        .into_iter()
        .chain(&WEATHER_CALLS)
        .find(|s| !s.holds(base))
    {
        return Err(format!("{} is not what build 1.0.2.1 has there", s.name));
    }
    let page = patch::near(base, size)?;
    let sun = patch::prepare(
        page,
        0,
        base,
        &SUN_CALL,
        on_sun as *const () as usize,
        Some(base + SUN.rva),
    )?;
    let wind = patch::prepare(
        page,
        1,
        base,
        &WIND_CALL,
        on_wind as *const () as usize,
        Some(base + WIND.rva),
    )?;
    let gusts = patch::prepare(
        page,
        2,
        base,
        &GUSTS_CALL,
        on_gusts as *const () as usize,
        Some(base + GUSTS.rva),
    )?;
    let weather = |n, call| {
        patch::prepare(
            page,
            n,
            base,
            call,
            on_weather as *const () as usize,
            Some(base + WEATHER.rva),
        )
    };
    let [first, settled] = [
        weather(3, &WEATHER_CALLS[0])?,
        weather(4, &WEATHER_CALLS[1])?,
    ];
    SUNS.store(sun.original, Release);
    WINDS.store(wind.original, Release);
    GUSTERS.store(gusts.original, Release);
    WEATHERS.store(first.original, Release);
    BASE.store(base, Release);
    patch::commit(page, &[sun, wind, gusts, first, settled])
}

/// No sun, no moon and no wind from the next frame, or all of it as the game has it again. Goes
/// into the title at the first `true`, once.
pub(crate) fn indoors(on: bool) {
    static THERE: OnceLock<bool> = OnceLock::new();
    if on {
        THERE.get_or_init(|| {
            let r = IMAGE.get().ok_or_else(|| "the title is not known".to_owned()).and_then(|&(base, size)| install(base, size));
            match &r {
                Ok(()) => tracing::info!("online: home: no sun and no wind inside, the graphics card's and its gusts too: on"),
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

    /// `INSIDE` is one for all the tests.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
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
        assert_eq!(
            ask(),
            (1, 0.0, 1.0),
            "the direction stays one: it may be made a unit again"
        );
        indoors(false);
        assert_eq!(ask(), (0, 7.5, 1.0));
    }

    #[test]
    fn the_calls_go_where_the_functions_are() {
        let weathers = WEATHER_CALLS.iter().map(|c| (c, &WEATHER));
        for (call, to) in [
            (&SUN_CALL, &SUN),
            (&WIND_CALL, &WIND),
            (&GUSTS_CALL, &GUSTS),
        ]
        .into_iter()
        .chain(weathers)
        {
            let b: Vec<u8> = call
                .bytes
                .split(' ')
                .take(5)
                .map(|b| u8::from_str_radix(b, 16).unwrap())
                .collect();
            let far = i32::from_le_bytes(b[1..].try_into().unwrap());
            assert_eq!(
                (b[0], call.rva as i64 + 5 + i64::from(far)),
                (0xE8, to.rva as i64),
                "{}",
                call.name
            );
        }
    }

    /// Our addresses are those the compared code itself writes and reads.
    #[test]
    fn the_winds_places_are_those_of_the_titles_own_code() {
        for (code, at, end, to) in [
            (&WEATHER_STORE, 4, 8, SPEEDS[1]),
            (&SWAY_STORE, 4, 8, NOISE[0]),
            (&NOISE_STORE, 4, 8, NOISE[1]),
            (&GUST_COUNT, 2, 7, GUSTS_NOW),
        ] {
            let b: Vec<u8> = code
                .bytes
                .split(' ')
                .map(|b| u8::from_str_radix(b, 16).unwrap())
                .collect();
            let far = i32::from_le_bytes(b[at..at + 4].try_into().unwrap());
            assert_eq!(
                (code.rva + end) as i64 + i64::from(far),
                to as i64,
                "{}",
                code.name
            );
        }
    }

    static GUSTED: AtomicUsize = AtomicUsize::new(0);
    extern "win64" fn gusted() {
        GUSTED.fetch_add(1, Relaxed);
    }
    /// What the title does with the speed it is given.
    extern "win64" fn weathered(_angle: f32, speed: f32) {
        for a in SPEEDS {
            // SAFETY: the test's own image.
            unsafe { ((BASE.load(Relaxed) + a) as *mut f32).write(speed) };
        }
    }

    #[test]
    fn the_other_wind_is_still_inside_and_blows_again_outside() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut image = vec![0u8; super::super::DATA_END];
        let base = image.as_mut_ptr() as usize;
        BASE.store(base, Release);
        GUSTERS.store(gusted as *const () as usize, Release);
        WEATHERS.store(weathered as *const () as usize, Release);
        // SAFETY: inside the test's own image.
        let read = |a: usize| unsafe { ((base + a) as *const f32).read() };
        let noise = || unsafe {
            NOISE
                .iter()
                .for_each(|a| ((base + a) as *mut f32).write(3.0));
            ((base + GUSTS_NOW) as *mut u32).write(4);
        };
        let winds = || (SPEEDS.map(read), NOISE.map(read), read(GUSTS_NOW).to_bits());

        on_weather(1.0, 6.0);
        noise();
        on_gusts();
        assert_eq!(
            (winds(), GUSTED.load(Relaxed)),
            (([6.0; 2], [3.0; 3], 4), 1),
            "the game's own outside"
        );
        // Inside, the weather held: it does not give its wind again.
        INSIDE.store(true, Relaxed);
        noise();
        on_gusts();
        assert_eq!(
            (winds(), GUSTED.load(Relaxed)),
            (([0.0; 2], [0.0; 3], 0), 1)
        );
        INSIDE.store(false, Relaxed);
        noise();
        on_gusts();
        assert_eq!(
            (winds(), GUSTED.load(Relaxed)),
            (([6.0; 2], [3.0; 3], 4), 2),
            "it blows as before"
        );
        // Inside, and the weather changes meanwhile.
        INSIDE.store(true, Relaxed);
        on_gusts();
        on_weather(1.0, 9.0);
        assert_eq!(SPEEDS.map(read), [0.0; 2], "not even until the gusts");
        on_gusts();
        INSIDE.store(false, Relaxed);
        on_gusts();
        assert_eq!(SPEEDS.map(read), [9.0; 2], "the weather's of now");
    }

    #[test]
    fn any_other_byte_leaves_the_title_alone() {
        let image = vec![0u8; super::super::DATA_END];
        assert!(
            install(image.as_ptr() as usize, 4096)
                .unwrap_err()
                .contains("smaller")
        );
        assert!(
            install(image.as_ptr() as usize, image.len())
                .unwrap_err()
                .contains("not what build")
        );
        assert!(image.iter().all(|b| *b == 0));
    }
}
