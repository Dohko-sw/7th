<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ line: number[]; filled?: boolean }>()
const W = 300
const H = 100
const path = computed(() => {
  const low = Math.min(...props.line)
  const far = Math.max(...props.line) - low || 1
  return props.line.map((p, i) => `${i ? 'L' : 'M'}${((i / Math.max(1, props.line.length - 1)) * W).toFixed(1)} ${(H - 4 - ((p - low) / far) * (H - 8)).toFixed(1)}`).join('')
})
</script>

<template>
  <svg :viewBox="`0 0 ${W} ${H}`" preserveAspectRatio="none" aria-hidden="true">
    <path v-if="filled" :d="`${path}L${W} ${H}L0 ${H}Z`" fill="currentColor" fill-opacity="0.16" />
    <path :d="path" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
  </svg>
</template>
