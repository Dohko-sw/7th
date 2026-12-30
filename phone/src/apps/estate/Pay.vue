<script setup lang="ts">
import { computed, ref } from 'vue'
import { Banknote, CreditCard } from 'lucide-vue-next'
import { dollars } from '../../format'
import Face from '../bank/Face.vue'
import Photo from '../group/Photo.vue'
import { ad, agency, days, mine, MOST_DAYS, pay, TERMS } from './estate'
import Top from './Top.vue'

const props = defineProps<{ id: number; way: 'buy' | 'rent' }>()
const it = computed(() => ad(props.id) ?? mine(props.id))
const more = computed(() => mine(props.id)?.left ?? null)
const rent = computed(() => ad(props.id)?.rent ?? mine(props.id)?.rent ?? 0)
const fits = (n: number): boolean => (more.value ?? 0) + n * 86_400 <= MOST_DAYS * 86_400
const term = ref(TERMS[0])
const sum = computed(() => (props.way === 'buy' ? (ad(props.id)?.price ?? 0) : rent.value * term.value))

const purses = computed(() => [
  { card: true, icon: CreditCard, name: 'Carte', has: agency.has?.bank ?? 0 },
  { card: false, icon: Banknote, name: 'Espèces', has: agency.has?.money ?? 0 },
])
const enough = (p: { has: number }): boolean => p.has >= sum.value
const chosen = ref<boolean | null>(null)
const payer = computed(() => purses.value.find((p) => p.card === chosen.value && enough(p)) ?? purses.value.find(enough))
const go = (): unknown => payer.value && pay(props.id, props.way, term.value, props.way === 'buy' ? sum.value : rent.value, payer.value.card)
</script>

<template>
  <Top :title="way === 'buy' ? 'Acheter' : more === null ? 'Louer' : 'Prolonger'" />
  <template v-if="it">
    <div class="scroll">
      <div class="white line shown">
        <Photo :id="it.id" :has="it.photo" route="est.photo" />
        <span class="grow"
          ><b>{{ it.name }}</b
          ><small>{{ way === 'buy' ? dollars(sum) : `${dollars(rent)} par jour` }}</small></span
        >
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
