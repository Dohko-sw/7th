import { computed, reactive, ref, shallowReactive, shallowRef } from 'vue'
import { onPush, say } from './host'
import type { Admin, Arena, ArenaView, BlockSays, Card, Do, DropsView, Fridge, Garage, HomeForm, LootView, Mode, Party, Set, ShellCard, SiteDo, SiteView, Stash, Stock, Style, Thing, ThingSays, ThingsView, Places, Tool, Track, TrackView, View } from './messages'

export const mode = ref<Mode>('none')
export const stock = shallowRef<Stock>({ categories: [], objects: [], openings: [], finishes: [], uses: [], looks: [], ready: [] })
export const view = shallowRef<View | null>(null)
export const name = ref('')
/** What a storage point takes in the interior being drawn, in words. */
export const stores = ref('')
export const shells = ref<ShellCard[]>([])
export const home = ref<HomeForm | null>(null)
export const card = ref<Card | null>(null)
export const block = ref<BlockSays | null>(null)
export const admins = ref<Admin[]>([])
export const me = ref('')
/** All that is placed on the map; null: not known yet. */
export const places = shallowRef<Places>({ places: null, old: false, bays: [], tiers: [], stores: [] })
export const site = shallowRef<SiteView | null>(null)
/** The maps of the activities; null: they did not come yet. And the one being drawn. */
export const arenas = ref<Arena[] | null>(null)
export const arena = ref<Arena | null>(null)
export const drawn = shallowRef<ArenaView | null>(null)
/** The tracks of the races, the same. */
export const tracks = ref<Track[] | null>(null)
export const track = ref<Track | null>(null)
export const traced = shallowRef<TrackView | null>(null)
/** The drop points of the deliveries, the nearest first. */
export const drops = shallowRef<{ view: DropsView; saved: boolean } | null>(null)
/** As the path of an SVG, the north up. */
export const coast = ref('')
/** What can lie around Jason and Lucia, and what does. */
export const objects = shallowRef<ThingSays[]>([])
export const things = shallowRef<ThingsView | null>(null)
export const garage = ref<Garage | null>(null)
export const fridge = shallowRef<Fridge | null>(null)
export const stash = shallowRef<Stash | null>(null)
/** Of the storage or the boot that is open. */
export const loot = shallowRef<LootView | null>(null)
/** The player's group, for the tablet; and how often something of it changed. */
export const party = shallowRef<Party | null>(null)
export const stirs = ref(0)
/** By home; the form's own too. */
export const photos = reactive(new Map<number, string>())
/** While the game takes a photo nothing of the page is on it. */
export const filming = ref(false)

/** The objects' photos, by model; null: the game does not have it. */
export const pictures = shallowReactive(new Map<string, string | null>())
/** The game at photographing the objects: how many it has, of how many. `of` 0: it cannot. */
export const studio = ref({ on: false, done: 0, of: 0 })
const asked = new Set<string>()
let asking: string[] = []
/** Asks for these photos, once each; many asked for at the same time go together. */
export function picture(keys: string[]): void {
  for (const k of keys) {
    if (asked.has(k)) continue
    asked.add(k)
    if (asking.push(k) === 1) {
      setTimeout(() => {
        say('pictures', { keys: asking })
        asking = []
      }, 60)
    }
  }
}

export interface Question {
  title: string
  text: string
  /** The first is what one most likely wants. */
  ways: { label: string; bad?: boolean; go: () => unknown }[]
}
export const question = ref<Question | null>(null)

export const told = ref<{ n: number; text: string; good: boolean } | null>(null)
let tolds = 0
export function tell(text: string, good = false): void {
  const n = ++tolds
  told.value = { n, text, good }
  setTimeout(() => told.value?.n === n && (told.value = null), 5_000)
}

/** Does something that is answered; what refuses it is shown. */
export async function attempt<T>(what: () => Promise<T>): Promise<T | undefined> {
  try {
    return await what()
  } catch (e) {
    tell((e as Error).message)
  }
}

export const act = (d: Do): void => say('do', d)
export const lay = (d: SiteDo): void => say('site.do', d)
export const take = (tool: Tool): void => act({ do: 'tool', tool })
export const set = (s: Set, live = false): void => act({ do: 'set', set: s, live })

/** In a list: what Escape goes back to, before it closes it. */
export const back = shallowRef<(() => void) | null>(null)
let leave: () => void = () => {}
/** What the editor does when the player wants out. */
export const onLeave = (f: () => void): void => void (leave = f)

onPush((p) => {
  switch (p.push) {
    case 'mode':
      if (mode.value !== p.mode) question.value = back.value = null
      mode.value = p.mode
      break
    case 'stock':
      stock.value = p
      break
    case 'editor':
      // A name being written is not put back to what it was.
      if (p.name !== kept) name.value = kept = p.name
      view.value = p.view
      stores.value = p.stores ?? ''
      break
    case 'party':
      party.value = p.party
      break
    case 'stirs':
      stirs.value++
      break
    case 'pictures':
      for (const { key, picture } of p.pictures) pictures.set(key, picture)
      break
    case 'studio':
      studio.value = { on: p.on, done: p.done, of: p.of }
      break
    case 'leaving':
      if (question.value) question.value = null
      else if (['editor', 'site', 'arena', 'track', 'drops', 'things'].includes(mode.value)) leave()
      else if (back.value) back.value()
      else say('ui.close', {})
      break
    case 'blur':
      ;(document.activeElement as HTMLElement | null)?.blur()
      break
    case 'shells':
      shells.value = p.shells
      break
    case 'home':
      home.value = p.home
      break
    case 'photo':
      filming.value = false
      if (p.photo) photos.set(p.home, p.photo)
      else tell("La photo n'a pas pu être prise.")
      break
    case 'card':
      card.value = p.card
      break
    case 'block':
      block.value = p.block
      break
    case 'admins':
      admins.value = p.admins
      me.value = p.me
      break
    case 'places':
      places.value = p
      break
    case 'site':
      site.value = p.view
      break
    case 'arenas':
      arenas.value = p.arenas
      break
    case 'arena':
      arena.value = p.arena
      break
    case 'drawn':
      drawn.value = p.view
      break
    case 'tracks':
      tracks.value = p.tracks
      break
    case 'track':
      track.value = p.track
      break
    case 'traced':
      traced.value = p.view
      break
    case 'placed':
      drops.value = p
      break
    case 'chart':
      coast.value = p.coast.map(([ax, ay, bx, by]) => `M${ax} ${-ay}L${bx} ${-by}`).join('')
      break
    case 'objects':
      objects.value = p.objects
      break
    case 'things':
      things.value = p.view
      break
    case 'garage':
      garage.value = p.garage
      break
    case 'stash':
      stash.value = p.stash
      break
    case 'fridge':
      fridge.value = p.fridge
      break
    case 'loot':
      loot.value = p.loot
      break
    case 'told':
      tell(p.text, p.good)
  }
})
let kept = ''
export const setKept = (n: string): void => void (name.value = kept = n)

// Favourites and what was used last, by model.
function list(key: string) {
  let first: string[] = []
  try {
    first = JSON.parse(localStorage.getItem(key) ?? '[]')
  } catch {
    // Not ours, or no storage: it starts empty.
  }
  const all = ref<string[]>(first)
  return {
    all,
    put(models: string[]) {
      all.value = models
      try {
        localStorage.setItem(key, JSON.stringify(models))
      } catch {
        // Kept until the page goes.
      }
    },
  }
}
const loved = list('favourites')
const used = list('recent')
export const favourites = loved.all
export const recent = used.all
export function favour(key: string): void {
  loved.put(loved.all.value.includes(key) ? loved.all.value.filter((k) => k !== key) : [key, ...loved.all.value])
}
export function furnish(t: Thing): void {
  used.put([t.key, ...used.all.value.filter((k) => k !== t.key)].slice(0, 40))
  take({ kind: 'item', model: t.key })
}
export const open = (s: Style, coat: { leaf: number; frame: number }): void => {
  const { hole, style, wide, high, sill } = s
  take({ kind: 'opening', hole, style, wide, high, sill, ...(hole === 'arch' ? {} : hole === 'door' ? coat : { frame: coat.frame }) })
}

export const byKey = computed(() => new Map(stock.value.objects.map((o) => [o.key, o])))

export const plain = (s: string): string => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/œ/g, 'oe')
const words = computed(() => {
  const titles = new Map(stock.value.categories.map((c) => [c.id, c.title]))
  return stock.value.objects.map((o) => ` ${plain(o.name)} ${plain(titles.get(o.category) ?? '')}`)
})
/** Those whose name, or category, has a word that begins with each of the words. */
export function search(text: string): Thing[] {
  const asked = plain(text).split(/\s+/).filter(Boolean)
  return stock.value.objects.filter((_, i) => asked.every((w) => words.value[i].includes(` ${w}`)))
}

/** What the player was told and need not be told again. */
export function known(key: string) {
  const is = ref(false)
  try {
    is.value = localStorage.getItem(key) === '1'
  } catch {
    // No storage: told again next time.
  }
  return {
    is,
    learn(): void {
      is.value = true
      try {
        localStorage.setItem(key, '1')
      } catch {
        // Told again next time.
      }
    },
  }
}
export const controls = known('controls')
export const offered = known('photos-offered')

const MONEY = new Intl.NumberFormat('fr-FR')
export const kilos = (n: number): string => `${MONEY.format(n)} kg`
export const money = (n: number): string => `${MONEY.format(n)} $`
/** By thousands, as it is read. */
export function spaced(text: string): string {
  return text.replace(/\D/g, '').replace(/^0+(?=\d)/, '').replace(/\B(?=(\d{3})+$)/g, ' ')
}
export const counted = (n: number, one: string, more: string): string => `${n} ${n > 1 ? more : one}`
/** Whole ones, one at least. */
export const minutes = (seconds: number): number => Math.max(1, Math.round(seconds / 60))
export const metres = (cm: number): string => `${(cm / 100).toFixed(2).replace('.', ',')} m`
/** Of a way, from metres. */
export const distance = (m: number): string => (m < 1_000 ? `${m} m` : `${(m / 1_000).toFixed(1).replace('.', ',')} km`)
export const surface = (m2: number): string => `${m2.toFixed(1).replace('.', ',')} m²`
