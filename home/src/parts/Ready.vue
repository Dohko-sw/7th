<script setup lang="ts">
// The interiors that are there at once, furnished and lit: one is picked, then kept or changed.
import { computed } from 'vue'
import { ask } from '@/host'
import type { Ready } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { attempt, counted, stock } from '@/store'

defineEmits<{ close: [] }>()
const kinds = computed(() =>
  [
    { title: 'Maisons et appartements', all: stock.value.ready.filter((r) => r.kind === 'house') },
    { title: 'Bases de groupe', all: stock.value.ready.filter((r) => r.kind === 'base') },
  ].filter((k) => k.all.length),
)
/** The same scale for all: a large one looks larger. */
const most = computed(() => Math.max(1, ...stock.value.ready.flatMap((r) => r.walls.flatMap((w) => [Math.abs(w[0]), Math.abs(w[1]) * 1.5]))) + 20)
const box = computed(() => `${-most.value} ${-most.value / 1.5} ${most.value * 2} ${(most.value * 2) / 1.5}`)
const has = (r: Ready): string => (r.storeys > 1 ? `${counted(r.storeys, 'niveau', 'niveaux')} · ` : '') + counted(r.rooms, 'pièce', 'pièces')
</script>

<template>
  <Sheet title="Intérieurs tout faits" about="Meublés et éclairés. Choisis-en un : tu peux tout changer avant de l'enregistrer." wide="72rem" @close="$emit('close')">
    <div class="all">
      <section v-for="k in kinds" :key="k.title">
        <h3 class="soft">{{ k.title }}</h3>
        <div class="cards">
          <button v-for="r in k.all" :key="r.key" class="card" @click="attempt(() => ask('shell.new', { ready: r.key }))">
            <!-- The north is up. -->
            <svg :viewBox="box" aria-hidden="true">
              <line v-for="(w, i) in r.walls" :key="i" :x1="w[0]" :y1="-w[1]" :x2="w[2]" :y2="-w[3]" :stroke-width="Math.max(w[4] * 1.4, 18)" />
            </svg>
            <h2>{{ r.name }}</h2>
            <p class="size">{{ has(r) }}</p>
            <p class="soft">{{ r.about }}</p>
          </button>
        </div>
      </section>
    </div>
  </Sheet>
</template>

<style scoped>
.all {
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
.cards {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 0.75rem;
  margin-top: 0.75rem;
}
.card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 0.25rem;
  padding: 0.75rem 1rem;
  border-radius: 1rem;
  background: rgb(124 180 255 / 8%);
  text-align: left;
}
.card:hover {
  background: rgb(124 180 255 / 18%);
}
svg {
  width: 100%;
  height: 5rem;
  margin-bottom: 0.375rem;
}
line {
  stroke: var(--sky);
  stroke-linecap: square;
}
.size {
  color: var(--sky);
}
</style>
