<script setup lang="ts">
// A measure one slides. While it is held it follows the hand, not what comes back.
import { computed, ref } from 'vue'

const props = defineProps<{ label: string; value: number; min: number; max: number; step?: number; says: (v: number) => string }>()
const emit = defineEmits<{ set: [to: number, live: boolean] }>()
const held = ref<number | null>(null)
const now = computed(() => held.value ?? props.value)
const part = computed(() => Math.min(1, Math.max(0, (now.value - props.min) / (props.max - props.min))))
let asked = 0
function slide(e: Event): void {
  held.value = Number((e.target as HTMLInputElement).value)
  // Once a picture: a hand moves faster than walls are made.
  cancelAnimationFrame(asked)
  asked = requestAnimationFrame(() => held.value !== null && emit('set', held.value, true))
}
function drop(e: Event): void {
  cancelAnimationFrame(asked)
  held.value = null
  emit('set', Number((e.target as HTMLInputElement).value), false)
}
</script>

<template>
  <label class="slide">
    <span>{{ label }}</span>
    <output>{{ says(now) }}</output>
    <input type="range" :min="min" :max="max" :step="step ?? 1" :value="now" :style="{ '--part': part }" @input="slide" @change="drop" />
  </label>
</template>

<style scoped>
.slide {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 0.375rem;
}
span {
  color: var(--soft);
}
output {
  font-weight: 650;
}
input {
  grid-column: 1 / -1;
  height: 1.5rem;
  appearance: none;
  cursor: pointer;
}
input::-webkit-slider-runnable-track {
  height: 0.375rem;
  border-radius: 1rem;
  background: linear-gradient(90deg, #2b86ff, #7cc4ff) 0 / calc(0.625rem + var(--part) * (100% - 1.25rem)) 100% no-repeat, rgb(124 180 255 / 18%);
}
input::-webkit-slider-thumb {
  width: 1.25rem;
  height: 1.25rem;
  margin-top: -0.4375rem;
  appearance: none;
  border-radius: 50%;
  background: var(--paper);
}
</style>
