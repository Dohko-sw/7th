<script setup lang="ts">
import { computed, ref } from 'vue'
import { Banknote, CreditCard, UsersRound, Warehouse } from 'lucide-vue-next'
import { dollars } from '../../format'
import Face from '../bank/Face.vue'
import { back, buy, full, garageName, open, shop, type Model, type Step } from './cars'
import Photo from './Photo.vue'
import Top from './Top.vue'

const props = defineProps<{ car: Model }>()
const garages = computed(() => shop.room?.garages ?? [])
const one = computed(() => garages.value.length === 1)
const home = ref<number | null>(null)
const garage = computed(() => garages.value.find((g) => !full(g) && (one.value || g.home === home.value)))
const stuck = computed(() => garages.value.every(full))

const purses = computed(() => [
  { card: true, icon: CreditCard, name: 'Carte', has: shop.room?.bank ?? 0 },
  { card: false, icon: Banknote, name: 'Espèces', has: shop.room?.money ?? 0 },
])
const enough = (p: { has: number }): boolean => p.has >= props.car.price
const chosen = ref<boolean | null>(null)
const payer = computed(() => purses.value.find((p) => p.card === chosen.value && enough(p)) ?? purses.value.find(enough))

const STEP_MS = 220
/** What the server has done is told once it says so, one line after the other. */
async function pay(): Promise<void> {
  const [to, by] = [garage.value, payer.value]
  if (!to || !by || shop.busy) return
  const steps: Step[] = [
    { title: 'Demande envoyée', text: 'La concession s’en occupe.', done: true },
    { title: 'Paiement', text: `${dollars(props.car.price)} ${by.card ? 'par carte' : 'en espèces'}`, done: false },
    { title: 'Livraison', text: to.group ? `${garageName(to)}. Il est à ton groupe.` : `Au garage : ${garageName(to)}`, done: false },
  ]
  open({ kind: 'done', car: props.car, steps, at: null })
  const top = shop.layers.at(-1)
  if (top?.kind !== 'done') return
  const got = await buy(props.car, to, by.card)
  if (!got) {
    const why = shop.bad
    if (shop.layers.at(-1) === top) back()
    shop.bad = why
    return
  }
  const left = by.card ? shop.room!.bank : shop.room!.money
  top.steps[1].text = by.card ? `Il reste ${dollars(left)} sur ton compte.` : `Il te reste ${dollars(left)} en main.`
  for (const s of top.steps.slice(1)) {
    await new Promise((r) => setTimeout(r, STEP_MS))
    s.done = true
  }
  top.at = to.at
  // Closing it shows the catalogue again.
  if (shop.layers.at(-1) === top) shop.layers.splice(0, shop.layers.length - 1)
}
</script>

<template>
  <Top title="Acheter" />
  <div class="scroll">
    <div class="white line thing">
      <Photo :id="car.id" />
      <span class="grow"
        ><b>{{ car.name }}</b
        ><small>{{ dollars(car.price) }}</small></span
      >
    </div>
    <h2>{{ !one ? 'Dans quel garage ?' : stuck ? 'Ton garage' : 'Il ira ici' }}</h2>
    <component
      :is="one ? 'div' : 'button'"
      v-for="g in garages"
      :key="g.home"
      class="white line pick"
      :class="{ on: !one && garage?.home === g.home }"
      :disabled="!one && full(g) ? true : undefined"
      @click="home = g.home"
    >
      <Face :icon="g.group ? UsersRound : Warehouse" />
      <span class="grow"
        ><b>{{ garageName(g) }}</b
        ><small>{{ g.group ? 'Le véhicule sera à ton groupe' : full(g) ? 'Plus de place' : 'Il sera à toi' }}</small></span
      >
      <b class="end">{{ full(g) ? 'Complet' : `${g.has}/${g.most}` }}</b>
    </component>
    <p v-if="stuck" class="empty">Il n’y a plus de place. Achète un autre garage ou abandonne un véhicule.</p>
    <template v-else>
      <h2>Payer avec</h2>
      <div class="two">
        <button v-for="p in purses" :key="p.name" class="white pick" :class="{ on: payer === p }" :disabled="!enough(p)" @click="chosen = p.card">
          <span><Face :icon="p.icon" /><b>{{ p.name }}</b></span
          ><strong>{{ dollars(p.has) }}</strong
          ><small v-if="!enough(p)">Pas assez</small>
        </button>
      </div>
      <p v-if="!payer" class="empty">Un achat se paie d’un seul coup, par carte ou en espèces. Réunis ton argent à un distributeur.</p>
    </template>
  </div>
  <div class="foot">
    <p v-if="shop.bad" class="wrong dark">{{ shop.bad }}</p>
    <button class="black" :disabled="!garage || !payer || shop.busy" @click="pay">{{ garage || stuck ? `Payer ${dollars(car.price)}` : 'Choisis un garage' }}</button>
  </div>
</template>
