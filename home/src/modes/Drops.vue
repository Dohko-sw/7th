<script setup lang="ts">
// Where the deliveries go: all the points placed in one view over the world, with the map beside to
// go from one end of it to the other.
import { Check, ChevronLeft, ChevronRight, Truck } from 'lucide-vue-next'
import { computed, onMounted, ref, watch } from 'vue'
import { ask, say } from '@/host'
import { DROPS_APART, MOST_DROPS, type DropsStep, type DropsView } from '@/messages'
import Ground, { type Stage } from '@/parts/Ground.vue'
import { coast, lay, onLeave, question, tell } from '@/store'

const props = defineProps<{ view: DropsView; saved: boolean }>()
const placed = computed(() => props.view.points.length)
const full = computed(() => placed.value >= MOST_DROPS)
const steps = computed<Stage<DropsStep>[]>(() => [
  {
    is: 'drops',
    icon: Truck,
    label: 'Points',
    about: full.value
      ? 'Tous les points sont placés. Tu peux encore les faire glisser ou les retirer.'
      : `Clique au sol, là où un camion peut se garer. Fais glisser un point pour le déplacer. Il faut ${DROPS_APART} m entre deux points.`,
    says: `${placed.value} / ${MOST_DROPS}`,
    done: full.value,
  },
])
const seen = computed(() => ({ ...props.view, step: 'drops' as const }))
watch(
  () => props.view.turned_away,
  (n, was) => n > was && tell(`Trop près d'un autre point : il faut ${DROPS_APART} m entre deux.`),
)

/** The one after or before the one picked, all round. */
function beside(by: 1 | -1): void {
  const [n, at] = [placed.value, props.view.chosen]
  lay({ do: 'see', n: at ? ((at - 1 + by + n) % n) + 1 : by > 0 ? 1 : n })
}

// The whole map, in metres, the north up.
const [WEST, NORTH, WIDE, TALL] = [-9300, -9200, 14500, 17500]
const map = ref<SVGSVGElement | null>(null)
function go(e: PointerEvent): void {
  const to = map.value?.getScreenCTM()?.inverse()
  if (!to) return
  const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(to)
  say('drops.go', { x: Math.round(p.x), y: Math.round(-p.y) })
}

const busy = ref(false)
async function leave(): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    await ask('drops.save', {})
    say('site.leave', {})
  } catch (e) {
    question.value = {
      title: 'Quitter sans enregistrer ?',
      text: `Les derniers points n'ont pas pu être enregistrés : ${(e as Error).message}.`,
      ways: [
        { label: 'Rester', go: () => {} },
        { label: 'Quitter sans enregistrer', bad: true, go: () => say('site.leave', {}) },
      ],
    }
  } finally {
    busy.value = false
  }
}
function clear(): void {
  question.value = {
    title: 'Retirer tous les points ?',
    text: 'Plus aucune livraison ne pourra partir tant que tu n’en places pas un autre.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Tout retirer', bad: true, go: () => lay({ do: 'clear' }) },
    ],
  }
}
onMounted(() => onLeave(() => void leave()))
</script>

<template>
  <Ground title="Points de livraison" :steps="steps" :view="seen" :keys="[['B et N', 'point suivant'], ['Suppr', 'retirer']]" @leave="leave">
    <div class="tools">
      <button class="button square" title="Point précédent (B)" :disabled="!placed" @click="beside(-1)"><ChevronLeft size="1.25rem" /></button>
      <b>{{ view.chosen ? `Point ${view.chosen}` : 'Aucun choisi' }}</b>
      <button class="button square" title="Point suivant (N)" :disabled="!placed" @click="beside(1)"><ChevronRight size="1.25rem" /></button>
      <button class="button" :disabled="!view.chosen" @click="lay({ do: 'delete' })">Retirer</button>
    </div>
    <svg ref="map" :viewBox="`${WEST} ${NORTH} ${WIDE} ${TALL}`" role="img" aria-label="La carte" @pointerdown="go">
      <path :d="coast" />
      <path class="here" :d="`M${view.here[0] - 650} ${-view.here[1]}h1300M${view.here[0]} ${-view.here[1] - 650}v1300`" />
      <g v-for="([x, y], i) in view.points" :key="i" :class="{ on: i + 1 === view.chosen }" @pointerdown.stop="lay({ do: 'see', n: i + 1 })">
        <circle :cx="x" :cy="-y" r="330" />
        <text :x="x" :y="-y + 150">{{ i + 1 }}</text>
      </g>
    </svg>
    <p class="soft">Clique sur la carte pour y aller.</p>
    <template #foot>
      <div class="ends">
        <p class="soft">{{ saved ? 'Tout est enregistré.' : 'Enregistrement…' }}</p>
        <button class="button bad" :disabled="!placed" @click="clear">Tout retirer</button>
      </div>
      <button class="button main" :disabled="busy" @click="leave"><Check size="1.25rem" />Enregistrer et quitter</button>
    </template>
  </Ground>
</template>

<style scoped>
.tools,
.ends {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.tools .square {
  flex: none;
}
.tools b {
  flex: 1;
  text-align: center;
}
.ends p {
  flex: 1;
}
svg[role='img'] {
  flex: 1 1 0;
  width: 100%;
  min-height: 12rem;
  border-radius: 1rem 0.25rem;
  background: rgb(10 22 38 / 80%);
  cursor: crosshair;
}
path {
  fill: none;
  stroke: var(--sky);
  stroke-width: 60;
}
.here {
  stroke: var(--paper);
  stroke-width: 90;
  pointer-events: none;
}
g {
  cursor: pointer;
}
circle {
  fill: #2f7bff;
  stroke: none;
}
text {
  fill: white;
  font-size: 420px;
  font-weight: 700;
  text-anchor: middle;
}
.on circle {
  fill: var(--paper);
}
.on text {
  fill: #0a1626;
}
</style>
