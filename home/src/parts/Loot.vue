<script setup lang="ts">
// Loot on both sides: the bag, and what is open.
import { ArrowLeft, ArrowRight } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { ask } from '@/host'
import type { LootGood, LootSack, LootSide, LootView } from '@/messages'
import GoodPicture from '@/parts/Good.vue'
import Slide from '@/parts/Slide.vue'
import { tell } from '@/store'

const props = defineProps<{ loot: LootView }>()
type Side = 'bag' | 'there'
const SIDES: Side[] = ['bag', 'there']
const NUMBER = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 1 })
const kilos = (grams: number): string => NUMBER.format(Math.floor(grams / 100) / 10)
const weigh = (load: LootGood[]): number => load.reduce((all, g) => all + g.n * g.grams, 0)
const sacks = computed(() => props.loot.sacks ?? [])
/** The bags put there count, with what is in them. */
const grams = (s: LootSide): number => weigh(s.load) + (s === props.loot.there ? sacks.value.reduce((all, b) => all + weigh(b.load), 0) : 0)
const filled = (s: LootSide): string => `${kilos(grams(s))} / ${kilos(s.room)} kg`
const worth = (load: LootGood[]): number => load.reduce((all, g) => all + g.n * g.price, 0)
const price = (s: LootSide): number => worth(s.load) + (s === props.loot.there ? sacks.value.reduce((all, b) => all + worth(b.load), 0) : 0)
const other = (side: Side): Side => (side === 'bag' ? 'there' : 'bag')
const nothing = (side: Side): string => {
  if (side === 'there') return 'Aucun butin ici.'
  if (props.loot.bag.room) return 'Ton sac est vide.'
  return sacks.value.length ? 'Tu n\'as pas de sac sur le dos.' : "Tu n'as pas de sac : Yasmani en vend."
}

const chosen = ref<{ side: Side; what: string } | null>(null)
const wanted = ref(1)
/** How many of it the other side still takes. */
const most = (side: Side, g: LootGood): number => {
  const to = props.loot[other(side)]
  return Math.max(0, Math.min(g.n, Math.floor((to.room - grams(to)) / g.grams)))
}
const now = computed(() => {
  const c = chosen.value
  const good = c && props.loot[c.side].load.find((g) => g.what === c.what)
  if (!c || !good) return null
  const top = most(c.side, good)
  return { side: c.side, good, top, n: Math.min(wanted.value, top), may: c.side === 'bag' || props.loot.take }
})
/** One of the bags put there, chosen instead of a good. */
const bag = ref(0)
const sack = computed(() => sacks.value.find((b) => b.id === bag.value) ?? null)
const holds = (b: LootSack): string => (b.load.length ? `${kilos(weigh(b.load))} kg` : 'Vide')
const inside = (b: LootSack): string => (b.load.length ? b.load.map((g) => `${NUMBER.format(g.n)} × ${g.name}`).join(', ') : 'Rien dedans')
function pick(b: LootSack): void {
  chosen.value = null
  bag.value = b.id
}

function choose(side: Side, g: LootGood): void {
  bag.value = 0
  chosen.value = { side, what: g.what }
  wanted.value = most(side, g)
}

const busy = ref(false)
async function run(what: () => Promise<null>): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    await what()
  } catch (e) {
    const why = (e as Error).message
    tell(`${why[0].toUpperCase()}${why.slice(1)}${/[.!?…]$/.test(why) ? '' : '.'}`)
  }
  busy.value = false
}
function go(): void {
  const w = now.value
  if (!w) return
  if (!w.may) return tell("Ton rôle dans le groupe ne permet pas d'en sortir du butin.")
  if (!w.n) return tell(w.side === 'bag' ? "Il n'y a plus de place ici." : props.loot.bag.room ? 'Ton sac est plein.' : 'Il te faut un sac pour porter du butin.')
  void run(() => ask('loot.move', { what: w.good.what, n: w.n, take: w.side === 'there' }))
}
function wear(): void {
  const b = sack.value
  if (!b) return
  if (!props.loot.take) return tell("Ton rôle dans le groupe ne permet pas d'en sortir un sac.")
  if (props.loot.bag.room) return tell("Tu as déjà un sac sur le dos : range-le d'abord.")
  void run(() => ask('loot.wear', { id: b.id }))
}
const empty = (): void => void (sack.value && run(() => ask('loot.empty', { id: sack.value!.id })))
const lay = (): void => void run(() => ask('loot.lay', {}))
const pour = (take: boolean): void => void run(() => ask('loot.pour', { take }))
</script>

<template>
  <div class="sides">
    <section v-for="s in SIDES" :key="s">
      <header>
        <h2>{{ loot[s].name }}</h2>
        <span v-if="loot[s].room" class="soft">{{ filled(loot[s]) }}</span>
        <i v-if="loot[s].room" :style="{ '--part': Math.min(1, grams(loot[s]) / loot[s].room) }" />
      </header>
      <ul v-if="loot[s].load.length || (s === 'there' && sacks.length)">
        <template v-if="s === 'there'">
          <li v-for="b in sacks" :key="b.id">
            <button class="sack" :class="{ chosen: sack?.id === b.id }" :title="inside(b)" @click="pick(b)" @dblclick="wear">
              <GoodPicture kind="bag" :name="b.name" :photo="b.photo" />
              <span class="name">{{ b.name }}</span>
              <span class="rounds">{{ holds(b) }}</span>
            </button>
          </li>
        </template>
        <li v-for="g in loot[s].load" :key="g.what">
          <button :class="{ chosen: now?.side === s && now.good.what === g.what }" :title="g.name" @click="choose(s, g)" @dblclick="go">
            <b>×{{ NUMBER.format(g.n) }}</b>
            <GoodPicture :kind="g.kind" :name="g.name" :photo="g.photo" />
            <span class="name">{{ g.name }}</span>
            <span class="rounds">{{ kilos(g.n * g.grams) }} kg</span>
          </button>
        </li>
      </ul>
      <p v-else class="none soft">{{ nothing(s) }}</p>
      <p v-if="price(loot[s])" class="worth soft">{{ NUMBER.format(price(loot[s])) }} $ en livraison</p>
    </section>
  </div>
  <p v-if="loot.more" class="more">{{ loot.more }}</p>
  <footer>
    <template v-if="now">
      <div class="what">
        <GoodPicture :kind="now.good.kind" :name="now.good.name" :photo="now.good.photo" />
        <p class="one-line">{{ now.good.name }}</p>
      </div>
      <Slide v-if="now.top > 1" class="many" label="Combien" :value="now.n" :min="1" :max="now.top" :says="(n) => NUMBER.format(n)" @set="(n) => (wanted = n)" />
      <button class="button main" :disabled="busy" @click="go">
        <template v-if="now.side === 'bag'">Ranger<ArrowRight size="1.25rem" /></template>
        <template v-else><ArrowLeft size="1.25rem" />Prendre</template>
      </button>
    </template>
    <template v-else-if="sack">
      <div class="what">
        <GoodPicture kind="bag" :name="sack.name" :photo="sack.photo" />
        <div>
          <p class="one-line">{{ sack.name }}</p>
          <span class="soft one-line">{{ inside(sack) }}</span>
        </div>
      </div>
      <button v-if="sack.load.length" class="button" :disabled="busy" @click="empty">Vider ici</button>
      <button class="button main" :disabled="busy" @click="wear"><ArrowLeft size="1.25rem" />Mettre sur le dos</button>
    </template>
    <p v-else class="soft hint">Double-clique sur un butin pour le changer de côté.</p>
    <button v-if="loot.wears && !sack" class="button" :disabled="busy" @click="lay">Ranger le sac ici</button>
    <button v-if="loot.bag.room && loot.take && !now && !sack" class="button" :disabled="busy || !loot.there.load.length" @click="pour(true)">Remplir le sac</button>
    <button v-if="loot.bag.room && !now && !sack" class="button" :disabled="busy || !loot.bag.load.length" @click="pour(false)">Tout ranger</button>
  </footer>
</template>

<style scoped src="./sides.css"></style>
<style scoped>
header {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: baseline;
  gap: 0.625rem 1rem;
  padding-right: 0.5rem;
}
i {
  grid-column: 1 / -1;
  height: 0.375rem;
  border-radius: 1rem;
  background: linear-gradient(90deg, #2b86ff, #7cc4ff) 0 / calc(var(--part) * 100%) 100% no-repeat, rgb(124 180 255 / 18%);
}
/* A bag is not one more good. */
.sack {
  box-shadow: inset 0 0 0 0.09375rem rgb(124 180 255 / 45%);
}
.what > div {
  display: grid;
  gap: 0.25rem;
  min-width: 0;
}
.worth {
  margin-top: auto;
  padding: 0 0.5rem 0.5rem 0;
}
.more {
  color: var(--sky);
}
.hint {
  flex: 1;
}
</style>
