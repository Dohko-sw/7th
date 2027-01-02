//! The script commands the client uses, by their 64-bit ids (the game's own hashes, as the
//! ScriptHook VI database lists them), and the game seen through them: the [`Game`] trait, so the
//! state machine runs the same against the title ([`GameNatives`]) and against a fake in the tests.
//!
//! Argument cells: a `Vector3` is two cells (`x | y << 32`, then `z`), an entity handle is 128
//! bits (two cells), a model key is one 64-bit cell, a bool or an int one cell, a float its bits.

use std::collections::{HashMap, HashSet};

use crate::atlas::Spot;
use crate::bag::{Bag, Pockets};
use crate::condition::Change;
use seventh_proto::condition::Condition;
use crate::crowd::{Crowd, Near};
use crate::deeds::Facts;
use crate::clothes::{Clothes, Drawn};
use crate::engine::{OBJECT_TASK_TYPE, PED_TASK_TYPE, PedTask, Title, VEHICLE_TASK_TYPE};
use crate::faces::{BASE_STATE, Cast, Faces, Tailor};
use crate::manner::{Manners, NO_MOOD, Now};
use crate::menu;
use crate::pedals::{Pedals, Running};
use crate::pose::title::Bodies;
use crate::shape::Shapes;
use crate::gunshop::Program;
use crate::shops::PlaceFacts;
use crate::solo::Solo;
use crate::walk::Go;
use crate::wallet::Wallet;
use seventh_proto::{Drive, Look};
use seventh_proto::look::FIGURES;

/// A 128-bit entity handle, as the script commands pass it.
pub type Entity = [u64; 2];

/// Where a line first met something, and what; `[0, 0]`: nothing that is an entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub at: [f32; 3],
    pub entity: Entity,
}

/// A door of the game's own world that is loaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapDoor {
    /// The game's name for it, the same for every player.
    pub id: u64,
    pub at: [f32; 3],
    pub flags: u32,
}

impl MapDoor {
    pub(crate) const LOCKED: u32 = 1;
    /// It does not move: locked alone, one walks through it.
    pub(crate) const STILL: u32 = 0x20_0000;
    /// It is offered to be picked, or broken open.
    pub(crate) const FORCED: u32 = 0x1FC2;

    pub fn is_locked(&self) -> bool {
        crate::house::is_locked(self.flags)
    }

    /// Whether it is as someone turned its key.
    pub fn is_as(&self, locked: bool) -> bool {
        self.is_locked() == locked && (self.flags & Self::STILL != 0) == locked
    }
}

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

    /// `(model, x, y, z, 5 b, i, u64, the creation task's type)`
    pub const CREATE_OBJECT: Id = id(0xB5D9_3148_0F97_5EE7, "CREATE_OBJECT", 11);
    /// `(&entity)`
    pub const DELETE_OBJECT: Id = id(0x78DD_3D9C_6CE6_EBD9, "DELETE_OBJECT", 1);
    /// `(model, &lowest, &highest)`
    pub const GET_MODEL_DIMENSIONS: Id = id(0x2FAB_5818_2347_222A, "GET_MODEL_DIMENSIONS", 3);
    /// `(x, y, z, r, g, b, f reach, f power)`, for one frame.
    pub const DRAW_LIGHT_WITH_RANGE: Id = id(0xF206_D80B_2D26_1FB3, "DRAW_LIGHT_WITH_RANGE", 7);
    pub const PLAYER_PED_ID: Id = id(0x6471_F11F_F69D_8A77, "PLAYER_PED_ID", 0);
    pub const GET_FRAME_COUNT: Id = id(0x030E_FF3E_8820_56A7, "GET_FRAME_COUNT", 0);
    pub const GET_ID_OF_THIS_THREAD: Id = id(0x9410_969F_AAAD_A3CB, "GET_ID_OF_THIS_THREAD", 0);
    pub const GET_IS_LOADING_SCREEN_ACTIVE: Id = id(0x6F9A_64F3_8E2B_40A7, "GET_IS_LOADING_SCREEN_ACTIVE", 0);
    pub const IS_SCREEN_FADED_OUT: Id = id(0x20D0_07B8_0AB8_D37F, "IS_SCREEN_FADED_OUT", 0);
    pub const IS_SCREEN_FADED_IN: Id = id(0x0430_B50D_C806_5BD9, "IS_SCREEN_FADED_IN", 0);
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
    /// `(e, h mood, i priority)`
    pub const SET_PLAYER_FACIAL_MOOD: Id = id(0x5979_1CA1_1BEA_E9E6, "SET_PLAYER_FACIAL_MOOD", 4);
    pub const CLEAR_PLAYER_FACIAL_MOOD: Id = id(0xCFD4_D778_F92C_407C, "CLEAR_PLAYER_FACIAL_MOOD", 2);
    /// `(e, h way)`
    pub const SET_PED_DESIRED_LOCO_MOTION_TYPE: Id = id(0x1333_4B63_760A_1852, "SET_PED_DESIRED_LOCO_MOTION_TYPE", 3);
    pub const CLEAR_PED_DESIRED_LOCO_MOTION_TYPE: Id = id(0x2705_DD77_A708_24A4, "CLEAR_PED_DESIRED_LOCO_MOTION_TYPE", 2);
    /// `(h way, e)`
    pub const REQUEST_MOTION_TYPE_ASSET: Id = id(0x656E_61FC_0815_DAF4, "REQUEST_MOTION_TYPE_ASSET", 3);
    pub const HAS_MOTION_TYPE_ASSET_LOADED: Id = id(0x5E33_2FCB_7AB4_364E, "HAS_MOTION_TYPE_ASSET_LOADED", 3);
    /// `(i group, h action, b related)`: for one frame.
    pub const DISABLE_CONTROL_ACTION: Id = id(0xF863_0943_0166_4992, "DISABLE_CONTROL_ACTION", 3);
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
    /// The game's ped creation: model, position, heading, true, false, true, (unread), the look
    /// (two cells: 12 bytes), true, two cells of zeros, then the calling program's token of the task type
    /// ([`crate::engine::Title::ped_token`]). Returns a task, not a ped.
    pub const VI_CREATE_PED_ASYNC: Id = id(0x84FA_C91E_D5FE_7B56, "VI_CREATE_PED_ASYNC", 14);
    pub const SET_ENTITY_INVINCIBLE: Id = id(0x3BD9_0347_5A3C_78C9, "SET_ENTITY_INVINCIBLE", 3);
    pub const SET_PED_CAN_RAGDOLL: Id = id(0xA95A_B1D5_4ED7_C88F, "SET_PED_CAN_RAGDOLL", 3);
    pub const SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT: Id =
        id(0x16F5_45DA_2066_C11A, "SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT", 3);
    pub const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: Id =
        id(0x9268_240B_6075_56B2, "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", 3);
    /// `(e, b, b)`
    pub const SET_ENTITY_AS_MISSION_ENTITY: Id = id(0xF7D1_A791_23E6_3D77, "SET_ENTITY_AS_MISSION_ENTITY", 4);
    /// `()` -> bool: the player put a point on the map; and where, its height not known.
    /// `(model)`
    pub const IS_THIS_MODEL_A_HELI: Id = id(0x6241_EB3F_464A_92E9, "IS_THIS_MODEL_A_HELI", 1);
    /// `(model)`
    pub const IS_THIS_MODEL_A_PLANE: Id = id(0x5350_7852_9427_C5E3, "IS_THIS_MODEL_A_PLANE", 1);
    pub const IS_CINEMATIC_CAM_RENDERING: Id = id(0xCE55_2407_4083_87F8, "IS_CINEMATIC_CAM_RENDERING", 0);
    pub const IS_WAYPOINT_ACTIVE: Id = id(0x3954_A11B_DFD4_E440, "IS_WAYPOINT_ACTIVE", 0);
    pub const SET_NEW_WAYPOINT_AT_COORD: Id = id(0x43D5_F41A_ED04_7FF0, "_SET_NEW_WAYPOINT_AT_COORD", 4);
    pub const SET_WAYPOINT_OFF: Id = id(0xFDF2_CBC6_0573_BE17, "SET_WAYPOINT_OFF", 0);
    pub const CREATE_MARKER: Id = id(0x3EE3_A8ED_B00C_611A, "_CREATE_MARKER", 1);
    pub const REMOVE_MARKER: Id = id(0xAD5D_E3C4_D6CD_6A2C, "_REMOVE_MARKER", 1);
    pub const GET_WAYPOINT_COORDS: Id = id(0x3C08_78C4_D64C_F2F8, "_GET_WAYPOINT_COORDS", 0);
    /// `(v)`
    pub const REQUEST_COLLISION_AT_COORD: Id = id(0x9D5F_CC36_F5C8_DF0E, "REQUEST_COLLISION_AT_COORD", 2);
    /// `(vehicle, b, i, b)`
    /// What a truck pulls (VI:MP, `client/towsync.h`, GPL-3.0-or-later).
    pub const GET_VEHICLE_TRAILER_VEHICLE: Id = id(0x613C_F8BE_3079_85DC, "GET_VEHICLE_TRAILER_VEHICLE", 3);
    pub const ATTACH_VEHICLE_TO_TRAILER: Id = id(0x7423_906E_9A96_3923, "ATTACH_VEHICLE_TO_TRAILER", 5);
    pub const DETACH_VEHICLE_FROM_TRAILER: Id = id(0xC2AA_01AE_8644_5C34, "DETACH_VEHICLE_FROM_TRAILER", 2);
    pub const SET_VEHICLE_ON_GROUND_PROPERLY: Id = id(0xFE1F_80AD_8D9C_CCDA, "SET_VEHICLE_ON_GROUND_PROPERLY", 5);
    pub const SET_ENTITY_LOD_DIST: Id = id(0x5837_8840_A04B_F80F, "SET_ENTITY_LOD_DIST", 3);
    pub const IS_ENTITY_VISIBLE: Id = id(0x805B_FB35_0036_9134, "IS_ENTITY_VISIBLE", 2);
    pub const GET_ROOM_KEY_FROM_ENTITY: Id = id(0x14AD_5039_F891_B91F, "GET_ROOM_KEY_FROM_ENTITY", 2);
    pub const FORCE_ROOM_FOR_ENTITY: Id = id(0xB368_96BA_43D6_5676, "FORCE_ROOM_FOR_ENTITY", 4);
    pub const SET_ENTITY_VISIBLE: Id = id(0x37B2_7ED0_E86B_4B03, "SET_ENTITY_VISIBLE", 3);
    /// `(e, i alpha, b)`
    pub const SET_ENTITY_ALPHA: Id = id(0xE261_8458_F208_96D4, "SET_ENTITY_ALPHA", 4);
    // The clock, as FasterMP uses it (GPL-3.0).
    pub const GET_CLOCK_HOURS: Id = id(0x3D4E_6E66_37D3_0DF7, "GET_CLOCK_HOURS", 0);
    pub const GET_CLOCK_MINUTES: Id = id(0x47DC_2440_B1E9_DDCE, "GET_CLOCK_MINUTES", 0);
    /// `(i hour, i minute, i second, b)`
    pub const SET_CLOCK_TIME: Id = id(0x04D2_1127_C5AD_3A60, "SET_CLOCK_TIME", 4);
    /// `(b paused, 0)`
    pub const PAUSE_CLOCK: Id = id(0x6D40_C881_B2E5_A6F3, "PAUSE_CLOCK", 2);
    /// `(a: h from, a: h to, a: f part)`: by the game's own names of them, not those one sets.
    pub const GET_CURR_WEATHER_STATE: Id = id(0xCBD0_EB0D_F539_864D, "GET_CURR_WEATHER_STATE", 3);
    /// `(h from, h to, f part, b held)`
    pub const SET_CURR_WEATHER_STATE: Id = id(0x5E21_92A2_05C1_C357, "SET_CURR_WEATHER_STATE", 4);
    pub const SET_WEATHER_TYPE: Id = id(0x01F6_A4A5_A6E8_B0E5, "SET_WEATHER_TYPE", 7);
    /// (still)
    pub const SET_WEATHER_TYPE_FROZEN: Id = id(0x247E_EB50_28B5_3208, "_SET_WEATHER_TYPE_FROZEN", 1);
    pub const CLEAR_OVERRIDE_WEATHER: Id = id(0x9001_C33C_7F5C_670E, "CLEAR_OVERRIDE_WEATHER", 0);
    pub const CLEAR_WEATHER_TYPE_PERSIST: Id = id(0xECE1_B516_27A2_01A3, "CLEAR_WEATHER_TYPE_PERSIST", 0);
    /// `(a: the address of the handle, cleared by the call)`
    pub const DELETE_PED: Id = id(0x066C_9A3A_33F1_0EBF, "DELETE_PED", 1);
    pub const DELETE_ENTITY: Id = id(0x42E6_5B68_B32C_7387, "DELETE_ENTITY", 1);
    pub const SCRIPT_THREAD_ITERATOR_RESET: Id = id(0x2327_97B2_C6C7_D147, "SCRIPT_THREAD_ITERATOR_RESET", 0);
    pub const SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID: Id =
        id(0x817C_8283_C31C_04E9, "SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID", 0);
    /// `(i thread)` -> h
    pub const GET_HASH_OF_THREAD: Id = id(0xCA4D_7C2F_8DB3_4762, "GET_HASH_OF_THREAD", 1);
    /// `(i thread)`: the script is told to end and cleans up after itself. Never `TERMINATE_THREAD`:
    /// it cuts the script where it stands (the player left in its animation, its helpers running)
    /// and can fault in the game's script table.
    pub const REQUEST_THREAD_EXIT: Id = id(0xA852_9B93_821B_9BCE, "_REQUEST_THREAD_EXIT", 1);
    /// `(e)` -> the model key.
    pub const GET_ENTITY_MODEL: Id = id(0x6DEF_2C9A_2589_560C, "GET_ENTITY_MODEL", 2);
    pub const IS_ENTITY_DEAD: Id = id(0x18AF_B445_82A4_E077, "IS_ENTITY_DEAD", 2);
    /// `(e, b, b, b)`
    pub const SET_ENTITY_COLLISION: Id = id(0xF6BA_C473_0990_7DF6, "SET_ENTITY_COLLISION", 5);
    /// `(i player, e, b, b, b)`: control moves to the ped.
    pub const CHANGE_PLAYER_PED: Id = id(0x0AB7_68C9_0340_657C, "CHANGE_PLAYER_PED", 6);
    /// `(b, map)`
    pub const SET_MINIMAP_FOW_SHOULD_UPDATE: Id = id(0x0815_AC2C_9CD5_5EF4, "_SET_MINIMAP_FOW_SHOULD_UPDATE", 2);
    /// `(volume id, map)`
    pub const REVEAL_MINIMAP_VOLUME: Id = id(0xD914_996C_7138_7FF6, "REVEAL_MINIMAP_VOLUME", 2);
    /// `(blip, modifier)` -> b
    pub const BLIP_ADD_MODIFIER: Id = id(0x40E9_21D0_99D2_C9B5, "BLIP_ADD_MODIFIER", 2);
    /// `(style, v)` -> blip
    pub const BLIP_ADD_FOR_COORDS: Id = id(0x0969_2FFD_AAB2_62AC, "BLIP_ADD_FOR_COORDS", 3);
    /// `(blip, sprite, b)`
    pub const SET_BLIP_SPRITE: Id = id(0xF812_ADA3_8B08_B2CD, "SET_BLIP_SPRITE", 3);
    /// `(a: the address of the blip, cleared by the call)`
    pub const REMOVE_BLIP: Id = id(0xB855_5AB5_0D3C_3625, "REMOVE_BLIP", 1);
    /// `(blip, v)` -> b
    pub const SET_BLIP_COORDS: Id = id(0x1DC2_B631_B009_8B0A, "SET_BLIP_COORDS", 3);
    pub const DOES_BLIP_EXIST: Id = id(0xBF7F_4C4E_327D_05E8, "DOES_BLIP_EXIST", 1);
    /// `(blip, a: a text object)`: what the map calls it ([`crate::atlas`]). Unnamed in the lists,
    /// as the three below: the names are ours.
    pub const SET_BLIP_LABEL: Id = id(0x6D50_6409_F43F_5177, "SET_BLIP_LABEL", 2);
    /// `(h place, b)`: a place of the map shown or not.
    pub const SHOW_PLACE: Id = id(0x4800_14E5_4CD3_3903, "SHOW_PLACE", 2);
    /// `(h place, b)`: locked, a place is not shown, whoever asks. Unnamed in the lists, as the four
    /// after it: the names are ours, what they do is read in the game's own code and scripts.
    pub const LOCK_PLACE: Id = id(0x4FE6_BB85_FEA3_3ED6, "LOCK_PLACE", 2);
    /// `(h place)` -> bits: what the scripts say of the place ([`crate::atlas`]).
    pub const GET_PLACE_FLAGS: Id = id(0x9F42_3A43_2B42_5A7F, "GET_PLACE_FLAGS", 1);
    /// `(h place, i bit)`
    pub const SET_PLACE_FLAG: Id = id(0xF704_9FB4_CE6E_A969, "SET_PLACE_FLAG", 2);
    pub const CLEAR_PLACE_FLAG: Id = id(0xC663_AE0D_5D96_8A80, "CLEAR_PLACE_FLAG", 2);
    /// `(h place)` -> v
    pub const GET_PLACE_COORDS: Id = id(0x4667_2075_B8E1_4E2E, "GET_PLACE_COORDS", 1);
    /// `(h place)` -> i: 3 for one a script of its own runs in.
    pub const GET_PLACE_KIND: Id = id(0xF3D1_E646_C85D_1103, "GET_PLACE_KIND", 1);
    /// `(h place, h attribute)` -> h
    pub const GET_PLACE_ATTRIBUTE: Id = id(0xD4D6_9ABE_605E_6C2A, "GET_PLACE_ATTRIBUTE", 2);
    /// `(h place)` -> the 128-bit name of the program that runs there, 0 for none. This one and the
    /// three after it are unnamed in the lists: the names are ours, what they do is read in the
    /// game's own code and scripts.
    pub const PLACE_PROGRAM: Id = id(0x2C6B_60F4_1C27_E554, "PLACE_PROGRAM", 1);
    /// `(program)` -> b
    pub const IS_PROGRAM_ON: Id = id(0x4EF4_2D50_2828_5F5F, "IS_PROGRAM_ON", 2);
    /// `(program, b)`
    pub const SET_PROGRAM_ON: Id = id(0x7467_DC6E_F5A1_6C74, "SET_PROGRAM_ON", 3);
    /// `(program, &which)` -> b: it is there now, as the player is near.
    pub const IS_PROGRAM_LIVE: Id = id(0x21B2_55C2_47FD_2A6A, "IS_PROGRAM_LIVE", 3);
    /// `(program, i 0, &i why)` -> b: whether it could start now, and if not, the game's number for
    /// what stands against it.
    pub const CAN_PROGRAM_START: Id = id(0xEADD_6B39_D749_F8B8, "CAN_PROGRAM_START", 4);
    /// `(program, &i which, what its script is told, b, b)` -> i, 5 or more once it is started.
    pub const START_PROGRAM: Id = id(0x0302_9916_C19A_E4B1, "START_PROGRAM", 6);
    /// `()` -> b: what the game's own scripts give that command as its last word.
    pub const STARTS_FOR: Id = id(0xE77C_20FC_E7C8_AA9F, "the last word of START_PROGRAM", 0);
    /// `(program)` -> i: its flags.
    pub const PROGRAM_FLAGS: Id = id(0xC2FB_115B_1654_CE7E, "PROGRAM_FLAGS", 2);
    /// `(player)` -> h: which of the game's two the scripts take the player for.
    pub const GET_PLAYER_CHARACTER: Id = id(0x6BB6_83FC_651C_CE47, "VI_GET_PLAYER_CHARACTER_HASH", 1);
    /// `(e, i health, e killer, b, b)`
    pub const SET_ENTITY_HEALTH: Id = id(0x7420_54EA_53D8_9812, "SET_ENTITY_HEALTH", 7);
    pub const SET_VEHICLE_FIXED: Id = id(0x562E_51A9_867E_ED7D, "SET_VEHICLE_FIXED", 2);
    /// `(vehicle, f)`
    pub const SET_VEHICLE_DIRT_LEVEL: Id = id(0x116E_A2F5_8A73_CB9F, "SET_VEHICLE_DIRT_LEVEL", 3);
    /// `(ped, h weapon, i, b)` -> b
    pub const HAS_PED_GOT_WEAPON: Id = id(0x770B_D743_7213_4FD0, "HAS_PED_GOT_WEAPON", 5);
    /// `(ped, a descriptor of six cells by value, then the two of the result object's type)`: the
    /// weapon is the third of the six, its rounds the fourth.
    pub const GIVE_WEAPON_TO_PED: Id = id(0xF6B9_0B9A_3B4F_8493, "_GIVE_WEAPON_TO_PED_BY_DESCRIPTOR", 10);
    /// `(ped, h weapon)` -> h, 0 for one that takes none.
    pub const GET_PED_AMMO_TYPE: Id = id(0xCD94_608B_8015_2C74, "GET_PED_AMMO_TYPE_FROM_WEAPON", 3);
    /// `(f x, f y)` -> f, of the whole map without loading it: see [`crate::relief`]
    pub const GET_APPROX_HEIGHT: Id = id(0x1275_4704_D63D_B404, "GET_APPROX_HEIGHT_FOR_POINT", 2);
    /// `(v from, ptr height, ptr normal)`
    pub const GET_GROUND_Z: Id = id(0x9CE6_1954_D5D6_3565, "GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD", 4);
    /// `(v from, v to, i what hides, e not this one, i options)` -> a handle, 0 or less: none
    pub const SIGHT_TEST: Id = id(0x5CE1_AA79_C886_F927, "START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE", 8);
    /// `(i handle, four ptr of 16 bytes each: hit, end, normal, entity, b)` -> 2 once it is there
    pub const SIGHT_RESULT: Id = id(0xAEF7_04E2_1217_5383, "GET_SHAPE_TEST_RESULT", 6);
    /// `(ped, h ammo)` -> i
    pub const GET_PED_AMMO: Id = id(0xAA86_B93E_C62D_DFCE, "GET_PED_AMMO_BY_TYPE", 3);
    /// `(ped, h ammo, i, h reason)`: only ever raises it.
    pub const SET_PED_AMMO: Id = id(0xEE18_9281_A02E_1E0F, "SET_PED_AMMO_BY_TYPE", 5);
    /// `(ped, &i, h weapon)` -> b
    pub const GET_MAX_AMMO: Id = id(0x85DF_36CC_23E9_EDD3, "GET_MAX_AMMO", 4);
    /// `(h system, b)`: one of the world's systems on or off, for the calling script.
    pub const SET_WORLD_SYSTEM: Id = id(0x6DA2_FD9E_44C7_B556, "SET_WORLD_SYSTEM", 2);
    pub const IS_WORLD_SYSTEM_ON: Id = id(0x47B4_4F3D_493A_C37E, "IS_WORLD_SYSTEM_ON", 1);
    /// `(ped, piece)`
    pub const REMOVE_CLOTHING_ITEM_FROM_PED: Id = id(0xD91A_A37E_72B9_1618, "_REMOVE_CLOTHING_ITEM_FROM_PED", 3);
    /// -> the handle of an empty collection of pieces.
    pub const REQUEST_OUTFIT_COLLECTION: Id = id(0xF3C8_7E2F_9F2F_F6B1, "_REQUEST_OUTFIT_COLLECTION", 0);
    /// `(collection, state << 32 | piece)` -> b: a loaded catalogue has the piece in that state.
    pub const INSERT_OUTFIT_COLLECTION_ITEM: Id = id(0x7022_29C7_0178_11F7, "_INSERT_OUTFIT_COLLECTION_ITEM", 2);
    /// `(ped, collection)` -> b: all the ped wears copied into the collection.
    pub const COPY_PED_TO_OUTFIT_COLLECTION: Id = id(0x0190_5CE1_0F8F_2159, "_COPY_PED_TO_OUTFIT_COLLECTION", 3);
    pub const RELEASE_OUTFIT_COLLECTION: Id = id(0x8D7F_C247_5110_7432, "_RELEASE_OUTFIT_COLLECTION", 1);
    /// `(ped)` -> h: what the ped may do with the world's things and people, by name.
    pub const GET_PED_INTERACTION_PERSONALITY: Id = id(0x4507_736D_2852_C381, "_GET_PED_INTERACTION_PERSONALITY", 2);
    pub const SET_PED_INTERACTION_PERSONALITY: Id = id(0xF8EF_A055_DB37_D109, "_SET_PED_INTERACTION_PERSONALITY", 3);
    /// `(ped, h)`: refused on the player's own ped, taken before it becomes that.
    pub const SET_PED_PERSONALITY: Id = id(0x52D2_DBC8_4749_BCF1, "_SET_PED_PERSONALITY", 3);
    pub const GET_PED_BRAWLING_STYLE: Id = id(0xBBA0_13AE_1394_A641, "_GET_PED_BRAWLING_STYLE", 2);
    pub const SET_PED_BRAWLING_STYLE: Id = id(0xD773_2A92_7457_C33B, "_SET_PED_BRAWLING_STYLE", 3);
    /// `(ped)` -> i
    pub const GET_PLAYER_WANTED_LEVEL: Id = id(0xF674_0262_543A_CD06, "GET_PLAYER_WANTED_LEVEL", 2);
    /// The name is FasterMP's (GPL-3.0): the stars go up to so many, never down.
    pub const RAISE_PLAYER_WANTED_LEVEL: Id = id(0x88C9_7E5E_37D8_2C5F, "RAISE_PLAYER_WANTED_LEVEL", 3);
    pub const IS_PED_BEING_ARRESTED: Id = id(0xBA01_2977_6F5F_60C5, "IS_PED_BEING_ARRESTED", 2);
    pub const IS_PED_CUFFED: Id = id(0x436E_F97A_8B1A_A64C, "IS_PED_CUFFED", 2);
    pub const GET_ENTITY_HEALTH: Id = id(0x158C_3F08_7DC9_7878, "GET_ENTITY_HEALTH", 2);
    pub const GET_ENTITY_MAX_HEALTH: Id = id(0x92E8_F3C3_EA28_A89F, "GET_ENTITY_MAX_HEALTH", 2);
    /// `(ped, 0)` -> the vehicle.
    pub const GET_VEHICLE_PED_IS_USING: Id = id(0xE5D1_5782_9F6B_52FE, "GET_VEHICLE_PED_IS_USING", 3);
    /// `(vehicle)` -> f, 0 to 1.
    pub const GET_VEHICLE_BODY_HEALTH: Id = id(0x81CC_3E91_BDEE_C47A, "GET_VEHICLE_BODY_HEALTH", 2);
    /// `(entity)` -> i, 0 outdoors.
    pub const GET_INTERIOR_FROM_ENTITY: Id = id(0xA89B_909E_4BE8_9767, "GET_INTERIOR_FROM_ENTITY", 2);
    /// `(ped, i place)` -> entity
    pub const GET_CURRENT_PED_WEAPON_ENTITY_INDEX: Id = id(0x650F_4A03_C4C6_F56C, "GET_CURRENT_PED_WEAPON_ENTITY_INDEX", 3);
    /// `(ped)` -> entity: what it holds, out of its hand
    pub const GET_WEAPON_OBJECT_FROM_PED: Id = id(0x4BFA_2EE3_3959_8764, "_GET_WEAPON_OBJECT_FROM_PED", 2);
    /// `(weapon object, ptr: where a list is)` -> b: the parts it is made of, unnamed in every list
    pub const GET_WEAPON_PARTS: Id = id(0xA090_BB4E_508A_DB54, "the parts of a weapon", 3);
    /// `(weapon object, ptr: a list)` -> b: these parts are put on it, unnamed too
    pub const ADD_WEAPON_PARTS: Id = id(0x7EB4_D825_2084_C7E1, "parts for a weapon", 3);
    /// `(weapon object, ptr: a list)` -> b: these come off it, unnamed as well
    pub const TAKE_WEAPON_PARTS: Id = id(0x6F96_CA14_70CD_D36D, "parts off a weapon", 3);
    /// `(ped, &h weapon, i where, b)` -> b
    pub const GET_CURRENT_PED_WEAPON: Id = id(0x465F_E2AB_C578_1BB4, "GET_CURRENT_PED_WEAPON", 5);
    /// `(ped, h weapon, b at once, i place, b, b, b)`
    pub const SET_CURRENT_PED_WEAPON: Id = id(0xAB68_83F3_5209_6D4D, "SET_CURRENT_PED_WEAPON", 8);
    /// `(ped, ptr: the thing's own number, i place, i 0)` -> b
    pub const GET_PED_WEAPON_GUID: Id = id(0xA71A_DD9A_96D6_1DDE, "GET_PED_WEAPON_GUID_AT_ATTACH_POINT", 5);
    /// `(ped, ptr, i 0)`
    pub const REMOVE_WEAPON_BY_GUID: Id = id(0x6E7E_EB7A_AE3C_48EA, "_REMOVE_WEAPON_FROM_PED_BY_GUID", 4);
    /// `(h weapon)` -> h, 0 for what is none.
    pub const GET_WEAPONTYPE_GROUP: Id = id(0xAE66_00DA_1235_EB35, "GET_WEAPONTYPE_GROUP", 1);
    /// `(0)` -> b
    pub const IS_PLAYER_FREE_AIMING: Id = id(0xB41E_3162_6C90_6982, "IS_PLAYER_FREE_AIMING", 1);
    pub const IS_PLAYER_TARGETTING_ANYTHING: Id = id(0xF06C_A07C_B9FA_3991, "IS_PLAYER_TARGETTING_ANYTHING", 1);
    /// `(ped)` -> b, on the frame of the shot.
    pub const IS_PED_SHOOTING: Id = id(0x32F8_0E5E_CB9E_97D7, "IS_PED_SHOOTING", 2);
    /// `(ped, i -1: any, i 0)` -> b
    pub const IS_PED_PERFORMING_MELEE_ACTION: Id = id(0x0667_F028_2335_E6E2, "IS_PED_PERFORMING_MELEE_ACTION", 4);
    /// `(ped, ped whom, i, i, i, i)`
    pub const TASK_COMBAT_PED: Id = id(0xF845_3B7B_0E99_1B7B, "TASK_COMBAT_PED", 8);
    /// `(ped, ped whom or nobody)` -> b
    pub const IS_PED_IN_COMBAT: Id = id(0x9959_D871_B7A6_0E03, "IS_PED_IN_COMBAT", 4);
    /// `(ped, i)`
    pub const SET_PED_ACCURACY: Id = id(0xE2B6_2149_8510_47A3, "SET_PED_ACCURACY", 3);
    /// `(ped, h group)`
    pub const SET_PED_RELATIONSHIP_GROUP_HASH: Id = id(0x7D62_226D_37F5_8B53, "SET_PED_RELATIONSHIP_GROUP_HASH", 3);
    pub const SET_ENTITY_CAN_BE_DAMAGED: Id = id(0x46F1_79E0_F2F9_2ADD, "SET_ENTITY_CAN_BE_DAMAGED", 3);
    pub const SET_ENTITY_ONLY_DAMAGED_BY_PLAYER: Id = id(0xCF6A_2BCF_B8CA_6797, "SET_ENTITY_ONLY_DAMAGED_BY_PLAYER", 3);
    /// `(e, b, h group)`
    pub const SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP: Id =
        id(0x79B6_1FEA_F10E_504E, "SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP", 4);
    /// `(ped, i amount, i bone or -1, e by, b, h weapon)`
    pub const APPLY_DAMAGE_TO_PED: Id = id(0x29C0_E72B_968E_A831, "APPLY_DAMAGE_TO_PED", 8);
    /// `(e, e by, b, b)` -> b
    pub const HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY: Id = id(0xEEBC_5379_8491_8413, "HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY", 6);
    /// `(ped)` -> f. FasterMP's name for it; VI:MP's list guesses another. Only what changes in it
    /// with a hurt is read.
    pub const GET_PED_TOTAL_ARMOUR: Id = id(0x6FC6_758E_4241_EB7C, "_GET_PED_TOTAL_ARMOUR", 2);
    pub const CLEAR_ENTITY_LAST_DAMAGE_ENTITY: Id = id(0xB231_02F0_44E6_5382, "CLEAR_ENTITY_LAST_DAMAGE_ENTITY", 2);
    pub const GET_FINAL_RENDERED_CAM_COORD: Id = id(0x13D4_BE90_ACAD_1FDA, "GET_FINAL_RENDERED_CAM_COORD", 0);
    /// `(i order)` -> v, radians
    pub const GET_FINAL_RENDERED_CAM_FOV: Id = id(0xE1AF_7095_FB50_8868, "GET_FINAL_RENDERED_CAM_FOV", 0);
    pub const SET_HUD_ENABLED: Id = id(0xE517_4438_7071_BD00, "SET_HUD_ENABLED", 1);
    pub const GET_FINAL_RENDERED_CAM_ROT: Id = id(0x7A22_D935_9FD9_7A42, "GET_FINAL_RENDERED_CAM_ROT", 1);
    /// `(v from, v to, i damage, b, h weapon, ped whose, b, f -1, b)`
    pub const SHOOT_SINGLE_BULLET_BETWEEN_COORDS: Id = id(0x389F_90D3_7989_AB34, "SHOOT_SINGLE_BULLET_BETWEEN_COORDS", 12);
    /// `(ped, v at, i exact, f, i which of its weapons, f damage)`: the weapon in its hand fires.
    pub const SHOOT_TRIGGER_AT_COORDS: Id = id(0xEAAB_194F_B3A8_0D82, "_SHOOT_TRIGGER_AT_COORDS", 8);
    /// `(vehicle, b)`
    pub const SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER: Id = id(0x12C6_863A_44A5_C057, "SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER", 3);
    pub const SET_VEHICLE_IS_STOLEN: Id = id(0x200D_A365_93CD_037E, "SET_VEHICLE_IS_STOLEN", 3);
    /// `(ped, i ms, b)`
    /// `(ped, v to, v at, f pace, f near, i 1, i 16, h, entity)`: goes there with its weapon raised
    /// at the other place, without firing (FasterMP, seen in the game: lower with other numbers).
    pub const TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD: Id =
        id(0xC7A4_753F_EECE_A54C, "TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD", 13);
    /// `(ped, vehicle, f m/s, i how, 0)`: drives about like anyone.
    pub const TASK_VEHICLE_DRIVE_WANDER: Id = id(0x62CC_82FF_B7FE_BD6A, "TASK_VEHICLE_DRIVE_WANDER", 7);
    /// `(ped, f, i)`: walks about.
    pub const TASK_WANDER_STANDARD: Id = id(0xD8B0_95E4_4463_1F88, "TASK_WANDER_STANDARD", 4);
    pub const TASK_KNOCKED_OUT: Id = id(0xF5B6_A5D7_06FB_D80F, "TASK_KNOCKED_OUT", 4);
    /// `(ped, i ms)`
    pub const TASK_KNOCKED_OUT_SET_DURATION: Id = id(0x1E90_8484_004A_DF5C, "_TASK_KNOCKED_OUT_SET_DURATION", 3);
    /// `(ped, b, b)`: lets them end.
    pub const CLEAR_PED_TASKS: Id = id(0xE950_0D32_1E10_C3ED, "CLEAR_PED_TASKS", 4);
    // What a body does at furniture ([`Game::scenario`] and those after it).
    /// `(ped, i hash, v, f heading in degrees, i ms, i seated, i put there, i, f, i)`
    pub const TASK_START_SCENARIO_AT_POSITION: Id = id(0xCB50_C32E_B2E0_9E03, "TASK_START_SCENARIO_AT_POSITION", 12);
    /// `(ped, i hash, i ms, b with its beginning, i, f, i)`
    pub const TASK_START_SCENARIO_IN_PLACE_HASH: Id = id(0xEDD6_EAB0_ADB4_ABC9, "TASK_START_SCENARIO_IN_PLACE_HASH", 8);
    /// `(ped, i hash)`
    pub const IS_PED_USING_SCENARIO_HASH: Id = id(0xA837_DD93_CB29_53EE, "IS_PED_USING_SCENARIO_HASH", 3);
    /// `(i dict)`
    pub const REQUEST_ANIM_DICT: Id = id(0xCDE0_6B4B_579D_5D52, "REQUEST_ANIM_DICT", 1);
    pub const HAS_ANIM_DICT_LOADED: Id = id(0xFF64_BF35_D800_9017, "HAS_ANIM_DICT_LOADED", 1);
    /// `(e, &512 bytes)`
    pub const PLAY_ENTITY_SCRIPTED_ANIM: Id = id(0xB818_030E_885E_113A, "PLAY_ENTITY_SCRIPTED_ANIM", 3);
    /// `(ped, i tag, v offset)` -> v; for a tag it does not have, the ped's own place
    pub const GET_PED_BONE_COORDS: Id = id(0xBF17_94B1_E83F_8039, "GET_PED_BONE_COORDS", 5);
    pub const IS_PED_MALE: Id = id(0x8B77_45B9_9260_A055, "IS_PED_MALE", 2);
    pub const CLEAR_PED_BLOOD_DAMAGE: Id = id(0x5A5B_A7E8_701D_D98A, "CLEAR_PED_BLOOD_DAMAGE", 2);
    pub const CLEAR_PED_WETNESS: Id = id(0x255B_C181_638D_F889, "CLEAR_PED_WETNESS", 2);
    /// `(ped, f)`
    pub const SET_PED_WETNESS_AMOUNT: Id = id(0x8F17_5D34_0630_0A44, "_SET_PED_WETNESS_AMOUNT", 3);
    /// `(e, i -1: the whole of it)` -> v, m/s
    pub const GET_ENTITY_VELOCITY: Id = id(0x2730_6B56_B7FA_2D4E, "GET_ENTITY_VELOCITY", 3);
    /// `(e, i order)` -> v, radians
    pub const GET_ENTITY_ROTATION: Id = id(0x3CD3_4B70_1F63_5079, "GET_ENTITY_ROTATION", 3);
    /// `(e, v, i order, b)`
    pub const SET_ENTITY_ROTATION: Id = id(0x0121_BBE1_6337_CEB2, "SET_ENTITY_ROTATION", 6);
    /// `(ped, f)`: for one frame, as the next.
    pub const SET_PED_DESIRED_MOVE_BLEND_RATIO: Id = id(0x8E96_ED3A_E167_D537, "SET_PED_DESIRED_MOVE_BLEND_RATIO", 3);
    pub const SET_PED_MAX_MOVE_BLEND_RATIO: Id = id(0xBD88_2D14_6BFE_0D2D, "SET_PED_MAX_MOVE_BLEND_RATIO", 3);
    /// `(ped, 80 bytes)` ([`GameNatives::go_to`])
    pub const TASK_GO_STRAIGHT_TO_COORD: Id = id(0xB0E1_9074_2894_A84B, "TASK_GO_STRAIGHT_TO_COORD", 12);
    /// `(ped, b)`
    pub const TASK_JUMP: Id = id(0xFB1F_984E_F51B_F79E, "TASK_JUMP", 3);
    /// `(96 bytes, i cancel, token)` -> a task, as for a ped
    pub const CREATE_VEHICLE: Id = id(0xE964_9529_58DE_F7B3, "CREATE_VEHICLE", 14);
    /// `(&e)`
    pub const DELETE_VEHICLE: Id = id(0x73B5_8F07_1DF5_6F62, "DELETE_VEHICLE", 1);
    /// `(&e)`
    pub const SET_ENTITY_AS_NO_LONGER_NEEDED: Id = id(0xE9D4_698B_B68E_2D07, "SET_ENTITY_AS_NO_LONGER_NEEDED", 1);
    /// `(vehicle, b on, b at once, b)`
    pub const SET_VEHICLE_ENGINE_ON: Id = id(0x3465_D187_49B3_05EB, "SET_VEHICLE_ENGINE_ON", 5);
    /// `(vehicle)` -> i: 0 none, 1 unlocked
    pub const GET_VEHICLE_DOOR_LOCK_STATUS: Id = id(0xB0DB_962C_3798_02EB, "GET_VEHICLE_DOOR_LOCK_STATUS", 2);
    /// `(vehicle, i)`
    pub const SET_VEHICLE_DOORS_LOCKED: Id = id(0xF8A2_AA26_6908_7595, "SET_VEHICLE_DOORS_LOCKED", 3);
    /// `(vehicle)` -> b: either of the two below is set. The three are named by FasterMP.
    pub const VEHICLE_IS_KEY_LOCKED: Id = id(0x4ED3_FB8C_7EAA_94AF, "VEHICLE_IS_KEY_LOCKED", 2);
    /// `(vehicle, b)`: it asks for a key until it has run.
    pub const SET_VEHICLE_NEEDS_KEYS: Id = id(0xE0EF_4FFB_6A7C_23C7, "SET_VEHICLE_NEEDS_KEYS", 3);
    /// `(vehicle, b)`: it asks for one whatever it did.
    pub const SET_VEHICLE_NEVER_UNLOCKS: Id = id(0xEF71_85CF_3B34_C7C6, "SET_VEHICLE_NEVER_UNLOCKS", 3);
    pub const IS_VEHICLE_ON_ALL_WHEELS: Id = id(0xD69A_B11F_F2A2_EE6A, "IS_VEHICLE_ON_ALL_WHEELS", 2);
    /// `(vehicle, i seat)` -> e; -1 is the driver's
    pub const GET_PED_IN_VEHICLE_SEAT: Id = id(0x8F49_AC99_44BF_22DD, "GET_PED_IN_VEHICLE_SEAT", 3);
    pub const GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS: Id = id(0xEA19_D1F9_563A_A0E3, "GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS", 2);
    /// `(ped, vehicle, i seat)`
    pub const SET_PED_INTO_VEHICLE: Id = id(0x61E3_F9C2_08A4_F29D, "SET_PED_INTO_VEHICLE", 5);
    /// `(ped, vehicle, i ms, i seat, f speed, i flags)`
    pub const TASK_ENTER_VEHICLE: Id = id(0xB92F_6357_3DF1_AF55, "TASK_ENTER_VEHICLE", 8);
    /// `(ped, i, i)`
    pub const TASK_LEAVE_ANY_VEHICLE: Id = id(0xC090_DDB8_AFB2_AB20, "TASK_LEAVE_ANY_VEHICLE", 4);
    /// `(ped, b)` -> e
    pub const GET_VEHICLE_PED_IS_ENTERING: Id = id(0x27C8_5A03_06D9_6E51, "GET_VEHICLE_PED_IS_ENTERING", 3);
    /// `(ped)` -> i
    pub const GET_SEAT_PED_IS_TRYING_TO_ENTER: Id = id(0x29BE_432D_90B3_7A53, "GET_SEAT_PED_IS_TRYING_TO_ENTER", 2);
    /// `(ped, i)`; 1: never
    /// `(ped)` -> b: from the walk to the door until seated; the vehicle reads as none at first.
    pub const IS_PED_GETTING_INTO_A_VEHICLE: Id = id(0xA8DD_B871_44F9_D4D4, "IS_PED_GETTING_INTO_A_VEHICLE", 2);
    /// `(ped)` -> b: no more from the start of getting out.
    pub const IS_PED_SITTING_IN_ANY_VEHICLE: Id = id(0x1246_0107_7D95_5A79, "IS_PED_SITTING_IN_ANY_VEHICLE", 2);
    /// `(ped)` -> b: pulls someone out.
    pub const IS_PED_JACKING: Id = id(0xE204_9E25_B51B_006E, "IS_PED_JACKING", 2);
    /// `(ped, i task)` -> b
    pub const GET_IS_TASK_ACTIVE: Id = id(0x3855_BEAA_4F89_FCCE, "GET_IS_TASK_ACTIVE", 3);
    /// `(ped, i flag, b)`
    pub const SET_PED_CONFIG_FLAG: Id = id(0x40BE_3B9C_E6EC_01B3, "SET_PED_CONFIG_FLAG", 4);
    /// `(vehicle, ped or none, i 0)`
    pub const SET_VEHICLE_EXCLUSIVE_DRIVER: Id = id(0xC46B_9C49_3946_40ED, "SET_VEHICLE_EXCLUSIVE_DRIVER", 5);
    /// `(ped, vehicle, i flags, e, a, i)`
    pub const TASK_LEAVE_VEHICLE: Id = id(0x5B6F_41FD_2C24_319E, "TASK_LEAVE_VEHICLE", 9);
    /// `(i group, h action)` -> b
    pub const IS_CONTROL_JUST_PRESSED: Id = id(0xE224_B6D0_A7FB_E8EF, "IS_CONTROL_JUST_PRESSED", 2);
    /// `(vehicle, i door)` -> f, 0 shut to 1 open
    pub const GET_VEHICLE_DOOR_ANGLE_RATIO: Id = id(0x098A_5D55_219F_EBD4, "GET_VEHICLE_DOOR_ANGLE_RATIO", 3);
    /// `(vehicle, i door)` -> b
    pub const IS_VEHICLE_DOOR_BROKEN: Id = id(0xFD52_CBFD_1686_44A9, "IS_VEHICLE_DOOR_BROKEN", 3);
    /// `(vehicle, i wheel, b to the rim)` -> b
    pub const IS_VEHICLE_TYRE_BURST: Id = id(0x0522_993D_5719_2214, "IS_VEHICLE_TYRE_BURST", 4);
    /// `(vehicle, i window)` -> b
    pub const IS_VEHICLE_WINDOW_INTACT: Id = id(0xC1FA_4ED3_F186_EF59, "IS_VEHICLE_WINDOW_INTACT", 3);
    /// `(vehicle)` -> f, 0 to 1
    pub const GET_VEHICLE_ENGINE_HEALTH: Id = id(0xBC4D_DF7E_6F24_0053, "GET_VEHICLE_ENGINE_HEALTH", 2);
    /// `(vehicle, f)`
    pub const SET_VEHICLE_BODY_HEALTH: Id = id(0x0D73_985F_AA33_551B, "SET_VEHICLE_BODY_HEALTH", 3);
    /// `(vehicle, f)`
    pub const SET_VEHICLE_ENGINE_HEALTH: Id = id(0x74B9_AB10_7423_A466, "SET_VEHICLE_ENGINE_HEALTH", 3);
    /// `(vehicle, i wheel, b, f 1000)`
    pub const SET_VEHICLE_TYRE_BURST: Id = id(0x7EBE_F0D1_E7E8_8C8D, "SET_VEHICLE_TYRE_BURST", 5);
    /// `(vehicle, i window)`
    pub const SMASH_VEHICLE_WINDOW: Id = id(0x6E20_D1C3_6CF3_23AE, "SMASH_VEHICLE_WINDOW", 3);
    /// `(vehicle, i window)`
    pub const REMOVE_VEHICLE_WINDOW: Id = id(0xEA0D_220E_8BA0_EA5D, "REMOVE_VEHICLE_WINDOW", 3);
    /// `(vehicle, i door, b no door on the ground)`
    pub const SET_VEHICLE_DOOR_BROKEN: Id = id(0x5E39_287F_6999_30DF, "SET_VEHICLE_DOOR_BROKEN", 4);
    /// `(vehicle, i door, b loose, b at once)`
    pub const SET_VEHICLE_DOOR_OPEN: Id = id(0x5B98_DBED_AAF3_1C6D, "SET_VEHICLE_DOOR_OPEN", 5);
    /// `(vehicle, i door, b at once)`
    pub const SET_VEHICLE_DOOR_SHUT: Id = id(0xE02F_15F6_95C3_DB46, "SET_VEHICLE_DOOR_SHUT", 4);
    /// `(vehicle, b heard, b unseen, e by)`
    pub const EXPLODE_VEHICLE: Id = id(0x13A8_9628_8A23_1261, "EXPLODE_VEHICLE", 6);
    /// `(ped)` -> b: the player, in the last 250 ms
    pub const IS_PED_PRESSING_HORN: Id = id(0x379E_C409_C764_E2E7, "IS_PED_PRESSING_HORN", 2);
    /// `(vehicle, i ms)`
    pub const PLAY_VEHICLE_HORN_FOR_DURATION: Id = id(0x7301_8455_AC00_2583, "PLAY_VEHICLE_HORN_FOR_DURATION", 3);
    /// `(vehicle)`
    pub const STOP_VEHICLE_HORN: Id = id(0xF11E_7CCD_193A_47CC, "STOP_VEHICLE_HORN", 2);
    /// `(vehicle)` -> i: 1 and 2 down
    pub const GET_CONVERTIBLE_ROOF_STATE: Id = id(0xB0FD_0B99_6326_BA85, "GET_CONVERTIBLE_ROOF_STATE", 2);
    /// `(vehicle, b at once)`
    pub const LOWER_CONVERTIBLE_ROOF: Id = id(0x2B04_D92D_74EB_602D, "LOWER_CONVERTIBLE_ROOF", 3);
    /// `(vehicle, b at once)`
    pub const RAISE_CONVERTIBLE_ROOF: Id = id(0x7B97_9FB6_14C5_499E, "RAISE_CONVERTIBLE_ROOF", 3);
    /// `(vehicle)` -> f: only of one that is drawn, the command does not check it
    pub const GET_VEHICLE_DIRT_LEVEL: Id = id(0x08DE_C777_10F8_6AAA, "GET_VEHICLE_DIRT_LEVEL", 2);
    /// `(entity)` -> b
    pub const IS_ENTITY_ON_FIRE: Id = id(0x31DA_83C1_E428_3C8E, "IS_ENTITY_ON_FIRE", 2);
    /// `(entity, f, i bone or -1, i flags)`
    pub const START_ENTITY_FIRE: Id = id(0x5BB2_97DD_3B23_8BE7, "START_ENTITY_FIRE", 5);
    /// `(entity, b, b)`
    pub const STOP_ENTITY_FIRE: Id = id(0x3BF3_E167_7C6F_8AE2, "STOP_ENTITY_FIRE", 4);
    /// `(vehicle)` -> b
    pub const GET_IS_VEHICLE_ENGINE_RUNNING: Id = id(0xD336_13CF_E552_CF8A, "GET_IS_VEHICLE_ENGINE_RUNNING", 2);
    /// `(vehicle)` -> b
    pub const IS_VEHICLE_SIREN_ON: Id = id(0x2BD8_340A_7E06_12F6, "IS_VEHICLE_SIREN_ON", 2);
    /// `(vehicle)` -> b
    pub const IS_VEHICLE_SIREN_AUDIO_ON: Id = id(0xC320_47AE_EAF9_E21B, "IS_VEHICLE_SIREN_AUDIO_ON", 2);
    /// `(vehicle, i 0 to 5, i, i)`
    pub const SET_EMERGENCY_VEHICLE_SIREN_STATE: Id = id(0x23E8_2748_BCEE_97B8, "SET_EMERGENCY_VEHICLE_SIREN_STATE", 5);
    /// `(vehicle, b)`
    pub const SET_VEHICLE_HAS_MUTED_SIRENS: Id = id(0xA8F2_1F3C_1960_BF50, "SET_VEHICLE_HAS_MUTED_SIRENS", 3);
    /// `(vehicle, b)`
    pub const SET_SIREN_WITH_NO_DRIVER: Id = id(0x4691_430D_E010_F97C, "SET_SIREN_WITH_NO_DRIVER", 3);
    /// `(vehicle, h light)` -> b: lit now
    pub const GET_LIGHTS_STATE: Id = id(0x67AB_7A08_3869_3A63, "GET_LIGHTS_STATE", 3);
    /// `(vehicle, i: 0 the game's, 1 off, 2 on)`
    pub const SET_VEHICLE_LIGHTS: Id = id(0x6AD3_5182_9D60_F5F1, "SET_VEHICLE_LIGHTS", 3);
    /// `(vehicle, b)`
    pub const SET_VEHICLE_FULLBEAM: Id = id(0x9408_EC23_8C9C_66B2, "SET_VEHICLE_FULLBEAM", 3);
    /// `(vehicle, b left, b on)`
    pub const SET_VEHICLE_INDICATOR_LIGHTS: Id = id(0x1561_A233_A564_614A, "SET_VEHICLE_INDICATOR_LIGHTS", 4);
    /// `(vehicle, b on)`
    pub const SET_VEHICLE_HAZARD_LIGHTS: Id = id(0x8863_8E3B_8C68_73BA, "SET_VEHICLE_HAZARD_LIGHTS", 3);
    pub const SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE: Id = id(0xE4B8_83B7_859A_CA96, "SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE", 3);
    /// `(entity, i which, b)`: 2 fire, 4 explosions, 8 collisions, 16 blows
    pub const SET_ENTITY_PROOFS: Id = id(0x9076_F447_0511_F663, "SET_ENTITY_PROOFS", 4);
    /// `(entity, entity, b)`: false holds until true, which ends once they are apart
    pub const SET_ENTITY_NO_COLLISION_ENTITY: Id = id(0x7DDC_3C72_1FC8_40F9, "SET_ENTITY_NO_COLLISION_ENTITY", 5);
    /// `(entity, v)`: world axes, rad/s
    pub const SET_ENTITY_ANGULAR_VELOCITY: Id = id(0x6C02_4422_F1CA_C1EA, "SET_ENTITY_ANGULAR_VELOCITY", 4);
    pub const GET_ENTITY_ANGULAR_VELOCITY: Id = id(0x9749_C5EA_51F1_FB46, "GET_ENTITY_ANGULAR_VELOCITY", 2);
    /// `(vehicle, f m/s, b false)`: wakes one whose body sleeps
    pub const SET_VEHICLE_FORWARD_SPEED: Id = id(0x60ED_0918_0606_D50B, "SET_VEHICLE_FORWARD_SPEED", 4);
    // `(vehicle, b)`, see `crate::shield`.
    pub const SET_VEHICLE_CAN_BREAK: Id = id(0x4B9B_99EE_3A12_62A6, "SET_VEHICLE_CAN_BREAK", 3);
    pub const SET_VEHICLE_WHEELS_CAN_BREAK: Id = id(0xFD8A_0488_7C6E_C83B, "SET_VEHICLE_WHEELS_CAN_BREAK", 3);
    pub const SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED: Id = id(0x17EE_ABE3_B407_ECE5, "SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED", 3);
    /// A door of the world: which layer of flags, those meant, those of them on, those let go.
    pub const REQUEST_SET_DOOR_FLAGS: Id = id(0x3952_69F1_9E3F_424E, "REQUEST_SET_DOOR_FLAGS", 5);
    /// The door, at once or not, 0.
    pub const CLOSE_DOOR: Id = id(0xA1F2_7C0D_57E6_73AA, "CLOSE_DOOR", 3);
    pub const SET_VEHICLE_STRONG: Id = id(0x3607_7FC2_54CE_AAEA, "SET_VEHICLE_STRONG", 3);
    pub const SET_DISABLE_VEHICLE_ENGINE_FIRES: Id = id(0xD4F9_46A1_2EB9_11A0, "SET_DISABLE_VEHICLE_ENGINE_FIRES", 3);
    pub const SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE: Id = id(0x5DFF_E3EB_A86A_0418, "SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE", 3);
}

/// A list of numbers as the game's weapon commands take one: how many, how many it has room for, how
/// long each is, and from 0x28 on, the numbers.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Parts {
    head: [u32; 10],
    parts: [u32; MOST_PARTS],
}

/// The game puts 40 on a weapon at most.
const MOST_PARTS: usize = 128;

impl Parts {
    fn of(parts: &[u32]) -> Box<Parts> {
        let n = parts.len().min(MOST_PARTS);
        let mut list = Box::new(Parts { head: [0; 10], parts: [0; MOST_PARTS] });
        list.head[2..5].copy_from_slice(&[n as u32, MOST_PARTS as u32, 4]);
        list.parts[..n].copy_from_slice(&parts[..n]);
        list
    }

    fn read(&self) -> Vec<u32> {
        self.parts[..(self.head[2] as usize).min(MOST_PARTS)].to_vec()
    }
}

/// The weapon of someone who holds none.
pub(crate) const UNARMED: u32 = seventh_proto::fight::UNARMED;
/// The group of people the others' copies are in: strangers to the player, whom the game lets them
/// aim at and strike ("CRIMINAL").
const COPIES: u32 = 0xB94F_C338;
/// The places a ped carries weapons at: 0 the hand, 9 the back.
const CARRIED_AT: u64 = 16;

/// How a ped goes about the world: what makes the player's body the player's for the shops, which
/// a ped just made does not have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ways {
    /// What it may do with things and people.
    pub interaction: u32,
    pub brawl: u32,
}

/// The action that takes the game's phone out.
const PHONE_ACTION: u32 = 0x4CF8_71D0;
/// What a body held still must not do, on foot and at the wheel. The first three walk: pressed on a
/// body without collision, they stopped the game for others (FasterMP's issue 562).
const STILL: [u32; 15] = [
    crate::clothes::joaat("input_", "move_ud"),
    crate::clothes::joaat("input_", "move_lr"),
    crate::clothes::joaat("input_", "move_up_only"),
    crate::clothes::joaat("input_", "sprint"),
    crate::clothes::joaat("input_", "jump"),
    crate::clothes::joaat("input_", "enter"),
    crate::clothes::joaat("input_", "attack"),
    crate::clothes::joaat("input_", "aim"),
    crate::clothes::joaat("input_", "melee_attack"),
    crate::clothes::joaat("input_", "melee_grapple"),
    crate::clothes::joaat("input_", "veh_accelerate"),
    crate::clothes::joaat("input_", "veh_brake"),
    crate::clothes::joaat("input_", "veh_move_lr"),
    crate::clothes::joaat("input_", "veh_handbrake"),
    crate::clothes::joaat("input_", "veh_exit"),
];

/// What a racer must not do at the wheel.
const ABOARD: [u32; 4] = [
    crate::clothes::joaat("input_", "veh_exit"),
    crate::clothes::joaat("input_", "enter"),
    crate::clothes::joaat("input_", "attack"),
    crate::clothes::joaat("input_", "aim"),
];

/// A race checkpoint as `_CREATE_MARKER` takes it: a pointer to its type's table, whose third word
/// is the type, then the place and three switches (the finish flag; no trigger of its own: the
/// server says who passed; the beam of light). The game reads the place with an aligned load, so
/// the whole starts eight bytes past a multiple of sixteen. Found by FasterMP (GPL-3.0,
/// `mods/sixm/src/script_markers.rs`), which this follows.
#[repr(C, align(16))]
struct Marker([u8; Marker::SIZE + 8]);

impl Marker {
    const SIZE: usize = 0x70;
    const CHECKPOINT: u64 = 0xE13A_804E_0E7E_7522;

    fn checkpoint(table: &[u64; 3], at: [f32; 3], finish: bool) -> Marker {
        let mut m = Marker([0; Marker::SIZE + 8]);
        let it = &mut m.0[8..];
        it[..8].copy_from_slice(&(table.as_ptr() as u64).to_le_bytes());
        for (i, v) in at.iter().enumerate() {
            it[8 + i * 4..][..4].copy_from_slice(&v.to_le_bytes());
        }
        (it[0x18], it[0x19], it[0x1A]) = (finish as u8, 1, 1);
        m
    }
}

/// Every command, for the check at install.
pub const ALL: [Id; 284] = [
    id::CREATE_MARKER,
    id::REMOVE_MARKER,
    id::SET_WAYPOINT_OFF,
    id::GET_CURRENT_PED_WEAPON_ENTITY_INDEX,
    id::GET_WEAPON_OBJECT_FROM_PED,
    id::GET_WEAPON_PARTS,
    id::ADD_WEAPON_PARTS,
    id::TAKE_WEAPON_PARTS,
    id::SHOOT_TRIGGER_AT_COORDS,
    id::SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER,
    id::SET_VEHICLE_IS_STOLEN,
    id::SET_NEW_WAYPOINT_AT_COORD,
    id::REQUEST_SET_DOOR_FLAGS,
    id::CLOSE_DOOR,
    id::TASK_COMBAT_PED,
    id::IS_PED_IN_COMBAT,
    id::SET_PED_ACCURACY,
    id::GET_VEHICLE_DOOR_LOCK_STATUS,
    id::SET_VEHICLE_DOORS_LOCKED,
    id::VEHICLE_IS_KEY_LOCKED,
    id::SET_VEHICLE_NEEDS_KEYS,
    id::SET_VEHICLE_NEVER_UNLOCKS,
    id::IS_WAYPOINT_ACTIVE,
    id::IS_THIS_MODEL_A_HELI,
    id::IS_THIS_MODEL_A_PLANE,
    id::IS_CINEMATIC_CAM_RENDERING,
    id::GET_WAYPOINT_COORDS,
    id::REQUEST_COLLISION_AT_COORD,
    id::SET_VEHICLE_ON_GROUND_PROPERLY,
    id::GET_VEHICLE_TRAILER_VEHICLE,
    id::ATTACH_VEHICLE_TO_TRAILER,
    id::DETACH_VEHICLE_FROM_TRAILER,
    id::TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD,
    id::CREATE_OBJECT,
    id::DELETE_OBJECT,
    id::GET_MODEL_DIMENSIONS,
    id::DRAW_LIGHT_WITH_RANGE,
    id::GET_ENTITY_VELOCITY,
    id::GET_ENTITY_ROTATION,
    id::SET_ENTITY_ROTATION,
    id::SET_PED_DESIRED_MOVE_BLEND_RATIO,
    id::SET_PED_MAX_MOVE_BLEND_RATIO,
    id::TASK_GO_STRAIGHT_TO_COORD,
    id::TASK_JUMP,
    id::CREATE_VEHICLE,
    id::DELETE_VEHICLE,
    id::SET_ENTITY_AS_NO_LONGER_NEEDED,
    id::SET_VEHICLE_ENGINE_ON,
    id::IS_VEHICLE_ON_ALL_WHEELS,
    id::GET_PED_IN_VEHICLE_SEAT,
    id::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS,
    id::SET_PED_INTO_VEHICLE,
    id::TASK_ENTER_VEHICLE,
    id::TASK_LEAVE_ANY_VEHICLE,
    id::GET_VEHICLE_PED_IS_ENTERING,
    id::GET_SEAT_PED_IS_TRYING_TO_ENTER,
    id::SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE,
    id::SET_ENTITY_PROOFS,
    id::SET_ENTITY_NO_COLLISION_ENTITY,
    id::SET_ENTITY_ANGULAR_VELOCITY,
    id::GET_ENTITY_ANGULAR_VELOCITY,
    id::SET_VEHICLE_FORWARD_SPEED,
    id::SET_VEHICLE_CAN_BREAK,
    id::SET_VEHICLE_WHEELS_CAN_BREAK,
    id::SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED,
    id::SET_VEHICLE_STRONG,
    id::SET_DISABLE_VEHICLE_ENGINE_FIRES,
    id::SET_DISABLE_VEHICLE_PETROL_TANK_DAMAGE,
    id::IS_PED_GETTING_INTO_A_VEHICLE,
    id::IS_PED_SITTING_IN_ANY_VEHICLE,
    id::IS_PED_JACKING,
    id::GET_IS_TASK_ACTIVE,
    id::SET_PED_CONFIG_FLAG,
    id::SET_VEHICLE_EXCLUSIVE_DRIVER,
    id::TASK_LEAVE_VEHICLE,
    id::IS_CONTROL_JUST_PRESSED,
    id::GET_VEHICLE_DOOR_ANGLE_RATIO,
    id::IS_VEHICLE_DOOR_BROKEN,
    id::IS_VEHICLE_TYRE_BURST,
    id::IS_VEHICLE_WINDOW_INTACT,
    id::GET_VEHICLE_ENGINE_HEALTH,
    id::SET_VEHICLE_BODY_HEALTH,
    id::SET_VEHICLE_ENGINE_HEALTH,
    id::SET_VEHICLE_TYRE_BURST,
    id::SMASH_VEHICLE_WINDOW,
    id::REMOVE_VEHICLE_WINDOW,
    id::SET_VEHICLE_DOOR_BROKEN,
    id::SET_VEHICLE_DOOR_OPEN,
    id::SET_VEHICLE_DOOR_SHUT,
    id::EXPLODE_VEHICLE,
    id::IS_PED_PRESSING_HORN,
    id::PLAY_VEHICLE_HORN_FOR_DURATION,
    id::STOP_VEHICLE_HORN,
    id::GET_CONVERTIBLE_ROOF_STATE,
    id::LOWER_CONVERTIBLE_ROOF,
    id::RAISE_CONVERTIBLE_ROOF,
    id::GET_VEHICLE_DIRT_LEVEL,
    id::IS_ENTITY_ON_FIRE,
    id::START_ENTITY_FIRE,
    id::STOP_ENTITY_FIRE,
    id::GET_IS_VEHICLE_ENGINE_RUNNING,
    id::IS_VEHICLE_SIREN_ON,
    id::IS_VEHICLE_SIREN_AUDIO_ON,
    id::SET_EMERGENCY_VEHICLE_SIREN_STATE,
    id::SET_VEHICLE_HAS_MUTED_SIRENS,
    id::SET_SIREN_WITH_NO_DRIVER,
    id::GET_LIGHTS_STATE,
    id::SET_VEHICLE_LIGHTS,
    id::SET_VEHICLE_FULLBEAM,
    id::SET_VEHICLE_INDICATOR_LIGHTS,
    id::SET_VEHICLE_HAZARD_LIGHTS,
    id::LOCK_PLACE,
    id::GET_PLACE_FLAGS,
    id::SET_PLACE_FLAG,
    id::CLEAR_PLACE_FLAG,
    id::GET_PLACE_COORDS,
    id::GET_PLACE_KIND,
    id::GET_PLACE_ATTRIBUTE,
    id::PLACE_PROGRAM,
    id::IS_PROGRAM_ON,
    id::SET_PROGRAM_ON,
    id::IS_PROGRAM_LIVE,
    id::CAN_PROGRAM_START,
    id::START_PROGRAM,
    id::STARTS_FOR,
    id::PROGRAM_FLAGS,
    id::GET_PLAYER_CHARACTER,
    id::SET_ENTITY_HEALTH,
    id::SET_VEHICLE_FIXED,
    id::SET_VEHICLE_DIRT_LEVEL,
    id::HAS_PED_GOT_WEAPON,
    id::GIVE_WEAPON_TO_PED,
    id::GET_PED_AMMO_TYPE,
    id::GET_PED_AMMO,
    id::SET_PED_AMMO,
    id::GET_MAX_AMMO,
    id::DISABLE_CONTROL_ACTION,
    id::SET_PLAYER_FACIAL_MOOD,
    id::CLEAR_PLAYER_FACIAL_MOOD,
    id::SET_PED_DESIRED_LOCO_MOTION_TYPE,
    id::CLEAR_PED_DESIRED_LOCO_MOTION_TYPE,
    id::REQUEST_MOTION_TYPE_ASSET,
    id::HAS_MOTION_TYPE_ASSET_LOADED,
    id::PLAYER_PED_ID,
    id::GET_FRAME_COUNT,
    id::GET_ID_OF_THIS_THREAD,
    id::GET_IS_LOADING_SCREEN_ACTIVE,
    id::IS_SCREEN_FADED_OUT,
    id::IS_SCREEN_FADED_IN,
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
    id::TASK_VEHICLE_DRIVE_WANDER,
    id::TASK_WANDER_STANDARD,
    id::SET_ENTITY_AS_MISSION_ENTITY,
    id::SET_ENTITY_LOD_DIST,
    id::IS_ENTITY_VISIBLE,
    id::GET_ROOM_KEY_FROM_ENTITY,
    id::FORCE_ROOM_FOR_ENTITY,
    id::SET_ENTITY_VISIBLE,
    id::SET_ENTITY_ALPHA,
    id::GET_CLOCK_HOURS,
    id::GET_CLOCK_MINUTES,
    id::SET_CLOCK_TIME,
    id::PAUSE_CLOCK,
    id::SET_WEATHER_TYPE,
    id::SET_WEATHER_TYPE_FROZEN,
    id::CLEAR_OVERRIDE_WEATHER,
    id::CLEAR_WEATHER_TYPE_PERSIST,
    id::DELETE_PED,
    id::DELETE_ENTITY,
    id::SCRIPT_THREAD_ITERATOR_RESET,
    id::SCRIPT_THREAD_ITERATOR_GET_NEXT_THREAD_ID,
    id::GET_HASH_OF_THREAD,
    id::REQUEST_THREAD_EXIT,
    id::GET_ENTITY_MODEL,
    id::IS_ENTITY_DEAD,
    id::SET_ENTITY_COLLISION,
    id::CHANGE_PLAYER_PED,
    id::SET_MINIMAP_FOW_SHOULD_UPDATE,
    id::REVEAL_MINIMAP_VOLUME,
    id::BLIP_ADD_MODIFIER,
    id::BLIP_ADD_FOR_COORDS,
    id::SET_BLIP_SPRITE,
    id::REMOVE_BLIP,
    id::DOES_BLIP_EXIST,
    id::SET_BLIP_COORDS,
    id::GET_CURR_WEATHER_STATE,
    id::SET_CURR_WEATHER_STATE,
    id::SET_BLIP_LABEL,
    id::SHOW_PLACE,
    id::SET_WORLD_SYSTEM,
    id::IS_WORLD_SYSTEM_ON,
    id::REMOVE_CLOTHING_ITEM_FROM_PED,
    id::REQUEST_OUTFIT_COLLECTION,
    id::INSERT_OUTFIT_COLLECTION_ITEM,
    id::COPY_PED_TO_OUTFIT_COLLECTION,
    id::RELEASE_OUTFIT_COLLECTION,
    id::GET_PED_INTERACTION_PERSONALITY,
    id::SET_PED_INTERACTION_PERSONALITY,
    id::SET_PED_PERSONALITY,
    id::GET_PED_BRAWLING_STYLE,
    id::SET_PED_BRAWLING_STYLE,
    id::GET_PLAYER_WANTED_LEVEL,
    id::RAISE_PLAYER_WANTED_LEVEL,
    id::IS_PED_BEING_ARRESTED,
    id::IS_PED_CUFFED,
    id::GET_ENTITY_HEALTH,
    id::GET_ENTITY_MAX_HEALTH,
    id::GET_VEHICLE_PED_IS_USING,
    id::GET_VEHICLE_BODY_HEALTH,
    id::GET_INTERIOR_FROM_ENTITY,
    id::GET_CURRENT_PED_WEAPON,
    id::SET_CURRENT_PED_WEAPON,
    id::GET_PED_WEAPON_GUID,
    id::REMOVE_WEAPON_BY_GUID,
    id::GET_WEAPONTYPE_GROUP,
    id::IS_PLAYER_FREE_AIMING,
    id::IS_PLAYER_TARGETTING_ANYTHING,
    id::IS_PED_SHOOTING,
    id::IS_PED_PERFORMING_MELEE_ACTION,
    id::SET_PED_RELATIONSHIP_GROUP_HASH,
    id::SET_ENTITY_CAN_BE_DAMAGED,
    id::SET_ENTITY_ONLY_DAMAGED_BY_PLAYER,
    id::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP,
    id::APPLY_DAMAGE_TO_PED,
    id::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY,
    id::CLEAR_ENTITY_LAST_DAMAGE_ENTITY,
    id::GET_PED_TOTAL_ARMOUR,
    id::GET_FINAL_RENDERED_CAM_COORD,
    id::GET_FINAL_RENDERED_CAM_ROT,
    id::GET_FINAL_RENDERED_CAM_FOV,
    id::SET_HUD_ENABLED,
    id::SHOOT_SINGLE_BULLET_BETWEEN_COORDS,
    id::TASK_KNOCKED_OUT,
    id::TASK_KNOCKED_OUT_SET_DURATION,
    id::CLEAR_PED_TASKS,
    id::TASK_START_SCENARIO_AT_POSITION,
    id::TASK_START_SCENARIO_IN_PLACE_HASH,
    id::IS_PED_USING_SCENARIO_HASH,
    id::REQUEST_ANIM_DICT,
    id::HAS_ANIM_DICT_LOADED,
    id::PLAY_ENTITY_SCRIPTED_ANIM,
    id::GET_PED_BONE_COORDS,
    id::IS_PED_MALE,
    id::CLEAR_PED_BLOOD_DAMAGE,
    id::CLEAR_PED_WETNESS,
    id::SET_PED_WETNESS_AMOUNT,
    id::GET_GROUND_Z,
    id::SIGHT_TEST,
    id::SIGHT_RESULT,
    id::GET_APPROX_HEIGHT,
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
    /// `GET_GAME_TIMER`, ms of game time: it stops while the game is paused.
    fn game_timer(&mut self) -> Option<u32>;
    /// `SET_GAME_PAUSED(false)`.
    fn unpause(&mut self);
    /// `CLEAR_PED_TASKS_IMMEDIATELY(ped, false, false)`.
    fn clear_tasks(&mut self, ped: Entity);
    /// `FREEZE_ENTITY_POSITION`: a story script may have frozen the player in place.
    fn freeze(&mut self, ped: Entity, on: bool);
    /// `SET_THIS_SCRIPT_CAN_BE_PAUSED(false)` on the calling thread: the tick goes on under the
    /// game's pause menu, so the other players keep moving and the pause watchdog can act.
    fn keep_this_script_running(&mut self);
    fn entity_exists(&mut self, e: Entity) -> bool;
    fn coords(&mut self, e: Entity) -> Option<[f32; 3]>;
    fn heading(&mut self, e: Entity) -> Option<f32>;
    fn set_coords_no_offset(&mut self, e: Entity, pos: [f32; 3]);
    fn set_heading(&mut self, e: Entity, heading: f32);
    fn set_velocity(&mut self, e: Entity, vel: [f32; 3]);
    /// m/s, or nothing if the game does not say.
    fn velocity(&mut self, e: Entity) -> Option<[f32; 3]>;
    /// Pitch, roll and yaw, radians.
    fn rotation(&mut self, e: Entity) -> Option<[f32; 3]>;
    fn set_rotation(&mut self, e: Entity, rot: [f32; 3]);
    /// Tells a ped to walk straight to a place ([`crate::walk`]).
    fn go_to(&mut self, ped: Entity, go: &Go);
    /// The pace it does so at, for this frame.
    fn hold_pace(&mut self, ped: Entity, blend: f32);
    fn jump(&mut self, ped: Entity);
    /// Starts the creation of a vehicle: a ticket for [`Game::poll_ped`].
    fn start_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<u32>;
    /// The game leaves it where it is; `copy`: it is someone else's, and nothing here breaks it.
    fn keep_vehicle(&mut self, vehicle: Entity, copy: bool);
    /// Out of sight, still and in nobody's way; or all that undone.
    fn hide_vehicle(&mut self, vehicle: Entity, hide: bool);
    /// The game's own people and vehicles around a place; `None`: it cannot be told now.
    fn streets(&mut self, around: [f32; 3], radius: f32) -> Option<Vec<Near>>;
    /// Whether that model is a plane's or a helicopter's; false while it cannot be told.
    fn is_aircraft(&mut self, _model: u64) -> bool {
        false
    }
    /// Whether the game shows one of its own cinematic views, as it does of a player who does nothing.
    fn cinema(&mut self) -> bool {
        false
    }
    /// Takes some of them away, but none of `keep`.
    fn empty_streets(&mut self, around: [f32; 3], radius: f32, keep: &[Entity]);
    /// How many the game makes, from 0 (none) to 1 (its own number): each frame while not 1.
    fn fill_streets(&mut self, share: f32);
    /// The variant a vehicle was made in (paint and parts), and a copy given the same.
    fn preset(&mut self, vehicle: Entity) -> Option<u32>;
    fn apply_preset(&mut self, vehicle: Entity, preset: u32) -> bool;
    /// Its two paints where they are not the variant's (0: it is), and a copy painted the same.
    fn paint(&mut self, _vehicle: Entity) -> Option<[u32; 2]> {
        None
    }
    fn apply_paint(&mut self, _vehicle: Entity, _paint: [u32; 2]) -> bool {
        false
    }
    /// Someone shown here died where they are.
    fn kill(&mut self, ped: Entity);
    fn delete_vehicle(&mut self, vehicle: Entity);
    /// The game may take it away as any other.
    fn let_go(&mut self, e: Entity);
    fn engine_on(&mut self, vehicle: Entity);
    /// The engine is off and would run; `None`: it cannot be read.
    fn engine_waits(&mut self, vehicle: Entity) -> Option<bool>;
    /// The lock of its doors, in the game's own words, and another put on it.
    fn door_lock(&mut self, vehicle: Entity) -> Option<i32>;
    fn set_door_lock(&mut self, vehicle: Entity, lock: i32);
    /// The game asks for its key and does not start it, and asks no more ([`crate::theft`]).
    fn needs_key(&mut self, vehicle: Entity) -> Option<bool>;
    fn free_key(&mut self, vehicle: Entity);
    /// The state it is in; `open`: the doors open at the last look, `me`: the player, who drives it.
    fn condition(&mut self, vehicle: Entity, open: u8, me: Option<Entity>) -> Option<Condition>;
    /// Something done to a copy.
    fn change(&mut self, vehicle: Entity, what: Change);
    /// The lights in the game's hands again, the horn and the rest let go: the player's own now.
    fn free_lights(&mut self, vehicle: Entity);
    fn on_wheels(&mut self, vehicle: Entity) -> bool;
    /// What a vehicle is driven with ([`crate::pedals`]); `None`: it cannot be read.
    fn pedals(&mut self, vehicle: Entity) -> Option<Drive>;
    /// Drives a copy with these for this frame, whoever sits at its wheel; `None`: lets go of it.
    fn press(&mut self, vehicle: Entity, drive: Option<Drive>);
    /// What it runs with, for the log.
    fn running(&mut self, vehicle: Entity) -> Option<Running>;
    /// Turns it about its upright axis this fast (rad/s, left is more); false: it cannot be done.
    fn spin(&mut self, vehicle: Entity, turn: f32) -> bool;
    /// Rolls it forward (m/s): one that fell asleep does not hear its speed.
    fn wake(&mut self, vehicle: Entity, speed: f32);
    /// Two vehicles go through each other, or are solid again.
    fn pass_through(&mut self, a: Entity, b: Entity, on: bool);
    /// No collision hurts the ped or throws it out.
    fn keep_seated(&mut self, ped: Entity, on: bool);
    /// The vehicle the ped sits in.
    fn vehicle_of(&mut self, ped: Entity) -> Option<Entity>;
    fn in_seat(&mut self, vehicle: Entity, seat: i32) -> Option<Entity>;
    /// Seats beside the driver's.
    fn seats(&mut self, vehicle: Entity) -> i32;
    /// Into the seat at once.
    fn put_in_seat(&mut self, ped: Entity, vehicle: Entity, seat: i32);
    /// Walks to the seat and gets in.
    fn get_in(&mut self, ped: Entity, vehicle: Entity, seat: i32);
    fn get_out(&mut self, ped: Entity);
    /// The ped is getting into a vehicle: which, once the game says it, and the seat.
    fn boarding(&mut self, ped: Entity) -> Option<(Option<Entity>, i32)>;
    /// Sits, and is not getting out.
    fn sitting(&mut self, ped: Entity) -> bool;
    /// Pulls someone out of a vehicle, or (`seated`) is on the way to its wheel.
    fn pulls(&mut self, ped: Entity, seated: bool) -> bool;
    /// `TASK_LEAVE_VEHICLE` with its flags ([`crate::ride`]).
    fn leave(&mut self, ped: Entity, vehicle: Entity, how: i32);
    /// The ped does not slide over to an empty wheel.
    fn no_shuffle(&mut self, ped: Entity, on: bool);
    /// Nobody else gets to this wheel; `None`: anyone again.
    fn only_driver(&mut self, vehicle: Entity, ped: Option<Entity>);
    /// The button of one of the game's actions went down.
    fn pressed(&mut self, action: u32) -> bool;
    /// `START_PLAYER_TELEPORT` of the local player.
    fn player_teleport(&mut self, pos: [f32; 3], heading: f32);
    /// Max wanted level 0 and the current level cleared.
    fn no_wanted(&mut self, player_ped: Entity);
    /// The police may come after the player, as in the game.
    fn allow_wanted(&mut self);
    /// The police are after them, with this many stars at least.
    fn raise_wanted(&mut self, _ped: Entity, _stars: u8) {}
    fn facts(&mut self, player_ped: Entity) -> Facts;
    /// The game's own places with a service, those known so far.
    fn spots(&mut self) -> Vec<Spot>;
    /// The cash machines of the map around a place.
    fn machines(&mut self, around: [f32; 3]) -> Vec<[f32; 3]>;
    /// What the game says of the place `name`, or of its own one nearest to `at` (`name` 0).
    fn place_facts(&mut self, name: u32, at: [f32; 3]) -> PlaceFacts;
    /// The program of its own the place has, chosen in the same way.
    fn program(&mut self, _name: u32, _at: [f32; 3]) -> Option<Program> {
        None
    }
    /// Starts one, as the game's own scripts do; the game's number for how it went.
    fn start_program(&mut self, _is: [u64; 2]) -> Option<i32> {
        None
    }
    /// The weapon in hand, if any.
    fn held_weapon(&mut self, ped: Entity) -> Option<u32>;
    fn has_weapon(&mut self, ped: Entity, weapon: u32) -> bool;
    /// Asks the game to give a weapon, with rounds or (0) as one that takes none.
    fn give_weapon(&mut self, ped: Entity, weapon: u32, rounds: u32);
    /// Puts a weapon the ped has in its hand, at once.
    fn hold_weapon(&mut self, _ped: Entity, _weapon: u32) {}
    /// What it holds, as a thing of the world.
    fn weapon_thing(&mut self, _ped: Entity) -> Option<Entity> {
        None
    }
    /// The same, out of its hand and nobody's any more.
    fn open_hand(&mut self, _ped: Entity) -> Option<Entity> {
        None
    }
    /// The parts a weapon, as a thing of the world, is made of; `None`: it is not put together.
    fn weapon_parts(&mut self, _weapon: Entity) -> Option<Vec<u32>> {
        None
    }
    /// Puts parts on it; `false`: the game does not.
    fn add_parts(&mut self, _weapon: Entity, _parts: &[u32]) -> bool {
        false
    }
    /// Takes parts off it; likewise.
    fn take_parts(&mut self, _weapon: Entity, _parts: &[u32]) -> bool {
        false
    }
    /// Puts it away and takes it from the ped.
    fn take_weapon(&mut self, _ped: Entity, _weapon: u32) {}
    /// Whether the game has such a weapon.
    fn is_weapon(&mut self, _weapon: u32) -> bool {
        false
    }
    /// The player aims.
    fn aims(&mut self) -> bool {
        false
    }
    /// The rounds the ped has for a weapon of theirs, and the most; `None`: it takes none.
    fn rounds(&mut self, ped: Entity, weapon: u32) -> Option<(i32, i32)>;
    fn raise_rounds(&mut self, ped: Entity, weapon: u32, to: i32);
    /// The thing its rounds are counted as.
    fn ammo_kind(&mut self, _ped: Entity, _weapon: u32) -> Option<u32> {
        None
    }
    /// What the player's inventory holds ([`Pockets`]); `None`: it cannot be read now.
    fn belongings(&mut self) -> Option<Bag> {
        None
    }
    /// Asks for `n` of a counted thing in it, 0 for none; the game does it some frames later.
    fn set_stack(&mut self, _item: u32, _slot: u32, _n: u32) -> bool {
        false
    }
    /// So many of what the game put in its own bag for stolen goods, out of it some frames later.
    fn take_loot(&mut self, _item: u32, _n: i64) -> bool {
        false
    }
    /// That bag itself, off the player.
    fn drop_sacks(&mut self) -> bool {
        false
    }
    /// Health up by `part` of the most the ped may have.
    fn heal(&mut self, ped: Entity, part: f32);
    fn repair(&mut self, vehicle: Entity);
    /// The coarse height of the map, loaded or not.
    fn far_height(&mut self, _x: f32, _y: f32) -> Option<f32> {
        None
    }
    /// The height of the ground under a place, if any is loaded.
    fn ground(&mut self, from: [f32; 3]) -> Option<f32>;
    /// Whether nothing stands between two places; `None`: it cannot be told.
    fn sees(&mut self, _from: [f32; 3], _to: [f32; 3]) -> Option<bool> {
        None
    }
    /// The first thing that stands between two places, people left out: `Some(None)` for nothing,
    /// `None` when it cannot be told.
    fn touch(&mut self, _from: [f32; 3], _to: [f32; 3]) -> Option<Option<Touch>> {
        None
    }
    /// On the frame of a shot.
    fn shooting(&mut self, ped: Entity) -> bool;
    /// A weapon that fires bullets: neither thrown nor swung, no launcher.
    fn is_gun(&mut self, _weapon: u32) -> bool {
        false
    }
    /// In the middle of a blow, a grip or what follows one.
    fn strikes(&mut self, _ped: Entity) -> bool {
        false
    }
    /// The health the entity has and the most it may; `None`: it cannot be read.
    fn health_of(&mut self, _e: Entity) -> Option<(i32, i32)> {
        None
    }
    /// 0: it dies, killed by `by`.
    fn set_health(&mut self, _e: Entity, _health: i32, _by: Option<Entity>) {}
    /// A passive ped the player may fight, and who takes harm from the player alone.
    fn make_fair(&mut self, _ped: Entity) {}
    /// A person of ours whom the player fights and who fights the player, and nothing else;
    /// `accuracy`: in hundredths.
    fn make_guard(&mut self, _ped: Entity, _accuracy: i32) {}
    /// The ped fights another by the game's own means, and whether it is at it.
    fn attack(&mut self, _ped: Entity, _whom: Entity) {}
    fn fighting(&mut self, _ped: Entity) -> bool {
        false
    }
    /// What armour the ped wears still takes.
    fn armour(&mut self, _ped: Entity) -> f32 {
        0.0
    }
    /// Hurt as by someone's weapon, with the game's own reaction; the game never kills so.
    fn hurt(&mut self, _ped: Entity, _damage: i32, _by: Option<Entity>, _weapon: u32) {}
    /// Whether the game holds that `by` hurt it, and that forgotten. Only asked after it lost
    /// health: the game has nothing to read before.
    fn hurt_by(&mut self, _e: Entity, _by: Entity) -> bool {
        false
    }
    fn forget_hurt(&mut self, _e: Entity) {}
    /// The copies' group cannot hurt the ped, or can again.
    fn shield(&mut self, _ped: Entity, _on: bool) {}
    /// Where the camera is, and which way it looks (radians).
    fn view(&mut self) -> Option<([f32; 3], [f32; 3])> {
        None
    }
    /// Its lens, degrees from top to bottom.
    fn lens(&mut self) -> Option<f32> {
        None
    }
    /// The game's own interface: the minimap, the bars, its words. It never comes back by itself.
    fn hud(&mut self, _on: bool) {}
    /// The weapon `by` holds fires at a place, without damage; false: it cannot be asked.
    fn fire(&mut self, _by: Entity, _to: [f32; 3]) -> bool {
        false
    }
    /// The vehicle the ped uses counts as theirs, not as stolen: the game's stolen-car tracker, which
    /// calls the police, leaves it alone (FasterMP, `owned_cars.rs`).
    fn no_tracker(&mut self, _ped: Entity) {}
    /// A bullet of `by` from one place to another, without damage.
    fn show_shot(&mut self, _by: Entity, _from: [f32; 3], _to: [f32; 3], _weapon: u32) {}
    /// On the ground for so long, and up again.
    fn knock_down(&mut self, _ped: Entity, _ms: u32) {}
    fn get_up(&mut self, _ped: Entity) {}
    /// `None`: it cannot be read.
    fn ways_of(&mut self, ped: Entity) -> Option<Ways>;
    /// `personality`: with that too, on a ped that is not the player's yet.
    fn give_ways(&mut self, ped: Entity, ways: Ways, personality: Option<u32>);
    /// The personality of the player's own ped, which the command for it refuses. Whether it had
    /// another; `None`: it cannot be given here.
    fn keep_personality(&mut self, _ped: Entity, _personality: u32) -> Option<bool> {
        None
    }
    /// The weapon raised at `at`, on the way to `to` at this pace; 0: on the spot.
    fn aim_at(&mut self, _ped: Entity, _to: [f32; 3], _at: [f32; 3], _pace: f32) {}
    /// Keeps the button of the game's own phone from it, for this frame.
    fn no_phone(&mut self);
    /// Once a frame: whether the hands can take nothing where the player is ([`crate::grasp`]).
    fn hands_off(&mut self, now: u64, on: bool);
    /// Keeps what is for one player alone off, for this frame ([`crate::solo`]).
    fn no_solo(&mut self, player_ped: Option<Entity>);
    /// The walks and the moods the ped can take; `None` while they cannot be read.
    fn manners_of(&mut self, ped: Entity) -> (Option<Vec<u32>>, Option<Vec<u32>>);
    /// What the game says the ped has of them.
    fn manner_now(&mut self, ped: Entity) -> Now;
    /// Asks for the animations of a way of walking; whether they are there.
    fn walk_loaded(&mut self, ped: Entity, walk: u32) -> bool;
    /// 0: its usual one, as for the mood.
    fn set_walk(&mut self, ped: Entity, walk: u32);
    fn set_mood(&mut self, ped: Entity, mood: u32);
    fn gait(&mut self, ped: Entity) -> Gait;
    fn is_dead(&mut self, e: Entity) -> bool;
    fn model_of(&mut self, e: Entity) -> Option<u64>;
    fn model_valid(&mut self, model: u64) -> bool;
    /// Asks for the model; `true` once it is loaded.
    fn request_model(&mut self, model: u64) -> bool;
    /// Starts a ped in a character's look, its clothes left out ([`crate::faces`]).
    fn cast(&mut self, now: u64, look: &Look, pos: [f32; 3], heading: f32) -> Cast;
    /// Once a frame, whatever goes on.
    fn upkeep(&mut self, now: u64);
    /// Holds the ped in a build ([`crate::shape`]): once a frame, after it was moved.
    fn shape(&mut self, now: u64, ped: Entity, figure: &[i8; FIGURES]);
    /// Puts a look together from pieces and their states: its handle and what a creation takes it
    /// by; or the pieces no loaded catalogue has (none: the game would not).
    fn make_look(&mut self, pieces: &[(u32, u32)]) -> Result<(u32, [u32; 3]), Vec<u32>>;
    fn release_look(&mut self, handle: u32);
    /// Starts the creation of a ped, which takes the game some frames: a ticket for
    /// [`Game::poll_ped`], or `None` if the game refused (or creation is unavailable).
    fn start_ped(&mut self, model: u64, look: As, pos: [f32; 3], heading: f32) -> Option<u32>;
    /// Asked once a frame until it is not `Waiting`.
    fn poll_ped(&mut self, ticket: u32) -> PedTask;
    /// Control moves to `ped`, some frames later.
    fn change_player_ped(&mut self, ped: Entity);
    /// A body of ours: visible (new peds are not) and a mission entity (the game leaves it).
    fn show_body(&mut self, ped: Entity);
    /// Hidden: invisible, no collision, frozen, invincible, without reactions; or all that undone.
    fn hide_body(&mut self, ped: Entity, hide: bool);
    /// Nothing hurts it and its health is full; or it can be hurt again.
    fn spare(&mut self, _ped: Entity, _on: bool) {}
    /// Seen or not, and nothing else.
    fn show(&mut self, _ped: Entity, _on: bool) {}
    /// For this frame the player's body neither walks, jumps, strikes nor drives.
    fn keep_still(&mut self) {}
    /// The point the player put on the map; its height is not known.
    fn waypoint(&mut self) -> Option<[f32; 2]> {
        None
    }
    /// Puts it there, as a click on the map does.
    fn set_waypoint(&mut self, _at: [f32; 2]) {}
    /// The ground there is wanted.
    fn want_ground(&mut self, _at: [f32; 3]) {}
    /// Takes the point off the map.
    fn clear_waypoint(&mut self) {}
    /// For this frame the player neither gets out of what they drive nor fights from it.
    fn keep_aboard(&mut self) {}
    /// The story's own race checkpoint, the last one with its flag; `None`: it cannot be made.
    fn checkpoint(&mut self, _at: [f32; 3], _finish: bool) -> Option<i32> {
        None
    }
    fn remove_checkpoint(&mut self, _marker: i32) {}
    /// Back on its wheels where it is.
    fn upright(&mut self, _vehicle: Entity) {}
    /// What hangs behind a truck.
    fn trailer_of(&mut self, _truck: Entity) -> Option<Entity> {
        None
    }
    /// Hooks a trailer behind a truck that has none, when its hitch is no further than `reach`.
    fn hitch(&mut self, _truck: Entity, _trailer: Entity, _reach: f32) {}
    fn unhitch(&mut self, _truck: Entity) {}
    /// Invincible, no ragdoll, no reactions, a mission entity, visible.
    fn make_passive(&mut self, ped: Entity);
    fn delete_ped(&mut self, ped: Entity);
    /// A copy is one of the game's own people from now on: drives on (`drives`: the vehicle, m/s),
    /// sits on or walks on.
    fn make_real(&mut self, ped: Entity, seated: bool, drives: Option<(Entity, f32)>);
    /// The ped's skeleton ([`crate::pose::title`]).
    fn skeleton(&mut self, _ped: Entity) -> Option<usize> {
        None
    }
    /// Puts a ped a little further without stopping what it does; false: it cannot be.
    fn nudge(&mut self, _ped: Entity, _to: [f32; 3]) -> bool {
        false
    }
    /// What the ped is drawn with; `None` while that cannot be read ([`Clothes`], as the five
    /// after it).
    fn drawn(&mut self, ped: Entity) -> Option<Vec<Drawn>>;
    fn put_on(&mut self, ped: Entity, item: u32, state: u32) -> bool;
    fn take_off(&mut self, ped: Entity, categories: &[u32], clothes: bool) -> bool;
    /// Takes one piece off, whatever its category.
    fn take_piece_off(&mut self, ped: Entity, item: u32);
    /// Makes the look the ped wears again as a whole ([`Clothes::build`]); false: it will not be.
    fn build_look(&mut self, ped: Entity) -> bool;
    /// The looks the ped's model has, and the one it was made in.
    fn looks_of(&mut self, ped: Entity) -> Vec<u32>;
    fn look_of(&mut self, ped: Entity) -> Option<u32>;
    /// The colours a piece comes in.
    fn colours_of(&mut self, item: u32) -> Vec<u32>;
    /// What the player has, in hand and in the bank ([`Wallet`]); `None` while it cannot be read.
    fn money(&mut self) -> Option<i64>;
    /// Gives the player money, or takes it; the game books it some frames later.
    fn change_money(&mut self, by: i64);
    /// The amounts on the screen brought up to date.
    fn show_money(&mut self);
    /// The script camera held where the shot says, or the game's own back.
    fn film(&mut self, shot: Option<Shot>);
    /// The character menu shown with what the tick knows (`None`: closed): what it wants.
    fn menu(&mut self, feed: Option<menu::Feed>) -> menu::Wish;
    /// The running script threads: (thread id, name hash).
    fn running_scripts(&mut self) -> Vec<(u32, u32)>;
    fn hash_of_thread(&mut self, thread: u32) -> u32;
    /// Tells a script to end; it cleans up and goes some frames later.
    fn request_exit(&mut self, thread: u32);
    /// The gate on script starts closed or open ([`crate::gate`]).
    fn refuse_scripts(&mut self, on: bool);
    /// The game's own pause kept from stopping the world, or not ([`crate::gate`]).
    fn hold_pause(&mut self, on: bool);
    fn map_available(&mut self) -> bool;
    fn map_open(&mut self) -> bool;
    /// Tells the overlay whether the map key is ours and the map shows; whether it was pressed.
    fn map_key(&mut self, ready: bool, open: bool) -> bool;
    fn launch_map(&mut self) -> bool;
    /// The map's fog lifted and the story's icons hidden, a part each frame.
    fn map_upkeep(&mut self, now: u64);
    /// These players on the map and no others, once a frame.
    fn show_players(&mut self, _now: u64, _seen: &[crate::whereabouts::Seen]) {}
    /// A loading screen: what was known of the world is forgotten.
    fn world_gone(&mut self);
    /// `RENDER_SCRIPT_CAMS(false, false, 0, true, false, 0)`: the game camera back after a story
    /// script was ended mid-cutscene.
    fn script_cams_off(&mut self);

    // What a home is made of ([`crate::house`]).

    /// Asks for a model whether the game says it has it or not; `true` once it is loaded.
    fn load_model(&mut self, _model: u64) -> bool {
        false
    }
    /// It is no longer asked for: the game may let it go once nothing uses it.
    fn free_model(&mut self, _model: u64) {}
    /// The lowest and highest corner of a model from its origin; `None`: not known.
    fn model_size(&mut self, _model: u64) -> Option<([f32; 3], [f32; 3])> {
        None
    }
    /// The doors of the world within this many metres; `None`: they cannot be told.
    fn map_doors(&mut self, _here: [f32; 3], _reach: f32) -> Option<Vec<MapDoor>> {
        None
    }
    /// The interiors of the game's own map; `None`: they cannot be told.
    fn interiors(&mut self) -> Option<Vec<crate::house::Interior>> {
        None
    }
    /// What is in one of them, once it is loaded.
    fn interior(&mut self, _of: &crate::house::Interior) -> Option<crate::house::Inside> {
        None
    }
    /// One of them locked, or opened; `None`: as the game has it.
    fn set_map_door(&mut self, _door: u64, _locked: Option<bool>) {}
    /// Starts the creation of an object: a ticket for [`Game::poll_ped`].
    fn start_object(&mut self, _model: u64, _pos: [f32; 3]) -> Option<u32> {
        None
    }
    /// Its origin exactly there, turned to the left by degrees, held still.
    fn place_object(&mut self, _object: Entity, _pos: [f32; 3], _turn: f32, _solid: bool) {}
    /// Seen or not, for one already in its place.
    fn show_object(&mut self, _object: Entity, _seen: bool) {}
    /// In its finest shape however far it is.
    fn show_from_afar(&mut self, _object: Entity) {}
    /// Drawn in the room of the game's interior that `by` is in, when the game has it in none.
    fn same_room(&mut self, _e: Entity, _by: Entity) {}
    /// Whether the game has it seen, and in which of its interiors: for the log.
    fn about_object(&mut self, _object: Entity) -> String {
        String::new()
    }
    /// Its origin there and turned so (pitch, roll and yaw, radians), held still.
    fn pose_object(&mut self, _object: Entity, _pos: [f32; 3], _rot: [f32; 3]) {}
    /// Elsewhere for this frame, held as it is: [`Game::place_object`] once it is where it stays.
    fn move_object(&mut self, _object: Entity, _pos: [f32; 3]) {}
    /// From 0, nothing of it, to 255.
    fn fade_object(&mut self, _object: Entity, _alpha: u8) {}
    fn delete_object(&mut self, _object: Entity) {}
    /// A light for this frame.
    fn light(&mut self, _pos: [f32; 3], _colour: [u8; 3], _reach: f32, _power: f32) {}
    /// The hour and the minute of this player's game.
    fn clock(&mut self) -> Option<(i32, i32)> {
        None
    }
    fn set_clock(&mut self, _hour: i32, _minute: i32) {}
    /// The same to the second of the day.
    fn set_day_second(&mut self, _second: u32) {}
    /// This weather and no other, at once.
    fn set_weather(&mut self, _weather: u32) {}
    /// Part of the way from one weather to another; `false`: the game does not do it.
    fn mix_weather(&mut self, _from: u32, _to: u32, _part: f32) -> bool {
        false
    }
    /// The two weathers it is between, by the game's own names.
    fn weather(&mut self) -> Option<(u32, u32)> {
        None
    }
    /// The clock stands still, or goes on.
    fn hold_clock(&mut self, _on: bool) {}
    /// As in a room of the game's without windows: no sun, no moon, no wind, and a clear sky that
    /// stays; or all of it as the game has it again.
    fn indoors(&mut self, _on: bool) {}

    // What a body does at furniture.
    /// Starts one of the game's scenarios, until another task: at a place and a heading (radians),
    /// or where the ped is. `enters`: with the way into it, at a place the game's own way there.
    fn scenario(&mut self, _ped: Entity, _hash: u32, _at: Option<([f32; 3], f32)>, _enters: bool) {}
    fn in_scenario(&mut self, _ped: Entity, _hash: u32) -> bool {
        false
    }
    /// Plays a clip of the game's again and again; false until its dictionary is there.
    fn play_clip(&mut self, _ped: Entity, _dict: &str, _clip: &str) -> bool {
        false
    }
    /// Ends what it does, the way it ends by itself.
    fn end_scenario(&mut self, _ped: Entity) {}
    /// Its middle there, whatever it does going on.
    fn hold_at(&mut self, ped: Entity, pos: [f32; 3]) {
        self.set_coords_no_offset(ped, pos);
    }
    /// Whether things stop it.
    fn solid(&mut self, _ped: Entity, _on: bool) {}
    /// Where a bone is, by its tag; `None`: the ped does not have it.
    fn bone(&mut self, _ped: Entity, _tag: u16) -> Option<[f32; 3]> {
        None
    }
    fn is_male(&mut self, _ped: Entity) -> bool {
        true
    }
    /// Wet through, or dry.
    fn wet(&mut self, _ped: Entity, _on: bool) {}
    /// Takes blood and earth off its skin and its clothes.
    fn wash(&mut self, _ped: Entity) {}
}

/// What a ped is made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum As {
    /// Whichever of its model's looks the game takes.
    Any,
    /// One of its model's.
    Look(u32),
    /// One put together ([`Game::make_look`]).
    Made([u32; 3]),
}

/// The look a ped creation takes for "whichever".
const ANY_LOOK: [u32; 3] = [0, 0, 0xFF0F_0403];

/// Where a script camera is and looks, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub pos: [f32; 3],
    pub pitch: f32,
    pub yaw: f32,
    /// The lens, degrees from top to bottom; `None`: [`crate::stage::FOV`]. It stays while one shot follows another.
    pub fov: Option<f32>,
}

/// The host's script camera (it knows those commands' addresses): held at a shot, or off.
pub type Camera = Box<dyn FnMut(Option<Shot>) + Send>;

/// [`Game`] over the title's bound script commands.
pub struct GameNatives {
    n: larp_weather::game::Natives,
    title: Title,
    clothes: Clothes,
    wallet: Wallet,
    pockets: Pockets,
    tailor: Tailor,
    shapes: Shapes,
    manners: Manners,
    solo: Solo,
    grasp: crate::grasp::Grasp,
    crowd: Crowd,
    faces: Faces,
    bodies: Bodies,
    pedals: Pedals,
    /// The copies nothing here breaks ([`crate::shield`]).
    whole: HashSet<Entity>,
    /// Commands that are not bound, logged once each.
    warned: HashMap<u64, ()>,
    camera: Option<Camera>,
    /// The last clips asked for: the game may read them after the call.
    clips: std::collections::VecDeque<Box<Clip>>,
}

/// What `PLAY_ENTITY_SCRIPTED_ANIM` reads, as FasterMP found it (`mods/sixm/src/anim.rs`).
#[repr(C, align(16))]
struct Clip([u32; 128]);

impl Clip {
    fn new(dict: u32, clip: u32) -> Box<Clip> {
        let one = 1.0f32.to_bits();
        let mut c = Box::new(Clip([0; 128]));
        (c.0[2], c.0[3]) = (dict, clip);
        // Its speed, then two shares of the body; how long: always; again at its end.
        (c.0[5], c.0[6], c.0[7], c.0[10], c.0[14]) = (one, one, one, u32::MAX, 0x4001);
        c
    }
}

impl GameNatives {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        n: larp_weather::game::Natives,
        title: Title,
        clothes: Clothes,
        wallet: Wallet,
        pockets: Pockets,
        tailor: Tailor,
        shapes: Shapes,
        manners: Manners,
        solo: Solo,
        crowd: Crowd,
        bodies: Bodies,
        camera: Option<Camera>,
    ) -> Self {
        let (pedals, grasp) = (Pedals::at(title.base()), crate::grasp::Grasp::at(title.base()));
        GameNatives { n, pedals, grasp, whole: HashSet::new(), title, clothes, wallet, pockets, tailor, shapes, manners, solo, crowd, faces: Faces::default(), bodies, warned: HashMap::new(), camera, clips: Default::default() }
    }

    pub fn faults_spent(&self) -> bool {
        self.n.faults.spent()
    }

    pub fn has(&self, i: &Id) -> bool {
        self.n.has(i.hash)
    }

    /// The two weathers it is between and how far from the one to the other, by the names the game
    /// has for them itself.
    fn weather_state(&mut self) -> Option<(u32, u32, f32)> {
        let mut cells = [0u64; 3];
        let to = cells.as_mut_ptr() as u64;
        self.call(&id::GET_CURR_WEATHER_STATE, &[to, to + 8, to + 16])?;
        // SAFETY: the game wrote them during the call, through the addresses it was given.
        let [a, b, part] = unsafe { std::ptr::read_volatile(&cells) }.map(|c| c as u32);
        let part = f32::from_bits(part);
        (a != 0 && b != 0 && (0.0..=1.0).contains(&part)).then_some((a, b, part))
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

    /// The first of what `hides` names on a line; what one walks through is passed.
    fn line(&mut self, from: [f32; 3], to: [f32; 3], hides: u64) -> Option<Option<Touch>> {
        const PASSES: u64 = 4;
        #[repr(C, align(16))]
        struct Cells([[u64; 2]; 4]);
        let (a, b) = (vector_cells(from), vector_cells(to));
        let probe = self.call(&id::SIGHT_TEST, &[a[0], a[1], b[0], b[1], hides, 0, 0, PASSES])?[0] as i32;
        if probe <= 0 {
            return None;
        }
        let mut out = Cells([[0; 2]; 4]);
        let at = out.0.as_mut_ptr();
        let cells: [u64; 4] = std::array::from_fn(|i| at.wrapping_add(i) as u64);
        let state = self.call(&id::SIGHT_RESULT, &[probe as u64, cells[0], cells[1], cells[2], cells[3], 0])?[0] as i32;
        // SAFETY: written by the command just called, through the address it was given.
        let [hit, end, _, entity] = unsafe { std::ptr::read_volatile(at.cast::<[[u64; 2]; 4]>()) };
        if state != 2 {
            return None;
        }
        let at = [end[0] as u32, (end[0] >> 32) as u32, end[1] as u32].map(f32::from_bits);
        Some((hit[0] & 0xFF != 0).then_some(Touch { at, entity }))
    }

    /// A copy of someone's vehicle is kept whole, or is like any other again.
    fn keep_whole(&mut self, v: Entity, on: bool) {
        if if on { self.whole.insert(v) } else { self.whole.remove(&v) } {
            for (order, rest) in crate::shield::orders(on) {
                let _ = self.call(order, &e2(v, &rest));
            }
        }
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

    fn game_timer(&mut self) -> Option<u32> {
        self.call(&id::GET_GAME_TIMER, &[]).map(|r| r[0] as u32)
    }

    fn unpause(&mut self) {
        let _ = self.call(&id::SET_GAME_PAUSED, &[0]);
    }

    fn clear_tasks(&mut self, ped: Entity) {
        let _ = self.call(&id::CLEAR_PED_TASKS_IMMEDIATELY, &e2(ped, &[0, 0]));
    }

    fn freeze(&mut self, ped: Entity, on: bool) {
        let _ = self.call(&id::FREEZE_ENTITY_POSITION, &e2(ped, &[on as u64]));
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

    fn velocity(&mut self, e: Entity) -> Option<[f32; 3]> {
        const WHOLE: u64 = u32::MAX as u64;
        let v = vector_from(&self.call(&id::GET_ENTITY_VELOCITY, &e2(e, &[WHOLE]))?);
        v.iter().all(|c| c.is_finite()).then_some(v)
    }

    fn rotation(&mut self, e: Entity) -> Option<[f32; 3]> {
        let v = vector_from(&self.call(&id::GET_ENTITY_ROTATION, &e2(e, &[2]))?);
        v.iter().all(|c| c.is_finite()).then_some(v)
    }

    fn set_rotation(&mut self, e: Entity, rot: [f32; 3]) {
        let v = vector_cells(rot);
        let _ = self.call(&id::SET_ENTITY_ROTATION, &e2(e, &[v[0], v[1], 2, 1]));
    }

    fn go_to(&mut self, ped: Entity, go: &Go) {
        // As the game reads it (VI:MP, `goStraightCells`): the place, the pace at +0x10, the time
        // allowed in ms (-1: any), a flag, the last stretch's slide, and the heading at the end.
        const ANY_HEADING: f32 = 40_000.0;
        let v = vector_cells(go.to);
        let pace = f32_cell(go.blend) | u64::from(u32::MAX) << 32;
        let end = f32_cell(go.heading.unwrap_or(ANY_HEADING));
        let _ = self.call(&id::TASK_GO_STRAIGHT_TO_COORD, &e2(ped, &[v[0], v[1], pace, 0, end, 0, 0, 0, 0, 0]));
    }

    fn hold_pace(&mut self, ped: Entity, blend: f32) {
        let _ = self.call(&id::SET_PED_MAX_MOVE_BLEND_RATIO, &e2(ped, &[f32_cell(3.0)]));
        let _ = self.call(&id::SET_PED_DESIRED_MOVE_BLEND_RATIO, &e2(ped, &[f32_cell(blend)]));
    }

    fn jump(&mut self, ped: Entity) {
        let _ = self.call(&id::TASK_JUMP, &e2(ped, &[0]));
    }

    fn start_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<u32> {
        let Some(token) = self.title.token_of(VEHICLE_TASK_TYPE) else {
            tracing::debug!("online: no create-vehicle task type in the calling script's program");
            return None;
        };
        // The block the game's own scripts give (VI:MP, `spawnVehicle`).
        let v = vector_cells(pos);
        let cells =
            [model, 0, 0, 0xFFFF_FFFF_0000_0000, v[0], v[1], f32_cell(heading), 0x1_0100, 0, 0, 0xBF80_0000_0000_0000, 0, 0, token];
        let r = self.call(&id::CREATE_VEHICLE, &cells)?;
        self.title.hold_task(r[0])
    }

    fn keep_vehicle(&mut self, vehicle: Entity, copy: bool) {
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(vehicle, &[1, 1]));
        let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(vehicle, &[copy as u64]));
        self.keep_whole(vehicle, copy);
        if !copy {
            self.pedals.release(vehicle);
        }
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(vehicle, &[1]));
    }

    fn hide_vehicle(&mut self, vehicle: Entity, hide: bool) {
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(vehicle, &[!hide as u64]));
        let _ = self.call(&id::SET_ENTITY_COLLISION, &e2(vehicle, &[!hide as u64, !hide as u64, 0]));
        self.freeze(vehicle, hide);
    }

    fn streets(&mut self, around: [f32; 3], radius: f32) -> Option<Vec<Near>> {
        self.crowd.near(around, radius)
    }

    fn is_aircraft(&mut self, model: u64) -> bool {
        [id::IS_THIS_MODEL_A_HELI, id::IS_THIS_MODEL_A_PLANE].iter().any(|i| self.bool(i, &[model]) == Some(true))
    }

    fn cinema(&mut self) -> bool {
        self.bool(&id::IS_CINEMATIC_CAM_RENDERING, &[]) == Some(true)
    }

    fn empty_streets(&mut self, around: [f32; 3], radius: f32, keep: &[Entity]) {
        let GameNatives { n, crowd, .. } = self;
        // SAFETY: as in `map_upkeep`.
        crowd.clear(around, radius, keep, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn fill_streets(&mut self, share: f32) {
        let GameNatives { n, crowd, .. } = self;
        // SAFETY: as in `map_upkeep`.
        crowd.populate(share, share, 0.0, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn preset(&mut self, vehicle: Entity) -> Option<u32> {
        self.crowd.preset(vehicle)
    }

    fn paint(&mut self, vehicle: Entity) -> Option<[u32; 2]> {
        self.crowd.paint(vehicle)
    }

    fn apply_paint(&mut self, vehicle: Entity, paint: [u32; 2]) -> bool {
        let GameNatives { n, crowd, .. } = self;
        // SAFETY: as in `map_upkeep`.
        crowd.apply_paint(vehicle, paint, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None })
    }

    fn apply_preset(&mut self, vehicle: Entity, preset: u32) -> bool {
        let GameNatives { n, crowd, .. } = self;
        // SAFETY: as in `map_upkeep`.
        crowd.apply_preset(vehicle, preset, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None })
    }

    fn kill(&mut self, ped: Entity) {
        let _ = self.call(&id::SET_PED_CAN_RAGDOLL, &e2(ped, &[1]));
        let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(ped, &[0]));
        let _ = self.call(&id::SET_ENTITY_HEALTH, &e2(ped, &[0; 5]));
    }

    fn delete_vehicle(&mut self, vehicle: Entity) {
        self.whole.remove(&vehicle);
        self.pedals.forget(vehicle);
        if !self.entity_exists(vehicle) {
            return;
        }
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(vehicle, &[1, 1]));
        let mut handle = vehicle;
        let _ = self.call(&id::DELETE_VEHICLE, &[handle.as_mut_ptr() as u64]);
    }

    fn let_go(&mut self, e: Entity) {
        self.keep_whole(e, false);
        self.pedals.release(e);
        let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(e, &[0]));
        let mut handle = e;
        let _ = self.call(&id::SET_ENTITY_AS_NO_LONGER_NEEDED, &[handle.as_mut_ptr() as u64]);
    }

    fn engine_on(&mut self, vehicle: Entity) {
        let _ = self.call(&id::SET_VEHICLE_ENGINE_ON, &e2(vehicle, &[1, 1, 0]));
    }

    fn engine_waits(&mut self, v: Entity) -> Option<bool> {
        let runs = self.bool(&id::GET_IS_VEHICLE_ENGINE_RUNNING, &v)?;
        let health = self.call(&id::GET_VEHICLE_ENGINE_HEALTH, &v).map(|r| f32::from_bits(r[0] as u32))?;
        Some(!runs && health > 0.0)
    }

    fn door_lock(&mut self, v: Entity) -> Option<i32> {
        self.call(&id::GET_VEHICLE_DOOR_LOCK_STATUS, &v).map(|r| r[0] as i32)
    }

    fn set_door_lock(&mut self, v: Entity, lock: i32) {
        // It may be gone since it was unlocked.
        if self.entity_exists(v) {
            let _ = self.call(&id::SET_VEHICLE_DOORS_LOCKED, &e2(v, &[lock as u32 as u64]));
        }
    }

    fn needs_key(&mut self, v: Entity) -> Option<bool> {
        self.bool(&id::VEHICLE_IS_KEY_LOCKED, &v)
    }

    fn free_key(&mut self, v: Entity) {
        for bit in [&id::SET_VEHICLE_NEEDS_KEYS, &id::SET_VEHICLE_NEVER_UNLOCKS] {
            let _ = self.call(bit, &e2(v, &[0]));
        }
    }

    fn condition(&mut self, v: Entity, open: u8, me: Option<Entity>) -> Option<Condition> {
        use seventh_proto::condition::*;
        /// The lights by the hash of their name.
        const LIGHTS: [(u64, u16); 5] = [
            (0xC6A2_C4F2, C_LIGHTS),
            (0xE3A0_BAC9, C_HIGH_BEAMS),
            (0xE91D_4563, C_LEFT),
            (0xF9C8_D7FC, C_RIGHT),
            (0x4549_7C0D, C_LEFT | C_RIGHT),
        ];
        // Of an open door, and of one that shuts.
        const AJAR: (f32, f32) = (0.3, 0.1);
        let f = |r: [u64; 4]| f32::from_bits(r[0] as u32);
        let mut c = Condition { body: health(self.call(&id::GET_VEHICLE_BODY_HEALTH, &v).map(f)?), ..Condition::default() };
        c.engine = self.call(&id::GET_VEHICLE_ENGINE_HEALTH, &v).map_or(WHOLE, |r| health(f(r)));
        for i in 0..PARTS {
            let (bit, part) = (1u8 << i, i as u64);
            let at = self.call(&id::GET_VEHICLE_DOOR_ANGLE_RATIO, &e2(v, &[part])).map_or(0.0, f);
            c.open |= bit * (at > if open & bit != 0 { AJAR.1 } else { AJAR.0 }) as u8;
            c.doors_off |= bit * self.bool(&id::IS_VEHICLE_DOOR_BROKEN, &e2(v, &[part])).unwrap_or(false) as u8;
            c.tyres |= bit * self.bool(&id::IS_VEHICLE_TYRE_BURST, &e2(v, &[part, 0])).unwrap_or(false) as u8;
            c.windows |= bit * !self.bool(&id::IS_VEHICLE_WINDOW_INTACT, &e2(v, &[part])).unwrap_or(true) as u8;
        }
        for (light, flag) in LIGHTS {
            if self.bool(&id::GET_LIGHTS_STATE, &e2(v, &[light])).unwrap_or(false) {
                c.flags |= flag;
            }
        }
        for (what, flag) in [
            (&id::IS_VEHICLE_SIREN_ON, C_SIREN),
            (&id::GET_IS_VEHICLE_ENGINE_RUNNING, C_ENGINE),
            (&id::IS_ENTITY_ON_FIRE, C_FIRE),
        ] {
            if self.bool(what, &v).unwrap_or(false) {
                c.flags |= flag;
            }
        }
        if c.is(C_SIREN) && self.bool(&id::IS_VEHICLE_SIREN_AUDIO_ON, &v).unwrap_or(false) {
            c.flags |= C_SIREN_HEARD;
        }
        if self.is_dead(v) {
            c.flags |= C_WRECK;
        }
        if matches!(self.call(&id::GET_CONVERTIBLE_ROOF_STATE, &v), Some([1 | 2, ..])) {
            c.flags |= C_ROOF_DOWN;
        }
        if let Some(me) = me {
            if self.bool(&id::IS_PED_PRESSING_HORN, &me).unwrap_or(false) {
                c.flags |= C_HORN;
            }
            let dirt = self.call(&id::GET_VEHICLE_DIRT_LEVEL, &v).map_or(0.0, f);
            c.dirt = (dirt.clamp(0.0, 1.0) * DIRT_STEPS as f32).round() as u8;
        }
        Some(c)
    }

    fn change(&mut self, v: Entity, what: Change) {
        use seventh_proto::condition::*;
        /// Long enough for any, and it ends by itself should the word to stop not come.
        const HORN_MS: u64 = 20_000;
        let part = |i: u8, rest: &[u64]| e2(v, &[&[i as u64], rest].concat());
        let steps = |x: u8, of: u8| f32_cell(x as f32 / of as f32);
        // The game breaks nothing on what cannot be hurt, and a copy cannot.
        let frail = matches!(what, Change::Tyre(_) | Change::Window { glass: true, .. } | Change::Blow { .. });
        // Nor off one that cannot break or burn.
        let shielded = frail || matches!(what, Change::DoorOff { .. } | Change::Fire(true));
        if shielded {
            self.keep_whole(v, false);
        }
        if frail {
            let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(v, &[0]));
        }
        let _ = match what {
            Change::Repair => self.call(&id::SET_VEHICLE_FIXED, &v),
            Change::Body(h) => self.call(&id::SET_VEHICLE_BODY_HEALTH, &e2(v, &[steps(h, WHOLE)])),
            Change::EngineHealth(h) => self.call(&id::SET_VEHICLE_ENGINE_HEALTH, &e2(v, &[steps(h, WHOLE)])),
            Change::DoorOff { door, fall } => self.call(&id::SET_VEHICLE_DOOR_BROKEN, &part(door, &[!fall as u64])),
            Change::Door { door, open: true } => self.call(&id::SET_VEHICLE_DOOR_OPEN, &part(door, &[0, 0])),
            Change::Door { door, open: false } => self.call(&id::SET_VEHICLE_DOOR_SHUT, &part(door, &[0])),
            Change::Tyre(i) => self.call(&id::SET_VEHICLE_TYRE_BURST, &part(i, &[0, f32_cell(1000.0)])),
            Change::Window { window, glass: true } => self.call(&id::SMASH_VEHICLE_WINDOW, &part(window, &[])),
            Change::Window { window, glass: false } => self.call(&id::REMOVE_VEHICLE_WINDOW, &part(window, &[])),
            Change::Lights(on) => self.call(&id::SET_VEHICLE_LIGHTS, &e2(v, &[1 + on as u64])),
            Change::HighBeams(on) => self.call(&id::SET_VEHICLE_FULLBEAM, &e2(v, &[on as u64])),
            Change::Indicators(which) => {
                let both = which == C_LEFT | C_RIGHT;
                let _ = self.call(&id::SET_VEHICLE_HAZARD_LIGHTS, &e2(v, &[both as u64]));
                if !both {
                    // Turning one on puts the other out: the one that stays on comes last.
                    let left = which == C_LEFT;
                    let _ = self.call(&id::SET_VEHICLE_INDICATOR_LIGHTS, &e2(v, &[!left as u64, 0]));
                    let _ = self.call(&id::SET_VEHICLE_INDICATOR_LIGHTS, &e2(v, &[left as u64, (which != 0) as u64]));
                }
                None
            }
            Change::Siren { on, heard } => {
                let _ = self.call(&id::SET_VEHICLE_HAS_MUTED_SIRENS, &e2(v, &[(on && !heard) as u64]));
                let _ = self.call(&id::SET_SIREN_WITH_NO_DRIVER, &e2(v, &[heard as u64]));
                self.call(&id::SET_EMERGENCY_VEHICLE_SIREN_STATE, &e2(v, &[on as u64, 0, 0]))
            }
            Change::Engine(on) => self.call(&id::SET_VEHICLE_ENGINE_ON, &e2(v, &[on as u64, 1, 0])),
            Change::Roof { down: true, at_once } => self.call(&id::LOWER_CONVERTIBLE_ROOF, &e2(v, &[at_once as u64])),
            Change::Roof { down: false, at_once } => self.call(&id::RAISE_CONVERTIBLE_ROOF, &e2(v, &[at_once as u64])),
            Change::Fire(true) => self.call(&id::START_ENTITY_FIRE, &e2(v, &[f32_cell(1.0), -1i32 as u32 as u64, 0])),
            Change::Fire(false) => self.call(&id::STOP_ENTITY_FIRE, &e2(v, &[0, 0])),
            Change::Blow { quiet } => self.call(&id::EXPLODE_VEHICLE, &e2(v, &[!quiet as u64, quiet as u64, 0, 0])),
            Change::Dirt(d) => self.call(&id::SET_VEHICLE_DIRT_LEVEL, &e2(v, &[steps(d, DIRT_STEPS)])),
            Change::Horn(true) => self.call(&id::PLAY_VEHICLE_HORN_FOR_DURATION, &e2(v, &[HORN_MS])),
            Change::Horn(false) => self.call(&id::STOP_VEHICLE_HORN, &v),
        };
        if frail && !matches!(what, Change::Blow { .. }) {
            let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(v, &[1]));
        }
        // A wreck is let burn; whole again, it is kept so.
        if shielded && !matches!(what, Change::Blow { .. }) || what == Change::Repair {
            self.keep_whole(v, true);
        }
        if what == Change::Repair {
            let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(v, &[1]));
        }
    }

    fn free_lights(&mut self, v: Entity) {
        let _ = self.call(&id::SET_VEHICLE_LIGHTS, &e2(v, &[0]));
        let _ = self.call(&id::SET_SIREN_WITH_NO_DRIVER, &e2(v, &[0]));
        let _ = self.call(&id::SET_VEHICLE_HAS_MUTED_SIRENS, &e2(v, &[0]));
        let _ = self.call(&id::STOP_VEHICLE_HORN, &v);
    }

    fn on_wheels(&mut self, vehicle: Entity) -> bool {
        self.bool(&id::IS_VEHICLE_ON_ALL_WHEELS, &vehicle).unwrap_or(true)
    }

    fn pedals(&mut self, vehicle: Entity) -> Option<Drive> {
        self.pedals.read(vehicle)
    }

    fn press(&mut self, vehicle: Entity, drive: Option<Drive>) {
        self.pedals.press(vehicle, drive);
    }

    fn running(&mut self, vehicle: Entity) -> Option<Running> {
        self.pedals.running(vehicle)
    }

    fn spin(&mut self, vehicle: Entity, turn: f32) -> bool {
        // How it pitches and rolls is its springs', eased: read a frame old, given back whole it grows.
        let Some(own) = self.call(&id::GET_ENTITY_ANGULAR_VELOCITY, &vehicle).map(|r| vector_from(&r)) else { return false };
        let ease = |v: f32| if v.is_finite() { v * 0.8 } else { 0.0 };
        let v = vector_cells([ease(own[0]), ease(own[1]), turn]);
        self.call(&id::SET_ENTITY_ANGULAR_VELOCITY, &e2(vehicle, &v)).is_some()
    }

    fn wake(&mut self, vehicle: Entity, speed: f32) {
        let _ = self.call(&id::SET_VEHICLE_FORWARD_SPEED, &e2(vehicle, &[f32_cell(speed), 0]));
    }

    fn pass_through(&mut self, a: Entity, b: Entity, on: bool) {
        for (a, b) in [(a, b), (b, a)] {
            let _ = self.call(&id::SET_ENTITY_NO_COLLISION_ENTITY, &e2(a, &[b[0], b[1], !on as u64]));
        }
    }

    fn keep_seated(&mut self, ped: Entity, on: bool) {
        let _ = self.call(&id::SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &e2(ped, &[on as u64]));
        let _ = self.call(&id::SET_ENTITY_PROOFS, &e2(ped, &[on as u64 * crate::shield::COLLISION, 0]));
    }

    fn vehicle_of(&mut self, ped: Entity) -> Option<Entity> {
        if !self.bool(&id::IS_PED_IN_ANY_VEHICLE, &e2(ped, &[0, 0, 0])).unwrap_or(false) {
            return None;
        }
        self.call(&id::GET_VEHICLE_PED_IS_USING, &e2(ped, &[0])).and_then(Self::entity_of)
    }

    fn in_seat(&mut self, vehicle: Entity, seat: i32) -> Option<Entity> {
        self.call(&id::GET_PED_IN_VEHICLE_SEAT, &e2(vehicle, &[seat as u32 as u64])).and_then(Self::entity_of)
    }

    fn seats(&mut self, vehicle: Entity) -> i32 {
        self.call(&id::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS, &vehicle).map_or(0, |r| (r[0] as i32).clamp(0, 15))
    }

    fn put_in_seat(&mut self, ped: Entity, vehicle: Entity, seat: i32) {
        let _ = self.call(&id::SET_PED_INTO_VEHICLE, &e2(ped, &[vehicle[0], vehicle[1], seat as u32 as u64]));
        let _ = self.call(&id::SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE, &e2(ped, &[1]));
    }

    fn get_in(&mut self, ped: Entity, vehicle: Entity, seat: i32) {
        const WAIT_MS: u64 = 10_000;
        let rest = [vehicle[0], vehicle[1], WAIT_MS, seat as u32 as u64, f32_cell(2.0), 1];
        let _ = self.call(&id::TASK_ENTER_VEHICLE, &e2(ped, &rest));
    }

    fn get_out(&mut self, ped: Entity) {
        let _ = self.call(&id::TASK_LEAVE_ANY_VEHICLE, &e2(ped, &[0, 0]));
    }

    fn boarding(&mut self, ped: Entity) -> Option<(Option<Entity>, i32)> {
        self.bool(&id::IS_PED_GETTING_INTO_A_VEHICLE, &ped).filter(|b| *b)?;
        let seat = self.call(&id::GET_SEAT_PED_IS_TRYING_TO_ENTER, &ped)?[0] as i32;
        let vehicle = self.call(&id::GET_VEHICLE_PED_IS_ENTERING, &e2(ped, &[0])).and_then(Self::entity_of);
        (-1..=15).contains(&seat).then_some((vehicle, seat))
    }

    fn sitting(&mut self, ped: Entity) -> bool {
        self.bool(&id::IS_PED_SITTING_IN_ANY_VEHICLE, &ped).unwrap_or(true)
    }

    fn pulls(&mut self, ped: Entity, seated: bool) -> bool {
        /// Starts a moment before the driver is off the wheel.
        const TO_THE_WHEEL: u64 = 161;
        self.bool(&id::IS_PED_JACKING, &ped).unwrap_or(false)
            || seated && self.bool(&id::GET_IS_TASK_ACTIVE, &e2(ped, &[TO_THE_WHEEL])).unwrap_or(false)
    }

    fn leave(&mut self, ped: Entity, vehicle: Entity, how: i32) {
        let rest = [vehicle[0], vehicle[1], how as u32 as u64, 0, 0, 0, 0];
        let _ = self.call(&id::TASK_LEAVE_VEHICLE, &e2(ped, &rest));
    }

    fn no_shuffle(&mut self, ped: Entity, on: bool) {
        const NO_SHUFFLE: u64 = 184;
        let _ = self.call(&id::SET_PED_CONFIG_FLAG, &e2(ped, &[NO_SHUFFLE, bool_cell(on)]));
    }

    fn only_driver(&mut self, vehicle: Entity, ped: Option<Entity>) {
        let p = ped.unwrap_or_default();
        let _ = self.call(&id::SET_VEHICLE_EXCLUSIVE_DRIVER, &e2(vehicle, &[p[0], p[1], 0]));
    }

    fn pressed(&mut self, action: u32) -> bool {
        self.bool(&id::IS_CONTROL_JUST_PRESSED, &[0, action as u64]).unwrap_or(false)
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

    fn allow_wanted(&mut self) {
        let _ = self.call(&id::SET_MAX_WANTED_LEVEL, &[6]);
    }

    fn raise_wanted(&mut self, ped: Entity, stars: u8) {
        let _ = self.call(&id::RAISE_PLAYER_WANTED_LEVEL, &e2(ped, &[stars.into()]));
    }

    fn facts(&mut self, ped: Entity) -> Facts {
        let int = |r: Option<[u64; 4]>| r.map(|r| r[0] as i32);
        let stars = int(self.call(&id::GET_PLAYER_WANTED_LEVEL, &ped)).unwrap_or(0).clamp(0, 6) as u8;
        let most = int(self.call(&id::GET_ENTITY_MAX_HEALTH, &ped)).filter(|m| *m > 0);
        let health = int(self.call(&id::GET_ENTITY_HEALTH, &ped));
        let vehicle = self.call(&id::GET_VEHICLE_PED_IS_USING, &e2(ped, &[0])).and_then(Self::entity_of);
        let vehicle = vehicle.and_then(|v| {
            let whole = self.call(&id::GET_VEHICLE_BODY_HEALTH, &v).map(|r| f32::from_bits(r[0] as u32))?;
            whole.is_finite().then_some((v, whole.clamp(0.0, 1.0)))
        });
        let armed = self.held_weapon(ped).is_some();
        let mut aims = || {
            self.bool(&id::IS_PLAYER_FREE_AIMING, &[0]).unwrap_or(false)
                || self.bool(&id::IS_PLAYER_TARGETTING_ANYTHING, &[0]).unwrap_or(false)
        };
        let threat = armed && aims();
        Facts {
            stars,
            health: most.and_then(|m| Some((health? as f32 / m as f32).clamp(0.0, 1.0))),
            vehicle,
            threat,
            inside: self.call(&id::GET_INTERIOR_FROM_ENTITY, &ped).is_some_and(|r| r[0] as u32 != 0),
            arrested: self.bool(&id::IS_PED_BEING_ARRESTED, &ped).unwrap_or(false)
                || self.bool(&id::IS_PED_CUFFED, &ped).unwrap_or(false),
        }
    }

    fn spots(&mut self) -> Vec<Spot> {
        self.title.spots().to_vec()
    }

    fn machines(&mut self, around: [f32; 3]) -> Vec<[f32; 3]> {
        self.title.machines(around)
    }

    fn place_facts(&mut self, name: u32, at: [f32; 3]) -> PlaceFacts {
        const SECOND: u64 = 0x6E96_ADC3;
        let near = self.title.place_near(at);
        let name = if name == 0 { near.map_or(0, |n| n.0.name) } else { name };
        let own = (name != 0).then(|| self.call(&id::PLACE_PROGRAM, &[name as u64])).flatten().map(|r| [r[0], r[1]]);
        let own = own.filter(|p| *p != [0, 0]);
        let own_on = own.and_then(|[a, b]| self.bool(&id::IS_PROGRAM_ON, &[a, b]));
        // One word is written; room for more costs nothing.
        let mut which = [0u64; 4];
        let own_live = own.and_then(|[a, b]| self.bool(&id::IS_PROGRAM_LIVE, &[a, b, which.as_mut_ptr() as u64]));
        const PROGRAM: u64 = 0x0F22_D5C9;
        const SHOPS: u64 = 0x3BCF_3E4C;
        const MACHINES: u64 = 0x1C7A_8485;
        let mut ask = |i: &Id, args: &[u64]| self.call(i, args).map(|r| r[0] as u32);
        let named = name as u64;
        let mut of = |i: &Id, args: &[u64]| if name == 0 { None } else { ask(i, args) };
        let (kind, flags) = (of(&id::GET_PLACE_KIND, &[named]), of(&id::GET_PLACE_FLAGS, &[named]));
        let program = of(&id::GET_PLACE_ATTRIBUTE, &[named, PROGRAM]);
        let on = |r: Option<u32>| r.map(|r| r & 0xFF != 0);
        let second = of(&id::GET_PLACE_ATTRIBUTE, &[named, SECOND]);
        PlaceFacts {
            name,
            category: near.filter(|n| n.0.name == name).map(|n| n.0.category),
            second,
            own: own.is_some(),
            own_on,
            own_live,
            character: ask(&id::GET_PLAYER_CHARACTER, &[0]),
            kind,
            flags,
            program,
            shops_on: on(ask(&id::IS_WORLD_SYSTEM_ON, &[SHOPS])),
            machines_on: on(ask(&id::IS_WORLD_SYSTEM_ON, &[MACHINES])),
        }
    }

    fn program(&mut self, name: u32, at: [f32; 3]) -> Option<Program> {
        let name = if name == 0 { self.title.place_near(at)?.0.name } else { name };
        let is = self.call(&id::PLACE_PROGRAM, &[name as u64]).map(|r| [r[0], r[1]]).filter(|p| *p != [0, 0])?;
        let [a, b] = is;
        // One word of each is written; room for more costs nothing.
        let (mut which, mut why) = ([0u64; 4], [0u64; 4]);
        let on = self.bool(&id::IS_PROGRAM_ON, &[a, b]).unwrap_or(false);
        let live = self.bool(&id::IS_PROGRAM_LIVE, &[a, b, which.as_mut_ptr() as u64]).unwrap_or(false);
        let may = self.bool(&id::CAN_PROGRAM_START, &[a, b, 0, why.as_mut_ptr() as u64]).unwrap_or(false);
        // SAFETY: written by the command just called, through the address it was given.
        let why = unsafe { std::ptr::read_volatile(why.as_ptr()) } as i32;
        let flags = self.call(&id::PROGRAM_FLAGS, &[a, b]).map_or(0, |r| r[0] as u32);
        Some(Program { name, is, on, live, may, why, flags })
    }

    fn start_program(&mut self, [a, b]: [u64; 2]) -> Option<i32> {
        let last = self.bool(&id::STARTS_FOR, &[])?;
        let mut which = [0u64; 4];
        let _ = self.call(&id::SET_PROGRAM_ON, &[a, b, 1]);
        // Nothing for its script: the shops' own asks for what it needs of who starts it.
        self.call(&id::START_PROGRAM, &[a, b, which.as_mut_ptr() as u64, 0, 0, last as u64]).map(|r| r[0] as i32)
    }

    fn held_weapon(&mut self, ped: Entity) -> Option<u32> {
        // One is written; room for more costs nothing.
        let mut weapon = [0u64; 4];
        let at = weapon.as_mut_ptr() as u64;
        let held = self.bool(&id::GET_CURRENT_PED_WEAPON, &e2(ped, &[at, 0, 0])).unwrap_or(false);
        // SAFETY: written by the command just called, through the address it was given.
        let weapon = unsafe { std::ptr::read_volatile(weapon.as_ptr()) } as u32;
        (held && weapon != 0 && weapon != UNARMED).then_some(weapon)
    }

    fn has_weapon(&mut self, ped: Entity, weapon: u32) -> bool {
        self.bool(&id::HAS_PED_GOT_WEAPON, &e2(ped, &[weapon as u64, 0, 0])).unwrap_or(false)
    }

    fn give_weapon(&mut self, ped: Entity, weapon: u32, rounds: u32) {
        // The type of the object the command makes for its result: left 0, the game's own sweep of
        // its scripts' memory faults (FasterMP, `mods/sixm/src/world.rs`).
        const RESULT: u64 = 0x8000_0004;
        let ammo = if rounds == 0 { 0 } else { 1 | (rounds as u64) << 32 };
        let _ = self.call(&id::GIVE_WEAPON_TO_PED, &e2(ped, &[0, 0, weapon as u64, ammo, 0, 0, 0, RESULT]));
    }

    fn hold_weapon(&mut self, ped: Entity, weapon: u32) {
        let _ = self.call(&id::SET_CURRENT_PED_WEAPON, &e2(ped, &[weapon as u64, 1, 0, 0, 0, 0]));
    }

    fn weapon_thing(&mut self, ped: Entity) -> Option<Entity> {
        self.call(&id::GET_CURRENT_PED_WEAPON_ENTITY_INDEX, &e2(ped, &[0])).and_then(Self::entity_of)
    }

    fn open_hand(&mut self, ped: Entity) -> Option<Entity> {
        self.call(&id::GET_WEAPON_OBJECT_FROM_PED, &ped).and_then(Self::entity_of)
    }

    fn weapon_parts(&mut self, weapon: Entity) -> Option<Vec<u32>> {
        let mut list = Parts::of(&[]);
        let mut at = &raw mut *list as u64;
        let ours = at;
        let read = self.bool(&id::GET_WEAPON_PARTS, &e2(weapon, &[&raw mut at as u64])) == Some(true);
        // It makes a list of its own only when ours is too short: that one is the game's.
        let whole = read && unsafe { std::ptr::read_volatile(&raw const at) } == ours;
        // SAFETY: both were written by the command just called, through the addresses it was given.
        whole.then(|| unsafe { std::ptr::read_volatile(&raw const *list) }.read())
    }

    fn add_parts(&mut self, weapon: Entity, parts: &[u32]) -> bool {
        let list = Parts::of(parts);
        self.bool(&id::ADD_WEAPON_PARTS, &e2(weapon, &[&raw const *list as u64])) == Some(true)
    }

    fn take_parts(&mut self, weapon: Entity, parts: &[u32]) -> bool {
        let list = Parts::of(parts);
        self.bool(&id::TAKE_WEAPON_PARTS, &e2(weapon, &[&raw const *list as u64])) == Some(true)
    }

    fn take_weapon(&mut self, ped: Entity, weapon: u32) {
        // Which thing of theirs it is, by the place it is carried at: the hand first.
        let find = |s: &mut Self| {
            (0..CARRIED_AT).find(|&at| {
                let mut is = [0u64; 4];
                let held = s.bool(&id::GET_CURRENT_PED_WEAPON, &e2(ped, &[is.as_mut_ptr() as u64, at, 0]));
                // SAFETY: written by the command just called, through the address it was given.
                held == Some(true) && unsafe { std::ptr::read_volatile(is.as_ptr()) } as u32 == weapon
            })
        };
        let Some(at) = find(self) else { return self.hold_weapon(ped, UNARMED) };
        // Two words are written; room for more costs nothing.
        let mut thing = [0u64; 8];
        let to = thing.as_mut_ptr() as u64;
        let known = self.bool(&id::GET_PED_WEAPON_GUID, &e2(ped, &[to, at, 0])) == Some(true);
        self.hold_weapon(ped, UNARMED);
        if known {
            let _ = self.call(&id::REMOVE_WEAPON_BY_GUID, &e2(ped, &[to, 0]));
        }
    }

    fn is_weapon(&mut self, weapon: u32) -> bool {
        self.call(&id::GET_WEAPONTYPE_GROUP, &[weapon as u64]).is_some_and(|r| r[0] as u32 != 0)
    }

    fn aims(&mut self) -> bool {
        self.bool(&id::IS_PLAYER_FREE_AIMING, &[0]).unwrap_or(false)
    }

    fn rounds(&mut self, ped: Entity, weapon: u32) -> Option<(i32, i32)> {
        let ammo = self.call(&id::GET_PED_AMMO_TYPE, &e2(ped, &[weapon as u64]))?[0] as u32;
        if ammo == 0 {
            return None;
        }
        let has = self.call(&id::GET_PED_AMMO, &e2(ped, &[ammo as u64]))?[0] as i32;
        let mut most = [0u64; 2];
        let at = most.as_mut_ptr() as u64;
        let _ = self.call(&id::GET_MAX_AMMO, &e2(ped, &[at, weapon as u64]));
        // SAFETY: written by the command just called, through the address it was given.
        let most = unsafe { std::ptr::read_volatile(most.as_ptr()) } as i32;
        // The game cuts what it is asked to its own limit.
        (has >= 0).then_some((has, if most > 0 { most } else { 9_999 }))
    }

    fn raise_rounds(&mut self, ped: Entity, weapon: u32, to: i32) {
        let ammo = self.call(&id::GET_PED_AMMO_TYPE, &e2(ped, &[weapon as u64])).map_or(0, |r| r[0] as u32);
        if ammo != 0 {
            let _ = self.call(&id::SET_PED_AMMO, &e2(ped, &[ammo as u64, to as u32 as u64, 0]));
        }
    }

    fn ammo_kind(&mut self, ped: Entity, weapon: u32) -> Option<u32> {
        self.call(&id::GET_PED_AMMO_TYPE, &e2(ped, &[weapon as u64])).map(|r| r[0] as u32).filter(|&a| a != 0)
    }

    fn belongings(&mut self) -> Option<Bag> {
        self.pockets.read()
    }

    fn set_stack(&mut self, item: u32, slot: u32, n: u32) -> bool {
        self.pockets.set(item, slot, n)
    }

    fn take_loot(&mut self, item: u32, n: i64) -> bool {
        self.pockets.take_loot(item, n)
    }

    fn drop_sacks(&mut self) -> bool {
        self.pockets.drop_sacks()
    }

    fn heal(&mut self, ped: Entity, part: f32) {
        let mut int = |i: &Id| self.call(i, &ped).map_or(0, |r| r[0] as i32);
        let (is, most) = (int(&id::GET_ENTITY_HEALTH), int(&id::GET_ENTITY_MAX_HEALTH));
        if is > 0 && most > is {
            let to = is.saturating_add((most as f32 * part).ceil() as i32).min(most);
            let _ = self.call(&id::SET_ENTITY_HEALTH, &e2(ped, &[to as u32 as u64, 0, 0, 0, 0]));
        }
    }

    fn ground(&mut self, from: [f32; 3]) -> Option<f32> {
        #[repr(C, align(16))]
        struct Out([f32; 8]);
        let (mut z, mut normal) = (Out([0.0; 8]), Out([0.0; 8]));
        let v = vector_cells(from);
        let found = self.bool(&id::GET_GROUND_Z, &[v[0], v[1], z.0.as_mut_ptr() as u64, normal.0.as_mut_ptr() as u64]);
        // SAFETY: written by the command just called, through the address it was given.
        let z = unsafe { std::ptr::read_volatile(z.0.as_ptr()) };
        // With nothing loaded there the game may say 0.
        found.filter(|f| *f && z.is_finite() && z.abs() >= 0.1).map(|_| z)
    }

    fn far_height(&mut self, x: f32, y: f32) -> Option<f32> {
        self.call(&id::GET_APPROX_HEIGHT, &[f32_cell(x), f32_cell(y)]).map(|r| f32::from_bits(r[0] as u32))
    }

    fn sees(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<bool> {
        // The map, vehicles, people, objects and glass.
        self.line(from, to, 1 | 2 | 4 | 8 | 16).map(|hit| hit.is_none())
    }

    fn touch(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<Option<Touch>> {
        self.line(from, to, 1 | 16)
    }

    fn repair(&mut self, vehicle: Entity) {
        let _ = self.call(&id::SET_VEHICLE_FIXED, &vehicle);
        let _ = self.call(&id::SET_VEHICLE_DIRT_LEVEL, &e2(vehicle, &[f32_cell(0.0)]));
    }

    fn shooting(&mut self, ped: Entity) -> bool {
        self.bool(&id::IS_PED_SHOOTING, &ped).unwrap_or(false)
    }

    fn is_gun(&mut self, weapon: u32) -> bool {
        // FasterMP's list of the groups that fire bullets; others fired as bullets end the game.
        const GUNS: [u32; 7] = [0x18D5_FA97, 0xBE5B_8969, 0xC6E9_A5C5, 0x451B_04BC, 0x39D5_C192, 0x3343_1399, 0xB7BB_D827];
        self.call(&id::GET_WEAPONTYPE_GROUP, &[weapon as u64]).is_some_and(|r| GUNS.contains(&(r[0] as u32)))
    }

    fn strikes(&mut self, ped: Entity) -> bool {
        self.bool(&id::IS_PED_PERFORMING_MELEE_ACTION, &e2(ped, &[u32::MAX as u64, 0])).unwrap_or(false)
    }

    fn health_of(&mut self, e: Entity) -> Option<(i32, i32)> {
        let health = self.call(&id::GET_ENTITY_HEALTH, &e)?[0] as i32;
        Some((health, self.call(&id::GET_ENTITY_MAX_HEALTH, &e)?[0] as i32))
    }

    fn set_health(&mut self, e: Entity, health: i32, by: Option<Entity>) {
        let by = by.unwrap_or_default();
        let _ = self.call(&id::SET_ENTITY_HEALTH, &e2(e, &[health.max(0) as u64, by[0], by[1], 0, 0]));
    }

    fn make_fair(&mut self, ped: Entity) {
        // Friendly to the player's own, whom the game's aim and blows pass by.
        const COMPANION: u64 = 193;
        let _ = self.call(&id::SET_PED_CONFIG_FLAG, &e2(ped, &[COMPANION, 0]));
        let _ = self.call(&id::SET_PED_RELATIONSHIP_GROUP_HASH, &e2(ped, &[COPIES as u64]));
        let _ = self.call(&id::SET_ENTITY_ONLY_DAMAGED_BY_PLAYER, &e2(ped, &[1]));
        let _ = self.call(&id::SET_ENTITY_CAN_BE_DAMAGED, &e2(ped, &[1]));
        let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(ped, &[0]));
    }

    fn make_guard(&mut self, ped: Entity, accuracy: i32) {
        let _ = self.call(&id::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &e2(ped, &[1]));
        self.make_fair(ped);
        // Not the copies' group: the player takes nothing from that one while another's shots are
        // shown (`shield`).
        let _ = self.call(&id::SET_PED_RELATIONSHIP_GROUP_HASH, &e2(ped, &[crate::atlas::joaat("SECURITY_GUARD") as u64]));
        let _ = self.call(&id::SET_PED_ACCURACY, &e2(ped, &[accuracy.clamp(0, 100) as u64]));
    }

    fn attack(&mut self, ped: Entity, whom: Entity) {
        // As VI:MP calls it on its copies, where it is seen to work.
        let _ = self.call(&id::TASK_COMBAT_PED, &e2(ped, &[whom[0], whom[1], 0, 0, 0, 0]));
    }

    fn fighting(&mut self, ped: Entity) -> bool {
        // Against anyone.
        self.bool(&id::IS_PED_IN_COMBAT, &e2(ped, &[0, 0])).unwrap_or(false)
    }

    fn armour(&mut self, ped: Entity) -> f32 {
        let is = self.call(&id::GET_PED_TOTAL_ARMOUR, &ped).map_or(0.0, |r| f32::from_bits(r[0] as u32));
        if is.is_finite() { is.max(0.0) } else { 0.0 }
    }

    fn hurt(&mut self, ped: Entity, damage: i32, by: Option<Entity>, weapon: u32) {
        let by = by.unwrap_or_default();
        const NO_BONE: u64 = u32::MAX as u64;
        let _ = self.call(&id::APPLY_DAMAGE_TO_PED, &e2(ped, &[damage.max(0) as u64, NO_BONE, by[0], by[1], 0, weapon as u64]));
    }

    fn hurt_by(&mut self, e: Entity, by: Entity) -> bool {
        self.bool(&id::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY, &e2(e, &[by[0], by[1], 1, 1])).unwrap_or(false)
    }

    fn forget_hurt(&mut self, e: Entity) {
        let _ = self.call(&id::CLEAR_ENTITY_LAST_DAMAGE_ENTITY, &e);
    }

    fn shield(&mut self, ped: Entity, on: bool) {
        let _ = self.call(&id::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, &e2(ped, &[bool_cell(!on), COPIES as u64]));
    }

    fn view(&mut self) -> Option<([f32; 3], [f32; 3])> {
        let at = vector_from(&self.call(&id::GET_FINAL_RENDERED_CAM_COORD, &[])?);
        Some((at, vector_from(&self.call(&id::GET_FINAL_RENDERED_CAM_ROT, &[2])?)))
    }

    fn lens(&mut self) -> Option<f32> {
        let fov = self.call(&id::GET_FINAL_RENDERED_CAM_FOV, &[])?;
        Some(f32::from_bits(fov[0] as u32)).filter(|f| (5.0..=130.0).contains(f))
    }

    fn hud(&mut self, on: bool) {
        let _ = self.call(&id::SET_HUD_ENABLED, &[on.into()]);
    }

    fn fire(&mut self, by: Entity, to: [f32; 3]) -> bool {
        // FasterMP fired one shot a call so, its flash and its sound the weapon's own; what follows
        // the place is as there, but for the damage: none, where less than none would be the weapon's.
        let v = vector_cells(to);
        self.call(&id::SHOOT_TRIGGER_AT_COORDS, &e2(by, &[v[0], v[1], 1, f32_cell(1.0), 0, f32_cell(0.0)])).is_some()
    }

    fn no_tracker(&mut self, ped: Entity) {
        // On the way in as well: the game notes a theft then.
        let Some(car) = self.call(&id::GET_VEHICLE_PED_IS_USING, &e2(ped, &[0])).and_then(Self::entity_of) else { return };
        let _ = self.call(&id::SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER, &e2(car, &[1]));
        let _ = self.call(&id::SET_VEHICLE_IS_STOLEN, &e2(car, &[0]));
    }

    fn show_shot(&mut self, by: Entity, from: [f32; 3], to: [f32; 3], weapon: u32) {
        let (a, b) = (vector_cells(from), vector_cells(to));
        let args = [a[0], a[1], b[0], b[1], 0, 1, weapon as u64, by[0], by[1], 1, f32_cell(-1.0), 0];
        let _ = self.call(&id::SHOOT_SINGLE_BULLET_BETWEEN_COORDS, &args);
    }

    fn knock_down(&mut self, ped: Entity, ms: u32) {
        let _ = self.call(&id::TASK_KNOCKED_OUT, &e2(ped, &[ms as u64, 0]));
    }

    fn get_up(&mut self, ped: Entity) {
        let _ = self.call(&id::TASK_KNOCKED_OUT_SET_DURATION, &e2(ped, &[0]));
        let _ = self.call(&id::CLEAR_PED_TASKS, &e2(ped, &[0, 0]));
    }

    fn ways_of(&mut self, ped: Entity) -> Option<Ways> {
        let interaction = self.call(&id::GET_PED_INTERACTION_PERSONALITY, &ped)?[0] as u32;
        let brawl = self.call(&id::GET_PED_BRAWLING_STYLE, &ped).map_or(0, |r| r[0] as u32);
        Some(Ways { interaction, brawl })
    }

    fn give_ways(&mut self, ped: Entity, ways: Ways, personality: Option<u32>) {
        if let Some(p) = personality {
            let _ = self.call(&id::SET_PED_PERSONALITY, &e2(ped, &[p as u64]));
        }
        let _ = self.call(&id::SET_PED_BRAWLING_STYLE, &e2(ped, &[ways.brawl as u64]));
        let _ = self.call(&id::SET_PED_INTERACTION_PERSONALITY, &e2(ped, &[ways.interaction as u64]));
    }

    fn keep_personality(&mut self, ped: Entity, personality: u32) -> Option<bool> {
        self.bodies.personality(ped, personality)
    }

    fn aim_at(&mut self, ped: Entity, to: [f32; 3], at: [f32; 3], pace: f32) {
        // It ends on arriving, which is measured flat, and the weapon drops: who stands is sent
        // above their head.
        let (up, near) = if pace > 0.0 { (0.0, 0.25) } else { (5.0, 0.0) };
        let (to, at) = (vector_cells([to[0], to[1], to[2] + up]), vector_cells(at));
        let args = [to[0], to[1], at[0], at[1], f32_cell(pace.max(1.0)), f32_cell(near), 1, 16, 0, 0, 0];
        let _ = self.call(&id::TASK_GO_TO_COORD_WHILE_AIMING_AT_COORD, &e2(ped, &args));
    }

    fn no_phone(&mut self) {
        let _ = self.call(&id::DISABLE_CONTROL_ACTION, &[0, PHONE_ACTION as u64, 0]);
    }

    fn hands_off(&mut self, now: u64, on: bool) {
        if on {
            let _ = self.call(&id::DISABLE_CONTROL_ACTION, &[0, crate::grasp::BUTTON as u64, 0]);
        }
        self.grasp.step(now, on);
    }

    fn no_solo(&mut self, player_ped: Option<Entity>) {
        let GameNatives { n, solo, .. } = self;
        // SAFETY: as in `call`: a game script thread, the cells of the commands' parameter lists.
        solo.step(player_ped, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn manners_of(&mut self, ped: Entity) -> (Option<Vec<u32>>, Option<Vec<u32>>) {
        (self.manners.walks(ped), self.manners.moods(ped))
    }

    fn manner_now(&mut self, ped: Entity) -> Now {
        self.manners.now(ped)
    }

    fn walk_loaded(&mut self, ped: Entity, walk: u32) -> bool {
        // The game loads a whole set itself; a way is looked for in the set in use.
        if self.manners.is_set(ped, walk) {
            return true;
        }
        self.manners.take_off(ped);
        let args = [walk as u64, ped[0], ped[1]];
        if self.bool(&id::HAS_MOTION_TYPE_ASSET_LOADED, &args).unwrap_or(false) {
            return true;
        }
        let _ = self.call(&id::REQUEST_MOTION_TYPE_ASSET, &args);
        false
    }

    fn set_walk(&mut self, ped: Entity, walk: u32) {
        let set = walk != 0 && self.manners.wear(ped, walk);
        if !set {
            self.manners.take_off(ped);
        }
        let _ = match walk {
            _ if set => self.call(&id::CLEAR_PED_DESIRED_LOCO_MOTION_TYPE, &ped),
            0 => self.call(&id::CLEAR_PED_DESIRED_LOCO_MOTION_TYPE, &ped),
            _ => self.call(&id::SET_PED_DESIRED_LOCO_MOTION_TYPE, &e2(ped, &[walk as u64])),
        };
    }

    fn set_mood(&mut self, ped: Entity, mood: u32) {
        // The game's 33 of 50: over its own passing moods (14, 19), under those of a body on the
        // ground (39). The 10 it was before lost to all of them.
        const PRIORITY: u64 = 4;
        let shown = if mood == 0 { NO_MOOD } else { mood };
        let _ = self.call(&id::SET_PLAYER_FACIAL_MOOD, &e2(ped, &[shown as u64, PRIORITY]));
        if mood == 0 {
            let _ = self.call(&id::CLEAR_PLAYER_FACIAL_MOOD, &ped);
        }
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

    fn is_dead(&mut self, e: Entity) -> bool {
        self.bool(&id::IS_ENTITY_DEAD, &e).unwrap_or(false)
    }

    fn model_of(&mut self, e: Entity) -> Option<u64> {
        self.call(&id::GET_ENTITY_MODEL, &e).map(|r| r[0]).filter(|&m| m != 0)
    }

    fn model_valid(&mut self, model: u64) -> bool {
        model != 0 && self.bool(&id::IS_MODEL_VALID, &[model]).unwrap_or(true)
    }

    fn request_model(&mut self, model: u64) -> bool {
        if !self.model_valid(model) {
            return false;
        }
        let _ = self.call(&id::REQUEST_MODEL, &[model, 0]);
        self.bool(&id::HAS_MODEL_LOADED, &[model]).unwrap_or(false)
    }

    fn cast(&mut self, now: u64, look: &Look, pos: [f32; 3], heading: f32) -> Cast {
        let mut faces = std::mem::take(&mut self.faces);
        let cast = faces.cast(self, now, look.body(), look, pos, heading);
        self.faces = faces;
        cast
    }

    fn upkeep(&mut self, now: u64) {
        let mut faces = std::mem::take(&mut self.faces);
        faces.upkeep(self, now);
        self.faces = faces;
    }

    fn shape(&mut self, now: u64, ped: Entity, figure: &[i8; FIGURES]) {
        self.shapes.hold(now, ped, figure);
    }

    fn make_look(&mut self, pieces: &[(u32, u32)]) -> Result<(u32, [u32; 3]), Vec<u32>> {
        if !self.tailor.available() {
            return Err(Vec::new());
        }
        let handle = self.call(&id::REQUEST_OUTFIT_COLLECTION, &[]).map(|r| r[0] as u32);
        let Some(handle) = handle.filter(|&h| h != 0 && h as u16 != u16::MAX) else { return Err(Vec::new()) };
        let mut unknown = Vec::new();
        for &(item, state) in pieces {
            let mut put = |state: u32| {
                self.bool(&id::INSERT_OUTFIT_COLLECTION_ITEM, &[handle as u64, (state as u64) << 32 | item as u64]).unwrap_or(false)
            };
            if !put(state) && (state == BASE_STATE || !put(BASE_STATE)) {
                unknown.push(item);
            }
        }
        let name = if unknown.is_empty() { self.tailor.close(handle) } else { None };
        name.map(|n| (handle, n)).ok_or_else(|| {
            self.release_look(handle);
            unknown
        })
    }

    fn release_look(&mut self, handle: u32) {
        let _ = self.call(&id::RELEASE_OUTFIT_COLLECTION, &[handle as u64]);
    }

    fn start_ped(&mut self, model: u64, look: As, pos: [f32; 3], heading: f32) -> Option<u32> {
        let Some(token) = self.title.token_of(PED_TASK_TYPE) else {
            tracing::debug!("online: no create-ped task type in the calling script's program");
            return None;
        };
        let v = vector_cells(pos);
        let look = match look {
            As::Any => ANY_LOOK,
            As::Look(l) => self.clothes.descriptor(model, l).unwrap_or(ANY_LOOK),
            As::Made(name) => name,
        };
        let r = self.call(
            &id::VI_CREATE_PED_ASYNC,
            &[
                model,
                v[0],
                v[1],
                f32_cell(heading),
                1,
                0,
                1,
                0,
                look[0] as u64 | (look[1] as u64) << 32,
                look[2] as u64,
                1,
                0,
                0,
                token,
            ],
        )?;
        self.title.hold_task(r[0])
    }

    fn poll_ped(&mut self, ticket: u32) -> PedTask {
        let task = self.title.poll_task(ticket);
        match task {
            PedTask::Waiting => {}
            PedTask::Refused => self.faces.came(ticket, None),
            PedTask::Done(e) => self.faces.came(ticket, Some(e)),
        }
        task
    }

    fn change_player_ped(&mut self, ped: Entity) {
        let Some(player) = self.call(&id::GET_PLAYER_INDEX, &[]).map(|r| r[0] as u32) else { return };
        let _ = self.call(&id::CHANGE_PLAYER_PED, &[player as u64, ped[0], ped[1], 1, 0, 0]);
    }

    fn show_body(&mut self, ped: Entity) {
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(ped, &[1]));
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(ped, &[1, 1]));
    }

    fn hide_body(&mut self, ped: Entity, hide: bool) {
        let (on, off) = (hide as u64, !hide as u64);
        if hide {
            let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(ped, &[1, 1]));
        }
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(ped, &[off]));
        let _ = self.call(&id::SET_ENTITY_COLLISION, &e2(ped, &[off, off, 0]));
        let _ = self.call(&id::FREEZE_ENTITY_POSITION, &e2(ped, &[on]));
        let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(ped, &[on]));
        let _ = self.call(&id::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &e2(ped, &[on]));
    }

    fn show(&mut self, ped: Entity, on: bool) {
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(ped, &[on as u64]));
    }

    fn keep_still(&mut self) {
        for action in STILL {
            let _ = self.call(&id::DISABLE_CONTROL_ACTION, &[0, action as u64, 0]);
        }
    }

    fn waypoint(&mut self) -> Option<[f32; 2]> {
        self.bool(&id::IS_WAYPOINT_ACTIVE, &[]).filter(|on| *on)?;
        let at = vector_from(&self.call(&id::GET_WAYPOINT_COORDS, &[])?);
        (at[0].is_finite() && at[1].is_finite()).then_some([at[0], at[1]])
    }

    fn set_waypoint(&mut self, at: [f32; 2]) {
        // The command tells the scripts at once when one is running, on that one's own stack, and
        // the game can stop there. As from the map, with none running, they are told in their turn
        // (found by FasterMP, GPL-3.0: `sixm-host`, `OUTSIDE_A_RUN`).
        let Some(_none) = self.title.no_script() else {
            tracing::warn!("online: the point was not put on the map: the running script is not known");
            return;
        };
        let _ = self.call(&id::SET_NEW_WAYPOINT_AT_COORD, &[f32_cell(at[0]), f32_cell(at[1]), f32_cell(0.0), 0]);
    }

    fn clear_waypoint(&mut self) {
        // As [`Game::set_waypoint`].
        let Some(_none) = self.title.no_script() else { return };
        let _ = self.call(&id::SET_WAYPOINT_OFF, &[]);
    }

    fn keep_aboard(&mut self) {
        for action in ABOARD {
            let _ = self.call(&id::DISABLE_CONTROL_ACTION, &[0, action as u64, 0]);
        }
    }

    fn checkpoint(&mut self, at: [f32; 3], finish: bool) -> Option<i32> {
        let table = [0, 0, Marker::CHECKPOINT];
        let mut m = Marker::checkpoint(&table, at, finish);
        let made = self.call(&id::CREATE_MARKER, &[m.0[8..].as_mut_ptr() as u64]).map(|r| r[0] as i32);
        // Read through its address until here.
        std::hint::black_box((&table, &m));
        made.filter(|h| *h != 0)
    }

    fn remove_checkpoint(&mut self, marker: i32) {
        let _ = self.call(&id::REMOVE_MARKER, &[marker as u32 as u64]);
    }

    fn want_ground(&mut self, at: [f32; 3]) {
        let _ = self.call(&id::REQUEST_COLLISION_AT_COORD, &vector_cells(at));
    }

    fn trailer_of(&mut self, truck: Entity) -> Option<Entity> {
        #[repr(C, align(16))]
        struct Out([u64; 2]);
        let mut out = Out([0; 2]);
        let has = self.bool(&id::GET_VEHICLE_TRAILER_VEHICLE, &e2(truck, &[out.0.as_mut_ptr() as u64]))?;
        // SAFETY: written by the command just called, through the address it was given.
        let e = unsafe { std::ptr::read_volatile(&raw const out.0) };
        Self::entity_of([e[0], e[1], 0, 0]).filter(|_| has)
    }

    fn hitch(&mut self, truck: Entity, trailer: Entity, reach: f32) {
        let _ = self.call(&id::ATTACH_VEHICLE_TO_TRAILER, &e2(truck, &[trailer[0], trailer[1], f32_cell(reach)]));
    }

    fn unhitch(&mut self, truck: Entity) {
        let _ = self.call(&id::DETACH_VEHICLE_FROM_TRAILER, &e2(truck, &[]));
    }

    fn upright(&mut self, vehicle: Entity) {
        // As FasterMP calls it.
        let _ = self.call(&id::SET_VEHICLE_ON_GROUND_PROPERLY, &e2(vehicle, &[0, 0, 0]));
    }

    fn spare(&mut self, ped: Entity, on: bool) {
        let _ = self.call(&id::SET_ENTITY_CAN_BE_DAMAGED, &e2(ped, &[!on as u64]));
        if let (true, Some((health, most))) = (on, self.health_of(ped))
            && health > 0
            && health < most
        {
            self.set_health(ped, most, None);
        }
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

    fn make_real(&mut self, ped: Entity, seated: bool, drives: Option<(Entity, f32)>) {
        let _ = self.call(&id::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &e2(ped, &[0]));
        let _ = self.call(&id::SET_PED_CAN_RAGDOLL, &e2(ped, &[1]));
        let _ = self.call(&id::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT, &e2(ped, &[1]));
        if let Some((car, speed)) = drives {
            // The driving style is the one the game's scripts use for ordinary traffic.
            let _ = self.call(&id::TASK_VEHICLE_DRIVE_WANDER, &e2(ped, &[car[0], car[1], f32_cell(speed), 786_603, 0]));
        } else if !seated {
            let _ = self.call(&id::TASK_WANDER_STANDARD, &e2(ped, &[f32_cell(10.0), 10]));
        }
        self.let_go(ped);
    }

    fn skeleton(&mut self, ped: Entity) -> Option<usize> {
        self.bodies.skeleton(ped)
    }

    fn nudge(&mut self, ped: Entity, to: [f32; 3]) -> bool {
        self.bodies.nudge(ped, to)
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

    fn money(&mut self) -> Option<i64> {
        self.wallet.money()
    }

    fn change_money(&mut self, by: i64) {
        if !self.wallet.change(by) {
            tracing::debug!("online: the game did not take a change of money");
        }
    }

    fn show_money(&mut self) {
        self.wallet.refresh();
    }

    fn drawn(&mut self, ped: Entity) -> Option<Vec<Drawn>> {
        self.clothes.drawn(ped)
    }

    fn put_on(&mut self, ped: Entity, item: u32, state: u32) -> bool {
        self.clothes.put_on(ped, item, state)
    }

    fn take_off(&mut self, ped: Entity, categories: &[u32], clothes: bool) -> bool {
        self.clothes.take_off(ped, categories, clothes)
    }

    fn take_piece_off(&mut self, ped: Entity, item: u32) {
        let _ = self.call(&id::REMOVE_CLOTHING_ITEM_FROM_PED, &e2(ped, &[item as u64]));
    }

    fn build_look(&mut self, ped: Entity) -> bool {
        if !self.clothes.may_build() {
            return false;
        }
        let all = self.call(&id::REQUEST_OUTFIT_COLLECTION, &[]).map(|r| r[0] as u32);
        let Some(all) = all.filter(|&h| h != 0 && h as u16 != u16::MAX) else { return false };
        if self.bool(&id::COPY_PED_TO_OUTFIT_COLLECTION, &e2(ped, &[all as u64])) != Some(true) {
            self.release_look(all);
            return false;
        }
        self.clothes.build(ped, all).is_some()
    }

    fn looks_of(&mut self, ped: Entity) -> Vec<u32> {
        self.clothes.looks(ped)
    }

    fn look_of(&mut self, ped: Entity) -> Option<u32> {
        self.clothes.look_of(ped)
    }

    fn colours_of(&mut self, item: u32) -> Vec<u32> {
        self.clothes.states(item)
    }

    fn film(&mut self, shot: Option<Shot>) {
        if let Some(f) = self.camera.as_mut() {
            f(shot);
        }
    }

    fn menu(&mut self, feed: Option<menu::Feed>) -> menu::Wish {
        menu::tick(feed)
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
            out.push((t, self.hash_of_thread(t)));
        }
        out
    }

    fn hash_of_thread(&mut self, thread: u32) -> u32 {
        self.call(&id::GET_HASH_OF_THREAD, &[thread as u64]).map_or(0, |r| r[0] as u32)
    }

    fn request_exit(&mut self, thread: u32) {
        let _ = self.call(&id::REQUEST_THREAD_EXIT, &[thread as u64]);
    }

    fn refuse_scripts(&mut self, on: bool) {
        crate::gate::close(on);
    }

    fn hold_pause(&mut self, on: bool) {
        crate::gate::hold_pause(on);
    }

    fn map_available(&mut self) -> bool {
        self.title.map_available()
    }

    fn map_open(&mut self) -> bool {
        self.title.map_open()
    }

    fn map_key(&mut self, ready: bool, open: bool) -> bool {
        crate::ui::set_map(ready, open);
        crate::ui::take_map_wish()
    }

    fn launch_map(&mut self) -> bool {
        self.title.launch_map()
    }

    fn show_players(&mut self, now: u64, seen: &[crate::whereabouts::Seen]) {
        let GameNatives { n, title, .. } = self;
        // SAFETY: as in `map_upkeep`.
        title.show_players(now, seen, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn map_upkeep(&mut self, now: u64) {
        let GameNatives { n, title, .. } = self;
        // SAFETY: as in `call`: a game script thread, the cells of the commands' parameter lists.
        title.map_upkeep(now, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn world_gone(&mut self) {
        self.solo.give_back();
        self.grasp.world_gone();
        self.title.world_gone();
        self.shapes.world_gone();
        let mut faces = std::mem::take(&mut self.faces);
        faces.world_gone(self);
        self.faces = faces;
    }

    fn script_cams_off(&mut self) {
        if self.n.has(id::RENDER_SCRIPT_CAMS.hash) {
            let _ = self.call(&id::RENDER_SCRIPT_CAMS, &[0, 0, 0, 1, 0, 0]);
        } else {
            self.film(None);
        }
    }

    fn load_model(&mut self, model: u64) -> bool {
        let _ = self.call(&id::REQUEST_MODEL, &[model, 0]);
        self.bool(&id::HAS_MODEL_LOADED, &[model]).unwrap_or(false)
    }

    fn free_model(&mut self, model: u64) {
        let _ = self.call(&id::SET_MODEL_AS_NO_LONGER_NEEDED, &[model]);
    }

    fn scenario(&mut self, ped: Entity, hash: u32, at: Option<([f32; 3], f32)>, enters: bool) {
        // Both as FasterMP calls them (`race_organizers.rs`, `scenario.rs`): -1 is until told
        // otherwise, -1.0 whatever the game has. This one takes degrees.
        let (until, any) = (-1i32 as u32 as u64, f32_cell(-1.0));
        let _ = match at {
            Some((at, heading)) => {
                let v = vector_cells(at);
                let args = [hash as u64, v[0], v[1], f32_cell(heading.to_degrees()), until, enters as u64, 0, 0, any, 0];
                self.call(&id::TASK_START_SCENARIO_AT_POSITION, &e2(ped, &args))
            }
            None => self.call(&id::TASK_START_SCENARIO_IN_PLACE_HASH, &e2(ped, &[hash as u64, until, enters as u64, 0, any, 0])),
        };
    }

    fn in_scenario(&mut self, ped: Entity, hash: u32) -> bool {
        self.bool(&id::IS_PED_USING_SCENARIO_HASH, &e2(ped, &[hash as u64])).unwrap_or(false)
    }

    fn play_clip(&mut self, ped: Entity, dict: &str, clip: &str) -> bool {
        let (dict, clip) = (crate::clothes::joaat("", dict), crate::clothes::joaat("", clip));
        let _ = self.call(&id::REQUEST_ANIM_DICT, &[dict as u64]);
        if !self.bool(&id::HAS_ANIM_DICT_LOADED, &[dict as u64]).unwrap_or(false) {
            return false;
        }
        let what = Clip::new(dict, clip);
        let done = self.call(&id::PLAY_ENTITY_SCRIPTED_ANIM, &e2(ped, &[what.0.as_ptr() as u64])).is_some();
        self.clips.push_back(what);
        if self.clips.len() > 4 {
            self.clips.pop_front();
        }
        done
    }

    fn end_scenario(&mut self, ped: Entity) {
        let _ = self.call(&id::CLEAR_PED_TASKS, &e2(ped, &[1, 0]));
    }

    fn hold_at(&mut self, ped: Entity, pos: [f32; 3]) {
        // As FasterMP keeps its people's tasks: the first flag.
        let v = vector_cells(pos);
        let _ = self.call(&id::SET_ENTITY_COORDS_NO_OFFSET, &e2(ped, &[v[0], v[1], 1, 0, 0, f32_cell(0.0)]));
    }

    fn solid(&mut self, ped: Entity, on: bool) {
        let _ = self.call(&id::SET_ENTITY_COLLISION, &e2(ped, &[on as u64, on as u64, 0]));
    }

    fn bone(&mut self, ped: Entity, tag: u16) -> Option<[f32; 3]> {
        let own = self.coords(ped)?;
        let at = vector_from(&self.call(&id::GET_PED_BONE_COORDS, &e2(ped, &[tag as u64, 0, 0]))?);
        // An unknown tag gives the ped's own place.
        (at.iter().all(|c| c.is_finite()) && (0..3).any(|k| (at[k] - own[k]).abs() > 1e-4)).then_some(at)
    }

    fn is_male(&mut self, ped: Entity) -> bool {
        self.bool(&id::IS_PED_MALE, &ped).unwrap_or(true)
    }

    fn wet(&mut self, ped: Entity, on: bool) {
        let _ = match on {
            true => self.call(&id::SET_PED_WETNESS_AMOUNT, &e2(ped, &[f32_cell(1.0)])),
            false => self.call(&id::CLEAR_PED_WETNESS, &ped),
        };
    }

    fn wash(&mut self, ped: Entity) {
        let _ = self.call(&id::CLEAR_PED_BLOOD_DAMAGE, &ped);
    }

    fn map_doors(&mut self, here: [f32; 3], reach: f32) -> Option<Vec<MapDoor>> {
        crate::house::doors_near(here, reach)
    }

    fn interiors(&mut self) -> Option<Vec<crate::house::Interior>> {
        crate::house::rooms::all()
    }

    fn interior(&mut self, of: &crate::house::Interior) -> Option<crate::house::Inside> {
        crate::house::rooms::inside(of)
    }

    fn set_map_door(&mut self, door: u64, locked: Option<bool>) {
        let own = MapDoor::LOCKED | MapDoor::STILL;
        // The scripts' layer of flags alone: what the game has under it is never written over.
        let [meant, on, let_go] = match locked {
            Some(true) => [own | MapDoor::FORCED, own, 0],
            Some(false) => [own, 0, MapDoor::FORCED],
            None => [0, 0, own | MapDoor::FORCED],
        };
        if locked == Some(true) {
            let _ = self.call(&id::CLOSE_DOOR, &[door, 1, 0]);
        }
        let _ = self.call(&id::REQUEST_SET_DOOR_FLAGS, &[door, 0, meant.into(), on.into(), let_go.into()]);
    }

    fn model_size(&mut self, model: u64) -> Option<([f32; 3], [f32; 3])> {
        if !self.model_valid(model) {
            return None;
        }
        // Room for a vector however the command writes one.
        let (mut low, mut high) = ([f32::NAN; 8], [f32::NAN; 8]);
        self.call(&id::GET_MODEL_DIMENSIONS, &[model, low.as_mut_ptr() as u64, high.as_mut_ptr() as u64])?;
        let (low, high) = ([low[0], low[1], low[2]], [high[0], high[1], high[2]]);
        (0..3).all(|a| low[a].is_finite() && high[a].is_finite() && low[a] <= high[a] && high[a] - low[a] < 1_000.0).then_some((low, high))
            .filter(|(low, high)| low != high)
    }

    fn start_object(&mut self, model: u64, pos: [f32; 3]) -> Option<u32> {
        let Some(token) = self.title.token_of(OBJECT_TASK_TYPE) else {
            if self.warned.insert(OBJECT_TASK_TYPE, ()).is_none() {
                tracing::warn!("online: no create-object task type in the calling script's program: no object can be made");
            }
            return None;
        };
        let v = vector_cells(pos);
        let r = self.call(&id::CREATE_OBJECT, &[model, v[0], v[1], 0, 0, 0, 0, 0, 0, 0, token])?;
        self.title.hold_task(r[0])
    }

    fn place_object(&mut self, object: Entity, pos: [f32; 3], turn: f32, solid: bool) {
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(object, &[1, 1]));
        self.freeze(object, false);
        self.set_coords_no_offset(object, pos);
        self.set_rotation(object, [0.0, 0.0, turn.to_radians()]);
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(object, &[1]));
        let _ = self.call(&id::SET_ENTITY_COLLISION, &e2(object, &[solid as u64, solid as u64, 0]));
        self.freeze(object, true);
    }

    fn show_from_afar(&mut self, object: Entity) {
        const FAR_M: u64 = 500;
        let _ = self.call(&id::SET_ENTITY_LOD_DIST, &e2(object, &[FAR_M]));
    }

    fn same_room(&mut self, e: Entity, by: Entity) {
        let interior = |s: &mut Self, e: Entity| s.call(&id::GET_INTERIOR_FROM_ENTITY, &e).map_or(0, |r| r[0] as u32);
        let of = interior(self, by);
        if of == 0 || interior(self, e) == of {
            return;
        }
        let Some(room) = self.call(&id::GET_ROOM_KEY_FROM_ENTITY, &by).map(|r| r[0] as u32).filter(|r| *r != 0) else { return };
        let _ = self.call(&id::FORCE_ROOM_FOR_ENTITY, &e2(e, &[of.into(), room.into()]));
        tracing::info!("online: put in room {room:08x} of interior {of:x} with the player, now in {:x}", interior(self, e));
    }

    fn about_object(&mut self, object: Entity) -> String {
        let seen = self.bool(&id::IS_ENTITY_VISIBLE, &object);
        let inside = self.call(&id::GET_INTERIOR_FROM_ENTITY, &object).map(|r| r[0] as u32);
        format!("seen {seen:?}, interior {inside:x?}")
    }

    fn show_object(&mut self, object: Entity, seen: bool) {
        let _ = self.call(&id::SET_ENTITY_VISIBLE, &e2(object, &[seen as u64]));
    }

    fn pose_object(&mut self, object: Entity, pos: [f32; 3], rot: [f32; 3]) {
        self.freeze(object, false);
        self.set_coords_no_offset(object, pos);
        self.set_rotation(object, rot);
        self.freeze(object, true);
    }

    fn move_object(&mut self, object: Entity, pos: [f32; 3]) {
        self.set_coords_no_offset(object, pos);
    }

    fn fade_object(&mut self, object: Entity, alpha: u8) {
        let _ = self.call(&id::SET_ENTITY_ALPHA, &e2(object, &[u64::from(alpha), 0]));
    }

    fn clock(&mut self) -> Option<(i32, i32)> {
        let hour = self.call(&id::GET_CLOCK_HOURS, &[])?[0] as i32;
        let minute = self.call(&id::GET_CLOCK_MINUTES, &[])?[0] as i32;
        ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some((hour, minute))
    }

    fn set_clock(&mut self, hour: i32, minute: i32) {
        let _ = self.call(&id::SET_CLOCK_TIME, &[hour as u64, minute as u64, 0, 0]);
    }

    fn set_day_second(&mut self, second: u32) {
        let (h, m, s) = (second / 3_600 % 24, second / 60 % 60, second % 60);
        let _ = self.call(&id::SET_CLOCK_TIME, &[h.into(), m.into(), s.into(), 0]);
    }

    fn set_weather(&mut self, weather: u32) {
        let _ = self.call(&id::SET_WEATHER_TYPE, &[weather.into(), 1, 1, 1, 0, 0, 0]);
        let _ = self.call(&id::SET_WEATHER_TYPE_FROZEN, &[1]);
    }

    fn mix_weather(&mut self, from: u32, to: u32, part: f32) -> bool {
        if self.call(&id::SET_CURR_WEATHER_STATE, &[from.into(), to.into(), f32_cell(part), 1]).is_none() {
            return false;
        }
        self.weather_state().is_some_and(|(a, b, now)| a != b && (now - part).abs() < 0.05)
    }

    fn weather(&mut self) -> Option<(u32, u32)> {
        // The next one of the game's own round is named long before anything of it shows.
        self.weather_state().map(|(a, b, part)| (if part >= 0.98 { b } else { a }, if part <= 0.02 { a } else { b }))
    }

    fn hold_clock(&mut self, on: bool) {
        let _ = self.call(&id::PAUSE_CLOCK, &[u64::from(on), 0]);
    }

    fn indoors(&mut self, on: bool) {
        crate::house::indoors(on);
        // After FasterMP's `set_weather` (GPL-3.0), seen working in the game.
        if on {
            self.set_weather(0x36A8_3D84);
        } else {
            let _ = self.call(&id::SET_WEATHER_TYPE_FROZEN, &[0]);
            let _ = self.call(&id::CLEAR_OVERRIDE_WEATHER, &[]);
            let _ = self.call(&id::CLEAR_WEATHER_TYPE_PERSIST, &[]);
        }
    }

    fn delete_object(&mut self, object: Entity) {
        if !self.entity_exists(object) {
            return;
        }
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(object, &[1, 1]));
        let mut handle = object;
        let _ = self.call(&id::DELETE_OBJECT, &[handle.as_mut_ptr() as u64]);
    }

    fn light(&mut self, pos: [f32; 3], colour: [u8; 3], reach: f32, power: f32) {
        let v = vector_cells(pos);
        let [r, g, b] = colour.map(u64::from);
        let _ = self.call(&id::DRAW_LIGHT_WITH_RANGE, &[v[0], v[1], r, g, b, f32_cell(reach), f32_cell(power)]);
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
        assert_eq!(ALL.len(), 284);
        assert_eq!(PHONE_ACTION, crate::clothes::joaat("input_", "phone"));
        // As FasterMP has seen them work: jump, enter, attack, aim, strike, grapple.
        assert_eq!(STILL[4..10], [0xD9D0_E1C0, 0xCEFD_9220, 0x07CE_1E61, 0xF84F_A74F, 0xB2F3_77E8, 0x2277_FAE9]);
    }

    #[test]
    fn a_checkpoint_is_laid_out_as_the_game_reads_it() {
        let table = [0, 0, Marker::CHECKPOINT];
        let m = Marker::checkpoint(&table, [1.0, 2.0, 3.0], true);
        let it = &m.0[8..];
        assert_eq!((it.as_ptr() as usize % 16, it.len()), (8, Marker::SIZE));
        assert_eq!(it[..8], (table.as_ptr() as u64).to_le_bytes());
        assert_eq!(it[8..20], [1.0f32, 2.0, 3.0].map(f32::to_le_bytes).concat());
        assert_eq!((&it[0x14..0x18], &it[0x18..0x1B]), (&[0; 4][..], &[1, 1, 1][..]));
        assert_eq!(Marker::checkpoint(&table, [0.0; 3], false).0[8 + 0x18], 0);
        assert!(it[0x1B..].iter().all(|b| *b == 0), "the rest as the game has it");
    }

    #[test]
    fn missing_lists_what_is_not_bound() {
        let m = missing(|h| h != id::REQUEST_THREAD_EXIT.hash && h != id::DELETE_PED.hash);
        assert_eq!(m, vec!["DELETE_PED", "_REQUEST_THREAD_EXIT"]);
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
