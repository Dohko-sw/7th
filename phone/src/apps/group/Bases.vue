<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ask } from '../../host'
import { dollars, flatHas } from '../../format'
import { may, state, type Base, type Flat } from '../../store'
import Photo from './Photo.vue'

defineProps<{ busy: boolean }>()
const emit = defineEmits<{ buy: [base: Base]; sell: [base: Base]; flat: [flat: Flat] }>()
const mine = computed(() => state.group?.members.find((m) => m.id === state.myId)?.name)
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
  () => state.crew?.base,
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
        <small>Elle est marquée sur ta carte. Le coffre du groupe s'ouvre à ses points de stockage.</small>
        <template v-if="b.flats?.length">
          <h3>Apparts</h3>
          <div class="pick">
            <button v-for="f in b.flats" :key="f.n" :class="{ on: !!f.who && f.who === mine }" :disabled="busy || !may('base')" @click="emit('flat', f)">
              <b>Appart {{ f.n }}</b><small>{{ f.who ? (f.who === mine ? 'Le tien' : `À ${f.who}`) : 'Libre' }} · {{ flatHas(f) }}</small>
            </button>
          </div>
        </template>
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
