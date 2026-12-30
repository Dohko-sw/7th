<script lang="ts">
import { ask } from '../../host'

type Piece = { next: number; of: number; data: string }
const known = new Map<number, Promise<string>>()

/** Comes in pieces; kept until the page is closed. */
function photo(id: number, route: string): Promise<string> {
  let p = known.get(id)
  if (!p) {
    p = (async () => {
      const bytes: string[] = []
      for (let at = 0, of = 1; at < of; ) {
        const piece = await ask<Piece>(route, { id, at })
        if (piece.next <= at) break
        bytes.push(atob(piece.data))
        ;({ next: at, of } = piece)
      }
      return `data:image/jpeg;base64,${btoa(bytes.join(''))}`
    })()
    known.set(id, p)
    p.catch(() => known.delete(id))
  }
  return p
}
</script>

<script setup lang="ts">
import { ref, watch } from 'vue'
import { House } from 'lucide-vue-next'

const props = defineProps<{ id: number; has: boolean; route?: string }>()
const src = ref('')
watch(
  () => props.id,
  (id) => {
    src.value = ''
    if (props.has) void photo(id, props.route ?? 'crew.photo').then((s) => id === props.id && (src.value = s), () => {})
  },
  { immediate: true },
)
</script>

<template>
  <span class="photo"><img v-if="src" :src="src" alt="" /><House v-else :size="40" /></span>
</template>
