// What the screens of the activities share: the one in view, the one on top of it, what is asked.
import { computed, reactive } from 'vue'
import { timer } from '../../format'
import { askLobby, loadLobby, state, type Kind, type Room } from '../../store'
import { KINDS, kindOf } from './kinds'

export type Layer = { kind: 'make'; group: boolean; what?: Kind } | { kind: 'room'; id: number }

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
/** The most teams of an activity there is a map for; 0: there is none. A race needs a track. */
export const teamsOf = (kind: Kind): number =>
  kind === 'race' ? Math.min(1, state.lobby?.tracks ?? 0) : Math.max(0, ...(state.lobby?.maps ?? []).flatMap((m) => m.plays.filter((p) => p[0] === kind).map((p) => p[1])))
export const playable = computed(() => KINDS.filter((k) => teamsOf(k.is)))
/** Said instead of the rest while nothing can be played. */
export const noMaps = computed(() => {
  if (!state.lobby || playable.value.length) return ''
  return `Aucune map ni circuit pour l'instant.${state.lobby.admin ? ' Crée le premier : F6, puis Activités.' : ''}`
})
/** One is in one room at a time. */
export const free = computed(() => !!state.lobby && !mine.value && !act.busy)
/** And none is made without a map. */
export const mayMake = computed(() => free.value && !noMaps.value)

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
export const sum = (all: number[]): number => all.reduce((n, x) => n + x, 0)
export const places = (r: Room): number => sum(r.sides)
/** 3 contre 3 contre 3, or 8 joueurs. */
export const versus = (sides: number[]): string => (sides.length > 1 ? sides.join(' contre ') : count(sides[0] ?? 0, 'joueur'))
/** One alone may race, against the clock. */
export const least = (r: Room): number => (r.kind === 'race' ? 1 : Math.max(2, r.sides.length))
export const nameOf = (r: Room): string => kindOf(r.kind).name
export const mapOf = (r: Room): string => (r.race ? (r.race.track ?? 'Circuit au hasard') : (r.map ?? 'Map au hasard'))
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
