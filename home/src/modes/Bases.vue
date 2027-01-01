<script setup lang="ts">
import { Building2, House, LayoutPanelLeft, MapPinned, Pencil, SquareParking, Trash2, Warehouse } from 'lucide-vue-next'
import { computed } from 'vue'
import { ask, say } from '@/host'
import type { Base } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { attempt, bases, counted, money, question } from '@/store'

const kinds = computed(() =>
  [
    { title: 'Bases de groupe', icon: MapPinned, all: bases.value.filter((b) => b.base) },
    { title: 'Logements', icon: House, all: bases.value.filter((b) => !b.base && !b.kinds) },
    { title: 'Immeubles', icon: Building2, all: bases.value.filter((b) => b.kinds) },
  ].filter((k) => k.all.length),
)
const lost = (b: Base): string => {
  if (b.kinds) return 'Tous ceux qui y habitent sont remboursés, et gardent leurs affaires et leurs véhicules. '
  if (!b.owned) return ''
  return b.base
    ? 'Un groupe l’a achetée : il est remboursé et garde son coffre. '
    : "Quelqu'un y habite : il est mis dehors et remboursé, ses affaires l'attendent dans son prochain logement. "
}
function remove(b: Base): void {
  question.value = {
    title: `Supprimer « ${b.name} » ?`,
    text: `${lost(b)}${b.kinds ? "L'immeuble" : b.base ? 'La base' : 'Le logement'} disparaît de la ville. ${b.kinds ? 'Ses intérieurs restent' : 'Son intérieur reste'} dans la liste.`,
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Supprimer', bad: true, go: () => attempt(() => ask('home.delete', { id: b.id })) },
    ],
  }
}
/** Said by what is near in the city, which may be a garage: not this one's. */
const where = (b: Base): string => (b.place.startsWith('à ') ? b.place : `repère : ${b.place}`)
const offer = (b: Base): string =>
  b.kinds ? `À partir de ${money(b.price)}` : [b.sale && `À vendre, ${money(b.price)}`, b.rent && `à louer, ${money(b.rent)} par jour`].filter(Boolean).join(' ou ').replace(/^à/, 'À')
const about = (b: Base): string =>
  [b.group ?? (b.owned && !b.kinds ? (b.base ? 'Vendue' : 'Habité') : offer(b)), where(b), b.base && !b.zone && 'sans zone'].filter(Boolean).join(' · ')
</script>

<template>
  <Sheet title="Maisons, bases et garages" about="Place-toi devant le bâtiment, puis choisis ce que tu crées." wide="54rem" @close="say('ui.close', {})">
    <div class="new">
      <button class="button main" @click="attempt(() => ask('site.new', { house: true }))"><House size="1.25rem" />Nouvelle maison ici</button>
      <button class="button main" @click="attempt(() => ask('site.new', {}))"><MapPinned size="1.25rem" />Nouvelle base ici</button>
      <button class="button main" @click="attempt(() => ask('site.new', { block: true }))"><Building2 size="1.25rem" />Nouvel immeuble ici</button>
    </div>
    <p v-if="!bases.length" class="none soft">Rien n'est encore créé.</p>
    <div v-else class="all">
      <section v-for="k in kinds" :key="k.title">
        <h3 class="soft">{{ k.title }}</h3>
        <ul>
          <li v-for="b in k.all" :key="b.id">
            <component :is="k.icon" size="1.625rem" color="var(--sky)" />
            <div class="who">
              <h2 class="one-line">{{ b.name }}</h2>
              <p class="soft one-line">{{ about(b) }}</p>
            </div>
            <div class="has">
              <p :class="{ no: !b.garage }"><Warehouse size="1.125rem" />{{ b.garage ? 'Garage' : 'Sans garage' }}</p>
              <p v-if="b.kinds"><LayoutPanelLeft size="1.125rem" />{{ counted(b.kinds, 'intérieur', 'intérieurs') }}</p>
              <p v-else :class="{ no: !b.spots }"><SquareParking size="1.125rem" />{{ b.spots ? counted(b.spots, 'place', 'places') : 'Sans parking' }}</p>
            </div>
            <button class="button square bad" title="Supprimer" @click="remove(b)"><Trash2 size="1.125rem" /></button>
            <button class="button" @click="attempt(() => ask('site.open', { id: b.id }))"><Pencil size="1.125rem" />Modifier</button>
          </li>
        </ul>
      </section>
    </div>
  </Sheet>
</template>

<style scoped>
.new {
  display: flex;
  gap: 0.625rem;
}
.all {
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
h3 {
  margin-bottom: 0.5rem;
  font-size: 0.9375rem;
  font-weight: 600;
}
li {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  min-height: 4.75rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
.who {
  flex: 1;
  min-width: 0;
  margin-left: 0.375rem;
}
.has {
  width: 9rem;
}
.has p {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-height: 1.625rem;
  font-weight: 600;
}
.has svg {
  color: var(--sky);
}
.has .no,
.has .no svg {
  color: rgb(168 187 216 / 65%);
  font-weight: 500;
}
/* Where the button to delete is on the other lines. */
i {
  width: 2.75rem;
}
.none {
  padding: 2.5rem 0 3rem;
}
</style>
