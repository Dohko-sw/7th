//! The people and the traffic of the streets, for sharing them between players: which are near, how
//! many the game makes of its own, taking some of its own away, a car's look, and whose game makes
//! those of a place. Build 1.0.2.1 only; what is read is laid out as the title's code at the sites
//! below reads it.
//!
//! Adapted, all GPL-3.0-or-later and all modified here: VI:MP (`client/population.h`, `clearworld.h`,
//! `npcowner.h`, `vehsync.h`: how the streets are emptied, an entity asked for again and given back,
//! whose people a place has, the preset and the paint; its preset is after ReVIved: Based on
//! ReVIvedMP (https://revive.mp)), FasterMP (`mods/sixm/src/pool.rs`, `paint_factory.rs`, `world.rs`:
//! the pools, the paint's list, no delete asked twice) and ViceLink (its notes on the traffic: the
//! population type, the caps, the records of what is being deleted), these two in part: Based on
//! GotTwoApples by TideOPL and contributors: https://github.com/TideOPL/GotTwoApples
//!
//! Everything runs on a game script thread, and nothing here may be called with the title's lock
//! held. No command is called for what is far.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

use larp_weather::game::read;

use crate::clothes::Held;
use crate::engine::{Command, Site, guarded, same};
use crate::natives::{Entity, Id, f32_cell, vector_cells};

// ---- the commands -------------------------------------------------------------------------------

const fn id(hash: u64, name: &'static str, cells: usize) -> Id {
    Id { hash, name, cells }
}

/// `(f)`, each for one frame.
const PED_DENSITY: Id = id(0x20E1_0293_D13A_DD21, "SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", 1);
const SCENARIO_DENSITY: Id = id(0x5E3F_C767_85AA_9EBC, "SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", 1);
const WANDERING_DENSITY: Id = id(0x1DF5_91DA_54F2_AAC0, "_SET_WANDERING_PED_DENSITY_MULTIPLIER_THIS_FRAME", 1);
/// Those that drive about. The first two are how FasterMP empties the roads (GPL-3.0).
const VEHICLE_DENSITY: Id = id(0x03D8_4ECC_9F9C_8B14, "SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", 1);
const RANDOM_DENSITY: Id = id(0x6F1E_15F3_E06E_2BBB, "SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", 1);
/// Those that are parked.
const PARKED_DENSITY: Id = id(0xC729_E2B5_0120_5689, "SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", 1);
const ROADS_DENSITY: Id = id(0x48E2_4B32_73B0_167D, "_SET_VEHICLE_DENSITY_MULTIPLIER_ON_ROADS_THIS_FRAME", 1);
/// `(f)`, kept until set again. The second sets two: of those that drive about, and of the parked.
const PEOPLE_CAP: Id = id(0x370C_EFE9_9581_8886, "_SET_MAX_AMBIENT_PED_DENSITY_MULTIPLIER", 1);
const TRAFFIC_CAP: Id = id(0x5500_241F_DEFF_E663, "_SET_VEHICLE_DENSITY_MULTIPLIER_CAP", 1);
/// `(v min, v max, b on, b)`: where cars are parked.
const GENERATORS: Id = id(0x62AF_3F33_444E_CB04, "SET_ALL_VEHICLE_GENERATORS_ACTIVE_IN_AREA", 6);
/// `(b)`
const RANDOM_TRAINS: Id = id(0x817D_5675_EEA9_3911, "SET_RANDOM_TRAINS", 1);
const RANDOM_BOATS: Id = id(0xB1C9_2478_0BB2_BB92, "SET_RANDOM_BOATS", 1);
const RANDOM_COPS: Id = id(0xFDB2_AC92_EFD1_974D, "SET_CREATE_RANDOM_COPS", 1);
/// `(e, b, b)`
const SET_MISSION: Id = id(0xF7D1_A791_23E6_3D77, "SET_ENTITY_AS_MISSION_ENTITY", 4);
/// `(a handle)`, cleared by the command.
const DELETE_PED: Id = id(0x066C_9A3A_33F1_0EBF, "DELETE_PED", 1);
const DELETE_VEHICLE: Id = id(0x73B5_8F07_1DF5_6F62, "DELETE_VEHICLE", 1);
const NO_LONGER_NEEDED: Id = id(0xE9D4_698B_B68E_2D07, "SET_ENTITY_AS_NO_LONGER_NEEDED", 1);
/// `(e, h preset)`
const APPLY_PRESET: Id = id(0x6641_A3E9_5C5A_9BCF, "_APPLY_VEHICLE_PRESET_BY_HASH", 3);
/// `(e, h item)`
const FIT_ITEM: Id = id(0xF8D9_720A_B963_3C40, "_ADD_MOD_ITEM_TO_VEHICLE", 3);
const UNFIT_ITEM: Id = id(0xBAF4_5734_DD93_7C4E, "_REMOVE_MOD_ITEM_FROM_VEHICLE", 3);

/// Every command this module calls.
pub const COMMANDS: [Id; 20] = [
    PED_DENSITY,
    SCENARIO_DENSITY,
    WANDERING_DENSITY,
    VEHICLE_DENSITY,
    RANDOM_DENSITY,
    PARKED_DENSITY,
    ROADS_DENSITY,
    PEOPLE_CAP,
    TRAFFIC_CAP,
    GENERATORS,
    RANDOM_TRAINS,
    RANDOM_BOATS,
    RANDOM_COPS,
    SET_MISSION,
    DELETE_PED,
    DELETE_VEHICLE,
    NO_LONGER_NEEDED,
    APPLY_PRESET,
    FIT_ITEM,
    UNFIT_ITEM,
];

/// One command; `false` when it is not bound or faulted.
fn run(command: &mut Command, i: Id, args: &[u64]) -> bool {
    debug_assert_eq!(args.len(), i.cells, "{}", i.name);
    command(i.hash, args).is_some()
}

// ---- the title's code ---------------------------------------------------------------------------

/// Reads of the pools and of an entity.
const NEAR_SITES: [Site; 17] = [
    Site {
        name: "POOLS",
        rva: 0x4EB_3863,
        bytes: &[
            0x0F, 0xB6, 0x49, 0x30, 0x48, 0x8D, 0x15, 0x52, 0xAF, 0xD0, 0x05, 0x4C, 0x8B, 0x04, 0xCA, 0x31, 0xD2, 0x83,
            0xE1,
        ],
    },
    Site {
        name: "PED_SLOT",
        rva: 0x4DB_63A7,
        bytes: &[
            0x48, 0x8B, 0x0D, 0x6A, 0x05, 0xE0, 0x05, 0x89, 0xD0, 0x81, 0xE2, 0, 0, 0xFE, 0xFF, 0x25, 0xFF, 0xFF, 0x01, 0,
            0x4C, 0x8B, 0x41, 0x28, 0x45, 0x8B, 0x04, 0x80, 0xC4, 0x62, 0x38, 0xF2, 0x49, 0x30, 0x41, 0x81, 0xE0, 0, 0,
            0xFE, 0x07, 0x41, 0x39, 0xD0, 0x0F, 0x94, 0xC2, 0x45, 0x85, 0xC9, 0x41, 0x0F, 0x94, 0xC0, 0x75, 0x0C, 0x84,
            0xD2,
        ],
    },
    Site { name: "ENTITY_ID", rva: 0x9E_A87D, bytes: &[0xC1, 0xE2, 0x05, 0x81, 0xE2, 0, 0, 0xC0, 0xFF, 0x41, 0x09, 0xD1] },
    Site {
        name: "PLACE",
        rva: 0x4DC_3790,
        bytes: &[
            0xC5, 0xF9, 0x6F, 0x01, 0xC5, 0xF9, 0x69, 0xC8, 0xC5, 0xF1, 0x72, 0xE1, 0x10, 0xC5, 0xF8, 0x5B, 0xC9, 0xC5,
            0xF1, 0xC6, 0xC9, 0x03, 0xC4, 0xE2, 0x79, 0x98, 0x0D, 0xE1, 0x64, 0x39, 0x01, 0xC5, 0xF8, 0x29, 0x0A,
        ],
    },
    Site { name: "PLACE_AT", rva: 0x35_01D6, bytes: &[0xC5, 0xF8, 0x28, 0x40, 0x70] },
    Site { name: "HEADING_AT", rva: 0x208_4FB0, bytes: &[0xC5, 0xFA, 0x10, 0x40, 0x44, 0xC5, 0xFA, 0x10, 0x48, 0x54] },
    Site {
        name: "MODEL_AT",
        rva: 0x381_5CB5,
        bytes: &[
            0x48, 0x8B, 0x4F, 0x20, 0x48, 0x85, 0xC9, 0x74, 0x06, 0x48, 0x8B, 0x49, 0x60,
        ],
    },
    Site {
        name: "TRAIN_AT",
        rva: 0x213_BC6E,
        bytes: &[
            0x8A, 0x88, 0x99, 0, 0, 0, 0x80, 0xE1, 0x07, 0x80, 0xF9, 0x05, 0x75, 0x12, 0x8B, 0x80, 0xDC, 0x01, 0, 0, 0x83,
            0xE0, 0xFE, 0x83, 0xF8, 0x0C,
        ],
    },
    Site {
        name: "POPULATION_AT",
        rva: 0x208_4419,
        bytes: &[
            0xB9, 0, 0, 0x38, 0, 0x23, 0x88, 0xE8, 0, 0, 0, 0x81, 0xF9, 0, 0, 0x18, 0, 0x0F, 0x94, 0xC0,
        ],
    },
    Site {
        name: "PLAYER",
        rva: 0x4E5_2874,
        bytes: &[
            0x0F, 0xAF, 0x0D, 0x51, 0xC6, 0xD6, 0x05, 0x48, 0x8B, 0x05, 0x56, 0xC6, 0xD6, 0x05, 0x83, 0xC1, 0x33, 0x66,
            0x83, 0x3C, 0x48, 0xFF, 0x75, 0x03, 0x31, 0xC0, 0xC3, 0x48, 0x8B, 0x05, 0x52, 0xC6, 0xD6, 0x05, 0x48, 0x83,
            0xB8, 0x30, 0x03, 0, 0, 0, 0x0F, 0x95, 0xC0,
        ],
    },
    Site {
        name: "HURT",
        rva: 0x4E2_3950,
        bytes: &[
            0x81, 0xE1, 0xFF, 0xFF, 0x01, 0, 0x81, 0xF9, 0xFF, 0xFF, 0x01, 0, 0x74, 0x0C, 0x48, 0x8B, 0x05, 0x73, 0xF8,
            0xE0, 0x02, 0x0F, 0xB6, 0x04, 0x08, 0xC3,
        ],
    },
    Site { name: "DEAD", rva: 0x4E2_3929, bytes: &[0x83, 0xC0, 0xFB, 0x83, 0xF8, 0x02, 0x0F, 0x92, 0xC0] },
    Site {
        name: "RIDE",
        rva: 0x4DD_7554,
        bytes: &[
            0x0F, 0xAF, 0x0D, 0x71, 0x79, 0xDE, 0x05, 0x48, 0x8B, 0x05, 0x76, 0x79, 0xDE, 0x05, 0x83, 0xC1, 0x47, 0x0F,
            0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0, 0, 0x74, 0x17, 0x48, 0x8B, 0x0D, 0x70, 0x79, 0xDE, 0x05, 0x48,
            0x0F, 0xAF, 0x81, 0x78, 0x04, 0, 0, 0x48, 0x03, 0x81, 0x70, 0x04, 0, 0, 0xC3,
        ],
    },
    Site {
        name: "RIDE_AT",
        rva: 0x4DD_7519,
        bytes: &[
            0x48, 0x85, 0xC0, 0x74, 0x0F, 0xF6, 0x40, 0x10, 0x20, 0x74, 0x09, 0x48, 0x8B, 0x80, 0x98, 0x08, 0, 0, 0xEB,
            0x02,
        ],
    },
    Site {
        name: "SEATS",
        rva: 0x4EB_3780,
        bytes: &[
            0xB8, 0x11, 0x05, 0, 0, 0x48, 0x8D, 0x15, 0x24, 0xBC, 0xD0, 0x05, 0xC4, 0xE2, 0x78, 0xF7, 0xC1, 0x4C, 0x69,
            0xC0, 0x38, 0x02, 0, 0, 0x41, 0x8B, 0x44, 0x10, 0x14, 0x85, 0xC0, 0x74, 0x41, 0x4C, 0x01, 0xC2, 0x44, 0x0F,
            0xB6, 0x42, 0x77, 0x41, 0x81, 0xF8, 0xFF, 0, 0, 0, 0x74, 0x30, 0x81, 0xE1, 0xFF, 0xFF, 0x01, 0, 0x4C, 0x8B,
            0x4A, 0x20, 0x0F, 0xAF, 0xC1, 0x44, 0x01, 0xC0, 0x41, 0x0F, 0xB7, 0x04, 0x41, 0x48, 0x3D, 0xFF, 0xFF, 0, 0,
            0x74, 0x13, 0x48, 0x8B, 0x4A, 0x30, 0x41, 0xC1, 0xE0, 0x04, 0x4A, 0x0F, 0xAF, 0x44, 0x01, 0x08, 0x4A, 0x03,
            0x04, 0x01,
        ],
    },
    Site {
        name: "SEAT_AT",
        rva: 0x4DB_6390,
        bytes: &[
            0x83, 0xFA, 0x0F, 0x77, 0x5F, 0x89, 0xD0, 0x8B, 0x54, 0x81, 0x44, 0x48, 0x81, 0xFA, 0xFF,
        ],
    },
    Site { name: "SEAT_NUMBER", rva: 0x4AA_E92C, bytes: &[0xFF, 0xC7] },
];
/// Whether a car is a wreck.
const WRECK_SITES: [Site; 2] = [
    Site {
        name: "WRECK",
        rva: 0x4DB_7A24,
        bytes: &[
            0x0F, 0xAF, 0x0D, 0xB9, 0x65, 0xE0, 0x05, 0x48, 0x8B, 0x05, 0xBE, 0x65, 0xE0, 0x05, 0xFF, 0xC1, 0x0F, 0xB7,
            0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0, 0, 0x74, 0x11, 0x48, 0x8B, 0x0D, 0xB9, 0x65, 0xE0, 0x05, 0x48, 0x0F,
            0xAF, 0x41, 0x18, 0x48, 0x03, 0x41, 0x10, 0xC3,
        ],
    },
    Site { name: "WRECK_AT", rva: 0x43_768B, bytes: &[0x40, 0x8A, 0xB0, 0x22, 0x02, 0, 0, 0x40, 0x80, 0xE6, 0x01] },
];
/// `(entity, out handle, 2 make one or 0 only one there is)`, and the table they are made in: with it
/// full the title stops the game.
const MAKE_HANDLE: usize = 0x2A_6520;
const HANDLE_SITES: [Site; 2] = [
    Site {
        name: "MAKE_HANDLE",
        rva: 0x2A_6520,
        bytes: &[
            0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x38, 0xC5, 0xF8, 0x57, 0xC0, 0x48, 0x89, 0xD6, 0x48, 0x89,
            0xCF, 0xC5, 0xF8, 0x29, 0x44, 0x24, 0x20, 0x41, 0x83, 0xF8, 0x02,
        ],
    },
    Site {
        name: "HANDLES",
        rva: 0xD3_BB32,
        bytes: &[
            0x48, 0x8B, 0x0D, 0x67, 0xC9, 0xBB, 0x08, 0x49, 0xB8, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0x48, 0x8B, 0x41,
            0x20, 0x3D, 0xFE, 0xFF, 0xFF, 0, 0x0F, 0x84, 0x9D, 0,
        ],
    },
];
/// `(handle)` -> the entity.
const RESOLVE: usize = 0xC5_1680;
const RESOLVE_SITES: [Site; 1] = [
    Site {
        name: "RESOLVE",
        rva: 0xC5_1680,
        bytes: &[
            0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48,
        ],
    },
];
/// The records of what is being deleted.
const RECORD_SITES: [Site; 5] = [
    Site {
        name: "PED_RECORD",
        rva: 0x4E5_9164,
        bytes: &[
            0x0F, 0xAF, 0x0D, 0x61, 0x5D, 0xD6, 0x05, 0x48, 0x8B, 0x05, 0x66, 0x5D, 0xD6, 0x05, 0x83, 0xC1, 0x12, 0x0F,
            0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0, 0, 0x74, 0x17, 0x48, 0x8B, 0x0D, 0x60, 0x5D, 0xD6, 0x05, 0x48,
            0x0F, 0xAF, 0x81, 0x28, 0x01, 0, 0, 0x48, 0x03, 0x81, 0x20, 0x01, 0, 0, 0xC3,
        ],
    },
    Site { name: "PED_QUEUED", rva: 0x24A_5EEE, bytes: &[0xF0, 0x0F, 0xBA, 0x68, 0x14, 0, 0x72, 0x7F] },
    Site {
        name: "CAR_RECORD",
        rva: 0x4DB_6354,
        bytes: &[
            0x0F, 0xAF, 0x0D, 0x89, 0x7C, 0xE0, 0x05, 0x48, 0x8B, 0x05, 0x8E, 0x7C, 0xE0, 0x05, 0x83, 0xC1, 0x0D, 0x0F,
            0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0, 0, 0x74, 0x17, 0x48, 0x8B, 0x0D, 0x88, 0x7C, 0xE0, 0x05, 0x48,
            0x0F, 0xAF, 0x81, 0xD8, 0, 0, 0, 0x48, 0x03, 0x81, 0xD0, 0, 0, 0, 0xC3,
        ],
    },
    Site { name: "CAR_REMOVING", rva: 0x236_3D4C, bytes: &[0x44, 0x8B, 0xB8, 0xA0, 0x06, 0, 0, 0x41, 0xF6, 0xC7, 0x0A] },
    Site { name: "CAR_QUEUED", rva: 0x9E_A7F8, bytes: &[0xF0, 0x0F, 0xBA, 0xA8, 0xA4, 0x06, 0, 0, 0] },
];
/// A car's look, and the list of the presets as the command looks one up.
const LOOK_SITES: [Site; 5] = [
    Site {
        name: "LOOK",
        rva: 0x4E6_8164,
        bytes: &[
            0x0F, 0xAF, 0x0D, 0x79, 0x5E, 0xD5, 0x05, 0x48, 0x8B, 0x05, 0x7E, 0x5E, 0xD5, 0x05, 0x83, 0xC1, 0x1E, 0x0F,
            0xB7, 0x04, 0x48, 0x48, 0x3D, 0xFF, 0xFF, 0, 0, 0x74, 0x17, 0x48, 0x8B, 0x0D, 0x78, 0x5E, 0xD5, 0x05, 0x48,
            0x0F, 0xAF, 0x81, 0xE8, 0x01, 0, 0, 0x48, 0x03, 0x81, 0xE0, 0x01, 0, 0, 0xC3,
        ],
    },
    Site {
        name: "PRESET_AT",
        rva: 0x381_5DC3,
        bytes: &[
            0xE8, 0x88, 0x23, 0x65, 0x01, 0x49, 0x89, 0xC6, 0x39, 0xA8, 0xE4, 0x02, 0, 0,
        ],
    },
    Site {
        name: "PRESETS",
        rva: 0x381_5BE0,
        bytes: &[
            0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x78, 0x48, 0x8B,
            0x2D, 0x21, 0xD3, 0x10, 0x07, 0x48, 0x89, 0xCF, 0x4C, 0x89, 0xCE, 0x89, 0xD3, 0x48, 0x85, 0xED, 0x0F, 0x94,
            0xC0, 0x45,
        ],
    },
    Site {
        name: "PRESET_LIST",
        rva: 0x381_5C13,
        bytes: &[
            0x80, 0x7D, 0x20, 0x01, 0x75, 0x06, 0x80, 0x7D, 0x21, 0x01, 0x75, 0x3D, 0x8B, 0x45, 0x14, 0x48, 0x85, 0xC0,
            0x0F, 0x84, 0xA4, 0, 0, 0, 0x48, 0x8B, 0x4D, 0x18, 0x4C, 0x8B, 0x25, 0x8A, 0xE2, 0x36, 0x07, 0x48, 0xC1, 0xE0,
            0x02, 0x31, 0xD2, 0x44, 0x8B, 0x0C, 0x11, 0x4F, 0x8D, 0x2C, 0x0C, 0x4D, 0x85,
        ],
    },
    Site {
        name: "PRESET_MODEL",
        rva: 0x381_5CAA,
        bytes: &[
            0x41, 0x80, 0x7D, 0x19, 0x01, 0x75, 0x1E, 0x49, 0x8B, 0x45, 0x28, 0x48, 0x8B, 0x4F, 0x20, 0x48, 0x85, 0xC9,
            0x74, 0x06, 0x48, 0x8B, 0x49, 0x60, 0xEB, 0x02, 0x31, 0xC9, 0x48, 0x39, 0xC8,
        ],
    },
];
const PAINT_SITES: [Site; 5] = [
    Site {
        name: "ITEMS",
        rva: 0x3D1_E492,
        bytes: &[
            0x48, 0x8B, 0x05, 0x1F, 0x5A, 0xE6, 0x06, 0x48, 0x85, 0xC0, 0x41, 0x0F, 0x94, 0xC0,
        ],
    },
    Site { name: "ITEMS_AT", rva: 0x3D1_E4CC, bytes: &[0x4C, 0x8B, 0x15, 0xED, 0x59, 0xE6, 0x06] },
    Site {
        name: "ITEM_KNOWN",
        rva: 0x4AA_DD43,
        bytes: &[
            0x48, 0x85, 0xC9, 0x74, 0x42, 0x80, 0x79, 0x19, 0x01, 0x75, 0x3C, 0x48, 0x8B,
        ],
    },
    Site {
        name: "ITEMS_OF",
        rva: 0x124_4DE3,
        bytes: &[
            0x44, 0x8B, 0xB0, 0x04, 0x03, 0, 0, 0x4D, 0x85, 0xF6, 0x74, 0x3D, 0x4C, 0x8B, 0xB8, 0x08, 0x03, 0, 0,
        ],
    },
    Site { name: "ITEM_SLOT", rva: 0x124_4E09, bytes: &[0x49, 0x8B, 0x45, 0x10, 0x8B, 0x48, 0x0C, 0xE8] },
];
/// The caps' setters, for where the caps are.
const CAP_SITES: [Site; 2] = [
    Site { name: "TRAFFIC_CAP", rva: 0x310_9200, bytes: &[0xC5, 0xFA, 0x11, 0x05, 0x14, 0xEB, 0x39, 0x07, 0xC3] },
    Site { name: "PEOPLE_CAP", rva: 0x3B6_E4A8, bytes: &[0xC5, 0xFA, 0x11, 0x05, 0xA8, 0x36, 0x1C, 0x03, 0xC3] },
];

/// Where the title keeps what is read here.
#[derive(Clone, Copy)]
struct Places {
    /// The pointers to the pools.
    people: usize,
    vehicles: usize,
    ped_parts: Parts,
    car_parts: Parts,
    /// The seats' part, described apart.
    seats: usize,
    /// How hurt each person is, a byte by slot.
    hurt: usize,
    handles: usize,
    make_handle: usize,
    resolve: usize,
    presets: usize,
    items: usize,
    entries: usize,
    traffic_cap: usize,
    people_cap: usize,
}

impl Places {
    fn at(base: usize) -> Places {
        Places {
            people: base + 0xABB_E7D8,
            vehicles: base + 0xABB_E7D0,
            ped_parts: Parts { stride: base + 0xABB_EECC, map: base + 0xABB_EED8, parts: base + 0xABB_EEE8 },
            car_parts: Parts { stride: base + 0xABB_DFE4, map: base + 0xABB_DFF0, parts: base + 0xABB_E000 },
            seats: base + 0xABB_F3B0 + 2 * 0x238,
            hurt: base + 0x7C3_31D8,
            handles: base + 0x98F_84A0,
            make_handle: base + MAKE_HANDLE,
            resolve: base + RESOLVE,
            presets: base + 0xA92_2F18,
            items: base + 0xAB8_3EB8,
            entries: base + 0xAB8_3EC0,
            traffic_cap: base + 0xA4A_7D1C,
            people_cap: base + 0x6D3_1B58,
        }
    }
}

const PLAYER_PART: u32 = 0x33;
const RIDE_PART: u32 = 0x47;
const PED_RECORD_PART: u32 = 0x12;
const CAR_RECORD_PART: u32 = 0xD;
const WRECK_PART: u32 = 1;
const LOOK_PART: u32 = 0x1E;

fn pointer(at: usize) -> Option<usize> {
    read::<usize>(at).filter(|p| (0x1_0000..0x7FFF_FFFF_0000).contains(p))
}

/// The table of what the entities of one kind have: a row by slot, a column for each part.
#[derive(Clone, Copy)]
struct Parts {
    stride: usize,
    map: usize,
    parts: usize,
}

/// One column of [`Parts`], read once for all the entities of a look.
#[derive(Clone, Copy)]
struct Column {
    map: usize,
    stride: usize,
    column: usize,
    items: usize,
    size: usize,
}

impl Parts {
    /// `None` when the part cannot hold `need` bytes, or nothing is there yet.
    fn column(&self, column: u32, need: usize) -> Option<Column> {
        let stride = read::<u32>(self.stride).filter(|&s| s > column && s <= 0x400)?;
        let at = pointer(self.parts)? + column as usize * 16;
        let size = read::<usize>(at + 8).filter(|s| (need..=0x10_0000).contains(s))?;
        Some(Column { map: pointer(self.map)?, stride: stride as usize, column: column as usize, items: pointer(at)?, size })
    }
}

impl Column {
    fn of(&self, slot: usize) -> Option<usize> {
        let i = read::<u16>(self.map + (slot * self.stride + self.column) * 2).filter(|&i| i != u16::MAX)?;
        Some(self.items + i as usize * self.size)
    }
}

/// The part of a car that says who sits where.
fn seats_column(at: usize) -> Option<Column> {
    let stride = read::<u32>(at + 0x14).filter(|&s| s != 0 && s <= 0x400)? as usize;
    let column = read::<u8>(at + 0x77).filter(|&c| c != 0xFF)? as usize;
    let parts = pointer(at + 0x30)? + column * 16;
    let size = read::<usize>(parts + 8).filter(|s| (0xC4..=0x10_0000).contains(s))?;
    Some(Column { map: pointer(at + 0x20)?, stride, column, items: pointer(parts)?, size })
}

/// Who sits on each seat, as slot and generation; the first is the seat scripts call -1.
fn riders(seats: &Column, slot: usize) -> Option<[u32; 16]> {
    read::<[u32; 16]>(seats.of(slot)? + 0x40 + 0x44)
}

const NOBODY: u32 = 0x1_FFFF;

/// An entity's id as the seats have it.
fn as_rider(id: u32) -> u32 {
    (id & 0x1_FFFF) | (id >> 22) << 17
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Person,
    Vehicle,
}

impl Kind {
    fn bits(self) -> u32 {
        match self {
            Kind::Person => 3 << 17,
            Kind::Vehicle => 2 << 17,
        }
    }
}

/// The most places a pool is looked at in.
const MOST_SLOTS: usize = 8192;

/// One of the game's entity pools.
struct Pool {
    kind: Kind,
    items: usize,
    size: usize,
    slots: usize,
    flags: usize,
    mask: u32,
}

impl Pool {
    fn read(at: usize, kind: Kind) -> Option<Pool> {
        let pool = pointer(at)?;
        let p = Pool {
            kind,
            items: pointer(pool)?,
            size: read::<u32>(pool + 8)? as usize,
            slots: read::<u32>(pool + 12)? as usize,
            flags: pointer(pool + 0x28)?,
            mask: read::<u32>(pool + 0x30)?,
        };
        ((0xF0..=0x1_0000).contains(&p.size) && p.slots <= MOST_SLOTS && p.mask != 0).then_some(p)
    }

    /// What is in `slot`, with where it says it is, if it is whole.
    fn taken(&self, slot: usize, flags: u32) -> Option<Raw> {
        if flags & self.mask != self.mask {
            return None;
        }
        let at = self.items + slot * self.size;
        // From its place (+0x70) to its id (+0x9C).
        let w = read::<[u32; 12]>(at + 0x70)?;
        let id = self.kind.bits() | slot as u32 | (flags << 5) & 0xFFC0_0000;
        (w[11] == id).then(|| Raw { kind: self.kind, at, id, slot, pos: place([w[0], w[1], w[2], w[3]]), ride: 0, d2: 0.0 })
    }

    fn in_slot(&self, slot: usize) -> Option<Raw> {
        (slot < self.slots).then(|| read::<u32>(self.flags + slot * 4)).flatten().and_then(|f| self.taken(slot, f))
    }

    /// The one with this id, if it is still there.
    fn by_id(&self, id: u32) -> Option<Raw> {
        self.in_slot(id as usize & 0x1_FFFF).filter(|r| r.id == id)
    }

    fn rider(&self, rider: u32) -> Option<Raw> {
        self.in_slot(rider as usize & 0x1_FFFF).filter(|r| as_rider(r.id) == rider)
    }

    fn each(&self, mut f: impl FnMut(Raw)) -> Option<()> {
        for first in (0..self.slots).step_by(32) {
            let at = self.flags + first * 4;
            let n = (self.slots - first).min(32);
            let flags = if n == 32 {
                read::<[u32; 32]>(at)?
            } else {
                let mut last = [0u32; 32];
                for (i, l) in last[..n].iter_mut().enumerate() {
                    *l = read::<u32>(at + i * 4)?;
                }
                last
            };
            flags[..n].iter().enumerate().filter_map(|(i, &fl)| self.taken(first + i, fl)).for_each(&mut f);
        }
        Some(())
    }
}

/// A place as an entity keeps it: metres in a cell of 32, and the cell. `None`: nowhere of its own.
fn place(w: [u32; 4]) -> Option<[f32; 3]> {
    let (cx, cy) = (w[3] as i16, (w[3] >> 16) as i16);
    let p = [f32::from_bits(w[0]) + 32.0 * cx as f32, f32::from_bits(w[1]) + 32.0 * cy as f32, f32::from_bits(w[2])];
    (cx != i16::MIN && cy != i16::MIN && p.iter().all(|v| v.is_finite())).then_some(p)
}

/// An entity of a pool, before anything is asked of the title about it.
#[derive(Clone, Copy, Debug)]
struct Raw {
    kind: Kind,
    at: usize,
    id: u32,
    slot: usize,
    pos: Option<[f32; 3]>,
    /// The vehicle a person is in, 0: on foot.
    ride: usize,
    d2: f32,
}

impl Raw {
    /// The type of population, as the entity has it: 1 to 5 the game's own, 6 and 7 a script's (the
    /// title's own test of a mission entity), 8 its tools'.
    fn population(&self) -> u8 {
        read::<u32>(self.at + 0xE8).map_or(0, |w| (w >> 18 & 0xF) as u8)
    }

    fn info(&self) -> Option<usize> {
        pointer(self.at + 0x20)
    }

    fn model(&self) -> Option<u64> {
        read::<u64>(self.info()? + 0x60).filter(|&m| m != 0)
    }

    /// Trains are made of parts the game counts together: one is never taken away.
    fn train(&self) -> bool {
        self.info().is_none_or(|i| match (read::<u8>(i + 0x99), read::<u32>(i + 0x1DC)) {
            (Some(kind), Some(what)) => kind & 7 != 5 || what & !1 == 0xC,
            _ => true,
        })
    }
}

fn ambient(population: u8) -> bool {
    (1..=5).contains(&population)
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

// ---- what is near -------------------------------------------------------------------------------

/// One of the game's people or vehicles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    pub handle: Entity,
    /// The engine's own id, the same for as long as the entity lives.
    pub id: u32,
    pub kind: Kind,
    pub model: u64,
    /// Someone seated is where the vehicle is, as `GET_ENTITY_COORDS` has it.
    pub pos: [f32; 3],
    /// Degrees, 0 to 360.
    pub heading: f32,
    /// Made by a script or by us: not the game's own street.
    pub mission: bool,
    pub player: bool,
    /// A dead person, a wrecked vehicle.
    pub dead: bool,
    /// Part of a train: not to be shared as a car.
    pub train: bool,
    /// Where a person sits.
    pub ride: Option<Ride>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    pub vehicle: Entity,
    /// As scripts number them: -1 the driver.
    pub seat: i32,
}

/// The most of each kind given, the nearest first.
pub const MOST_NEAR: usize = 400;

/// One look at both pools: what is within the radius, the nearest first.
struct Look {
    people: Pool,
    vehicles: Pool,
    near: Vec<Raw>,
}

// ---- taking away --------------------------------------------------------------------------------

/// Left alone for this long after they are first seen: their maker may not be done with them, and a
/// driver may not be seated yet.
const SETTLED_MS: u64 = 1_500;
/// Asked for in one call, and in a minute: where a post is filled again at once, taking away goes on
/// for ever.
const ASKED_MOST: usize = 6;
const ASKED_A_MINUTE: usize = 600;
const ASK_AGAIN_MS: u64 = 250;
const TRIES: u32 = 4;
/// A removal under way is waited for this long, never asked for again.
const LEAVING_MS: u64 = 10_000;

/// One that was asked to go.
#[derive(Clone, Copy, Debug)]
struct Doomed {
    handle: Entity,
    kind: Kind,
    id: u32,
    tries: u32,
    since: u64,
    next: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaving {
    /// Not on its way out: may be asked for.
    No,
    Yes,
    /// It has no record: being torn down, or never had one. Asking would write through nothing.
    Unknown,
}

// ---- how many the game makes --------------------------------------------------------------------

/// Another player's game fills the street for this long before ours stops its parked cars and trains.
const EMPTY_AFTER_MS: u64 = 3_000;
const EMPTY_AGAIN_MS: u64 = 60_000;
/// The caps are said again: a script may have put one back.
const CAPS_AGAIN_MS: u64 = 5_000;
/// The whole map: always the same box, which the title then knows for the same switch (its list of
/// them is short).
const MAP_MIN: [f32; 3] = [-30_000.0, -30_000.0, -2_000.0];
const MAP_MAX: [f32; 3] = [30_000.0, 30_000.0, 5_000.0];

/// What was changed of the game's own making.
#[derive(Default)]
struct Making {
    /// The caps as the game had them, while ours are in place, and what ours are.
    people: Option<(f32, f32)>,
    traffic: Option<(f32, f32)>,
    /// The one of those that drive about as the game had it, while they have their own.
    roads: Option<f32>,
    said: u64,
    none_since: Option<u64>,
    /// When the parked cars, trains, boats and patrols were last turned off.
    off: Option<u64>,
}

/// The paint's two places on a car.
const PAINT_SLOTS: [u32; 2] = [0xFDB5_08CB, 0x9685_3611];
const MOST_ITEMS: usize = 256;

pub struct Crowd {
    /// For the title's lock; `None` only in the tests.
    base: Option<usize>,
    places: Places,
    near: bool,
    wrecks: bool,
    handles: bool,
    resolve: bool,
    records: bool,
    looks: bool,
    paints: bool,
    caps: bool,
    clock: Instant,
    /// When each of the game's own near us was first and last seen, by id.
    seen: HashMap<u32, (u64, u64)>,
    doomed: Vec<Doomed>,
    asked: VecDeque<u64>,
    making: Making,
}

impl Crowd {
    /// The image at `base`, `size` bytes, checked site by site.
    pub fn at(base: usize, size: usize) -> Crowd {
        let good = |sites: &[Site], what: &str| {
            let bad = sites.iter().find(|s| s.rva + s.bytes.len() > size || !same(base + s.rva, s.bytes));
            if let Some(s) = bad {
                tracing::warn!("online: {} is not what build 1.0.2.1 has there: {what} off", s.name);
            }
            bad.is_none()
        };
        let looks = good(&LOOK_SITES, "the look of the traffic");
        Crowd {
            base: Some(base),
            places: Places::at(base),
            near: good(&NEAR_SITES, "the people and cars of the streets"),
            wrecks: good(&WRECK_SITES, "telling a wreck"),
            handles: good(&HANDLE_SITES, "naming the people of the streets"),
            resolve: good(&RESOLVE_SITES, "finding an entity"),
            records: good(&RECORD_SITES, "taking the game's own people away"),
            looks,
            paints: looks && good(&PAINT_SITES, "the paint of the traffic"),
            caps: good(&CAP_SITES, "reading the caps of the streets"),
            clock: Instant::now(),
            seen: HashMap::new(),
            doomed: Vec::new(),
            asked: VecDeque::new(),
            making: Making::default(),
        }
    }

    /// Whether [`Crowd::near`] can answer.
    pub fn sees(&self) -> bool {
        self.near && self.handles
    }

    /// Whether [`Crowd::clear`] can take anything away.
    pub fn clears(&self) -> bool {
        self.sees() && self.resolve && self.records
    }

    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    /// The title's function at `at`, guarded; `None` if it faulted.
    fn call(&self, at: usize, args: &[u64]) -> Option<u64> {
        let base = self.base.unwrap_or(0);
        guarded(base, at - base, args)
    }

    /// The title's lock, which its commands run under; `Err`: no lock, nothing may be read.
    fn hold(&mut self) -> Result<Option<Held>, ()> {
        let Some(base) = self.base else { return Ok(None) };
        let held = Held::take(base);
        if held.is_none() {
            (self.near, self.looks, self.paints) = (false, false, false);
            tracing::warn!("online: the title's lock is not to be had: the people and cars of the streets off");
        }
        held.map(Some).ok_or(())
    }

    fn look(&self, around: [f32; 3], radius: f32) -> Option<Look> {
        if !around.iter().all(|v| v.is_finite()) || !radius.is_finite() {
            return None;
        }
        let people = Pool::read(self.places.people, Kind::Person)?;
        let vehicles = Pool::read(self.places.vehicles, Kind::Vehicle)?;
        let rides = self.places.ped_parts.column(RIDE_PART, 0x8A0);
        let mut near = Vec::new();
        let mut take = |mut r: Raw| {
            if let Some(d) = r.pos.map(|p| d2(p, around)).filter(|&d| d <= radius * radius) {
                r.d2 = d;
                near.push(r);
            }
        };
        vehicles.each(&mut take)?;
        people.each(|mut r| {
            r.ride = rides.and_then(|c| ride_of(&c, r.slot)).unwrap_or(0);
            if r.ride != 0 {
                r.pos = read::<[u32; 4]>(r.ride + 0x70).and_then(place);
            }
            take(r);
        })?;
        near.sort_by(|a, b| a.d2.total_cmp(&b.d2));
        Some(Look { people, vehicles, near })
    }

    /// The handle scripts know `at` by; `None` when there is none and no room to make one. The lock
    /// is held.
    fn handle(&mut self, at: usize) -> Option<Entity> {
        #[repr(align(16))]
        struct Out(Entity);
        if !self.handles {
            return None;
        }
        // A quarter of the table is left to the game.
        let table = pointer(self.places.handles)?;
        let (most, used) = (read::<u32>(table + 0xC)?, read::<u32>(table + 0x10)?);
        let make = used < most / 4 * 3;
        let mut out = Out([0; 2]);
        let args = [at as u64, out.0.as_mut_ptr() as u64, if make { 2 } else { 0 }];
        if self.call(self.places.make_handle, &args).is_none() {
            self.handles = false;
            tracing::warn!("online: naming one of the street faulted: no more of it");
            return None;
        }
        (out.0[0] != 0).then_some(out.0)
    }

    /// Where the entity of a handle is. The lock is held.
    fn entity(&mut self, e: Entity) -> Option<usize> {
        #[repr(align(16))]
        struct In(Entity);
        if !self.resolve || e[0] == 0 {
            return None;
        }
        let e = In(e);
        let at = self.call(self.places.resolve, &[e.0.as_ptr() as u64]);
        if at.is_none() {
            self.resolve = false;
            tracing::warn!("online: finding an entity faulted: no more of it");
        }
        at.map(|p| p as usize).filter(|&p| p >= 0x1_0000)
    }

    /// The people and vehicles within `radius` of `around`, vehicles first, the nearest first, at
    /// most [`MOST_NEAR`] of each. `None`: it cannot be told now, which is not an empty street. What
    /// is being deleted is left out.
    pub fn near(&mut self, around: [f32; 3], radius: f32) -> Option<Vec<Near>> {
        if !self.sees() {
            return None;
        }
        let _held = self.hold().ok()?;
        let look = self.look(around, radius)?;
        let players = self.places.ped_parts.column(PLAYER_PART, 0);
        let hurt = pointer(self.places.hurt);
        let wrecks = if self.wrecks { self.places.car_parts.column(WRECK_PART, 0x223) } else { None };
        let seats = seats_column(self.places.seats);
        let mut names: HashMap<usize, Entity> = HashMap::new();
        let mut out = Vec::with_capacity(look.near.len().min(2 * MOST_NEAR));
        for kind in [Kind::Vehicle, Kind::Person] {
            let mut n = 0;
            for r in look.near.iter().filter(|r| r.kind == kind) {
                if n == MOST_NEAR {
                    break;
                }
                if self.doomed.iter().any(|d| d.id == r.id) || self.leaving(r) == Leaving::Yes {
                    continue;
                }
                let (Some(model), Some(pos)) = (r.model(), r.pos) else { continue };
                let Some(handle) = self.handle(r.at) else {
                    if self.handles {
                        continue;
                    }
                    return None;
                };
                let ride = match r.ride {
                    0 => None,
                    v => self.seat(v, r, &look.vehicles, seats.as_ref(), &mut names),
                };
                let turned = if r.ride != 0 { r.ride } else { r.at };
                names.insert(r.at, handle);
                n += 1;
                out.push(Near {
                    handle,
                    id: r.id,
                    kind,
                    model,
                    pos,
                    heading: heading(turned).unwrap_or(0.0),
                    mission: r.population() > 5,
                    player: kind == Kind::Person && players.is_some_and(|c| c.of(r.slot).is_some()),
                    dead: match kind {
                        Kind::Person => hurt.and_then(|h| read::<u8>(h + r.slot)).is_some_and(|h| h == 5 || h == 6),
                        Kind::Vehicle => {
                            wrecks.and_then(|c| c.of(r.slot)).and_then(|p| read::<u8>(p + 0x222)).is_some_and(|b| b & 1 != 0)
                        }
                    },
                    train: kind == Kind::Vehicle && r.train(),
                    ride,
                });
            }
        }
        Some(out)
    }

    /// The seat of `r` in the vehicle at `v`.
    fn seat(
        &mut self,
        v: usize,
        r: &Raw,
        vehicles: &Pool,
        seats: Option<&Column>,
        names: &mut HashMap<usize, Entity>,
    ) -> Option<Ride> {
        let slot = read::<u32>(v + 0x9C)? as usize & 0x1_FFFF;
        let there = vehicles.in_slot(slot).filter(|t| t.at == v)?;
        let seat = riders(seats?, there.slot)?.iter().position(|&o| o == as_rider(r.id))? as i32 - 1;
        let vehicle = match names.get(&v) {
            Some(&e) => e,
            None => {
                let e = self.handle(v)?;
                names.insert(v, e);
                e
            }
        };
        Some(Ride { vehicle, seat })
    }

    // ---- taking away ----------------------------------------------------------------------------

    /// Whether the game is already deleting it. Asked a second time for someone it is tearing down,
    /// the title writes through a record that is gone.
    fn leaving(&self, r: &Raw) -> Leaving {
        if !self.records {
            return Leaving::Unknown;
        }
        let (parts, part, need, flags, going) = match r.kind {
            Kind::Person => (&self.places.ped_parts, PED_RECORD_PART, 0x18, 0x10, 6),
            Kind::Vehicle => (&self.places.car_parts, CAR_RECORD_PART, 0x6A8, 0x6A0, 0xA),
        };
        let record = parts.column(part, need).and_then(|c| c.of(r.slot));
        match record.and_then(|at| read::<[u32; 2]>(at + flags)) {
            None => Leaving::Unknown,
            Some([f, queued]) if f & going != 0 || queued & 1 != 0 => Leaving::Yes,
            Some(_) => Leaving::No,
        }
    }

    /// Takes the game's own people and vehicles within `radius` of `around` away, a few a call: to
    /// be called again while more are to go (4 times a second). Never what a script or we made, a
    /// player, a train, a vehicle one of these or of `keep` sits in, nor anyone in such a vehicle.
    /// The people of a vehicle go before it. `keep`: what we share, and the vehicle a player is
    /// getting into or has just left. Returns how many were asked to go.
    pub fn clear(&mut self, around: [f32; 3], radius: f32, keep: &[Entity], command: Command) -> usize {
        self.clear_at(self.now(), around, radius, keep, command)
    }

    fn clear_at(&mut self, now: u64, around: [f32; 3], radius: f32, keep: &[Entity], mut command: Command) -> usize {
        self.settle(now, &mut command);
        if !self.clears() {
            return 0;
        }
        while self.asked.front().is_some_and(|&t| now.saturating_sub(t) >= 60_000) {
            self.asked.pop_front();
        }
        let room = ASKED_MOST.min(ASKED_A_MINUTE - self.asked.len().min(ASKED_A_MINUTE));
        let chosen = self.choose(now, around, radius, keep, room).unwrap_or_default();
        for &(r, handle) in &chosen {
            ask(&mut command, r.kind, handle);
            self.doomed.push(Doomed { handle, kind: r.kind, id: r.id, tries: 1, since: now, next: now + ASK_AGAIN_MS });
            self.asked.push_back(now);
        }
        chosen.len()
    }

    /// Who goes now, with their handles; read under the lock, which is let go before any command.
    fn choose(&mut self, now: u64, around: [f32; 3], radius: f32, keep: &[Entity], room: usize) -> Option<Vec<(Raw, Entity)>> {
        let _held = self.hold().ok()?;
        let look = self.look(around, radius)?;
        let kept: HashSet<usize> = keep.iter().filter_map(|&e| self.entity(e)).collect();
        // One that could not be found is not known to be kept.
        if !self.resolve {
            return None;
        }
        let players = self.places.ped_parts.column(PLAYER_PART, 0)?;
        let seats = seats_column(self.places.seats)?;
        let theirs = |r: &Raw| !ambient(r.population()) || kept.contains(&r.at);
        let person = |r: &Raw| theirs(r) || players.of(r.slot).is_some();
        // Whether a vehicle stays, and whether anyone is in it.
        let vehicle = |r: &Raw| {
            let Some(on) = riders(&seats, r.slot) else { return (true, true) };
            let mut on = on.into_iter().filter(|o| o & NOBODY != NOBODY).peekable();
            let any = on.peek().is_some();
            (theirs(r) || r.train() || on.any(|o| look.people.rider(o).is_none_or(|p| person(&p))), any)
        };
        let mut rides: HashMap<usize, bool> = HashMap::new();
        let mut chosen = Vec::new();
        for r in look.near.iter().filter(|r| ambient(r.population())) {
            let first = self.seen.entry(r.id).or_insert((now, now));
            first.1 = now;
            if now - first.0 < SETTLED_MS || chosen.len() >= room || self.doomed.iter().any(|d| d.id == r.id) {
                continue;
            }
            let stays = match r.kind {
                Kind::Vehicle => {
                    let (stays, any) = vehicle(r);
                    stays || any
                }
                Kind::Person if person(r) => true,
                Kind::Person => {
                    r.ride != 0
                        && *rides.entry(r.ride).or_insert_with(|| {
                            let slot = read::<u32>(r.ride + 0x9C).unwrap_or(NOBODY) as usize & 0x1_FFFF;
                            look.vehicles.in_slot(slot).filter(|v| v.at == r.ride).is_none_or(|v| vehicle(&v).0)
                        })
                }
            };
            if !stays && self.leaving(r) == Leaving::No {
                chosen.push(*r);
            }
        }
        self.seen.retain(|_, s| now - s.1 <= 3_000);
        Some(chosen.into_iter().filter_map(|r| self.handle(r.at).map(|e| (r, e))).collect())
    }

    /// Those asked to go: asked for again while the game leaves them, then given back to it, since
    /// what the delete marked as a script's no one else would ever take away.
    fn settle(&mut self, now: u64, command: &mut Command) {
        if self.doomed.iter().all(|d| now < d.next) {
            return;
        }
        let mut due = Vec::new();
        {
            let Ok(_held) = self.hold() else {
                self.doomed.clear();
                return;
            };
            let pools = [(Kind::Person, self.places.people), (Kind::Vehicle, self.places.vehicles)]
                .map(|(kind, at)| Pool::read(at, kind));
            let doomed = std::mem::take(&mut self.doomed);
            for mut d in doomed {
                if now < d.next {
                    self.doomed.push(d);
                    continue;
                }
                let there = match d.kind {
                    Kind::Person => &pools[0],
                    Kind::Vehicle => &pools[1],
                };
                let Some(r) = there.as_ref().and_then(|p| p.by_id(d.id)) else { continue };
                if self.leaving(&r) != Leaving::No {
                    if now - d.since < LEAVING_MS {
                        d.next = now + ASK_AGAIN_MS;
                        self.doomed.push(d);
                    }
                    continue;
                }
                due.push(d);
            }
        }
        for mut d in due {
            if d.tries < TRIES {
                ask(command, d.kind, d.handle);
                (d.tries, d.next) = (d.tries + 1, now + ASK_AGAIN_MS);
                self.doomed.push(d);
            } else {
                run(command, SET_MISSION, &[d.handle[0], d.handle[1], 0, 0]);
                let mut handle = d.handle;
                run(command, NO_LONGER_NEEDED, &[handle.as_mut_ptr() as u64]);
            }
        }
    }

    // ---- how many the game makes ----------------------------------------------------------------

    /// How many people, parked vehicles and vehicles that drive about the game makes of its own, from
    /// 0.0 (none) to 1.0 (as many as it likes), once a frame. It takes nobody away: [`Crowd::clear`]
    /// does, while this is at 0. At 1.0 all is as it was.
    pub fn populate(&mut self, people: f32, traffic: f32, roads: f32, command: Command) {
        self.populate_at(self.now(), people, traffic, roads, command);
    }

    fn populate_at(&mut self, now: u64, people: f32, traffic: f32, roads: f32, mut command: Command) {
        let share = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 };
        let (people, traffic) = (share(people), share(traffic));
        let roads = share(roads).min(traffic);
        self.settle(now, &mut command);
        if people < 1.0 {
            for i in [PED_DENSITY, SCENARIO_DENSITY, WANDERING_DENSITY] {
                run(&mut command, i, &[f32_cell(people)]);
            }
        }
        if roads < 1.0 {
            for i in [VEHICLE_DENSITY, RANDOM_DENSITY, ROADS_DENSITY] {
                run(&mut command, i, &[f32_cell(roads)]);
            }
        }
        if traffic < 1.0 {
            run(&mut command, PARKED_DENSITY, &[f32_cell(traffic)]);
        }
        // What is set for a frame is lost if the game starts its frame after us; the caps are not.
        let again = now.saturating_sub(self.making.said) >= CAPS_AGAIN_MS;
        if again {
            self.making.said = now;
        }
        let known = |at: usize| {
            let cap = if self.caps { read::<f32>(at) } else { None };
            cap.filter(|c| *c > 0.0 && *c <= 10.0).unwrap_or(1.0)
        };
        let (people_at, traffic_at) = (self.places.people_cap, self.places.traffic_cap);
        cap(&mut self.making.people, people, again, PEOPLE_CAP, || known(people_at), &mut command);
        let was = self.making.roads.unwrap_or_else(|| known(traffic_at));
        cap(&mut self.making.traffic, traffic, again, TRAFFIC_CAP, || was, &mut command);
        // No command sets the cap of those that drive about alone.
        if self.caps {
            let want = if roads < traffic {
                self.making.roads = Some(was);
                Some(was * roads)
            } else {
                self.making.roads.take().map(|was| was * traffic)
            };
            if let Some(want) = want.filter(|w| read::<f32>(traffic_at) != Some(*w)) {
                crate::engine::write_f32(traffic_at, want);
            }
        }

        if traffic > 0.0 {
            self.making.none_since = None;
            if self.making.off.take().is_some() {
                parked_and_random(&mut command, true);
            }
        } else {
            let since = *self.making.none_since.get_or_insert(now);
            let due = match self.making.off {
                None => now - since >= EMPTY_AFTER_MS,
                Some(last) => now - last >= EMPTY_AGAIN_MS,
            };
            if due {
                self.making.off = Some(now);
                parked_and_random(&mut command, false);
            }
        }
    }

    // ---- the look of a car ----------------------------------------------------------------------

    /// The car's entity and the part with its look. The lock is held.
    fn look_of(&mut self, vehicle: Entity) -> Option<(usize, usize)> {
        let at = self.entity(vehicle)?;
        if read::<u8>(at + 0x30)? != 2 {
            return None;
        }
        let slot = read::<u32>(at + 0x9C)? as usize & 0x1_FFFF;
        Some((at, self.places.car_parts.column(LOOK_PART, 0x310)?.of(slot)?))
    }

    /// The variant a vehicle was made in: its paint and its parts, as the game's own list names it.
    pub fn preset(&mut self, vehicle: Entity) -> Option<u32> {
        if !self.looks {
            return None;
        }
        let _held = self.hold().ok()?;
        let (_, look) = self.look_of(vehicle)?;
        read::<u32>(look + 0x2E4).filter(|&p| p != 0 && p != u32::MAX)
    }

    /// Makes a copy the same variant; for one just made, standing and empty (it puts parts back and
    /// turns a siren off). `false`: not a preset of this vehicle's model, for which the game would
    /// put on another, or the vehicle has no look yet. Whether it took is for [`Crowd::preset`] to
    /// say, next time.
    pub fn apply_preset(&mut self, vehicle: Entity, preset: u32, command: Command) -> bool {
        if !self.looks || preset == 0 {
            return false;
        }
        {
            let Ok(_held) = self.hold() else { return false };
            let Some((at, look)) = self.look_of(vehicle) else { return false };
            if read::<u32>(look + 0x2E4) == Some(preset) {
                return true;
            }
            let model = pointer(at + 0x20).and_then(|i| read::<u64>(i + 0x60)).filter(|&m| m != 0);
            let theirs = entry(self.places.presets, self.places.entries, preset).and_then(|e| read::<u64>(e + 0x28));
            if model.is_none() || model != theirs {
                return false;
            }
        }
        let mut command = command;
        run(&mut command, APPLY_PRESET, &[vehicle[0], vehicle[1], preset as u64])
    }

    /// The items in a car's two paint places, 0: none. Only one repainted since it was made has
    /// others than its preset's.
    pub fn paint(&mut self, vehicle: Entity) -> Option<[u32; 2]> {
        if !self.paints {
            return None;
        }
        let _held = self.hold().ok()?;
        let (_, look) = self.look_of(vehicle)?;
        painted(look)
    }

    /// Paints a copy the same, after its preset. An item that is not a paint of the game's own list
    /// for that place is not put on; `false` if one was not.
    pub fn apply_paint(&mut self, vehicle: Entity, paint: [u32; 2], command: Command) -> bool {
        if !self.paints {
            return false;
        }
        let have = {
            let Ok(_held) = self.hold() else { return false };
            // Without this part the command reads through nothing, with the lock held.
            let Some(have) = self.look_of(vehicle).and_then(|(_, look)| painted(look)) else { return false };
            let known = |item: u32, slot: u32| {
                let e = entry(self.places.items, self.places.entries, item);
                e.and_then(|e| pointer(e + 0x10)).and_then(|m| read::<u32>(m + 0xC)) == Some(slot)
            };
            if (0..2).any(|i| paint[i] != 0 && !known(paint[i], PAINT_SLOTS[i])) {
                return false;
            }
            have
        };
        let mut command = command;
        let mut done = true;
        for (want, has) in paint.into_iter().zip(have).filter(|(want, has)| *want != 0 && want != has) {
            if has != 0 {
                done &= run(&mut command, UNFIT_ITEM, &[vehicle[0], vehicle[1], has as u64]);
            }
            done &= run(&mut command, FIT_ITEM, &[vehicle[0], vehicle[1], want as u64]);
        }
        done
    }
}

/// The vehicle a person is in.
fn ride_of(rides: &Column, slot: usize) -> Option<usize> {
    let part = rides.of(slot)?;
    if read::<u32>(part + 0x10)? & 0x20 == 0 {
        return None;
    }
    pointer(part + 0x898)
}

/// As `GET_ENTITY_HEADING` has it.
fn heading(at: usize) -> Option<f32> {
    let (y, x) = (read::<f32>(at + 0x44)?, read::<f32>(at + 0x54)?);
    let h = y.atan2(x).to_degrees();
    h.is_finite().then_some(if h < 0.0 { h + 360.0 } else { h })
}

fn ask(command: &mut Command, kind: Kind, handle: Entity) {
    run(command, SET_MISSION, &[handle[0], handle[1], 1, 1]);
    let mut handle = handle;
    let delete = if kind == Kind::Person { DELETE_PED } else { DELETE_VEHICLE };
    run(command, delete, &[handle.as_mut_ptr() as u64]);
}

/// Keeps one cap at `share` of what the game had it at, or puts that back.
fn cap(kept: &mut Option<(f32, f32)>, share: f32, again: bool, i: Id, known: impl Fn() -> f32, command: &mut Command) {
    if share >= 1.0 {
        if let Some((was, _)) = kept.take() {
            run(command, i, &[f32_cell(was)]);
        }
        return;
    }
    let (was, now) = kept.map_or_else(|| (known(), None), |(was, now)| (was, Some(now)));
    if again || now != Some(share) {
        run(command, i, &[f32_cell(was * share)]);
        *kept = Some((was, share));
    }
}

/// The parked cars of the whole map, the trains, boats and patrols.
fn parked_and_random(command: &mut Command, on: bool) {
    let (a, b) = (vector_cells(MAP_MIN), vector_cells(MAP_MAX));
    run(command, GENERATORS, &[a[0], a[1], b[0], b[1], on as u64, 0]);
    for i in [RANDOM_TRAINS, RANDOM_BOATS, RANDOM_COPS] {
        run(command, i, &[on as u64]);
    }
}

/// What is in the two paint places of a look.
fn painted(look: usize) -> Option<[u32; 2]> {
    let n = read::<u32>(look + 0x304)? as usize;
    if n > MOST_ITEMS {
        return None;
    }
    let mut paint = [0; 2];
    let items = if n == 0 { 0 } else { pointer(look + 0x308)? };
    for i in 0..n {
        let Some(item) = pointer(items + i * 8) else { continue };
        let slot = pointer(item + 0x10).and_then(|m| read::<u32>(m + 0xC));
        if let Some(k) = PAINT_SLOTS.iter().position(|&s| slot == Some(s)) {
            paint[k] = read::<u32>(item + 0x20)?;
        }
    }
    Some(paint)
}

/// The entry `key` of one of the game's lists, looked up as the game does.
fn entry(list: usize, entries: usize, key: u32) -> Option<usize> {
    let list = pointer(list)?;
    let entries = pointer(entries)?;
    let n = read::<u32>(list + 0x14).filter(|&n| n <= 1_000_000)? as usize;
    let order = pointer(list + 0x18)?;
    let at = |i: usize| read::<u32>(order + i * 4).filter(|&o| o != 0).map(|o| entries + o as usize);
    let sorted = read::<[u8; 2]>(list + 0x20)?;
    let found = if sorted[0] == 1 && sorted[1] != 1 {
        let (mut lo, mut hi) = (0, n);
        loop {
            if lo >= hi {
                return None;
            }
            let mid = (lo + hi) / 2;
            let e = at(mid)?;
            match read::<u32>(e + 0x20)?.cmp(&key) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => break e,
            }
        }
    } else {
        (0..n).filter_map(at).find(|&e| read::<u32>(e + 0x20) == Some(key))?
    };
    (read::<u8>(found + 0x19)? == 1).then_some(found)
}

// ---- whose game makes the street ----------------------------------------------------------------

/// How far a player goes before the place counted as theirs follows. A game goes on sharing what is
/// up to this much past the radius from its player.
pub const SLACK_M: f32 = 25.0;

/// Whose game makes the people and cars of a place. Two games on one save make much the same ones: of
/// the players whose area has a place, only the one with the lowest number makes those there, and the
/// others take their own away and show that one's.
///
/// An area does not follow its player's every step but only [`SLACK_M`] at a time, so a place does
/// not go back and forth between two players who stand near its edge. Every game that is given the
/// same areas decides the same; where the areas are kept by one (the server), no two games ever
/// differ. Where each game keeps its own from the positions it hears, they may for a few metres at an
/// edge, until one of the players has moved on.
#[derive(Clone, Debug)]
pub struct Areas {
    radius: f32,
    /// By number.
    of: Vec<(u32, [f32; 3])>,
}

impl Areas {
    pub fn new(radius: f32) -> Areas {
        Areas { radius, of: Vec::new() }
    }

    /// The players who share, and where they are. One who is not named any more has no area.
    pub fn step(&mut self, players: &[(u32, [f32; 3])]) {
        let mut of: Vec<_> = players.iter().copied().filter(|(_, p)| p.iter().all(|v| v.is_finite())).collect();
        of.sort_by_key(|p| p.0);
        of.dedup_by_key(|p| p.0);
        for (id, p) in &mut of {
            if let Some(&(_, at)) = self.of.iter().find(|a| a.0 == *id).filter(|a| d2(a.1, *p) <= SLACK_M * SLACK_M) {
                *p = at;
            }
        }
        self.of = of;
    }

    pub fn areas(&self) -> &[(u32, [f32; 3])] {
        &self.of
    }

    /// The one player whose game makes those at `place`; `None`: nobody's area has it.
    pub fn owner(&self, place: [f32; 3]) -> Option<u32> {
        self.of.iter().find(|a| d2(a.1, place) <= self.radius * self.radius).map(|a| a.0)
    }

    /// Whether `me` keeps their own at `place`: theirs to make, or nobody's.
    pub fn keeps(&self, me: u32, place: [f32; 3]) -> bool {
        self.owner(place).is_none_or(|o| o == me)
    }

    /// How much of the street around `me` is theirs to make, from 0 (another's game makes all of it:
    /// ours is to make none, [`Crowd::populate`]) to 1.
    pub fn part(&self, me: u32) -> f32 {
        let Some(&(_, at)) = self.of.iter().find(|a| a.0 == me) else { return 1.0 };
        let ring = |part: f32| {
            (0..8).map(move |i| {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                [at[0] + c * part, at[1] + s * part, at[2]]
            })
        };
        let all = std::iter::once(at).chain(ring(0.35 * self.radius)).chain(ring(0.7 * self.radius));
        all.filter(|&p| self.keeps(me, p)).count() as f32 / 17.0
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// A piece of the title's memory, written by byte offset.
    struct Mem(Box<[u64]>);

    impl Mem {
        fn new(bytes: usize) -> Mem {
            Mem(vec![0u64; bytes.div_ceil(8)].into_boxed_slice())
        }
        fn at(&self) -> usize {
            self.0.as_ptr() as usize
        }
        fn put<T: Copy>(&mut self, off: usize, v: T) {
            assert!(off + size_of::<T>() <= self.0.len() * 8);
            // SAFETY: inside our own block.
            unsafe { (self.0.as_mut_ptr() as *mut u8).add(off).cast::<T>().write_unaligned(v) }
        }
    }

    /// A pool of 40 places, more than one read of the flags takes.
    const SLOTS: usize = 40;
    const SIZE: usize = 0x200;
    const COLUMNS: usize = 0x50;
    const GENERATION: u32 = 5;

    struct Table {
        map: Mem,
        parts: Mem,
        columns: HashMap<u32, Mem>,
    }

    impl Table {
        fn new(columns: &[(u32, usize)]) -> Table {
            let mut t = Table { map: Mem::new(SLOTS * COLUMNS * 2), parts: Mem::new(COLUMNS * 16), columns: HashMap::new() };
            t.map.0.fill(u64::MAX);
            for &(c, size) in columns {
                let m = Mem::new(SLOTS * size);
                t.parts.put(c as usize * 16, [m.at(), size]);
                t.columns.insert(c, m);
            }
            t
        }
        fn give(&mut self, slot: usize, column: u32) {
            self.map.put((slot * COLUMNS + column as usize) * 2, slot as u16);
        }
        fn put<T: Copy>(&mut self, slot: usize, column: u32, off: usize, v: T) {
            let size = self.columns[&column].0.len() * 8 / SLOTS;
            self.give(slot, column);
            self.columns.get_mut(&column).unwrap().put(slot * size + off, v);
        }
    }

    struct Fake {
        /// By [`Kind`]: the pool, its flags, its entities.
        pools: [(Mem, Mem, Mem); 2],
        peds: Table,
        cars: Table,
        seats: Mem,
        hurt: Mem,
        handles: Mem,
        infos: Vec<Mem>,
        /// The pointers the title keeps to all this.
        root: Mem,
    }

    thread_local! {
        static MODE: Cell<u64> = const { Cell::new(9) };
    }

    /// A handle here is the entity's address.
    extern "C" fn make_handle(at: u64, out: *mut [u64; 2], mode: u64) -> u64 {
        MODE.set(mode);
        // SAFETY: the caller's own room for one.
        unsafe { *out = if mode == 2 { [at, 7] } else { [0, 0] } };
        0
    }
    extern "C" fn resolve(e: *const [u64; 2]) -> u64 {
        // SAFETY: the caller's own handle.
        unsafe { (*e)[0] }
    }

    fn index(kind: Kind) -> usize {
        (kind == Kind::Vehicle) as usize
    }

    impl Fake {
        fn new() -> Fake {
            let pool = || {
                let (mut p, flags, items) = (Mem::new(0x40), Mem::new(SLOTS * 4), Mem::new(SLOTS * SIZE));
                p.put(0, items.at());
                p.put(8, SIZE as u32);
                p.put(12, SLOTS as u32);
                p.put(0x28, flags.at());
                p.put(0x30, 0x1_FFFFu32);
                (p, flags, items)
            };
            let mut f = Fake {
                pools: [pool(), pool()],
                peds: Table::new(&[(PLAYER_PART, 8), (RIDE_PART, 0x8F0), (PED_RECORD_PART, 0x20)]),
                cars: Table::new(&[(WRECK_PART, 0x228), (CAR_RECORD_PART, 0x6B0), (LOOK_PART, 0x310), (2, 0x100)]),
                seats: Mem::new(0x80),
                hurt: Mem::new(SLOTS),
                handles: Mem::new(0x40),
                infos: Vec::new(),
                root: Mem::new(0x100),
            };
            f.handles.put(0xC, [100u32, 10]);
            f.seats.put(0x14, COLUMNS as u32);
            f.seats.put(0x77, 2u8);
            f.seats.put(0x20, f.cars.map.at());
            f.seats.put(0x30, f.cars.parts.at());
            let all = [
                f.pools[0].0.at(),
                f.pools[1].0.at(),
                f.hurt.at(),
                f.handles.at(),
                COLUMNS,
                f.peds.map.at(),
                f.peds.parts.at(),
                f.cars.map.at(),
                f.cars.parts.at(),
            ];
            all.iter().enumerate().for_each(|(i, &v)| f.root.put(i * 8, v));
            f
        }

        fn crowd(&self) -> Crowd {
            let root = |i: usize| self.root.at() + i * 8;
            Crowd {
                base: None,
                places: Places {
                    people: root(0),
                    vehicles: root(1),
                    ped_parts: Parts { stride: root(4), map: root(5), parts: root(6) },
                    car_parts: Parts { stride: root(4), map: root(7), parts: root(8) },
                    seats: self.seats.at(),
                    hurt: root(2),
                    handles: root(3),
                    make_handle: make_handle as *const () as usize,
                    resolve: resolve as *const () as usize,
                    presets: root(9),
                    items: root(10),
                    entries: root(11),
                    traffic_cap: root(12),
                    people_cap: root(13),
                },
                near: true,
                wrecks: true,
                handles: true,
                resolve: true,
                records: true,
                looks: true,
                paints: true,
                caps: true,
                clock: Instant::now(),
                seen: HashMap::new(),
                doomed: Vec::new(),
                asked: VecDeque::new(),
                making: Making::default(),
            }
        }

        fn entity(&self, kind: Kind, slot: usize) -> usize {
            self.pools[index(kind)].2.at() + slot * SIZE
        }

        /// One of the game's own (type 4) at `pos`, facing `turn` degrees, with a clean record.
        fn make(&mut self, kind: Kind, slot: usize, pos: [f32; 3], turn: f32) -> Entity {
            let mut info = Mem::new(0x200);
            info.put(0x60, 0x1000 + slot as u64);
            info.put(0x99, 5u8);
            let (sin, cos) = turn.to_radians().sin_cos();
            let cell = [(pos[0] / 32.0).floor(), (pos[1] / 32.0).floor()];
            let at = slot * SIZE;
            let (_, flags, items) = &mut self.pools[index(kind)];
            flags.put(slot * 4, 0x1_FFFFu32 | GENERATION << 17);
            items.put(at + 0x20, info.at());
            items.put(at + 0x30, if kind == Kind::Person { 3u8 } else { 2 });
            items.put(at + 0x40, [cos, sin]);
            items.put(at + 0x50, [-sin, cos]);
            items.put(at + 0x70, [pos[0] - cell[0] * 32.0, pos[1] - cell[1] * 32.0, pos[2]]);
            items.put(at + 0x7C, [cell[0] as i16, cell[1] as i16]);
            items.put(at + 0x9C, kind.bits() | slot as u32 | GENERATION << 22);
            items.put(at + 0xE8, 4u32 << 18);
            self.infos.push(info);
            match kind {
                Kind::Person => self.peds.give(slot, PED_RECORD_PART),
                Kind::Vehicle => {
                    self.cars.give(slot, CAR_RECORD_PART);
                    self.cars.put(slot, 2, 0x84, [NOBODY; 16]);
                }
            }
            [self.entity(kind, slot) as u64, 7]
        }

        fn population(&mut self, kind: Kind, slot: usize, population: u32) {
            self.pools[index(kind)].2.put(slot * SIZE + 0xE8, population << 18 | 1);
        }

        fn sit(&mut self, person: usize, car: usize, seat: i32) {
            self.cars.put(car, 2, 0x84 + (seat + 1) as usize * 4, person as u32 | GENERATION << 17);
            self.peds.put(person, RIDE_PART, 0x10, 0x20u32);
            self.peds.put(person, RIDE_PART, 0x898, self.entity(Kind::Vehicle, car));
            // Its own place is nowhere.
            self.pools[0].2.put(person * SIZE + 0x7C, [i16::MIN; 2]);
        }

        fn gone(&mut self, kind: Kind, slot: usize) {
            self.pools[index(kind)].1.put(slot * 4, 0u32);
        }
    }

    const HERE: [f32; 3] = [-1000.0, 505.5, 12.0];

    fn beside(m: f32) -> [f32; 3] {
        [HERE[0] + m, HERE[1], HERE[2]]
    }

    /// The commands asked, by name, with their arguments.
    #[derive(Default)]
    struct Asked(Vec<(&'static str, Vec<u64>)>);

    impl Asked {
        fn take(&mut self, hash: u64, args: &[u64]) -> Option<[u64; 4]> {
            let i = COMMANDS.iter().find(|i| i.hash == hash).expect("one of the list");
            assert_eq!(i.cells, args.len(), "{}", i.name);
            let mut args = args.to_vec();
            if [DELETE_PED, DELETE_VEHICLE, NO_LONGER_NEEDED].contains(i) {
                // SAFETY: these take the address of the caller's handle.
                args = unsafe { *(args[0] as *const Entity) }.to_vec();
            }
            self.0.push((i.name, args));
            Some([0; 4])
        }
        /// The handles of those asked to be deleted, and forgets everything.
        fn deleted(&mut self) -> Vec<Entity> {
            let all = std::mem::take(&mut self.0);
            all.iter().filter(|a| a.0.starts_with("DELETE")).map(|a| [a.1[0], a.1[1]]).collect()
        }
        fn names(&mut self) -> Vec<&'static str> {
            std::mem::take(&mut self.0).iter().map(|a| a.0).collect()
        }
    }

    #[test]
    fn another_build_leaves_every_feature_off() {
        let image = vec![0u8; 0x1000];
        let mut c = Crowd::at(image.as_ptr() as usize, image.len());
        assert!(!c.sees() && !c.clears() && !c.wrecks && !c.looks && !c.paints && !c.caps);
        let mut asked = Asked::default();
        assert!(c.near(HERE, 100.0).is_none());
        assert_eq!(c.clear(HERE, 100.0, &[], &mut |h, a| asked.take(h, a)), 0);
        assert!(c.preset([1, 2]).is_none() && !c.apply_preset([1, 2], 3, &mut |h, a| asked.take(h, a)));
        assert!(c.paint([1, 2]).is_none() && !c.apply_paint([1, 2], [3, 0], &mut |h, a| asked.take(h, a)));
        assert!(asked.0.is_empty());
    }

    #[test]
    fn the_places_are_those_the_code_reads() {
        let all = [&NEAR_SITES[..], &WRECK_SITES, &HANDLE_SITES, &RECORD_SITES, &LOOK_SITES, &PAINT_SITES, &CAP_SITES];
        // What the instruction of `len` bytes at `from` in a site reads, its displacement last.
        let reads = |name: &str, from: usize, len: usize| {
            let s = all.iter().copied().flatten().find(|s| s.name == name).unwrap();
            let d: [u8; 4] = s.bytes[from + len - 4..from + len].try_into().unwrap();
            (s.rva + from + len).wrapping_add_signed(i32::from_le_bytes(d) as isize)
        };
        let p = Places::at(0);
        assert_eq!([reads("POOLS", 4, 7) + 3 * 8, reads("POOLS", 4, 7) + 2 * 8], [p.people, p.vehicles]);
        for (name, parts, last) in [
            ("PLAYER", p.ped_parts, 27),
            ("RIDE", p.ped_parts, 29),
            ("PED_RECORD", p.ped_parts, 29),
            ("CAR_RECORD", p.car_parts, 29),
            ("LOOK", p.car_parts, 29),
            ("WRECK", p.car_parts, 28),
        ] {
            assert_eq!([reads(name, 0, 7), reads(name, 7, 7), reads(name, last, 7)], [parts.stride, parts.map, parts.parts], "{name}");
        }
        assert_eq!(reads("SEATS", 5, 7) + 2 * 0x238, p.seats);
        assert_eq!([reads("HURT", 14, 7), reads("HANDLES", 0, 7)], [p.hurt, p.handles]);
        assert_eq!([reads("PRESETS", 16, 7), reads("PRESET_LIST", 28, 7)], [p.presets, p.entries]);
        assert_eq!([reads("ITEMS", 0, 7), reads("ITEMS_AT", 0, 7)], [p.items, p.entries]);
        assert_eq!([reads("TRAFFIC_CAP", 0, 8), reads("PEOPLE_CAP", 0, 8)], [p.traffic_cap, p.people_cap]);
    }

    #[test]
    fn the_street_is_read_from_the_pools() {
        let mut f = Fake::new();
        let walker = f.make(Kind::Person, 35, beside(10.0), 90.0);
        f.make(Kind::Person, 1, beside(300.0), 0.0);
        let me = f.make(Kind::Person, 2, beside(0.0), 200.0);
        f.population(Kind::Person, 2, 6);
        f.peds.give(2, PLAYER_PART);
        let driver = f.make(Kind::Person, 3, beside(900.0), 0.0);
        let car = f.make(Kind::Vehicle, 7, beside(-20.0), 45.0);
        f.sit(3, 7, -1);
        f.hurt.put(35, 6u8);
        f.cars.put(7, WRECK_PART, 0x222, 1u8);
        // A place whose entity is another generation's.
        f.make(Kind::Person, 4, beside(1.0), 0.0);
        f.pools[0].1.put(4 * 4, 0x1_FFFFu32 | 6 << 17);

        let mut c = f.crowd();
        let near = c.near(HERE, 100.0).unwrap();
        assert_eq!(near.iter().map(|n| n.handle).collect::<Vec<_>>(), [car, me, walker, driver]);
        assert_eq!(MODE.get(), 2);
        let [car_, me, walker, driver] = near[..] else { unreachable!() };
        assert_eq!((car_.kind, car_.model, car_.dead, car_.mission, car_.train), (Kind::Vehicle, 0x1007, true, false, false));
        assert!((car_.heading - 45.0).abs() < 0.01 && (walker.heading - 90.0).abs() < 0.01 && (me.heading - 200.0).abs() < 0.01);
        assert_eq!((walker.pos, walker.dead, walker.player, walker.ride), (beside(10.0), true, false, None));
        assert!(me.player && me.mission && !me.dead);
        assert_eq!((driver.pos, driver.ride), (beside(-20.0), Some(Ride { vehicle: car, seat: -1 })));
        assert!(!driver.mission);

        // With the table of handles nearly full none is made, and one without is left out.
        f.handles.put(0xC, [100u32, 75]);
        assert_eq!(c.near(HERE, 100.0), Some(Vec::new()));
        assert_eq!(MODE.get(), 0);
        assert!(c.near([f32::NAN; 3], 100.0).is_none());
        // A pool that is not there, or no pool at all, is no answer and no fault.
        f.pools[0].0.put(0x28, 0usize);
        assert!(c.near(HERE, 100.0).is_none());
        f.root.put(0, 0x10usize);
        assert!(c.near(HERE, 100.0).is_none());
        f.root.put(0, 0x7000_0000_0000usize);
        assert!(c.near(HERE, 100.0).is_none() && c.sees());
    }

    #[test]
    fn only_the_games_own_go_and_people_before_their_car() {
        let mut f = Fake::new();
        let walker = f.make(Kind::Person, 0, beside(5.0), 0.0);
        let driver = f.make(Kind::Person, 1, beside(0.0), 0.0);
        let car = f.make(Kind::Vehicle, 1, beside(6.0), 0.0);
        f.sit(1, 1, -1);
        // A player's passenger, someone kept in a car, a train and its driver, a script's, one leaving.
        let player = f.make(Kind::Person, 2, beside(0.0), 0.0);
        f.peds.give(2, PLAYER_PART);
        f.make(Kind::Person, 3, beside(0.0), 0.0);
        f.make(Kind::Vehicle, 2, beside(7.0), 0.0);
        f.sit(2, 2, -1);
        f.sit(3, 2, 0);
        let kept = f.make(Kind::Person, 4, beside(0.0), 0.0);
        f.make(Kind::Vehicle, 3, beside(8.0), 0.0);
        f.sit(4, 3, -1);
        f.make(Kind::Person, 5, beside(0.0), 0.0);
        f.make(Kind::Vehicle, 4, beside(9.0), 0.0);
        f.infos.last_mut().unwrap().put(0x1DC, 13u32);
        f.sit(5, 4, -1);
        f.make(Kind::Person, 6, beside(2.0), 0.0);
        f.population(Kind::Person, 6, 7);
        f.make(Kind::Person, 7, beside(2.0), 0.0);
        f.peds.put(7, PED_RECORD_PART, 0x14, 1u32);
        // One whose record is gone, and one too far.
        f.make(Kind::Person, 8, beside(2.0), 0.0);
        f.peds.map.put((8 * COLUMNS + PED_RECORD_PART as usize) * 2, u16::MAX);
        f.make(Kind::Person, 9, beside(200.0), 0.0);

        let mut c = f.crowd();
        let mut asked = Asked::default();
        let keep = [kept, player];
        let mut clear = |c: &mut Crowd, now: u64| {
            let n = c.clear_at(now, HERE, 100.0, &keep, &mut |h, a| asked.take(h, a));
            let gone = asked.deleted();
            (n, gone)
        };
        assert_eq!(clear(&mut c, 0), (0, vec![]), "just seen");
        assert_eq!(clear(&mut c, 2_000), (2, vec![walker, driver]));
        assert_eq!(c.near(HERE, 100.0).unwrap().iter().filter(|n| [walker, driver].contains(&n.handle)).count(), 0);
        // The walker went; the driver is on the way out and is not asked again; the car waits.
        f.gone(Kind::Person, 0);
        f.peds.put(1, PED_RECORD_PART, 0x10, 2u32);
        assert_eq!(clear(&mut c, 2_300), (0, vec![]));
        f.gone(Kind::Person, 1);
        f.cars.put(1, 2, 0x84, NOBODY);
        assert_eq!(clear(&mut c, 2_600), (1, vec![car]));
        f.gone(Kind::Vehicle, 1);
        assert_eq!(clear(&mut c, 3_000), (0, vec![]));
        assert!(c.doomed.is_empty());
    }

    #[test]
    fn one_the_game_does_not_delete_is_given_back() {
        let mut f = Fake::new();
        let walker = f.make(Kind::Person, 0, beside(5.0), 0.0);
        let mut c = f.crowd();
        let mut asked = Asked::default();
        for now in [0, 1_500] {
            c.clear_at(now, HERE, 50.0, &[], &mut |h, a| asked.take(h, a));
        }
        // From then on only the frames go by.
        for now in (1_516..4_000).step_by(16) {
            c.populate_at(now, 1.0, 1.0, 1.0, &mut |h, a| asked.take(h, a));
        }
        let all = std::mem::take(&mut asked.0);
        assert_eq!(all.iter().filter(|a| a.0 == "DELETE_PED").count(), TRIES as usize);
        let [.., back, last] = &all[..] else { unreachable!() };
        assert_eq!(*back, ("SET_ENTITY_AS_MISSION_ENTITY", vec![walker[0], walker[1], 0, 0]));
        assert_eq!(*last, ("SET_ENTITY_AS_NO_LONGER_NEEDED", walker.to_vec()));
        assert!(c.doomed.is_empty());
    }

    #[test]
    fn a_full_street_goes_a_few_at_a_time() {
        let mut f = Fake::new();
        for i in 0..SLOTS {
            f.make(Kind::Person, i, beside(i as f32), 0.0);
        }
        let mut c = f.crowd();
        let mut asked = Asked::default();
        let n: Vec<_> = [0, 1_500, 1_510]
            .iter()
            .map(|&now| c.clear_at(now, HERE, 100.0, &[], &mut |h, a| asked.take(h, a)))
            .collect();
        assert_eq!(n, [0, ASKED_MOST, ASKED_MOST]);
        c.asked = (0..ASKED_A_MINUTE).map(|_| 1_500).collect();
        assert_eq!(c.clear_at(1_520, HERE, 100.0, &[], &mut |h, a| asked.take(h, a)), 0);
        assert_eq!(c.asked.len(), ASKED_A_MINUTE);
    }

    #[test]
    fn the_streets_are_emptied_and_given_back_as_they_were() {
        let mut f = Fake::new();
        f.root.put(12 * 8, 2.0f32);
        f.root.put(13 * 8, 1.0f32);
        let mut c = f.crowd();
        let mut asked = Asked::default();
        let mut at = |now: u64, people: f32, traffic: f32| {
            c.populate_at(now, people, traffic, traffic, &mut |h, a| asked.take(h, a));
            std::mem::take(&mut asked.0)
        };
        let one = |v: f32| vec![f32_cell(v)];
        assert!(at(0, 1.0, 1.0).is_empty(), "the game's own, untouched");
        let first = at(16, 0.0, 0.5);
        assert_eq!(first.len(), 9);
        assert!(first.contains(&(PEOPLE_CAP.name, one(0.0))) && first.contains(&(TRAFFIC_CAP.name, one(1.0))));
        assert_eq!(at(32, 0.0, 0.5).len(), 7, "the frame's only");
        assert_eq!(at(48, 0.0, 0.0).last(), Some(&(TRAFFIC_CAP.name, one(0.0))));
        assert!(!at(3_000, 0.0, 0.0).iter().any(|a| a.0 == GENERATORS.name));
        let off = at(3_048, 0.0, 0.0);
        let parked = off.iter().find(|a| a.0 == GENERATORS.name).unwrap();
        assert_eq!(parked.1[4..], [0, 0]);
        assert_eq!(off.iter().filter(|a| a.0.contains("RANDOM") && !a.0.contains("DENSITY") && a.1 == [0]).count(), 3);
        assert!(at(5_100, 0.0, 0.0).contains(&(PEOPLE_CAP.name, one(0.0))), "said again");
        assert!(!at(63_000, 0.0, 0.0).iter().any(|a| a.0 == GENERATORS.name));
        assert!(at(63_100, 0.0, 0.0).iter().any(|a| a.0 == GENERATORS.name));
        let back = at(63_200, 1.0, f32::NAN);
        let names: Vec<_> = back.iter().map(|a| a.0).collect();
        assert_eq!(
            names,
            [PEOPLE_CAP.name, TRAFFIC_CAP.name, GENERATORS.name, RANDOM_TRAINS.name, RANDOM_BOATS.name, RANDOM_COPS.name]
        );
        assert_eq!((&back[0].1, &back[1].1, back[2].1[4], back[3].1[0]), (&one(1.0), &one(2.0), 1, 1));
        assert!(at(70_000, 1.0, 1.0).is_empty());
        // Another player's street passed through: the parked cars are not touched.
        at(70_016, 1.0, 0.0);
        assert_eq!(at(71_000, 1.0, 1.0), [(TRAFFIC_CAP.name, one(2.0))]);
    }

    #[test]
    fn nobody_drives_about_while_the_rest_is_the_games() {
        let mut f = Fake::new();
        f.root.put(12 * 8, 2.0f32);
        let mut c = f.crowd();
        let roads = |c: &Crowd| read::<f32>(c.places.traffic_cap).unwrap();
        let mut asked = Asked::default();
        for now in [0, 16, 5_000, 70_000] {
            c.populate_at(now, 1.0, 1.0, 0.0, &mut |h, a| asked.take(h, a));
            let all = std::mem::take(&mut asked.0);
            let names: Vec<_> = all.iter().map(|a| a.0).collect();
            assert_eq!(names, [VEHICLE_DENSITY.name, RANDOM_DENSITY.name, ROADS_DENSITY.name], "neither people, parked cars nor trains");
            assert!(all.iter().all(|a| a.1 == [0]));
            assert_eq!(roads(&c), 0.0);
        }
        // Another player's game makes this street.
        c.populate_at(70_016, 0.5, 0.5, 0.0, &mut |h, a| asked.take(h, a));
        assert!(asked.0.contains(&(TRAFFIC_CAP.name, vec![f32_cell(1.0)])), "half of what the game had");
        assert_eq!(roads(&c), 0.0);
        c.populate_at(70_032, 1.0, 1.0, 1.0, &mut |h, a| asked.take(h, a));
        assert_eq!(roads(&c), 2.0);
    }

    /// A list as the title keeps one, its entries by key, and what an entry holds.
    fn list(f: &mut Fake, root: usize, entries: &mut Mem, keys: &[(u32, usize)], sorted: bool) {
        let (mut head, mut order) = (Mem::new(0x40), Mem::new(keys.len() * 4));
        for (i, &(key, at)) in keys.iter().enumerate() {
            order.put(i * 4, at as u32);
            entries.put(at + 0x20, key);
            entries.put(at + 0x19, 1u8);
        }
        head.put(0x14, keys.len() as u32);
        head.put(0x18, order.at());
        head.put(0x20, [sorted as u8, 0]);
        f.root.put(root * 8, head.at());
        f.infos.extend([head, order]);
    }

    #[test]
    fn a_copy_gets_the_look_of_the_car_it_copies() {
        let mut f = Fake::new();
        let car = f.make(Kind::Vehicle, 3, HERE, 0.0);
        let bare = f.make(Kind::Vehicle, 4, HERE, 0.0);
        let person = f.make(Kind::Person, 3, HERE, 0.0);
        f.cars.put(3, LOOK_PART, 0x2E4, 0xAAu32);
        let mut entries = Mem::new(0x1000);
        f.root.put(11 * 8, entries.at());
        for sorted in [true, false] {
            let keys = [(0x11, 0x100), (0xAA, 0x200), (0xBB, 0x300)];
            list(&mut f, 9, &mut entries, &keys, sorted);
            entries.put(0x200 + 0x28, 0x1003u64);
            entries.put(0x300 + 0x28, 0x1003u64);
            let mut c = f.crowd();
            let mut asked = Asked::default();
            assert_eq!((c.preset(car), c.preset(bare), c.preset(person)), (Some(0xAA), None, None));
            let mut apply = |e, p| c.apply_preset(e, p, &mut |h, a| asked.take(h, a));
            assert!(apply(car, 0xAA) && apply(car, 0xBB));
            assert!(!apply(car, 0x11), "another model's");
            assert!(!apply(car, 0xCC) && !apply(car, 0) && !apply(bare, 0xBB) && !apply([0, 0], 0xBB));
            assert_eq!(asked.0, [(APPLY_PRESET.name, vec![car[0], car[1], 0xBB])]);
        }
        // Its paint: an item in the first place, none in the second.
        let (mut kind1, mut kind2, mut item, mut items) = (Mem::new(0x10), Mem::new(0x10), Mem::new(0x30), Mem::new(8));
        kind1.put(0xC, PAINT_SLOTS[0]);
        kind2.put(0xC, PAINT_SLOTS[1]);
        item.put(0x10, kind1.at());
        item.put(0x20, 0x51u32);
        items.put(0, item.at());
        f.cars.put(3, LOOK_PART, 0x304, 1u32);
        f.cars.put(3, LOOK_PART, 0x308, items.at());
        list(&mut f, 10, &mut entries, &[(0x51, 0x400), (0x52, 0x500), (0x61, 0x600)], true);
        for (at, k) in [(0x400, &kind1), (0x500, &kind1), (0x600, &kind2)] {
            entries.put(at + 0x10, k.at());
        }
        let mut c = f.crowd();
        let mut asked = Asked::default();
        assert_eq!((c.paint(car), c.paint(bare)), (Some([0x51, 0]), None));
        let mut paint = |e, p| c.apply_paint(e, p, &mut |h, a| asked.take(h, a));
        assert!(paint(car, [0x51, 0]) && paint(car, [0, 0]));
        assert!(!paint(car, [0x61, 0]) && !paint(car, [0x99, 0]) && !paint(bare, [0x52, 0]));
        assert!(paint(car, [0x52, 0x61]));
        assert_eq!(asked.names(), [UNFIT_ITEM.name, FIT_ITEM.name, FIT_ITEM.name]);
    }

    #[test]
    fn one_game_makes_a_place() {
        let mut a = Areas::new(200.0);
        a.step(&[(9, [300.0, 0.0, 0.0]), (4, [0.0; 3]), (7, [f32::NAN; 3])]);
        assert_eq!(a.areas().len(), 2);
        let at = |x: f32| [x, 0.0, 0.0];
        assert_eq!([-250.0, -150.0, 150.0, 250.0, 600.0].map(|x| a.owner(at(x))), [None, Some(4), Some(4), Some(9), None]);
        // Exactly one of the players keeps theirs wherever an area is.
        for x in -40..60 {
            let p = at(x as f32 * 10.0);
            let n = [4, 9].iter().filter(|&&id| a.keeps(id, p)).count();
            assert_eq!(n, if a.owner(p).is_some() { 1 } else { 2 });
        }
        assert!(a.part(9) > 0.0 && a.part(4) > 0.0 && a.part(1) == 1.0);
        a.step(&[(9, [30.0, 0.0, 0.0]), (4, [0.0; 3])]);
        assert!(a.part(9) == 0.0 && a.part(4) > 0.0);
        // The other left: the street is ours again.
        a.step(&[(9, [30.0, 0.0, 0.0])]);
        assert!(a.part(9) > 0.0 && a.keeps(9, at(0.0)));
    }

    #[test]
    fn a_place_does_not_go_back_and_forth() {
        let mut a = Areas::new(200.0);
        let place = [200.0, 0.0, 0.0];
        a.step(&[(1, [-1.0, 0.0, 0.0]), (2, [250.0, 0.0, 0.0])]);
        assert_eq!(a.owner(place), Some(2));
        // The first player paces about the spot where the place comes into their radius.
        for i in 0..200 {
            let x = if i % 2 == 0 { 10.0 } else { -10.0 };
            a.step(&[(1, [x, 0.0, 0.0]), (2, [250.0, x, 0.0])]);
            assert_eq!(a.owner(place), Some(2));
        }
        a.step(&[(1, [30.0, 0.0, 0.0]), (2, [250.0, 0.0, 0.0])]);
        assert_eq!(a.owner(place), Some(1));
        // And has to go back as far to give it up: 25 m, not a step.
        a.step(&[(1, [6.0, 0.0, 0.0]), (2, [250.0, 0.0, 0.0])]);
        assert_eq!(a.areas()[0].1, [30.0, 0.0, 0.0]);
        a.step(&[(1, [-1.0, 0.0, 0.0]), (2, [250.0, 0.0, 0.0])]);
        assert_eq!(a.owner(place), Some(2));
    }

    #[test]
    fn the_commands_are_named_once() {
        let ids: HashSet<u64> = COMMANDS.iter().map(|i| i.hash).collect();
        assert_eq!(ids.len(), COMMANDS.len());
        for i in crate::natives::ALL {
            if let Some(ours) = COMMANDS.iter().find(|c| c.hash == i.hash) {
                assert_eq!((ours.cells, ours.name), (i.cells, i.name));
            }
        }
    }
}
