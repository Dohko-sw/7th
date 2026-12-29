<script setup lang="ts">
import { ref, watch } from 'vue'
import { ask } from '../../host'
import { dollars } from '../../format'
import { may, state, type Base } from '../../store'
import Photo from './Photo.vue'

defineProps<{ busy: boolean }>()
const emit = defineEmits<{ buy: [base: Base]; sell: [base: Base] }>()
const all = ref<Base[] | null>(null)
const places = ref<Record<number, string>>({})
const bad = ref('')
/** Why it is not for this group to buy yet. */
function why(b: Base): string {
  const crew = state.crew
  if (!may('base')) return 'réservé à d’autres rôles'
  if (crew && crew.tier < b.tier) return `palier ${b.tier} demandé`
  return (crew?.money ?? b.price) < b.price ? 'compte insuffisant' : ''
}

watch(
  () => state.crew?.base?.id,
  async () => {
    bad.value = ''
    try {
      const own = state.crew?.base
      const list = own ? [own] : await ask<Base[]>('crew.bases')
      all.value = list
      const names = await ask<string[]>('ui.places', { at: list.map((b) => b.at) })
      places.value = Object.fromEntries(list.map((b, i) => [b.id, names[i] ?? '']))
    } catch (e) {
      bad.value = (e as Error).message
    }
  },
  { immediate: true },
)
</script>

<template>
  <p v-if="bad" class="bad">{{ bad }}</p>
  <p v-if="!state.crew?.base" class="note">
    Une seule base par groupe, payée avec le compte commun{{ state.crew?.money === null || !state.crew ? '' : ` (${dollars(state.crew.money)})` }}.
  </p>
  <div v-for="b in all ?? []" :key="b.id" class="place">
    <Photo :id="b.id" :has="b.photo" />
    <div>
      <h3>{{ b.name }}</h3>
      <small v-if="places[b.id]">{{ places[b.id] }}</small>
      <p v-if="b.about">{{ b.about }}</p>
      <template v-if="state.crew?.base?.id === b.id">
        <small>La porte est marquée sur ta carte. Range tes affaires dans le coffre, depuis l'intérieur.</small>
        <button v-if="may('base')" class="go danger" :disabled="busy" @click="emit('sell', b)">Vendre pour {{ dollars(b.refund ?? 0) }}</button>
      </template>
      <template v-else>
        <small v-if="b.tier > 1">Réputation demandée : {{ state.crew?.tiers[b.tier - 1]?.name }}, palier {{ b.tier }}</small>
        <button class="go" :disabled="busy || !!why(b)" @click="emit('buy', b)">
          {{ why(b) ? `${dollars(b.price)}, ${why(b)}` : `Acheter pour ${dollars(b.price)}` }}
        </button>
      </template>
    </div>
  </div>
  <p v-if="all && !all.length" class="note">Aucune base à vendre pour le moment. Les administrateurs en ajoutent depuis le jeu.</p>
</template>
