// What the races add to the rooms: the tracks, the categories and the vehicle one comes with. Their
// rules are crates/seventh-house/src/race.rs's.
import { ref } from 'vue'
import { ask } from '../../../host'
import { act } from '../activities'

export type Class = 'open' | 'sedans' | 'suvs' | 'sports' | 'supers' | 'muscle' | 'classics' | 'offroad' | 'bikes' | 'cycles' | 'vans'
/** What the host picks; `track` null: one by chance. */
export type Setup = { track: number | null; class: Class; laps: number; rent: boolean; own: boolean; solid: boolean }
export type Time = { name: string; ms: number; car: string }
export type Track = { id: number; name: string; long: number; gates: number; closed: boolean; laps: number; prize: number; shape: [number, number][]; best: Time[]; mine: number | null }
export type Pick = { with: 'lent' } | { with: 'rent'; model: string; card: boolean } | { with: 'own'; id: number }
export type Own = { id: number; model: string; name: string; class: Class }
export type Paddock = { money: number; bank: number; tracks: Track[]; cars: Own[]; pick: Pick; pick_name: string | null; pick_class: Class | null }
export type Category = { class: Class; name: string; cars: { model: string; name: string; price: number }[] }

export const paddock = ref<Paddock | null>(null)
/** Always the same: asked once. */
export const categories = ref<Category[]>([])

export async function loadPaddock(): Promise<void> {
  try {
    if (!categories.value.length) categories.value = await ask<Category[]>('act.race.list')
    paddock.value = await ask<Paddock>('act.race.home')
  } catch (e) {
    act.bad = (e as Error).message
  }
}

/** The vehicle one comes with from now on. */
export async function come(pick: Pick): Promise<boolean> {
  act.bad = ''
  try {
    paddock.value = await ask<Paddock>('act.race.car', pick)
    return true
  } catch (e) {
    act.bad = (e as Error).message
    return false
  }
}

export const holds = (room: Class, car: Class | null): boolean => !!car && (room === 'open' || room === car)

/** What one would race in a room like this; null: a vehicle is lent. */
export function drives(s: { class: Class; rent: boolean; own: boolean }): string | null {
  const p = paddock.value
  if (!p || p.pick.with === 'lent' || !holds(s.class, p.pick_class)) return null
  return (p.pick.with === 'rent' ? s.rent : s.own) ? p.pick_name : null
}

export const far = (m: number): string => (m < 1_000 ? `${m} m` : `${(m / 1_000).toFixed(1).replace('.', ',')} km`)
export const laps = (n: number): string => `${n} tour${n > 1 ? 's' : ''}`
/** 1:02.048 */
export const lapTime = (ms: number): string => `${Math.floor(ms / 60_000)}:${String(Math.floor(ms / 1_000) % 60).padStart(2, '0')}.${String(ms % 1_000).padStart(3, '0')}`
