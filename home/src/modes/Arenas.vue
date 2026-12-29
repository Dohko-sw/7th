<script setup lang="ts">
// The maps of the heist, the activity there is.
import { MapPinned, Pencil, Plus, Trash2 } from 'lucide-vue-next'
import { ask, say } from '@/host'
import type { Arena } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { arenas, attempt, counted, minutes, money, question } from '@/store'

function remove(a: Arena): void {
  question.value = {
    title: `Supprimer « ${a.name} » ?`,
    text: 'Plus personne ne pourra y jouer. Elle ne peut pas être récupérée.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Supprimer', bad: true, go: () => attempt(() => ask('arena.delete', { id: a.id })) },
    ],
  }
}
const about = (a: Arena): string =>
  [money(a.money), `${minutes(a.lasts)} min`, counted(a.loot, "point d'argent", "points d'argent"), counted(a.outs, 'sortie', 'sorties'), a.place].filter(Boolean).join(' · ')
</script>

<template>
  <Sheet title="Maps du braquage" about="Les lieux où deux équipes se disputent l'argent." wide="60rem" @close="say('ui.close', {})">
    <div>
      <button class="button main" @click="attempt(() => ask('arena.new', {}))"><Plus size="1.25rem" />Nouvelle map ici</button>
    </div>
    <p v-if="!arenas" class="none soft">La liste arrive…</p>
    <p v-else-if="!arenas.length" class="none soft">Aucune map pour le moment. Va là où tu veux un braquage, puis crée la première.</p>
    <ul v-else>
      <li v-for="a in arenas" :key="a.id">
        <MapPinned size="1.625rem" color="var(--sky)" />
        <div>
          <h2 class="one-line">{{ a.name }}</h2>
          <p class="soft one-line">{{ about(a) }}</p>
        </div>
        <button class="button square bad" title="Supprimer" @click="remove(a)"><Trash2 size="1.125rem" /></button>
        <button class="button" @click="attempt(() => ask('arena.open', { id: a.id }))"><Pencil size="1.125rem" />Modifier</button>
      </li>
    </ul>
  </Sheet>
</template>

<style scoped>
ul {
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
li {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  min-height: 4.75rem;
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
