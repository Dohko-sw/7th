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
export type Mine = Home & { of: string | null; left: number | null; rent: number; back: number; flat?: boolean; flats?: Flat[] }
export type Estate = { money: number; bank: number; ads: Ad[]; mine: Mine[]; most: number }
export type Layer = { kind: 'ad'; id: number } | { kind: 'mine'; id: number } | { kind: 'pay'; id: number; way: 'buy' | 'rent' } | { kind: 'flat'; id: number; flat: number }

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
  bad: '',
  down: '',
  busy: false,
})
export const ads = computed(() => agency.has?.ads.filter((a) => agency.only === 'all' || (agency.only === 'buy' ? a.price : a.rent) !== null) ?? null)
export const ad = (id: number): Ad | undefined => agency.has?.ads.find((a) => a.id === id)
export const mine = (id: number): Mine | undefined => agency.has?.mine.find((m) => m.id === id)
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

function take(e: Estate): void {
  Object.assign(agency, { has: e, at: Date.now(), down: '' })
  places([...e.ads, ...e.mine])
  // One that is gone from the lists is not to be looked at.
  agency.layers = agency.layers.filter((l) => ad(l.id) || mine(l.id))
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
  if (got) {
    agency.bad = ''
    agency.tab = 'mine'
    agency.layers = []
    open({ kind: 'mine', id: home })
  }
  return got
}
export async function leave(m: Mine): Promise<void> {
  if (await run('est.leave', { id: m.id })) agency.layers = []
}
/** A flat to someone or, for null, taken back. */
export const give = (id: number, n: number, who: string | null): Promise<boolean> => run('est.flat', { id, n, who })
/** The game takes the player there, and the phone away. */
export async function visit(h: Home): Promise<void> {
  if (agency.busy) return
  agency.busy = true
  agency.bad = ''
  try {
    await ask('est.visit', { id: h.id })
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
export const days = (n: number): string => (n === 1 ? '1 jour' : `${n} jours`)

onPush((m) => {
  if (m.push === 'est' && agency.has) void load()
  else if (m.push === 'who') Object.assign(agency, { has: null, layers: [] })
})
