<script setup lang="ts">
// Below the picture: the tools always at hand, and what one builds and furnishes with.
import {
  BrickWall, Camera, ChevronDown, ChevronUp, DoorOpen, Grid2x2, Hammer, History, LayoutDashboard, Lightbulb, MapPin, MousePointer2, Package, PaintBucket, PaintRoller, PanelTop, PersonStanding, Pipette, RotateCcw, Scissors,
  Search, Sofa, Square, Star, X,
} from 'lucide-vue-next'
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { say } from '@/host'
import { CATEGORY, drawing } from '@/icons'
import { FLIGHTS, type Category, type Face, type Flight, type Hole, type Style, type Thing, type Tool, type View } from '@/messages'
import Choice from '@/parts/Choice.vue'
import Slide from '@/parts/Slide.vue'
import Switch from '@/parts/Switch.vue'
import { act, byKey, favour, favourites, furnish, metres, open, picture, pictures, recent, search, set, stock, studio, take } from '@/store'
import { CUTS, FLIGHT, LIGHTS, brush, coat, cutting, hex, lay, pot, potted, raise, rgb, stairs, surface, way, zone, type Tab } from './brush'
import FlightDrawing from './Flight.vue'
import Opening from './Opening.vue'
import Preview from './Preview.vue'
import Ceiling from './Ceiling.vue'
import CutDrawing from './CutDrawing.vue'
import Mezzanine from './Mezzanine.vue'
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
  { kind: 'hollow', label: 'Mezzanine', key: '', icon: Mezzanine },
  { kind: 'paint', label: 'Pot de peinture', key: 'P', icon: PaintBucket },
  { kind: 'zone', label: 'Zone de sol', key: '', icon: Grid2x2 },
  { kind: 'remove', label: 'Démolir', key: 'K', icon: Hammer },
  { kind: 'pick', label: 'Pipette', key: 'E', icon: Pipette },
  { kind: 'entry', label: 'Arrivée', key: '', icon: MapPin },
  { kind: 'stash', label: 'Point de stockage', key: '', icon: Package },
] as const
function hold(kind: (typeof TOOLS)[number]['kind']): void {
  if (kind === 'paint') {
    ;[brush.tab, shut.value] = ['finishes', false]
    return pot(brush.of)
  }
  if (kind === 'zone') {
    ;[brush.tab, shut.value] = ['finishes', false]
    return lay()
  }
  if (kind === 'hollow') {
    // On the ground there is nothing to cut: it is made whole, or the one above is cut.
    if (props.view.storey) return hollow()
    if (props.view.storeys === 1) return void (raise.what = 'mezzanine')
    act({ do: 'storey', to: 1 })
    return hollow()
  }
  take(kind === 'stair' ? { kind, ...stairs } : kind === 'room' ? { kind, is: 'other' } : { kind })
}
/** The hole in hand becomes this. */
function hollow(cut = cutting.cut): void {
  cutting.cut = cut
  take({ kind: 'hollow', layer: 'void', cut })
}
/** The stairs in hand become these. */
function climb(to: { flight?: Flight; wide?: number; ladder?: boolean }): void {
  Object.assign(stairs, to)
  take({ kind: 'stair', ...stairs })
}
const TABS: { id: Tab; label: string; icon: typeof Sofa }[] = [
  { id: 'furniture', label: 'Meubles', icon: Sofa },
  { id: 'openings', label: 'Portes et fenêtres', icon: DoorOpen },
  { id: 'finishes', label: 'Revêtements', icon: PaintRoller },
  { id: 'ceiling', label: 'Plafond', icon: PanelTop },
  { id: 'rooms', label: 'Pièces', icon: LayoutDashboard },
  { id: 'lights', label: 'Lumières', icon: Lightbulb },
]
function show(tab: Tab): void {
  brush.tab = tab
  brush.chosen = false
  shut.value = false
  // The pot comes with its shelf, and is put down with it.
  if (tab !== 'finishes') {
    if (props.view.tool.kind === 'paint' || zoned.value) take({ kind: 'select' })
  } else if (!zoned.value) pot(brush.of)
  if (tab === 'ceiling') act({ do: 'under', on: true })
  else if (props.view.under && tab !== 'finishes') act({ do: 'under', on: false })
}
// The shelf goes where the hand is (the eyedropper took something up). Only when it has something
// else: the game says all of the view again at each change of it.
watch(
  () => JSON.stringify(props.view.tool),
  () => {
    const t: Tool = props.view.tool
    if (t.kind === 'paint') {
      const kept = brush.tab === 'ceiling' && t.on === 'ceiling'
      potted(t.on, t.finish, t.turn ?? 0)
      if (kept) brush.tab = 'ceiling'
    }
    else if (t.kind === 'hollow' && t.layer === 'zone') [zone.cut, way.floor, brush.of, brush.chosen] = [t.cut, t.turn ?? 0, 'floor', false]
    else if (t.kind === 'hollow') {
      cutting.cut = t.cut
      if (t.layer === 'ceiling') brush.tab = 'ceiling'
    }
    else if (t.kind === 'room' && t.is !== 'other') brush.tab = 'rooms'
    else if (t.kind === 'opening') {
      ;[brush.tab, hole.value] = ['openings', t.hole]
      if (t.leaf !== undefined) coat.leaf = t.leaf
      if (t.frame !== undefined) coat.frame = t.frame
    }
    else if (t.kind === 'light') brush.tab = 'lights'
    else if (t.kind === 'item') brush.tab = 'furniture'
    else if (t.kind === 'stair') [stairs.flight, stairs.wide, stairs.ladder] = [t.flight, t.wide, t.ladder]
  },
)
watch(
  () => props.view.chosen?.kind,
  // A zone just drawn is what the finishes shown are for.
  () => {
    const c = props.view.chosen
    brush.chosen = brush.tab === 'finishes' && brush.of === 'floor' && c?.kind === 'hollow' && c.layer === 'zone'
  },
)

/** The kind of openings shown, and which of their finishes is chosen beside them. */
const hole = ref<Hole>('door')
const side = ref<'leaf' | 'frame'>('leaf')
const HOLES: { is: Hole; label: string }[] = [
  { is: 'door', label: 'Portes' },
  { is: 'window', label: 'Fenêtres' },
  { is: 'arch', label: 'Passages' },
]
const SIDES: { is: 'leaf' | 'frame'; label: string }[] = [
  { is: 'leaf', label: 'Porte' },
  { is: 'frame', label: 'Cadre' },
]
const shapes = computed(() => stock.value.openings.filter((o) => o.hole === hole.value))
const coats = computed(() => stock.value.finishes.map((f, id) => ({ ...f, id })).filter((f) => f.door))
/** Which of the two is being chosen: a window only has a frame. */
const now = computed(() => (hole.value === 'window' ? 'frame' : side.value))
function dress(finish: number): void {
  coat[now.value] = finish
  // What is in hand changes too.
  const { tool } = props.view
  const same = tool.kind === 'opening' && stock.value.openings.find((o) => isOpening(o))
  if (same) open(same, coat)
}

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
  { is: 'leaf', label: 'Portes' },
  { is: 'frame', label: 'Cadres' },
]
const finishes = computed(() => {
  const kind = brush.of === 'walls' ? 'wall' : brush.of === 'leaf' || brush.of === 'frame' ? 'door' : brush.of
  return stock.value.finishes.map((f, id) => ({ ...f, id })).filter((f) => f[kind])
})
const painted = computed(() => {
  const { tool, chosen: c } = props.view
  if (!brush.chosen) return tool.kind === 'paint' || tool.kind === 'hollow' ? tool.finish : null
  if (c?.kind === 'wall' || c?.kind === 'stair') return c.finish
  if (c?.kind === 'hollow') return c.finish
  if (c?.kind === 'opening') return brush.of === 'leaf' ? c.leaf : c.frame
  if (c?.kind !== 'room') return null
  return brush.of === 'floor' ? c.floor : brush.of === 'ceiling' ? c.ceiling : c.walls
})
function paint(finish: number): void {
  if (!brush.chosen) return zoned.value ? lay({ finish }) : pot(brush.of, finish)
  set({ what: brush.of === 'walls' ? 'wall' : brush.of, finish })
}
const HOW: Record<Face, string> = {
  wall: 'Clique sur un mur : il change seul.',
  walls: 'Clique dans une pièce : tous ses murs changent.',
  floor: 'Clique dans une pièce ou une zone : son sol change.',
  ceiling: 'Clique dans une pièce : son plafond change. Une découpe a le sien.',
  leaf: 'Clique sur une porte : elle change.',
  frame: 'Clique sur une porte ou une fenêtre : son cadre change.',
}
const isOpening = (o: Style): boolean => {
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
const mezzanine = computed(() => props.view.tool.kind === 'hollow' && props.view.tool.layer === 'void')
const zoned = computed(() => props.view.tool.kind === 'hollow' && props.view.tool.layer === 'zone')
/** How much the picture of the finish shown is turned; a door has no other way. */
const goes = computed((): number | null => {
  const c = props.view.chosen
  if (brush.of === 'leaf' || brush.of === 'frame') return null
  if (!brush.chosen) return way[surface(brush.of)]
  if (c?.kind === 'wall' || c?.kind === 'hollow') return c.way
  return c?.kind === 'room' ? c.ways[brush.of === 'floor' ? 0 : brush.of === 'ceiling' ? 1 : 2] : null
})
/** An eighth of a turn, of what is chosen or of what is in hand. */
function spin(): void {
  if (brush.chosen) return set({ what: 'way', on: brush.of, to: (goes.value ?? 0) + 45 })
  act({ do: 'turn', by: 45 })
}
const missing = computed(() => studio.value.of - studio.value.done)
</script>

<template>
  <p v-if="view.hints.length" class="hints" :class="{ low: shut, aside: view.tool.kind === 'stair' || view.tool.kind === 'cut' || mezzanine }">
    <span v-for="h in view.hints" :key="h.key"><kbd>{{ h.key }}</kbd>{{ h.what }}</span>
  </p>
  <Transition name="pop">
    <section v-if="view.tool.kind === 'cut'" class="aid" :class="{ low: shut }" data-own>
      <h2>Couper un mur</h2>
      <p class="soft">Clique sur un mur : il devient deux murs, que tu déplaces l'un sans l'autre.</p>
    </section>
    <section v-else-if="mezzanine" class="aid" :class="{ low: shut }" data-own>
      <h2>Mezzanine</h2>
      <p class="soft">Trace le vide dans le sol de l'étage : ce qui reste devient un balcon, avec son garde-corps.</p>
      <div class="flights" role="radiogroup">
        <CutDrawing v-for="c in CUTS" :key="c.is" :cut="c.is" :label="c.label" :on="view.tool.kind === 'hollow' && view.tool.cut === c.is" @click="hollow(c.is)" />
      </div>
    </section>
    <section v-else-if="view.tool.kind === 'stair'" class="aid" :class="{ low: shut }" data-own>
      <h2>{{ view.tool.ladder ? 'Échelle' : 'Escalier' }}</h2>
      <p class="soft">Choisis sa forme, puis clique dans une pièce.</p>
      <div class="flights four" role="radiogroup">
        <FlightDrawing v-for="f in FLIGHT" :key="f.is" :flight="f.is" :label="f.label" :on="!view.tool.ladder && view.tool.flight === f.is" @click="climb({ flight: f.is, ladder: false })" />
        <FlightDrawing flight="ladder" label="Échelle" :on="view.tool.ladder" @click="climb({ ladder: true })" />
      </div>
      <Slide v-if="!view.tool.ladder" label="Largeur" :value="view.tool.wide" :min="FLIGHTS[0]" :max="FLIGHTS[1]" :step="5" :says="metres" @set="(wide) => climb({ wide })" />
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
        <button v-for="t in TOOLS" :key="t.kind" :class="{ on: t.kind === 'hollow' ? mezzanine : t.kind === 'zone' ? zoned : view.tool.kind === t.kind }" @click="hold(t.kind)">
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
                <PersonStanding v-if="t.good_for" class="used" size="1.125rem" />
                <span class="called">{{ t.name.replace(/ (?=\d+$)/, '\u00a0') }}</span>
              </button>
              <button class="star" :class="{ loved: favourites.includes(t.key), light: pictures.get(t.key) }" title="Favori" @click="favour(t.key)"><Star size="1.125rem" /></button>
            </li>
          </ul>
          <Preview v-if="shown" :thing="shown" />
        </div>
      </div>

      <div v-else-if="brush.tab === 'openings'" class="goods">
        <div class="lead">
          <Choice :ways="HOLES" :now="hole" @set="(to) => (hole = to)" />
          <p class="soft">Choisis un modèle, puis clique sur un mur.</p>
        </div>
        <div class="pieces">
          <div class="grid openings" :class="{ wide: hole !== 'door' }">
            <Opening v-for="o in shapes" :key="o.name" :shape="o" v-bind="coat" :on="isOpening(o)" named @click="open(o, coat)" />
          </div>
          <section v-if="hole !== 'arch'" class="coat">
            <header>
              <Choice v-if="hole === 'door'" :ways="SIDES" :now="side" @set="(to) => (side = to)" />
              <h2 v-else>Cadre</h2>
              <p class="soft one-line">{{ stock.finishes[coat[now]]?.name }}</p>
            </header>
            <ul>
              <li v-for="f in coats" :key="f.id"><button :class="{ on: coat[now] === f.id }" :title="f.name" @click="dress(f.id)"><img :src="f.picture" :alt="f.name" /></button></li>
            </ul>
          </section>
        </div>
      </div>

      <div v-else-if="brush.tab === 'finishes'" class="goods">
        <div class="lead">
          <template v-if="!brush.chosen">
            <Choice v-if="!zoned" :ways="FACES" :now="brush.of === 'walls' ? 'wall' : brush.of" @set="(of) => pot(of)" />
            <Switch v-if="brush.of === 'wall' || brush.of === 'walls'" label="Toute la pièce" :on="brush.of === 'walls'" @set="(on) => pot(on ? 'walls' : 'wall')" />
            <Switch v-if="brush.of === 'floor'" label="Une zone seulement" :on="zoned" @set="(on) => (on ? lay() : pot('floor'))" />
            <div v-if="zoned" class="cuts" role="radiogroup">
              <CutDrawing v-for="c in CUTS" :key="c.is" :cut="c.is" :label="c.label" small :on="zone.cut === c.is" @click="lay({ cut: c.is })" />
            </div>
          </template>
          <h2 v-else-if="view.chosen?.kind === 'opening'">{{ brush.of === 'leaf' ? 'La porte choisie' : 'Le cadre choisi' }}</h2>
          <h2 v-else-if="view.chosen?.kind === 'stair'">L'escalier choisi</h2>
          <h2 v-else-if="view.chosen?.kind === 'hollow'">{{ view.chosen.layer === 'void' ? 'Le garde-corps' : view.chosen.layer === 'zone' ? 'Cette zone' : 'Cette découpe' }}</h2>
          <h2 v-else>{{ brush.of === 'floor' ? 'Le sol' : brush.of === 'ceiling' ? 'Le plafond' : brush.of === 'walls' ? 'Les murs' : 'Le côté' }} de ce qui est choisi</h2>
          <button v-if="goes !== null" class="button way" title="R" @click="spin"><RotateCcw size="1.125rem" />Tourner le motif</button>
          <p class="soft">{{ brush.chosen ? 'Il change dès que tu choisis.' : zoned ? "Trace la zone au sol, d'un coin à l'autre." : HOW[brush.of] }}</p>
        </div>
        <ul class="grid finishes">
          <li v-for="f in finishes" :key="f.id">
            <button class="finish" :class="{ on: painted === f.id }" :title="f.name" @click="paint(f.id)"><img :src="f.picture" :style="{ rotate: `${-(goes ?? 0)}deg` }" alt="" /><span>{{ f.name }}</span></button>
          </li>
        </ul>
      </div>

      <Ceiling v-else-if="brush.tab === 'ceiling'" :view="view" />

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
  margin-left: 37.5rem;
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
  grid-template: repeat(2, 1fr) / repeat(6, minmax(0, 1fr));
  gap: 0.5rem;
  width: 34.5rem;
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
/* On a photo, that is light, or on the shelf's blue. */
.thing svg.used {
  position: absolute;
  top: 0.5rem;
  left: 0.5rem;
  stroke-width: 2;
}
.photo:not(.bare) + svg.used {
  color: #2a4a80;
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
  grid-template-columns: repeat(auto-fill, minmax(6rem, 1fr));
  grid-auto-rows: 100%;
}
.openings.wide {
  grid-template-columns: repeat(6, 1fr);
}
.coat {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 0.625rem;
  width: 21rem;
}
.coat header {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-height: 2.75rem;
}
.coat ul {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  align-content: start;
  gap: 0.375rem;
  overflow-y: auto;
  padding-right: 0.375rem;
}
.coat li button {
  display: block;
  overflow: hidden;
  width: 100%;
  aspect-ratio: 1;
  border-radius: 0.5rem;
}
.coat li img {
  display: block;
  width: 100%;
  height: 100%;
}
.coat li button:hover {
  outline: 0.125rem solid var(--soft);
  outline-offset: -0.125rem;
}
.coat li button.on {
  outline: 0.1875rem solid var(--sky);
  outline-offset: -0.1875rem;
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
  top: 50%;
  left: 50%;
  /* Square and large enough to fill its frame whichever way it is turned. */
  width: 120%;
  max-width: none;
  aspect-ratio: 1;
  translate: -50% -50%;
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
.finish.on::after {
  content: '';
  position: absolute;
  inset: 0;
  border: 0.1875rem solid var(--sky);
  border-radius: inherit;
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
.four {
  grid-template-columns: repeat(4, 1fr);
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
.cuts {
  display: flex;
  gap: 0.375rem;
}
.way {
  flex: none;
}
</style>
