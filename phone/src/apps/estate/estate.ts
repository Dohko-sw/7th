// What the screens of the estate agent share. The questions and their types are in
// crates/seventh-house/src/estate.rs.
import { computed, reactive } from 'vue'
import { ask, onPush, say } from '../../host'
import type { Flat } from '../../store'
import { places } from './places'

export type Home = { id: number; name: string; about: string; photo: boolean; at: [number, number]; world: boolean; garage: boolean; spots: number }
/** No price: only for rent. No rent, for a day: only for sale. */
export type Ad = Home & { price: number | null; rent: number | null }
/** `of`: whose it is, when one only has a double of the keys, or a flat there (`flat`). `left`: seconds of rent. */
export type Mine = Home & { of: string | null; left: number | null; rent: number; back: number; flat?: boolean; flats?: Flat[] } & Partial<Unit>
/** What a flat bought in a building (`block`) has besides: its interior's name, its garage, and those it may have. */
export type Unit = { block: number | null; inside: string | null; bay: BayHas | null; bays: BayAd[] }
/** `rev`: when the interior last changed. */
export type KindAd = { shell: number; name: string; rev: number; price: number }
/** `bay`: from 1. The number of its interior is that, below zero. */
export type BayAd = { bay: number; name: string; places: number; price: number }
export type BayHas = { bay: number; name: string; places: number; cars: number }
/** Anyone buys a flat there, once. `homes`: how many live there. `mine`: the player's own flat. */
export type BlockAd = Home & { kinds: KindAd[]; bays: BayAd[]; homes: number; mine: number | null }
export type Estate = { money: number; bank: number; ads: Ad[]; mine: Mine[]; most: number; blocks?: BlockAd[] }
export type Layer =
  | { kind: 'ad' | 'mine' | 'block' | 'bay'; id: number }
  | { kind: 'pay'; id: number; way: 'buy' | 'rent' }
  /** A flat in a building, with a garage or (0) none. */
  | { kind: 'pay'; id: number; way: 'take'; shell: number; bay: number }
  /** A garage for a flat one has. */
  | { kind: 'pay'; id: number; way: 'bay'; bay: number }
  | { kind: 'flat'; id: number; flat: number }

/** How many days are paid at once, and the most one has ahead. */
export const TERMS = [1, 3, 7]
export const MOST_DAYS = 30
const DAY_S = 86_400

export const agency = reactive({
  tab: 'ads' as 'ads' | 'mine',
  only: 'all' as 'all' | 'buy' | 'rent',
  has: null as Estate | null,
  /** When it was said: the rents go down from there. */
  at: 0,
  layers: [] as (Layer & { n: number })[],
  /** The building to show once the lists are there. */
  wanted: 0,
  bad: '',
  down: '',
  busy: false,
})
export const ads = computed(() => agency.has?.ads.filter((a) => agency.only === 'all' || (agency.only === 'buy' ? a.price : a.rent) !== null) ?? null)
export const ad = (id: number): Ad | undefined => agency.has?.ads.find((a) => a.id === id)
export const mine = (id: number): Mine | undefined => agency.has?.mine.find((m) => m.id === id)
export const block = (id: number): BlockAd | undefined => agency.has?.blocks?.find((b) => b.id === id)
/** The player's own flat in a building. */
const unit = (id: number): Mine | undefined => agency.has?.mine.find((m) => m.block === id && !m.of)
/** Whose photo is shown: a flat has that of its building. */
export function front(h: Home | Mine): { id: number; has: boolean } {
  const b = !h.photo && 'block' in h && h.block ? block(h.block) : undefined
  return b ? { id: b.id, has: b.photo } : { id: h.id, has: h.photo }
}
export const cheapest = (b: BlockAd): number => Math.min(...b.kinds.map((k) => k.price))
/** The garages a flat may have instead of its own. */
export const otherBays = (m: Mine): BayAd[] => (m.of ? [] : (m.bays ?? []).filter((b) => b.bay !== m.bay?.bay))
/** All there is to have, the cheapest first; null: not said yet. */
export const offers = computed(() => {
  const blocks = agency.only === 'rent' ? [] : (agency.has?.blocks ?? []).filter((b) => b.kinds.length)
  const all = [...blocks.map((block) => ({ price: cheapest(block), block, ad: undefined })), ...(ads.value ?? []).map((ad) => ({ price: ad.price ?? Infinity, block: undefined, ad }))]
  return ads.value && all.sort((a, b) => (a.price === b.price ? 0 : a.price - b.price))
})
export const owned = computed(() => agency.has?.mine.filter((m) => !m.of).length ?? 0)

let opened = 0
export function open(l: Layer): void {
  // Enter must not press again what is now under it.
  ;(document.activeElement as HTMLElement | null)?.blur()
  agency.bad = ''
  agency.layers.push({ ...l, n: ++opened })
}
export function back(): void {
  agency.bad = ''
  agency.layers.pop()
}
export function show(tab: typeof agency.tab): void {
  agency.tab = tab
  void load()
}

/** What a screen shows is still in the lists. */
function there(l: Layer): boolean {
  const b = block(l.id)
  if (l.kind === 'block') return !!b
  if (l.kind === 'bay') return !!mine(l.id)?.bays?.length
  if (l.kind === 'pay' && l.way === 'take') return !!b && b.kinds.some((k) => k.shell === l.shell) && (!l.bay || b.bays.some((x) => x.bay === l.bay))
  if (l.kind === 'pay' && l.way === 'bay') return !!mine(l.id)?.bays?.some((x) => x.bay === l.bay)
  return !!(ad(l.id) || mine(l.id))
}
function take(e: Estate): void {
  Object.assign(agency, { has: e, at: Date.now(), down: '' })
  void places([...e.ads, ...(e.blocks ?? []), ...e.mine])
  agency.layers = agency.layers.filter(there)
  if (agency.wanted && block(agency.wanted)) open({ kind: 'block', id: agency.wanted })
  agency.wanted = 0
}
/** From nothing, on what the application is opened on: "mine", or "block:12" for a building. */
export function start(goal: string | null): void {
  const at = goal?.match(/^block:(\d+)$/)
  Object.assign(agency, { tab: goal === 'mine' ? 'mine' : 'ads', only: 'all', layers: [], wanted: at ? Number(at[1]) : 0, bad: '', down: '', busy: false })
}
export async function load(): Promise<void> {
  try {
    take(await ask<Estate>('est.home'))
  } catch (e) {
    agency.down = (e as Error).message
  }
}

/** False when refused, `bad` says why. */
async function run(route: string, data: object): Promise<boolean> {
  if (agency.busy) return false
  agency.busy = true
  agency.bad = ''
  try {
    take(await ask<Estate>(route, data))
    return true
  } catch (e) {
    // A price may have changed, or somebody was faster.
    await load()
    agency.bad = (e as Error).message
    return false
  } finally {
    agency.busy = false
  }
}

const till = (m?: Mine): number => (m?.left == null ? 0 : m.left)
export async function pay(home: number, way: 'buy' | 'rent', days: number, sum: number, card: boolean): Promise<boolean> {
  const was = mine(home)
  const done = way === 'buy' ? await run('est.buy', { id: home, price: sum, card }) : await run('est.rent', { id: home, days, rent: sum, card })
  const now = mine(home)
  // An answer that got lost: it is theirs all the same, not to be paid twice.
  const got = done || (!agency.down && !!now && !now.of && (way === 'buy' ? now.left === null : !was || was.of !== null || till(now) > till(was) + DAY_S / 2))
  if (got) land(home)
  return got
}
/** On the page of a home one has just paid for. */
function land(home: number): void {
  Object.assign(agency, { tab: 'mine', layers: [] })
  open({ kind: 'mine', id: home })
}
/** A flat in a building, with a garage or (0) none: `sum` is for both. */
export async function buyFlat(id: number, shell: number, bay: number, sum: number, card: boolean): Promise<void> {
  await run('est.take', { id, shell, bay, price: sum, card })
  // Theirs too when the answer got lost.
  const got = unit(id)
  if (got) land(got.id)
}
export async function buyBay(id: number, bay: number, sum: number, card: boolean): Promise<void> {
  await run('est.bay', { id, bay, price: sum, card })
  if (mine(id)?.bay?.bay === bay) land(id)
}
export async function leave(m: Mine): Promise<void> {
  if (await run('est.leave', { id: m.id })) agency.layers = []
}
/** A flat to someone or, for null, taken back. */
export const give = (id: number, n: number, who: string | null): Promise<boolean> => run('est.flat', { id, n, who })
/** The game takes the player there, and the phone away. `shell`: of a building, which interior or garage. */
export async function visit(id: number, shell?: number): Promise<void> {
  if (agency.busy) return
  agency.busy = true
  agency.bad = ''
  try {
    await ask('est.visit', { id, shell })
    say('ui.close')
  } catch (e) {
    agency.bad = (e as Error).message
  } finally {
    agency.busy = false
  }
}

/** Of a rent, as "2 j 5 h". */
export function lasts(s: number): string {
  const [d, h, m] = [Math.floor(s / DAY_S), Math.floor((s % DAY_S) / 3600), Math.floor((s % 3600) / 60)]
  if (d) return h ? `${d} j ${h} h` : `${d} j`
  return h ? `${h} h ${String(m).padStart(2, '0')}` : `${Math.max(m, 1)} min`
}
export const counted = (n: number, one: string): string => `${n} ${one}${n > 1 ? 's' : ''}`
export const days = (n: number): string => (n === 1 ? '1 jour' : `${n} jours`)

onPush((m) => {
  if (m.push === 'est' && agency.has) void load()
  // The door of the same building again: nothing else would say so.
  else if (m.push === 'goto' && m.app === 'estate' && String(m.page).startsWith('block:')) {
    start(m.page as string)
    void load()
  } else if (m.push === 'who') Object.assign(agency, { has: null, layers: [] })
})
