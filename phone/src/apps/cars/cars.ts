// What the screens of the dealer share: the catalogue, what one has, the photos, the screens on top
// of each other. The questions and their types are in crates/seventh-house/src/dealer.rs.
import { computed, reactive } from 'vue'
import { ask, onPush, say } from '../../host'

export type Model = { id: string; name: string; price: number }
export type Class = { name: string; cars: Model[] }
export type Garage = { home: number; name: string; group: string | null; has: number; most: number; at: [number, number] }
export type Sale = { home: number; name: string; price: number; at: [number, number] }
export type Owned = { id: number; model: string; name: string; home: string | null; home_id: number | null; at: [number, number] | null; spot: boolean; out: boolean; group: string | null }
export type Showroom = { money: number; bank: number; garages: Garage[]; sale: Sale[]; cars: Owned[] }
export type Step = { title: string; text: string; done: boolean }
export type Layer =
  | { kind: 'car'; car: Model }
  | { kind: 'buy'; car: Model }
  | { kind: 'garage' }
  | { kind: 'done'; car: Model; steps: Step[]; at: [number, number] | null }
  | { kind: 'owned'; car: Owned }

export const shop = reactive({
  tab: 'list' as 'list' | 'mine',
  /** The category in view, by its place in the list. */
  at: 0,
  search: '',
  classes: null as Class[] | null,
  room: null as Showroom | null,
  /** The last is on top. `n` stays a screen's when those under it go. */
  layers: [] as (Layer & { n: number })[],
  /** What was refused, and why nothing comes from the server. */
  bad: '',
  down: '',
  busy: false,
  /** What this game does not have. */
  none: new Set<string>(),
})

export const classes = computed(() => shop.classes?.map((c) => ({ name: c.name, cars: c.cars.filter((m) => !shop.none.has(m.id)) })).filter((c) => c.cars.length) ?? null)
export const owned = computed(() => shop.room?.cars.filter((c) => !shop.none.has(c.model)) ?? null)
export const classOf = (id: string): string => shop.classes?.find((c) => c.cars.some((m) => m.id === id))?.name ?? ''
/** Cash and bank together. */
export const purse = computed(() => (shop.room ? shop.room.money + shop.room.bank : null))
export const dear = (m: Model): boolean => purse.value !== null && m.price > purse.value

export const garageName = (g: Garage): string => (g.group ? `Base de ${g.group}` : g.name)
export const full = (g: Garage): boolean => g.has >= g.most

let opened = 0
export function open(l: Layer): void {
  // Enter must not press again what is now under it.
  ;(document.activeElement as HTMLElement | null)?.blur()
  shop.bad = ''
  shop.layers.push({ ...l, n: ++opened })
}
export function back(): void {
  shop.bad = ''
  shop.layers.pop()
}
export function show(tab: typeof shop.tab): void {
  shop.tab = tab
  void load()
}
export const guide = (at: [number, number]): void => say('ui.way', { at })

export async function load(): Promise<void> {
  try {
    // The catalogue shows as soon as it is there, what one has when it follows.
    const list = ask<Class[]>('car.list').then((l) => void (shop.classes = l))
    const room = ask<Showroom>('car.home').then((r) => void (shop.room = r))
    await Promise.all([list, room])
    shop.down = ''
  } catch (e) {
    shop.down = (e as Error).message
  }
}

/** The answer is all one has now. False when refused, `bad` says why. */
async function run(route: string, data: object): Promise<boolean> {
  if (shop.busy) return false
  shop.busy = true
  shop.bad = ''
  try {
    shop.room = await ask<Showroom>(route, data)
    return true
  } catch (e) {
    // A price or a garage may have changed.
    await load()
    shop.bad = (e as Error).message
    return false
  } finally {
    shop.busy = false
  }
}
export const giveUp = (c: Owned): Promise<boolean> => run('car.drop', { id: c.id })

export async function buy(car: Model, garage: Garage, card: boolean): Promise<boolean> {
  const had = new Set(shop.room?.cars.map((c) => c.id))
  if (await run('car.buy', { id: car.id, price: car.price, home: garage.home, card })) return true
  // An answer that got lost: it is there all the same, not to be paid twice.
  const got = !shop.down && !!shop.room?.cars.some((c) => c.model === car.id && !had.has(c.id))
  if (got) shop.bad = ''
  return got
}

// ---- the photos --------------------------------------------------------------------------------

const PACK = 48
const SOON_MS = 16
const key = (id: string, back: boolean): string => (back ? '-' : '+') + id
/** The address of each, null when there is none. */
const photos = reactive(new Map<string, string | null>())
const asked = new Set<string>()
const wanted = new Set<string>()
let sending: ReturnType<typeof setTimeout> | undefined

export const photo = (id: string, back: boolean): string | null => photos.get(key(id, back)) ?? null
export function want(id: string, back: boolean): void {
  const k = key(id, back)
  if (asked.has(k)) return
  wanted.add(k)
  sending ??= setTimeout(send, SOON_MS)
}
/** It left the screen before it was asked for. */
export const unwant = (id: string, back: boolean): unknown => wanted.delete(key(id, back))
export const lost = (id: string, back: boolean): unknown => photos.set(key(id, back), null)

function send(): void {
  sending = undefined
  for (const back of [false, true]) {
    const some = [...wanted].filter((k) => k.startsWith(key('', back))).slice(0, PACK)
    if (!some.length) continue
    some.forEach((k) => (wanted.delete(k), asked.add(k)))
    say('ui.photos', { ids: some.map((k) => k.slice(1)), back })
  }
  if (wanted.size) sending = setTimeout(send, SOON_MS)
}
/** Those that were not there are asked for again: they may have been taken since. */
export function askAgain(): void {
  for (const k of asked) {
    if (photos.get(k)) continue
    asked.delete(k)
    photos.delete(k)
  }
}

onPush((m) => {
  if (m.push === 'car.photo') photos.set(key(m.id as string, !!m.back), (m.url as string) || null)
  else if (m.push === 'car.none') (m.ids as string[]).forEach((id) => shop.none.add(id))
  else if (m.push === 'who') {
    Object.assign(shop, { room: null, layers: [] })
    // Before anybody opens the app.
    if (m.name) void load()
  }
})
