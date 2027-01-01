<script setup lang="ts">
// The tracks of the races.
import { MapPinned, Pencil, Plus, Trash2 } from 'lucide-vue-next'
import { ask, say } from '@/host'
import type { Track } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { attempt, counted, distance, money, question, tracks } from '@/store'

function remove(t: Track): void {
  question.value = {
    title: `Supprimer « ${t.name} » ?`,
    text: 'Plus personne ne pourra y courir, et ses records seront perdus. Il ne peut pas être récupéré.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Supprimer', bad: true, go: () => attempt(() => ask('track.delete', { id: t.id })) },
    ],
  }
}
const way = (t: Track): string => [distance(t.long), t.closed ? `jusqu'à ${counted(t.laps, 'tour', 'tours')}` : 'sans retour', counted(t.gates, 'passage', 'passages')].join(' · ')
const about = (t: Track): string => [t.prize ? `${money(t.prize)} à gagner` : 'Sans gains', t.place].filter(Boolean).join(' · ')
/** Its way in a square of 48, the start first. */
function drawn(t: Track): [number, number][] {
  const [xs, ys] = [t.shape.map((p) => p[0]), t.shape.map((p) => -p[1])]
  const [x, y] = [Math.min(...xs), Math.min(...ys)]
  const [w, h] = [Math.max(...xs) - x, Math.max(...ys) - y]
  const k = 40 / Math.max(w, h, 1)
  return xs.map((v, i) => [(v - x - w / 2) * k + 24, (ys[i] - y - h / 2) * k + 24])
}
</script>

<template>
  <Sheet title="Circuits de course" about="Là où l'on court, depuis le téléphone." wide="60rem" @close="say('ui.close', {})">
    <div class="top">
      <button class="button main" @click="attempt(() => ask('track.new', {}))"><Plus size="1.25rem" />Nouveau circuit ici</button>
      <button class="button" @click="say('arenas', {})"><MapPinned size="1.125rem" />Maps des activités</button>
    </div>
    <p v-if="!tracks" class="none soft">La liste arrive…</p>
    <p v-else-if="!tracks.length" class="none soft">Aucun circuit pour le moment. Va là où tu veux le départ, puis crée le premier.</p>
    <ul v-else>
      <li v-for="t in tracks" :key="t.id">
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <polyline :points="drawn(t).map((p) => p.join()).join(' ')" />
          <circle :cx="drawn(t)[0][0]" :cy="drawn(t)[0][1]" r="3.5" />
        </svg>
        <div>
          <h2 class="one-line">{{ t.name }}</h2>
          <p class="one-line">{{ way(t) }}</p>
          <p class="soft one-line">{{ about(t) }}</p>
        </div>
        <button class="button square bad" title="Supprimer" @click="remove(t)"><Trash2 size="1.125rem" /></button>
        <button class="button" @click="attempt(() => ask('track.open', { id: t.id }))"><Pencil size="1.125rem" />Modifier</button>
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
  min-height: 6rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
li > div {
  flex: 1;
  min-width: 0;
  margin-left: 0.375rem;
}
li svg:first-child[viewBox='0 0 48 48'] {
  flex: none;
  width: 3.5rem;
  height: 3.5rem;
}
polyline {
  fill: none;
  stroke: var(--sky);
  stroke-width: 2.4;
  stroke-linecap: round;
  stroke-linejoin: round;
}
circle {
  fill: var(--paper);
}
.none {
  padding: 2.5rem 0 3rem;
}
</style>
