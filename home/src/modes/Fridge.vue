<script setup lang="ts">
// The fridge of a home: what is in it and in the bag, the order that fills it, and the oven.
import { ArrowLeft, ArrowRight, Banknote, Check, CookingPot, CreditCard, Heart, Minus, Plus, Utensils } from 'lucide-vue-next'
import { computed, onUnmounted, reactive, ref } from 'vue'
import { ask, say } from '@/host'
import { COOKED, type Food as Piece, type Fridge } from '@/messages'
import Choice from '@/parts/Choice.vue'
import Food from '@/parts/Food.vue'
import Sheet from '@/parts/Sheet.vue'
import { attempt, money, tell } from '@/store'

type Tab = 'in' | 'buy' | 'cook'
type Side = 'me' | 'foods'
const props = defineProps<{ fridge: Fridge }>()

const tab = ref<Tab>(props.fridge.cooks && props.fridge.fills ? 'cook' : 'in')
const TABS: { is: Tab; label: string }[] = [
  { is: 'in', label: 'Dedans' },
  { is: 'buy', label: 'Faire les courses' },
  { is: 'cook', label: 'Cuisiner' },
]
const about = computed(() => {
  if (!props.fridge.fills) return 'Tu es invité : sers-toi, mais mange ici.'
  return `${props.fridge.most - props.fridge.room} places prises sur ${props.fridge.most}.`
})

const busy = ref(false)
async function go(what: () => Promise<null>): Promise<boolean> {
  if (busy.value) return false
  busy.value = true
  const done = await attempt(what)
  busy.value = false
  return done !== undefined
}

// ---- what is in it, and in the bag
const SIDES = computed<{ is: Side; title: string; none: string }[]>(() => [
  ...(props.fridge.fills ? [{ is: 'me' as Side, title: 'Dans ton sac', none: "Tu n'as rien à manger sur toi." }] : []),
  { is: 'foods', title: 'Dans le frigo', none: props.fridge.fills ? 'Il est vide : fais les courses.' : 'Il est vide.' },
])
const chosen = ref<{ side: Side; id: number } | null>(null)
const now = computed(() => {
  const c = chosen.value
  const food = c && props.fridge[c.side].find((f) => f.id === c.id)
  return food ? { side: c.side, food } : null
})
const eat = (f: Piece): void => void go(() => ask('fridge.eat', { item: f.id }))
const take = (f: Piece, n: number): void => void go(() => ask('fridge.take', { item: f.id, n }))
const put = (f: Piece, n: number): void => void go(() => ask('fridge.put', { item: f.id, n: Math.min(n, props.fridge.room) }))

// ---- the order
const basket = reactive<Record<number, number>>({})
const many = computed(() => Object.values(basket).reduce((a, n) => a + n, 0))
const price = computed(() => props.fridge.sold.reduce((a, f) => a + f.price * (basket[f.id] ?? 0), 0))
function add(f: Piece, by: number): void {
  const n = Math.max(0, (basket[f.id] ?? 0) + by)
  if (by > 0 && many.value >= props.fridge.room) return tell("Il n'y a plus de place dans le frigo.")
  if (n) basket[f.id] = n
  else delete basket[f.id]
}
async function buy(card: boolean): Promise<void> {
  const all = Object.entries(basket).map(([item, n]) => ({ item: Number(item), n }))
  if (!(await go(() => ask('fridge.buy', { basket: all, card })))) return
  for (const id in basket) delete basket[id]
  tab.value = 'in'
  tell('Tes courses sont dans le frigo.', true)
}

// ---- the oven
const pot = ref<number[]>([])
const cooks = ref(false)
/** What is cooked already does not go in again. */
const raw = computed(() => props.fridge.foods.filter((f) => f.look !== 'dish'))
const inPot = computed(() => pot.value.filter((id) => raw.value.some((f) => f.id === id)))
function pick(f: Piece): void {
  if (inPot.value.includes(f.id)) pot.value = inPot.value.filter((id) => id !== f.id)
  else if (inPot.value.length < COOKED[1]) pot.value = [...inPot.value, f.id]
}
let gone = false
onUnmounted(() => (gone = true))
async function cook(): Promise<void> {
  cooks.value = true
  const done = await go(() => ask('fridge.cook', { foods: inPot.value }))
  if (gone) return
  cooks.value = false
  if (!done) return
  pot.value = []
  tell('Ton plat maison est dans le frigo.', true)
}
</script>

<template>
  <Sheet title="Frigo" :about="about" wide="min(64rem, calc(100% - 6rem))" @close="say('ui.close', {})">
    <Choice v-if="fridge.fills" class="tabs" :ways="TABS" :now="tab" @set="(t) => !cooks && (tab = t)" />

    <template v-if="tab === 'in'">
      <div class="sides" :class="{ one: SIDES.length === 1 }">
        <section v-for="s in SIDES" :key="s.is">
          <h2>{{ s.title }}</h2>
          <ul v-if="fridge[s.is].length">
            <li v-for="f in fridge[s.is]" :key="f.id">
              <button :class="{ chosen: now?.side === s.is && now.food.id === f.id }" @click="chosen = { side: s.is, id: f.id }">
                <b v-if="f.n > 1">×{{ f.n }}</b>
                <Food :look="f.look" />
                <span class="name">{{ f.name }}</span>
                <span class="rounds">+{{ f.health }} % de vie</span>
              </button>
            </li>
          </ul>
          <p v-else class="none soft">{{ s.none }}</p>
        </section>
      </div>
      <footer>
        <template v-if="now">
          <div class="what"><Food :look="now.food.look" /><p class="one-line">{{ now.food.name }}</p></div>
          <template v-if="now.side === 'foods'">
            <template v-if="fridge.takes && now.food.bag">
              <button class="button" :disabled="busy" @click="take(now.food, 1)"><ArrowLeft size="1.25rem" />En prendre un</button>
              <button v-if="now.food.n > 1" class="button" :disabled="busy" @click="take(now.food, now.food.n)">Tout prendre</button>
            </template>
            <button class="button main" :disabled="busy" @click="eat(now.food)"><Utensils size="1.25rem" />{{ now.food.drink ? 'Boire' : 'Manger' }}</button>
          </template>
          <template v-else>
            <button v-if="now.food.n > 1" class="button" :disabled="busy || !fridge.room" @click="put(now.food, now.food.n)">Tout ranger</button>
            <button class="button main" :disabled="busy || !fridge.room" @click="put(now.food, 1)">En ranger un<ArrowRight size="1.25rem" /></button>
          </template>
        </template>
        <p v-else-if="fridge.foods.length || fridge.me.length" class="soft">Choisis quelque chose.</p>
      </footer>
    </template>

    <template v-else-if="tab === 'buy'">
      <ul class="sold">
        <li v-for="f in fridge.sold" :key="f.id" :class="{ on: basket[f.id] }">
          <Food :look="f.look" />
          <div>
            <p>{{ f.name }}</p>
            <p class="soft">{{ money(f.price) }}, +{{ f.health }} % de vie</p>
          </div>
          <button class="button square" title="En retirer un" :disabled="!basket[f.id]" @click="add(f, -1)"><Minus size="1.125rem" /></button>
          <strong>{{ basket[f.id] ?? 0 }}</strong>
          <button class="button square" title="En ajouter un" @click="add(f, 1)"><Plus size="1.125rem" /></button>
        </li>
      </ul>
      <footer>
        <div class="what"><p>{{ many ? `${many} ${many > 1 ? 'articles' : 'article'}, ${money(price)}` : 'Ton panier est vide' }}</p></div>
        <button class="button main" :disabled="busy || !many || (fridge.bank ?? 0) < price" @click="buy(true)"><CreditCard size="1.25rem" />Payer par carte</button>
        <button class="button main" :disabled="busy || !many || fridge.cash < price" @click="buy(false)"><Banknote size="1.25rem" />En espèces</button>
      </footer>
    </template>

    <template v-else>
      <div class="pot">
        <ul v-if="raw.length">
          <li v-for="f in raw" :key="f.id">
            <button :class="{ chosen: inPot.includes(f.id) }" :disabled="cooks" @click="pick(f)">
              <b v-if="inPot.includes(f.id)"><Check size="1.125rem" /></b>
              <Food :look="f.look" />
              <span class="name">{{ f.name }}</span>
              <span class="rounds">{{ f.n }} dans le frigo</span>
            </button>
          </li>
        </ul>
        <p v-else class="none soft">Rien à cuisiner : fais d'abord les courses.</p>
      </div>
      <footer>
        <div v-if="cooks" class="bar" role="progressbar" aria-label="Ça cuit"><i :style="{ animationDuration: `${fridge.cook_ms}ms` }" /></div>
        <div v-else class="what"><Heart size="1.375rem" /><p>{{ inPot.length < COOKED[0] ? 'Choisis 2 ou 3 aliments' : 'Un plat maison redonne beaucoup de vie' }}</p></div>
        <button class="button main" :disabled="busy || inPot.length < COOKED[0]" @click="cook"><CookingPot size="1.25rem" />{{ cooks ? 'Ça cuit…' : 'Cuisiner' }}</button>
      </footer>
    </template>
  </Sheet>
</template>

<style scoped src="../parts/sides.css"></style>
<style scoped>
.tabs {
  align-self: flex-start;
}
.sides,
.pot,
.sold {
  height: 27rem;
}
.sides.one {
  grid-template-columns: 1fr;
}
.pot {
  display: grid;
  overflow-y: auto;
}
.pot ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr));
  align-content: start;
  gap: 0.5rem;
  padding: 0.125rem 0.5rem 0.5rem 0.125rem;
}
.sold {
  display: grid;
  grid-template-columns: 1fr 1fr;
  align-content: start;
  gap: 0.5rem;
  padding-right: 0.5rem;
  overflow-y: auto;
}
.sold li {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.625rem 0.75rem 0.625rem 1rem;
  border-radius: 0.875rem 0.25rem;
  background: var(--press);
  color: var(--sky);
  contain-intrinsic-size: auto 4rem;
}
/* Not a tile. */
.sold li button {
  flex: none;
  width: 2.5rem;
  height: 2.5rem;
  min-height: 0;
  padding: 0;
  border-radius: 0.625rem;
  color: var(--paper);
}
.sold li.on {
  background: var(--over);
}
.sold div {
  flex: 1;
  min-width: 0;
  color: var(--paper);
  font-weight: 600;
}
.sold .soft {
  color: var(--soft);
  font-size: 0.875rem;
  font-weight: 500;
}
.sold strong {
  min-width: 1.5rem;
  color: var(--paper);
  text-align: center;
}
.bar {
  flex: 1;
  height: 0.75rem;
  margin-right: 1rem;
  overflow: hidden;
  border-radius: 0.75rem 0.1875rem;
  background: var(--press);
}
.bar i {
  display: block;
  height: 100%;
  background: var(--chosen);
  transform-origin: left;
  animation: cook linear both;
}
@keyframes cook {
  from {
    transform: scaleX(0);
  }
}
</style>
