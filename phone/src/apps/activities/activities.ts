// What the screens of the activities share: the one in view, the one on top of it, what is asked.
import { computed, reactive } from 'vue'
import { timer } from '../../format'
import { askLobby, loadLobby, state, type Room } from '../../store'

export type Layer = { kind: 'make'; group: boolean } | { kind: 'room'; id: number }

export const act = reactive({
  tab: 'home' as 'home' | 'rooms',
  layer: null as Layer | null,
  /** What was refused, and why nothing comes from the server. */
  bad: '',
  down: '',
  busy: false,
  now: 0,
})

export const mine = computed(() => state.lobby?.mine ?? null)
/** Said instead of the rest while nothing can be played. */
export const noMaps = computed(() => {
  if (state.lobby?.maps.length !== 0) return ''
  return `Aucune map pour l'instant.${state.lobby.admin ? ' Crée la première : F6, puis Activités.' : ''}`
})
/** One is in one room at a time, and nothing is played without a map. */
export const free = computed(() => !!state.lobby && !mine.value && !noMaps.value && !act.busy)

export function open(layer: Layer | null): void {
  // Enter must not press again what is now under it.
  ;(document.activeElement as HTMLElement | null)?.blur()
  act.bad = ''
  act.layer = layer
}

export function show(tab: typeof act.tab): void {
  act.bad = ''
  act.tab = tab
}

export async function load(): Promise<void> {
  try {
    await loadLobby()
    act.down = ''
  } catch (e) {
    act.down = (e as Error).message
  }
}

export async function run(what: string, data: object = {}): Promise<boolean> {
  if (act.busy) return false
  act.busy = true
  act.bad = ''
  try {
    await askLobby(`act.${what}`, data)
    return true
  } catch (e) {
    act.bad = (e as Error).message
    return false
  } finally {
    act.busy = false
  }
}
/** The same, for what puts one in a room: it opens. */
export async function enter(what: string, data: object = {}): Promise<void> {
  if ((await run(what, data)) && mine.value) open({ kind: 'room', id: mine.value.id })
}

export const count = (n: number, one: string): string => `${n} ${one}${n > 1 ? 's' : ''}`
/** 90 s as 1 min 30. */
export const lasting = (s: number): string => `${Math.floor(s / 60)} min${s % 60 ? ` ${String(s % 60).padStart(2, '0')}` : ''}`
/** Players of a side at most. */
export const MOST = 6
/** Those who attack, then those who defend. */
const sides = (r: Room): [number, number] => (r.sides?.[0] ? r.sides : [r.size, r.size])
export const places = (r: Room): number => sides(r)[0] + sides(r)[1]
export const versus = (r: Room): string => sides(r).join(' contre ')
export const mapOf = (r: Room): string => r.map ?? 'Map au hasard'
export const full = (r: Room): boolean => r.players.length >= places(r)

/** Where a room is, in one sentence. */
export function told(r: Room): string {
  const left = Math.max(0, r.left - Math.max(0, act.now - state.lobbyAt))
  if (r.state === 'soon') return left ? `Début dans ${Math.ceil(left / 1000)} s` : 'Ça commence'
  if (r.state === 'plays') return left ? `En cours, encore ${timer(left)}` : 'En cours'
  const missing = places(r) - r.players.length
  if (missing > 0) return `Il manque ${count(missing, 'joueur')}`
  const late = r.players.filter((p) => !p.ready).length
  return late > 1 ? `${late} joueurs ne sont pas prêts` : late ? "1 joueur n'est pas prêt" : 'Tout le monde est prêt'
}
