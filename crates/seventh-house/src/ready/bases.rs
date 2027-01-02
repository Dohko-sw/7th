//! Bases: three for a gang, one for an organisation that has its affairs in order.

use super::*;

const BRICK: &str = "Brique rouge";
const DARK: &str = "Brique noire";
const RAW: &str = "Béton ciré";
const CAST: &str = "Béton banché";
const BLACK: &str = "Laque noire";
const WHITE: &str = "Laque blanche";
const SLATS: &str = "Tasseaux noirs";

pub(super) static HIDEOUT: Model = Model {
    key: "hideout",
    name: "Planque de quartier",
    about: "Gang : salon, table de jeu, réserve, bureau du chef et dortoir",
    kind: Kind::Base,
    entry: [0, -250],
    facing: 0,
    floors: &[Floor {
        stashes: &[[470, -50], [-380, 440]],
        ..floor(
            290,
            &[
                Room {
                    but: &[(West, "Peinture noire")],
                    rugs: &[([-320, -190, -90, 70], "Moquette à motifs")],
                    ..room(Use::Living, BRICK, RAW, CAST, &[Part {
                        at: [-450, -350, 350, 150],
                        pieces: &[
                            ("cabinet_drawers_01a", Back(West, Mid(-60))),
                            ("tv_03a", On([0, 0])),
                            ("speaker_01a", Back(West, Mid(-150))),
                            ("speaker_01a", Back(West, Mid(30))),
                            ("sofa_28a_3s", Free([-85, -60], -90)),
                            ("table_coffee_16a", Then(West, 100, 0)),
                            ("ashtray_01a", On([-25, 5])),
                            ("beer_barracho_bottle_01a_open", On([0, -5])),
                            ("food_box_pizza_01a", On([28, 0])),
                            ("chair_arm_14a_worn", By(South, 95, 0)),
                            ("table_12a", Free([200, 15], 0)),
                            ("playing_cards_01a", On([-10, 0])),
                            ("drink_whiskey_01a", On([25, 10])),
                            ("beer_logger_can_01a", On([-35, -15])),
                            ("chair_metal_02b", Seat(North, 0)),
                            ("chair_metal_02b", Seat(South, 0)),
                            ("chair_metal_02b", Seat(East, 0)),
                            ("bar_fridge_01a", Back(South, Mid(180))),
                            ("bar_display_spirits_01a", On([0, 0])),
                            ("weight_bench_01a", Back(South, Mid(-385))),
                            ("sign_neon_open_03a", Hung(South, 180, 190)),
                            ("light_highbay_02a", Lamp([-230, -60], AMBER, 34, 760)),
                            ("light_highbay_02a", Lamp([190, 0], AMBER, 34, 760)),
                        ],
                    }])
                },
                room(Use::Storage, "Brique beige", RAW, CAST, &[Part {
                    at: [350, -350, 600, 150],
                    pieces: &[
                        ("shelf_metal_11b", Back(East, From(-330))),
                        ("shelf_metal_14a", Back(East, Next(4))),
                        ("storage_shelf_03e", Back(East, Next(4))),
                        ("workbench_metal_01a", Back(South, Mid(455))),
                        ("toolbox_01a", On([-40, 5])),
                        ("light_table_task_02a", On([45, 10])),
                        ("tool_pegboard_01a", Hung(South, 455, 165)),
                        ("light_utility_fluoro_01a", Lamp([460, -130], CLEAR, 30, 650)),
                    ],
                }]),
                Room {
                    but: &[(North, "Peinture bordeaux")],
                    rugs: &[([-380, 230, -140, 430], "Moquette bordeaux")],
                    ..room(Use::Office, "Peinture noire", "Bois foncé", CAST, &[Part {
                        at: [-450, 150, -50, 500],
                        pieces: &[
                            ("desk_metal_01a", Free([-250, 345], 0)),
                            ("laptop_01b", On([-10, -5])),
                            ("ashtray_01b", On([40, 0])),
                            ("jewel_watch_01b", On([-45, 0])),
                            ("chair_office_09a", Seat(North, 0)),
                            ("chair_metal_08a", By(South, 10, 0)),
                            ("cabinet_filing_04a", Back(East, Mid(455))),
                            ("trophy_deer_01a", Hung(North, -250, 210)),
                            ("light_pendant_shade_08a", Lamp([-250, 330], RED, 30, 600)),
                        ],
                    }])
                },
                room(Use::Bedroom, BRICK, RAW, CAST, &[Part {
                    at: [-50, 150, 350, 500],
                    pieces: &[
                        ("mattress_double_02a", Back(North, Mid(45))),
                        ("bedpillow_01b", On([0, 65])),
                        ("mattress_double_02a", Back(North, Mid(250))),
                        ("bedpillow_01b", On([0, 65])),
                        ("locker_02b", Back(East, From(165))),
                        ("locker_02b", Back(East, Next(1))),
                        ("backpack_01a", Free([148, 400], 20)),
                        ("light_bulb_01a", Lamp([150, 320], AMBER, 24, 600)),
                    ],
                }]),
                room(Use::Bathroom, "Grands carreaux blancs", "Terrazzo", CAST, &[Part {
                    at: [350, 150, 600, 500],
                    pieces: &[
                        ("7th_bath_shower", Back(North, Mid(410))),
                        ("washing_machine_02a", Back(East, Mid(300))),
                        ("clutter_toiletries_12a", On([0, 0])),
                        ("bathroom_shelving_01a", Back(East, Mid(420))),
                        ("7th_bath_toilet", Back(East, Mid(215))),
                        ("light_utility_fluoro_01a", Lamp([475, 320], CLEAR, 24, 560)),
                    ],
                }]),
            ],
            &[
                front(8, [0, -350], 120),
                gap(Hole::Window, 3, [-240, -350], 160, 170, 60),
                gap(Hole::Window, 3, [600, 60], 120, 190, 60),
                arch([350, -200], 130, 220),
                door(8, [-380, 150], North, Low),
                door(8, [20, 150], North, Low),
                door(8, [430, 150], North, Low),
            ],
        )
    }],
};

pub(super) static WAREHOUSE: Model = Model {
    key: "warehouse",
    name: "Entrepôt du gang",
    about: "Gang : grand hangar sur deux hauteurs, atelier, armurerie, passerelle et bureau du chef",
    kind: Kind::Base,
    entry: [-400, -480],
    facing: 0,
    floors: &[
        Floor {
            stairs: &[stairs([110, 517], -90, Flight::Straight, 140)],
            steps: "Acier brossé",
            stashes: &[[-820, 300], [560, -540], [840, -540]],
            ..floor(
                320,
                &[
                    Room {
                        but: &[(West, DARK)],
                        rugs: &[([-120, -200, 200, 160], "Moquette à motifs")],
                        ..room(Use::Garage, BRICK, RAW, CAST, &[Part {
                            at: [-900, -600, 500, 600],
                            pieces: &[
                                // The lounge, in the middle.
                                ("table_coffee_16a", Free([40, -20], 0)),
                                ("ashtray_01a", On([-20, 0])),
                                ("beer_benedict_pack_01a", On([22, 0])),
                                ("sofa_28a_3s", By(North, 100, 0)),
                                ("sofa_28a_3s", By(South, 100, 0)),
                                ("chair_arm_14a", By(West, 100, 0)),
                                ("pool_table_01a", Free([230, -400], 0)),
                                // The workshop, along the south and the west.
                                ("workbench_metal_01a", Back(West, Mid(-420))),
                                ("toolbox_02a", On([-40, 5])),
                                ("light_table_task_02a", On([50, 10])),
                                ("tool_pegboard_01a", Hung(West, -420, 165)),
                                ("tool_drawer_01a", Back(West, Mid(-290))),
                                ("workbench_wood_02a", Back(West, Mid(-160))),
                                ("toolbox_04a", On([30, 5])),
                                ("tool_topchest_01a", Back(West, Mid(-40))),
                                // Shelves, along the north.
                                ("shelf_metal_11b", Back(North, From(-850))),
                                ("shelf_metal_14a", Back(North, Next(4))),
                                ("shelf_metal_01a", Back(North, Next(4))),
                                ("storage_shelf_03e", Back(North, Next(4))),
                                ("shelf_metal_11b", Back(North, Next(4))),
                                ("int_storage_shelf_01c", Back(North, Next(4))),
                                // Weights.
                                ("weight_rack_01a", Back(South, Mid(-185))),
                                ("weight_bench_01a", Free([-190, -360], 90)),
                                ("weight_platetree_01a", Back(South, Mid(-45))),
                                ("vending_soda_01a", Back(East, Mid(-480))),
                                ("vending_snacks_01a", Back(East, Next(4))),
                            ],
                        }])
                    },
                    room(Use::Storage, CAST, RAW, CAST, &[Part {
                        at: [500, -600, 900, -150],
                        pieces: &[
                            ("locker_02b", Back(East, From(-430))),
                            ("locker_02b", Back(East, Next(1))),
                            ("locker_02b", Back(East, Next(1))),
                            ("locker_02b", Back(East, Next(1))),
                            ("shelf_metal_05b", Back(South, Mid(700))),
                            ("toolbox_03a", On([-20, 0])),
                            ("workbench_metal_01a", Free([690, -340], 0)),
                            ("folder_01a", On([-35, 0])),
                            ("toolbox_05a", On([30, 0])),
                            ("light_utility_fluoro_diff_01a", Lamp([700, -370], CLEAR, 36, 760)),
                        ],
                    }]),
                    room(Use::Bathroom, "Grands carreaux blancs", "Terrazzo", CAST, &[Part {
                        at: [500, -150, 900, 200],
                        pieces: &[
                            ("7th_bath_shower", Back(East, Mid(-60))),
                            ("7th_bath_shower", Back(East, Mid(40))),
                            ("7th_bath_shower", Back(East, Mid(140))),
                            ("bench_int_02b", Back(South, Mid(690))),
                            ("locker_02b", Back(North, From(640))),
                            ("locker_02b", Back(North, Next(1))),
                            ("locker_02b", Back(North, Next(1))),
                            ("7th_bath_toilet", Back(South, Mid(545))),
                            ("light_utility_fluoro_diff_01a", Lamp([690, 25], CLEAR, 32, 720)),
                        ],
                    }]),
                    room(Use::Kitchen, BRICK, "Damier noir et blanc", CAST, &[Part {
                        at: [500, 200, 900, 600],
                        pieces: &[
                            ("7th_kitchen_sink_pale", Back(North, From(600))),
                            ("7th_kitchen_base_60_pale", Back(North, Next(0))),
                            ("microwave_01b", On([0, 5])),
                            ("7th_kitchen_hob_pale", Back(North, Next(0))),
                            ("7th_kitchen_fridge", Back(North, Next(0))),
                            ("7th_kitchen_hood", Hung(North, 770, 190)),
                            ("bin_21a", Back(South, Mid(860))),
                            ("table_12a", Free([695, 375], 90)),
                            ("food_box_pizza_01a", On([0, 0])),
                            ("chair_metal_02a", Seat(West, -30)),
                            ("chair_metal_02a", Seat(West, 30)),
                            ("chair_metal_02a", Seat(East, -30)),
                            ("chair_metal_02a", Seat(East, 30)),
                            ("light_utility_fluoro_01a", Lamp([690, 380], AMBER, 32, 720)),
                        ],
                    }]),
                ],
                &[
                    front(3, [-400, -600], 240),
                    gap(Hole::Window, 3, [-700, -600], 200, 200, 90),
                    gap(Hole::Window, 3, [250, -600], 200, 200, 90),
                    door(8, [500, -230], East, High),
                    door(8, [500, 20], East, High),
                    arch([500, 300], 140, 230),
                ],
            )
        },
        Floor {
            voids: &[[-890, -590, 295, 330]],
            ..floor(
                300,
                &[
                    room(Use::Corridor, BRICK, "Acier brossé", CAST, &[Part {
                        at: [-900, -600, 500, 600],
                        pieces: &[
                            ("sofa_28a_3s", Back(West, Mid(470))),
                            ("speaker_stage_01c", Back(North, Mid(-620))),
                            ("light_highbay_02a", Lamp([-650, -250], AMBER, 62, 1500)),
                            ("light_highbay_02a", Lamp([-250, -250], AMBER, 62, 1500)),
                            ("light_highbay_02a", Lamp([130, -250], AMBER, 62, 1500)),
                            ("light_highbay_02a", Lamp([-450, 180], AMBER, 56, 1400)),
                            ("light_highbay_02a", Lamp([60, 180], AMBER, 56, 1400)),
                            ("light_highbay_02a", Lamp([400, 420], AMBER, 34, 800)),
                        ],
                    }]),
                    Room {
                        but: &[(East, "Peinture bordeaux")],
                        rugs: &[([600, -460, 830, -150], "Moquette bordeaux")],
                        ..room(Use::Office, DARK, "Bois foncé", BLACK, &[Part {
                            at: [500, -600, 900, 0],
                            pieces: &[
                                ("desk_office_12a", Free([730, -300], -90)),
                                ("monitor_lcd_01g", On([0, -5])),
                                ("ashtray_01a", On([50, 0])),
                                ("jewel_necklace_02a", On([-50, 0])),
                                ("chair_office_09a", Seat(East, 0)),
                                ("chair_modern_41a", Seat(West, 0)),
                                ("sofa_21a_2s", Back(South, Mid(700))),
                                ("cabinet_filing_04a", Back(North, Mid(790))),
                                ("cabinet_filing_04a", Back(North, Mid(740))),
                                ("trophy_deer_antler_02a", Hung(East, -300, 210)),
                                ("light_pendant_shade_08a", Lamp([700, -300], RED, 36, 760)),
                            ],
                        }])
                    },
                    room(Use::Bedroom, BRICK, "Bois gris", CAST, &[Part {
                        at: [500, 0, 900, 600],
                        pieces: &[
                            ("bed_queen_01a", Back(East, Mid(120))),
                            ("bedpillow_01b", On([0, 72])),
                            ("bed_queen_01a", Back(East, Mid(310))),
                            ("bedpillow_01b", On([0, 72])),
                            ("bed_queen_01a", Back(East, Mid(500))),
                            ("bedpillow_01b", On([0, 72])),
                            ("locker_02b", Back(South, From(630))),
                            ("light_utility_fluoro_01a", Lamp([640, 300], AMBER, 32, 800)),
                        ],
                    }]),
                ],
                &[
                    gap(Hole::Window, 3, [-600, -600], 300, 110, 130),
                    gap(Hole::Window, 3, [-100, -600], 300, 110, 130),
                    gap(Hole::Window, 1, [900, -100], 140, 100, 120),
                    door(8, [500, -110], East, High),
                    door(8, [500, 68], East, Low),
                ],
            )
        },
    ],
};

pub(super) static CLUB: Model = Model {
    key: "club",
    name: "Club clandestin",
    about: "Gang : bar, billard, coin DJ, salle de réunion, bureau et chambre",
    kind: Kind::Base,
    entry: [-200, -345],
    facing: 0,
    floors: &[Floor {
        stashes: &[[570, -390], [-130, 480]],
        ..floor(
            320,
            &[
                Room {
                    but: &[(West, "Cuir capitonné")],
                    rugs: &[([-600, -400, -330, -30], "Moquette bordeaux")],
                    ..room(Use::Bar, DARK, "Bois foncé", BLACK, &[Part {
                        at: [-650, -450, 250, 150],
                        pieces: &[
                            ("sofa_21a_2s", Back(West, Mid(-225))),
                            ("table_coffee_17a", Then(East, 95, 0)),
                            ("ashtray_01a", On([-10, 0])),
                            ("drink_whiskey_01a", On([15, 5])),
                            ("bar_shisha_01a", Free([-600, -395], 0)),
                            ("sofa_21a_2s", Back(West, Mid(-25))),
                            ("table_coffee_16a", Then(East, 95, 0)),
                            ("drink_cocktail_01a", On([0, 0])),
                            ("pool_table_01a", Free([-185, -110], 0)),
                            // The bar: what is behind it, room for who serves, then the counter.
                            ("bar_fridge_01a", Back(East, From(-170))),
                            ("bar_display_spirits_01a", On([0, 0])),
                            ("bar_fridge_05a", Back(East, Next(2))),
                            ("bar_display_spirits_02a", On([0, 0])),
                            ("counter_cafe_02a", Free([52, -80], -90)),
                            ("chair_stool_23a", Seat(West, 0)),
                            ("dj_desk_01a", Back(South, Mid(130))),
                            ("sign_neon_cocktail_01a", Hung(East, -80, 240)),
                            ("sign_neon_patriot_01a", Hung(West, -100, 215)),
                            ("light_pendant_shade_08a", Lamp([-185, -110], RED, 34, 700)),
                            ("light_stage_01a", Lamp([120, -300], BLUE, 40, 700)),
                            ("light_pendant_shade_15a", Lamp([-470, -190], AMBER, 34, 760)),
                            ("light_pendant_shade_15a", Lamp([130, -80], AMBER, 26, 560)),
                        ],
                    }])
                },
                room(Use::Storage, CAST, RAW, CAST, &[Part {
                    at: [250, -450, 650, -100],
                    pieces: &[
                        ("shelf_metal_01a", Back(South, From(265))),
                        ("shelf_metal_11b", Back(South, Next(4))),
                        ("fridge_chest_01a", Back(North, Mid(560))),
                        ("wine_displayrack_01a", Back(North, Mid(430))),
                        ("wine_displayrack_01a", Back(North, Mid(338))),
                        ("light_utility_fluoro_01a", Lamp([450, -270], CLEAR, 32, 720)),
                    ],
                }]),
                room(Use::Bathroom, METRO, "Damier noir et blanc", BLACK, &[Part {
                    at: [250, -100, 650, 150],
                    pieces: &[
                        ("7th_bath_shower", Back(East, Mid(90))),
                        ("7th_bath_vanity", Back(South, Mid(480))),
                        ("7th_bath_toilet", Back(South, Mid(570))),
                        ("light_flush_bowl_03b", Lamp([450, 25], SOFT, 28, 640)),
                    ],
                }]),
                Room {
                    but: &[(North, "Peinture bordeaux")],
                    ..room(Use::Office, "Bois foncé", "Bois foncé", BLACK, &[Part {
                        at: [-650, 150, -200, 550],
                        pieces: &[
                            ("table_dining_10b", Free([-425, 350], 0)),
                            ("ashtray_01b", On([-30, 0])),
                            ("whiskey_macbeth_bottle_01a", On([10, 5])),
                            ("folder_01a", On([45, 0])),
                            ("chair_wood_20a", Seat(North, -45)),
                            ("chair_wood_20a", Seat(North, 45)),
                            ("chair_wood_20a", Seat(South, -45)),
                            ("chair_wood_20a", Seat(South, 45)),
                            ("map_vintage_01a", Hung(North, -300, 170)),
                            ("light_pendant_shade_08a", Lamp([-425, 350], AMBER, 36, 760)),
                        ],
                    }])
                },
                Room {
                    but: &[(West, "Peinture noire")],
                    ..room(Use::Office, DARK, "Bois foncé", BLACK, &[Part {
                        at: [-200, 150, 100, 550],
                        pieces: &[
                            ("desk_metal_01a", Free([-20, 390], 0)),
                            ("laptop_02b", On([-10, -5])),
                            ("jewel_watch_02a", On([40, 0])),
                            ("chair_office_09a", Seat(North, 0)),
                            ("cabinet_filing_02c", Back(East, Mid(190))),
                            ("light_table_club_shade_05a", On([0, 0])),
                            ("light_pendant_drum_07a", Lamp([-40, 330], AMBER, 28, 600)),
                        ],
                    }])
                },
                room(Use::Bedroom, "Peinture bordeaux", "Moquette à motifs", BLACK, &[Part {
                    at: [100, 150, 650, 550],
                    pieces: &[
                        ("bed_queen_01a", Back(North, Mid(400))),
                        ("bedpillow_01b", On([-38, 72])),
                        ("bedpillow_01b", On([38, 72])),
                        ("table_side_small_14a", Back(North, Next(6))),
                        ("light_love_lamp_01a", On([0, 0])),
                        ("table_side_small_14a", Back(North, Mid(285))),
                        ("light_love_lamp_01a", On([0, 0])),
                        ("cabinet_office_07a", Back(East, Mid(260))),
                        ("sofa_42a_2s", Back(South, Mid(420))),
                        ("light_pendant_shade_20b", Lamp([390, 330], RED, 34, 760)),
                    ],
                }]),
            ],
            &[
                front(6, [-200, -450], 130),
                door(6, [-400, 150], North, Low),
                door(6, [-80, 150], North, Low),
                door(6, [172, 150], North, Low),
                door(6, [250, -235], East, High),
                door(6, [250, 88], East, High),
            ],
        )
    }],
};

const METRO: &str = "Carrelage métro";

pub(super) static HEADQUARTERS: Model = Model {
    key: "headquarters",
    name: "Siège de l'organisation",
    about: "Organisation pro : accueil, bureaux, coffre, salle de réunion, direction, sport et suite privée",
    kind: Kind::Base,
    entry: [0, -495],
    facing: 0,
    floors: &[
        Floor {
            stairs: &[stairs([0, 368], 0, Flight::Half, 150)],
            steps: "Marbre noir",
            stashes: &[[-820, 160], [-820, 540], [-370, 540]],
            ..floor(
                340,
                &[
                    Room {
                        but: &[(West, SLATS), (East, SLATS)],
                        ..room(Use::Hall, "Marbre noir", "Marbre noir", WHITE, &[Part {
                            at: [-300, -600, 300, 600],
                            pieces: &[
                                ("desk_office_04b", Free([0, -170], 0)),
                                ("monitor_lcd_01a", On([-25, 5])),
                                ("phone_desk_01a", On([35, 5])),
                                ("chair_office_06a", Seat(North, 0)),
                                ("sofa_21a_2s", Back(West, Mid(-495))),
                                ("sofa_21a_2s", Back(East, Mid(-495))),
                                ("art_sculpture_01c", Back(West, Mid(-60))),
                                ("art_sculpture_01c", Back(East, Mid(-60))),
                                ("light_panel_led_01a", Lamp([0, -400], SOFT, 40, 950)),
                                ("light_panel_led_01a", Lamp([0, 20], SOFT, 36, 850)),
                            ],
                        }])
                    },
                    Room {
                        but: &[(West, "Peinture bleu nuit")],
                        ..room(Use::Office, WHITE, "Moquette bleue", "Dalles de plafond", &[Part {
                            at: [-900, -600, -300, 100],
                            pieces: &[
                                ("desk_office_12a", Free([-690, -440], 0)),
                                ("monitor_lcd_01a", On([0, 5])),
                                ("pc_keyboard_01a", On([0, -20])),
                                ("chair_office_06a", Seat(South, 0)),
                                ("desk_office_12a", Free([-690, -200], 0)),
                                ("monitor_lcd_01a", On([0, 5])),
                                ("pc_keyboard_01a", On([0, -20])),
                                ("chair_office_06a", Seat(South, 0)),
                                ("desk_office_12a", Free([-500, -440], 0)),
                                ("monitor_lcd_01a", On([0, 5])),
                                ("pc_keyboard_01a", On([0, -20])),
                                ("chair_office_06a", Seat(South, 0)),
                                ("desk_office_12a", Free([-500, -200], 0)),
                                ("monitor_lcd_01a", On([0, 5])),
                                ("pc_keyboard_01a", On([0, -20])),
                                ("chair_office_06a", Seat(South, 0)),
                                ("copier_01a", Back(West, Mid(0))),
                                ("cabinet_filing_04b", Back(North, Mid(-790))),
                                ("cabinet_filing_04b", Back(North, Mid(-740))),
                                ("watercooler_01a", Back(North, Mid(-640))),
                                ("light_panel_led_01a", Lamp([-600, -430], CLEAR, 40, 850)),
                                ("light_panel_led_01a", Lamp([-600, -110], CLEAR, 40, 850)),
                            ],
                        }])
                    },
                    Room {
                        but: &[(West, "Acier brossé"), (North, "Acier brossé")],
                        ..room(Use::Storage, CAST, RAW, "Acier brossé", &[Part {
                            at: [-900, 100, -300, 600],
                            pieces: &[
                                ("locker_02b", Back(West, From(215))),
                                ("locker_02b", Back(West, Next(1))),
                                ("locker_02b", Back(West, Next(1))),
                                ("locker_02b", Back(West, Next(1))),
                                ("locker_02b", Back(West, Next(1))),
                                ("locker_02b", Back(West, Next(1))),
                                ("shelf_metal_05b", Back(North, From(-760))),
                                ("shelf_metal_05b", Back(North, Next(4))),
                                ("shelf_metal_05b", Back(North, Next(4))),
                                ("workbench_metal_01a", Free([-600, 330], 0)),
                                ("toolbox_01a", On([-40, 0])),
                                ("folder_stack_01a", On([35, 0])),
                                ("light_panel_led_01a", Lamp([-600, 340], CLEAR, 44, 900)),
                            ],
                        }])
                    },
                    Room {
                        but: &[(East, "Marbre vert")],
                        rugs: &[([430, -500, 640, -200], "Moquette grise")],
                        ..room(Use::Bar, SLATS, "Parquet noyer", BLACK, &[Part {
                            at: [300, -600, 900, 0],
                            pieces: &[
                                ("bar_fridge_01a", Back(East, From(-420))),
                                ("bar_display_spirits_01a", On([0, 0])),
                                ("bar_fridge_02a", Back(East, Next(2))),
                                ("bar_fridge_05a", Back(East, Next(2))),
                                ("bar_display_spirits_02a", On([0, 0])),
                                ("counter_cafe_02a", Free([695, -275], -90)),
                                ("chair_stool_12a", Seat(West, 0)),
                                ("table_coffee_12a", Free([490, -470], 0)),
                                ("glass_champagne_01a", On([0, 0])),
                                ("sofa_25a_2s", By(North, 100, 0)),
                                ("chair_arm_19a", By(East, 100, 0)),
                                ("light_pendant_orb_02c", Lamp([500, -350], AMBER, 36, 800)),
                                ("light_pendant_shade_17a", Lamp([720, -280], AMBER, 34, 760)),
                            ],
                        }])
                    },
                    room(Use::Gym, CAST, "Bois gris", BLACK, &[Part {
                        at: [300, 0, 650, 600],
                        pieces: &[
                            ("gym_treadmill_01a", Back(North, Mid(570))),
                            ("gym_treadmill_01a", Back(North, Mid(460))),
                            ("weight_rack_01a", Back(West, Mid(300))),
                            ("weight_bench_01a", Free([500, 225], 0)),
                            ("weight_platetree_01a", Back(West, Mid(170))),
                            ("light_panel_led_01a", Lamp([475, 300], CLEAR, 40, 900)),
                        ],
                    }]),
                    room(Use::Bathroom, "Ardoise", "Ardoise", BLACK, &[Part {
                        at: [650, 0, 900, 600],
                        pieces: &[
                            ("7th_bath_shower", Back(North, Mid(842))),
                            ("7th_bath_shower", Back(North, Mid(748))),
                            ("bench_int_02b", Back(East, Mid(260))),
                            ("locker_02b", Back(South, From(665))),
                            ("locker_02b", Back(South, Next(1))),
                            ("locker_02b", Back(South, Next(1))),
                            ("7th_bath_toilet", Back(East, Mid(450))),
                            ("light_panel_led_01a", Lamp([775, 300], SOFT, 34, 800)),
                        ],
                    }]),
                ],
                &[
                    front(7, [0, -600], 180),
                    bay([-600, -600], 420, 260),
                    bay([600, -600], 380, 260),
                    arch([-300, -260], 200, 270),
                    arch([300, -260], 200, 270),
                    door(9, [-430, 100], North, High),
                    door(9, [300, 80], East, Low),
                    door(9, [650, 130], East, Low),
                ],
            )
        },
        floor(
            310,
            &[
                Room {
                    but: &[(West, SLATS), (East, SLATS)],
                    ..room(Use::Hall, WHITE, "Marbre noir", WHITE, &[Part {
                        at: [-300, -600, 300, 600],
                        pieces: &[
                            ("sofa_25a_2s", Back(South, Mid(0))),
                            ("table_coffee_09a", Then(North, 100, 0)),
                            ("magazine_property_01a", On([-20, 0])),
                            ("vase_08a", On([20, 0])),
                            ("art_sculpture_01b", Free([-200, -540], 0)),
                            ("art_sculpture_01b", Free([200, -540], 0)),
                            ("light_panel_led_01a", Lamp([0, -350], SOFT, 40, 950)),
                            ("light_panel_led_01a", Lamp([0, 60], SOFT, 36, 850)),
                        ],
                    }])
                },
                Room {
                    but: &[(West, "Marbre vert")],
                    rugs: &[([-760, -440, -480, -150], "Moquette à motifs")],
                    ..room(Use::Office, SLATS, "Parquet noyer", "Caissons en bois", &[Part {
                        at: [-900, -600, -300, 0],
                        pieces: &[
                            ("desk_office_12a", Free([-680, -300], -90)),
                            ("laptop_02a", On([0, -5])),
                            ("phone_desk_02a", On([50, 5])),
                            ("jewel_watch_01b", On([-50, 0])),
                            ("chair_office_09a", Seat(West, 0)),
                            ("chair_modern_14a", By(East, 10, -45)),
                            ("chair_modern_14a", By(East, 10, 45)),
                            ("shelf_book_01a", Back(West, Mid(-430))),
                            ("trophy_generic_03a", On([0, 0])),
                            ("shelf_book_01a", Back(West, Mid(-170))),
                            ("orn_obelisk_01a", On([0, 0])),
                            ("sofa_21a_2s", Back(North, Mid(-640))),
                            ("drinks_trolley_01a", Back(North, Mid(-780))),
                            ("light_pendant_drum_07a", Lamp([-680, -300], WARM, 40, 850)),
                            ("light_panel_led_01a", Lamp([-440, -300], SOFT, 30, 700)),
                        ],
                    }])
                },
                Room {
                    but: &[(East, "Peinture bleu nuit")],
                    ..room(Use::Office, WHITE, "Moquette bleue", "Dalles de plafond", &[Part {
                        at: [300, -600, 900, 0],
                        pieces: &[
                            ("table_dining_10b", Free([530, -300], 0)),
                            ("folder_01a", On([0, 0])),
                            ("chair_office_06a", Seat(North, -40)),
                            ("chair_office_06a", Seat(North, 40)),
                            ("chair_office_06a", Seat(South, -40)),
                            ("chair_office_06a", Seat(South, 40)),
                            ("table_dining_10b", Free([702, -300], 0)),
                            ("laptop_01a", On([20, 0])),
                            ("chair_office_06a", Seat(North, -40)),
                            ("chair_office_06a", Seat(North, 40)),
                            ("chair_office_06a", Seat(South, -40)),
                            ("chair_office_06a", Seat(South, 40)),
                            ("tv_05a", Hung(East, -300, 165)),
                            ("table_console_06a", Back(North, Mid(620))),
                            ("coffee_machine_02a", On([-25, 0])),
                            ("glass_stack_01a", On([25, 0])),
                            ("light_panel_led_01a", Lamp([530, -300], CLEAR, 40, 850)),
                            ("light_panel_led_01a", Lamp([720, -300], CLEAR, 40, 850)),
                        ],
                    }])
                },
                room(Use::Office, BLACK, "Moquette grise", "Dalles de plafond", &[Part {
                    at: [-900, 0, -300, 600],
                    pieces: &[
                        ("desk_office_12a", Back(West, Mid(180))),
                        ("monitor_lcd_01a", On([-30, 12])),
                        ("monitor_lcd_01d", On([32, 12])),
                        ("chair_office_06a", Seat(East, 0)),
                        ("desk_office_12a", Back(West, Mid(420))),
                        ("monitor_lcd_01a", On([-30, 12])),
                        ("monitor_lcd_01d", On([32, 12])),
                        ("chair_office_06a", Seat(East, 0)),
                        ("tv_04b", Hung(West, 180, 185)),
                        ("tv_04b", Hung(West, 420, 185)),
                        ("cabinet_filing_04a", Back(North, Mid(-600))),
                        ("cabinet_filing_04a", Back(North, Mid(-552))),
                        ("pc_tower_01a", Back(North, Mid(-500))),
                        ("light_panel_led_01a", Lamp([-620, 300], BLUE, 38, 900)),
                    ],
                }]),
                Room {
                    but: &[(North, "Cuir capitonné")],
                    rugs: &[([390, 180, 670, 400], "Moquette grise")],
                    ..room(Use::Bedroom, "Peinture taupe", "Parquet noyer", WHITE, &[Part {
                        at: [300, 0, 700, 600],
                        pieces: &[
                            ("bed_queen_01a", Back(North, Mid(520))),
                            ("bedpillow_01b", On([-38, 72])),
                            ("bedpillow_01b", On([38, 72])),
                            ("table_side_small_14a", Back(North, Next(6))),
                            ("light_table_box_01a", On([0, 0])),
                            ("table_side_small_14a", Back(North, Mid(408))),
                            ("light_table_box_01a", On([0, 0])),
                            ("cabinet_office_07a", Back(South, Mid(535))),
                            ("chair_arm_15a", Free([642, 62], 180)),
                            ("light_pendant_bowl_03a", Lamp([510, 260], WARM, 36, 850)),
                        ],
                    }])
                },
                room(Use::Bathroom, "Marbre blanc", "Marbre noir", WHITE, &[Part {
                    at: [700, 0, 900, 600],
                    pieces: &[
                        ("7th_bath_shower", Back(North, Mid(755))),
                        ("7th_bath_vanity", Back(East, Mid(360))),
                        ("bathroom_shelving_01a", Back(East, Mid(460))),
                        ("7th_bath_toilet", Back(East, Mid(235))),
                        ("light_panel_led_01a", Lamp([800, 300], CLEAR, 32, 750)),
                    ],
                }]),
            ],
            &[
                bay([-600, -600], 420, 240),
                bay([600, -600], 380, 240),
                window(0, [-230, -600], 80),
                window(0, [230, -600], 80),
                door(9, [-300, -80], West, High),
                door(9, [300, -80], East, High),
                door(9, [-300, 100], West, Low),
                door(9, [300, 100], East, Low),
                door(9, [700, 220], East, Low),
            ],
        ),
    ],
};
