<script setup lang="ts">
// Loot on both sides: the bag, and what is open.
import { ArrowLeft, ArrowRight } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { ask } from '@/host'
import type { LootGood, LootSide, LootView } from '@/messages'
import GoodPicture from '@/parts/Good.vue'
import Slide from '@/parts/Slide.vue'
import { tell } from '@/store'

const props = defineProps<{ loot: LootView }>()
type Side = 'bag' | 'there'
const SIDES: Side[] = ['bag', 'there']
const NUMBER = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 1 })
const kilos = (grams: number): string => NUMBER.format(Math.floor(grams / 100) / 10)
const grams = (s: LootSide): number => s.load.reduce((all, g) => all + g.n * g.grams, 0)
const filled = (s: LootSide): string => `${kilos(grams(s))} / ${kilos(s.room)} kg`
const price = (s: LootSide): number => s.load.reduce((all, g) => all + g.n * g.price, 0)
const other = (side: Side): Side => (side === 'bag' ? 'there' : 'bag')
const nothing = (side: Side): string => (side === 'there' ? 'Aucun butin ici.' : props.loot.bag.room ? 'Ton sac est vide.' : "Tu n'as pas de sac : le receleur en vend.")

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
function choose(side: Side, g: LootGood): void {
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
      <ul v-if="loot[s].load.length">
        <li v-for="g in loot[s].load" :key="g.what">
          <button :class="{ chosen: now?.side === s && now.good.what === g.what }" :title="g.name" @click="choose(s, g)" @dblclick="go">
            <b>×{{ NUMBER.format(g.n) }}</b>
            <GoodPicture :kind="g.kind" />
            <span class="name">{{ g.name }}</span>
            <span class="rounds">{{ kilos(g.n * g.grams) }} kg</span>
          </button>
        </li>
      </ul>
      <p v-else class="none soft">{{ nothing(s) }}</p>
      <p v-if="loot[s].load.length" class="worth soft">{{ NUMBER.format(price(loot[s])) }} $ chez le receleur</p>
    </section>
  </div>
  <p v-if="loot.more" class="more">{{ loot.more }}</p>
  <footer>
    <template v-if="now">
      <div class="what">
        <GoodPicture :kind="now.good.kind" />
        <p class="one-line">{{ now.good.name }}</p>
      </div>
      <Slide v-if="now.top > 1" class="many" label="Combien" :value="now.n" :min="1" :max="now.top" :says="(n) => NUMBER.format(n)" @set="(n) => (wanted = n)" />
      <button class="button main" :disabled="busy" @click="go">
        <template v-if="now.side === 'bag'">Ranger<ArrowRight size="1.25rem" /></template>
        <template v-else><ArrowLeft size="1.25rem" />Prendre</template>
      </button>
    </template>
    <p v-else class="soft hint">Double-clique sur un butin pour le changer de côté.</p>
    <button v-if="loot.bag.room && loot.take" class="button" :disabled="busy || !loot.there.load.length" @click="pour(true)">Remplir le sac</button>
    <button v-if="loot.bag.room" class="button" :disabled="busy || !loot.bag.load.length" @click="pour(false)">Tout ranger</button>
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
