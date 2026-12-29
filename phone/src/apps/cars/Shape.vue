<script setup lang="ts">
import { computed } from 'vue'

// What stands for a vehicle without a photo, drawn from the side.
const props = defineProps<{ of: string }>()
type Drawing = { lines: string; wheels: [number, number][]; r: number }
const SHAPES: Record<string, Drawing> = {
  car: {
    lines:
      'M35 66H24c-4 0-6-2-6-6l1-7c1-4 4-6 8-7l19-4c10-8 20-12 34-12h8c13 0 23 5 32 13l13 3c6 1 9 4 10 9l1 6c0 3-2 5-5 5h-9M59 66h42M54 43c7-5 14-7 23-7h2v8H55zM85 36h3c8 0 15 3 21 8H85zM19 53h7M137 53h6',
    wheels: [[47, 66], [113, 66]],
    r: 11,
  },
  low: {
    lines:
      'M34 67H21c-3 0-5-2-5-5l1-5c1-3 3-5 6-6l28-7c10-7 21-11 34-11 14 0 26 4 38 11l17 3c4 1 6 3 6 7v8c0 3-2 5-5 5h-6M60 67h48M60 45c8-5 16-7 25-7h4v9H62zM96 38c8 1 14 4 20 8l-20 1zM120 44l12-6h15M18 57h9M138 55h7',
    wheels: [[47, 66], [121, 66]],
    r: 12,
  },
  pickup: {
    lines:
      'M35 67H22c-3 0-5-2-5-5V46c0-2 1-3 3-3h48V30c0-2 1-3 3-3h22c4 0 7 1 9 4l9 13 21 4c6 1 9 4 9 9v7c0 2-1 3-3 3h-8M62 67h40M68 43h42M76 34h15c2 0 3 0 4 2l5 7H76zM17 53h6M135 54h6M74 50h5',
    wheels: [[48, 67], [116, 67]],
    r: 13,
  },
  van: {
    lines:
      'M32 69H22c-3 0-5-2-5-5V29c0-4 3-7 7-7h77c5 0 8 2 11 6l13 18 11 4c5 2 8 5 8 10v6c0 2-1 3-3 3h-9M56 69h52M95 30h6c3 0 5 1 7 4l9 13H95zM84 22v47M17 56h5M137 57h6M76 48h4',
    wheels: [[44, 69], [120, 69]],
    r: 11,
  },
  bike: {
    lines: 'M43 64l20-20h28l20 20M63 44l10 20h19l-1-20M56 41c-4-4-10-5-17-4M91 44l8-14M94 26l10 4M63 44c5-8 20-9 28 0M73 64H43M99 30l12 34',
    wheels: [[43, 64], [111, 64]],
    r: 16,
  },
  buggy: {
    lines: 'M32 58H20l3-12 30-3 16-20h28l16 21 21 5 4 9h-10M62 60h38M53 43l14 17M69 23l4 21h40M97 23l-4 21M73 44l-6 16M93 44l7 16M23 46l-2-9h12',
    wheels: [[47, 63], [115, 63]],
    r: 15,
  },
}
const it = computed(() => {
  const name = props.of.toLowerCase()
  if (/moto|vélo/.test(name)) return SHAPES.bike
  if (/van/.test(name)) return SHAPES.van
  if (/tout-terrain/.test(name)) return SHAPES.buggy
  if (/suv|pick/.test(name)) return SHAPES.pickup
  return /sportive|super/.test(name) ? SHAPES.low : SHAPES.car
})
</script>

<template>
  <svg viewBox="0 0 160 100" aria-hidden="true">
    <path class="ground" d="M10 82h140" />
    <path :d="it.lines" />
    <template v-for="[x, y] in it.wheels" :key="x"><circle :cx="x" :cy="y" :r="it.r" /><circle :cx="x" :cy="y" :r="it.r / 2.6" /></template>
  </svg>
</template>
