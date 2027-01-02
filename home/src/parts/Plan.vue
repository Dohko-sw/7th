<script setup lang="ts">
// An interior seen from above, the north up, as large as the place it has.
import { computed } from 'vue'

const props = defineProps<{ walls?: [number, number, number, number, number][] }>()
const box = computed(() => {
  const all = props.walls ?? []
  if (!all.length) return '0 0 300 200'
  const xs = all.flatMap((w) => [w[0], w[2]]), ys = all.flatMap((w) => [-w[1], -w[3]])
  const [x, y] = [Math.min(...xs) - 40, Math.min(...ys) - 40]
  return `${x} ${y} ${Math.max(...xs) + 40 - x} ${Math.max(...ys) + 40 - y}`
})
</script>

<template>
  <svg :viewBox="box" aria-hidden="true">
    <line v-for="(w, i) in walls" :key="i" :x1="w[0]" :y1="-w[1]" :x2="w[2]" :y2="-w[3]" :stroke-width="Math.max(w[4] * 1.4, 18)" />
  </svg>
</template>

<style scoped>
line {
  stroke: var(--sky);
  stroke-linecap: square;
}
</style>
