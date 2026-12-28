<script setup lang="ts">
// A door, a window or a passage as it looks from the front, in its own proportions.
import { computed } from 'vue'
import type { Style } from '@/messages'

const props = defineProps<{ shape: Style; on: boolean; named?: boolean }>()
const s = computed(() => {
  const { wide, high, sill } = props.shape
  return { x: -wide / 2, y: 220 - sill - high, w: wide, h: high }
})
const panes = computed(() => [[0, 0], [1, 0], [1, 1], [2, 2]][props.shape.style % 4])
</script>

<template>
  <button class="opening" :class="{ on, named }" :title="shape.name">
    <svg viewBox="-125 -6 250 232" fill="none" stroke="currentColor" stroke-width="6" stroke-linejoin="round">
      <path d="M-122 220H122" opacity=".45" />
      <rect v-bind="{ x: s.x, y: s.y, width: s.w, height: s.h }" :stroke-dasharray="shape.hole === 'arch' ? '14 12' : undefined" />
      <template v-if="shape.hole === 'window'">
        <path v-for="i in panes[0]" :key="`v${i}`" :d="`M${s.x + (s.w * i) / (panes[0] + 1)} ${s.y}v${s.h}`" />
        <path v-for="i in panes[1]" :key="`h${i}`" :d="`M${s.x} ${s.y + (s.h * i) / (panes[1] + 1)}h${s.w}`" />
      </template>
      <template v-else-if="shape.hole === 'door'">
        <path v-if="shape.style === 1" :d="`M${s.x + 18} ${s.y + 20}h${s.w - 36}v78h${36 - s.w}zM${s.x + 18} ${s.y + 122}h${s.w - 36}v68h${36 - s.w}z`" />
        <path v-if="shape.style === 2" :d="`M${s.x + 18} ${s.y + 20}h${s.w - 36}v115h${36 - s.w}z`" />
        <path v-if="shape.style === 3" :d="`M0 ${s.y}v${s.h}M-16 ${s.y + 105}v16M16 ${s.y + 105}v16`" />
        <path v-else :d="`M${s.x + s.w - (shape.style ? 9 : 18)} ${s.y + 105}v16`" />
      </template>
    </svg>
    <span v-if="named">{{ shape.name }}</span>
  </button>
</template>

<style scoped>
.opening {
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 0.25rem;
  padding: 0.375rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-size: 0.875rem;
  font-weight: 600;
  line-height: 1.2;
}
.opening:hover {
  background: var(--over);
}
.opening.on {
  background: var(--chosen);
}
svg {
  width: 100%;
  stroke-width: 7;
}
.named svg {
  width: 6.5rem;
}
</style>
