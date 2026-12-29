<script setup lang="ts">
import { Car, Trash2, Undo2 } from 'lucide-vue-next'
import { ref } from 'vue'
import { ask, say } from '@/host'
import type { Garage } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { attempt, question } from '@/store'

defineProps<{ garage: Garage }>()
const busy = ref(false)
async function out(id: number): Promise<void> {
  busy.value = true
  await attempt(() => ask('garage.out', { id }))
  busy.value = false
}
function drop(id: number, name: string): void {
  question.value = {
    title: `Abandonner « ${name} » ?`,
    text: 'Ce véhicule sera perdu pour toujours.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Abandonner', bad: true, go: () => attempt(() => ask('garage.drop', { id })) },
    ],
  }
}
</script>

<template>
  <Sheet title="Garage" :about="`${garage.name} · ${garage.cars.length} sur ${garage.most} places`" wide="44rem" @close="say('ui.close', {})">
    <p v-if="!garage.cars.length" class="none soft">Il est vide. Roule dans le cercle du garage pour y ranger un véhicule.</p>
    <ul v-else>
      <li v-for="c in garage.cars" :key="c.id">
        <Car size="1.625rem" color="var(--sky)" />
        <div>
          <h2 class="one-line">{{ c.name }}</h2>
          <p class="soft one-line">{{ c.out ? 'Déjà dehors' : `Rangé par ${c.by}` }}</p>
        </div>
        <button v-if="!c.out" class="button square bad" title="Abandonner" @click="drop(c.id, c.name)"><Trash2 size="1.125rem" /></button>
        <button class="button main" :disabled="c.out || busy" @click="out(c.id)"><Undo2 size="1.125rem" />Sortir</button>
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
  min-height: 4.5rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
li > div {
  flex: 1;
  min-width: 0;
  margin-left: 0.375rem;
}
.none {
  padding: 2rem 0 2.5rem;
}
</style>
