<script setup lang="ts">
// The ceiling: looked at from under it, cut at another height, and finished.
import { computed } from 'vue'
import type { View } from '@/messages'
import Slide from '@/parts/Slide.vue'
import Switch from '@/parts/Switch.vue'
import { act, metres, stock, take } from '@/store'
import CutDrawing from './CutDrawing.vue'
import { CUTS, cutting, pot } from './brush'

const props = defineProps<{ view: View }>()
const tool = computed(() => props.view.tool)
const drawn = computed(() => (tool.value.kind === 'hollow' && tool.value.layer === 'ceiling' ? tool.value : null))
/** Under another storey there is only its slab to go up into. */
const most = computed(() => (props.view.storey + 1 < props.view.storeys ? 20 : 200))
const least = computed(() => Math.max(-150, Math.min(0, 200 - props.view.height)))
function draw(to: { cut?: (typeof cutting)['cut']; up?: number }): void {
  Object.assign(cutting, to)
  take({ kind: 'hollow', layer: 'ceiling', cut: cutting.cut, up: Math.min(most.value, Math.max(least.value, cutting.up)) })
}
const finishes = computed(() => stock.value.finishes.map((f, id) => ({ ...f, id })).filter((f) => f.ceiling))
const says = (v: number): string => (v === 0 ? 'Au même niveau' : `${metres(Math.abs(v))} plus ${v > 0 ? 'haut' : 'bas'}`)
</script>

<template>
  <div class="goods">
    <div class="lead">
      <Switch label="Voir le plafond" :on="view.under" @set="(on) => act({ do: 'under', on })" />
      <p class="soft">{{ drawn ? "Trace la forme au plafond, d'un coin à l'autre." : 'Choisis une forme à découper, ou un revêtement à poser.' }}</p>
    </div>
    <div class="parts">
      <section class="cuts">
        <div class="forms" role="radiogroup">
          <CutDrawing v-for="c in CUTS" :key="c.is" :cut="c.is" :label="c.label" :on="drawn?.cut === c.is" @click="draw({ cut: c.is })" />
        </div>
        <Slide label="Hauteur de la découpe" :value="Math.min(most, Math.max(least, cutting.up))" :min="least" :max="most" :step="5" :says="says" @set="(up, live) => (live ? (cutting.up = up) : draw({ up }))" />
      </section>
      <ul class="finishes">
        <li v-for="f in finishes" :key="f.id">
          <button :class="{ on: tool.kind === 'paint' && tool.on === 'ceiling' && tool.finish === f.id }" :title="f.name" @click="pot('ceiling', f.id)"><img :src="f.picture" :alt="f.name" /></button>
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.goods {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}
.lead {
  display: flex;
  align-items: center;
  gap: 1.5rem;
  min-height: 2.75rem;
}
.parts {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 1.5rem;
}
.cuts {
  flex: none;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 0.75rem;
  width: min(38rem, 55%);
}
.forms {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 0.5rem;
}
.finishes {
  flex: 1;
  min-width: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(3.75rem, 1fr));
  align-content: start;
  gap: 0.375rem;
  overflow-y: auto;
  padding-right: 0.375rem;
}
.finishes button {
  display: block;
  overflow: hidden;
  width: 100%;
  aspect-ratio: 1;
  border-radius: 0.5rem;
}
.finishes img {
  display: block;
  width: 100%;
  height: 100%;
}
.finishes button:hover {
  outline: 0.125rem solid var(--soft);
  outline-offset: -0.125rem;
}
.finishes button.on {
  outline: 0.1875rem solid var(--sky);
  outline-offset: -0.1875rem;
}
</style>
