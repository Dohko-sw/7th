//! The garages of the buildings ([`crate::block::BAYS`]), in that order: interiors like the others,
//! but not offered in the editor.
//!
//! Their plans are kept as the guessed sizes make them: a piece has its back to a wall and room
//! around it, and nothing stands on another.

use super::*;

const RAW: &str = "Béton ciré";
const CAST: &str = "Béton banché";
const WHITE: &str = "Laque blanche";
const BLACK: &str = "Laque noire";
const DARK: &str = "Peinture anthracite";
const SLATS: &str = "Tasseaux noirs";
const STEEL: &str = "Acier brossé";
const WOOD: &str = "Bois foncé";
/// The lines between the places.
const LINE: &str = "Plâtre blanc";

/// Where the vehicles stand in each, as [`crate::block::places`] says: they look at their door.
static PLACES: [&[[i32; 3]]; 3] = [&[[-370, -40, 180], [0, -40, 180], [370, -40, 180]], &[[-130, -40, 180]], &[[-350, -40, 180], [50, -40, 180]]];

pub(crate) fn places(n: usize) -> &'static [[i32; 3]] {
    PLACES[n]
}

pub(crate) fn plan(n: usize) -> Plan {
    ALL[n].plan(Size::guess_of)
}

pub(super) static ALL: [&Model; 3] = [&SIMPLE, &FITTED, &LUXURY];

/// A vehicle's door, in wide boards that lie. It is an outside door: it stays shut, and solid.
const fn shutter(at: [i32; 2], wide: i32, wears: &'static str) -> Gap {
    Gap { leaf: Some(wears), ..gap(Hole::Door, 4, at, wide, 0, 240) }
}

static SIMPLE: Model = Model {
    key: "garage_simple",
    name: "Garage simple",
    about: "Brique et béton, trois places, des étagères et un établi",
    kind: Kind::House,
    entry: [-605, -390],
    facing: -25,
    floors: &[floor(
        340,
        &[Room {
            rugs: &[
                ([-561, -340, -549, 260], LINE),
                ([-191, -340, -179, 260], LINE),
                ([179, -340, 191, 260], LINE),
                ([549, -340, 561, 260], LINE),
            ],
            ..room(Use::Garage, "Brique rouge", RAW, CAST, &[Part {
                at: [-700, -500, 700, 510],
                pieces: &[
                    ("workbench_metal_01a", Back(North, Mid(-400))),
                    ("tool_pegboard_01a", Hung(North, -400, 170)),
                    ("tool_drawer_01a", Back(North, Next(30))),
                    ("workbench_wood_02a", Back(North, Mid(-60))),
                    ("tool_drawer_01b", Back(North, Next(30))),
                    ("storage_shelf_03e", Back(North, Mid(330))),
                    ("storage_shelf_03a", Back(North, Next(30))),
                    ("shelf_metal_11b", Back(East, Mid(-180))),
                    ("shelf_metal_14a", Back(East, Next(30))),
                    ("shelf_metal_01a", Back(East, Next(30))),
                    ("bin_21a", Back(East, Mid(-330))),
                    ("int_storage_shelf_01b", Back(West, Mid(60))),
                    ("int_storage_shelf_01c", Back(West, Next(30))),
                    ("extinguisher_wall_01a", Hung(West, -180, 130)),
                    ("light_utility_fluoro_01a", Lamp([-555, -230], CLEAR, 30, 800)),
                    ("light_utility_fluoro_01a", Lamp([-185, -230], CLEAR, 30, 800)),
                    ("light_utility_fluoro_01a", Lamp([185, -230], CLEAR, 30, 800)),
                    ("light_utility_fluoro_01a", Lamp([555, -230], CLEAR, 30, 800)),
                    ("light_utility_fluoro_01a", Lamp([-555, 230], CLEAR, 30, 800)),
                    ("light_utility_fluoro_01a", Lamp([-185, 230], CLEAR, 30, 800)),
                    ("light_utility_fluoro_01a", Lamp([185, 230], CLEAR, 30, 800)),
                    ("light_utility_fluoro_01a", Lamp([555, 230], CLEAR, 30, 800)),
                ],
            }])
        }],
        &[
            Gap { leaf: Some(STEEL), ..front(1, [-605, -500], 95) },
            shutter([-370, -500], 290, STEEL),
            shutter([0, -500], 290, STEEL),
            shutter([370, -500], 290, STEEL),
            gap(Hole::Window, 3, [-220, 510], 180, 240, 60),
            gap(Hole::Window, 3, [150, 510], 180, 240, 60),
        ],
    )],
};

static FITTED: Model = Model {
    key: "garage_fitted",
    name: "Garage équipé",
    about: "Une place sur son damier, et un atelier propre avec ses établis et ses servantes",
    kind: Kind::House,
    entry: [300, -390],
    facing: 20,
    floors: &[floor(
        330,
        &[Room {
            but: &[(North, DARK), (East, DARK)],
            rugs: &[([-280, -370, 20, 290], "Damier noir et blanc")],
            ..room(Use::Garage, WHITE, RAW, WHITE, &[Part {
                at: [-460, -500, 460, 500],
                pieces: &[
                    ("workbench_metal_01a", Back(North, Mid(-250))),
                    ("tool_pegboard_01a", Hung(North, -250, 170)),
                    ("tool_drawer_01a", Back(North, Next(30))),
                    ("tool_drawer_01b", Back(North, Next(30))),
                    ("storage_cabinet_01a", Back(North, Mid(190))),
                    ("storage_cabinet_01a", Back(North, Next(30))),
                    ("workbench_wood_02a", Back(East, Mid(90))),
                    ("chair_stool_35a", By(West, 15, 0)),
                    ("tool_pegboard_01a", Hung(East, 90, 170)),
                    ("tool_drawer_01a", Back(East, Mid(260))),
                    ("bench_int_02b", Back(East, Mid(-170))),
                    ("shelf_metal_05b", Back(West, Mid(-130))),
                    ("shelf_metal_05b", Back(West, Next(30))),
                    ("extinguisher_wall_01a", Hung(West, 200, 130)),
                    ("light_panel_led_01a", Lamp([-360, -220], CLEAR, 28, 750)),
                    ("light_panel_led_01a", Lamp([-360, 220], CLEAR, 28, 750)),
                    ("light_panel_led_01a", Lamp([90, -220], CLEAR, 28, 750)),
                    ("light_panel_led_01a", Lamp([90, 220], CLEAR, 28, 750)),
                    ("light_panel_led_01a", Lamp([310, 130], SOFT, 24, 650)),
                    ("light_panel_led_01a", Lamp([320, -330], SOFT, 18, 600)),
                ],
            }])
        }],
        &[Gap { leaf: Some(WHITE), ..front(9, [300, -500], 100) }, shutter([-130, -500], 320, WHITE), gap(Hole::Window, 1, [460, -330], 140, 200, 70)],
    )],
};

static LUXURY: Model = Model {
    key: "garage_luxury",
    name: "Garage de luxe",
    about: "Deux places sur du marbre, et un salon avec son bar pour les regarder",
    kind: Kind::House,
    entry: [600, -395],
    facing: 40,
    floors: &[Floor {
        trays: &[([-450, -320, -250, 240], 20, WHITE), ([-50, -320, 150, 240], 20, WHITE)],
        ..floor(
            340,
            &[Room {
                but: &[(North, "Ardoise"), (East, WOOD)],
                rugs: &[
                    ([-490, -370, -210, 290], "Marbre blanc"),
                    ([-90, -370, 190, 290], "Marbre blanc"),
                    ([380, -310, 680, 90], "Moquette grise"),
                ],
                ..room(Use::Garage, SLATS, "Marbre noir", BLACK, &[Part {
                    at: [-620, -500, 700, 500],
                    pieces: &[
                        // The lounge looks at the vehicles.
                        ("sofa_21a_2s", Back(East, Mid(-50))),
                        ("table_coffee_17a", Then(West, 115, 0)),
                        ("chair_arm_19a", By(South, 100, 0)),
                        ("light_floor_arc_01a", Back(East, Mid(110))),
                        // The bar: room for who serves, then the counter.
                        ("bar_fridge_01a", Back(North, Mid(470))),
                        ("bar_fridge_05a", Back(North, Next(30))),
                        ("counter_cafe_02a", Free([530, 285], 0)),
                        ("chair_stool_12a", By(South, 15, -50)),
                        ("chair_stool_12a", By(South, 15, 50)),
                        ("sign_neon_cocktail_01a", Hung(North, 530, 220)),
                        ("wine_displayrack_02a", Back(North, Mid(310))),
                        ("tool_drawer_01b", Back(North, Mid(-350))),
                        ("art_sculpture_01c", Back(North, Mid(-150))),
                        ("tool_drawer_01b", Back(North, Mid(50))),
                        ("house_wallart_13a", Hung(West, -200, 170)),
                        ("house_wallart_17a", Hung(West, 120, 170)),
                        ("light_ceiling_recessed_02a", Lamp([-350, -250], WARM, 18, 650)),
                        ("light_ceiling_recessed_02a", Lamp([-350, -40], WARM, 18, 650)),
                        ("light_ceiling_recessed_02a", Lamp([-350, 170], WARM, 18, 650)),
                        ("light_ceiling_recessed_02a", Lamp([50, -250], WARM, 18, 650)),
                        ("light_ceiling_recessed_02a", Lamp([50, -40], WARM, 18, 650)),
                        ("light_ceiling_recessed_02a", Lamp([50, 170], WARM, 18, 650)),
                        ("light_ceiling_recessed_03a", Lamp([-545, -220], WARM, 22, 650)),
                        ("light_ceiling_recessed_03a", Lamp([-545, 220], WARM, 22, 650)),
                        ("light_ceiling_recessed_03a", Lamp([-150, -200], WARM, 22, 650)),
                        ("light_ceiling_recessed_03a", Lamp([-150, 340], WARM, 24, 700)),
                        ("light_ceiling_recessed_03a", Lamp([270, 120], WARM, 22, 650)),
                        ("light_ceiling_recessed_03a", Lamp([440, -390], WARM, 26, 700)),
                        ("light_pendant_orb_02c", Lamp([460, -50], AMBER, 32, 750)),
                        ("light_pendant_shade_17a", Lamp([530, 285], AMBER, 30, 650)),
                    ],
                }])
            }],
            &[Gap { leaf: Some(WOOD), ..front(9, [600, -500], 100) }, shutter([-350, -500], 300, WOOD), shutter([50, -500], 300, WOOD)],
        )
    }],
};
