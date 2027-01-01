<script setup lang="ts">
// A track from above, its start as a point.
import { computed } from 'vue'

const props = defineProps<{ shape: [number, number][] }>()
const SIDE = 44
const points = computed(() => {
  const [xs, ys] = [props.shape.map((p) => p[0]), props.shape.map((p) => -p[1])]
  const [x, y] = [Math.min(...xs), Math.min(...ys)]
  const [w, h] = [Math.max(...xs) - x, Math.max(...ys) - y]
  const k = (SIDE - 8) / Math.max(w, h, 1)
  return xs.map((v, i) => [(v - x - w / 2) * k + SIDE / 2, (ys[i] - y - h / 2) * k + SIDE / 2])
})
</script>

<template>
  <svg v-if="points.length" class="shape" :viewBox="`0 0 ${SIDE} ${SIDE}`" aria-hidden="true">
    <polyline :points="points.map((p) => p.join()).join(' ')" />
    <circle :cx="points[0][0]" :cy="points[0][1]" r="3.2" />
  </svg>
</template>
