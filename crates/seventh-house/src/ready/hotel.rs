//! Rooms of hotels: by the road, in town, and on the top floor.

use super::*;

const CREAM: &str = "Peinture crème";
const LACQUER: &str = "Laque blanche";

pub(super) static MOTEL: Model = Model {
    key: "motel",
    name: "Chambre de motel",
    about: "Un lit, une vieille télévision, une petite table et une douche",
    kind: Kind::House,
    entry: [150, -225],
    facing: 30,
    floors: &[Floor {
        stashes: &[[150, 60]],
        ..floor(
            250,
            &[
                room(Use::Bedroom, "Papier peint rayé", "Moquette bordeaux", CREAM, &[Part {
                    at: [-260, -330, 260, 120],
                    pieces: &[
                        ("bed_ky35_hse1b_01a", Back(West, Mid(-45))),
                        ("bedpillow_01b", On([0, 72])),
                        ("table_side_small_03a", Back(West, Mid(64))),
                        ("light_table_club_shade_01a", On([0, 0])),
                        ("house_wallart_03a", Hung(West, -45, 165)),
                        ("drawers_unit_01h", Back(East, Mid(-60))),
                        ("tv_07a", On([0, 0])),
                        ("cabinet_office_07a", Back(East, Mid(60))),
                        ("table_wood_cafe_01a", Back(South, Mid(-205))),
                        ("phone_desk_01a", On([-12, 10])),
                        ("chair_wood_02a", Seat(East, 0)),
                        ("hotel_fridge_01a", Back(North, Mid(-75))),
                        ("kettle_01a", On([0, 0])),
                        ("luggage_02a", Back(North, Mid(-145))),
                        ("light_fan_08a", Lamp([30, -120], AMBER, 34, 700)),
                    ],
                }]),
                room(Use::Bathroom, "Grands carreaux blancs", "Damier vert et crème", CREAM, &[Part {
                    at: [-260, 120, 260, 310],
                    pieces: &[
                        ("beach_shower_01a", Back(East, Mid(215))),
                        ("drawers_unit_01c", Back(North, Mid(-20))),
                        ("jewel_mirror_01a", On([0, 5])),
                        ("soap_bottle_01a", On([30, -5])),
                        ("bathroom_shelving_01a", Back(West, Mid(215))),
                        ("towels_hanging_02b", Hung(North, 95, 150)),
                        ("light_flush_bowl_02a", Lamp([-120, 215], SOFT, 14, 450)),
                        ("light_flush_bowl_02a", Lamp([110, 215], SOFT, 16, 450)),
                    ],
                }]),
            ],
            &[
                Gap { leaf: Some("Peinture vert sapin"), ..front(1, [150, -330], 95) },
                window(0, [-130, -330], 180),
                gap(Hole::Window, 0, [-140, 310], 80, 160, 50),
                door(1, [50, 120], South, Low),
            ],
        )
    }],
};

pub(super) static HOTEL: Model = Model {
    key: "hotel",
    name: "Chambre d'hôtel",
    about: "Entrée avec penderie, grand lit, bureau, coin salon et salle de bain",
    kind: Kind::House,
    entry: [-145, -285],
    facing: 0,
    floors: &[Floor {
        stashes: &[[-165, -125]],
        ..floor(
            265,
            &[
                room(Use::Hall, "Peinture taupe", "Parquet noyer", LACQUER, &[Part {
                    at: [-280, -390, -60, -60],
                    pieces: &[
                        ("cabinet_office_07a", Back(West, Mid(-125))),
                        ("coatrack_02a", Back(West, Mid(-345))),
                        ("light_flush_round_05a", Lamp([-170, -225], WARM, 20, 550)),
                    ],
                }]),
                room(Use::Bathroom, "Travertin", "Carreaux hexagonaux", LACQUER, &[Part {
                    at: [-60, -390, 280, -60],
                    pieces: &[
                        ("beach_shower_01a", Back(East, Mid(-325))),
                        ("drawers_unit_01a", Back(North, Mid(150))),
                        ("jewel_mirror_01a", On([0, 5])),
                        ("soap_bottle_02a", On([30, -5])),
                        ("bathroom_shelving_01a", Back(South, Mid(70))),
                        ("towels_hanging_01b", Hung(East, -170, 150)),
                        ("light_flush_round_05a", Lamp([110, -225], CLEAR, 30, 600)),
                    ],
                }]),
                Room {
                    but: &[(West, "Lambris bleu nuit")],
                    rugs: &[([-255, 320, 15, 455], "Moquette bleue")],
                    ..room(Use::Bedroom, "Peinture sable", "Moquette grise", LACQUER, &[Part {
                        at: [-280, -60, 280, 480],
                        pieces: &[
                            ("bed_queen_01a", Back(West, Mid(160))),
                            ("bedpillow_01b", On([-38, 72])),
                            ("bedpillow_01b", On([38, 72])),
                            ("table_side_small_13a", Back(West, Mid(45))),
                            ("light_table_cylinder_02a", On([0, 0])),
                            ("table_side_small_13a", Back(West, Mid(275))),
                            ("light_table_cylinder_02a", On([0, 0])),
                            ("house_wallart_10b", Hung(West, 160, 175)),
                            ("drawers_unit_01a", Back(East, Mid(180))),
                            ("tv_05a", On([0, 0])),
                            ("hotel_fridge_01a", Back(East, Next(20))),
                            ("coffee_machine_02a", On([0, 0])),
                            ("desk_office_10a", Back(East, Mid(30))),
                            ("phone_desk_02a", On([50, 10])),
                            ("light_table_task_swing_02a", On([-50, 10])),
                            ("chair_office_04a", Seat(West, 0)),
                            ("table_side_13a", Back(North, Mid(-120))),
                            ("magazine_property_01a", On([0, 0])),
                            ("chair_arm_15a", By(West, 15, -20)),
                            ("chair_arm_15a", By(East, 15, -20)),
                            ("light_floor_club_shade_07a", Back(North, Mid(235))),
                            ("light_flush_circle_01a", Lamp([10, 40], WARM, 26, 700)),
                            ("light_flush_round_05a", Lamp([20, 320], WARM, 26, 700)),
                        ],
                    }])
                },
            ],
            &[
                front(4, [-145, -390], 100),
                arch([-150, -60], 120, 225),
                door(4, [-60, -230], East, High),
                bay([40, 480], 300, 210),
            ],
        )
    }],
};

pub(super) static SUITE: Model = Model {
    key: "suite",
    name: "Suite d'hôtel",
    about: "Grand salon avec son bar, chambre, dressing et salle de bain en marbre",
    kind: Kind::House,
    entry: [-20, -340],
    facing: 30,
    floors: &[Floor {
        stashes: &[[195, 340]],
        trays: &[([-480, -350, -40, 40], 20, "Tasseaux de chêne"), ([150, -360, 470, -30], 20, LACQUER)],
        ..floor(
            300,
            &[
                Room {
                    but: &[(West, "Tasseaux de chêne"), (North, "Marbre vert")],
                    rugs: &[([-460, -390, -130, 70], "Moquette grise")],
                    ..room(Use::Living, "Peinture sable", "Marbre blanc", LACQUER, &[
                        Part {
                            at: [-560, -450, 60, 90],
                            pieces: &[
                                ("table_coffee_34a", Back(West, Mid(-160))),
                                ("tv_10a", On([0, 0])),
                                ("speaker_03a", Back(West, Mid(-280))),
                                ("speaker_03a", Back(West, Mid(-40))),
                                ("sofa_33a_3s", Free([-175, -160], -90)),
                                ("table_coffee_13a", Then(West, 100, 0)),
                                ("orn_tray_01a", On([-20, 0])),
                                ("vase_19b", On([22, 0])),
                                ("chair_arm_19a", By(South, 95, 0)),
                                ("chair_arm_19a", By(North, 95, 0)),
                                ("light_floor_arc_01a", Free([-515, -400], 0)),
                                ("table_console_06a", Back(East, Mid(-190))),
                                ("light_table_box_01a", On([-35, 0])),
                                ("phone_desk_03a", On([25, 0])),
                                ("house_wallart_13a", Hung(East, -190, 180)),
                                ("light_pendant_orb_02c", Lamp([-290, -160], WARM, 32, 850)),
                                ("light_flush_round_05a", Lamp([-20, -250], WARM, 16, 650)),
                                ("light_flush_round_05a", Lamp([-20, 30], WARM, 16, 650)),
                            ],
                        },
                        Part {
                            at: [-560, 90, 60, 450],
                            pieces: &[
                                // The bar: room for who serves, then the counter.
                                ("bar_fridge_01a", Back(North, From(-535))),
                                ("bar_display_spirits_01a", On([0, 0])),
                                ("bar_fridge_05a", Back(North, Next(2))),
                                ("bar_display_spirits_02a", On([0, 0])),
                                ("counter_cafe_02a", Free([-440, 250], 0)),
                                ("glass_stack_01a", On([-70, 0])),
                                ("ice_bucket_01a", On([70, 0])),
                                ("chair_stool_12a", Seat(South, -45)),
                                ("chair_stool_12a", Seat(South, 45)),
                                ("table_dining_10b", Free([-125, 255], 0)),
                                ("bowl_fruit_02a", On([0, 0])),
                                ("chair_modern_14a", Seat(North, -40)),
                                ("chair_modern_14a", Seat(North, 40)),
                                ("chair_modern_14a", Seat(South, -40)),
                                ("chair_modern_14a", Seat(South, 40)),
                                ("light_pendant_shade_17a", Lamp([-440, 250], AMBER, 24, 700)),
                                ("light_pendant_bowl_01a", Lamp([-125, 255], WARM, 28, 750)),
                            ],
                        },
                    ])
                },
                Room {
                    but: &[(East, "Cuir capitonné")],
                    rugs: &[([250, -340, 500, -40], "Moquette à motifs")],
                    ..room(Use::Bedroom, "Peinture taupe", "Parquet noyer", LACQUER, &[Part {
                        at: [60, -450, 560, 60],
                        pieces: &[
                            ("bed_queen_01a", Back(East, Mid(-190))),
                            ("bedpillow_01b", On([-38, 72])),
                            ("bedpillow_01b", On([38, 72])),
                            ("table_side_small_14a", Back(East, Mid(-305))),
                            ("light_table_box_01a", On([0, 0])),
                            ("table_side_small_14a", Back(East, Mid(-75))),
                            ("light_table_box_01a", On([0, 0])),
                            ("drawers_unit_01a", Back(West, Mid(-190))),
                            ("tv_10a", On([0, 0])),
                            ("chair_arm_15a", Back(South, Mid(115))),
                            ("table_console_06a", Back(North, Mid(400))),
                            ("vase_08a", On([-30, 0])),
                            ("candles_01a", On([25, 0])),
                            ("light_pendant_bowl_03a", Lamp([310, -190], WARM, 38, 850)),
                        ],
                    }])
                },
                room(Use::Dressing, "Bois clair", "Parquet noyer", LACQUER, &[Part {
                    at: [60, 60, 270, 450],
                    pieces: &[
                        ("cabinet_office_07a", Back(West, From(185))),
                        ("storage_cabinet_01a", Back(West, Next(3))),
                        ("shoe_box_1m_01a", Back(North, Mid(195))),
                        ("light_flush_circle_01a", Lamp([170, 160], WARM, 14, 500)),
                        ("light_flush_circle_01a", Lamp([170, 350], WARM, 14, 500)),
                    ],
                }]),
                Room {
                    but: &[(North, "Marbre noir")],
                    ..room(Use::Bathroom, "Marbre blanc", "Marbre noir", LACQUER, &[Part {
                        at: [270, 60, 560, 450],
                        pieces: &[
                            ("beach_shower_01a", Back(North, Mid(490))),
                            ("beach_shower_01a", Back(North, Mid(385))),
                            ("drawers_unit_01a", Back(East, Mid(130))),
                            ("jewel_mirror_01a", On([0, 5])),
                            ("soap_bottle_01b", On([30, -5])),
                            ("drawers_unit_01a", Back(East, Next(6))),
                            ("jewel_mirror_01a", On([0, 5])),
                            ("clutter_toiletries_12a", On([-32, 0])),
                            ("bathroom_shelving_01a", Back(South, Mid(310))),
                            ("bench_int_02b", Back(South, Mid(415))),
                            ("light_flush_circle_01a", Lamp([415, 160], SOFT, 18, 600)),
                            ("light_flush_circle_01a", Lamp([415, 340], SOFT, 18, 600)),
                        ],
                    }])
                },
            ],
            &[
                front(5, [-20, -450], 110),
                bay([-310, -450], 340, 240),
                bay([-125, 450], 300, 240),
                bay([320, -450], 320, 240),
                window(0, [560, 320], 60),
                door(5, [60, -20], East, Low),
                door(5, [165, 60], North, Low),
                door(5, [270, 235], East, High),
            ],
        )
    }],
};
