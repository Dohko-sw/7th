<script setup lang="ts">
// Stairs from above, as they climb: the steps, and the way up.
import type { Flight } from '@/messages'

defineProps<{ flight: Flight | 'ladder'; label: string; on: boolean }>()
const steps = (n: number, d: (i: number) => string): string => Array.from({ length: n }, (_, i) => d(i)).join('')
const SHAPE: Record<Flight | 'ladder', { out: string; steps: string; way: string }> = {
  straight: { out: 'M36 6h28v88h-28z', steps: steps(7, (i) => `M36 ${17 + i * 11}h28`), way: 'M50 88V20m-8 9 8-10 8 10' },
  quarter: {
    out: 'M60 94V38H12V10h76v84z',
    steps: steps(5, (i) => `M60 ${38 + i * 11}h28`) + steps(4, (i) => `M${60 - i * 12} 10v28`),
    way: 'M74 88V24H22m9-8-10 8 10 8',
  },
  half: {
    out: 'M18 90V8h64v82H50V34v56z',
    steps: steps(5, (i) => `M50 ${34 + i * 11}h32M18 ${34 + i * 11}h32`),
    way: 'M66 86V21H34v58m-8-9 8 10 8-10',
  },
  // From before: nothing of it is seen from above.
  ladder: { out: 'M34 94V6M66 94V6', steps: steps(6, (i) => `M34 ${18 + i * 13}h32`), way: 'M50 88V20m-8 9 8-10 8 10' },
}
</script>

<template>
  <button class="flight" :class="{ on }" role="radio" :aria-checked="on">
    <svg viewBox="0 0 100 100" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round">
      <path :d="SHAPE[flight].steps" class="steps" />
      <path :d="SHAPE[flight].out" />
      <path :d="SHAPE[flight].way" class="way" />
    </svg>
    <span>{{ label }}</span>
  </button>
</template>

<style scoped>
.flight {
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 0.375rem;
  padding: 0.625rem 0.25rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-size: 0.875rem;
  font-weight: 600;
  line-height: 1.2;
}
.flight:hover {
  background: var(--over);
}
.flight.on {
  background: var(--chosen);
}
svg {
  width: 4rem;
  height: 4rem;
  stroke-width: 3;
}
.steps {
  opacity: 0.45;
}
.way {
  stroke: var(--sky);
  stroke-width: 5;
}
.on .way {
  stroke: var(--paper);
}
</style>
