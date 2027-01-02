<script setup lang="ts">
import { computed, ref } from 'vue'
import { Backpack, CarFront, Check, Truck } from 'lucide-vue-next'
import { dollars } from '../../format'
import Face from '../bank/Face.vue'
import { bagged, both, chosen, grams, haul, kilos, kinds, look, value, type Kind, type Store } from './haul'

const props = defineProps<{ store: Store | null }>()
const name = computed(() => (bagged.value ? 'ton sac' : props.store?.name ?? ''))
const all = computed(() => kinds.value.every((k) => (haul.chosen[k.what] ?? 0) >= k.n))
function every(): void {
  const none = all.value
  for (const k of kinds.value) haul.chosen[k.what] = none ? 0 : k.n
}
const set = (k: Kind, e: Event): number => (haul.chosen[k.what] = Number((e.target as HTMLInputElement).value))

// One's own vehicle when it takes all of it, else the truck, until one says.
const asked = ref<'own' | 'truck' | null>(null)
const cars = computed(() => (props.store?.ride ? Math.ceil(grams.value / props.store.ride.room) : 0))
const by = computed(() => (bagged.value ? 'bag' : asked.value ?? (cars.value === 1 ? 'own' : 'truck')))
const trailers = computed(() => Math.max(1, Math.ceil(grams.value / (props.store?.trailer ?? 1))))
const rent = computed(() => trailers.value * (props.store?.rent ?? 0))
const own = computed(() => {
  const ride = props.store?.ride
  if (!ride) return 'Amène un véhicule près du stockage'
  return cars.value > 1 ? `${cars.value} véhicules comme ton ${ride.name}` : `Ton ${ride.name} suffit`
})
const rented = computed(() => (trailers.value > 1 ? `Il te faudra ${trailers.value} remorques` : 'Une remorque prend tout'))

type Pay = 'card' | 'cash' | 'group'
const pay = ref<Pay>('card')
const purses = computed(() => {
  const s = props.store
  if (!s) return []
  const two: [Pay, string, number][] = [
    ['card', 'Carte', s.card],
    ['cash', 'Espèces', s.cash],
  ]
  return s.group === null ? two : [...two, ['group', 'Groupe', s.group] as [Pay, string, number]]
})
const has = computed(() => purses.value.find((p) => p[0] === pay.value)?.[2] ?? 0)

const why = computed(() => {
  if (!grams.value) return 'Choisis ce que tu envoies.'
  if (by.value === 'truck' && trailers.value > (props.store?.most ?? 0)) return 'C’est trop pour une seule livraison.'
  if (by.value === 'truck' && rent.value > has.value) return 'Pas assez d’argent pour la location.'
  return ''
})
const begin = (): Promise<boolean> =>
  look('haul.make', { load: Object.fromEntries(chosen.value.map((k) => [k.what, k.n])), by: by.value, pay: pay.value })
</script>

<template>
  <div class="scroll prepare">
    <header><b class="title">Préparer une livraison</b></header>
    <div v-if="both" class="glass halves wide">
      <button :class="{ on: !bagged }" @click="haul.from = 'store'">Stockage</button>
      <button :class="{ on: bagged }" @click="haul.from = 'bag'">Ton sac</button>
    </div>
    <div class="total">
      <strong>{{ dollars(value) }}</strong>
      <span>{{ grams ? `${kilos(grams)} depuis ${name}` : `Choisis ce que tu envoies depuis ${name}` }}</span>
    </div>
    <h2>
      Butin à envoyer<button @click="every">{{ all ? 'Rien' : 'Tout' }}</button>
    </h2>
    <div v-for="k in kinds" :key="k.what" class="white kind">
      <div>
        <b>{{ k.name }}</b
        ><strong>{{ Math.min(haul.chosen[k.what] ?? 0, k.n) }} / {{ k.n }}</strong>
      </div>
      <input type="range" min="0" :max="k.n" :value="haul.chosen[k.what] ?? 0" :style="{ '--part': Math.min(haul.chosen[k.what] ?? 0, k.n) / k.n }" :aria-label="k.name" @input="set(k, $event)" />
      <small>{{ kilos(k.grams) }} et {{ dollars(k.price) }} pièce</small>
    </div>
    <h2>Transport</h2>
    <div v-if="bagged" class="white line">
      <Face :icon="Backpack" /><span class="grow"><b>Tu le portes toi-même</b><small>À pied ou en véhicule. Si tu tombes, il reste au sol.</small></span>
    </div>
    <template v-else>
    <button class="white line pick" :class="{ on: by === 'own' }" @click="asked = 'own'">
      <Face :icon="CarFront" /><span class="grow"><b>Vos véhicules</b><small>{{ own }}</small></span><strong>Gratuit</strong>
    </button>
    <button class="white line pick" :class="{ on: by === 'truck' }" @click="asked = 'truck'">
      <Face :icon="Truck" /><span class="grow"><b>Camion loué</b><small>{{ rented }}</small></span><strong>{{ dollars(rent) }}</strong>
    </button>
    </template>
    <template v-if="by === 'truck'">
      <h2>Payer avec</h2>
      <div class="glass halves wide">
        <button v-for="p in purses" :key="p[0]" :class="{ on: pay === p[0] }" @click="pay = p[0]">{{ p[1] }}</button>
      </div>
      <p class="note">{{ dollars(has) }} disponibles</p>
    </template>
    <p class="note">{{ !bagged && store?.base ? 'L’argent ira sur le compte du groupe.' : 'L’argent ira sur ton compte.' }} Après 30 secondes, les autres joueurs verront passer la livraison sur leur carte toutes les 15 secondes.</p>
  </div>
  <div class="foot">
    <p v-if="haul.bad" class="wrong dark">{{ haul.bad }}</p>
    <p v-else-if="why">{{ why }}</p>
    <button class="black" :disabled="haul.busy || !!why" @click="begin"><Check />Lancer la livraison</button>
  </div>
</template>
