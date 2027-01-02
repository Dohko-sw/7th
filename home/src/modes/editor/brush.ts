import { reactive } from 'vue'
import type { Cut, Face, Flight, Rgb } from '@/messages'
import { take } from '@/store'

export type Tab = 'furniture' | 'openings' | 'finishes' | 'ceiling' | 'rooms' | 'lights'
/** What the shelf shows, and what a finish chosen there is for. `chosen`: what is selected, not the
 * brush. */
export const brush = reactive({ tab: 'furniture' as Tab, of: 'wall' as Face, chosen: false })

/** The finish last taken for each surface: going from one to the other gives it back. */
const last = reactive({ wall: 2, floor: 18, ceiling: 1, leaf: 16, frame: 1 })
/** Which way each goes, in degrees to the left. */
export const way = reactive({ wall: 0, floor: 0, ceiling: 0, leaf: 0, frame: 0 })
export const surface = (of: Face): Exclude<Face, 'walls'> => (of === 'walls' ? 'wall' : of)
/** The pot in hand, for that surface; with this finish, or its last one. */
export function pot(of: Face, finish = last[surface(of)]): void {
  last[surface(of)] = finish
  ;[brush.of, brush.chosen] = [of, false]
  take({ kind: 'paint', on: of, finish, turn: way[surface(of)] })
}
/** The game took it up by itself: the pot's key, the eyedropper. */
export function potted(of: Face, finish: number, turn: number): void {
  ;[last[surface(of)], way[surface(of)]] = [finish, turn]
  ;[brush.tab, brush.of, brush.chosen] = ['finishes', of, false]
}

/** A part of the floor in the pot's finish, its picture turned as the pot's: drawn, not poured. */
export const zone = reactive({ cut: 'square' as Cut })
export function lay(to: { cut?: Cut; finish?: number } = {}): void {
  if (to.cut) zone.cut = to.cut
  if (to.finish !== undefined) last.floor = to.finish
  ;[brush.of, brush.chosen] = ['floor', false]
  take({ kind: 'hollow', layer: 'zone', cut: zone.cut, finish: last.floor, turn: way.floor })
}

/** What the next doors and windows are made of. */
export const coat = reactive({ leaf: 16, frame: 1 })
/** The stairs taken in hand next: those of last time. */
export const stairs = reactive({ flight: 'straight' as Flight, wide: 100, ladder: false })
/** What is being added over the last storey, until one says by what one goes up to it. */
export const raise = reactive({ what: null as 'storey' | 'mezzanine' | null })
/** What is cut out next, and how much higher the ceiling is there. */
export const cutting = reactive({ cut: 'square' as Cut, up: 20 })
export const CUTS: { is: Cut; label: string }[] = [
  { is: 'square', label: 'Rectangle' },
  { is: 'corners', label: 'Coins coupés' },
  { is: 'soft', label: 'Coins arrondis' },
  { is: 'round', label: 'Rond' },
  { is: 'bent', label: 'En angle' },
]
export const FLIGHT: { is: Flight; label: string }[] = [
  { is: 'straight', label: 'Droit' },
  { is: 'quarter', label: 'Quart tournant' },
  { is: 'half', label: 'Demi-tour' },
]

export const LIGHTS: { name: string; colour: Rgb }[] = [
  { name: 'Blanc chaud', colour: [255, 214, 170] },
  { name: 'Blanc neutre', colour: [255, 241, 224] },
  { name: 'Blanc froid', colour: [214, 229, 255] },
  { name: 'Bougie', colour: [255, 147, 60] },
  { name: 'Ambre', colour: [255, 183, 40] },
  { name: 'Rouge', colour: [255, 50, 40] },
  { name: 'Rose', colour: [255, 80, 170] },
  { name: 'Violet', colour: [160, 80, 255] },
  { name: 'Bleu', colour: [50, 100, 255] },
  { name: 'Cyan', colour: [40, 220, 255] },
  { name: 'Turquoise', colour: [40, 255, 190] },
  { name: 'Vert', colour: [90, 255, 80] },
]
export const rgb = (c: Rgb): string => `rgb(${c.join(' ')})`
export const hex = (c: Rgb): string => c.join()
