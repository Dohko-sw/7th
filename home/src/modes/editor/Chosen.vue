<script setup lang="ts">
// Beside the picture: what is selected and what can be changed of it; nothing selected, the whole.
import { Copy, LayoutDashboard, PersonStanding, RotateCcw, RotateCw, Star, Trash2 } from 'lucide-vue-next'
import { computed } from 'vue'
import { FLIGHTS, type Face, type Hole, type View } from '@/messages'
import Slide from '@/parts/Slide.vue'
import Switch from '@/parts/Switch.vue'
import { act, byKey, favour, favourites, metres, set, stock, stores, surface } from '@/store'
import { FLIGHT, LIGHTS, brush, hex, rgb } from './brush'
import FlightDrawing from './Flight.vue'
import Opening from './Opening.vue'

const props = defineProps<{ view: View }>()
const it = computed(() => props.view.chosen)
const HOLES: Record<Hole, string> = { door: 'Porte', window: 'Fenêtre', arch: 'Passage' }
const title = computed(() => {
  switch (it.value?.kind) {
    case 'wall':
      return 'Mur'
    case 'room':
      return it.value.name
    case 'opening':
      return HOLES[it.value.hole]
    case 'item':
      return it.value.name
    case 'light':
      return 'Lumière'
    case 'entry':
      return 'Arrivée'
    case 'stair':
      return it.value.ladder ? 'Échelle' : 'Escalier'
    case 'stash':
      return 'Point de stockage'
    case 'hollow':
      return { void: 'Vide de la mezzanine', ceiling: 'Découpe du plafond', zone: 'Zone de sol' }[it.value.layer]
  }
  return 'Logement'
})
const about = computed(() => {
  switch (it.value?.kind) {
    case 'wall':
      return `${metres(it.value.long)} de long`
    case 'room':
    case 'hollow':
      return surface(it.value.area)
    case 'stair':
      if (it.value.ladder) return 'Approche-toi en visite pour y monter'
      return FLIGHT.find((f) => f.is === (it.value as { flight: string }).flight)?.label ?? ''
    case 'stash':
      return stores.value || 'Tous ouvrent le même stockage'
    case 'entry':
      return 'Là où on se trouve en entrant'
    case 'item': {
      const { category } = byKey.value.get(it.value.model) ?? {}
      return stock.value.categories.find((c) => c.id === category)?.title ?? ''
    }
  }
  return it.value ? '' : `${surface(props.view.area)} au sol`
})
const good = computed(() => (it.value?.kind === 'item' ? byKey.value.get(it.value.model)?.good_for : null))
/** The finishes of what is selected, each changed from the shelf below. */
const faces = computed((): { face: Face; label: string; finish: number | null; way?: number }[] => {
  const c = it.value
  if (c?.kind === 'wall') return [{ face: 'wall', label: 'Ce côté', finish: c.finish, way: c.way }]
  if (c?.kind === 'stair') return [{ face: 'floor', label: 'Revêtement', finish: c.finish }]
  if (c?.kind === 'hollow') return [{ face: { void: 'frame', ceiling: 'ceiling', zone: 'floor' }[c.layer] as Face, label: c.layer === 'void' ? 'Garde-corps' : 'Revêtement', finish: c.finish, way: c.layer === 'void' ? undefined : c.way }]
  if (c?.kind === 'opening') {
    const around = { face: 'frame' as Face, label: 'Cadre', finish: c.frame }
    return c.hole === 'door' ? [{ face: 'leaf', label: 'Revêtement', finish: c.leaf }, around] : c.hole === 'window' ? [around] : []
  }
  if (c?.kind !== 'room') return []
  return [
    { face: 'walls', label: 'Murs', finish: c.walls, way: c.ways[2] },
    { face: 'floor', label: 'Sol', finish: c.floor, way: c.ways[0] },
    { face: 'ceiling', label: 'Plafond', finish: c.ceiling, way: c.ways[1] },
  ]
})
const same = (hole: Hole) => stock.value.openings.filter((o) => o.hole === hole)
const degrees = (v: number): string => `${v}°`
const cm = metres
const level = (v: number): string => (v === 0 ? 'Au même niveau' : `${metres(Math.abs(v))} plus ${v > 0 ? 'haut' : 'bas'}`)
const goes = computed(() => it.value && it.value.kind !== 'entry')
const twice = computed(() => it.value && ['item', 'light', 'opening', 'stash', 'hollow'].includes(it.value.kind))
</script>

<template>
  <aside data-own>
    <header>
      <h2 class="one-line">{{ title }}</h2>
      <button
        v-if="it?.kind === 'item'"
        class="star"
        :class="{ on: favourites.includes(it.model) }"
        title="Favori"
        @click="favour(it.model)"
      >
        <Star size="1.25rem" />
      </button>
    </header>
    <p v-if="about" class="soft about">{{ about }}</p>
    <p v-if="good" class="good"><PersonStanding size="1.125rem" />{{ good }}</p>
    <div class="body">
      <template v-if="!it">
        <Slide label="Hauteur des murs" :value="view.height" :min="220" :max="600" :step="5" :says="cm" @set="(to, live) => set({ what: 'height', to }, live)" />
        <p class="count"><span class="soft">Objets</span>{{ view.items.is }} sur {{ view.items.most }}</p>
        <p class="count"><span class="soft">Lumières</span>{{ view.lights.is }} sur {{ view.lights.most }}</p>
        <p v-if="view.unfinished" class="bad">{{ view.unfinished }}</p>
      </template>

      <ul v-if="faces.length" class="faces">
        <li v-for="f in faces" :key="f.face">
          <button :class="{ on: brush.of === f.face && brush.chosen }" @click="((brush.of = f.face), (brush.chosen = true), (brush.tab = 'finishes'))">
            <span class="look"><img v-if="f.finish !== null && stock.finishes[f.finish]" :src="stock.finishes[f.finish].picture" :style="{ rotate: `${-(f.way ?? 0)}deg` }" alt="" /></span>
            <span><small class="soft">{{ f.label }}</small>{{ f.finish === null ? 'Plusieurs' : stock.finishes[f.finish]?.name }}</span>
          </button>
          <button v-if="f.way !== undefined" class="button square" title="Tourner le motif" @click="set({ what: 'way', on: f.face, to: f.way + 45 })"><RotateCcw size="1.25rem" /></button>
        </li>
      </ul>

      <button v-if="it?.kind === 'room'" class="button" @click="brush.tab = 'rooms'"><LayoutDashboard size="1.125rem" />Type et ambiance</button>

      <template v-if="it?.kind === 'wall'">
        <Slide label="Épaisseur" :value="it.thick" :min="8" :max="50" :says="(v) => `${v} cm`" @set="(to, live) => set({ what: 'thick', to }, live)" />
      </template>

      <template v-else-if="it?.kind === 'opening'">
        <template v-if="it.hole === 'door' && it.inner">
          <Switch label="Avec une porte" :on="it.swing !== null" @set="(on) => set({ what: 'swing', to: on ? 0 : null })" />
          <Switch v-if="it.swing !== null" label="Fermée au départ" :on="it.shut" @set="(on) => set({ what: 'shut', on })" />
          <button v-if="it.swing !== null" class="button" title="R" @click="set({ what: 'swing', to: ((it.swing ?? 0) + 1) % 4 })"><RotateCw size="1.125rem" />Changer de sens</button>
        </template>
        <div class="styles">
          <Opening
            v-for="o in same(it.hole)"
            :key="o.name"
            :shape="o"
            :leaf="it.leaf"
            :frame="it.frame"
            :on="o.style === it.style && o.wide === it.wide && o.high === it.high"
            @click="set({ what: 'style', style: o.style, wide: o.wide, high: o.high, sill: o.sill })"
          />
        </div>
        <Slide label="Largeur" :value="it.wide" :min="40" :max="400" :step="5" :says="cm" @set="(to, live) => set({ what: 'wide', to }, live)" />
        <Slide label="Hauteur" :value="it.high" :min="40" :max="view.height" :step="5" :says="cm" @set="(to, live) => set({ what: 'high', to }, live)" />
        <Slide v-if="it.hole === 'window'" label="Depuis le sol" :value="it.sill" :min="0" :max="view.height - 40" :step="5" :says="cm" @set="(to, live) => set({ what: 'sill', to }, live)" />
      </template>

      <template v-else-if="it?.kind === 'item'">
        <div class="turn">
          <button class="button square" title="Vers la gauche" @click="act({ do: 'turn', by: 15 })"><RotateCcw size="1.25rem" /></button>
          <Slide label="Orientation" :value="it.turn" :min="-180" :max="180" :step="5" :says="degrees" @set="(to, live) => set({ what: 'turn', to }, live)" />
          <button class="button square" title="Vers la droite (R)" @click="act({ do: 'turn', by: -15 })"><RotateCw size="1.25rem" /></button>
        </div>
        <Slide label="Hauteur" :value="it.lift" :min="0" :max="view.height" :says="cm" @set="(to, live) => set({ what: 'lift', to }, live)" />
      </template>

      <template v-else-if="it?.kind === 'light'">
        <div class="colours">
          <button
            v-for="l in LIGHTS"
            :key="l.name"
            :title="l.name"
            :class="{ on: hex(l.colour) === hex(it.colour) }"
            :style="{ background: rgb(l.colour) }"
            @click="set({ what: 'colour', to: l.colour })"
          />
        </div>
        <Slide label="Puissance" :value="it.power" :min="5" :max="100" :says="(v) => `${v} %`" @set="(to, live) => set({ what: 'power', to }, live)" />
        <Slide label="Portée" :value="it.reach" :min="100" :max="3000" :step="50" :says="cm" @set="(to, live) => set({ what: 'reach', to }, live)" />
        <Slide label="Hauteur" :value="it.lift" :min="0" :max="view.height" :step="5" :says="cm" @set="(to, live) => set({ what: 'lift', to }, live)" />
      </template>

      <template v-else-if="it?.kind === 'stair'">
        <div class="flights four" role="radiogroup">
          <FlightDrawing v-for="f in FLIGHT" :key="f.is" :flight="f.is" :label="f.label" :on="!it.ladder && it.flight === f.is" @click="set({ what: 'flight', flight: f.is, ladder: false })" />
          <FlightDrawing flight="ladder" label="Échelle" :on="it.ladder" @click="set({ what: 'flight', flight: it.flight, ladder: true })" />
        </div>
        <Slide v-if="!it.ladder" label="Largeur" :value="it.wide" :min="FLIGHTS[0]" :max="FLIGHTS[1]" :step="5" :says="cm" @set="(to, live) => set({ what: 'wide', to }, live)" />
        <div class="turn">
          <button class="button square" title="Un quart de tour à gauche" @click="act({ do: 'turn', by: 90 })"><RotateCcw size="1.25rem" /></button>
          <Slide label="Orientation" :value="it.turn" :min="-180" :max="180" :step="15" :says="degrees" @set="(to, live) => set({ what: 'turn', to }, live)" />
          <button class="button square" title="Un quart de tour à droite" @click="act({ do: 'turn', by: -90 })"><RotateCw size="1.25rem" /></button>
        </div>
      </template>

      <template v-else-if="it?.kind === 'hollow'">
        <Slide v-if="it.layer === 'ceiling'" label="Hauteur" :value="it.up" :min="it.least" :max="it.most" :step="5" :says="level" @set="(to, live) => set({ what: 'rise', to }, live)" />
        <Slide :label="it.corner === null ? 'Arrondi des coins' : 'Arrondi de ce coin'" :value="Math.min(it.round, 400)" :min="0" :max="400" :step="5" :says="cm" @set="(to, live) => set({ what: 'round', to }, live)" />
        <p class="soft">Tire un rond pour déplacer un coin, un petit rond pour en ajouter un.</p>
      </template>

      <template v-else-if="it?.kind === 'entry'">
        <Slide label="Regard" :value="it.turn" :min="-180" :max="180" :step="5" :says="degrees" @set="(to, live) => set({ what: 'turn', to }, live)" />
      </template>

      <div v-if="goes" class="ends">
        <button v-if="twice" class="button" title="Ctrl D" @click="act({ do: 'duplicate' })"><Copy size="1.125rem" />Dupliquer</button>
        <button class="button bad" title="Suppr" @click="act({ do: 'delete' })"><Trash2 size="1.125rem" />Enlever</button>
      </div>
    </div>
  </aside>
</template>

<style scoped>
aside {
  position: absolute;
  /* The right side is the storeys'. */
  left: 1.25rem;
  top: 6.25rem;
  width: 20rem;
  max-height: calc(100% - var(--shelf) - 14rem);
  display: flex;
  flex-direction: column;
  padding: 1.25rem;
  border-radius: 1rem;
  background: var(--panel);
}
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.body {
  display: flex;
  flex-direction: column;
  gap: 1rem;
  margin: 1rem -0.75rem 0 0;
  padding-right: 0.75rem;
  overflow-y: auto;
}
.count {
  display: flex;
  justify-content: space-between;
  font-weight: 650;
}
.count span {
  font-weight: 500;
}
.bad {
  color: var(--bad);
}
.good {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin-top: 0.5rem;
  font-weight: 600;
}
.good svg {
  flex: none;
  color: var(--sky);
}
.star {
  color: var(--soft);
}
.star.on {
  color: var(--sky);
}
.star.on svg {
  fill: currentColor;
}
.faces li {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.faces li > button:first-child {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  width: 100%;
  padding: 0.375rem;
  border-radius: 0.75rem;
  font-weight: 600;
  text-align: left;
}
.faces li > button:first-child:hover,
.faces button.on {
  background: var(--over);
}
.look {
  flex: none;
  overflow: hidden;
  width: 2.75rem;
  height: 2.75rem;
  border-radius: 0.5rem;
  background: linear-gradient(135deg, #e8eefb 50%, #3a5fa8 50%);
}
/* Turned, it still fills its frame. */
.look img {
  display: block;
  width: 100%;
  height: 100%;
  scale: 1.45;
}
small {
  display: block;
  font-size: 0.8125rem;
  font-weight: 500;
}
.styles {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 0.375rem;
}
.flights {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 0.375rem;
}
.four {
  grid-template-columns: repeat(2, 1fr);
}
.turn {
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: center;
  gap: 0.75rem;
}
.colours {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 0.5rem;
}
.colours button {
  aspect-ratio: 1;
  border-radius: 50%;
}
.colours button.on {
  outline: 0.1875rem solid var(--paper);
  outline-offset: 0.1875rem;
}
.colours {
  padding: 0.375rem;
}
.ends {
  display: flex;
  gap: 0.5rem;
}
.ends .button {
  flex: 1;
}
</style>
