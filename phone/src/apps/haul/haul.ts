// The deliveries of loot (crates/seventh-house/src/haul.rs): what may be sent from where one is,
// and what is on its way.
import { computed, reactive } from 'vue'
import { ask } from '../../host'

export type Kind = { what: string; name: string; n: number; grams: number; price: number }
export type Store = {
  home: number
  name: string
  base: boolean
  kinds: Kind[]
  ride: { name: string; room: number } | null
  /** What a trailer takes, in grams, and what one costs with its truck. */
  trailer: number
  rent: number
  /** How many vehicles one delivery fills at most. */
  most: number
  cash: number
  card: number
  /** The group's money, for who may spend it. */
  group: number | null
}
export type Part = { grams: number; value: number; is: 'empty' | 'goes' | 'stands' | 'taken' | 'lies'; who: string | null; left: number }
export type Going = { from: string; by: 'own' | 'truck'; who: string; may_stop: boolean; waits: number; trucks: number; lots: Part[] }
export type Sight = { store: Store | null; on: Going | null }

export const haul = reactive({
  sight: null as Sight | null,
  /** When it was said: its times go down from there. */
  at: 0,
  now: 0,
  bad: '',
  busy: false,
  /** How much of each sort is to go. */
  chosen: {} as Record<string, number>,
})

let asked = 0
export async function look(route = 'haul.get', data: object = {}): Promise<boolean> {
  const n = ++asked
  const act = route !== 'haul.get'
  if (act) Object.assign(haul, { busy: true, bad: '' })
  try {
    const sight = await ask<Sight>(route, data)
    if (n === asked) Object.assign(haul, { sight: act ? { store: haul.sight?.store ?? null, on: sight.on } : sight, at: Date.now() })
    if (!act) haul.bad = ''
    return true
  } catch (e) {
    if (act || !haul.sight) haul.bad = (e as Error).message
    return false
  } finally {
    if (act) haul.busy = false
  }
}

/** Never more than there is: someone may take of it meanwhile. */
const taken = (k: Kind): number => Math.min(haul.chosen[k.what] ?? 0, k.n)
export const chosen = computed(() => (haul.sight?.store?.kinds ?? []).map((k) => ({ ...k, n: taken(k) })).filter((k) => k.n > 0))
export const grams = computed(() => chosen.value.reduce((n, k) => n + k.n * k.grams, 0))
export const value = computed(() => chosen.value.reduce((n, k) => n + k.n * k.price, 0))

/** 4 850 kg; under ten, 2,5 kg. */
export const kilos = (g: number): string => `${(g / 1000).toLocaleString('fr-FR', { maximumFractionDigits: g < 10_000 ? 1 : 0 })} kg`
