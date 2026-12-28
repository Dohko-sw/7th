//! The script commands the client uses, by their 64-bit ids (the game's own hashes, as the
//! ScriptHook VI database lists them), and the game seen through them: the [`Game`] trait, so the
//! state machine runs the same against the title ([`GameNatives`]) and against a fake in the tests.
//!
//! Argument cells: a `Vector3` is two cells (`x | y << 32`, then `z`), an entity handle is 128
//! bits (two cells), a model key is one 64-bit cell, a bool or an int one cell, a float its bits.

use std::collections::HashMap;

use crate::atlas::Spot;
use crate::crowd::{Crowd, Near};
use crate::deeds::Facts;
use crate::clothes::{Clothes, Drawn};
use crate::engine::{PED_TASK_TYPE, PedTask, Title, VEHICLE_TASK_TYPE};
use crate::faces::{BASE_STATE, Cast, Faces, Tailor};
use crate::manner::{Manners, NO_MOOD, Now};
use crate::menu;
use crate::shape::Shapes;
use crate::shops::PlaceFacts;
use crate::solo::Solo;
use crate::walk::Go;
use crate::wallet::Wallet;
use seventh_proto::Look;
use seventh_proto::look::FIGURES;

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
    /// `(v from, ptr height, ptr normal)`
    pub const GET_GROUND_Z: Id = id(0x9CE6_1954_D5D6_3565, "GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD", 4);
    /// `(ptr: a typed object)` -> handle, 0 when refused ([`crate::circle`])
    pub const CREATE_MARKER: Id = id(0x3EE3_A8ED_B00C_611A, "_CREATE_MARKER", 1);
    pub const REMOVE_MARKER: Id = id(0xAD5D_E3C4_D6CD_6A2C, "_REMOVE_MARKER", 1);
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
    pub const REMOVE_CLOTHING_ITEM_FROM_PED: Id = id(0xD91A_A37E_72B9_1618, "_REMOVE_CLOTHING_ITEM_FROM_PED", 2);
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
    /// `(ped, &h weapon, i where, b)` -> b
    pub const GET_CURRENT_PED_WEAPON: Id = id(0x465F_E2AB_C578_1BB4, "GET_CURRENT_PED_WEAPON", 5);
    /// `(0)` -> b
    pub const IS_PLAYER_FREE_AIMING: Id = id(0xB41E_3162_6C90_6982, "IS_PLAYER_FREE_AIMING", 1);
    pub const IS_PLAYER_TARGETTING_ANYTHING: Id = id(0xF06C_A07C_B9FA_3991, "IS_PLAYER_TARGETTING_ANYTHING", 1);
    /// `(ped)` -> b, on the frame of the shot.
    pub const IS_PED_SHOOTING: Id = id(0x32F8_0E5E_CB9E_97D7, "IS_PED_SHOOTING", 2);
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
    pub const SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE: Id = id(0xE4B8_83B7_859A_CA96, "SET_PED_CAN_BE_KNOCKED_OFF_VEHICLE", 3);
}

/// The weapon of someone who holds none.
const UNARMED: u32 = 0x5595_784F;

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

/// Every command, for the check at install.
pub const ALL: [Id; 134] = [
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
    id::LOCK_PLACE,
    id::GET_PLACE_FLAGS,
    id::SET_PLACE_FLAG,
    id::CLEAR_PLACE_FLAG,
    id::GET_PLACE_COORDS,
    id::GET_PLACE_KIND,
    id::GET_PLACE_ATTRIBUTE,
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
    id::SET_ENTITY_AS_MISSION_ENTITY,
    id::SET_ENTITY_VISIBLE,
    id::SET_ENTITY_ALPHA,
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
    id::IS_PED_BEING_ARRESTED,
    id::IS_PED_CUFFED,
    id::GET_ENTITY_HEALTH,
    id::GET_ENTITY_MAX_HEALTH,
    id::GET_VEHICLE_PED_IS_USING,
    id::GET_VEHICLE_BODY_HEALTH,
    id::GET_INTERIOR_FROM_ENTITY,
    id::GET_CURRENT_PED_WEAPON,
    id::IS_PLAYER_FREE_AIMING,
    id::IS_PLAYER_TARGETTING_ANYTHING,
    id::IS_PED_SHOOTING,
    id::GET_GROUND_Z,
    id::CREATE_MARKER,
    id::REMOVE_MARKER,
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
    /// Takes some of them away, but none of `keep`.
    fn empty_streets(&mut self, around: [f32; 3], radius: f32, keep: &[Entity]);
    /// How many the game makes, from 0 (none) to 1 (its own number): each frame while not 1.
    fn fill_streets(&mut self, share: f32);
    /// The variant a vehicle was made in (paint and parts), and a copy given the same.
    fn preset(&mut self, vehicle: Entity) -> Option<u32>;
    fn apply_preset(&mut self, vehicle: Entity, preset: u32) -> bool;
    /// Someone shown here died where they are.
    fn kill(&mut self, ped: Entity);
    fn delete_vehicle(&mut self, vehicle: Entity);
    /// The game may take it away as any other.
    fn let_go(&mut self, e: Entity);
    fn engine_on(&mut self, vehicle: Entity);
    fn on_wheels(&mut self, vehicle: Entity) -> bool;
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
    /// The vehicle the ped is getting into, and the seat.
    fn getting_in(&mut self, ped: Entity) -> Option<(Entity, i32)>;
    /// `START_PLAYER_TELEPORT` of the local player.
    fn player_teleport(&mut self, pos: [f32; 3], heading: f32);
    /// Max wanted level 0 and the current level cleared.
    fn no_wanted(&mut self, player_ped: Entity);
    /// The police may come after the player, as in the game.
    fn allow_wanted(&mut self);
    fn facts(&mut self, player_ped: Entity) -> Facts;
    /// The game's own places with a service, those known so far.
    fn spots(&mut self) -> Vec<Spot>;
    /// The cash machines of the map around a place.
    fn machines(&mut self, around: [f32; 3]) -> Vec<[f32; 3]>;
    fn place_facts(&mut self, name: u32) -> PlaceFacts;
    /// The weapon in hand, if any.
    fn held_weapon(&mut self, ped: Entity) -> Option<u32>;
    fn has_weapon(&mut self, ped: Entity, weapon: u32) -> bool;
    /// Asks the game to give a weapon, with rounds or (0) as one that takes none.
    fn give_weapon(&mut self, ped: Entity, weapon: u32, rounds: u32);
    /// The rounds the ped has for a weapon of theirs, and the most; `None`: it takes none.
    fn rounds(&mut self, ped: Entity, weapon: u32) -> Option<(i32, i32)>;
    fn raise_rounds(&mut self, ped: Entity, weapon: u32, to: i32);
    /// Health up by `part` of the most the ped may have.
    fn heal(&mut self, ped: Entity, part: f32);
    fn repair(&mut self, vehicle: Entity);
    /// The height of the ground under a place, if any is loaded.
    fn ground(&mut self, from: [f32; 3]) -> Option<f32>;
    /// The game's own mark on the ground, a ring this wide; `None`: refused.
    fn mark(&mut self, at: [f32; 3], radius: f32) -> Option<i32>;
    fn unmark(&mut self, mark: i32);
    /// On the frame of a shot.
    fn shooting(&mut self, ped: Entity) -> bool;
    /// `None`: it cannot be read.
    fn ways_of(&mut self, ped: Entity) -> Option<Ways>;
    /// `personality`: with that too, on a ped that is not the player's yet.
    fn give_ways(&mut self, ped: Entity, ways: Ways, personality: Option<u32>);
    /// Keeps the button of the game's own phone from it, for this frame.
    fn no_phone(&mut self);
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
    /// Invincible, no ragdoll, no reactions, a mission entity, visible.
    fn make_passive(&mut self, ped: Entity);
    fn delete_ped(&mut self, ped: Entity);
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
    /// A loading screen: what was known of the world is forgotten.
    fn world_gone(&mut self);
    /// `RENDER_SCRIPT_CAMS(false, false, 0, true, false, 0)`: the game camera back after a story
    /// script was ended mid-cutscene.
    fn script_cams_off(&mut self);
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
}

/// The host's script camera (it knows those commands' addresses): held at a shot, or off.
pub type Camera = Box<dyn FnMut(Option<Shot>) + Send>;

/// [`Game`] over the title's bound script commands.
pub struct GameNatives {
    n: larp_weather::game::Natives,
    title: Title,
    clothes: Clothes,
    wallet: Wallet,
    tailor: Tailor,
    shapes: Shapes,
    manners: Manners,
    solo: Solo,
    crowd: Crowd,
    faces: Faces,
    /// Commands that are not bound, logged once each.
    warned: HashMap<u64, ()>,
    camera: Option<Camera>,
}

impl GameNatives {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        n: larp_weather::game::Natives,
        title: Title,
        clothes: Clothes,
        wallet: Wallet,
        tailor: Tailor,
        shapes: Shapes,
        manners: Manners,
        solo: Solo,
        crowd: Crowd,
        camera: Option<Camera>,
    ) -> Self {
        GameNatives { n, title, clothes, wallet, tailor, shapes, manners, solo, crowd, faces: Faces::default(), warned: HashMap::new(), camera }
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

    fn empty_streets(&mut self, around: [f32; 3], radius: f32, keep: &[Entity]) {
        let GameNatives { n, crowd, .. } = self;
        // SAFETY: as in `map_upkeep`.
        crowd.clear(around, radius, keep, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn fill_streets(&mut self, share: f32) {
        let GameNatives { n, crowd, .. } = self;
        // SAFETY: as in `map_upkeep`.
        crowd.populate(share, share, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn preset(&mut self, vehicle: Entity) -> Option<u32> {
        self.crowd.preset(vehicle)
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
        if !self.entity_exists(vehicle) {
            return;
        }
        let _ = self.call(&id::SET_ENTITY_AS_MISSION_ENTITY, &e2(vehicle, &[1, 1]));
        let mut handle = vehicle;
        let _ = self.call(&id::DELETE_VEHICLE, &[handle.as_mut_ptr() as u64]);
    }

    fn let_go(&mut self, e: Entity) {
        let _ = self.call(&id::SET_ENTITY_INVINCIBLE, &e2(e, &[0]));
        let mut handle = e;
        let _ = self.call(&id::SET_ENTITY_AS_NO_LONGER_NEEDED, &[handle.as_mut_ptr() as u64]);
    }

    fn engine_on(&mut self, vehicle: Entity) {
        let _ = self.call(&id::SET_VEHICLE_ENGINE_ON, &e2(vehicle, &[1, 1, 0]));
    }

    fn on_wheels(&mut self, vehicle: Entity) -> bool {
        self.bool(&id::IS_VEHICLE_ON_ALL_WHEELS, &vehicle).unwrap_or(true)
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

    fn getting_in(&mut self, ped: Entity) -> Option<(Entity, i32)> {
        let vehicle = self.call(&id::GET_VEHICLE_PED_IS_ENTERING, &e2(ped, &[0])).and_then(Self::entity_of)?;
        let seat = self.call(&id::GET_SEAT_PED_IS_TRYING_TO_ENTER, &ped)?[0] as i32;
        Some((vehicle, seat))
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

    fn place_facts(&mut self, name: u32) -> PlaceFacts {
        const PROGRAM: u64 = 0x0F22_D5C9;
        const SHOPS: u64 = 0x3BCF_3E4C;
        const MACHINES: u64 = 0x1C7A_8485;
        let mut ask = |i: &Id, args: &[u64]| self.call(i, args).map(|r| r[0] as u32);
        let named = name as u64;
        let mut of = |i: &Id, args: &[u64]| if name == 0 { None } else { ask(i, args) };
        let (kind, flags) = (of(&id::GET_PLACE_KIND, &[named]), of(&id::GET_PLACE_FLAGS, &[named]));
        let program = of(&id::GET_PLACE_ATTRIBUTE, &[named, PROGRAM]);
        let on = |r: Option<u32>| r.map(|r| r & 0xFF != 0);
        PlaceFacts {
            character: ask(&id::GET_PLAYER_CHARACTER, &[0]),
            kind,
            flags,
            program,
            shops_on: on(ask(&id::IS_WORLD_SYSTEM_ON, &[SHOPS])),
            machines_on: on(ask(&id::IS_WORLD_SYSTEM_ON, &[MACHINES])),
        }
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

    fn mark(&mut self, at: [f32; 3], radius: f32) -> Option<i32> {
        // Kind "model" and its cylinder with a ring on the ground.
        const MODEL_KIND: u64 = 0x5BEA_AD65_474B_79D6;
        const CYLINDER: u32 = 0x94FD_AE17;
        #[repr(C, align(16))]
        struct Object([u32; 32]);
        let table = [0u64, 0, MODEL_KIND];
        let mut o = Object([0; 32]);
        // The game reads its vectors aligned, the object starting 8 bytes past a 16-byte boundary.
        let mut put = |offset: usize, words: &[u32]| o.0[2 + offset / 4..][..words.len()].copy_from_slice(words);
        let to = table.as_ptr() as u64;
        put(0x00, &[to as u32, (to >> 32) as u32]);
        put(0x08, &[CYLINDER]);
        put(0x18, &at.map(f32::to_bits));
        put(0x28, &[crate::clothes::joaat("", "color_blue")]);
        put(0x48, &[radius, radius, 1.0, 1.0].map(f32::to_bits));
        put(0x58, &[1f32.to_bits()]);
        let object = o.0[2..].as_mut_ptr() as u64;
        self.call(&id::CREATE_MARKER, &[object]).map(|r| r[0] as i32).filter(|&m| m != 0)
    }

    fn unmark(&mut self, mark: i32) {
        let _ = self.call(&id::REMOVE_MARKER, &[mark as u32 as u64]);
    }

    fn repair(&mut self, vehicle: Entity) {
        let _ = self.call(&id::SET_VEHICLE_FIXED, &vehicle);
        let _ = self.call(&id::SET_VEHICLE_DIRT_LEVEL, &e2(vehicle, &[f32_cell(0.0)]));
    }

    fn shooting(&mut self, ped: Entity) -> bool {
        self.bool(&id::IS_PED_SHOOTING, &ped).unwrap_or(false)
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

    fn no_phone(&mut self) {
        let _ = self.call(&id::DISABLE_CONTROL_ACTION, &[0, PHONE_ACTION as u64, 0]);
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

    fn map_upkeep(&mut self, now: u64) {
        let GameNatives { n, title, .. } = self;
        // SAFETY: as in `call`: a game script thread, the cells of the commands' parameter lists.
        title.map_upkeep(now, &mut |hash, args| if n.has(hash) { unsafe { n.call(hash, args) } } else { None });
    }

    fn world_gone(&mut self) {
        self.solo.give_back();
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
        assert_eq!(ALL.len(), 134);
        assert_eq!(PHONE_ACTION, crate::clothes::joaat("input_", "phone"));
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
