<script setup lang="ts">
// The form of what is cut out, as a button that shows it.
import type { Cut } from '@/messages'

defineProps<{ cut: Cut; label: string; on: boolean; small?: boolean }>()
const LINES: Record<Cut, string> = {
  square: 'M8 10h48v28H8z',
  corners: 'M18 10h28l10 10v8L46 38H18L8 28v-8z',
  soft: 'M17 10h30a9 9 0 0 1 9 9v10a9 9 0 0 1-9 9H17a9 9 0 0 1-9-9V19a9 9 0 0 1 9-9z',
  round: 'M32 8a16 16 0 1 1 0 32 16 16 0 0 1 0-32z',
  bent: 'M8 8h22v16h26v16H8z',
}
</script>

<template>
  <button class="cut" :class="{ on, small }" role="radio" :aria-checked="on" :title="small ? label : undefined">
    <svg viewBox="0 0 64 48"><path :d="LINES[cut]" /></svg>
    <span v-if="!small">{{ label }}</span>
  </button>
</template>

<style scoped>
.cut {
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 0.375rem;
  padding: 0.625rem 0.25rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-weight: 600;
  line-height: 1.2;
}
.cut:hover {
  background: var(--over);
}
.cut.on {
  background: var(--chosen);
}
.small {
  width: 3.25rem;
  padding: 0.375rem;
}
svg {
  width: 100%;
  max-width: 5rem;
}
path {
  fill: rgb(124 196 255 / 18%);
  stroke: var(--sky);
  stroke-width: 2.5;
  stroke-linejoin: round;
}
.on path {
  fill: rgb(255 255 255 / 22%);
  stroke: var(--paper);
}
</style>
