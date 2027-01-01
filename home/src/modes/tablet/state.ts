// What the tablet knows: asked of the server the way the phone asks, and again when the game says
// that something of the group changed.
import { computed, ref, shallowRef } from 'vue'
import { ask } from '@/host'
import type { Crew, Move, PerkNode, Right, Tablet } from '@/messages'
import { attempt } from '@/store'

export type Section = 'tree' | 'base' | 'group' | 'account'
export const section = ref<Section>('tree')
export const crew = shallowRef<Crew | null>(null)
export const tablet = shallowRef<Tablet | null>(null)
export const moves = shallowRef<Move[]>([])
export const busy = ref(false)
/** Times that go down do from when they were said. */
export const saidAt = ref(0)

export const asks = <T>(route: string, data: object = {}): Promise<T> => ask('tab', { route, data }) as Promise<T>
export const may = (right: Right): boolean => !!crew.value?.rights.includes(right)
/** One's own group's money; null: not for this player to see. */
export const money = computed(() => crew.value?.money ?? null)

let asked = 0
export async function load(): Promise<void> {
  const n = ++asked
  const [c, t] = await Promise.all([asks<Crew | null>('crew'), asks<Tablet>('tab.home')])
  if (n !== asked) return
  ;[crew.value, tablet.value, saidAt.value] = [c, t, Date.now()]
  if (!may('see')) moves.value = []
  else {
    const bank = await asks<{ moves: Move[] }>('crew.bank')
    if (n === asked) moves.value = bank.moves
  }
}

/** Does something of the group; what refuses it is shown. True once it is done. */
export async function run(route: string, data: object = {}): Promise<boolean> {
  if (busy.value) return false
  busy.value = true
  const done = await attempt(async () => {
    const said = await asks<unknown>(route, data)
    if (route === 'tab.unlock') [tablet.value, saidAt.value] = [said as Tablet, Date.now()]
    await load()
    return true
  })
  busy.value = false
  return !!done
}

/** What keeps the next step of a kind from being had; none: one can have it. */
export type Lack = 'full' | 'before' | 'tier' | 'money' | null
export const levelOf = (id: string): number => tablet.value?.tree.find((n) => n.id === id)?.level ?? 0
export const nameOf = (id: string): string => tablet.value?.tree.find((n) => n.id === id)?.name ?? ''
export function lacks(n: PerkNode): Lack {
  const step = n.steps[n.level]
  if (!step) return 'full'
  if (n.after && levelOf(n.after[0]) < n.after[1]) return 'before'
  if ((crew.value?.tier ?? 1) < step[1]) return 'tier'
  return money.value !== null && money.value < step[0] ? 'money' : null
}

type Piece = { next: number; of: number; data: string }
const photos = new Map<string, string>()
/** The picture of a base, as an address; it comes in pieces. */
export async function photo(id: number, rev: number): Promise<string> {
  const key = `${id}:${rev}`
  let kept = photos.get(key)
  if (!kept) {
    const bytes: string[] = []
    for (let at = 0, of = 1; at < of; ) {
      const piece = await asks<Piece>('crew.photo', { id, at })
      if (piece.next <= at) break
      bytes.push(atob(piece.data))
      ;({ next: at, of } = piece)
    }
    photos.set(key, (kept = `data:image/jpeg;base64,${btoa(bytes.join(''))}`))
  }
  return kept
}

const DAY = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })
export const when = (at: number): string => DAY.format(at * 1_000)
