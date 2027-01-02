// The lines of the list of all that is placed: each home, and each garage a building sells.
import { reactive } from 'vue'
import { ask } from './host'
import { NO_SHELL, type Bay, type BaySold, type Place, type Room, type ShellCard } from './messages'
import { counted, money, plain } from './store'

export type Sort = 'all' | 'home' | 'base' | 'block' | 'garage'
export type State = 'all' | 'free' | 'lived' | 'rented'
export interface Row {
  key: string
  is: Place
  /** A garage for sale in the building `is`. */
  sold?: BaySold
  name: string
  /** What it is, in a word. */
  what: string
  sorts: Sort[]
  state: State
  inside: string
  /** What is parked there, and where it may be. */
  parking: string
  price: string
  rent: string
  who: string
  /** Whose photo it shows. */
  photo: number
  /** What is looked for, without accents. */
  text: string
}

const WHAT = { home: 'Logement', house: 'Maison de la ville', base: 'Base', block: 'Immeuble', unit: 'Appart', flat: 'Appart' } as const

/** What a garage is called where it is sold. */
export const bayName = (b: BaySold, all: Bay[]): string => b.name || all.find((x) => x.bay === b.bay)?.name || 'Garage'

export function rows(places: Place[], bays: Bay[]): Row[] {
  const by = new Map(places.map((p) => [p.id, p]))
  return places.flatMap((p) => {
    const over = p.of ? by.get(p.of) : undefined
    const sorts: Sort[] = [p.kind === 'base' || over?.kind === 'base' ? 'base' : p.kind === 'block' || p.kind === 'unit' ? 'block' : 'home']
    if (p.bay || (p.garage && !p.block && p.kind !== 'unit')) sorts.push('garage')
    const kinds = p.block?.kinds ?? []
    const row: Row = {
      key: String(p.id),
      is: p,
      name: p.name,
      what: p.kind === 'base' && p.tier > 1 ? `Base, palier ${p.tier}` : WHAT[p.kind],
      sorts,
      state: p.who ? (p.rented ? 'rented' : 'lived') : 'free',
      parking: [
        p.bay ? bays.find((b) => b.bay === p.bay)?.name : p.garage && 'Garage',
        p.cars > 0 && counted(p.cars, 'véhicule', 'véhicules'),
        p.spots > 0 && counted(p.spots, 'place dehors', 'places dehors'),
      ].filter(Boolean).join(', '),
      inside: p.block ? counted(kinds.length, 'intérieur à vendre', 'intérieurs à vendre') : p.inside || (p.shell === NO_SHELL ? 'Ses vraies pièces' : ''),
      price: p.block ? (kinds.length ? `Dès ${money(Math.min(...kinds.map((k) => k.price)))}` : '') : p.of || !p.sale ? '' : money(p.price),
      rent: p.rent && !p.of ? `${money(p.rent)} par jour` : '',
      who: p.block ? counted(p.homes, 'habitant', 'habitants') : (p.who ?? ''),
      photo: p.of || p.id,
      text: '',
    }
    const places = (b: BaySold): string => counted(bays.find((x) => x.bay === b.bay)?.places ?? 0, 'place', 'places')
    const sold = (p.block?.bays ?? []).map((b): Row => ({
      ...row,
      key: `${p.id}:${b.bay}`,
      sold: b,
      name: bayName(b, bays),
      what: `Garage, ${p.name}`,
      sorts: ['garage'],
      inside: places(b),
      parking: places(b),
      price: money(b.price),
      who: '',
    }))
    return [row, ...sold].map((r) => ({ ...r, text: plain(`${r.name} ${r.what} ${r.who}`) }))
  })
}

/** Interiors seen from above, by their number and when they last changed; those below 0 are garages. */
const rooms = reactive(new Map<string, Room | null>())
const of = (id: number, shells: ShellCard[]): string => `${id}:${shells.find((s) => s.id === id)?.rev ?? 0}`
/** undefined: not asked for yet, null: on its way, or it did not come. */
export const room = (id: number, shells: ShellCard[]): Room | null | undefined => rooms.get(of(id, shells))
export function wantRoom(id: number, shells: ShellCard[]): void {
  const key = of(id, shells)
  if (id === NO_SHELL || rooms.has(key)) return
  rooms.set(key, null)
  ask('place.room', { id }).then(
    (r) => rooms.set(key, r),
    // Asked for again the next time it is looked at.
    () => setTimeout(() => rooms.delete(key), 3_000),
  )
}
