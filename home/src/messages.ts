// All that the page and the client say. The same types in Rust, with what each means, are in
// crates/seventh-house/src/page.rs: change both together.
//
// The page: {n, route, data}, n from 1 when it waits for an answer, else 0. The client: {n, answer}
// or {n, error}, and {push, ..}. Lengths are in centimetres, angles in degrees to the left, a
// model's key is 16 hexadecimal digits, a finish is its place in the stock's list.

export type Rgb = [number, number, number]
export type Hole = 'door' | 'window' | 'arch'
export type Flight = 'straight' | 'quarter' | 'half'
export type Owner = 'free' | 'me' | 'friend' | 'other'
export type Face = 'wall' | 'walls' | 'floor' | 'ceiling' | 'leaf' | 'frame'
/** What is drawn: a ceiling at another height, a hole in the floor (a mezzanine), a part of it in another finish. */
export type Layer = 'ceiling' | 'void' | 'zone'
/** The form of what is cut out: square, corners cut, corners a little round, round, around a corner. */
export type Cut = 'square' | 'corners' | 'soft' | 'round' | 'bent'
export type Walls = 'up' | 'cut' | 'down'
export type Use =
  | 'living' | 'kitchen' | 'dining' | 'bedroom' | 'bathroom' | 'toilet' | 'office' | 'hall' | 'corridor'
  | 'dressing' | 'laundry' | 'storage' | 'garage' | 'games' | 'gym' | 'bar' | 'other'
export type Mode = 'none' | 'editor' | 'shells' | 'home_edit' | 'card' | 'admins' | 'bases' | 'site' | 'garage' | 'stash' | 'fridge'
  | 'arenas' | 'arena' | 'tracks' | 'track' | 'drops' | 'things' | 'block' | 'tablet'
export type Category =
  | 'living' | 'bedroom' | 'kitchen' | 'food' | 'bathroom' | 'office' | 'storage' | 'lighting'
  | 'electronics' | 'decoration' | 'outdoor' | 'sport' | 'leisure' | 'shop'

export type Tool =
  | { kind: 'select' | 'wall' | 'remove' | 'entry' | 'pick' | 'cut' | 'stash' }
  /** One drawn is for that; one clicked becomes it. */
  | { kind: 'room'; is: Use }
  /** ladder: that instead; the rest is what an older game shows there. */
  | { kind: 'stair'; flight: Flight; wide: number; ladder: boolean }
  /** leaf, frame: the finishes it comes with; its usual ones without. */
  | { kind: 'opening'; hole: Hole; style: number; wide: number; high: number; sill: number; leaf?: number; frame?: number }
  /** turn: degrees to the left, for who looks at it. */
  | { kind: 'paint'; on: Face; finish: number; turn?: number }
  /** up: of a ceiling. turn: of a zone's finish. */
  | { kind: 'hollow'; layer: Layer; cut: Cut; up?: number; finish?: number; turn?: number }
  | { kind: 'item'; model: string }
  /** power: 1 to 100. */
  | { kind: 'light'; colour: Rgb; power: number; reach: number }

export type Set =
  | { what: 'height' | 'thick' | 'wide' | 'high' | 'sill' | 'turn' | 'lift' | 'power' | 'reach' | 'round' | 'rise'; to: number }
  | { what: 'wall' | 'floor' | 'ceiling' | 'leaf' | 'frame'; finish: number }
  /** Which way the picture of a finish goes. */
  | { what: 'way'; on: Face; to: number }
  /** null: only the door's frame. */
  | { what: 'swing'; to: number | null }
  | { what: 'shut'; on: boolean }
  | { what: 'use'; is: Use }
  /** look: its place in the stock's list. */
  | { what: 'look'; look: number }
  | { what: 'style'; style: number; wide: number; high: number; sill: number }
  | { what: 'colour'; to: Rgb }
  | { what: 'flight'; flight: Flight; ladder: boolean }

export type Do =
  | { do: 'tool'; tool: Tool }
  | { do: 'undo' | 'redo' | 'delete' | 'duplicate' | 'centre' | 'storey_add' | 'storey_remove' }
  /** A storey more with its stairs or its ladder; a mezzanine is over a part of a room only. */
  | { do: 'up'; ladder: boolean; mezzanine: boolean }
  /** 0: the ground's. */
  | { do: 'storey'; to: number }
  | { do: 'turn'; by: number }
  /** live: a slide still held. */
  | { do: 'set'; set: Set; live: boolean }
  | { do: 'grid'; step: number }
  | { do: 'walls'; walls: Walls }
  | { do: 'top' | 'lit' | 'under'; on: boolean }
  | { do: 'room'; room: number }

export type Chosen =
  | { kind: 'wall'; long: number; thick: number; finish: number; way: number }
  | ({ kind: 'room'; room: number } & RoomSays)
  /** inner: between two rooms, where a door opens and closes; shut: closed when one comes in. */
  | { kind: 'opening'; hole: Hole; style: number; wide: number; high: number; sill: number; leaf: number; frame: number; inner: boolean; swing: number | null; shut: boolean }
  | { kind: 'item'; model: string; name: string; turn: number; lift: number }
  | { kind: 'light'; colour: Rgb; power: number; reach: number; lift: number }
  | { kind: 'entry'; turn: number }
  | { kind: 'stair'; flight: Flight; wide: number; finish: number; turn: number; ladder: boolean }
  | { kind: 'stash' }
  /** round: of the corner picked, else the most round one's. least, most: of up. way: its finish's turn. */
  | {
      kind: 'hollow'; layer: Layer; up: number; least: number; most: number; finish: number; way: number; round: number
      corner: number | null; corners: number; area: number
    }

/** walls: their finish when they all have the same. ways: how much those of the floor, the ceiling
 * and the walls are turned. */
export interface RoomSays { name: string; is: Use; area: number; floor: number; ceiling: number; walls: number | null; ways: [number, number, number] }
export interface Count { is: number; most: number }

export interface View {
  tool: Tool
  chosen: Chosen | null
  undo: boolean
  redo: boolean
  dirty: boolean
  grid: number
  walls: Walls
  top: boolean
  /** The ceiling is looked at, from under it. */
  under: boolean
  /** The editor's own light. */
  lit: boolean
  rooms: RoomSays[]
  storey: number
  storeys: number
  no_storey: string | null
  /** It is only for want of stairs: 'up' makes them too. */
  no_way_up: boolean
  height: number
  measure: string | null
  refused: string | null
  unfinished: string | null
  hints: { key: string; what: string }[]
  items: Count
  lights: Count
  area: number
}

export interface ShellCard { id: number; name: string; rev: number; homes: number }
export interface Admin { login: string; playing: string | null }
export interface HomeForm {
  id: number
  shell: number
  name: string
  about: string
  price: number
  place: string
  owned: boolean
  /** For groups to buy. */
  base: boolean
  /** The tier of reputation it takes, from 1, and what each is called. */
  tier: number
  tiers: string[]
  /** What the storage of a base that asks for each takes, in kilos. */
  stores?: number[]
  /** For a day, 0 when it is not for rent; and whether it is for sale. */
  rent: number
  sale: boolean
  shells: ShellCard[]
  /** A building where flats are sold, and the garages there are to sell; null: it is none. */
  block: Block | null
  bays: Bay[]
}
/** What is sold in a building: interiors that were drawn, and garages (`bay`, from 1). */
export interface Block {
  kinds: { shell: number; price: number }[]
  /** `name`: what it is called there, when that is not the usual. */
  bays?: BaySold[]
}
export interface BaySold { bay: number; price: number; name?: string; about?: string }
export interface Bay { bay: number; name: string; places: number }
/** Someone's flat in a building. */
export interface Resident { home: number; who: string }
/** A building as a player sees it at its door. */
export interface BlockSays {
  id: number
  name: string
  about: string
  place: string
  /** The cheapest flat, and whether one may have a garage. */
  from: number
  garages: boolean
  /** The player's own flat there, and those they have a double of the keys of. */
  mine: number | null
  keys: Resident[]
  /** The others who are at home now; null: not known yet. */
  there: Resident[] | null
  admin: boolean
}
export interface Card {
  id: number
  name: string
  about: string
  price: number
  place: string
  /** For a day; 0: it is not for rent. */
  rent: number
  rent_only: boolean
  /** Whoever lives there rents it. */
  rented: boolean
  /** A house of the map: one walks in. */
  world: boolean
  owner: Owner
  bank: number
  cash: number
  admin: boolean
  /** The player has a double of the keys. */
  key: boolean
  /** For the owner: who has one, and the players close by. */
  keys: string[]
  near: string[]
  /** A group's to buy, from the phone; the group it is the base of, and whether that is the player's. */
  base: boolean
  group: string | null
  mine: boolean
  /** Its door is open to everyone. */
  unlocked: boolean
  /** The building it is a flat of; 0: it is not one. */
  of: number
}

/** The interior of a home that has none of ours: it is a house of the map. */
export const NO_SHELL = 0
export const MOST_RENT = 1_000_000
/** How many days are paid at once. */
export const TERMS = [1, 3, 7]
/** What is placed outside a base or a home. */
export type Step = 'zone' | 'doors' | 'door' | 'garage' | 'exit' | 'spots' | 'chest' | 'flats' | 'way' | 'sale'
/** What is placed on the map of an activity. */
export type MapStep = 'zone' | 'defence' | 'attack' | 'more' | 'loot' | 'outs' | 'points' | 'settings'
export type TrackStep = 'start' | 'gates' | 'settings'
/** There is nothing else to place there. */
export type DropsStep = 'drops'
export type ThingsStep = 'things'
export type SiteDo =
  | { do: 'step'; step: Step | MapStep | TrackStep | DropsStep | ThingsStep }
  | { do: 'undo' | 'redo' | 'delete' | 'clear' | 'all' | 'centre' }
  | { do: 'turn'; by: number }
  | { do: 'top'; on: boolean }
  /** Of a track: it comes back to its start; and the gate picked, in metres more. */
  | { do: 'round'; on: boolean }
  | { do: 'widen'; by: number }
  /** To this one of those placed, from 1. */
  | { do: 'see'; n: number }
  /** Each click lays down one more of this object; null: a click takes what is there. */
  | { do: 'hold'; what: number | null }
  /** The object in hand or picked, in centimetres. */
  | { do: 'raise'; by: number }
  /** What is placed from there on is for this flat alone. */
  | { do: 'of'; flat: number; step: 'doors' | 'way' | 'chest' }
  | { do: 'add_flat' }
  | { do: 'drop_flat'; flat: number }
  | { do: 'shell'; flat: number; shell: number }
export const MOST_FLATS = 16
export const MOST_CHESTS = 4
export interface FlatView { n: number; doors: number; way: boolean; shell: number; chest: boolean }
export interface SiteView {
  step: Step
  corners: number
  /** The last corner is joined to the first. */
  closed: boolean
  /** Square metres. */
  area: number
  /** Doors of the world on the grounds, and how many are picked. */
  found: number
  keys: number
  door: boolean
  garage: boolean
  exit: boolean
  /** How many parking places. */
  spots: number
  /** Storage points everyone shares. */
  chests: number
  /** The flat something is placed for; 0: none. */
  flat: number
  flats: FlatView[]
  /** Vehicles would stand in each other: what is drawn in red is to be moved. */
  crowded: boolean
  undo: boolean
  redo: boolean
  dirty: boolean
  top: boolean
  /** Why it cannot be kept as it is. */
  refused: string | null
}
export type PlaceKind = 'home' | 'house' | 'base' | 'block' | 'unit' | 'flat'
/** One of all that is placed on the map (crates/seventh-house/src/manage.rs says what each means). */
export interface Place {
  id: number
  kind: PlaceKind
  /** What it is a flat of: its name, its photo and its door are that one's. */
  of?: number
  name: string
  about: string
  price: number
  rent: number
  sale: boolean
  tier: number
  shell: number
  /** What its interior is called. */
  inside: string
  who?: string
  rented: boolean
  photo: number
  /** Something is stored there. */
  stored: boolean
  garage: boolean
  cars: number
  spots: number
  /** The garage of a flat that was bought; 0: none. */
  bay: number
  block?: Block
  /** How many live in a building. */
  homes: number
  /** Where its door is, in words, and metres away. */
  place: string
  far: number
}
/** Only what changes. */
export interface Change { id: number; name?: string; about?: string; price?: number; rent?: number; sale?: boolean; tier?: number; shell?: number; bay?: number; block?: Block }
/** An interior seen from above; `walls`: from, to, and how thick. `stores`: how many points open its storage. */
export interface Room { storeys: number; rooms: string[]; area: number; walls: [number, number, number, number, number][]; stores: number }
/** A map of an activity; id 0: a new one. */
export interface Arena {
  id: number
  name: string
  money: number
  /** Seconds. */
  lasts: number
  place: string
  /** How many places of the money, and ways out. */
  loot: number
  outs: number
  /** The names of the activities played on it. */
  plays: string[]
}
/** Mirrors crates/seventh-house/src/deal.rs: what lies around Jason and Lucia, and how far from them. */
export const MOST_THINGS = 64
export const THINGS_REACH = 30
export type ThingSort = 'drugs' | 'tools' | 'money' | 'tables' | 'crates'
export interface ThingSays { name: string; sort: ThingSort }
export interface ThingsView {
  placed: number
  /** The object each click lays down, and the one picked: their place in the list. */
  hand: number | null
  chosen: number | null
  turned_away: number
  undo: boolean
  redo: boolean
  dirty: boolean
  top: boolean
}
/** The drop points of the deliveries as they are placed, in metres on the map. */
export interface DropsView {
  points: [number, number][]
  /** The one picked, from 1; 0: none. */
  chosen: number
  /** What is looked at. */
  here: [number, number]
  /** How often a point did not stay, too near another one. */
  turned_away: number
  undo: boolean
  redo: boolean
  top: boolean
}
export const MOST_DROPS = 17
/** In metres. */
export const DROPS_APART = 300

/** A track of the races; id 0: a new one. */
export interface Track {
  id: number
  name: string
  /** The most one may ask for. */
  laps: number
  prize: number
  place: string
  /** It comes back to its start. */
  closed: boolean
  /** Of a lap, in metres. */
  long: number
  gates: number
  /** Its way from above, in metres, the north up. */
  shape: [number, number][]
}
export interface TrackView {
  step: TrackStep
  start: boolean
  gates: number
  closed: boolean
  /** The gate picked, or the last, from 1; 0: none. How wide it is, in metres. */
  gate: number
  wide: number
  long: number
  undo: boolean
  redo: boolean
  dirty: boolean
  top: boolean
  /** Why it cannot be kept as it is. */
  refused: string | null
}
/** An activity on a map. `teams`, at most; 1: each for themselves; 0: not at all, and what it lacks. */
export interface Playable { kind: string; name: string; teams: number; lacks: string | null }
export interface ArenaView {
  step: MapStep
  corners: number
  closed: boolean
  /** Square metres. */
  area: number
  defence: boolean
  attack: boolean
  loot: number
  outs: number
  /** Other starts than the first two teams', and the places to hold. */
  more: number
  points: number
  plays: Playable[]
  undo: boolean
  redo: boolean
  dirty: boolean
  top: boolean
  /** Why it cannot be kept as it is. */
  refused: string | null
}
export interface Garage {
  home: number
  name: string
  cars: { id: number; name: string; by: string; out: boolean }[]
  most: number
}
/** Something one owns; `n` alike. `kind`: of the client's table of names. */
export interface Good { id: number; hash: number; weapon: boolean; kind: string; name: string; n: number; rounds: number | null; photo?: string }
/** The storage of a home, with what is on the player. */
export interface Stash {
  name: string
  /** One may take, not only lay in. */
  take: boolean
  /** All of it is there; else more comes. */
  whole: boolean
  me: Good[]
  there: Good[]
}
export type FoodLook = 'water' | 'soda' | 'juice' | 'milk' | 'apple' | 'sandwich' | 'pizza' | 'salad' | 'yoghurt' | 'eggs' | 'cheese' | 'ready' | 'dish' | 'can' | 'pack'
/** health: given back, in hundredths. bag: it can be carried away. */
export interface Food { id: number; name: string; look: FoodLook; n: number; price: number; health: number; drink: boolean; bag: boolean }
/** Sorts of food in one dish, at least and at most. */
export const COOKED = [2, 3] as const
/** The fridge of a home, and the food on the player. */
export interface Fridge {
  /** Opened at the oven. */
  cooks: boolean
  /** One may put in, order and cook; take for one's bag. Else one may only eat there. */
  fills: boolean
  takes: boolean
  /** Places that are free, of so many. */
  room: number
  most: number
  cook_ms: number
  foods: Food[]
  me: Food[]
  /** What can be ordered. */
  sold: Food[]
  cash: number
  /** null: the bank did not say yet. */
  bank: number | null
}
/** One kind of it; grams and price are of one. */
export interface LootGood { what: string; kind: string; name: string; n: number; grams: number; price: number; photo?: string }
/** A bag put there, with what is in it. */
export interface LootSack { id: number; name: string; photo?: string | null; load: LootGood[] }
/** room: in grams; 0: there is no bag. */
export interface LootSide { name: string; load: LootGood[]; room: number }
/** The loot of a storage, or of the boot of a vehicle, which has nothing else. */
export interface LootView {
  name: string
  boot: boolean
  take: boolean
  bag: LootSide
  there: LootSide
  /** The photo of the bag on the player's back; none: they have none. */
  wears?: string
  sacks?: LootSack[]
  /** How to carry away what is there, when one vehicle does not take it. */
  more?: string
}

export type Placed = 'floor' | 'wall' | 'ceiling' | 'small'
/** size: wide, deep and high, about. good_for: what a player can do at it, in one line. */
export interface Thing { key: string; model: string; name: string; category: Category; place: Placed; size: [number, number, number]; good_for: string | null }
export interface Style { hole: Hole; style: number; name: string; wide: number; high: number; sill: number }
export interface Finish { name: string; wall: boolean; floor: boolean; ceiling: boolean; door: boolean; picture: string }
export interface Look { name: string; walls: number; floor: number; ceiling: number }
export interface Stock {
  categories: { id: Category; title: string }[]
  objects: Thing[]
  openings: Style[]
  finishes: Finish[]
  uses: { is: Use; name: string; look: number }[]
  looks: Look[]
  ready: Ready[]
}
/** An interior that is there at once. walls: its ground floor's, seen from above: from, to, and how thick. */
export interface Ready {
  key: string
  name: string
  about: string
  kind: 'house' | 'base'
  storeys: number
  rooms: number
  stores: number
  walls: [number, number, number, number, number][]
}

export interface Places { places: Place[] | null; old: boolean; bays: Bay[]; tiers: string[]; stores: number[] }

/** What the client says by itself. */
export type Push =
  | { push: 'mode'; mode: Mode }
  | ({ push: 'stock' } & Stock)
  /** stores: what a storage point takes there, in words. */
  | { push: 'editor'; name: string; view: View; stores?: string }
  /** For the tablet: the group, and that something of it changed. */
  | { push: 'party'; party: Party }
  | { push: 'stirs' }
  /** picture null: the game does not have it. */
  | { push: 'pictures'; pictures: { key: string; picture: string | null }[] }
  | { push: 'studio'; on: boolean; done: number; of: number }
  | { push: 'leaving' }
  | { push: 'blur' }
  | { push: 'shells'; shells: ShellCard[] }
  | { push: 'home'; home: HomeForm }
  | { push: 'photo'; home: number; photo: string | null }
  | { push: 'card'; card: Card }
  | { push: 'block'; block: BlockSays }
  | { push: 'admins'; me: string; admins: Admin[] }
  /** places null: not known yet. old: the server cannot change them from here. */
  | ({ push: 'places' } & Places)
  | { push: 'site'; view: SiteView }
  | { push: 'arenas'; arenas: Arena[] }
  /** The map to be drawn, then what is drawn of it. */
  | { push: 'arena'; arena: Arena }
  | { push: 'drawn'; view: ArenaView }
  | { push: 'tracks'; tracks: Track[] }
  | { push: 'track'; track: Track }
  | { push: 'traced'; view: TrackView }
  | { push: 'placed'; view: DropsView; saved: boolean }
  /** The shore of the map, in metres, piece by piece. */
  | { push: 'chart'; coast: [number, number, number, number][] }
  | { push: 'objects'; objects: ThingSays[] }
  | { push: 'things'; view: ThingsView }
  | { push: 'garage'; garage: Garage }
  | { push: 'stash'; stash: Stash }
  | { push: 'fridge'; fridge: Fridge }
  | { push: 'loot'; loot: LootView | null }
  | { push: 'told'; text: string; good: boolean }

/** The group as the phone has it too (crates/larp-online/src/phone.rs). */
export interface Party {
  me: number
  most: number
  group: { id: number; name: string; chief: number; members: { id: number; name: string; level: number; online: boolean }[]; invited: string[] } | null
}
export type Right = 'invite' | 'exclude' | 'roles' | 'name' | 'see' | 'spend' | 'base' | 'enter' | 'chest' | 'take'
/** What the server says of a group (online/server/src/crew.rs), as much of it as the tablet shows. */
export interface Crew {
  id: number
  fame: number
  tier: number
  tiers: { name: string; from: number }[]
  role: number
  rights: Right[]
  roles: { role: number; name: string }[]
  members: { id: number; role: number }[]
  /** Not for all to see. */
  money: number | null
  most: number
  base: { id: number; name: string; about: string; photo: number; tier: number } | null
}
export interface Move { id: number; who: string; kind: string; amount: number; name: string; note: string; at: number }
/** Mirrors crates/seventh-house/src/raid.rs. Loads are in grams, the shield in seconds. */
export interface Tablet { tree: PerkNode[]; used: number; room: number; tier: number; guards: number; arms: string; shield: number; raids: Past[] }
export interface PerkNode {
  id: string
  branch: string
  name: string
  about: string
  level: number
  /** Price and tier of each. */
  steps: [number, number][]
  /** What one has at each level, from none. */
  gives: string[]
  after: [string, number] | null
}
/** took: names and numbers; none: they were pushed back. */
export interface Past { by: string; at: number; took: [string, number][] }

/** What the page says and waits for nothing. */
export interface Says {
  'ui.ready': Record<string, never>
  'ui.areas': { areas: [number, number, number, number][]; typing: boolean }
  'ui.error': { text: string }
  'ui.close': Record<string, never>
  do: Do
  pictures: { keys: string[] }
  studio: { on: boolean }
  leave: Record<string, never>
  shells: Record<string, never>
  admins: Record<string, never>
  'home.edit': { id: number }
  /** The card of a home, from the door of its building. */
  'home.card': { id: number }
  /** The phone opens on what is for sale in a building. */
  'block.phone': { id: number }
  bases: Record<string, never>
  /** The homes whose photo there is room for now. */
  'place.photos': { ids: number[] }
  'site.do': SiteDo
  'site.leave': Record<string, never>
  arenas: Record<string, never>
  tracks: Record<string, never>
  /** To the drop points, drawn with site.do and site.leave as the rest; and the view goes there. */
  drops: Record<string, never>
  'drops.go': { x: number; y: number }
}

/** What the page asks, and what it is answered. */
export interface Asks {
  save: [{ name: string }, { id: number; name: string }]
  'shell.new': [{ ready?: string }, null]
  'shell.open': [{ id: number }, null]
  'shell.rename': [{ id: number; name: string }, null]
  'shell.delete': [{ id: number }, null]
  'shell.place': [{ id: number }, null]
  'home.photo': [Record<string, never>, null]
  'home.save': [{ id: number; shell: number; name: string; about: string; price: number; here: boolean; base: boolean; tier?: number; rent: number; sale: boolean; block?: Block }, null]
  'home.delete': [{ id: number }, null]
  'home.visit': [{ id: number }, null]
  'home.enter': [{ id: number }, null]
  'home.buy': [{ id: number; card: boolean }, null]
  'home.rent': [{ id: number; days: number; card: boolean }, null]
  'home.ring': [{ id: number }, null]
  'home.key': [{ id: number; who: string; give: boolean }, null]
  'home.lock': [{ id: number; on: boolean }, null]
  /** One taken from where the administrator stands: it is sent with the card. */
  'place.photo': [{ id: number }, null]
  'place.save': [{ change: Change; ready?: string; photo: boolean }, null]
  'place.room': [{ id: number }, Room]
  'place.see': [{ id: number; shell?: number }, null]
  'place.go': [{ id: number }, null]
  'site.new': [{ shell?: number; house?: boolean; block?: boolean }, null]
  'site.open': [{ id: number }, null]
  /** A map is drawn with site.do and site.leave, as a base. */
  'arena.new': [Record<string, never>, null]
  'arena.open': [{ id: number }, null]
  'arena.save': [{ name: string; money: number; lasts: number }, null]
  'arena.delete': [{ id: number }, null]
  'track.new': [Record<string, never>, null]
  'track.open': [{ id: number }, null]
  'track.save': [{ name: string; laps: number; prize: number }, null]
  'track.delete': [{ id: number }, null]
  /** They are kept as they are placed: answered once all of them are. */
  'drops.save': [Record<string, never>, null]
  'things.save': [Record<string, never>, null]
  /** From the tablet: a question of the phone's (crates/larp-online/src/tablet.rs says which). */
  tab: [{ route: string; data?: object }, unknown]
  'garage.out': [{ id: number }, null]
  'garage.drop': [{ id: number }, null]
  'stash.put': [{ weapon: number } | { item: number; n: number }, null]
  'stash.take': [{ id: number } | { item: number; n: number }, null]
  'fridge.put': [{ item: number; n: number }, null]
  'fridge.take': [{ item: number; n: number }, null]
  'fridge.eat': [{ item: number }, null]
  'fridge.buy': [{ basket: { item: number; n: number }[]; card: boolean }, null]
  /** Answered once it is cooked. */
  'fridge.cook': [{ foods: number[] }, null]
  'loot.move': [{ what: string; n: number; take: boolean }, null]
  'loot.pour': [{ take: boolean }, null]
  'loot.lay': [Record<string, never>, null]
  'loot.wear': [{ id: number }, null]
  'loot.empty': [{ id: number }, null]
  'admin.set': [{ who: string; on: boolean }, null]
}

export const MOST_NAME = 40
export const MOST_STOREYS = 4
/** How wide stairs can be. */
export const FLIGHTS = [80, 200] as const
export const MOST_ABOUT = 400
export const MOST_PRICE = 50_000_000
/** Interiors sold in one building. */
export const MOST_KINDS = 8
/** Parking places outside a home. */
export const MOST_SPOTS = 8
/** Of the map of an activity: its places, its money, and its minutes. */
export const MOST_LOOT = 8
export const MOST_OUTS = 6
export const MOST_MORE = 10
export const MOST_POINTS = 5
export const ARENA_MONEY = [1_000, 2_000_000] as const
export const ARENA_MINUTES = [1, 15] as const
/** Of a track. */
export const MOST_GATES = 60
export const GATE_WIDE = [6, 60] as const
export const MOST_LAPS = 20
export const MOST_TRACK_PRIZE = 500_000
