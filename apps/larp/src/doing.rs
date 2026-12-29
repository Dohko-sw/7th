//! What the player does in the story, for their Discord profile (`docs/presence.md`): read from the
//! game now and then, never written. Only on build 1.0.2.1, and only when there is a profile to show
//! it on; anything else is [`Doing::Unknown`].

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use larp_weather::game::{Image, Natives, scan_natives};
use seventh_presence::{Doing, Now, Story};

/// The game is asked no more often than this.
const ASK: Duration = Duration::from_secs(2);
/// Without a script that runs for so long, the game is paused.
const PAUSED: Duration = Duration::from_secs(6);

const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
const GET_PLAYER_WANTED_LEVEL: u64 = 0xF674_0262_543A_CD06;
const GET_VEHICLE_PED_IS_USING: u64 = 0xE5D1_5782_9F6B_52FE;
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const IS_PED_SWIMMING: u64 = 0xED6A_4B3D_621C_D89C;

/// The two people of the story, by their model.
const PEOPLE: [(u64, &str); 2] = [(0x6B13_B6B4_3F95_9856, "Lucia"), (0xFBF1_DAE4_1545_B75D, "Jason")];

/// The scripts' tick has something to do here.
static ON: AtomicBool = AtomicBool::new(false);
static ASKER: Mutex<Option<Asker>> = Mutex::new(None);
static SEEN: Mutex<Option<(Instant, Story)>> = Mutex::new(None);

struct Asker {
    natives: Natives,
    base: usize,
    mission: Option<usize>,
    next: Instant,
}

/// Before the title runs, after the script tick was installed.
pub fn install(blake3_hex: &str, base: usize) {
    if std::env::var("LARP_PRELOAD").is_ok_and(|v| v == "1") {
        // The launcher tells of this run.
        return;
    }
    if !seventh_presence::start(|| Some(now())) || crate::online::wanted() {
        return;
    }
    if blake3_hex != crate::spawn_spot::BUILD_1021_BLAKE3 || crate::spawn_spot::original_player_ped_id() == 0 {
        return;
    }
    let Some(img) = Image::at(base) else { return };
    let mission = larp_game::hooks::hooks(blake3_hex).and_then(|h| h.weather).map(|w| base + w.globals.on_mission_flag);
    let natives = Natives::new(scan_natives(&img));
    *ASKER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Asker { natives, base, mission, next: Instant::now() });
    ON.store(true, Ordering::Release);
}

/// Whether [`on_script_tick`] is to be called; a relaxed load.
#[inline]
pub fn active() -> bool {
    ON.load(Ordering::Relaxed)
}

/// From the `PLAYER_PED_ID` detour, on the live script thread.
pub fn on_script_tick() {
    let Ok(mut asker) = ASKER.try_lock() else { return };
    let Some(a) = asker.as_mut() else { return };
    let now = Instant::now();
    if now < a.next {
        return;
    }
    a.next = now + ASK;
    if a.natives.faults.spent() {
        ON.store(false, Ordering::Relaxed);
        *SEEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
        return;
    }
    // SAFETY: on a game script thread, as the caller says; the build was checked in `install`.
    if let Some(story) = unsafe { a.ask() } {
        *SEEN.lock().unwrap_or_else(PoisonError::into_inner) = Some((now, story));
    }
}

impl Asker {
    /// `None` while there is no player.
    ///
    /// # Safety
    /// On a game script thread of build 1.0.2.1.
    unsafe fn ask(&mut self) -> Option<Story> {
        // SAFETY: the caller's; each command gets the cells its parameters take.
        unsafe {
            let ped = crate::spawn_spot::call_native(self.base, crate::spawn_spot::PLAYER_PED_ID, &[])?;
            let ped = [ped[0], ped[1]];
            if ped == [0, 0] {
                return None;
            }
            let n = &mut self.natives;
            let yes = |r: Option<[u64; 4]>| r.is_some_and(|r| r[0] & 0xFF != 0);
            let model = |n: &mut Natives, e: [u64; 2]| n.call(GET_ENTITY_MODEL, &e).map_or(0, |r| r[0]);
            let doing = if yes(n.call(IS_PED_IN_ANY_VEHICLE, &[ped[0], ped[1], 0, 0, 0])) {
                let v = n.call(GET_VEHICLE_PED_IS_USING, &[ped[0], ped[1], 0]).map(|r| [r[0], r[1]]).filter(|v| *v != [0, 0]);
                Doing::Riding(v.and_then(|v| seventh_house::vehicles::known_name(model(n, v))))
            } else if yes(n.call(IS_PED_SWIMMING, &ped)) {
                Doing::Swimming
            } else {
                Doing::OnFoot
            };
            Some(Story {
                who: person(model(n, ped)),
                mission: self.mission.is_some_and(|at| (*(at as *const AtomicU8)).load(Ordering::Relaxed) != 0),
                stars: n.call(GET_PLAYER_WANTED_LEVEL, &ped).map_or(0, |r| (r[0] as i32).clamp(0, 6) as u8),
                doing,
            })
        }
    }
}

fn person(model: u64) -> Option<&'static str> {
    PEOPLE.iter().find(|p| p.0 == model).map(|p| p.1)
}

fn now() -> Now {
    if crate::online::wanted() {
        return crate::online::presence();
    }
    if crate::bench_route::active() {
        return Now::Story(Story { doing: Doing::Bench, ..Story::default() });
    }
    let seen = *SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    Now::Story(told(seen.map(|(at, story)| (at.elapsed(), story)), active()))
}

/// From what was seen last, how long ago, and whether the game is asked at all.
fn told(seen: Option<(Duration, Story)>, asked: bool) -> Story {
    match seen {
        _ if !asked => Story::default(),
        None => Story { doing: Doing::Starting, ..Story::default() },
        Some((ago, story)) if ago > PAUSED => Story { doing: Doing::Paused, ..story },
        Some((_, story)) => story,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_that_stops_answering_is_paused_and_one_never_asked_says_nothing() {
        let story = Story { who: person(PEOPLE[1].0), mission: true, stars: 2, doing: Doing::OnFoot };
        assert_eq!(story.who, Some("Jason"));
        assert_eq!(told(None, true).doing, Doing::Starting);
        assert_eq!(told(Some((ASK, story)), true), story);
        assert_eq!(told(Some((PAUSED * 2, story)), true), Story { doing: Doing::Paused, ..story });
        assert_eq!(told(Some((ASK, story)), false), Story::default());
        assert_eq!(told(None, false), Story::default());
        assert_eq!(person(1), None);
    }

    #[cfg(feature = "online")]
    #[test]
    fn the_people_and_the_commands_are_those_of_the_online_mode() {
        use larp_online::natives::id;
        for (hash, cells, theirs) in [
            (GET_ENTITY_MODEL, 2, id::GET_ENTITY_MODEL),
            (GET_PLAYER_WANTED_LEVEL, 2, id::GET_PLAYER_WANTED_LEVEL),
            (GET_VEHICLE_PED_IS_USING, 3, id::GET_VEHICLE_PED_IS_USING),
            (IS_PED_IN_ANY_VEHICLE, 5, id::IS_PED_IN_ANY_VEHICLE),
            (IS_PED_SWIMMING, 2, id::IS_PED_SWIMMING),
        ] {
            assert_eq!((hash, cells), (theirs.hash, theirs.cells), "{}", theirs.name);
        }
    }
}
