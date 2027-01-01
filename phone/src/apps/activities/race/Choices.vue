<script setup lang="ts">
// What the host of a race picks: the track, the category, the laps and what one may come with.
import { computed, onMounted, watch } from 'vue'
import { Dices, Minus, Plus } from 'lucide-vue-next'
import { SkyToggle } from '@/ui'
import { dollars } from '../../../format'
import Face from '../../bank/Face.vue'
import { categories, far, laps, lapTime, loadPaddock, paddock, type Setup, type Track } from './race'
import Shape from './Shape.vue'

const setup = defineModel<Setup>({ required: true })
const MOST_LAPS = 20
onMounted(loadPaddock)
const track = computed(() => paddock.value?.tracks.find((t) => t.id === setup.value.track))
// One that was deleted meanwhile.
watch(paddock, (p) => p && setup.value.track !== null && !track.value && put({ track: null }))
const most = computed(() => (track.value ? (track.value.closed ? track.value.laps : 1) : MOST_LAPS))
const now = computed(() => Math.min(setup.value.laps, most.value))
function put(some: Partial<Setup>): void {
  setup.value = { ...setup.value, ...some }
}
const says = (t: Track): string => [far(t.long), t.closed ? 'circuit' : 'sans retour', t.prize ? dollars(t.prize) : ''].filter(Boolean).join(', ')
</script>

<template>
  <h2>Circuit</h2>
  <button class="white line pick" :class="{ on: setup.track === null }" @click="put({ track: null })">
    <Face :icon="Dices" /><span class="grow"><b>Au hasard</b><small>Choisi au début de la course</small></span>
  </button>
  <button v-for="t in paddock?.tracks" :key="t.id" class="white line pick" :class="{ on: setup.track === t.id }" @click="put({ track: t.id })">
    <Shape :shape="t.shape" />
    <span class="grow"
      ><b>{{ t.name }}</b
      ><small>{{ says(t) }}</small
      ><small v-if="t.best.length">Record : {{ lapTime(t.best[0].ms) }} par {{ t.best[0].name }}</small
      ><small v-if="t.mine">Ton meilleur temps : {{ lapTime(t.mine) }}</small></span
    >
  </button>

  <h2>Catégorie</h2>
  <div class="classes">
    <button v-for="c in categories" :key="c.class" class="white pick" :class="{ on: setup.class === c.class }" @click="put({ class: c.class })">{{ c.name }}</button>
  </div>

  <template v-if="most > 1">
    <h2>Tours</h2>
    <div class="white line players">
      <button class="glass circle" aria-label="Un tour de moins" :disabled="now <= 1" @click="put({ laps: now - 1 })"><Minus /></button>
      <b>{{ laps(now) }}</b>
      <button class="glass circle" aria-label="Un tour de plus" :disabled="now >= most" @click="put({ laps: now + 1 })"><Plus /></button>
    </div>
    <p v-if="!track" class="note">Certains circuits en permettent moins.</p>
  </template>

  <h2>Véhicules</h2>
  <div class="white line">
    <span class="grow"><b>Location</b><small>On peut en louer un</small></span>
    <SkyToggle :model-value="setup.rent" aria-label="Location" @update:model-value="(rent: boolean) => put({ rent })" />
  </div>
  <div class="white line">
    <span class="grow"><b>Véhicule personnel</b><small>S'il est dans la catégorie</small></span>
    <SkyToggle :model-value="setup.own" aria-label="Véhicule personnel" @update:model-value="(own: boolean) => put({ own })" />
  </div>
  <div class="white line">
    <span class="grow"
      ><b>Collisions</b><small>{{ setup.solid ? 'Les véhicules se touchent' : 'Les véhicules se traversent' }}</small></span
    >
    <SkyToggle :model-value="setup.solid" aria-label="Collisions" @update:model-value="(solid: boolean) => put({ solid })" />
  </div>
</template>
