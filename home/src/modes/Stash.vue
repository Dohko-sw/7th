<script setup lang="ts">
import { ArrowLeft, ArrowRight, Search } from 'lucide-vue-next'
import { computed, onUnmounted, reactive, ref } from 'vue'
import { ask, say } from '@/host'
import type { Good, Stash } from '@/messages'
import Choice from '@/parts/Choice.vue'
import GoodPicture from '@/parts/Good.vue'
import Sheet from '@/parts/Sheet.vue'
import Slide from '@/parts/Slide.vue'
import { plain, tell } from '@/store'

type Side = 'me' | 'there'
type Filter = 'all' | 'arms' | 'ammo' | 'food' | 'rest'
const props = defineProps<{ stash: Stash }>()

/** As many of one thing as the game counts on somebody. */
const MOST_CARRIED = 9_999
/** Under so many things one sees them all. */
const MANY = 14
const NUMBER = new Intl.NumberFormat('fr-FR')

const of = (g: Good): Filter => (g.weapon ? 'arms' : g.kind === 'ammo' || g.kind === 'food' ? g.kind : 'rest')
const keyOf = (side: Side, g: Good): string => `${side}:${g.weapon ? `w${g.hash}${side === 'there' ? `:${g.rounds}` : ''}` : g.hash}`

const text = ref('')
const filter = ref<Filter>('all')
const FILTERS: { is: Filter; label: string }[] = [
  { is: 'all', label: 'Tout' },
  { is: 'arms', label: 'Armes' },
  { is: 'ammo', label: 'Munitions' },
  { is: 'food', label: 'Nourriture' },
  { is: 'rest', label: 'Autres' },
]
const many = computed(() => props.stash.me.length + props.stash.there.length > MANY)
const ORDER: Filter[] = ['arms', 'ammo', 'food', 'rest']
const sorted = (all: Good[]): Good[] =>
  [...all].sort((a, b) => ORDER.indexOf(of(a)) - ORDER.indexOf(of(b)) || a.name.localeCompare(b.name, 'fr') || (b.rounds ?? 0) - (a.rounds ?? 0))
const all = computed(() => ({ me: sorted(props.stash.me), there: sorted(props.stash.there) }))
const shown = computed(() => {
  const words = many.value ? plain(text.value).split(/\s+/).filter(Boolean) : []
  const kind = many.value ? filter.value : 'all'
  const fits = (g: Good): boolean => (kind === 'all' || of(g) === kind) && (!words.length || words.every((w) => plain(g.name).includes(w)))
  return { me: all.value.me.filter(fits), there: all.value.there.filter(fits) }
})
const SIDES: { is: Side; title: string }[] = [
  { is: 'me', title: 'Sur toi' },
  { is: 'there', title: 'Stockage' },
]
const nothing = (side: Side): string => {
  if (all.value[side].length) return 'Rien ne correspond à ta recherche.'
  return side === 'me' ? "Tu n'as rien sur toi." : props.stash.whole ? 'Rien ici pour le moment.' : 'Un instant…'
}

const rounds = (g: Good): string => {
  if (g.rounds === null) return ''
  if (g.kind === 'thrown') return `×${NUMBER.format(g.rounds)}`
  return g.rounds ? `${NUMBER.format(g.rounds)} ${g.rounds > 1 ? 'balles' : 'balle'}` : 'Vide'
}
const count = (g: Good): string => (g.n > 1 ? `×${NUMBER.format(g.n)}` : '')

const find = (key: string): { side: Side; good: Good } | undefined => {
  if (!key) return
  const side = key.slice(0, key.indexOf(':')) as Side
  const good = props.stash[side].find((g) => keyOf(side, g) === key)
  return good && { side, good }
}
const carried = (g: Good): number => props.stash.me.find((m) => !m.weapon && m.hash === g.hash)?.n ?? 0
/** How many of it can be moved at once. */
const most = (side: Side, g: Good): number => (g.weapon ? 1 : side === 'me' ? g.n : Math.max(1, Math.min(g.n, MOST_CARRIED - carried(g))))

const chosen = ref('')
const wanted = ref(1)
const now = computed(() => {
  const f = find(chosen.value)
  if (!f) return null
  const top = most(f.side, f.good)
  // Of a weapon one has already, only the rounds are taken.
  const again = f.side === 'there' && f.good.weapon && props.stash.me.some((m) => m.weapon && m.hash === f.good.hash)
  return { ...f, top, n: Math.min(wanted.value, top), again, may: f.side === 'me' || props.stash.take }
})
function choose(side: Side, g: Good): void {
  chosen.value = keyOf(side, g)
  wanted.value = most(side, g)
}
const steps = computed(() => {
  const top = now.value?.top ?? 1
  const ways = [{ label: '1', n: 1 }, { label: 'Moitié', n: Math.ceil(top / 2) }, { label: 'Tout', n: top }]
  return ways.filter((w, i) => ways.findIndex((o) => o.n === w.n) === i || w.label === 'Tout').filter((w) => top > 1 && (w.n < top || w.label === 'Tout'))
})

/** One goes after the other: the game does one exchange at a time. */
const queue = reactive<{ key: string; n: number }[]>([])
const busy = computed(() => new Set(queue.map((q) => q.key)))
let gone = false
onUnmounted(() => (gone = true))
async function move(key: string, n: number): Promise<void> {
  const f = find(key)
  if (!f) return
  if (f.side === 'there' && !props.stash.take) return tell("Ton rôle dans le groupe ne permet pas d'en sortir des affaires.")
  if (!f.good.weapon && busy.value.has(key)) return
  if (queue.push({ key, n }) > 1) return
  while (queue.length && !gone) {
    const next = queue[0]
    const is = find(next.key)
    try {
      if (is) await run(is.side, is.good, Math.min(next.n, most(is.side, is.good)))
    } catch (e) {
      const why = (e as Error).message
      tell(`${why[0].toUpperCase()}${why.slice(1)}${/[.!?…]$/.test(why) ? '' : '.'}`)
    }
    queue.shift()
  }
}
function run(side: Side, g: Good, n: number): Promise<null> {
  if (side === 'me') return ask('stash.put', g.weapon ? { weapon: g.hash } : { item: g.hash, n })
  return ask('stash.take', g.weapon ? { id: g.id } : { item: g.hash, n })
}
const go = (): void => void (now.value && move(chosen.value, now.value.n))

// A thing is pressed, then pressed again soon, or pulled to the other side.
const pulled = ref<{ side: Side; good: Good; x: number; y: number } | null>(null)
const over = ref<Side | null>(null)
let down: { side: Side; good: Good; x: number; y: number } | null = null
let last = { key: '', at: 0 }
function press(e: PointerEvent, side: Side, good: Good): void {
  if (e.button) return
  if (chosen.value !== keyOf(side, good)) choose(side, good)
  down = { side, good, x: e.clientX, y: e.clientY }
}
function pull(e: PointerEvent): void {
  if (!down) return
  if (!pulled.value && Math.hypot(e.clientX - down.x, e.clientY - down.y) < 8) return
  pulled.value = { ...down, x: e.clientX, y: e.clientY }
  const at = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-side]')?.dataset.side
  over.value = at && at !== down.side ? (at as Side) : null
}
function drop(): void {
  if (!down) return
  const key = keyOf(down.side, down.good)
  const at = performance.now()
  if (pulled.value) {
    if (over.value) go()
    last = { key: '', at: 0 }
  } else if (last.key === key && at - last.at < 400) {
    go()
    last = { key: '', at: 0 }
  } else last = { key, at }
  stop()
}
function stop(): void {
  down = pulled.value = over.value = null
}
addEventListener('pointermove', pull)
addEventListener('pointerup', drop)
addEventListener('pointercancel', stop)
onUnmounted(() => {
  removeEventListener('pointermove', pull)
  removeEventListener('pointerup', drop)
  removeEventListener('pointercancel', stop)
})
</script>

<template>
  <Sheet :title="stash.name" wide="min(84rem, calc(100% - 6rem))" @close="say('ui.close', {})">
    <div v-if="many" class="find">
      <label><Search size="1.25rem" /><input v-model="text" class="field" maxlength="40" placeholder="Chercher" /></label>
      <Choice :ways="FILTERS" :now="filter" @set="filter = $event" />
    </div>
    <div class="sides">
      <section v-for="s in SIDES" :key="s.is" :data-side="s.is" :class="{ over: over === s.is }">
        <h2>{{ s.title }}</h2>
        <ul v-if="shown[s.is].length">
          <li v-for="g in shown[s.is]" :key="keyOf(s.is, g)">
            <button
              :class="{ chosen: chosen === keyOf(s.is, g), busy: busy.has(keyOf(s.is, g)) }"
              :title="g.name"
              @pointerdown="press($event, s.is, g)"
              @keydown.enter="choose(s.is, g)"
            >
              <b v-if="count(g)">{{ count(g) }}</b>
              <GoodPicture :kind="g.kind" />
              <span class="name" :class="{ long: !g.weapon }">{{ g.name }}</span>
              <span v-if="g.weapon && rounds(g)" class="rounds">{{ rounds(g) }}</span>
            </button>
          </li>
        </ul>
        <p v-else class="none soft">{{ nothing(s.is) }}</p>
      </section>
    </div>
    <footer>
      <template v-if="now">
        <div class="what">
          <GoodPicture :kind="now.good.kind" />
          <p class="one-line">{{ now.good.name }}</p>
        </div>
        <template v-if="now.top > 1">
          <button v-for="w in steps" :key="w.label" class="button" @click="wanted = w.n">{{ w.label }}</button>
          <Slide class="many" label="Combien" :value="now.n" :min="1" :max="now.top" :says="(n) => NUMBER.format(n)" @set="(n) => (wanted = n)" />
        </template>
        <p v-if="!now.may" class="soft">Ton rôle dans le groupe ne permet pas d'en sortir des affaires.</p>
        <button v-else class="button main" :disabled="busy.has(chosen)" @click="go">
          <template v-if="now.side === 'me'">Ranger<ArrowRight size="1.25rem" /></template>
          <template v-else><ArrowLeft size="1.25rem" />{{ now.again ? 'Prendre ses balles' : 'Prendre' }}</template>
        </button>
      </template>
      <p v-else-if="stash.me.length || stash.there.length" class="soft">Double-clique sur une affaire, ou glisse-la de l'autre côté.</p>
    </footer>
    <Teleport to="body">
      <div v-if="pulled" class="pulled" :style="{ left: `${pulled.x}px`, top: `${pulled.y}px` }"><GoodPicture :kind="pulled.good.kind" /></div>
    </Teleport>
  </Sheet>
</template>

<style scoped>
.find {
  display: flex;
  gap: 1rem;
}
.find label {
  position: relative;
  flex: 1;
}
.find svg {
  position: absolute;
  top: 0.8125rem;
  left: 0.875rem;
  color: var(--soft);
}
.find .field {
  padding-left: 2.75rem;
}
.sides {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 1.25rem;
  height: 34rem;
  min-height: 0;
}
.sides section {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  min-width: 0;
  min-height: 0;
  padding: 1rem 0.5rem 0.5rem 1rem;
  border-radius: 1rem;
  background: rgb(0 0 0 / 28%);
}
.sides section.over {
  box-shadow: inset 0 0 0 0.125rem var(--sky);
}
.sides ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(7.75rem, 1fr));
  align-content: start;
  gap: 0.5rem;
  padding: 0.125rem 0.5rem 0.5rem 0.125rem;
  overflow-y: scroll;
}
li {
  content-visibility: auto;
  contain-intrinsic-size: auto 8.5rem;
}
li button {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.25rem;
  width: 100%;
  height: 8.5rem;
  padding: 1.5rem 0.5rem 0.5rem;
  border-radius: 0.75rem;
  background: var(--press);
  color: var(--sky);
  touch-action: none;
}
li button:hover {
  background: var(--over);
}
li button.chosen {
  background: var(--chosen);
  color: var(--paper);
}
li button.busy {
  opacity: 0.45;
}
b {
  position: absolute;
  top: 0.375rem;
  right: 0.5rem;
  color: var(--paper);
  font-size: 0.875rem;
  font-weight: 700;
}
.name {
  display: -webkit-box;
  overflow: hidden;
  margin-top: 0.25rem;
  color: var(--paper);
  font-size: 0.875rem;
  line-height: 1.2;
  text-align: center;
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}
/* The end tells many of them apart. */
.name.long {
  -webkit-line-clamp: 3;
}
.rounds {
  margin-top: auto;
  color: var(--soft);
  font-size: 0.8125rem;
}
.chosen .rounds {
  color: var(--paper);
}
.none {
  margin: auto;
}
footer {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  min-height: 3.5rem;
  /* Clear of the cut corner. */
  padding-right: 2rem;
}
.what {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 0.875rem;
  min-width: 0;
  color: var(--sky);
}
.what p {
  color: var(--paper);
  font-size: 1.125rem;
  font-weight: 650;
}
.many {
  width: 18rem;
  margin: 0 0.75rem;
}
.main {
  min-width: 9rem;
}
.pulled {
  position: fixed;
  z-index: 9;
  display: grid;
  place-items: center;
  width: 6.5rem;
  height: 5rem;
  translate: -50% -50%;
  border-radius: 0.75rem;
  background: var(--chosen);
  pointer-events: none;
}
</style>
