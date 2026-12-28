// A line drawing for each kind of object, by the words of its model.
import {
  AlarmClock, Archive, Armchair, Backpack, Bath, BedDouble, Beer, Bike, BookOpen, Box, Brush, Calculator, Cherry, CigaretteOff,
  Coffee, CookingPot, Croissant, CupSoda, Dice5, Disc3, Dumbbell, Fan, Fish, Flame, FlaskConical, Flower2, Gamepad2, Gem, Guitar,
  Hammer, Headphones, Image, Keyboard, Lamp, LampCeiling, LampDesk, LampFloor, LampWallDown, Laptop, LibraryBig, Mic, Microwave,
  Milk, Monitor, Mouse, Newspaper, Package, Palette, Phone, Piano, Pizza, Printer, Radio, Refrigerator, RockingChair, Router,
  Sandwich, Shirt, ShoppingBasket, ShowerHead, Snowflake, Sofa, Soup, Speaker, Sprout, Store, Sun, Table2, Tent, Toilet, TreePalm,
  Trophy, Tv, Umbrella, Utensils, Volleyball, WashingMachine, Wine, Trash2, type LucideIcon,
} from 'lucide-vue-next'
import type { Category, Thing } from './messages'

const KINDS: [RegExp, LucideIcon][] = [
  [/chandelier|ceiling_?light|light_ceil|pendant|spot_?light/, LampCeiling],
  [/wall_?light|light_wall|sconce/, LampWallDown],
  [/floor_?lamp|lamp_floor|standing_lamp/, LampFloor],
  [/desk_?lamp|table_?lamp|lamp_(desk|table)/, LampDesk],
  [/lamp|light|neon|lantern/, Lamp],
  [/toilet/, Toilet], [/bath|tub|jacuzzi/, Bath], [/shower|sink|basin/, ShowerHead],
  [/fridge|freezer|cooler/, Refrigerator], [/microwave|oven|toaster|stove|cooker/, Microwave], [/washing|washer|dryer/, WashingMachine],
  [/sofa|couch|loveseat|ottoman|bench/, Sofa], [/rocking|lounger|deckchair/, RockingChair], [/chair|stool|seat|armchair/, Armchair],
  [/bed(?!s?ide)|mattress|pillow/, BedDouble], [/table|desk|counter/, Table2],
  [/tv|television/, Tv], [/laptop/, Laptop], [/monitor|screen|computer|pc_/, Monitor], [/keyboard/, Keyboard], [/mouse/, Mouse],
  [/printer|copier|scanner/, Printer], [/headphone|headset/, Headphones], [/micro?phone|mic_/, Mic], [/phone/, Phone],
  [/router|modem|server/, Router], [/speaker|subwoofer|amp_|amplifier/, Speaker], [/vinyl|turntable|record|_cd/, Disc3], [/radio|stereo/, Radio],
  [/console|joystick|arcade|gamepad|controller/, Gamepad2], [/guitar|bass_/, Guitar], [/piano|synth/, Piano],
  [/dumbbell|barbell|weight|kettlebell|gym|treadmill|bench_press/, Dumbbell], [/bike|bicycle/, Bike], [/ball|golf|tennis/, Volleyball],
  [/trophy(?!_(fish|deer))|medal/, Trophy], [/dice|chess|poker|card_?game|pool_/, Dice5],
  [/book_?shel|bookcase|shelf|shelves|rack|cabinet|wardrobe|drawer|dresser|sideboard/, LibraryBig],
  [/book/, BookOpen], [/newspaper|magazine/, Newspaper], [/calculator/, Calculator], [/clock/, AlarmClock],
  [/wall_?art|mirror|painting|picture|frame|poster|canvas|photo/, Image], [/flower|bouquet|vase/, Flower2], [/palm|tree/, TreePalm], [/plant|pot_|cactus|fern|bush/, Sprout],
  [/umbrella|parasol/, Umbrella], [/tent|gazebo/, Tent], [/bbq|grill|fire|candle/, Flame], [/fan_|_fan|ventilat/, Fan], [/aircon|air_con|_ac_/, Snowflake],
  [/suitcase|luggage|bag|backpack/, Backpack], [/shirt|cloth|towel|jacket|shoe|hat_|hanger/, Shirt],
  [/ash_?tray|cigar/, CigaretteOff], [/wine|champagne/, Wine], [/beer|keg/, Beer], [/soda|can_|cup|juice/, CupSoda], [/coffee|mug|tea_|kettle/, Coffee],
  [/milk/, Milk], [/pizza/, Pizza], [/bread|croissant|cake|donut|pastry|muffin/, Croissant], [/burger|sandwich|taco|hotdog/, Sandwich],
  [/fruit|apple|orange|banana|lemon|cherry|vegetable|tomato/, Cherry], [/fish|sushi/, Fish], [/bowl|soup|noodle/, Soup],
  [/knife|fork|spoon|plate|cutlery|dish/, Utensils], [/pan_|_pan|pot|wok/, CookingPot], [/bottle|flask|jar/, FlaskConical],
  [/bin|trash|garbage/, Trash2], [/statue|sculpt|figur|orn(ament)?_|trophy/, Gem], [/brush|mop|broom/, Brush], [/hammer|drill|tool/, Hammer], [/basket|crate/, ShoppingBasket], [/box|carton/, Package],
]
export const CATEGORY: Record<Category, LucideIcon> = {
  living: Sofa, bedroom: BedDouble, kitchen: CookingPot, bathroom: Bath, office: LampDesk, storage: Archive, lighting: Lamp,
  decoration: Palette, electronics: Tv, leisure: Gamepad2, sport: Dumbbell, food: Croissant, outdoor: Sun, shop: Store,
}
const known = new Map<string, LucideIcon>()
export function drawing(t: Thing): LucideIcon {
  let icon = known.get(t.key)
  if (!icon) {
    const model = t.model.replace(/^prop_(am|as|ch|pr)_/, '')
    icon = KINDS.find(([r]) => r.test(model))?.[1] ?? CATEGORY[t.category] ?? Box
    known.set(t.key, icon)
  }
  return icon
}
