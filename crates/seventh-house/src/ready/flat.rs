//! The flat: five rooms on one floor.

use super::*;

pub(super) static FLAT: Model = Model {
    key: "flat",
    name: "Appartement meublé",
    about: "Salon, cuisine, chambre, salle de bain et bureau",
    kind: Kind::House,
    entry: [100, -330],
    facing: 0,
    floors: &[Floor {
        stashes: &[[530, 390]],
        ..floor(280, &ROOMS, &GAPS)
    }],
};

static GAPS: [Gap; 9] = [
    front(4, [100, -425], 95),
    window(1, [-350, -425], 160),
    window(1, [460, -425], 140),
    window(1, [-600, -330], 120),
    window(1, [-600, 250], 160),
    door(4, [-195, 75], North, High),
    door(4, [-60, 75], North, Low),
    door(4, [195, 75], North, Low),
    arch([260, -55], 210, 230),
];

static ROOMS: [Room; 5] = [
    Room {
        but: &[(West, "Peinture anthracite")],
        rugs: &[([-440, -280, -180, -10], "Moquette grise")],
        ..room(Use::Living, PLASTER, "Parquet à chevrons", "Laque blanche", &[Part {
            at: [-600, -425, 260, 75],
            pieces: &[
                ("table_coffee_34a", Back(West, Mid(-145))),
                ("tv_10a", On([0, 0])),
                ("speaker_03a", Back(West, Mid(-265))),
                ("speaker_03a", Back(West, Mid(-25))),
                ("sofa_33a_3s", Free([-225, -145], -90)),
                ("table_coffee_13a", Then(West, 100, 0)),
                ("con_bowl_fruit_01a", On([-20, 5])),
                ("magazine_pile_01a", On([25, 5])),
                ("chair_arm_15a", By(South, 95, 0)),
                ("light_floor_club_shade_02a", Free([-545, -380], 0)),
                ("shelf_book_01a", Back(South, From(-150))),
                ("vase_06a", On([-15, 0])),
                ("trophy_generic_03a", On([18, 0])),
                ("shelf_book_01a", Back(South, Next(3))),
                ("globe_01a", On([0, 0])),
                ("coatrack_02a", Free([220, -385], 0)),
                ("table_dining_10b", Free([55, -165], 0)),
                ("bowl_fruit_02a", On([0, 0])),
                ("chair_wood_03a", Seat(North, -40)),
                ("chair_wood_03a", Seat(North, 40)),
                ("chair_wood_03a", Seat(South, -40)),
                ("chair_wood_03a", Seat(South, 40)),
                ("table_console_06a", Back(North, Mid(-420))),
                ("light_table_club_shade_05a", On([-40, 0])),
                ("radio_01a", On([20, 0])),
                ("clock_grandfather_01a", Back(North, Mid(65))),
                ("art_sculpture_01c", Back(North, Mid(-545))),
                ("light_flush_bowl_03b", Lamp([-370, -145], WARM, 34, 750)),
                ("light_pendant_bowl_01a", Lamp([55, -165], WARM, 34, 750)),
            ],
        }])
    },
    room(Use::Kitchen, PLASTER, "Terrazzo", "Laque blanche", &[Part {
        at: [260, -425, 600, 75],
        pieces: &[
            ("7th_kitchen_base_60_oak", Back(East, From(-405))),
            ("microwave_04a", On([0, 5])),
            ("7th_kitchen_sink_oak", Back(East, Next(0))),
            ("7th_kitchen_drawers_oak", Back(East, Next(0))),
            ("knife_block_01a", On([-18, 8])),
            ("kettle_01a", On([12, 5])),
            ("7th_kitchen_hob_oak", Back(East, Next(0))),
            ("7th_kitchen_base_60_oak", Back(East, Next(0))),
            ("coffee_machine_02a", On([0, 0])),
            ("7th_kitchen_fridge", Back(East, Next(0))),
            ("7th_kitchen_hood", Hung(East, -175, 190)),
            ("wine_displayrack_02a", Back(North, Mid(400))),
            ("table_wood_cafe_01a", Back(West, Mid(-285))),
            ("bowl_01a", On([0, 0])),
            ("chair_wood_03a", Seat(North, 0)),
            ("chair_wood_03a", Seat(South, 0)),
            ("bin_21a", Back(West, From(-412))),
            ("light_pendant_shade_13a", Lamp([400, -285], WARM, 28, 600)),
            ("light_flush_bowl_03b", Lamp([430, -40], SOFT, 26, 600)),
        ],
    }]),
    Room {
        but: &[(North, "Peinture bleu nuit")],
        ..room(Use::Bedroom, "Peinture gris perle", "Moquette grise", "Laque blanche", &[Part {
            at: [-600, 75, -130, 465],
            pieces: &[
                ("bed_queen_01a", Back(North, Mid(-365))),
                ("bedpillow_01b", On([-38, 72])),
                ("bedpillow_01b", On([38, 72])),
                ("drawers_unit_01a", Back(North, From(-275))),
                ("light_table_club_shade_01a", On([0, 0])),
                ("drawers_unit_01a", Back(North, Mid(-503))),
                ("light_table_club_shade_01a", On([-15, 0])),
                ("radio_alarm_01b", On([14, -5])),
                ("table_dressing_01a", Back(West, Mid(170))),
                ("jewel_mirror_01a", On([0, 5])),
                ("jewel_bust_02a", On([32, 5])),
                ("chair_stool_20a", Seat(East, 0)),
                ("cabinet_office_07a", Back(East, Mid(290))),
                ("light_pendant_drum_07a", Lamp([-365, 230], WARM, 30, 700)),
            ],
        }])
    },
    room(Use::Bathroom, "Carrelage métro", "Carreaux de ciment", "Laque blanche", &[Part {
        at: [-130, 75, 130, 465],
        pieces: &[
            ("7th_bath_shower", Back(North, Mid(-65))),
            ("washing_machine_02a", Back(East, From(190))),
            ("towel_pile_2h_01a", On([0, 0])),
            ("dryer_01a", Back(East, Next(3))),
            ("clutter_toiletries_12a", On([0, 0])),
            ("bathroom_shelving_01a", Back(East, Next(10))),
            ("laundry_bag_01a", Back(East, Mid(140))),
            ("7th_bath_toilet", Back(West, Mid(280))),
            ("light_flush_bowl_03b", Lamp([0, 270], CLEAR, 30, 600)),
        ],
    }]),
    Room {
        but: &[(East, "Brique rouge")],
        ..room(Use::Office, PLASTER, "Parquet chêne", "Laque blanche", &[Part {
            at: [130, 75, 600, 465],
            pieces: &[
                ("desk_office_12a", Back(North, Mid(345))),
                ("monitor_lcd_01a", On([0, 12])),
                ("pc_keyboard_01a", On([0, -18])),
                ("clutter_desk_08a", On([-52, 5])),
                ("light_table_task_swing_02a", On([55, 10])),
                ("chair_office_06a", Seat(South, 0)),
                ("shelf_book_01a", Back(West, Mid(330))),
                ("vase_08a", On([0, 0])),
                ("piano_keyboard_02a", Back(East, Mid(215))),
                ("speaker_04a", Back(East, Mid(110))),
                ("speaker_04a", Back(East, Mid(310))),
                ("gym_mat_01a", Free([385, 215], 0)),
                ("weight_rack_01a", Back(South, Mid(385))),
                ("light_flush_bowl_03b", Lamp([360, 265], SOFT, 34, 750)),
            ],
        }])
    },
];
