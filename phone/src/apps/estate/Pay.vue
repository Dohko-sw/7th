<script setup lang="ts">
import { computed, ref } from 'vue'
import { Banknote, CreditCard } from 'lucide-vue-next'
import { dollars } from '../../format'
import Face from '../bank/Face.vue'
import Photo from '../group/Photo.vue'
import { ad, agency, block, buyBay, buyFlat, counted, days, front, mine, MOST_DAYS, pay, TERMS } from './estate'
import Top from './Top.vue'

/** `take`: a flat in a building, its interior being `shell`. `bay`: a garage for a flat one has. */
const props = defineProps<{ id: number; way: 'buy' | 'rent' | 'take' | 'bay'; shell: number; bay: number }>()
const it = computed(() => (props.way === 'take' ? block(props.id) : (ad(props.id) ?? mine(props.id))))
const kind = computed(() => (props.way === 'take' ? block(props.id)?.kinds.find((k) => k.shell === props.shell) : undefined))
const garage = computed(() => (props.way === 'take' ? block(props.id) : mine(props.id))?.bays?.find((b) => b.bay === props.bay))
const more = computed(() => mine(props.id)?.left ?? null)
const rent = computed(() => ad(props.id)?.rent ?? mine(props.id)?.rent ?? 0)
const fits = (n: number): boolean => (more.value ?? 0) + n * 86_400 <= MOST_DAYS * 86_400
const term = ref(TERMS[0])
const sum = computed(() => {
  if (props.way === 'buy') return ad(props.id)?.price ?? 0
  return props.way === 'rent' ? rent.value * term.value : (kind.value?.price ?? 0) + (garage.value?.price ?? 0)
})
const title = computed(() => {
  if (props.way === 'bay') return mine(props.id)?.bay ? 'Changer de garage' : 'Ajouter un garage'
  return props.way !== 'rent' ? 'Acheter' : more.value === null ? 'Louer' : 'Prolonger'
})
const under = computed(() => (props.way === 'rent' ? `${dollars(rent.value)} par jour` : props.way === 'take' ? 'Ton appart dans cet immeuble' : props.way === 'bay' ? mine(props.id)?.inside : dollars(sum.value)))

const purses = computed(() => [
  { card: true, icon: CreditCard, name: 'Carte', has: agency.has?.bank ?? 0 },
  { card: false, icon: Banknote, name: 'Espèces', has: agency.has?.money ?? 0 },
])
const enough = (p: { has: number }): boolean => p.has >= sum.value
const chosen = ref<boolean | null>(null)
const payer = computed(() => purses.value.find((p) => p.card === chosen.value && enough(p)) ?? purses.value.find(enough))
function go(): void {
  const { id, way, shell, bay } = props
  if (!payer.value) return
  const { card } = payer.value
  if (way === 'take') void buyFlat(id, shell, bay, sum.value, card)
  else if (way === 'bay') void buyBay(id, bay, sum.value, card)
  else void pay(id, way, term.value, way === 'buy' ? sum.value : rent.value, card)
}
</script>

<template>
  <Top :title="title" />
  <template v-if="it">
    <div class="scroll">
      <div class="white line shown">
        <Photo v-bind="front(it)" route="est.photo" />
        <span class="grow"
          ><b>{{ it.name }}</b
          ><small>{{ under }}</small></span
        >
      </div>
      <div v-if="kind || garage" class="white bill">
        <div v-if="kind">
          <span>{{ kind.name }}</span
          ><b>{{ dollars(kind.price) }}</b>
        </div>
        <div v-if="garage">
          <span
            >{{ garage.name }}<small>{{ counted(garage.places, 'place') }}</small></span
          ><b>{{ dollars(garage.price) }}</b>
        </div>
      </div>
      <template v-if="way === 'rent'">
        <h2>Combien de temps ?</h2>
        <div class="three">
          <button v-for="n in TERMS" :key="n" class="white pick" :class="{ on: term === n }" :disabled="!fits(n)" @click="term = n">
            <b>{{ days(n) }}</b
            ><small>{{ dollars(rent * n) }}</small>
          </button>
        </div>
        <p class="about">Des jours réels, même quand tu ne joues pas. À la fin, le logement redevient libre : tes véhicules et tes affaires sont gardés.</p>
      </template>
      <h2>Payer avec</h2>
      <div class="two">
        <button v-for="p in purses" :key="p.name" class="white pick" :class="{ on: payer === p }" :disabled="!enough(p)" @click="chosen = p.card">
          <span><Face :icon="p.icon" /><b>{{ p.name }}</b></span
          ><strong>{{ dollars(p.has) }}</strong
          ><small v-if="!enough(p)">Pas assez</small>
        </button>
      </div>
    </div>
    <div class="foot">
      <p v-if="agency.bad" class="wrong dark">{{ agency.bad }}</p>
      <button class="black" :disabled="!payer || agency.busy || (way === 'rent' && !fits(term))" @click="go">Payer {{ dollars(sum) }}</button>
    </div>
  </template>
</template>
