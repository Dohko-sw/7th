// Where a home is, in words: the game says it from its place on the map.
import { reactive } from 'vue'
import { ask } from '../../host'

const words = reactive(new Map<number, string>())
const PACK = 40

export const place = (id: number): string => words.get(id) ?? ''
export async function places(homes: { id: number; at: [number, number] }[]): Promise<void> {
  const all = [...new Map(homes.map((h) => [h.id, h])).values()]
  for (let i = 0; i < all.length; i += PACK) {
    const some = all.slice(i, i + PACK)
    const said = await ask<string[]>('ui.places', { at: some.map((h) => h.at) }).catch(() => [])
    some.forEach((h, k) => said[k] && words.set(h.id, said[k]))
  }
}
