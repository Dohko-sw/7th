#!/usr/bin/env python3
"""Writes the catalogue of the interior editor from a list of the game's object names.

    python -I tools/home_catalogue.py <objects.txt> crates/seventh-house/data/catalogue.txt

The list is Kerosene's `data/objects.txt` (MIT, ACDevkit): `category|model`. The first rule below
that fits a model says where it is in the catalogue, how it is put down (sol, mur, plafond, or pose:
small, also on top of others), about how large it is in centimetres (wide, deep, high; the game
says better once it runs) and its name in French; what fits no rule stays out. Models that get the
same name are numbered.
"""

import re
import sys
from collections import Counter, defaultdict

# Never in an interior, whatever the rules say.
OUT = re.compile(
    r"(^|_)(rub|damaged|broken|wreck|dmg|cs|ld|excon|homeless|drugs|coke|bong|crack\w*|erotic|gun\w*|ammo|weapon|rob|weed|joint"
    r"|airport|helipad|highway|runway|beacon|vicecity\w*|vice|gellhorn|poo|poop|shit|urine|sign|flag\w*|door|gate|anim"
    r"|filler|post|billboard|search|emergency|worklight|utilitypole|discarded|crushed|used|hint|prison|condom|forecourt"
    r"|autoproducts|tyres|portable_toilet|streetlight|gurney|evac|lifeguard|pallet|barrel|metal_table|modshop|drugs)(_|$)"
)

# pattern, category, how, wide deep high, name
RULES = r"""
sofa_corner|salon|sol|240 240 85|Canapé d'angle
sofa_ratan_corner|exterieur|sol|220 220 75|Canapé d'angle en rotin
sofa_ratan_\w+_1s|exterieur|sol|85 80 75|Fauteuil en rotin
sofa_ratan_\w+_2s|exterieur|sol|150 80 75|Canapé 2 places en rotin
sofa_foam|salon|sol|90 90 70|Fauteuil en mousse
sofa_\w+_1s|salon|sol|100 95 85|Fauteuil
sofa_\w+_2s|salon|sol|170 95 85|Canapé 2 places
sofa_\w+_3s|salon|sol|225 95 85|Canapé 3 places
sofa_\w+_4s|salon|sol|290 95 85|Canapé 4 places
sofa_\w+_l|salon|sol|260 180 85|Grand canapé d'angle
chair_arm|salon|sol|80 85 90|Fauteuil
chair_leather|salon|sol|85 85 95|Fauteuil en cuir
chair_rocking|salon|sol|70 90 105|Fauteuil à bascule
chair_modern|salon|sol|60 60 85|Chaise moderne
chair_dated|salon|sol|65 65 90|Chaise ancienne
chair_ornate|salon|sol|65 65 110|Chaise sculptée
chair_office|bureau|sol|65 65 105|Chaise de bureau
chair_barber|commerce|sol|75 110 110|Fauteuil de barbier
chair_stool|cuisine|sol|42 42 72|Tabouret
stool_shoe|chambre|sol|50 40 42|Tabouret bas
chair_metalpatio|exterieur|sol|60 60 88|Chaise de terrasse en métal
chair_metal|cuisine|sol|50 52 86|Chaise en métal
chair_wood|cuisine|sol|48 52 90|Chaise en bois
chair_plastic|exterieur|sol|58 58 82|Chaise en plastique
chair_wicker|exterieur|sol|65 65 88|Chaise en osier
chair_canvas|exterieur|sol|60 60 85|Chaise en toile
chair_camping|exterieur|sol|85 60 90|Chaise de camping
chair_deck|exterieur|sol|65 110 85|Transat en toile
chair_fold|exterieur|sol|48 50 82|Chaise pliante
bench_garden|exterieur|sol|150 60 88|Banc de jardin
bench_int|salon|sol|130 45 48|Banquette
bench_wait|commerce|sol|180 65 82|Banc d'attente
bench_wood|exterieur|sol|150 45 48|Banc en bois
bench|exterieur|sol|160 55 82|Banc
calypso_cushion|salon|pose|45 45 15|Coussin
cushion|salon|pose|45 45 15|Coussin
bedpillow|chambre|pose|65 42 15|Oreiller
bed_queen|chambre|sol|165 215 110|Grand lit
bed_ky\w+|chambre|sol|150 210 100|Lit
bedtray|chambre|pose|55 35 22|Plateau de lit
mattress_double|chambre|sol|145 195 25|Matelas double
lounger_bed|exterieur|sol|165 205 90|Lit de plein air
lounger|exterieur|sol|70 195 60|Bain de soleil
coatrack|chambre|sol|50 50 175|Portemanteau
shoe_box_1\w*|chambre|sol|110 35 60|Rangée de boîtes à chaussures
shoe_box|chambre|pose|34 22 13|Boîte à chaussures
mannequin|chambre|sol|55 45 180|Mannequin
table_dressing|chambre|sol|110 48 140|Coiffeuse
jewel_mirror|chambre|pose|25 18 38|Miroir à bijoux
jewel_bust|chambre|pose|20 18 30|Présentoir à collier
drawers_mini|chambre|sol|40 38 55|Petit chiffonnier
drawers_unit|chambre|sol|95 48 85|Commode
drawer_plastic|rangement|sol|40 38 65|Tiroirs en plastique
cabinet_drawers|rangement|sol|90 45 85|Meuble à tiroirs
cabinet_filing|bureau|sol|46 62 130|Classeur à tiroirs
cabinet_office|bureau|sol|90 45 180|Armoire de bureau
storage_cabinet|rangement|sol|90 45 180|Armoire de rangement
storage_medical|sdb|sol|60 40 170|Armoire à pharmacie
storage_shelf|rangement|sol|95 42 180|Étagère de rangement
int_storage_shelf|rangement|sol|95 42 180|Étagère de rangement
storage_tub|rangement|pose|58 40 33|Bac de rangement
locker|rangement|sol|32 48 180|Casier
hotel_fridge|cuisine|sol|45 48 60|Minibar d'hôtel
shelf_book|salon|sol|90 32 190|Bibliothèque
shelf_magazine|commerce|sol|95 40 170|Étagère à magazines
shelf_metal|rangement|sol|95 45 180|Étagère en métal
shelf_plastic|rangement|sol|80 38 150|Étagère en plastique
shelf_storage|rangement|sol|95 45 180|Étagère de rangement
shelf_single|rangement|sol|80 32 180|Étagère simple
shelf_com_w|commerce|sol|100 45 170|Étagère de magasin murale
shelf_com|commerce|sol|100 80 150|Étagère de magasin
shelf_1m_grocery|commerce|sol|100 45 160|Rayon d'épicerie
shelf_2m_grocery|commerce|sol|200 45 160|Grand rayon d'épicerie
shelf_1m_snacks|commerce|sol|100 45 160|Rayon de friandises
shelving_single|rangement|sol|90 40 180|Rayonnage
bathroom_shelving|sdb|sol|45 32 160|Étagère de salle de bain
garden_shelves|exterieur|sol|90 35 120|Étagère de jardin
tool_pegboard|rangement|mur|120 6 90|Panneau à outils
table_coffee|salon|sol|110 65 45|Table basse
table_console|salon|sol|120 40 80|Console
table_side_small|salon|sol|45 45 52|Petite table d'appoint
table_side|salon|sol|50 50 55|Table d'appoint
table_glass|salon|sol|110 70 74|Table en verre
table_modern|cuisine|sol|160 90 75|Table moderne
table_hipster|cuisine|sol|140 80 75|Table d'atelier
table_dining_\w+_folded|cuisine|sol|90 25 80|Table pliée
table_dining|cuisine|sol|170 90 75|Table à manger
table_wood_cafe|cuisine|sol|70 70 75|Table de café en bois
table_wood|cuisine|sol|140 80 75|Table en bois
table_metalpatio|exterieur|sol|90 90 74|Table de terrasse en métal
table_metal|cuisine|sol|120 70 75|Table en métal
table_fastfood|commerce|sol|120 65 75|Table de restaurant rapide
table_cloth|cuisine|sol|120 120 76|Table avec nappe
table_garden|exterieur|sol|140 85 74|Table de jardin
table_parasol|exterieur|sol|110 110 74|Table à parasol
table_picnic|exterieur|sol|185 160 76|Table de pique-nique
table_plastic_folding|exterieur|sol|180 75 74|Table pliante
table_plastic|exterieur|sol|90 90 73|Table en plastique
table_wicker|exterieur|sol|80 80 60|Table en osier
table_tennis|loisirs|sol|155 275 76|Table de ping-pong
table|cuisine|sol|120 80 75|Table
desk_metal|bureau|sol|140 70 76|Bureau en métal
desk_office|bureau|sol|150 75 76|Bureau
bar_ice|commerce|sol|120 60 95|Bac à glace de bar
bar_shisha|loisirs|sol|35 35 85|Narguilé
bar_fridge|cuisine|sol|90 55 88|Réfrigérateur de bar
fridge_half|cuisine|sol|55 58 85|Petit réfrigérateur
fridge_chest|cuisine|sol|120 65 88|Congélateur coffre
fridge|cuisine|sol|80 75 180|Réfrigérateur
freezer_unit|commerce|sol|180 85 95|Congélateur de magasin
conv_fridge|commerce|sol|130 80 205|Vitrine réfrigérée
microwave|cuisine|pose|52 38 30|Four à micro-ondes
coffee_machine|cuisine|pose|40 45 45|Machine à café
coffee_grinder|cuisine|pose|20 30 50|Moulin à café
coffee_jug|cuisine|pose|18 15 20|Cafetière
kettle|cuisine|pose|22 17 25|Bouilloire
blender|cuisine|pose|20 20 42|Mixeur
grill_sandwich|cuisine|pose|35 38 25|Appareil à croque-monsieur
dishrack|cuisine|pose|45 33 22|Égouttoir à vaisselle
knife_block|cuisine|pose|14 22 28|Bloc à couteaux
chopping_board|cuisine|pose|38 26 3|Planche à découper
utensils|cuisine|pose|15 15 32|Ustensiles de cuisine
cutlery_\w+|cuisine|pose|30 22 8|Couverts
clutter_colanders|cuisine|pose|35 35 25|Passoires
clutter_trays|cuisine|pose|45 35 12|Plateaux
kitchen_roll|cuisine|pose|13 13 27|Essuie-tout
kitchroll_multi|cuisine|pose|30 26 27|Lot d'essuie-tout
jug_ceramic|cuisine|pose|18 14 24|Pichet en céramique
jug_water|cuisine|pose|18 14 24|Carafe d'eau
pitcher|cuisine|pose|18 14 24|Pichet
pan|cuisine|pose|48 30 8|Poêle
bread_basket|cuisine|pose|35 25 14|Corbeille à pain
bread_shelf|commerce|sol|100 45 170|Étagère à pain
bowl_fruit|cuisine|pose|32 32 16|Coupe de fruits
con_bowl_fruit|cuisine|pose|32 32 16|Coupe de fruits
bowl_stack|cuisine|pose|18 18 18|Pile de bols
bowl_nuts|nourriture|pose|14 14 7|Bol de noix
bowl_olives|nourriture|pose|14 14 7|Bol d'olives
bowl|cuisine|pose|20 20 9|Bol
decor_bowl_shells|deco|pose|28 28 12|Coupe de coquillages
plate_cake|nourriture|pose|30 30 14|Assiette de gâteau
plate_food_l|nourriture|pose|32 32 9|Plat garni
plate_fruit|nourriture|pose|30 30 10|Assiette de fruits
plate_saucer|cuisine|pose|15 15 2|Soucoupe
plate_stack|cuisine|pose|26 26 14|Pile d'assiettes
plate|cuisine|pose|26 26 3|Assiette
glass_champagne|cuisine|pose|7 7 22|Flûte à champagne
glass_cocktail|cuisine|pose|11 11 17|Verre à cocktail
glass_shot|cuisine|pose|5 5 6|Petit verre
glass_stack|cuisine|pose|25 25 22|Pile de verres
glass_wine|cuisine|pose|9 9 21|Verre à vin
glass|cuisine|pose|8 8 13|Verre
cup_mug_stack|cuisine|pose|20 15 20|Pile de tasses
cup_mug|cuisine|pose|12 9 10|Tasse
cup_espresso|cuisine|pose|9 7 6|Tasse à expresso
cup_coffee|cuisine|pose|9 9 12|Gobelet de café
cup_travel|cuisine|pose|9 9 18|Gobelet de voyage
napkin_cloth|cuisine|pose|20 20 3|Serviette de table
napkin_disp|cuisine|pose|15 12 14|Distributeur de serviettes
seasoning_\w+|cuisine|pose|6 6 14|Moulin à épices
jar_food|cuisine|pose|10 10 15|Bocal
sugar_caddy|cuisine|pose|14 10 9|Sucrier
wine_displayrack|cuisine|sol|90 40 160|Présentoir à vin
winerack|cuisine|sol|60 30 90|Casier à vin
wine_row|nourriture|pose|60 10 32|Rangée de vin
wine_\w+_bottle|nourriture|pose|8 8 32|Bouteille de vin
champagne_\w+_bottle|nourriture|pose|9 9 32|Bouteille de champagne
whiskey_\w+_bottle|nourriture|pose|9 9 28|Bouteille de whisky
vodka_\w+_bottle|nourriture|pose|8 8 30|Bouteille de vodka
rum_\w+_bottle|nourriture|pose|8 8 29|Bouteille de rhum
gin_\w+_bottle|nourriture|pose|8 8 29|Bouteille de gin
tequila_\w+_bottle|nourriture|pose|9 9 27|Bouteille de tequila
sticazzi_vermouth_bottle|nourriture|pose|8 8 30|Bouteille de vermouth
spirit_row|nourriture|pose|60 10 30|Rangée de bouteilles
beer_\w+_bottle|nourriture|pose|6 6 23|Bouteille de bière
beer_\w+_can|nourriture|pose|7 7 12|Canette de bière
beer_\w+_pack|nourriture|pose|27 20 20|Pack de bières
soda_\w+_bottle|nourriture|pose|7 7 24|Bouteille de soda
soda_\w+_can|nourriture|pose|7 7 12|Canette de soda
soda_\w+_pack|nourriture|pose|27 20 13|Pack de sodas
water_raine_bottle|nourriture|pose|7 7 22|Bouteille d'eau
milk_carton|nourriture|pose|10 10 24|Brique de lait
milk_jug|nourriture|pose|15 15 27|Bidon de lait
juice_\w+|nourriture|pose|12 10 24|Jus de fruits
cereal_stack|nourriture|pose|40 20 30|Boîtes de céréales
drink_cocktail|nourriture|pose|11 11 19|Cocktail
drink_(coffee|whiskey|wine|champagne|smoothie)|nourriture|pose|9 9 16|Boisson servie
food_box_pizza|nourriture|pose|36 36 5|Boîte à pizza
food_burger|nourriture|pose|13 13 8|Hamburger
food_croissant|nourriture|pose|15 10 6|Croissant
food_hotdog|nourriture|pose|18 8 6|Hot-dog
food_noodle|nourriture|pose|14 14 9|Nouilles
sandwich|nourriture|pose|16 12 7|Sandwich
(banana|mango|orange|lime|pineapple|watermelon)|nourriture|pose|18 14 14|Fruit
clutter_food|nourriture|pose|40 30 20|Provisions
coaster_bar|commerce|pose|10 10 1|Sous-verre
shaker_\w+|commerce|pose|10 10 25|Shaker
ice_bucket|commerce|pose|24 24 24|Seau à glace
bar_pump|commerce|pose|40 25 50|Tireuse à bière
bar_display_spirits|commerce|pose|80 25 45|Présentoir à bouteilles
drinks_dispenser|commerce|pose|60 60 80|Fontaine à boissons
drinks_trolley|commerce|sol|80 45 85|Chariot à boissons
counter_cafe|commerce|sol|200 75 110|Comptoir de café
counter_candy|commerce|sol|120 60 110|Comptoir à confiseries
counter_retail|commerce|sol|150 65 100|Comptoir de magasin
counter_food_hot|commerce|sol|120 70 130|Vitrine chauffante
maitre_stand|commerce|sol|60 50 120|Pupitre d'accueil
waiter_station|commerce|sol|120 55 100|Desserte de service
display_jeweller|commerce|sol|120 60 100|Vitrine de bijouterie
till_scanner|commerce|pose|10 15 20|Lecteur de caisse
till|commerce|pose|40 45 35|Caisse
vending_\w+|commerce|sol|95 85 185|Distributeur automatique
gumball|commerce|sol|30 30 120|Distributeur de bonbons
barber_pole|commerce|mur|25 30 75|Enseigne de barbier
menu_wall|commerce|mur|90 4 60|Menu mural
watercooler|bureau|sol|35 35 130|Fontaine à eau
water_fountain|commerce|mur|45 40 60|Fontaine à boire
washing_machine|sdb|sol|62 62 88|Lave-linge
dryer|sdb|sol|62 65 88|Sèche-linge
washing_basket|sdb|sol|50 38 45|Panier à linge
laundry_bag|sdb|sol|45 45 65|Sac de linge
laundry_cart|sdb|sol|90 60 80|Chariot à linge
clothes_horse|sdb|sol|110 55 95|Étendoir à linge
clutter_toiletries|sdb|pose|35 18 22|Produits de toilette
toiletroll_pack|sdb|pose|35 25 22|Paquet de papier toilette
toiletroll|sdb|pose|12 12 11|Papier toilette
soap_dish|sdb|pose|13 9 4|Porte-savon
soap_bottle|sdb|pose|8 8 18|Flacon de savon
shampoo|sdb|pose|8 6 21|Shampoing
towel_pile|sdb|pose|50 35 30|Pile de serviettes
towel_roll|sdb|pose|40 15 15|Serviette roulée
towels_hanging|sdb|mur|60 10 90|Serviettes suspendues
towel_beach|exterieur|pose|90 180 3|Serviette de plage
towel|sdb|pose|45 32 8|Serviette
int_clutter_mat|deco|sol|90 60 3|Paillasson
mat_bamboo|deco|sol|180 90 3|Natte en bambou
beach_shower|exterieur|sol|80 80 220|Douche de plage
bucket|sdb|pose|32 32 32|Seau
mopbucket|sdb|sol|60 40 90|Seau de ménage
vacuum|sdb|sol|35 45 105|Aspirateur
tool_broom|sdb|sol|35 10 140|Balai
cleaning_trolley|sdb|sol|110 55 105|Chariot de ménage
cleaner_\w+|sdb|pose|12 9 28|Produit d'entretien
light_chandelier|eclairage|plafond|75 75 80|Lustre
light_fan|eclairage|plafond|125 125 45|Ventilateur avec lampe
light_kitchen_fan|eclairage|plafond|125 125 45|Ventilateur de cuisine avec lampe
light_pendant_\w+|eclairage|plafond|40 40 75|Suspension
light_flush_\w+|eclairage|plafond|42 42 18|Plafonnier
light_ceiling_recessed|eclairage|plafond|18 18 10|Spot encastré
light_chinese_lantern|eclairage|plafond|40 40 55|Lanterne en papier
light_hanging_lantern|eclairage|plafond|30 30 60|Lanterne suspendue
light_track_\w+_head\w*|eclairage|plafond|12 18 22|Spot sur rail
light_track|eclairage|plafond|120 14 20|Rail de spots
light_panel_\w+|eclairage|plafond|120 60 10|Dalle lumineuse
light_utility_\w+|eclairage|plafond|125 20 12|Néon d'atelier
light_highbay|eclairage|plafond|45 45 50|Lampe d'entrepôt
light_bulb|eclairage|plafond|8 8 14|Ampoule
ceilinglight|eclairage|plafond|45 45 25|Plafonnier
ind_light|eclairage|plafond|45 45 50|Lampe industrielle
light_sconce_picture|eclairage|mur|45 20 14|Applique pour tableau
light_sconce_\w+|eclairage|mur|20 18 32|Applique
light_wall_utility|eclairage|mur|22 16 26|Applique d'extérieur
light_wall|eclairage|mur|20 18 30|Applique
light_under_cabinet|eclairage|mur|60 10 6|Réglette sous meuble
walllight|eclairage|mur|22 20 34|Applique
light_floor_\w+|eclairage|sol|42 42 165|Lampadaire
light_floor|eclairage|sol|42 42 165|Lampadaire
floorlight_patio|exterieur|sol|45 45 165|Lampadaire de terrasse
floorlight|eclairage|sol|42 42 165|Lampadaire
light_table_task|bureau|pose|25 45 50|Lampe de bureau
light_table_\w+|eclairage|pose|28 28 50|Lampe à poser
light_table|eclairage|pose|28 28 50|Lampe à poser
light_globe_lamp|eclairage|pose|28 28 38|Lampe globe
light_love_lamp|eclairage|pose|28 20 30|Lampe cœur
light_pineapple_lamp|eclairage|pose|20 20 42|Lampe ananas
light_glass_candle_lantern|eclairage|pose|18 18 30|Lanterne en verre
light_lantern|eclairage|pose|20 20 34|Lanterne
light_stage|eclairage|plafond|35 35 45|Projecteur de scène
stage_light|eclairage|plafond|35 35 45|Projecteur de scène
dj_light|eclairage|plafond|40 40 45|Projecteur de fête
light_garden|exterieur|sol|18 18 60|Lampe de jardin
garden_light|exterieur|sol|18 18 60|Lampe de jardin
pathlight|exterieur|sol|18 18 60|Borne de jardin
torch_tiki|exterieur|sol|14 14 165|Torche de jardin
lamp_salt|eclairage|pose|18 18 25|Lampe de sel
lamp_candle|eclairage|pose|14 14 28|Bougeoir
lantern|eclairage|pose|20 20 34|Lanterne
candlestick|deco|pose|12 12 32|Chandelier
candles|deco|pose|25 20 20|Bougies
candle|deco|pose|8 8 16|Bougie
fairylight|eclairage|mur|200 6 30|Guirlande lumineuse
festoonlight|exterieur|mur|300 10 40|Guirlande de terrasse
sign_neon_\w+|deco|mur|70 10 45|Néon décoratif
house_wallart|deco|mur|80 5 60|Tableau
wall_board_cork|bureau|mur|90 4 60|Tableau de liège
clock_wall|deco|mur|32 6 32|Horloge murale
clock_grandfather|deco|sol|50 35 205|Horloge de parquet
dream_catcher|deco|mur|28 5 60|Attrape-rêves
art_sculpture|deco|sol|50 50 110|Sculpture
orn_spiritual\w*|deco|pose|20 20 22|Objet spirituel
orn_crystal\w*|deco|pose|16 16 20|Cristal
orn_plate|deco|pose|28 10 28|Assiette décorative
orn_bowl|deco|pose|28 28 12|Coupe décorative
orn_glasspot|deco|pose|18 18 24|Pot en verre
orn_tray|deco|pose|38 28 5|Plateau décoratif
orn_\w+|deco|pose|18 14 26|Bibelot
desktop_bobble|deco|pose|9 9 16|Figurine à ressort
vase|deco|pose|20 20 36|Vase
globe|deco|pose|32 32 42|Globe terrestre
map_vintage|deco|mur|110 4 75|Carte ancienne
wooden_alligator|deco|pose|70 25 18|Alligator en bois
bird_taxidermy|deco|pose|40 30 45|Oiseau empaillé
trophy_deer\w*|deco|mur|60 55 85|Trophée de cerf
trophy_fish|deco|mur|95 18 45|Poisson naturalisé
trophy_generic|deco|pose|16 14 32|Coupe de champion
jewel_\w+|deco|pose|12 10 14|Bijou
curtain_\w+|deco|mur|180 14 240|Rideau
pumpkin|deco|pose|32 32 28|Citrouille
wind_chimes|exterieur|plafond|14 14 70|Carillon
gnome|exterieur|sol|20 18 45|Nain de jardin
garden_ornament_\w+|exterieur|sol|35 30 75|Ornement de jardin
garden_flower|exterieur|sol|35 35 50|Fleurs de jardin
garden_jet_fountain|exterieur|sol|90 90 80|Fontaine
birdbath|exterieur|sol|55 55 85|Bain d'oiseaux
pot_roman|deco|sol|50 50 60|Pot antique
pot|deco|sol|42 42 42|Pot
wateringcan|exterieur|pose|38 18 32|Arrosoir
fan_ceiling|deco|plafond|125 125 40|Ventilateur de plafond
fan_desk|bureau|pose|32 25 42|Ventilateur de bureau
fan_(stand|floor|tower)|salon|sol|45 45 120|Ventilateur sur pied
fan_wall|salon|mur|45 35 50|Ventilateur mural
fan|salon|sol|45 35 60|Ventilateur
patio_heater|exterieur|sol|80 80 220|Chauffage de terrasse
firepit|exterieur|sol|95 95 45|Brasero
chiminea|exterieur|sol|50 50 115|Cheminée de jardin
gazebo|exterieur|sol|320 320 270|Tonnelle
parasol_\w+|exterieur|sol|270 270 260|Parasol
parasol|exterieur|sol|270 270 260|Parasol
bbq_smoker|exterieur|sol|130 75 130|Fumoir
bbq|exterieur|sol|120 60 115|Barbecue
coolbox|exterieur|sol|65 42 42|Glacière
umbrella_souv|deco|pose|20 20 85|Parapluie
dog_bed|deco|sol|80 60 20|Panier pour chien
dog_bowl|deco|sol|24 24 8|Gamelle
dog_toy|deco|sol|18 10 8|Jouet pour chien
cat_toy|deco|sol|16 10 8|Jouet pour chat
doghouse|exterieur|sol|85 105 90|Niche
paddlingpool|exterieur|sol|180 180 40|Pataugeoire
inflatable_\w+|exterieur|sol|140 110 60|Bouée géante
tv_remote|electronique|pose|5 17 3|Télécommande
tv_cablebox|electronique|pose|32 24 7|Décodeur
tv_menu|commerce|mur|120 8 70|Écran de menu
tv_boxed|electronique|sol|130 20 80|Télévision en carton
tv_ariel|electronique|pose|35 20 40|Antenne de télévision
tv|electronique|pose|120 28 75|Télévision
stereo|electronique|pose|45 35 28|Chaîne hi-fi
speaker_stage|electronique|sol|70 60 120|Enceinte de scène
speaker_portable|electronique|pose|28 14 16|Enceinte portable
speaker_wall|electronique|mur|22 20 34|Enceinte murale
speaker|electronique|sol|32 32 80|Enceinte
turntable|electronique|pose|45 36 16|Platine vinyle
radio_alarm|chambre|pose|20 12 10|Radio-réveil
radio|electronique|pose|30 12 20|Radio
vcr|electronique|pose|42 32 10|Magnétoscope
game_controller|electronique|pose|16 11 6|Manette de jeu
cd_storage|electronique|sol|25 20 100|Colonne à disques
clutter_dvdcases|electronique|pose|30 20 15|Boîtiers de films
dj_desk|electronique|sol|170 75 105|Table de mixage
analoguemixer|electronique|pose|60 50 16|Console de mixage
studio_mixing|electronique|sol|180 90 100|Console de studio
microphone_stand|electronique|sol|40 40 160|Micro sur pied
microphone_tabletop|electronique|pose|14 14 28|Micro de table
headphones|electronique|pose|19 18 9|Casque audio
guitar_amp|loisirs|sol|60 30 50|Ampli de guitare
guitar_case|loisirs|sol|45 15 120|Étui de guitare
guitar_electric|loisirs|sol|35 12 100|Guitare électrique
piano_keyboard|loisirs|sol|130 40 90|Piano électrique
pool_table|loisirs|sol|150 270 82|Billard
pool_cue|loisirs|sol|4 4 145|Queue de billard
pool_triangle|loisirs|pose|30 27 6|Triangle de billard
chess_pawn|loisirs|pose|4 4 8|Pion d'échecs
chess|loisirs|pose|45 45 10|Jeu d'échecs
playing_cards|loisirs|pose|12 9 3|Cartes à jouer
card_tarot_\w+|loisirs|pose|8 13 2|Tarot
surfboard|loisirs|sol|52 25 200|Planche de surf
boogie_board|loisirs|sol|52 12 105|Bodyboard
golf_bag|sport|sol|38 38 115|Sac de golf
laptop|bureau|pose|36 28 24|Ordinateur portable
pc_tower|bureau|sol|21 45 45|Unité centrale
pc_keyboard|bureau|pose|45 16 4|Clavier
pc_mouse|bureau|pose|7 11 4|Souris
pc|bureau|pose|50 45 45|Ordinateur
monitor_\w+|bureau|pose|55 22 45|Écran d'ordinateur
printer|bureau|pose|45 40 28|Imprimante
copier|bureau|sol|65 65 115|Photocopieur
shredder|bureau|sol|35 25 50|Destructeur de papier
phone_desk|bureau|pose|22 20 10|Téléphone de bureau
phone_wall|bureau|mur|20 12 26|Téléphone mural
intercom|bureau|mur|14 6 22|Interphone
clutter_desk|bureau|pose|40 28 20|Affaires de bureau
desktop_holder|bureau|pose|12 12 14|Pot à crayons
clutter_filing|bureau|pose|38 28 28|Dossiers classés
clutter_paper|bureau|pose|32 28 10|Papiers
folder_stack|bureau|pose|32 24 15|Pile de dossiers
folder|bureau|pose|32 24 3|Dossier
notebook|bureau|pose|16 22 3|Carnet
notepad|bureau|pose|15 21 2|Bloc-notes
calculator|bureau|pose|9 15 3|Calculatrice
modem|bureau|pose|22 16 6|Box internet
clipboard|bureau|pose|23 32 2|Porte-bloc
cardindex|bureau|pose|15 13 12|Fichier rotatif
books\w*|deco|pose|32 22 24|Livres
book_\w+|deco|pose|16 23 4|Livre
magazine_rack|salon|sol|35 25 40|Porte-revues
magazine_pile|salon|pose|30 24 14|Pile de magazines
magazine_\w+|salon|pose|22 29 2|Magazine
camera_\w+|loisirs|pose|14 10 11|Appareil photo
exercise_bike|sport|sol|60 115 130|Vélo d'appartement
gym_treadmill|sport|sol|85 195 145|Tapis de course
gym_cable_machine|sport|sol|180 120 215|Poulie de musculation
gym_fly_machine|sport|sol|150 120 200|Machine à pectoraux
gym_rack_power|sport|sol|140 150 220|Cage de musculation
gym_rack_hooks|sport|mur|60 20 30|Crochets de musculation
gym_mat|sport|sol|180 60 3|Tapis de gymnastique
gym_vending_machine|sport|sol|95 85 185|Distributeur de salle de sport
leg_press|sport|sol|130 200 150|Presse à cuisses
leg_extension|sport|sol|110 130 140|Machine à jambes
weight_bench|sport|sol|65 145 120|Banc de musculation
weight_rack|sport|sol|180 65 100|Rangement d'haltères
weight_platetree|sport|sol|60 60 105|Support de disques
weight_plate|sport|sol|42 42 5|Disque de musculation
weight_bell|sport|sol|18 18 28|Kettlebell
barbell\w*|sport|sol|200 42 42|Barre de musculation
dumbbell|sport|sol|32 16 16|Haltère
swissball|sport|sol|65 65 65|Ballon de gymnastique
yogamat|sport|sol|180 60 3|Tapis de yoga
pullup_bar|sport|mur|100 55 30|Barre de traction
step_roller|sport|sol|45 15 15|Rouleau de massage
jumprope|sport|pose|25 20 5|Corde à sauter
basketball_hoop|sport|mur|180 120 110|Panier de basket
basketball_stand|sport|sol|180 200 390|Panier de basket sur pied
(basketball|volleyball|soccerball|football_mini|beachball|tennis_ball|golf_ball|baseball_ball)|sport|pose|24 24 24|Ballon
tennis_racket|sport|pose|28 70 4|Raquette de tennis
workbench_\w+|rangement|sol|160 70 90|Établi
toolbox|rangement|pose|48 24 26|Boîte à outils
tool_topchest|rangement|sol|70 45 55|Coffre à outils
tool_drawer|rangement|sol|70 45 95|Servante d'atelier
extinguisher_wall|rangement|mur|20 20 55|Extincteur mural
extinguisher|rangement|sol|20 20 55|Extincteur
fire_alarm_ceiling|rangement|plafond|14 14 6|Détecteur de fumée
trolley_porter|commerce|sol|65 110 185|Chariot de bagagiste
bin|rangement|sol|38 38 60|Poubelle
luggage\w*|chambre|sol|48 28 70|Valise
suitcase\w*|chambre|sol|48 28 70|Valise
backpack\w*|chambre|pose|32 22 45|Sac à dos
sauce_\w+|cuisine|pose|7 7 20|Sauce
ashtray|deco|pose|14 14 4|Cendrier
"""


def short(model: str) -> str:
    """Without what says nothing: `prop_am_sofa_02a_3s_l1` is `sofa_02a_3s`."""
    s = re.sub(r"^prop_(am_)?", "", model)
    return re.sub(r"_l\d$", "", s)


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    rules = []
    for line in RULES.strip().splitlines():
        pattern, rest = line.rsplit("|", 4)[0], line.rsplit("|", 4)[1:]
        rules.append((re.compile(rf"(?:{pattern})(_\d+\w*)*(_[lr])?"), *rest))
    found, seen = defaultdict(list), set()
    for line in open(sys.argv[1], encoding="utf-8"):
        if line.startswith("#") or line.count("|") != 1:
            continue
        model = line.strip().split("|")[1].lower()
        name = short(model)
        if model in seen or not model.startswith("prop_") or (OUT.search(name) and not name.startswith("sign_neon")):
            continue
        seen.add(model)
        rule = next((r for r in rules if r[0].fullmatch(name)), None)
        if rule:
            _, category, how, size, french = rule
            found[(category, french)].append((model, how, size))
    lines = []
    order = list(dict.fromkeys((r[1], r[4]) for r in rules))
    for key in order:
        same = sorted(found.get(key, []))
        for i, (model, how, size) in enumerate(same, 1):
            lines.append(f"{key[0]}|{how}|{size}|{model}|{key[1]}{f' {i}' if len(same) > 1 else ''}")
    head = (
        "# Made by tools/home_catalogue.py from Kerosene's list of the game's objects (MIT, ACDevkit).\n"
        "# category|how it is put down|wide deep high, about, in cm|model|name\n"
    )
    with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as f:
        f.write(head + "\n".join(lines) + "\n")
    print(len(lines), dict(Counter(l.split("|")[0] for l in lines)))
    for r in rules:
        if not found.get((r[1], r[4])):
            print("no model:", r[0].pattern[:40])


main()
