<script setup lang="ts">
import { BellRing, Banknote, CreditCard, DoorOpen, Footprints, Eye, KeyRound, MapPin, Pencil } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { ask, say } from '@/host'
import { TERMS, type Card } from '@/messages'
import Choice from '@/parts/Choice.vue'
import Keys from '@/parts/Keys.vue'
import Sheet from '@/parts/Sheet.vue'
import Switch from '@/parts/Switch.vue'
import { attempt, money, photos, question } from '@/store'

const props = defineProps<{ card: Card }>()
const photo = computed(() => photos.get(props.card.id))
const busy = ref(false)
const state = computed(() => {
  if (props.card.of) return props.card.key ? 'Ton appart' : props.card.owner === 'friend' ? 'Un appart de ton bâtiment' : 'Appart habité'
  if (props.card.group) return props.card.mine ? 'La base de ton groupe' : `Base du groupe « ${props.card.group} »`
  if (props.card.base) return 'Base de groupe, à vendre'
  if (props.card.unlocked && props.card.owner === 'other') return 'Porte ouverte à tous'
  return props.card.key
    ? 'Tu as un double des clés'
    : { free: props.card.rent_only ? 'À louer' : props.card.rent ? 'À vendre ou à louer' : 'À vendre', me: props.card.rented ? 'Tu le loues' : 'Ton logement', friend: 'Un membre de ton groupe est là', other: 'Déjà habité' }[props.card.owner]
})
/** The player has the keys of a home that is somebody's. */
const holds = computed(() => props.card.owner !== 'free' && (props.card.owner === 'me' || props.card.key || props.card.mine))
async function go(what: () => Promise<null>): Promise<void> {
  busy.value = true
  await attempt(what)
  busy.value = false
}
/** 0: bought. Else rented for so many days. */
const days = ref(props.card.rent_only ? TERMS[0] : 0)
const ways = computed(() => [
  ...(props.card.rent_only ? [] : [{ is: 0, label: 'Acheter' }]),
  ...TERMS.map((n) => ({ is: n, label: n === 1 ? 'Louer 1 jour' : `${n} jours` })),
])
const price = computed(() => (days.value ? props.card.rent * days.value : props.card.price))
function pay(card: boolean): void {
  const { id, name, bank, cash } = props.card
  const [n, sum] = [days.value, price.value]
  question.value = {
    title: n ? `Louer « ${name} » ?` : `Acheter « ${name} » ?`,
    text: `${money(sum)} ${card ? 'sur ton compte' : 'en espèces'}${n ? `, pour ${n === 1 ? '1 jour' : `${n} jours`}` : ''}. Il te restera ${money((card ? bank : cash) - sum)}.`,
    ways: [
      { label: `Payer ${money(sum)}`, go: () => go(() => (n ? ask('home.rent', { id, days: n, card }) : ask('home.buy', { id, card }))) },
      { label: 'Annuler', go: () => {} },
    ],
  }
}
</script>

<template>
  <Sheet :title="card.name" wide="32rem" @close="say('ui.close', {})">
    <div class="photo">
      <img v-if="photo" :src="photo" alt="" />
      <DoorOpen v-else size="4rem" color="var(--sky)" />
      <span class="state">{{ state }}</span>
    </div>
    <div class="line">
      <p class="soft place"><MapPin size="1.125rem" />{{ card.place }}</p>
      <strong v-if="card.owner === 'free'">{{ money(price) }}</strong>
    </div>
    <p v-if="card.about" class="about">{{ card.about }}</p>

    <template v-if="card.owner === 'free'">
      <p v-if="card.base" class="soft">Ton groupe peut l'acheter avec son compte commun : téléphone, appli Groupe, « Base ».</p>
      <Choice v-if="!card.base && card.rent" :ways="ways" :now="days" @set="(n) => (days = n)" />
      <div v-if="!card.base" class="buy">
        <button class="button main" :disabled="busy || card.bank < price" @click="pay(true)">
          <CreditCard size="1.375rem" /><span>Payer par carte<small>{{ money(card.bank) }} sur ton compte</small></span>
        </button>
        <button class="button main" :disabled="busy || card.cash < price" @click="pay(false)">
          <Banknote size="1.375rem" /><span>Payer en espèces<small>{{ money(card.cash) }} sur toi</small></span>
        </button>
      </div>
      <p v-if="!card.base && card.bank < price && card.cash < price" class="soft">Il te manque {{ money(price - Math.max(card.bank, card.cash)) }}.</p>
      <p v-if="card.world" class="soft place"><Footprints size="1.125rem" />C'est un bâtiment de la ville : pousse sa porte pour le visiter.</p>
      <button v-else class="button" :disabled="busy" @click="go(() => ask('home.visit', { id: card.id }))"><Eye size="1.25rem" />Visiter</button>
    </template>
    <p v-else-if="card.world" class="soft">{{ holds ? 'Approche-toi d’une porte pour l’ouvrir ou la fermer avec ta clé.' : 'Quelqu’un y habite : lui seul a la clé.' }}</p>
    <button v-else-if="card.owner !== 'other' || card.unlocked" class="button main" :disabled="busy" @click="go(() => ask('home.enter', { id: card.id }))">
      <KeyRound size="1.25rem" />Entrer
    </button>
    <template v-else>
      <button class="button main" :disabled="busy" @click="go(() => ask('home.ring', { id: card.id }))"><BellRing size="1.25rem" />Sonner</button>
      <p class="soft">S'il y a quelqu'un, il choisit de t'ouvrir ou non.</p>
    </template>
    <div v-if="holds && !card.world" class="line">
      <div>
        <h2>Porte fermée à clé</h2>
        <p class="soft">{{ card.unlocked ? 'Tout le monde peut entrer.' : 'Seuls ceux qui ont les clés entrent.' }}</p>
      </div>
      <Switch label="" :on="!card.unlocked" @set="(on) => go(() => ask('home.lock', { id: card.id, on }))" />
    </div>
    <p v-if="card.owner === 'me' && card.rented" class="soft">Prolonge ou rends ta location dans l'appli Immobilier du téléphone.</p>
    <Keys v-if="card.owner === 'me'" :card="card" />
    <button v-if="card.admin" class="button" @click="say('home.edit', { id: card.of || card.id })"><Pencil size="1.125rem" />Modifier le logement</button>
  </Sheet>
</template>

<style scoped>
.photo {
  position: relative;
  display: grid;
  place-items: center;
  flex: none;
  height: 17rem;
  overflow: hidden;
  border-radius: 1rem;
  background: linear-gradient(200deg, #17408f, #050913 80%);
}
img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.state {
  position: absolute;
  left: 0;
  bottom: 0;
  padding: 0.5rem 2rem 0.5rem 1rem;
  clip-path: polygon(0 0, 100% 0, calc(100% - 2.5rem * var(--slant)) 100%, 0 100%);
  background: var(--chosen);
  font-weight: 650;
}
.line {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.place {
  display: flex;
  align-items: center;
  gap: 0.375rem;
}
strong {
  font-size: 1.75rem;
  line-height: 1;
  letter-spacing: -0.02em;
}
.about {
  line-height: 1.5;
  user-select: text;
}
.buy {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0.625rem;
}
.buy .button {
  min-height: 4rem;
  text-align: left;
}
small {
  display: block;
  font-size: 0.8125rem;
  font-weight: 500;
  opacity: 0.85;
}
</style>
