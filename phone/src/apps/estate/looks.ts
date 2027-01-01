// What the interiors sold in a building look like from above: each is asked once, until it changes.
import { reactive } from 'vue'
import { ask } from '../../host'
import type { KindAd } from './estate'

/** `rooms`: what they are, all storeys. `area`: in square metres. `walls`: from, to and how thick, in
 * centimetres, the north to +y. */
export type Look = { storeys: number; rooms: string[]; area: number; walls: [number, number, number, number, number][] }

const known = reactive(new Map<string, Look>())
const asked = new Set<string>()
const key = (k: KindAd): string => `${k.shell} ${k.rev}`
let last: Promise<unknown> = Promise.resolve()

export const look = (k: KindAd): Look | undefined => known.get(key(k))
/** One after the other: the server refuses many at once. */
export function looks(kinds: KindAd[]): void {
  for (const k of kinds) {
    const is = key(k)
    if (asked.has(is)) continue
    asked.add(is)
    last = last
      .then(() => ask<Look>('est.look', { shell: k.shell }))
      .then((l) => known.set(is, l))
      .catch(() => asked.delete(is))
  }
}

type Box = { x: number; y: number; wide: number; deep: number }
function box(l: Look): Box {
  const [xs, ys] = [l.walls.flatMap((w) => [w[0], w[2]]), l.walls.flatMap((w) => [w[1], w[3]])]
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
  return { x: (x0 + x1) / 2, y: (y0 + y1) / 2, wide: x1 - x0, deep: y1 - y0 }
}
/** How wide a picture `ratio` times as wide as high must be, in centimetres, for the largest of them. */
export function widest(kinds: KindAd[], ratio: number): number {
  const all = kinds.flatMap((k) => look(k) ?? []).filter((l) => l.walls.length).map(box)
  return Math.max(1, ...all.map((b) => Math.max(b.wide, b.deep * ratio))) + 50
}
/** The part of the plan that is seen, itself in the middle. */
export function frame(l: Look, wide: number, ratio: number): string {
  const b = l.walls.length ? box(l) : { x: 0, y: 0 }
  return `${b.x - wide / 2} ${-b.y - wide / ratio / 2} ${wide} ${wide / ratio}`
}
