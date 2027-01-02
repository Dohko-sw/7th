<script setup lang="ts">
// Another interior for a home: those that were drawn, then those that are there at once.
import { ArrowLeft, Search } from 'lucide-vue-next'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import type { Ready, ShellCard } from '@/messages'
import Plan from '@/parts/Plan.vue'
import Sheet from '@/parts/Sheet.vue'
import { room, wantRoom } from '@/places'
import { counted, plain, shells, stock } from '@/store'

defineProps<{ now: number | string }>()
const emit = defineEmits<{ close: []; pick: [to: number | string] }>()
const text = ref('')
const has = (name: string): boolean => plain(name).includes(plain(text.value.trim()))
const drawn = computed(() => shells.value.filter((s) => s.id > 0 && has(s.name)))
/** One kept under its name already is among those drawn. */
const made = computed(() => stock.value.ready.filter((r) => has(r.name) && !shells.value.some((s) => s.name === r.name)))
const size = (s: ShellCard): string => {
  const r = room(s.id, shells.value)
  return r ? `${r.storeys > 1 ? `${counted(r.storeys, 'niveau', 'niveaux')} · ` : ''}${counted(r.rooms.length, 'pièce', 'pièces')} · ${r.area} m²` : ' '
}
const sizeOf = (r: Ready): string => `${r.storeys > 1 ? `${counted(r.storeys, 'niveau', 'niveaux')} · ` : ''}${counted(r.rooms, 'pièce', 'pièces')}`

// Only those one sees are asked for: there may be two hundred.
const all = ref<HTMLElement>()
let eye: IntersectionObserver | undefined
const vSeen = {
  mounted: (e: HTMLElement) => eye?.observe(e),
  beforeUnmount: (e: HTMLElement) => eye?.unobserve(e),
}
eye = new IntersectionObserver((seen) => {
  for (const e of seen) if (e.isIntersecting) wantRoom(Number((e.target as HTMLElement).dataset.id), shells.value)
})
onMounted(() => all.value?.querySelector<HTMLElement>('.on')?.scrollIntoView({ block: 'center' }))
onBeforeUnmount(() => eye?.disconnect())
</script>

<template>
  <Sheet title="Choisir un intérieur" about="Rien de ce qui est rangé dans le logement n'est perdu." wide="min(76rem, calc(100% - 6rem))" @close="emit('close')">
    <div class="top">
      <button class="button" @click="emit('close')"><ArrowLeft size="1.25rem" />Retour</button>
      <label><Search size="1.25rem" /><input v-model="text" class="field" maxlength="40" placeholder="Chercher un intérieur" /></label>
    </div>
    <div ref="all" class="all">
      <section v-if="drawn.length">
        <h3 class="soft">Tes intérieurs</h3>
        <div class="cards">
          <button v-for="s in drawn" :key="s.id" v-seen :data-id="s.id" class="card" :class="{ on: s.id === now }" @click="emit('pick', s.id)">
            <Plan :walls="room(s.id, shells)?.walls" />
            <h2 class="one-line">{{ s.name }}</h2>
            <p class="size">{{ size(s) }}</p>
          </button>
        </div>
      </section>
      <section v-if="made.length">
        <h3 class="soft">Tout faits, meublés et éclairés</h3>
        <div class="cards">
          <button v-for="r in made" :key="r.key" class="card" :class="{ on: r.key === now }" @click="emit('pick', r.key)">
            <Plan :walls="r.walls" />
            <h2 class="one-line">{{ r.name }}</h2>
            <p class="size">{{ sizeOf(r) }}</p>
          </button>
        </div>
      </section>
      <p v-if="!drawn.length && !made.length" class="soft">Aucun intérieur ne porte ce nom.</p>
    </div>
  </Sheet>
</template>

<style scoped>
.top {
  display: flex;
  gap: 0.75rem;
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
.all {
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
  min-height: 24rem;
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
.cards {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 0.75rem;
  margin-top: 0.75rem;
}
.card {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  min-width: 0;
  padding: 0.75rem 1rem;
  border-radius: 1rem;
  background: rgb(124 180 255 / 8%);
  text-align: left;
}
.card:hover {
  background: rgb(124 180 255 / 18%);
}
.card.on {
  background: var(--chosen);
}
.card.on :deep(line) {
  stroke: var(--paper);
}
.card.on .size {
  color: var(--paper);
}
.card svg {
  width: 100%;
  height: 5rem;
  margin-bottom: 0.375rem;
}
.size {
  min-height: 1.35em;
  color: var(--sky);
}
</style>
