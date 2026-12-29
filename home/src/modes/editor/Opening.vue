<script setup lang="ts">
// A door, a window or a passage as it looks from the front, in its own proportions and in the
// finishes it has. The styles are those `shape.rs` draws.
import { computed, useId } from 'vue'
import type { Style } from '@/messages'
import { stock } from '@/store'

const props = defineProps<{ shape: Style; on: boolean; named?: boolean; leaf: number; frame: number }>()
type Box = { x: number; y: number; width: number; height: number }
const id = useId()
const picture = (n: number): string => stock.value.finishes[n]?.picture ?? ''
const box = (x: number, y: number, width: number, height: number): Box => ({ x, y, width, height })
/** The hole; the floor is at 220. */
const hole = computed(() => box(-props.shape.wide / 2, 220 - props.shape.sill - props.shape.high, props.shape.wide, props.shape.high))
const field = computed(() => {
  const half = props.shape.hole === 'door' ? Math.max(66, props.shape.wide / 2 + 14) : 128
  return `${-half} -8 ${half * 2} 236`
})
const twice = computed(() => props.shape.hole === 'door' && [3, 7].includes(props.shape.style))
/** Each leaf, and what is on it: raised or sunk panels, panes, and lines. */
const leaves = computed(() => {
  const h = hole.value
  const wide = twice.value ? h.width / 2 : h.width
  return (twice.value ? [0, 1] : [0]).map((n) => {
    const at = box(h.x + wide * n, h.y, wide, h.height)
    const part = (a: number, b: number, c: number, d: number): Box => box(at.x + wide * a, at.y + at.height * c, wide * (b - a), at.height * (d - c))
    const [panels, panes, lines]: [Box[], Box[], string[]] = [[], [], []]
    const across = (y: number, a = 0, b = 1): void => void lines.push(`M${at.x + wide * a} ${at.y + at.height * y}h${wide * (b - a)}`)
    const up = (x: number, c = 0, d = 1): void => void lines.push(`M${at.x + wide * x} ${at.y + at.height * c}v${at.height * (d - c)}`)
    switch (props.shape.style) {
      case 1:
        panels.push(part(0.14, 0.86, 0.06, 0.48), part(0.14, 0.86, 0.58, 0.93))
        break
      case 2:
        panes.push(part(0.13, 0.87, 0.06, 0.68))
        break
      case 4:
        for (const y of [0.2, 0.4, 0.6, 0.8]) across(y)
        break
      case 5:
        for (const [a, b] of [[0.12, 0.46], [0.54, 0.88]]) panels.push(part(a, b, 0.05, 0.18), part(a, b, 0.24, 0.55), part(a, b, 0.62, 0.94))
        break
      case 6:
      case 7:
        panes.push(part(0.07, 0.93, 0.03, 0.79))
        up(0.5, 0.03, 0.79)
        for (const y of [0.22, 0.41, 0.6]) across(y, 0.07, 0.93)
        break
      case 8:
        for (let i = 1; i < 6; i++) up(i / 6)
        for (const y of [0.06, 0.45, 0.85]) panels.push(part(0, 1, y, y + 0.08))
        break
      case 9:
        panes.push(part(0.26, 0.4, 0.1, 0.88))
        break
    }
    const hand = twice.value && n === 1 ? at.x + 7 : at.x + wide - 19
    return { at, panels, panes, lines, hand: box(hand, at.y + at.height - 105, 12, 4) }
  })
})
const bars = computed(() => [[0, 0], [1, 0], [1, 1], [2, 2]][props.shape.style % 4])
</script>

<template>
  <button class="opening" :class="{ on, named }" :title="shape.name">
    <svg :viewBox="field" fill="none">
      <defs>
        <pattern :id="`${id}l`" patternUnits="userSpaceOnUse" width="110" height="110"><image :href="picture(leaf)" width="110" height="110" /></pattern>
        <pattern :id="`${id}f`" patternUnits="userSpaceOnUse" width="110" height="110"><image :href="picture(frame)" width="110" height="110" /></pattern>
        <linearGradient :id="`${id}g`" x2=".6" y2="1"><stop stop-color="#cfe8ff" /><stop offset=".45" stop-color="#7fb2e6" /><stop offset="1" stop-color="#33527f" /></linearGradient>
      </defs>
      <template v-if="shape.hole === 'arch'">
        <rect v-bind="hole" fill="rgb(4 6 11 / 45%)" />
        <path :d="`M${hole.x} 220V${hole.y}h${hole.width}V220`" stroke="currentColor" stroke-width="5" stroke-dasharray="13 9" />
      </template>
      <template v-else>
        <rect :x="hole.x - 7" :y="hole.y - 7" :width="hole.width + 14" :height="hole.height + (shape.hole === 'door' ? 7 : 14)" :fill="`url(#${id}f)`" />
        <rect v-bind="hole" class="edge" />
        <template v-if="shape.hole === 'window'">
          <rect v-bind="hole" :fill="`url(#${id}g)`" />
          <g :stroke="`url(#${id}f)`" stroke-width="6">
            <rect v-for="i in bars[0]" :key="`v${i}`" :x="hole.x + (hole.width * i) / (bars[0] + 1) - 2.5" :y="hole.y" width="5" :height="hole.height" :fill="`url(#${id}f)`" stroke="none" />
            <rect v-for="i in bars[1]" :key="`h${i}`" :x="hole.x" :y="hole.y + (hole.height * i) / (bars[1] + 1) - 2.5" :width="hole.width" height="5" :fill="`url(#${id}f)`" stroke="none" />
          </g>
          <path :d="`M${hole.x + hole.width * 0.12} ${hole.y + hole.height * 0.5}l${hole.height * 0.3} ${-hole.height * 0.4}`" stroke="#fff" stroke-opacity=".45" stroke-width="4" />
        </template>
        <g v-for="(l, n) in leaves" v-else :key="n">
          <rect v-bind="l.at" :fill="`url(#${id}l)`" />
          <template v-for="(q, i) in l.panels" :key="`p${i}`">
            <rect v-bind="q" class="raised" />
            <path :d="`M${q.x} ${q.y + q.height}V${q.y}h${q.width}`" class="light" />
          </template>
          <rect v-for="(q, i) in l.panes" :key="`g${i}`" v-bind="q" :fill="`url(#${id}g)`" class="edge" />
          <path v-for="(d, i) in l.lines" :key="`d${i}`" :d="d" :class="l.panes.length ? 'bar' : 'groove'" :stroke="l.panes.length ? `url(#${id}l)` : undefined" />
          <rect v-bind="l.at" class="edge" />
          <rect v-bind="l.hand" rx="2" class="hand" />
        </g>
      </template>
      <path :d="`M${field.split(' ')[0]} 222h300`" stroke="currentColor" stroke-width="4" opacity=".4" />
    </svg>
    <span v-if="named">{{ shape.name }}</span>
  </button>
</template>

<style scoped>
.opening {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.375rem;
  min-width: 0;
  padding: 0.5rem 0.25rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-size: 0.8125rem;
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
  min-height: 0;
}
.named svg {
  flex: 1;
}
.named span {
  display: grid;
  align-items: center;
  min-height: 2rem;
  text-align: center;
}
.edge {
  stroke: rgb(0 0 0 / 45%);
  stroke-width: 2;
}
.raised {
  fill: rgb(255 255 255 / 7%);
  stroke: rgb(0 0 0 / 45%);
  stroke-width: 3;
}
.light {
  stroke: rgb(255 255 255 / 40%);
  stroke-width: 1.5;
}
.groove {
  stroke: rgb(0 0 0 / 45%);
  stroke-width: 2.5;
}
/* Straight lines have no width to be patterned over: they are told their colour. */
.bar {
  stroke: rgb(20 22 28 / 85%);
  stroke-width: 4;
}
.hand {
  fill: #dfe5ec;
  stroke: rgb(0 0 0 / 55%);
}
</style>
