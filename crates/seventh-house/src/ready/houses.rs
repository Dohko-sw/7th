//! Homes: a modest one, two for a family, two for the rich.

use super::*;

const CREAM: &str = "Peinture crème";
const LACQUER: &str = "Laque blanche";
const METRO: &str = "Carrelage métro";

pub(super) static MODEST: Model = Model {
    key: "modest",
    name: "Petite maison modeste",
    about: "Vieux salon, coin cuisine, une chambre et un débarras",
    kind: Kind::House,
    entry: [60, -205],
    facing: 0,
    floors: &[Floor {
        stashes: &[[300, 330]],
        ..floor(
            250,
            &[
                room(Use::Living, "Papier peint rayé", "Bois gris", CREAM, &[Part {
                    at: [-380, -300, 140, 100],
                    pieces: &[
                        ("sofa_03a_2s", Back(South, Mid(-210))),
                        ("cushion_02a", On([-45, 0])),
                        ("table_side_small_17a", Back(South, Next(5))),
                        ("light_table_club_shade_05a", On([0, 0])),
                        ("chair_arm_14a_worn", Back(West, Mid(-70))),
                        ("magazine_rack_02a", Back(West, From(-175))),
                        ("drawers_unit_01h", Back(North, Mid(-220))),
                        ("tv_07a", On([0, 0])),
                        ("light_floor_club_shade_04a", Free([-345, 60], 0)),
                        ("clock_wall_01b", Hung(West, -70, 175)),
                        ("light_fan_08a", Lamp([-120, -100], AMBER, 28, 650)),
                    ],
                }]),
                room(Use::Kitchen, CREAM, "Damier vert et crème", CREAM, &[Part {
                    at: [140, -300, 400, 100],
                    pieces: &[
                        ("7th_kitchen_base_60_pale", Back(East, From(-285))),
                        ("microwave_01a", On([0, 5])),
                        ("7th_kitchen_sink_pale", Back(East, Next(0))),
                        ("7th_kitchen_hob_pale", Back(East, Next(0))),
                        ("7th_kitchen_fridge", Back(East, Next(0))),
                        ("7th_kitchen_hood", Hung(East, -115, 190)),
                        ("table_wood_cafe_01a", Back(West, Mid(-215))),
                        ("sauce_ketchup_01a", On([-10, 5])),
                        ("chair_wood_02a", Seat(South, 0)),
                        ("chair_wood_02a", Seat(North, 0)),
                        ("light_flush_bowl_02a", Lamp([265, -170], AMBER, 24, 520)),
                    ],
                }]),
                room(Use::Bedroom, "Papier peint feuillage", "Moquette bordeaux", CREAM, &[Part {
                    at: [-380, 100, 0, 470],
                    pieces: &[
                        ("bed_ky35_hse1b_01a", Back(North, Mid(-225))),
                        ("table_side_small_03a", Back(North, Next(6))),
                        ("light_table_club_shade_01a", On([0, 0])),
                        ("storage_cabinet_01a", Back(East, Mid(320))),
                        ("shoe_box_01a", On([0, 0])),
                        ("7th_bath_vanity", Back(West, Mid(165))),
                        ("light_flush_bowl_02a", Lamp([-190, 230], AMBER, 24, 560)),
                    ],
                }]),
                room(Use::Bathroom, "Grands carreaux blancs", "Damier noir et blanc", CREAM, &[Part {
                    at: [0, 100, 200, 470],
                    pieces: &[
                        ("7th_bath_shower", Back(North, Mid(52))),
                        ("washing_machine_02a", Back(East, Mid(300))),
                        ("clutter_toiletries_13a", On([0, 0])),
                        ("bathroom_shelving_01a", Back(East, Mid(405))),
                        ("towels_hanging_02b", Hung(West, 260, 150)),
                        ("7th_bath_toilet", Back(East, Mid(200))),
                        ("light_flush_bowl_02a", Lamp([100, 260], SOFT, 24, 500)),
                    ],
                }]),
                room(Use::Storage, PLASTER, "Béton ciré", PLASTER, &[Part {
                    at: [200, 100, 400, 470],
                    pieces: &[
                        ("int_storage_shelf_01b", Back(North, Mid(265))),
                        ("vacuum_01a", Back(West, Mid(390))),
                        ("light_bulb_01a", Lamp([300, 270], AMBER, 18, 450)),
                    ],
                }]),
            ],
            &[
                front(1, [60, -300], 95),
                window(2, [-210, -300], 130),
                window(2, [270, -300], 110),
                window(2, [-380, 330], 120),
                arch([140, -20], 180, 210),
                door(1, [-64, 100], North, High),
                door(1, [66, 100], North, Low),
                door(1, [300, 100], North, High),
            ],
        )
    }],
};

pub(super) static FAMILY: Model = Model {
    key: "family",
    name: "Maison familiale",
    about: "Plain-pied : grand séjour, cuisine, deux chambres et une buanderie",
    kind: Kind::House,
    entry: [70, -400],
    facing: 0,
    floors: &[Floor {
        stashes: &[[520, 440]],
        ..floor(
            270,
            &[
                Room {
                    but: &[(West, "Peinture vert sauge")],
                    rugs: &[([-470, -400, -230, -130], "Moquette grise")],
                    ..room(Use::Living, "Peinture sable", "Parquet chêne", LACQUER, &[
                        Part {
                            at: [-600, -500, 0, 0],
                            pieces: &[
                                ("table_console_08a", Back(West, Mid(-265))),
                                ("tv_03a", On([0, 0])),
                                ("sofa_11a_3s", Then(East, 290, 0)),
                                ("table_coffee_02a", Then(West, 100, 0)),
                                ("magazine_pile_01a", On([-22, 5])),
                                ("candles_01a", On([25, 0])),
                                ("chair_modern_07a", By(North, 95, 0)),
                                ("shelf_book_01a", Back(West, Mid(-110))),
                                ("books_02a", On([-20, 0])),
                                ("orn_elephant_01a", On([20, 0])),
                                ("shelf_book_02a", Back(West, Mid(-420))),
                                ("vase_19b", On([0, 0])),
                                ("light_floor_club_shade_07a", Free([-545, -45], 0)),
                                ("light_flush_circle_01a", Lamp([-350, -250], WARM, 36, 800)),
                            ],
                        },
                        Part {
                            at: [0, -500, 360, 0],
                            pieces: &[
                                ("table_dining_10b", Free([150, -190], 0)),
                                ("bowl_fruit_01a", On([0, 0])),
                                ("chair_wood_06a", Seat(North, -40)),
                                ("chair_wood_06a", Seat(North, 40)),
                                ("chair_wood_06a", Seat(South, -40)),
                                ("chair_wood_06a", Seat(South, 40)),
                                ("coatrack_01a", Free([170, -455], 0)),
                                ("shelf_metal_05b", Back(East, Mid(-420))),
                                ("globe_01a", On([0, 0])),
                                ("light_pendant_drum_07a", Lamp([150, -190], WARM, 32, 700)),
                            ],
                        },
                    ])
                },
                room(Use::Kitchen, METRO, "Carreaux hexagonaux", LACQUER, &[Part {
                    at: [360, -500, 660, 0],
                    pieces: &[
                        ("7th_kitchen_base_60_oak", Back(East, From(-485))),
                        ("microwave_04a", On([0, 5])),
                        ("7th_kitchen_sink_oak", Back(East, Next(0))),
                        ("7th_kitchen_drawers_oak", Back(East, Next(0))),
                        ("chopping_board_01a", On([-12, 0])),
                        ("knife_block_01a", On([20, 8])),
                        ("7th_kitchen_hob_oak", Back(East, Next(0))),
                        ("7th_kitchen_base_60_oak", Back(East, Next(0))),
                        ("coffee_machine_02b", On([0, 0])),
                        ("7th_kitchen_fridge", Back(East, Next(0))),
                        ("7th_kitchen_hood", Hung(East, -255, 190)),
                        ("winerack_01a", Back(West, Mid(-435))),
                        ("bread_basket_01a", On([0, 0])),
                        ("bin_21a", Back(West, From(-95))),
                        ("light_flush_bowl_03b", Lamp([510, -350], SOFT, 28, 600)),
                        ("light_flush_bowl_03b", Lamp([510, -130], SOFT, 24, 560)),
                    ],
                }]),
                room(Use::Corridor, "Peinture sable", "Parquet chêne", LACQUER, &[Part {
                    at: [-600, 0, 660, 150],
                    pieces: &[
                        ("table_side_13a", Back(West, Mid(75))),
                        ("vase_01a", On([0, 0])),
                        ("light_flush_round_05a", Lamp([-330, 75], WARM, 24, 600)),
                        ("light_flush_round_05a", Lamp([260, 75], WARM, 24, 600)),
                    ],
                }]),
                Room {
                    but: &[(North, "Peinture vert sapin")],
                    ..room(Use::Bedroom, CREAM, "Moquette grise", LACQUER, &[Part {
                        at: [-600, 150, -200, 580],
                        pieces: &[
                            ("bed_queen_01a", Back(North, Mid(-398))),
                            ("bedpillow_01b", On([-38, 72])),
                            ("bedpillow_01b", On([38, 72])),
                            ("drawers_unit_01a", Back(North, From(-310))),
                            ("light_table_club_shade_04a", On([0, 0])),
                            ("drawers_unit_01a", Back(North, Mid(-535))),
                            ("light_table_club_shade_04a", On([0, 0])),
                            ("cabinet_office_07a", Back(South, From(-575))),
                            ("cabinet_office_07a", Back(South, Next(2))),
                            ("light_pendant_bowl_03a", Lamp([-400, 300], WARM, 30, 680)),
                        ],
                    }])
                },
                room(Use::Bathroom, "Mosaïque bleue", "Grands carreaux blancs", LACQUER, &[Part {
                    at: [-200, 150, 40, 580],
                    pieces: &[
                        ("7th_bath_shower", Back(North, Mid(-140))),
                        ("7th_bath_vanity", Back(East, Mid(320))),
                        ("bathroom_shelving_01a", Back(East, Mid(430))),
                        ("7th_bath_toilet", Back(West, Mid(330))),
                        ("washing_basket_02a", Back(East, Mid(520))),
                        ("light_flush_bowl_03b", Lamp([-80, 360], CLEAR, 28, 600)),
                    ],
                }]),
                Room {
                    but: &[(East, "Peinture bleu lagon")],
                    ..room(Use::Bedroom, "Laque blanche", "Bois blanchi", LACQUER, &[Part {
                        at: [40, 150, 420, 580],
                        pieces: &[
                            ("bed_queen_01a", Back(North, Mid(145))),
                            ("bedpillow_01b", On([0, 72])),
                            ("table_side_small_13a", Back(North, Next(6))),
                            ("light_globe_lamp_01a", On([0, 0])),
                            ("desk_office_10a", Back(East, Mid(330))),
                            ("laptop_01a", On([0, 5])),
                            ("light_table_task_swing_02a", On([50, 10])),
                            ("chair_office_04a", Seat(West, 0)),
                            ("shelf_plastic_02b", Back(East, Mid(500))),
                            ("guitar_amp_02a", Back(East, Mid(205))),
                            ("light_pendant_orb_02a", Lamp([230, 330], SOFT, 30, 680)),
                        ],
                    }])
                },
                room(Use::Laundry, PLASTER, "Terrazzo", LACQUER, &[Part {
                    at: [420, 150, 660, 580],
                    pieces: &[
                        ("washing_machine_02a", Back(East, From(300))),
                        ("cleaner_row_01a", On([0, 0])),
                        ("dryer_01a", Back(East, Next(3))),
                        ("washing_basket_01a", On([0, 0])),
                        ("int_storage_shelf_01b", Back(North, Mid(485))),
                        ("int_storage_shelf_01c", Back(North, Next(5))),
                        ("clothes_horse_01a", Back(West, Mid(335))),
                        ("light_flush_bowl_03b", Lamp([540, 330], CLEAR, 24, 560)),
                    ],
                }]),
            ],
            &[
                front(5, [70, -500], 100),
                bay([-330, -500], 240, 200),
                window(1, [270, -500], 130),
                window(1, [510, -500], 140),
                window(1, [660, -40], 60),
                window(1, [-600, 380], 150),
                window(1, [660, 540], 60),
                arch([-60, 0], 180, 220),
                arch([360, -230], 200, 220),
                arch([510, 0], 130, 220),
                door(5, [-270, 150], North, High),
                door(5, [-130, 150], North, Low),
                door(5, [110, 150], North, Low),
                door(5, [500, 150], North, Low),
            ],
        )
    }],
};

pub(super) static MODERN: Model = Model {
    key: "modern",
    name: "Maison moderne à étage",
    about: "Séjour ouvert et cuisine en bas, suite parentale et deux chambres en haut",
    kind: Kind::House,
    entry: [62, 305],
    facing: 180,
    floors: &[
        Floor {
            stairs: &[stairs([-266, 273], 90, Flight::Half, 110)],
            steps: "Bois clair",
            stashes: &[[490, 230]],
            ..floor(
                280,
                &[
                    Room {
                        but: &[(West, "Tasseaux de chêne")],
                        rugs: &[([-330, -325, -90, -75], "Moquette bleue")],
                        ..room(Use::Living, LACQUER, "Parquet gris", LACQUER, &[Part {
                            at: [-450, -400, 150, 50],
                            pieces: &[
                                ("table_coffee_34a", Back(West, Mid(-200))),
                                ("tv_10a", On([0, 0])),
                                ("speaker_03a", Back(West, Mid(-320))),
                                ("speaker_03a", Back(West, Mid(-80))),
                                ("sofa_33a_3s", Free([-75, -200], -90)),
                                ("table_coffee_23a", Then(West, 100, 0)),
                                ("orn_tray_01a", On([-15, 0])),
                                ("candle_03a", On([25, 0])),
                                ("chair_modern_21a", By(North, 95, 0)),
                                ("light_floor_arc_01a", Free([-395, -5], 0)),
                                ("shelf_book_01a", Back(South, Mid(85))),
                                ("orn_modern_04a", On([-20, 0])),
                                ("books_05a", On([20, 0])),
                                ("light_flush_round_05a", Lamp([-220, -190], WARM, 36, 780)),
                            ],
                        }])
                    },
                    room(Use::Kitchen, LACQUER, "Grands carreaux blancs", LACQUER, &[Part {
                        at: [150, -400, 600, 50],
                        pieces: &[
                            ("7th_kitchen_base_60_pale", Back(East, From(-385))),
                            ("coffee_machine_02a", On([0, 0])),
                            ("7th_kitchen_sink_pale", Back(East, Next(0))),
                            ("7th_kitchen_drawers_pale", Back(East, Next(0))),
                            ("knife_block_01a", On([-18, 8])),
                            ("blender_01a", On([15, 5])),
                            ("7th_kitchen_hob_pale", Back(East, Next(0))),
                            ("7th_kitchen_fridge", Back(East, Next(0))),
                            ("7th_kitchen_hood", Hung(East, -155, 190)),
                            ("table_garden_03a", Free([341, -165], 90)),
                            ("orn_bowl_02a", On([0, 0])),
                            ("chair_modern_06a", Seat(West, -35)),
                            ("chair_modern_06a", Seat(West, 35)),
                            ("chair_modern_06a", Seat(East, -35)),
                            ("chair_modern_06a", Seat(East, 35)),
                            ("drinks_trolley_01a", Back(South, Mid(215))),
                            ("light_pendant_shade_13a", Lamp([341, -165], WARM, 32, 700)),
                            ("light_flush_round_05a", Lamp([510, -240], SOFT, 24, 520)),
                        ],
                    }]),
                    room(Use::Hall, LACQUER, "Parquet gris", LACQUER, &[Part {
                        at: [-450, 50, 150, 400],
                        pieces: &[
                            ("table_console_06a", Back(South, Mid(-200))),
                            ("light_table_cylinder_02a", On([-35, 0])),
                            ("orn_tray_01a", On([20, 0])),
                            ("coatrack_02a", Back(South, Mid(-90))),
                            ("light_pendant_orb_02c", Lamp([40, 190], WARM, 30, 650)),
                        ],
                    }]),
                    room(Use::Bathroom, "Ardoise", "Ardoise", LACQUER, &[Part {
                        at: [150, 50, 380, 400],
                        pieces: &[
                            ("7th_bath_shower", Back(North, Mid(205))),
                            ("7th_bath_vanity", Back(East, Mid(230))),
                            ("bathroom_shelving_01a", Back(East, Mid(340))),
                            ("7th_bath_toilet", Back(East, Mid(130))),
                            ("light_flush_round_05a", Lamp([265, 220], CLEAR, 26, 560)),
                        ],
                    }]),
                    room(Use::Laundry, PLASTER, "Béton ciré", LACQUER, &[Part {
                        at: [380, 50, 600, 400],
                        pieces: &[
                            ("washing_machine_02a", Back(North, From(395))),
                            ("towel_pile_2h_01a", On([0, 0])),
                            ("dryer_01a", Back(North, Next(3))),
                            ("shelf_metal_01a", Back(East, Mid(200))),
                            ("light_flush_bowl_03b", Lamp([490, 220], CLEAR, 22, 520)),
                        ],
                    }]),
                ],
                &[
                    front(9, [62, 400], 100),
                    bay([-250, -400], 260, 205),
                    bay([370, -400], 200, 205),
                    window(1, [600, 330], 100),
                    arch([40, 50], 170, 230),
                    arch([150, -165], 230, 230),
                    door(4, [150, 145], East, Low),
                    door(4, [470, 50], North, Low),
                ],
            )
        },
        floor(
            270,
            &[
                room(Use::Hall, LACQUER, "Parquet gris", LACQUER, &[Part {
                    at: [-450, 50, 150, 400],
                    pieces: &[
                        ("shelf_book_02a", Back(West, Mid(105))),
                        ("vase_08a", On([0, 0])),
                        ("light_flush_round_05a", Lamp([30, 230], WARM, 26, 620)),
                    ],
                }]),
                Room {
                    but: &[(West, "Peinture taupe")],
                    ..room(Use::Bedroom, LACQUER, "Moquette grise", LACQUER, &[Part {
                        at: [-450, -400, -20, 50],
                        pieces: &[
                            ("bed_queen_01a", Back(West, Mid(-170))),
                            ("bedpillow_01b", On([-38, 72])),
                            ("bedpillow_01b", On([38, 72])),
                            ("table_side_small_08a", Back(West, From(-78))),
                            ("light_table_cylinder_02a", On([0, 0])),
                            ("table_side_small_08a", Back(West, Mid(-285))),
                            ("light_table_cylinder_02a", On([0, 0])),
                            ("cabinet_office_07a", Back(East, Mid(-270))),
                            ("chair_modern_09a", Free([-85, -120], -90)),
                            ("light_pendant_drum_07a", Lamp([-220, -170], WARM, 30, 680)),
                        ],
                    }])
                },
                Room {
                    but: &[(South, "Lambris bleu nuit")],
                    ..room(Use::Bedroom, LACQUER, "Parquet gris", LACQUER, &[Part {
                        at: [-20, -400, 380, 50],
                        pieces: &[
                            ("bed_queen_01a", Back(South, Mid(180))),
                            ("bedpillow_01b", On([-38, 72])),
                            ("bedpillow_01b", On([38, 72])),
                            ("table_side_small_14a", Back(South, From(270))),
                            ("light_table_club_shade_04a", On([0, 0])),
                            ("table_side_small_14a", Back(South, Mid(65))),
                            ("light_table_club_shade_04a", On([0, 0])),
                            ("cabinet_office_07a", Back(West, Mid(-130))),
                            ("table_dressing_01a", Back(North, Mid(230))),
                            ("jewel_mirror_01a", On([0, 5])),
                            ("jewel_bust_01a", On([32, 5])),
                            ("chair_stool_20a", Seat(South, 0)),
                            ("light_pendant_bowl_03a", Lamp([180, -120], WARM, 32, 700)),
                        ],
                    }])
                },
                room(Use::Bathroom, "Marbre blanc", "Marbre blanc", LACQUER, &[Part {
                    at: [380, -400, 600, 50],
                    pieces: &[
                        ("7th_bath_shower", Back(South, Mid(440))),
                        ("7th_bath_vanity", Back(East, Mid(-130))),
                        ("bathroom_shelving_01a", Back(East, Mid(-20))),
                        ("7th_bath_toilet", Back(East, Mid(-240))),
                        ("light_flush_round_05a", Lamp([490, -170], CLEAR, 28, 600)),
                    ],
                }]),
                Room {
                    but: &[(South, "Peinture jaune miel")],
                    ..room(Use::Bedroom, LACQUER, "Bois clair", LACQUER, &[Part {
                        at: [150, 50, 600, 400],
                        pieces: &[
                            ("bed_queen_01a", Back(East, Mid(290))),
                            ("bedpillow_01b", On([0, 72])),
                            ("desk_office_10c", Back(South, Mid(400))),
                            ("monitor_lcd_01d", On([0, 12])),
                            ("pc_keyboard_01a", On([0, -18])),
                            ("light_table_task_swing_02a", On([55, 10])),
                            ("chair_office_06a", Seat(North, 0)),
                            ("shelf_book_01a", Back(North, Mid(260))),
                            ("soccerball_01a", On([-20, 0])),
                            ("guitar_electric_01a", Back(South, Mid(520))),
                            ("light_pendant_orb_02a", Lamp([330, 230], SOFT, 30, 680)),
                        ],
                    }])
                },
            ],
            &[
                window(1, [-250, -400], 180),
                window(1, [-450, -20], 80),
                window(1, [600, 130], 110),
                window(1, [450, 400], 160),
                door(4, [-82, 50], South, High),
                door(4, [46, 50], South, Low),
                door(4, [380, -60], East, High),
                door(4, [150, 200], East, Low),
            ],
        ),
    ],
};

pub(super) static VILLA: Model = Model {
    key: "villa",
    name: "Villa contemporaine",
    about: "Haut de gamme : salon sur deux hauteurs, mezzanine, trois suites et cave à vin",
    kind: Kind::House,
    entry: [140, 440],
    facing: 180,
    floors: &[
        Floor {
            stairs: &[stairs([-103, 360], 0, Flight::Half, 130)],
            steps: "Marbre noir",
            stashes: &[[-320, 470], [620, 160]],
            ..floor(
                299,
                &[
                    Room {
                        but: &[(West, "Pierre de taille")],
                        rugs: &[([-590, -430, -300, -70], "Moquette grise")],
                        ..room(Use::Living, LACQUER, "Marbre blanc", LACQUER, &[
                            Part {
                                at: [-750, -550, 50, 50],
                                pieces: &[
                                    ("table_coffee_34a", Back(West, Mid(-250))),
                                    ("tv_10a", On([0, 0])),
                                    ("speaker_03a", Back(West, Mid(-370))),
                                    ("speaker_03a", Back(West, Mid(-130))),
                                    ("sofa_39a_4s", Free([-265, -250], -90)),
                                    ("table_coffee_12a", Then(West, 105, 0)),
                                    ("champagne_bleuterd_bottle_01a", On([-10, 0])),
                                    ("candles_03a", On([15, 5])),
                                    ("chair_arm_19a", By(South, 100, 0)),
                                    ("chair_arm_19a", By(North, 100, 0)),
                                    ("table_console_04a", Back(North, Mid(-130))),
                                    ("orn_horse_01b", On([-30, 0])),
                                    ("light_table_urn_02a", On([25, 0])),
                                    ("art_sculpture_01b", Free([-690, -490], 0)),
                                    ("art_sculpture_01a", Free([-690, -10], 0)),
                                    ("chair_leather_02a", Free([-20, -470], -45)),
                                    ("light_floor_torchiere_05a", Free([-110, -500], 0)),
                                ],
                            },
                            Part {
                                at: [50, -550, 400, 50],
                                pieces: &[
                                    ("table_garden_03a", Free([210, -315], 90)),
                                    ("candlestick_02c", On([0, 0])),
                                    ("chair_modern_06a", Seat(West, -35)),
                                    ("chair_modern_06a", Seat(West, 35)),
                                    ("chair_modern_06a", Seat(East, -35)),
                                    ("chair_modern_06a", Seat(East, 35)),
                                    ("table_garden_03a", Free([210, -174], 90)),
                                    ("orn_bowl_02a", On([0, 0])),
                                    ("chair_modern_06a", Seat(West, -35)),
                                    ("chair_modern_06a", Seat(West, 35)),
                                    ("chair_modern_06a", Seat(East, -35)),
                                    ("chair_modern_06a", Seat(East, 35)),
                                    ("light_chandelier_01a", Lamp([210, -245], WARM, 42, 900)),
                                ],
                            },
                        ])
                    },
                    Room {
                        but: &[(East, "Marbre noir")],
                        ..room(Use::Kitchen, LACQUER, "Marbre blanc", LACQUER, &[Part {
                            at: [400, -550, 750, 50],
                            pieces: &[
                                ("7th_kitchen_base_60_pale", Back(East, From(-535))),
                                ("microwave_04a", On([0, 5])),
                                ("7th_kitchen_base_60_pale", Back(East, Next(0))),
                                ("coffee_machine_02a", On([0, 0])),
                                ("7th_kitchen_sink_pale", Back(East, Next(0))),
                                ("7th_kitchen_drawers_pale", Back(East, Next(0))),
                                ("knife_block_01a", On([-20, 8])),
                                ("chopping_board_02a", On([12, 0])),
                                ("7th_kitchen_hob_pale", Back(East, Next(0))),
                                ("7th_kitchen_base_60_pale", Back(East, Next(0))),
                                ("blender_01a", On([-15, 5])),
                                ("jug_water_01a", On([15, 0])),
                                ("7th_kitchen_hood", Hung(East, -245, 190)),
                                ("bar_fridge_02a", Back(South, Mid(480))),
                                ("7th_kitchen_fridge", Back(South, Next(5))),
                                ("counter_cafe_02a", Free([548, -290], -90)),
                                ("chair_stool_12a", Seat(West, 0)),
                                ("light_pendant_shade_17a", Lamp([548, -290], WARM, 26, 560)),
                                ("light_flush_round_05a", Lamp([570, -90], SOFT, 28, 600)),
                            ],
                        }])
                    },
                    room(Use::Hall, LACQUER, "Marbre blanc", LACQUER, &[Part {
                        at: [-250, 50, 250, 550],
                        pieces: &[
                            ("table_console_04a", Back(East, Mid(325))),
                            ("light_table_urn_08a", On([-30, 0])),
                            ("vase_06a", On([25, 0])),
                            ("light_pendant_orb_02c", Lamp([140, 290], WARM, 36, 800)),
                        ],
                    }]),
                    Room {
                        but: &[(West, "Tasseaux noirs")],
                        ..room(Use::Office, "Peinture taupe", "Parquet noyer", LACQUER, &[Part {
                            at: [-750, 50, -250, 550],
                            pieces: &[
                                ("shelf_book_01a", Back(West, From(150))),
                                ("books_03a", On([-20, 0])),
                                ("shelf_book_01a", Back(West, Next(2))),
                                ("trophy_generic_03a", On([0, 0])),
                                ("shelf_book_01a", Back(West, Next(2))),
                                ("globe_01a", On([0, 0])),
                                ("desk_office_12a", Free([-500, 285], -90)),
                                ("laptop_02a", On([0, -5])),
                                ("light_table_task_swing_02a", On([50, 10])),
                                ("orn_glasspot_01a", On([-50, 10])),
                                ("chair_office_09a", Seat(West, 0)),
                                ("chair_modern_14a", By(East, 10, 0)),
                                ("sofa_21a_2s", Back(North, Mid(-560))),
                                ("drinks_trolley_01a", Back(North, Mid(-420))),
                                ("light_pendant_drum_07a", Lamp([-500, 285], WARM, 36, 800)),
                            ],
                        }])
                    },
                    room(Use::Bathroom, "Travertin", "Travertin", LACQUER, &[Part {
                        at: [250, 50, 500, 550],
                        pieces: &[
                            ("7th_bath_shower", Back(North, Mid(310))),
                            ("7th_bath_vanity", Back(East, Mid(300))),
                            ("washing_machine_02a", Back(East, Mid(400))),
                            ("towel_pile_3h_01c", On([0, 0])),
                            ("dryer_01a", Back(East, Mid(470))),
                            ("7th_bath_toilet", Back(East, Mid(200))),
                            ("7th_bath_tub", Back(South, Mid(380))),
                            ("light_flush_round_05a", Lamp([375, 300], CLEAR, 30, 650)),
                        ],
                    }]),
                    room(Use::Bar, "Pierre sèche", "Ardoise", "Bois foncé", &[Part {
                        at: [500, 50, 750, 550],
                        pieces: &[
                            ("wine_displayrack_02a", Back(East, From(255))),
                            ("wine_displayrack_02a", Back(East, Next(2))),
                            ("wine_displayrack_01a", Back(East, Next(2))),
                            ("bar_fridge_02a", Back(North, Mid(560))),
                            ("table_16a", Free([575, 360], 0)),
                            ("glass_wine_01a", On([-10, 8])),
                            ("wine_chateau_bottle_01a", On([8, 0])),
                            ("chair_stool_10a", Seat(South, 0)),
                            ("light_pendant_shade_15a", Lamp([610, 300], AMBER, 24, 600)),
                        ],
                    }]),
                ],
                &[
                    front(3, [140, 550], 170),
                    bay([-520, -550], 320, 250),
                    bay([-180, -550], 200, 250),
                    bay([210, -550], 240, 250),
                    window(1, [-600, 550], 180),
                    arch([140, 50], 200, 260),
                    arch([400, -60], 180, 260),
                    door(0, [-313, 50], North, High),
                    door(0, [250, 190], East, Low),
                    door(0, [600, 50], North, Low),
                ],
            )
        },
        Floor {
            voids: &[[-740, -540, -130, -95]],
            ..floor(
                300,
                &[
                    room(Use::Living, LACQUER, "Parquet noyer", LACQUER, &[
                        Part {
                            at: [-750, -550, 50, 50],
                            pieces: &[
                                ("bench_int_03a", Back(East, Mid(-420))),
                                ("light_chandelier_01a", Lamp([-570, -315], WARM, 60, 1300)),
                                ("light_chandelier_01a", Lamp([-300, -315], WARM, 60, 1300)),
                            ],
                        },
                        Part {
                            at: [-250, 50, 250, 550],
                            pieces: &[
                                ("shelf_book_01a", Back(North, Mid(140))),
                                ("orn_dancer_01a", On([0, 0])),
                                ("light_pendant_orb_02c", Lamp([140, 300], WARM, 30, 750)),
                            ],
                        },
                    ]),
                    Room {
                        but: &[(West, "Peinture vert sapin")],
                        ..room(Use::Bedroom, LACQUER, "Parquet noyer", LACQUER, &[Part {
                            at: [-750, 50, -250, 550],
                            pieces: &[
                                ("bed_queen_01a", Back(West, Mid(300))),
                                ("bedpillow_01b", On([-38, 72])),
                                ("bedpillow_01b", On([38, 72])),
                                ("table_side_small_14a", Back(West, From(395))),
                                ("light_table_club_shade_04a", On([0, 0])),
                                ("table_side_small_14a", Back(West, Mid(188))),
                                ("light_table_club_shade_04a", On([0, 0])),
                                ("cabinet_office_07a", Back(East, Mid(330))),
                                ("cabinet_office_07a", Back(East, Mid(424))),
                                ("chair_arm_15a", Free([-470, 490], 0)),
                                ("light_pendant_bowl_03a", Lamp([-500, 290], WARM, 34, 780)),
                            ],
                        }])
                    },
                    Room {
                        but: &[(East, "Cuir capitonné")],
                        rugs: &[([200, -420, 380, -140], "Moquette à motifs")],
                        ..room(Use::Bedroom, "Peinture taupe", "Parquet noyer", "Caissons blancs", &[Part {
                            at: [50, -550, 500, 50],
                            pieces: &[
                                ("bed_queen_01a", Back(East, Mid(-280))),
                                ("bedpillow_01b", On([-38, 72])),
                                ("bedpillow_01b", On([38, 72])),
                                ("table_side_small_14a", Back(East, From(-192))),
                                ("light_table_box_01a", On([0, 0])),
                                ("table_side_small_14a", Back(East, Mid(-392))),
                                ("light_table_box_01a", On([0, 0])),
                                ("table_console_04a", Back(West, Mid(-280))),
                                ("tv_10a", On([0, 0])),
                                ("chair_arm_19a", Free([135, -465], 135)),
                                ("light_chandelier_01a", Lamp([230, -280], WARM, 36, 850)),
                            ],
                        }])
                    },
                    room(Use::Dressing, "Tasseaux de chêne", "Moquette grise", LACQUER, &[Part {
                        at: [500, -550, 750, -250],
                        pieces: &[
                            ("cabinet_office_07a", Back(East, From(-535))),
                            ("cabinet_office_07a", Back(East, Next(1))),
                            ("cabinet_office_07a", Back(East, Next(1))),
                            ("table_dressing_01a", Back(North, Mid(570))),
                            ("jewel_mirror_01a", On([0, 5])),
                            ("jewel_bust_02b", On([32, 5])),
                            ("light_flush_round_05a", Lamp([625, -400], SOFT, 28, 600)),
                        ],
                    }]),
                    room(Use::Bathroom, "Marbre noir", "Marbre blanc", LACQUER, &[Part {
                        at: [500, -250, 750, 50],
                        pieces: &[
                            ("7th_bath_shower", Back(South, Mid(690))),
                            ("7th_bath_vanity", Back(East, Mid(-50))),
                            ("7th_bath_toilet", Back(South, Mid(550))),
                            ("light_flush_round_05a", Lamp([625, -90], CLEAR, 30, 620)),
                        ],
                    }]),
                    room(Use::Bathroom, "Zellige vert", "Terrazzo", LACQUER, &[Part {
                        at: [250, 50, 750, 250],
                        pieces: &[
                            ("7th_bath_shower", Back(East, Mid(190))),
                            ("7th_bath_vanity", Back(South, Mid(520))),
                            ("7th_bath_toilet", Back(South, Mid(620))),
                            ("light_flush_round_05a", Lamp([500, 150], CLEAR, 30, 680)),
                        ],
                    }]),
                    Room {
                        but: &[(North, "Papier peint éventails")],
                        ..room(Use::Bedroom, LACQUER, "Parquet noyer", LACQUER, &[Part {
                            at: [250, 250, 750, 550],
                            pieces: &[
                                ("bed_queen_01a", Back(East, Mid(425))),
                                ("bedpillow_01b", On([-38, 72])),
                                ("bedpillow_01b", On([38, 72])),
                                ("table_side_small_14b", Back(East, Mid(310))),
                                ("light_table_club_shade_04a", On([0, 0])),
                                ("cabinet_office_07a", Back(North, Mid(310))),
                                ("cabinet_office_07a", Back(North, Next(1))),
                                ("light_pendant_drum_07a", Lamp([440, 400], WARM, 32, 720)),
                            ],
                        }])
                    },
                ],
                &[
                    bay([-520, -550], 320, 230),
                    bay([-180, -550], 200, 230),
                    bay([290, -550], 260, 230),
                    window(1, [-520, 550], 180),
                    window(1, [650, 550], 120),
                    door(0, [-313, 50], North, High),
                    door(0, [50, -18], East, High),
                    door(0, [500, -485], East, Low),
                    door(0, [500, -65], East, High),
                    door(0, [250, 125], East, Low),
                    door(0, [250, 330], East, Low),
                ],
            )
        },
    ],
};

pub(super) static MANOR: Model = Model {
    key: "manor",
    name: "Manoir de prestige",
    about: "Très haut de gamme : trois niveaux, hall en marbre, quatre chambres, billard, sport et cinéma",
    kind: Kind::House,
    entry: [0, -495],
    facing: 0,
    floors: &[
        Floor {
            stairs: &[stairs([0, 375], 0, Flight::Half, 140)],
            steps: "Marbre blanc",
            stashes: &[[-360, 290], [380, 530]],
            ..floor(
                340,
                &[
                    Room {
                        rugs: &[([-85, -480, 85, 60], "Moquette bordeaux")],
                        ..room(Use::Hall, "Lambris blanc", "Marbre blanc", "Caissons blancs", &[Part {
                            at: [-300, -600, 300, 600],
                            pieces: &[
                                ("art_sculpture_01c", Free([-200, -520], 0)),
                                ("art_sculpture_01b", Free([200, -520], 0)),
                                ("table_console_03a", Back(West, Mid(-70))),
                                ("light_table_urn_08a", On([-35, 0])),
                                ("orn_horse_01b", On([20, 0])),
                                ("table_console_03a", Back(East, Mid(-70))),
                                ("light_table_urn_08a", On([-35, 0])),
                                ("vase_06a", On([20, 0])),
                                ("clock_grandfather_01a", Back(East, Mid(60))),
                                ("light_chandelier_01a", Lamp([0, -350], WARM, 44, 1000)),
                                ("light_chandelier_01a", Lamp([0, 40], WARM, 40, 900)),
                            ],
                        }])
                    },
                    Room {
                        but: &[(West, "Peinture bordeaux")],
                        rugs: &[([-720, -480, -420, -120], "Moquette à motifs")],
                        ..room(Use::Living, "Papier peint éventails", "Parquet à chevrons", "Caissons en bois", &[Part {
                            at: [-800, -600, -300, 0],
                            pieces: &[
                                ("table_coffee_26a", Free([-550, -300], 0)),
                                ("orn_tray_01a", On([-20, 0])),
                                ("candlestick_02c", On([25, 0])),
                                ("sofa_41a_2s", By(North, 100, 0)),
                                ("sofa_41a_2s", By(South, 100, 0)),
                                ("chair_ornate_01b", By(West, 100, 0)),
                                ("shelf_book_01a", Back(West, From(-560))),
                                ("books_04a", On([0, 0])),
                                ("light_floor_club_shade_02a", Free([-745, -60], 0)),
                                ("clock_wall_01b", Hung(West, -300, 200)),
                                ("light_chandelier_01a", Lamp([-550, -300], WARM, 42, 900)),
                            ],
                        }])
                    },
                    Room {
                        but: &[(West, "Bois foncé")],
                        ..room(Use::Office, "Peinture vert sapin", "Parquet noyer", "Caissons en bois", &[Part {
                            at: [-800, 0, -300, 350],
                            pieces: &[
                                ("shelf_book_01a", Back(West, From(40))),
                                ("books_01a", On([0, 0])),
                                ("shelf_book_01a", Back(West, Next(2))),
                                ("globe_01a", On([0, 0])),
                                ("shelf_book_01a", Back(West, Next(2))),
                                ("bird_taxidermy_06a", On([0, 0])),
                                ("desk_metal_01a", Free([-560, 175], -90)),
                                ("books_artisan_01a", On([-45, 5])),
                                ("light_table_club_shade_05a", On([45, 5])),
                                ("chair_office_09a", Seat(West, 0)),
                                ("chair_leather_02a", By(East, 10, 0)),
                                ("light_pendant_bowl_01a", Lamp([-560, 175], WARM, 34, 750)),
                            ],
                        }])
                    },
                    room(Use::Bathroom, "Marbre vert", "Marbre blanc", LACQUER, &[Part {
                        at: [-800, 350, -300, 600],
                        pieces: &[
                            ("7th_bath_shower", Back(West, Mid(530))),
                            ("7th_bath_vanity", Back(South, Mid(-560))),
                            ("bathroom_shelving_01a", Back(South, Mid(-460))),
                            ("7th_bath_toilet", Back(North, Mid(-560))),
                            ("light_flush_round_05a", Lamp([-540, 475], CLEAR, 32, 720)),
                        ],
                    }]),
                    Room {
                        rugs: &[([410, -520, 710, -90], "Moquette bordeaux")],
                        ..room(Use::Dining, "Lambris vert sauge", "Parquet à chevrons", "Caissons blancs", &[Part {
                            at: [300, -600, 800, 0],
                            pieces: &[
                                ("table_dining_10b", Free([560, -410], 90)),
                                ("candlestick_02c", On([0, 0])),
                                ("chair_wood_20a", Seat(West, -40)),
                                ("chair_wood_20a", Seat(West, 40)),
                                ("chair_wood_20a", Seat(East, -40)),
                                ("chair_wood_20a", Seat(East, 40)),
                                ("table_dining_10b", Free([560, -238], 90)),
                                ("bowl_fruit_02a", On([0, 0])),
                                ("chair_wood_20a", Seat(West, -40)),
                                ("chair_wood_20a", Seat(West, 40)),
                                ("chair_wood_20a", Seat(East, -40)),
                                ("chair_wood_20a", Seat(East, 40)),
                                ("table_console_05a", Back(East, Mid(-80))),
                                ("wine_row_01a", On([0, 0])),
                                ("light_chandelier_01a", Lamp([560, -325], WARM, 42, 900)),
                            ],
                        }])
                    },
                    room(Use::Kitchen, METRO, "Damier noir et blanc", LACQUER, &[Part {
                        at: [300, 0, 800, 600],
                        pieces: &[
                            ("7th_kitchen_base_60_oak", Back(East, From(20))),
                            ("coffee_machine_02a", On([0, 0])),
                            ("7th_kitchen_base_60_oak", Back(East, Next(0))),
                            ("microwave_04a", On([0, 5])),
                            ("7th_kitchen_sink_oak", Back(East, Next(0))),
                            ("7th_kitchen_drawers_oak", Back(East, Next(0))),
                            ("knife_block_01a", On([-20, 8])),
                            ("chopping_board_01a", On([12, 0])),
                            ("7th_kitchen_hob_oak", Back(East, Next(0))),
                            ("7th_kitchen_base_60_oak", Back(East, Next(0))),
                            ("bread_basket_01a", On([0, 0])),
                            ("7th_kitchen_base_80_oak", Back(East, Next(0))),
                            ("plate_stack_01a", On([0, 0])),
                            ("7th_kitchen_hood", Hung(East, 310, 190)),
                            ("7th_kitchen_fridge", Back(North, Mid(730))),
                            ("7th_kitchen_tall_oak", Back(North, Mid(655))),
                            ("wine_displayrack_01a", Back(North, Mid(500))),
                            ("counter_cafe_02a", Free([560, 290], -90)),
                            ("chair_stool_04a", Seat(West, 0)),
                            ("light_pendant_shade_15a", Lamp([560, 180], WARM, 32, 720)),
                            ("light_pendant_shade_15a", Lamp([560, 430], WARM, 30, 700)),
                        ],
                    }]),
                ],
                &[
                    front(3, [0, -600], 180),
                    window(3, [-200, -600], 120),
                    window(3, [200, -600], 120),
                    window(3, [-650, -600], 180),
                    window(3, [-450, -600], 140),
                    window(3, [560, -600], 220),
                    window(3, [800, 540], 80),
                    arch([-300, -300], 220, 270),
                    arch([300, -300], 220, 270),
                    arch([550, 0], 200, 260),
                    door(5, [-300, 90], West, Low),
                    door(5, [-300, 475], West, High),
                ],
            )
        },
        Floor {
            stairs: &[stairs([0, -388], 180, Flight::Half, 140)],
            steps: "Marbre blanc",
            ..floor(
                300,
                &[
                    room(Use::Hall, "Lambris blanc", "Parquet à chevrons", LACQUER, &[Part {
                        at: [-300, -600, 300, 600],
                        pieces: &[
                            ("table_console_05a", Back(West, Mid(60))),
                            ("light_table_urn_03a", On([-30, 0])),
                            ("orn_dancer_01a", On([20, 0])),
                            ("chair_stool_19a", Back(East, Mid(85))),
                            ("light_chandelier_01a", Lamp([0, 0], WARM, 40, 950)),
                        ],
                    }]),
                    Room {
                        but: &[(West, "Cuir capitonné")],
                        rugs: &[([-600, -500, -430, -120], "Moquette à motifs")],
                        ..room(Use::Bedroom, "Peinture taupe", "Parquet à chevrons", "Caissons blancs", &[Part {
                            at: [-800, -600, -300, 0],
                            pieces: &[
                                ("bed_queen_01a", Back(West, Mid(-320))),
                                ("bedpillow_01b", On([-38, 72])),
                                ("bedpillow_01b", On([38, 72])),
                                ("drawers_unit_01a", Back(West, From(-230))),
                                ("light_table_urn_08a", On([0, 0])),
                                ("drawers_unit_01a", Back(West, Mid(-458))),
                                ("light_table_urn_08a", On([0, 0])),
                                ("table_console_05a", Back(East, Mid(-320))),
                                ("tv_10a", On([0, 0])),
                                ("cabinet_office_07a", Back(East, From(-560))),
                                ("chair_ornate_01a", Free([-420, -520], 180)),
                                ("light_chandelier_01a", Lamp([-540, -300], WARM, 36, 850)),
                            ],
                        }])
                    },
                    room(Use::Bathroom, "Marbre noir", "Marbre blanc", LACQUER, &[Part {
                        at: [-800, 0, -300, 250],
                        pieces: &[
                            ("7th_bath_shower", Back(West, Mid(190))),
                            ("7th_bath_vanity", Back(North, Mid(-560))),
                            ("bathroom_shelving_01a", Back(North, Mid(-460))),
                            ("7th_bath_toilet", Back(South, Mid(-485))),
                            ("7th_bath_tub", Back(South, Mid(-704))),
                            ("light_flush_round_05a", Lamp([-540, 125], CLEAR, 32, 720)),
                        ],
                    }]),
                    Room {
                        but: &[(North, "Peinture bleu nuit")],
                        ..room(Use::Bedroom, LACQUER, "Moquette bleue", LACQUER, &[Part {
                            at: [-800, 250, -300, 600],
                            pieces: &[
                                ("bed_queen_01a", Back(West, Mid(425))),
                                ("bedpillow_01b", On([-38, 72])),
                                ("bedpillow_01b", On([38, 72])),
                                ("table_side_small_05a", Back(West, Mid(540))),
                                ("light_table_club_shade_05a", On([0, 0])),
                                ("table_side_small_05a", Back(West, Mid(310))),
                                ("light_table_club_shade_05a", On([0, 0])),
                                ("cabinet_office_07a", Back(East, Mid(470))),
                                ("light_pendant_bowl_01a", Lamp([-530, 425], WARM, 32, 740)),
                            ],
                        }])
                    },
                    Room {
                        but: &[(East, "Papier peint feuillage")],
                        ..room(Use::Bedroom, LACQUER, "Parquet à chevrons", LACQUER, &[Part {
                            at: [300, -600, 800, -150],
                            pieces: &[
                                ("bed_queen_01a", Back(East, Mid(-375))),
                                ("bedpillow_01b", On([-38, 72])),
                                ("bedpillow_01b", On([38, 72])),
                                ("drawers_unit_01a", Back(East, From(-285))),
                                ("light_table_club_shade_01a", On([0, 0])),
                                ("drawers_unit_01a", Back(East, Mid(-513))),
                                ("light_table_club_shade_01a", On([0, 0])),
                                ("cabinet_office_07a", Back(West, Mid(-420))),
                                ("cabinet_office_07a", Back(West, Mid(-515))),
                                ("light_pendant_bowl_01a", Lamp([520, -375], WARM, 32, 760)),
                            ],
                        }])
                    },
                    room(Use::Bathroom, "Zellige vert", "Damier vert et crème", LACQUER, &[Part {
                        at: [300, -150, 800, 100],
                        pieces: &[
                            ("7th_bath_shower", Back(East, Mid(40))),
                            ("7th_bath_vanity", Back(South, Mid(560))),
                            ("bathroom_shelving_01a", Back(South, Mid(660))),
                            ("7th_bath_toilet", Back(East, Mid(-95))),
                            ("7th_bath_tub", Back(North, Mid(503))),
                            ("light_flush_round_05a", Lamp([550, -25], CLEAR, 32, 720)),
                        ],
                    }]),
                    Room {
                        but: &[(North, "Lambris bleu nuit")],
                        ..room(Use::Bedroom, LACQUER, "Parquet à chevrons", LACQUER, &[Part {
                            at: [300, 100, 800, 600],
                            pieces: &[
                                ("bed_queen_01a", Back(North, Mid(560))),
                                ("bedpillow_01b", On([-38, 72])),
                                ("bedpillow_01b", On([38, 72])),
                                ("table_side_small_05a", Back(North, Next(6))),
                                ("light_table_club_shade_05a", On([0, 0])),
                                ("table_side_small_05a", Back(North, Mid(445))),
                                ("light_table_club_shade_05a", On([0, 0])),
                                ("desk_office_10a", Back(South, Mid(600))),
                                ("laptop_01a", On([0, 5])),
                                ("chair_office_03a", Seat(North, 0)),
                                ("cabinet_office_07a", Back(East, Mid(330))),
                                ("light_pendant_bowl_01a", Lamp([560, 310], WARM, 34, 800)),
                            ],
                        }])
                    },
                ],
                &[
                    window(3, [-550, -600], 220),
                    window(3, [560, -600], 220),
                    window(3, [-550, 600], 200),
                    window(3, [800, 500], 120),
                    door(5, [-300, -80], West, High),
                    door(5, [-560, 0], North, High),
                    door(5, [-300, 330], West, Low),
                    door(5, [300, -240], East, High),
                    door(5, [300, -30], East, High),
                    door(5, [300, 200], East, Low),
                ],
            )
        },
        floor(
            300,
            &[
                room(Use::Hall, "Lambris blanc", "Parquet à chevrons", LACQUER, &[Part {
                    at: [-300, -600, 300, 600],
                    pieces: &[
                        ("sofa_41a_2s", Back(North, Mid(0))),
                        ("table_coffee_26a", Then(South, 100, 0)),
                        ("orn_crystal_02a", On([0, 0])),
                        ("shelf_book_01a", Back(West, Mid(420))),
                        ("shelf_book_01a", Back(East, Mid(420))),
                        ("light_chandelier_01a", Lamp([0, 200], WARM, 42, 1000)),
                    ],
                }]),
                Room {
                    rugs: &[([-720, -500, -400, -100], "Moquette bordeaux")],
                    ..room(Use::Games, "Bois foncé", "Parquet noyer", "Caissons en bois", &[Part {
                        at: [-800, -600, -300, 600],
                        pieces: &[
                            ("pool_table_01a", Free([-560, -300], 0)),
                            ("bar_fridge_02a", Back(North, Mid(-740))),
                            ("bar_fridge_01a", Back(North, Next(4))),
                            ("counter_cafe_02a", Free([-640, 390], 180)),
                            ("chair_stool_04a", Seat(South, 0)),
                            ("sofa_28a_3s", Back(West, Mid(120))),
                            ("table_coffee_26b", Then(East, 100, 0)),
                            ("ashtray_01a", On([0, 0])),
                            ("piano_keyboard_02a", Back(East, Mid(420))),
                            ("shelf_book_01a", Back(East, Mid(-400))),
                            ("trophy_generic_03a", On([0, 0])),
                            ("light_pendant_shade_08a", Lamp([-560, -300], AMBER, 40, 850)),
                            ("light_pendant_shade_15a", Lamp([-560, 230], AMBER, 40, 900)),
                        ],
                    }])
                },
                room(Use::Gym, "Béton banché", "Bois gris", LACQUER, &[Part {
                    at: [300, -600, 800, 0],
                    pieces: &[
                        ("gym_treadmill_01a", Back(East, Mid(-480))),
                        ("gym_treadmill_01a", Back(East, Mid(-340))),
                        ("weight_rack_01a", Back(South, Mid(440))),
                        ("weight_bench_01a", Free([430, -350], 90)),
                        ("exercise_bike_01a", Back(East, Mid(-220))),
                        ("gym_mat_01a", Free([560, -60], 0)),
                        ("light_flush_round_05a", Lamp([550, -300], CLEAR, 44, 950)),
                    ],
                }]),
                Room {
                    rugs: &[([400, 120, 720, 500], "Moquette bleue")],
                    ..room(Use::Living, "Tasseaux noirs", "Moquette bordeaux", "Laque noire", &[Part {
                        at: [300, 0, 800, 600],
                        pieces: &[
                            ("table_console_04a", Back(East, Mid(330))),
                            ("tv_10a", On([0, 0])),
                            ("speaker_stage_01a", Back(East, Mid(200))),
                            ("speaker_stage_01a", Back(East, Mid(460))),
                            ("sofa_39a_4s", Free([430, 330], 90)),
                            ("gumball_01a", Back(North, Mid(600))),
                            ("light_flush_bowl_03b", Lamp([550, 300], AMBER, 26, 850)),
                        ],
                    }])
                },
            ],
            &[
                window(3, [-550, -600], 220),
                window(3, [560, -600], 220),
                window(3, [0, 600], 200),
                arch([-300, 60], 220, 240),
                door(5, [300, -80], East, Low),
                door(5, [300, 90], East, Low),
            ],
        ),
    ],
};
