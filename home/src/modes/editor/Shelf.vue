<script setup lang="ts">
// Below the picture: the tools always at hand, and what one builds and furnishes with.
import {
  BrickWall, Camera, ChevronDown, ChevronUp, DoorOpen, Hammer, History, LayoutDashboard, Lightbulb, MapPin, MousePointer2, PaintBucket, PaintRoller, Pipette, Scissors,
  Search, Sofa, Square, Star, X,
} from 'lucide-vue-next'
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { say } from '@/host'
import { CATEGORY, drawing } from '@/icons'
import { FLIGHTS, type Category, type Face, type Flight, type Thing, type Tool, type View } from '@/messages'
import Choice from '@/parts/Choice.vue'
import Slide from '@/parts/Slide.vue'
import Switch from '@/parts/Switch.vue'
import { byKey, favour, favourites, furnish, metres, open, picture, pictures, recent, search, set, stock, studio, take } from '@/store'
import { FLIGHT, LIGHTS, brush, hex, pot, potted, rgb, stairs, type Tab } from './brush'
import FlightDrawing from './Flight.vue'
import Opening from './Opening.vue'
import Preview from './Preview.vue'
import Rooms from './Rooms.vue'
import Steps from './Steps.vue'

const props = defineProps<{ view: View }>()
const shut = ref(false)

const TOOLS = [
  { kind: 'select', label: 'Choisir', key: 'H', icon: MousePointer2 },
  { kind: 'wall', label: 'Mur', key: 'B', icon: BrickWall },
  { kind: 'room', label: 'Pièce', key: 'N', icon: Square },
  { kind: 'cut', label: 'Couper un mur', key: 'X', icon: Scissors },
  { kind: 'stair', label: 'Escalier', key: '', icon: Steps },
  { kind: 'paint', label: 'Pot de peinture', key: 'P', icon: PaintBucket },
  { kind: 'remove', label: 'Démolir', key: 'K', icon: Hammer },
  { kind: 'pick', label: 'Pipette', key: 'E', icon: Pipette },
  { kind: 'entry', label: 'Arrivée', key: '', icon: MapPin },
] as const
function hold(kind: (typeof TOOLS)[number]['kind']): void {
  if (kind === 'paint') {
    ;[brush.tab, shut.value] = ['finishes', false]
    return pot(brush.of)
  }
  take(kind === 'stair' ? { kind, ...stairs } : kind === 'room' ? { kind, is: 'other' } : { kind })
}
/** The stairs in hand become these. */
function climb(to: { flight?: Flight; wide?: number }): void {
  Object.assign(stairs, to)
  take({ kind: 'stair', ...stairs })
}
const TABS: { id: Tab; label: string; icon: typeof Sofa }[] = [
  { id: 'furniture', label: 'Meubles', icon: Sofa },
  { id: 'openings', label: 'Portes et fenêtres', icon: DoorOpen },
  { id: 'finishes', label: 'Revêtements', icon: PaintRoller },
  { id: 'rooms', label: 'Pièces', icon: LayoutDashboard },
  { id: 'lights', label: 'Lumières', icon: Lightbulb },
]
function show(tab: Tab): void {
  brush.tab = tab
  brush.chosen = false
  shut.value = false
  // The pot comes with its shelf, and is put down with it.
  if (tab === 'finishes') pot(brush.of)
  else if (props.view.tool.kind === 'paint') take({ kind: 'select' })
}
// The shelf goes where the hand is (the eyedropper took something up). Only when it has something
// else: the game says all of the view again at each change of it.
watch(
  () => JSON.stringify(props.view.tool),
  () => {
    const t: Tool = props.view.tool
    if (t.kind === 'paint') potted(t.on, t.finish)
    else if (t.kind === 'room' && t.is !== 'other') brush.tab = 'rooms'
    else if (t.kind === 'opening') brush.tab = 'openings'
    else if (t.kind === 'light') brush.tab = 'lights'
    else if (t.kind === 'item') brush.tab = 'furniture'
    else if (t.kind === 'stair') [stairs.flight, stairs.wide] = [t.flight, t.wide]
  },
)
watch(
  () => props.view.chosen?.kind,
  () => (brush.chosen = false),
)

const text = ref('')
const at = ref<Category | 'loved' | 'recent'>('living')
/** Not those the game turned out not to have. */
const there = (t: Thing): boolean => pictures.get(t.key) !== null
const things = computed((): Thing[] => {
  if (text.value.trim()) return search(text.value).filter(there).slice(0, 240)
  const of = (keys: string[]): Thing[] => keys.map((k) => byKey.value.get(k)).filter((t) => !!t).filter(there)
  if (at.value === 'loved') return of(favourites.value)
  if (at.value === 'recent') return of(recent.value)
  return stock.value.objects.filter((o) => o.category === at.value && there(o))
})
// A photo is asked for when its card comes into view, or is about to.
const seen = new IntersectionObserver(
  (all) => {
    const keys = all.filter((e) => e.isIntersecting).map((e) => (e.target as HTMLElement).dataset.key ?? '')
    if (keys.length) picture(keys)
    all.forEach((e) => e.isIntersecting && seen.unobserve(e.target))
  },
  { rootMargin: '160px' },
)
onUnmounted(() => seen.disconnect())
const vWatched = { mounted: (e: HTMLElement) => seen.observe(e) }
const none = computed(() => {
  if (text.value.trim()) return `Rien ne s'appelle « ${text.value.trim()} ». Essaie un mot plus simple.`
  return at.value === 'loved' ? "Aucun favori. Touche l'étoile d'un meuble pour le garder ici." : 'Les derniers meubles posés seront ici.'
})
const list = ref<HTMLElement>()
watch([at, text], () => nextTick(() => list.value?.scrollTo(0, 0)))
function go(category: Category | 'loved' | 'recent'): void {
  text.value = ''
  at.value = category
}

const FACES: { is: Face; label: string }[] = [
  { is: 'wall', label: 'Murs' },
  { is: 'floor', label: 'Sol' },
  { is: 'ceiling', label: 'Plafond' },
]
const finishes = computed(() => {
  const kind = brush.of === 'walls' ? 'wall' : brush.of
  return stock.value.finishes.map((f, id) => ({ ...f, id })).filter((f) => f[kind])
})
const painted = computed(() => {
  const { tool, chosen: c } = props.view
  if (!brush.chosen) return tool.kind === 'paint' ? tool.finish : null
  if (c?.kind === 'wall' || c?.kind === 'stair') return c.finish
  if (c?.kind !== 'room') return null
  return brush.of === 'floor' ? c.floor : brush.of === 'ceiling' ? c.ceiling : c.walls
})
function paint(finish: number): void {
  if (!brush.chosen) return pot(brush.of, finish)
  set({ what: brush.of === 'walls' ? 'wall' : brush.of, finish })
}
const HOW: Record<Face, string> = {
  wall: 'Clique sur un mur : il change seul.',
  walls: 'Clique dans une pièce : tous ses murs changent.',
  floor: 'Clique dans une pièce : son sol change.',
  ceiling: "Clique dans une pièce. On ne voit pas le plafond d'ici : son nom s'affiche.",
}
const isOpening = (o: { hole: string; name: string; style: number; wide: number; sill: number }): boolean => {
  const { tool: t } = props.view
  return t.kind === 'opening' && t.hole === o.hole && t.style === o.style && t.wide === o.wide && t.sill === o.sill
}
const model = computed(() => {
  const { tool, chosen } = props.view
  return tool.kind === 'item' ? tool.model : chosen?.kind === 'item' ? chosen.model : ''
})
/** Shown large: what the pointer is on, else what is in hand or chosen, else the last of them. */
const over = ref<Thing | null>(null)
const large = ref<Thing | null>(null)
watch(
  () => over.value ?? byKey.value.get(model.value) ?? null,
  (t) => t && (large.value = t),
  { immediate: true },
)
const shown = computed(() => large.value ?? things.value[0] ?? null)
const missing = computed(() => studio.value.of - studio.value.done)
</script>

<template>
  <p v-if="view.hints.length" class="hints" :class="{ low: shut, aside: view.tool.kind === 'stair' || view.tool.kind === 'cut' }">
    <span v-for="h in view.hints" :key="h.key"><kbd>{{ h.key }}</kbd>{{ h.what }}</span>
  </p>
  <Transition name="pop">
    <section v-if="view.tool.kind === 'cut'" class="aid" :class="{ low: shut }" data-own>
      <h2>Couper un mur</h2>
      <p class="soft">Clique sur un mur : il devient deux murs, que tu déplaces l'un sans l'autre.</p>
    </section>
    <section v-else-if="view.tool.kind === 'stair'" class="aid" :class="{ low: shut }" data-own>
      <h2>Escalier</h2>
      <p class="soft">Choisis sa forme, puis clique dans une pièce pour le poser.</p>
      <div class="flights" role="radiogroup">
        <FlightDrawing v-for="f in FLIGHT" :key="f.is" :flight="f.is" :label="f.label" :on="view.tool.flight === f.is" @click="climb({ flight: f.is })" />
      </div>
      <Slide label="Largeur" :value="view.tool.wide" :min="FLIGHTS[0]" :max="FLIGHTS[1]" :step="5" :says="metres" @set="(wide) => climb({ wide })" />
    </section>
  </Transition>
  <div class="shelf" :class="{ shut }">
    <nav data-own>
      <button v-for="t in TABS" :key="t.id" :class="{ on: brush.tab === t.id && !shut }" @click="show(t.id)">
        <component :is="t.icon" size="1.25rem" />{{ t.label }}
      </button>
      <button class="fold" :title="shut ? 'Ouvrir' : 'Replier'" @click="shut = !shut"><component :is="shut ? ChevronUp : ChevronDown" size="1.25rem" /></button>
    </nav>
    <div class="board" data-own>
      <i class="rule" />
      <div class="tools">
        <button v-for="t in TOOLS" :key="t.kind" :class="{ on: view.tool.kind === t.kind }" @click="hold(t.kind)">
          <component :is="t.icon" size="1.5rem" /><span>{{ t.label }}</span><kbd v-if="t.key">{{ t.key }}</kbd>
        </button>
      </div>

      <div v-if="brush.tab === 'furniture'" class="goods">
        <div class="cats">
          <button :class="{ on: at === 'loved' && !text }" @click="go('loved')"><Star size="1.375rem" />Favoris</button>
          <button :class="{ on: at === 'recent' && !text }" @click="go('recent')"><History size="1.375rem" />Récents</button>
          <button v-for="c in stock.categories" :key="c.id" :class="{ on: at === c.id && !text }" @click="go(c.id)">
            <component :is="CATEGORY[c.id]" size="1.375rem" />{{ c.title }}
          </button>
          <button v-if="studio.of && missing > 0" class="shoot" title="Le jeu prend les photos qui manquent" @click="say('studio', { on: true })">
            <Camera size="1.375rem" />Photos
          </button>
          <label class="search">
            <Search size="1.125rem" />
            <input v-model="text" class="field" placeholder="Chercher" maxlength="40" @keydown.esc="text = ''" />
            <button v-if="text" title="Effacer" @click="text = ''"><X size="1.125rem" /></button>
          </label>
        </div>
        <div class="pieces">
          <p v-if="!things.length" class="none soft">{{ none }}</p>
          <ul v-else ref="list" class="grid things" @mouseleave="over = null">
            <li v-for="t in things" :key="t.key" v-watched :data-key="t.key" :class="{ on: t.key === model }" @mouseenter="over = t">
              <button class="thing" :title="t.name" @click="furnish(t)">
                <span class="photo" :class="{ bare: !pictures.get(t.key) }">
                  <img v-if="pictures.get(t.key)" :src="pictures.get(t.key) ?? ''" alt="" />
                  <component :is="drawing(t)" v-else size="2.25rem" />
                </span>
                <span class="called">{{ t.name.replace(/ (?=\d+$)/, '\u00a0') }}</span>
              </button>
              <button class="star" :class="{ loved: favourites.includes(t.key), light: pictures.get(t.key) }" title="Favori" @click="favour(t.key)"><Star size="1.125rem" /></button>
            </li>
          </ul>
          <Preview v-if="shown" :thing="shown" />
        </div>
      </div>

      <div v-else-if="brush.tab === 'openings'" class="goods">
        <p class="lead soft">Choisis un modèle, puis clique sur un mur : il se place tout seul dans son épaisseur.</p>
        <div class="grid openings">
          <Opening v-for="o in stock.openings" :key="o.name" :shape="o" :on="isOpening(o)" named @click="open(o)" />
        </div>
      </div>

      <div v-else-if="brush.tab === 'finishes'" class="goods">
        <div class="lead">
          <template v-if="!brush.chosen">
            <Choice :ways="FACES" :now="brush.of === 'walls' ? 'wall' : brush.of" @set="(of) => pot(of)" />
            <Switch v-if="brush.of === 'wall' || brush.of === 'walls'" label="Toute la pièce" :on="brush.of === 'walls'" @set="(on) => pot(on ? 'walls' : 'wall')" />
          </template>
          <h2 v-else-if="view.chosen?.kind === 'stair'">L'escalier choisi</h2>
          <h2 v-else>{{ brush.of === 'floor' ? 'Le sol' : brush.of === 'ceiling' ? 'Le plafond' : brush.of === 'walls' ? 'Les murs' : 'Le côté' }} de ce qui est choisi</h2>
          <p class="soft">{{ brush.chosen ? 'Il change dès que tu choisis.' : HOW[brush.of] }}</p>
        </div>
        <ul class="grid finishes">
          <li v-for="f in finishes" :key="f.id">
            <button class="finish" :class="{ on: painted === f.id }" :title="f.name" @click="paint(f.id)"><img :src="f.picture" alt="" /><span>{{ f.name }}</span></button>
          </li>
        </ul>
      </div>

      <Rooms v-else-if="brush.tab === 'rooms'" :view="view" />

      <div v-else class="goods">
        <p class="lead soft">Une lumière seule, sans lampe. Celles du catalogue éclairent déjà.</p>
        <ul class="grid lights">
          <li v-for="l in LIGHTS" :key="l.name">
            <button
              class="light"
              :class="{ on: view.tool.kind === 'light' && hex(view.tool.colour) === hex(l.colour) }"
              @click="take({ kind: 'light', colour: l.colour, power: 50, reach: 700 })"
            >
              <i :style="{ '--c': rgb(l.colour) }" />{{ l.name }}
            </button>
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>

<style scoped>
.shelf {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  transition: translate 220ms cubic-bezier(0.22, 1, 0.36, 1);
}
.shelf.shut {
  translate: 0 var(--shelf);
}
nav {
  display: flex;
  width: max-content;
  margin-left: 31.5rem;
}
nav button {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  height: 2.75rem;
  margin-right: -0.375rem;
  padding: 0 2rem 0 1.625rem;
  /* Leaning as the 7 does. */
  clip-path: polygon(calc(2.75rem * var(--slant)) 0, 100% 0, calc(100% - 2.75rem * var(--slant)) 100%, 0 100%);
  background: linear-gradient(180deg, rgb(12 35 80 / 95%), rgb(5 9 19 / 95%));
  color: var(--soft);
  font-weight: 650;
}
nav button:hover {
  color: var(--paper);
}
nav button.on {
  background: var(--chosen);
  color: var(--paper);
}
.board {
  position: relative;
  display: flex;
  gap: 1.5rem;
  height: var(--shelf);
  padding: 1.5rem 1.25rem 1rem;
  background: linear-gradient(170deg, rgb(12 35 80 / 97%), rgb(4 6 11 / 98%) 55%);
}
/* A rule, as on a drawing board: a mark each 10, a longer one each 100. */
.rule {
  position: absolute;
  inset: 0 0 auto;
  height: 0.75rem;
  background:
    repeating-linear-gradient(90deg, var(--sky) 0 0.125rem, transparent 0.125rem 6.25rem) 0 0 / 100% 0.75rem no-repeat,
    repeating-linear-gradient(90deg, rgb(124 196 255 / 45%) 0 0.0625rem, transparent 0.0625rem 0.625rem) 0 0 / 100% 0.375rem no-repeat;
  pointer-events: none;
}
.tools {
  flex: none;
  display: grid;
  grid-template: repeat(2, 1fr) / repeat(5, 1fr);
  gap: 0.5rem;
  width: 28.5rem;
}
.tools button {
  position: relative;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 0.375rem;
  padding: 0 0.25rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-weight: 600;
  line-height: 1.2;
}
.tools button:hover {
  background: var(--over);
}
.tools button.on {
  background: var(--chosen);
}
kbd {
  font: inherit;
  font-weight: 650;
}
.tools kbd {
  position: absolute;
  top: 0.4375rem;
  right: 0.625rem;
  font-size: 0.8125rem;
  opacity: 0.6;
}
.goods {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}
.cats {
  display: flex;
  gap: 0.125rem;
}
.cats > button {
  flex: 1 1 auto;
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 0.1875rem;
  min-width: 0;
  height: 3.5rem;
  padding: 0 0.375rem;
  border-radius: 0.625rem;
  color: var(--soft);
  font-size: 0.8125rem;
  font-weight: 600;
  white-space: nowrap;
}
.cats > button:hover {
  background: var(--press);
  color: var(--paper);
}
.cats > button.on {
  background: var(--over);
  color: var(--paper);
}
.cats > button.on svg {
  color: var(--sky);
}
.search {
  position: relative;
  flex: none;
  align-self: center;
  width: 12rem;
  margin-left: 0.5rem;
}
.search > svg {
  position: absolute;
  top: 0.875rem;
  left: 0.75rem;
  color: var(--soft);
}
.search .field {
  padding: 0 2.25rem;
}
.search button {
  position: absolute;
  top: 0.8125rem;
  right: 0.625rem;
}
.grid {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(7.5rem, 1fr));
  grid-auto-rows: 5.375rem;
  gap: 0.5rem;
  overflow-y: auto;
  padding-right: 0.5rem;
}
.grid li {
  position: relative;
  display: grid;
}
.pieces {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 1rem;
}
.things {
  grid-template-columns: repeat(auto-fill, minmax(7.25rem, 1fr));
  grid-auto-rows: 8.25rem;
}
.none {
  flex: 1;
}
.cats > .shoot {
  flex: none;
  padding: 0 0.625rem;
  background: var(--press);
  color: var(--sky);
}
.thing {
  overflow: hidden;
  display: flex;
  flex-direction: column;
  min-width: 0;
  border-radius: 0.75rem;
  background: var(--press);
}
.photo {
  flex: 1;
  min-height: 0;
  width: 100%;
  display: grid;
  place-items: center;
  background: var(--studio);
}
.photo.bare {
  background: none;
}
.photo img {
  width: 100%;
  height: 100%;
  min-height: 0;
  object-fit: contain;
}
.thing svg {
  color: var(--sky);
  stroke-width: 1.4;
}
.called {
  align-self: center;
  margin: 0.3125rem 0.375rem 0.375rem;
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  font-size: 0.8125rem;
  font-weight: 600;
  line-height: 1.2;
  text-align: center;
}
.thing:hover {
  background: var(--over);
}
li.on .thing {
  background: var(--chosen);
}
li.on .thing svg {
  color: var(--paper);
}
.star {
  position: absolute;
  top: 0.375rem;
  right: 0.375rem;
  opacity: 0;
}
li:hover .star,
.star.loved {
  opacity: 1;
}
.star.light svg {
  color: #2a4a80;
}
.star.loved svg {
  fill: var(--sky);
  color: var(--sky);
}
.star.loved.light svg {
  fill: var(--blue);
  color: var(--blue);
}
.none {
  padding: 2rem 0.5rem;
}
.lead {
  display: flex;
  align-items: center;
  gap: 1rem;
  min-height: 2.75rem;
}
.openings {
  grid-template-columns: repeat(12, 1fr);
  grid-auto-rows: 13rem;
}
.finishes {
  grid-template-columns: repeat(auto-fill, minmax(8.5rem, 1fr));
}
.finish {
  position: relative;
  overflow: hidden;
  border-radius: 0.75rem;
}
.finish img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.finish span {
  position: absolute;
  inset: auto 0 0;
  padding: 1.25rem 0.625rem 0.4375rem;
  background: linear-gradient(transparent, rgb(4 6 11 / 88%) 60%);
  font-size: 0.8125rem;
  font-weight: 600;
  line-height: 1.2;
  text-align: left;
}
.finish.on {
  outline: 0.1875rem solid var(--sky);
  outline-offset: -0.1875rem;
}
.lights {
  grid-template-columns: repeat(12, 1fr);
  grid-auto-rows: 11rem;
}
.light {
  display: grid;
  align-content: center;
  justify-items: center;
  gap: 0.75rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-size: 0.875rem;
  font-weight: 600;
}
.light:hover {
  background: var(--over);
}
.light.on {
  background: var(--chosen);
}
.light i {
  width: 3.25rem;
  height: 3.25rem;
  border-radius: 50%;
  background: radial-gradient(circle, #fff 8%, var(--c) 45%, transparent 72%);
}
.hints {
  position: absolute;
  left: 1.25rem;
  bottom: calc(var(--shelf) + 3.75rem);
  display: flex;
  gap: 1.125rem;
  padding: 0.4375rem 1rem;
  border-radius: 0.75rem;
  background: rgb(4 6 11 / 72%);
  font-size: 0.9375rem;
  pointer-events: none;
}
.hints.low {
  bottom: 3.75rem;
}
.hints.aside {
  left: 27.25rem;
}
.aid {
  position: absolute;
  left: 1.25rem;
  bottom: calc(var(--shelf) + 0.75rem);
  width: 24.75rem;
  padding: 1.25rem;
  border-radius: 1rem;
  background: var(--panel);
}
.aid.low {
  bottom: 0.75rem;
}
.flights {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 0.5rem;
  margin: 0.875rem 0 1rem;
}
.hints span {
  display: flex;
  align-items: center;
  gap: 0.4375rem;
  white-space: nowrap;
}
.hints kbd {
  color: var(--sky);
}
</style>
