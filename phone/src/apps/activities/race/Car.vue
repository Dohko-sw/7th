<script setup lang="ts">
// The vehicle one comes with in a room: lent, one's own, or rented.
import { computed, onMounted, ref } from 'vue'
import { ArrowLeft, Car, Check, HandHeart } from 'lucide-vue-next'
import { dollars } from '../../../format'
import Face from '../../bank/Face.vue'
import { act } from '../activities'
import { categories, come, drives, holds, loadPaddock, paddock, type Class, type Pick } from './race'

const props = defineProps<{ setup: { class: Class; class_name: string; rent: boolean; own: boolean } }>()
const emit = defineEmits<{ done: [] }>()
onMounted(loadPaddock)
const mine = computed(() => (paddock.value?.cars ?? []).filter((c) => holds(props.setup.class, c.class)))
/** Of a room for all of them, one category at a time. */
const open = computed(() => props.setup.class === 'open')
const shown = ref<Class>('sedans')
const rents = computed(() => categories.value.find((c) => c.class === (open.value ? shown.value : props.setup.class))?.cars ?? [])
const pick = computed<Pick | null>(() => (!paddock.value ? null : drives(props.setup) === null ? { with: 'lent' } : paddock.value.pick))
const card = ref(false)
const purse = computed(() => (card.value ? (paddock.value?.bank ?? 0) : (paddock.value?.money ?? 0)))

const busy = ref(false)
async function take(p: Pick): Promise<void> {
  if (busy.value) return
  busy.value = true
  if (await come(p)) emit('done')
  busy.value = false
}
const rented = (model: string): boolean => pick.value?.with === 'rent' && pick.value.model === model
</script>

<template>
  <header>
    <b class="title">Ton véhicule</b>
    <button class="glass circle" aria-label="Retour" @click="emit('done')"><ArrowLeft /></button>
  </header>
  <div class="scroll">
    <p class="note">Catégorie : {{ setup.class_name }}</p>
    <button class="white line pick" :class="{ on: pick?.with === 'lent' }" :disabled="busy" @click="take({ with: 'lent' })">
      <Face :icon="HandHeart" /><span class="grow"><b>Véhicule prêté</b><small>Gratuit, le plus simple de la catégorie</small></span><Check v-if="pick?.with === 'lent'" />
    </button>
    <template v-if="setup.own">
      <h2>Mes véhicules</h2>
      <p v-if="paddock && !mine.length" class="empty">Aucun de tes véhicules n'est dans cette catégorie.</p>
      <button v-for="c in mine" :key="c.id" class="white line pick" :class="{ on: pick?.with === 'own' && pick.id === c.id }" :disabled="busy" @click="take({ with: 'own', id: c.id })">
        <Face :icon="Car" /><span class="grow"
          ><b>{{ c.name }}</b
          ><small>Le tien reste intact</small></span
        ><Check v-if="pick?.with === 'own' && pick.id === c.id" />
      </button>
    </template>
    <template v-if="setup.rent">
      <h2>Louer pour une course</h2>
      <div class="glass halves wide">
        <button :class="{ on: !card }" @click="card = false">En espèces</button>
        <button :class="{ on: card }" @click="card = true">Par carte</button>
      </div>
      <p class="note">Tu as {{ dollars(purse) }}. Tu paies au départ de la course.</p>
      <div v-if="open" class="classes">
        <button v-for="c in categories.filter((c) => c.cars.length)" :key="c.class" class="white pick" :class="{ on: shown === c.class }" @click="shown = c.class">{{ c.name }}</button>
      </div>
      <button v-for="c in rents" :key="c.model" class="white line pick" :class="{ on: rented(c.model) }" :disabled="busy || c.price > purse" @click="take({ with: 'rent', model: c.model, card })">
        <span class="grow"
          ><b>{{ c.name }}</b></span
        ><strong>{{ dollars(c.price) }}</strong
        ><Check v-if="rented(c.model)" />
      </button>
    </template>
    <p v-if="act.bad" class="wrong dark">{{ act.bad }}</p>
  </div>
</template>
