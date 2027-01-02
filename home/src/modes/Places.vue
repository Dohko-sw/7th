<script setup lang="ts">
// All that is placed on the map, lived in or not; choosing one opens its card.
import { Building2, House, MapPinned, Search, Warehouse } from 'lucide-vue-next'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ask, say } from '@/host'
import Choice from '@/parts/Choice.vue'
import Place from '@/parts/Place.vue'
import Sheet from '@/parts/Sheet.vue'
import { rows, type Row, type Sort, type State } from '@/places'
import { attempt, counted, distance, photos, places, plain, tell } from '@/store'

const text = ref('')
const sort = ref<Sort>('all')
const state = ref<State>('all')
const order = ref<'far' | 'name'>('far')
const SORTS: { is: Sort; label: string }[] = [
  { is: 'all', label: 'Tous' },
  { is: 'home', label: 'Maisons' },
  { is: 'base', label: 'Bases' },
  { is: 'block', label: 'Immeubles' },
  { is: 'garage', label: 'Garages' },
]
const STATES: { is: State; label: string }[] = [
  { is: 'all', label: 'Tous' },
  { is: 'free', label: 'Libre' },
  { is: 'lived', label: 'Habité' },
  { is: 'rented', label: 'Loué' },
]
const ORDERS: { is: 'far' | 'name'; label: string }[] = [
  { is: 'far', label: 'Distance' },
  { is: 'name', label: 'Nom' },
]
const ICONS = { home: House, house: House, flat: House, unit: House, base: MapPinned, block: Building2 }

const all = computed(() => rows(places.value.places ?? [], places.value.bays))
const names = new Intl.Collator('fr', { numeric: true })
const shown = computed(() => {
  const words = plain(text.value).split(/\s+/).filter(Boolean)
  const some = all.value.filter(
    (r) => (sort.value === 'all' || r.sorts.includes(sort.value)) && (state.value === 'all' || r.state === state.value) && words.every((w) => r.text.includes(w)),
  )
  // The flats of a building come after it: they are at the same door.
  const at = (r: Row): number => r.is.of || r.is.id
  return some.sort((a, b) => (order.value === 'name' ? names.compare(a.name, b.name) : a.is.far - b.is.far) || at(a) - at(b) || a.is.id - b.is.id || a.key.length - b.key.length)
})

// Only the lines one sees are there: hundreds of them scroll as a few.
const LINE = 5.25
const list = ref<HTMLElement>()
const top = ref(0)
const high = ref(0)
const rem = ref(16)
const measure = (): void => {
  rem.value = parseFloat(getComputedStyle(document.documentElement).fontSize)
  high.value = list.value?.clientHeight ?? 0
}
const first = computed(() => Math.max(0, Math.floor(top.value / (LINE * rem.value)) - 3))
const seen = computed(() => shown.value.slice(first.value, first.value + Math.ceil(high.value / (LINE * rem.value)) + 7))
let eye: ResizeObserver | undefined
watch(list, (e) => {
  eye?.disconnect()
  if (!e) return
  e.scrollTop = top.value
  eye = new ResizeObserver(measure)
  eye.observe(e)
  measure()
})
onBeforeUnmount(() => eye?.disconnect())
watch([text, sort, state, order], () => {
  top.value = 0
  if (list.value) list.value.scrollTop = 0
})

// Their photos, once one stopped on them.
const asked = new Map<number, number>()
let soon = 0
watch(seen, () => {
  clearTimeout(soon)
  soon = window.setTimeout(() => {
    const ids = [...new Set(seen.value.filter((r) => r.is.photo && asked.get(r.photo) !== r.is.photo).map((r) => r.photo))]
    for (const r of seen.value) if (r.is.photo) asked.set(r.photo, r.is.photo)
    if (ids.length) say('place.photos', { ids })
  }, 150)
}, { immediate: true })
onMounted(measure)

const chosen = ref<string | null>(null)
const row = computed(() => all.value.find((r) => r.key === chosen.value))
watch(row, (now, was) => {
  if (was && !now && chosen.value === was.key) {
    chosen.value = null
    tell(`« ${was.name} » n'est plus sur la carte.`, true)
  }
})
/** A photo taken and not kept is no longer shown. */
function leave(again: boolean): void {
  if (again && row.value) {
    const id = row.value.photo
    photos.delete(id)
    if (row.value.is.photo) say('place.photos', { ids: [id] })
  }
  chosen.value = null
}
</script>

<template>
  <Place v-if="row" :key="row.key" :row="row" @close="leave" @open="(id) => (chosen = String(id))" />
  <Sheet
    v-else
    title="Tous les logements"
    :about="places.old ? 'Mets le serveur à jour pour tout changer d’ici : pour l’instant, seule une partie est montrée.' : 'Choisis-en un pour le changer, même habité.'"
    wide="min(88rem, calc(100% - 6rem))"
    @close="say('ui.close', {})"
  >
    <div class="bar">
      <label><Search size="1.25rem" /><input v-model="text" class="field" maxlength="40" placeholder="Nom ou propriétaire" /></label>
      <button class="button" @click="attempt(() => ask('site.new', { house: true }))"><House size="1.25rem" />Nouvelle maison ici</button>
      <button class="button" @click="attempt(() => ask('site.new', {}))"><MapPinned size="1.25rem" />Nouvelle base ici</button>
      <button class="button" @click="attempt(() => ask('site.new', { block: true }))"><Building2 size="1.25rem" />Nouvel immeuble ici</button>
    </div>
    <div class="bar">
      <Choice :ways="SORTS" :now="sort" @set="(s) => (sort = s)" />
      <Choice :ways="STATES" :now="state" @set="(s) => (state = s)" />
      <p class="count soft">{{ places.places ? counted(shown.length, 'résultat', 'résultats') : '' }}</p>
      <Choice :ways="ORDERS" :now="order" @set="(o) => (order = o)" />
    </div>
    <p v-if="!places.places" class="none soft">Un instant…</p>
    <p v-else-if="!shown.length" class="none soft">{{ all.length ? 'Rien ne correspond.' : 'Rien n’est encore placé : va devant un bâtiment, puis crée-le ici.' }}</p>
    <div v-else ref="list" class="list" @scroll.passive="top = ($event.target as HTMLElement).scrollTop">
      <ul :style="{ height: `${shown.length * LINE}rem` }">
        <li v-for="(r, i) in seen" :key="r.key" :style="{ top: `${(first + i) * LINE}rem` }">
          <button @click="chosen = r.key">
            <span class="photo">
              <img v-if="photos.get(r.photo)" :src="photos.get(r.photo)" alt="" />
              <component :is="r.sold ? Warehouse : ICONS[r.is.kind]" v-else size="1.625rem" />
            </span>
            <span class="name"><b class="one-line">{{ r.name }}</b><small class="one-line">{{ r.what }}</small></span>
            <span class="in one-line">{{ sort === 'garage' ? r.parking : r.inside }}</span>
            <span class="cost"><b v-if="r.price" class="one-line">{{ r.price }}</b><small v-if="r.rent" class="one-line">{{ r.rent }}</small></span>
            <span class="who"><b class="one-line" :class="{ free: !r.who }">{{ r.who || (r.sold ? 'À vendre' : 'Libre') }}</b><small v-if="r.is.rented && !r.sold">Locataire</small></span>
            <span class="far">{{ distance(r.is.far) }}</span>
          </button>
        </li>
      </ul>
    </div>
  </Sheet>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: 0.625rem;
}
.bar + .bar {
  margin-top: -0.75rem;
}
label {
  position: relative;
  flex: 1;
}
label svg {
  position: absolute;
  top: 0.8125rem;
  left: 0.875rem;
  color: var(--soft);
}
label .field {
  padding-left: 2.75rem;
}
.count {
  flex: 1;
  text-align: right;
}
.list {
  height: 36.75rem;
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
ul {
  position: relative;
}
li {
  position: absolute;
  left: 0;
  right: 0;
  height: 5.25rem;
  padding: 0.1875rem 0;
}
li button {
  display: grid;
  grid-template-columns: 7rem 1.35fr 1.35fr 1fr 1fr 5rem;
  align-items: center;
  gap: 1.25rem;
  width: 100%;
  height: 100%;
  padding-right: 1rem;
  border-radius: 0.875rem;
  background: rgb(124 180 255 / 7%);
  text-align: left;
}
li button:hover {
  background: rgb(124 180 255 / 18%);
}
.photo {
  display: grid;
  place-items: center;
  height: 100%;
  overflow: hidden;
  border-radius: 0.875rem 0 0 0.875rem;
  /* The slant of the 7. */
  clip-path: polygon(0 0, 100% 0, calc(100% - 4.875rem * 0.3) 100%, 0 100%);
  background: linear-gradient(200deg, #17408f, #0a1630 80%);
  color: var(--sky);
}
.photo img {
  width: 100%;
  height: 4.875rem;
  object-fit: cover;
}
.name,
.cost,
.who {
  display: grid;
  min-width: 0;
}
.name b {
  font-size: 1.125rem;
  font-weight: 650;
}
b {
  font-weight: 600;
}
small {
  color: var(--soft);
  font-size: 0.9375rem;
}
.in {
  color: var(--soft);
}
.free {
  color: var(--sky);
}
.far {
  text-align: right;
  color: var(--soft);
}
.none {
  padding: 2.5rem 0 3rem;
}
</style>
