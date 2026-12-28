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
export type Face = 'wall' | 'walls' | 'floor' | 'ceiling'
export type Walls = 'up' | 'cut' | 'down'
export type Use =
  | 'living' | 'kitchen' | 'dining' | 'bedroom' | 'bathroom' | 'toilet' | 'office' | 'hall' | 'corridor'
  | 'dressing' | 'laundry' | 'storage' | 'garage' | 'games' | 'gym' | 'bar' | 'other'
export type Mode = 'none' | 'editor' | 'shells' | 'home_edit' | 'card' | 'admins'
export type Category =
  | 'living' | 'bedroom' | 'kitchen' | 'food' | 'bathroom' | 'office' | 'storage' | 'lighting'
  | 'electronics' | 'decoration' | 'outdoor' | 'sport' | 'leisure' | 'shop'

export type Tool =
  | { kind: 'select' | 'wall' | 'remove' | 'entry' | 'pick' | 'cut' }
  /** One drawn is for that; one clicked becomes it. */
  | { kind: 'room'; is: Use }
  | { kind: 'stair'; flight: Flight; wide: number }
  | { kind: 'opening'; hole: Hole; style: number; wide: number; high: number; sill: number }
  | { kind: 'paint'; on: Face; finish: number }
  | { kind: 'item'; model: string }
  /** power: 1 to 100. */
  | { kind: 'light'; colour: Rgb; power: number; reach: number }

export type Set =
  | { what: 'height' | 'thick' | 'wide' | 'high' | 'sill' | 'turn' | 'lift' | 'power' | 'reach'; to: number }
  | { what: 'wall' | 'floor' | 'ceiling'; finish: number }
  | { what: 'use'; is: Use }
  /** look: its place in the stock's list. */
  | { what: 'look'; look: number }
  | { what: 'style'; style: number; wide: number; high: number; sill: number }
  | { what: 'colour'; to: Rgb }
  | { what: 'flight'; flight: Flight }

export type Do =
  | { do: 'tool'; tool: Tool }
  | { do: 'undo' | 'redo' | 'delete' | 'duplicate' | 'centre' | 'storey_add' | 'storey_remove' }
  /** 0: the ground's. */
  | { do: 'storey'; to: number }
  | { do: 'turn'; by: number }
  /** live: a slide still held. */
  | { do: 'set'; set: Set; live: boolean }
  | { do: 'grid'; step: number }
  | { do: 'walls'; walls: Walls }
  | { do: 'top' | 'lit'; on: boolean }
  | { do: 'room'; room: number }

export type Chosen =
  | { kind: 'wall'; long: number; thick: number; finish: number }
  | ({ kind: 'room'; room: number } & RoomSays)
  | { kind: 'opening'; hole: Hole; style: number; wide: number; high: number; sill: number }
  | { kind: 'item'; model: string; name: string; turn: number; lift: number }
  | { kind: 'light'; colour: Rgb; power: number; reach: number; lift: number }
  | { kind: 'entry'; turn: number }
  | { kind: 'stair'; flight: Flight; wide: number; finish: number; turn: number }

/** walls: their finish when they all have the same. */
export interface RoomSays { name: string; is: Use; area: number; floor: number; ceiling: number; walls: number | null }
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
  /** The editor's own light. */
  lit: boolean
  rooms: RoomSays[]
  storey: number
  storeys: number
  no_storey: string | null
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
  shells: ShellCard[]
}
export interface Card {
  id: number
  name: string
  about: string
  price: number
  place: string
  owner: Owner
  bank: number
  cash: number
  admin: boolean
  /** The player has a double of the keys. */
  key: boolean
  /** For the owner: who has one, and the players close by. */
  keys: string[]
  near: string[]
}

export type Placed = 'floor' | 'wall' | 'ceiling' | 'small'
/** size: wide, deep and high, about. */
export interface Thing { key: string; model: string; name: string; category: Category; place: Placed; size: [number, number, number] }
export interface Style { hole: Hole; style: number; name: string; wide: number; high: number; sill: number }
export interface Finish { name: string; wall: boolean; floor: boolean; ceiling: boolean; picture: string }
export interface Look { name: string; walls: number; floor: number; ceiling: number }
export interface Stock {
  categories: { id: Category; title: string }[]
  objects: Thing[]
  openings: Style[]
  finishes: Finish[]
  uses: { is: Use; name: string; look: number }[]
  looks: Look[]
}

/** What the client says by itself. */
export type Push =
  | { push: 'mode'; mode: Mode }
  | ({ push: 'stock' } & Stock)
  | { push: 'editor'; name: string; view: View }
  /** picture null: the game does not have it. */
  | { push: 'pictures'; pictures: { key: string; picture: string | null }[] }
  | { push: 'studio'; on: boolean; done: number; of: number }
  | { push: 'leaving' }
  | { push: 'blur' }
  | { push: 'shells'; shells: ShellCard[] }
  | { push: 'home'; home: HomeForm }
  | { push: 'photo'; home: number; photo: string | null }
  | { push: 'card'; card: Card }
  | { push: 'admins'; me: string; admins: Admin[] }
  | { push: 'told'; text: string; good: boolean }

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
}

/** What the page asks, and what it is answered. */
export interface Asks {
  save: [{ name: string }, { id: number; name: string }]
  'shell.new': [Record<string, never>, null]
  'shell.open': [{ id: number }, null]
  'shell.rename': [{ id: number; name: string }, null]
  'shell.delete': [{ id: number }, null]
  'shell.place': [{ id: number }, null]
  'home.photo': [Record<string, never>, null]
  'home.save': [{ id: number; shell: number; name: string; about: string; price: number; here: boolean }, null]
  'home.delete': [{ id: number }, null]
  'home.visit': [{ id: number }, null]
  'home.enter': [{ id: number }, null]
  'home.buy': [{ id: number; card: boolean }, null]
  'home.ring': [{ id: number }, null]
  'home.key': [{ id: number; who: string; give: boolean }, null]
  'admin.set': [{ who: string; on: boolean }, null]
}

export const MOST_NAME = 40
export const MOST_STOREYS = 4
/** How wide stairs can be. */
export const FLIGHTS = [80, 200] as const
export const MOST_ABOUT = 400
export const MOST_PRICE = 50_000_000
