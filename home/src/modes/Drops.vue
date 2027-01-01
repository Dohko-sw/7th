<script setup lang="ts">
// Where the deliveries of loot go.
import { LocateFixed, MapPinned, Plus, Trash2, Truck } from 'lucide-vue-next'
import { ask, say } from '@/host'
import type { DropPoint } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { attempt, distance, drops, question } from '@/store'

function remove(p: DropPoint): void {
  question.value = {
    title: `Supprimer le point « ${p.place} » ?`,
    text: 'Plus aucune livraison n’ira là. Celles qui sont en route gardent leur destination.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Supprimer', bad: true, go: () => attempt(() => ask('drop.delete', { id: p.id })) },
    ],
  }
}
function move(p: DropPoint): void {
  question.value = {
    title: `Déplacer le point « ${p.place} » ?`,
    text: 'Il sera là où tu es. Choisis un endroit où un camion et sa remorque passent.',
    ways: [
      { label: 'Annuler', go: () => {} },
      { label: 'Déplacer ici', go: () => attempt(() => ask('drop.put', { id: p.id })) },
    ],
  }
}
</script>

<template>
  <Sheet title="Points de livraison" about="Là où Yasmani attend le butin." wide="60rem" @close="say('ui.close', {})">
    <div class="top">
      <button class="button main" @click="attempt(() => ask('drop.put', { id: null }))"><Plus size="1.25rem" />Ajouter un point ici</button>
      <button class="button" @click="say('arenas', {})"><MapPinned size="1.125rem" />Maps des activités</button>
    </div>
    <p v-if="!drops" class="none soft">La liste arrive…</p>
    <p v-else-if="!drops.length" class="none soft">Aucun point : les livraisons ne peuvent pas partir. Va au bord d'une route, puis ajoute le premier.</p>
    <ul v-else>
      <li v-for="p in drops" :key="p.id">
        <Truck size="1.625rem" color="var(--sky)" />
        <div>
          <h2 class="one-line">{{ p.place }}</h2>
          <p class="soft one-line">{{ p.far < 30 ? 'Tu es dessus' : `À ${distance(p.far)} de toi` }}</p>
        </div>
        <button class="button square bad" title="Supprimer" @click="remove(p)"><Trash2 size="1.125rem" /></button>
        <button class="button" @click="move(p)"><LocateFixed size="1.125rem" />Déplacer ici</button>
      </li>
    </ul>
  </Sheet>
</template>

<style scoped>
.top {
  display: flex;
  justify-content: space-between;
}
ul {
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
li {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  min-height: 5rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
li > div {
  flex: 1;
  min-width: 0;
  margin-left: 0.375rem;
}
.none {
  padding: 2.5rem 0 3rem;
}
</style>
