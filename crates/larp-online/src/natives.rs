//! The script commands the client uses, by their 64-bit ids (the game's own hashes, as the
//! ScriptHook VI database lists them), and the game seen through them: the [`Game`] trait, so the
//! state machine runs the same against the title ([`GameNatives`]) and against a fake in the tests.
//!
//! Argument cells: a `Vector3` is two cells (`x | y << 32`, then `z`), an entity handle is 128
//! bits (two cells), a model key is one 64-bit cell, a bool or an int one cell, a float its bits.

use std::collections::HashMap;

/// A 128-bit entity handle, as the script commands pass it.
pub type Entity = [u64; 2];

/// One script command: its id, name and how many argument cells it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id {
    pub hash: u64,
    pub name: &'static str,
    pub cells: usize,
}

const fn id(hash: u64, name: &'static str, cells: usize) -> Id {
    Id { hash, name, cells }
}

/// The ids. Cells: `e` 2, `v` 2, `h` 1, `i`/`b`/`f` 1, `a` (a pointer) 1.
pub mod id {
    use super::{Id, id};

    pub const PLAYER_PED_ID: Id = id(0x6471_F11F_F69D_8A77, "PLAYER_PED_ID", 0);
    pub const GET_FRAME_COUNT: Id = id(0x030E_FF3E_8820_56A7, "GET_FRAME_COUNT", 0);
    pub const GET_ID_OF_THIS_THREAD: Id = id(0x9410_969F_AAAD_A3CB, "GET_ID_OF_THIS_THREAD", 0);
    pub const GET_IS_LOADING_SCREEN_ACTIVE: Id = id(0x6F9A_64F3_8E2B_40A7, "GET_IS_LOADING_SCREEN_ACTIVE", 0);
    pub const IS_SCREEN_FADED_OUT: Id = id(0x20D0_07B8_0AB8_D37F, "IS_SCREEN_FADED_OUT", 0);
    pub const IS_SCREEN_FADED_IN: Id = id(0x0430_B50D_C806_5BD9, "IS_SCREEN_FADED_IN", 0);
    /// `(e)` -> b: the world's collision is streamed in around the entity.
    pub const HAS_COLLISION_LOADED_AROUND_ENTITY: Id =
        id(0xAD46_30A3_414E_9FF6, "HAS_COLLISION_LOADED_AROUND_ENTITY", 2);
    /// ms of game time; stops while the game is paused.
    pub const GET_GAME_TIMER: Id = id(0x582C_0998_B098_1713, "GET_GAME_TIMER", 0);
    /// `(b)`
    pub const SET_GAME_PAUSED: Id = id(0xD74E_21B5_0513_F772, "SET_GAME_PAUSED", 1);
    /// `(e, b, b)`
    pub const CLEAR_PED_TASKS_IMMEDIATELY: Id = id(0x834C_DF67_555C_B075, "CLEAR_PED_TASKS_IMMEDIATELY", 4);
    /// `(b render, b ease, i ease_ms, b, b, i)`
    pub const RENDER_SCRIPT_CAMS: Id = id(0x1B6B_D1B0_CCD7_EE98, "RENDER_SCRIPT_CAMS", 6);
    /// `(e, b)`: a frozen ped plays its animations in place and goes nowhere.
    pub const FREEZE_ENTITY_POSITION: Id = id(0x294E_68AB_8261_0485, "FREEZE_ENTITY_POSITION", 3);
    /// `(b)`: the calling script thread keeps running under the game's pause (VI:MP's
    /// `pause_keep_running`).
    pub const SET_THIS_SCRIPT_CAN_BE_PAUSED: Id = id(0x8609_15E7_CDEA_C891, "SET_THIS_SCRIPT_CAN_BE_PAUSED", 1);
    pub const DOES_ENTITY_EXIST: Id = id(0xD1F0_E988_2BD4_2914, "DOES_ENTITY_EXIST", 2);
    /// `(e, b alive)` -> v
    pub const GET_ENTITY_COORDS: Id = id(0x6C66_0BB2_5792_A0F9, "GET_ENTITY_COORDS", 3);
    /// `(e)` -> f, radians on this build.
    pub const GET_ENTITY_HEADING: Id = id(0x91D0_AAF8_3DCF_226A, "GET_ENTITY_HEADING", 2);
    /// `(e, v, b, b, b, f)`
    pub const SET_ENTITY_COORDS_NO_OFFSET: Id = id(0x53E2_5C7A_DC65_CCAE, "SET_ENTITY_COORDS_NO_OFFSET", 8);
    /// `(e, f)`
    pub const SET_ENTITY_HEADING: Id = id(0xBA3B_9AE4_30D4_63F9, "SET_ENTITY_HEADING", 3);
    /// `(e, v)`
    pub const SET_ENTITY_VELOCITY: Id = id(0x9169_2E90_E366_4484, "SET_ENTITY_VELOCITY", 4);
    pub const GET_PLAYER_INDEX: Id = id(0x26A8_372B_B81C_7A4F, "GET_PLAYER_INDEX", 0);
    /// `(i player, v, f heading, b, b, b, b, b, b)`
    pub const START_PLAYER_TELEPORT: Id = id(0xA122_59A4_2077_DD3A, "START_PLAYER_TELEPORT", 10);
    pub const SET_MAX_WANTED_LEVEL: Id = id(0x11DC_91E6_D75B_42D3, "SET_MAX_WANTED_LEVEL", 1);
    /// `(e ped)` on this build (VI:MP passes the player ped).
    pub const CLEAR_PLAYER_WANTED_LEVEL: Id = id(0x6D73_8559_B1B4_6693, "CLEAR_PLAYER_WANTED_LEVEL", 2);
    pub const IS_PED_WALKING: Id = id(0xD464_F8E5_21B3_E7B4, "IS_PED_WALKING", 2);
    pub const IS_PED_RUNNING: Id = id(0xE890_D75D_3AD7_9003, "IS_PED_RUNNING", 2);
    pub const IS_PED_SPRINTING: Id = id(0xD3F0_3E97_A81B_A832, "IS_PED_SPRINTING", 2);
    pub const IS_PED_JUMPING: Id = id(0xFF5F_4068_3125_43A6, "IS_PED_JUMPING", 2);
    pub const IS_PED_FALLING: Id = id(0x0E3B_205C_046D_5EFD, "IS_PED_FALLING", 2);
    pub const IS_PED_RAGDOLL: Id = id(0xA7E3_A4AA_B81B_1688, "IS_PED_RAGDOLL", 2);
    pub const IS_PED_DUCKING: Id = id(0x4A3A_1814_99F7_9EF6, "IS_PED_DUCKING", 2);
    pub const IS_PED_SWIMMING: Id = id(0xED6A_4B3D_621C_D89C, "IS_PED_SWIMMING", 2);
    pub const IS_PED_CLIMBING: Id = id(0xB740_19DC_AC17_34B0, "IS_PED_CLIMBING", 2);
    /// `(e, b, b, b)`
    pub const IS_PED_IN_ANY_VEHICLE: Id = id(0xE2DA_35F4_6685_4298, "IS_PED_IN_ANY_VEHICLE", 5);
    /// `(h, b)`
    pub const REQUEST_MODEL: Id = id(0x9DB9_03CF_05D7_01C5, "REQUEST_MODEL", 2);
    pub const HAS_MODEL_LOADED: Id = id(0x622A_2E49_ED7C_4747, "HAS_MODEL_LOADED", 1);
    pub const IS_MODEL_VALID: Id = id(0xF848_F103_C6D3_7271, "IS_MODEL_VALID", 1);
    pub const SET_MODEL_AS_NO_LONGER_NEEDED: Id = id(0xD742_B065_B526_9106, "SET_MODEL_AS_NO_LONGER_NEEDED", 1);
    /// The game's ped creation (`VI_CREATE_PED_ASYNC`, params `avfbbbaaibei` in the database:
    /// taken as model, position, heading, then zeros). NOT verified on this build: see
    /// `Config::peds`.
    pub const VI_CREATE_PED_ASYNC: Id = id(0x84FA_C91E_D5FE_7B56, "VI_CREATE_PED_ASYNC", 14);
    pub const SET_ENTITY_INVINCIBLE: Id = id(0x3BD9_0347_5A3C_78C9, "SET_ENTITY_INVINCIBLE", 3);
    pub const SET_PED_CAN_RAGDOLL: Id = id(0xA95A_B1D5_4ED7_C88F, "SET_PED_CAN_RAGDOLL", 3);
    pub const SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT: Id =
        id(0x16F5_45DA_2066_C11A, "SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", 3);
    pub const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: Id =
        id(0x9268_240B_6075_56B2, "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", 3);
    /// `(e, b, b)`
    pub const SET_ENTITY_AS_MISSION_ENTITY: Id = id(0xF7D1_A791_23E6_3D77, "SET_ENTITY_AS_MISSION_ENTITY", 4);
    pub const SET_ENTITY_VISIBLE: Id = id(0x37B2_7ED0_E86B_4B03, "SET_ENTITY_VISIBLE", 3);
    /// `(e, i alpha, b)`
    pub const SET_ENTITY_ALPHA: Id = id(0xE261_8458_F208_96D4, "SET_ENTITY_ALPHA", 4);
    /// `(a: the address of the handle, cleared by the call)`
    pub const DELETE_PED: Id = id(0x066C_9A3A_33F1_0EBF, "DELETE_PED", 1);
    pub const DELETE_ENTITY: Id = id(0x42E6_5B68_B32C_7387, "DELETE_ENTITY", 1);
    pub const SCRIPT_THREAD_ITERATOR_RESET: Id = id(0x2327_97B2_C6C7_D147, "SCRIPT_THREAD_ITERATOR_RESET", 0);
    pub const SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID: Id =
        id(0x817C_8283_C31C_04E9, "SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID", 0);
    /// `(i thread)` -> h
    pub const GET_HASH_OF_THREAD: Id = id(0xCA4D_7C2F_8DB3_4762, "GET_HASH_OF_THREAD", 1);
    pub const TERMINATE_THREAD: Id = id(0xBF15_E5AD_7812_AD51, "TERMINATE_THREAD", 1);
}

/// Every command, for the check at install.
pub const ALL: [Id; 51] = [
    id::PLAYER_PED_ID,
    id::GET_FRAME_COUNT,
    id::GET_ID_OF_THIS_THREAD,
    id::GET_IS_LOADING_SCREEN_ACTIVE,
    id::IS_SCREEN_FADED_OUT,
    id::IS_SCREEN_FADED_IN,
    id::HAS_COLLISION_LOADED_AROUND_ENTITY,
    id::GET_GAME_TIMER,
    id::SET_GAME_PAUSED,
    id::CLEAR_PED_TASKS_IMMEDIATELY,
    id::RENDER_SCRIPT_CAMS,
    id::FREEZE_ENTITY_POSITION,
    id::SET_THIS_SCRIPT_CAN_BE_PAUSED,
    id::DOES_ENTITY_EXIST,
    id::GET_ENTITY_COORDS,
    id::GET_ENTITY_HEADING,
    id::SET_ENTITY_COORDS_NO_OFFSET,
    id::SET_ENTITY_HEADING,
    id::SET_ENTITY_VELOCITY,
    id::GET_PLAYER_INDEX,
    id::START_PLAYER_TELEPORT,
    id::SET_MAX_WANTED_LEVEL,
    id::CLEAR_PLAYER_WANTED_LEVEL,
    id::IS_PED_WALKING,
    id::IS_PED_RUNNING,
    id::IS_PED_SPRINTING,
    id::IS_PED_JUMPING,
    id::IS_PED_FALLING,
    id::IS_PED_RAGDOLL,
    id::IS_PED_DUCKING,
    id::IS_PED_SWIMMING,
    id::IS_PED_CLIMBING,
    id::IS_PED_IN_ANY_VEHICLE,
    id::REQUEST_MODEL,
    id::HAS_MODEL_LOADED,
    id::IS_MODEL_VALID,
    id::SET_MODEL_AS_NO_LONGER_NEEDED,
    id::VI_CREATE_PED_ASYNC,
    id::SET_ENTITY_INVINCIBLE,
    id::SET_PED_CAN_RAGDOLL,
    id::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT,
    id::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS,
    id::SET_ENTITY_AS_MISSION_ENTITY,
    id::SET_ENTITY_VISIBLE,
    id::SET_ENTITY_ALPHA,
    id::DELETE_PED,
    id::DELETE_ENTITY,
    id::SCRIPT_THREAD_ITERATOR_RESET,
    id::SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID,
    id::GET_HASH_OF_THREAD,
    id::TERMINATE_THREAD,
];

/// The names of the commands `has` does not know.
pub fn missing(has: impl Fn(u64) -> bool) -> Vec<&'static str> {
    ALL.iter().filter(|i| !has(i.hash)).map(|i| i.name).collect()
}

pub fn f32_cell(v: f32) -> u64 {
    v.to_bits() as u64
}

pub fn bool_cell(v: bool) -> u64 {
    v as u64
}

/// A `Vector3` as two cells.
pub fn vector_cells([x, y, z]: [f32; 3]) -> [u64; 2] {
    [f32_cell(x) | (f32_cell(y) << 32), f32_cell(z)]
}

/// A `Vector3` from the first two result cells.
pub fn vector_from(cells: &[u64; 4]) -> [f32; 3] {
    [cells[0] as u32, (cells[0] >> 32) as u32, cells[1] as u32].map(f32::from_bits)
}

/// The ped's state, as the game answers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gait {
    pub walking: bool,
    pub running: bool,
    pub sprinting: bool,
    pub jumping: bool,
    pub falling: bool,
    pub ragdoll: bool,
    pub ducking: bool,
    pub in_vehicle: bool,
    pub swimming: bool,
    pub climbing: bool,
}

/// The pose flags (`seventh_proto`: bits 0-1 the gait, then the states), as VI:MP assembles them.
pub fn pose_flags(g: Gait) -> u8 {
    use seventh_proto::{F_CLIMB, F_DUCK, F_FALL, F_JUMP, F_SWIM, F_VEHICLE};
    let mut f = if g.sprinting {
        3
    } else if g.running {
        2
    } else if g.walking {
        1
    } else {
        0
    };
    if g.jumping {
        f |= F_JUMP;
    }
    if g.falling || g.ragdoll {
        f |= F_FALL;
    }
    if g.ducking {
        f |= F_DUCK;
    }
    if g.in_vehicle {
        f |= F_VEHICLE;
    }
    if g.swimming {
        f |= F_SWIM;
    }
    if g.climbing {
        f |= F_CLIMB;
    }
    f
}

/// The game, as the state machine needs it. Every method may fail quietly (`None`, `false`, no
/// effect): a missing or faulting command never stops the client.
pub trait Game {
    /// The player's ped, if there is one.
    fn player_ped(&mut self) -> Option<Entity>;
    fn frame_count(&mut self) -> Option<u32>;
    fn this_thread(&mut self) -> Option<u32>;
    fn loading_screen(&mut self) -> bool;
    fn screen_faded_out(&mut self) -> bool;
    /// `IS_SCREEN_FADED_IN`: neither black nor fading.
    fn screen_faded_in(&mut self) -> bool;
    /// `HAS_COLLISION_LOADED_AROUND_ENTITY`.
    fn collision_loaded_around(&mut self, e: Entity) -> bool;
    /// `GET_GAME_TIMER`, ms of game time: it stops while the game is paused.
    fn game_timer(&mut self) -> Option<u32>;
    /// `SET_GAME_PAUSED(false)`.
    fn unpause(&mut self);
    /// `CLEAR_PED_TASKS_IMMEDIATELY(ped, false, false)`.
    fn clear_tasks(&mut self, ped: Entity);
    /// `FREEZE_ENTITY_POSITION(ped, false)`: a story script may have frozen the player in place.
    fn unfreeze(&mut self, ped: Entity);
    /// `SET_THIS_SCRIPT_CAN_BE_PAUSED(false)` on the calling thread: the tick goes on under the
    /// game's pause menu, so the other players keep moving and the pause watchdog can act.
    fn keep_this_script_running(&mut self);
    fn entity_exists(&mut self, e: Entity) -> bool;
    fn coords(&mut self, e: Entity) -> Option<[f32; 3]>;
    fn heading(&mut self, e: Entity) -> Option<f32>;
    fn set_coords_no_offset(&mut self, e: Entity, pos: [f32; 3]);
    fn set_heading(&mut self, e: Entity, heading: f32);
    fn set_velocity(&mut self, e: Entity, vel: [f32; 3]);
    /// `START_PLAYER_TELEPORT` of the local player.
    fn player_teleport(&mut self, pos: [f32; 3], heading: f32);
    /// Max wanted level 0 and the current level cleared.
    fn no_wanted(&mut self, player_ped: Entity);
    fn gait(&mut self, ped: Entity) -> Gait;
    /// Asks for the model; `true` once it is loaded.
    fn request_model(&mut self, model: u64) -> bool;
    /// Creates a ped; `None` if the game refused (or creation is unavailable).
    fn create_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity>;
    /// Invincible, no ragdoll, no reactions, a mission entity, visible.
    fn make_passive(&mut self, ped: Entity);
    fn delete_ped(&mut self, ped: Entity);
    /// The running script threads: (thread id, name hash).
    fn running_scripts(&mut self) -> Vec<(u32, u32)>;
    fn terminate_thread(&mut self, thread: u32);
    /// `RENDER_SCRIPT_CAMS(false, false, 0, true, false, 0)`: the game camera back after a story
    /// script was ended mid-cutscene.
    fn script_cams_off(&mut self);
}

/// [`Game`] over the title's bound script commands.
pub struct GameNatives {
    n: larp_weather::game::Natives,
    /// Commands that are not bound, logged once each.
    warned: HashMap<u64, ()>,
    /// The host's `RENDER_SCRIPT_CAMS(false)`, where it has one.
    cams_off: Option<Box<dyn FnMut() + Send>>,
}

impl GameNatives {
    pub fn new(n: larp_weather::game::Natives) -> Self {
        GameNatives { n, warned: HashMap::new(), cams_off: None }
    }

    /// Gives the client a way to turn script cameras off (the host knows that command's address).
    pub fn set_script_cams_off(&mut self, f: Box<dyn FnMut() + Send>) {
        self.cams_off = Some(f);
    }

    pub fn faults_spent(&self) -> bool {
        self.n.faults.spent()
    }

    pub fn has(&self, i: &Id) -> bool {
        self.n.has(i.hash)
    }

    /// One guarded call. `args` must have exactly `i.cells` cells.
    fn call(&mut self, i: &Id, args: &[u64]) -> Option<[u64; 4]> {
        debug_assert_eq!(args.len(), i.cells, "{}", i.name);
        if !self.n.has(i.hash) {
            if self.warned.insert(i.hash, ()).is_none() {
                tracing::debug!("online: {} is not bound: skipped", i.name);
            }
            return None;
        }
        // SAFETY: the tick runs on a game script thread inside PLAYER_PED_ID (the detour's
        // caller); the argument cells follow the command's parameter list.
        unsafe { self.n.call(i.hash, args) }
    }

    fn bool(&mut self, i: &Id, args: &[u64]) -> Option<bool> {
        self.call(i, args).map(|r| r[0] & 0xFF != 0)
    }

    fn entity_of(r: [u64; 4]) -> Option<Entity> {
        (r[0] != 0 || r[1] != 0).then_some([r[0], r[1]])
    }
}

fn e2(e: Entity, rest: &[u64]) -> Vec<u64> {
    let mut v = Vec::with_capacity(2 + rest.len());
    v.extend_from_slice(&e);
    v.extend_from_slice(rest);
    v
}

impl Game for GameNatives {
    fn player_ped(&mut self) -> Option<Entity> {
        self.call(&id::PLAYER_PED_ID, &[]).and_then(Self::entity_of)
    }

    fn frame_count(&mut self) -> Option<u32> {
        self.call(&id::GET_FRAME_COUNT, &[]).map(|r| r[0] as u32)
    }

    fn this_thread(&mut self) -> Option<u32> {
        self.call(&id::GET_ID_OF_THIS_THREAD, &[]).map(|r| r[0] as u32).filter(|t| (1..=0x7fff_ffff).contains(t))
    }

    fn loading_screen(&mut self) -> bool {
        self.bool(&id::GET_IS_LOADING_SCREEN_ACTIVE, &[]).unwrap_or(false)
    }

    fn screen_faded_out(&mut self) -> bool {
        self.bool(&id::IS_SCREEN_FADED_OUT, &[]).unwrap_or(false)
    }

    fn screen_faded_in(&mut self) -> bool {
        // Not bound: do not hold the arrival back on it.
        self.bool(&id::IS_SCREEN_FADED_IN, &[]).unwrap_or(true)
    }

    fn collision_loaded_around(&mut self, e: Entity) -> bool {
        self.bool(&id::HAS_COLLISION_LOADED_AROUND_ENTITY, &e).unwrap_or(true)
    }

    fn game_timer(&mut self) -> Option<u32> {
        self.call(&id::GET_GAME_TIMER, &[]).map(|r| r[0] as u32)
    }

    fn unpause(&mut self) {
        let _ = self.call(&id::SET_GAME_PAUSED, &[0]);
    }

    fn clear_tasks(&mut self, ped: Entity) {
        let _ = self.call(&id::CLEAR_PED_TASKS_IMMEDIATELY, &e2(ped, &[0, 0]));
    }

    fn unfreeze(&mut self, ped: Entity) {
        let _ = self.call(&id::FREEZE_ENTITY_POSITION, &e2(ped, &[0]));
    }

    fn keep_this_script_running(&mut self) {
        let _ = self.call(&id::SET_THIS_SCRIPT_CAN_BE_PAUSED, &[0]);
    }

    fn entity_exists(&mut self, e: Entity) -> bool {
        self.bool(&id::DOES_ENTITY_EXIST, &e).unwrap_or(false)
    }

    fn coords(&mut self, e: Entity) -> Option<[f32; 3]> {
        let r = self.call(&id::GET_ENTITY_COORDS, &e2(e, &[0]))?;
        let v = vector_from(&r);
        v.iter().all(|c| c.is_finite()).then_some(v)
    }

    fn heading(&mut self, e: Entity) -> Option<f32> {
        self.call(&id::GET_ENTITY_HEADING, &e).map(|r| f32::from_bits(r[0] as u32)).filter(|h| h.is_finite())
    }

    fn set_coords_no_offset(&mut self, e: Entity, pos: [f32; 3]) {
        let v = vector_cells(pos);
        let _ = self.call(&id::SET_ENTITY_COORDS_NO_OFFSET, &e2(e, &[v[0], v[1], 0, 0, 0, f32_cell(-1.0)]));
    }

    fn set_heading(&mut self, e: Entity, heading: f32) {
        let _ = self.call(&id::SET_ENTITY_HEADING, &e2(e, &[f32_cell(heading)]));
    }

    fn set_velocity(&mut self, e: Entity, vel: [f32; 3]) {
        let v = vector_cells(vel);
        let _ = self.call(&id::SET_ENTITY_VELOCITY, &e2(e, &[v[0], v[1]]));
    }

    fn player_teleport(&mut self, pos: [f32; 3], heading: f32) {
        let Some(player) = self.call(&id::GET_PLAYER_INDEX, &[]).map(|r| r[0] as u32) else { return };
        let v = vector_cells(pos);
        // As VI:MP calls it: (player, pos, heading, TRUE, TRUE, TRUE, FALSE, FALSE, FALSE).
        let _ = self.call(
            &id::START_PLAYER_TELEPORT,
            &[player as u64, v[0], v[1], f32_cell(heading), 1, 1, 1, 0, 0, 0],
        );
    }

    fn no_wanted(&mut self, player_ped: Entity) {
        let _ = self.call(&id::SET_MAX_WANTED_LEVEL, &[0]);
        let _ = self.call(&id::CLEAR_PLAYER_WANTED_LEVEL, &player_ped);
    }

    fn gait(&mut self, ped: Entity) -> Gait {
        let mut q = |i: &Id| self.bool(i, &ped).unwrap_or(false);
        let walking = q(&id::IS_PED_WALKING);
        let running = q(&id::IS_PED_RUNNING);
        let sprinting = q(&id::IS_PED_SPRINTING);
        let jumping = q(&id::IS_PED_JUMPING);
        let falling = q(&id::IS_PED_FALLING);
        let ragdoll = q(&id::IS_PED_RAGDOLL);
        let ducking = q(&id::IS_PED_DUCKING);
        let swimming = q(&id::IS_PED_SWIMMING);
        let climbing = q(&id::IS_PED_CLIMBING);
        let in_vehicle = self.bool(&id::IS_PED_IN_ANY_VEHICLE, &e2(ped, &[0, 0, 0])).unwrap_or(false);
        Gait { walking, running, sprinting, jumping, falling, ragdoll, ducking, in_vehicle, swimming, climbing }
    }

    fn request_model(&mut self, model: u64) -> bool {
        if let Some(false) = self.bool(&id::IS_MODEL_VALID, &[model]) {
            return false;
        }
        let _ = self.call(&id::REQUEST_MODEL, &[model, 0]);
        self.bool(&id::HAS_MODEL_LOADED, &[model]).unwrap_or(false)
    }

    fn create_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<Entity> {
        let v = vector_cells(pos);
        // `avfbbbaaibei`: model, position, heading, three bools, two anys, an int, a bool, an
        // entity (two cells), an int. Unverified on this build (see `Config::peds`).
        let r = self.call(
            &id::VI_CREATE_PED_ASYNC,
            &[model, v[0], v[1], f32_cell(heading), 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        )?;
        Self::entity_of(r)
    }

    fn make_passive(&mut self, ped: Entity) {
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(ped, &[1, 1]));
        let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(ped, &[1]));
        let _ = self.call(&id::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &e2(ped, &[1]));
        let _ = self.call(&id::SET_PED_CAN_RAGDOLL, &e2(ped, &[0]));
        let _ = self.call(&id::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT, &e2(ped, &[0]));
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(ped, &[1]));
        let _ = self.call(&id::SET_ENTITY_ALPHA, &e2(ped, &[255, 0]));
    }

    fn delete_ped(&mut self, ped: Entity) {
        if !self.entity_exists(ped) {
            return;
        }
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(ped, &[1, 1]));
        // The DELETE_* commands take the address of the handle and clear it.
        let mut handle = ped;
        let _ = self.call(&id::DELETE_PED, &[handle.as_mut_ptr() as u64]);
        if self.entity_exists(ped) {
            handle = ped;
            let _ = self.call(&id::DELETE_ENTITY, &[handle.as_mut_ptr() as u64]);
        }
    }

    fn running_scripts(&mut self) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        if self.call(&id::SCRIPT_THREAD_ITERATOR_RESET, &[]).is_none() {
            return out;
        }
        for _ in 0..512 {
            let Some(t) = self.call(&id::SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID, &[]).map(|r| r[0] as u32) else {
                break;
            };
            if t == 0 {
                break;
            }
            let h = self.call(&id::GET_HASH_OF_THREAD, &[t as u64]).map_or(0, |r| r[0] as u32);
            out.push((t, h));
        }
        out
    }

    fn terminate_thread(&mut self, thread: u32) {
        let _ = self.call(&id::TERMINATE_THREAD, &[thread as u64]);
    }

    fn script_cams_off(&mut self) {
        if self.n.has(id::RENDER_SCRIPT_CAMS.hash) {
            let _ = self.call(&id::RENDER_SCRIPT_CAMS, &[0, 0, 0, 1, 0, 0]);
        } else if let Some(f) = self.cams_off.as_mut() {
            f();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_named() {
        let mut seen = std::collections::HashSet::new();
        for i in ALL {
            assert!(seen.insert(i.hash), "{} twice", i.name);
            assert!(!i.name.is_empty());
        }
        assert_eq!(id::PLAYER_PED_ID.hash, larp_weather::game::id::PLAYER_PED_ID);
        assert_eq!(id::GET_IS_LOADING_SCREEN_ACTIVE.hash, larp_weather::game::id::GET_IS_LOADING_SCREEN_ACTIVE);
        assert_eq!(id::IS_SCREEN_FADED_OUT.hash, larp_weather::game::id::IS_SCREEN_FADED_OUT);
        assert_eq!(id::GET_GAME_TIMER.hash, larp_weather::game::id::GET_GAME_TIMER);
        assert_eq!(ALL.len(), 51);
    }

    #[test]
    fn missing_lists_what_is_not_bound() {
        let m = missing(|h| h != id::TERMINATE_THREAD.hash && h != id::DELETE_PED.hash);
        assert_eq!(m, vec!["DELETE_PED", "TERMINATE_THREAD"]);
        assert!(missing(|_| true).is_empty());
    }

    #[test]
    fn vectors_pack_and_unpack() {
        let v = [1.5f32, -2.25, 1234.5];
        let c = vector_cells(v);
        assert_eq!(vector_from(&[c[0], c[1], 0, 0]), v);
        assert_eq!(c[0] as u32, 1.5f32.to_bits());
        assert_eq!((c[0] >> 32) as u32, (-2.25f32).to_bits());
    }

    #[test]
    fn pose_flags_as_vimp_assembles_them() {
        use seventh_proto::{F_CLIMB, F_DUCK, F_FALL, F_JUMP, F_SWIM, F_VEHICLE, GAIT_MASK};
        assert_eq!(pose_flags(Gait::default()), 0);
        assert_eq!(pose_flags(Gait { walking: true, ..Default::default() }) & GAIT_MASK, 1);
        assert_eq!(pose_flags(Gait { walking: true, running: true, ..Default::default() }) & GAIT_MASK, 2);
        assert_eq!(pose_flags(Gait { running: true, sprinting: true, ..Default::default() }) & GAIT_MASK, 3);
        let f = pose_flags(Gait { jumping: true, ducking: true, ..Default::default() });
        assert_eq!(f, F_JUMP | F_DUCK);
        assert_eq!(pose_flags(Gait { ragdoll: true, ..Default::default() }), F_FALL);
        assert_eq!(pose_flags(Gait { falling: true, ..Default::default() }), F_FALL);
        let all = Gait {
            walking: true,
            running: true,
            sprinting: true,
            jumping: true,
            falling: true,
            ragdoll: true,
            ducking: true,
            in_vehicle: true,
            swimming: true,
            climbing: true,
        };
        assert_eq!(pose_flags(all), 3 | F_JUMP | F_FALL | F_DUCK | F_VEHICLE | F_SWIM | F_CLIMB);
    }
}
