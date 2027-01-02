<script setup lang="ts">
// What lies around Jason and Lucia: one picks an object, clicks where it goes, and sees it there.
import { ArrowDown, ArrowUp, Banknote, Check, FlaskConical, Hand, Package, Pill, RotateCcw, RotateCw, Table2, Trash2, type LucideIcon } from 'lucide-vue-next'
import { computed, onMounted, ref, watch } from 'vue'
import { ask, say } from '@/host'
import { MOST_THINGS, THINGS_REACH, type ThingSort, type ThingsStep, type ThingsView } from '@/messages'
import Ground, { type Stage } from '@/parts/Ground.vue'
import { attempt, lay, objects, onLeave, question, tell } from '@/store'

const props = defineProps<{ view: ThingsView }>()
const full = computed(() => props.view.placed >= MOST_THINGS)
const named = (what: number | null): string => (what === null ? '' : (objects.value[what]?.name ?? ''))
const steps = computed<Stage<ThingsStep>[]>(() => [
  {
    is: 'things',
    icon: Package,
    label: 'Décor',
    about: full.value
      ? "Il n'y a plus de place. Retire un objet pour en poser un autre."
      : props.view.hand === null
        ? 'Choisis un objet ci-dessous, ou clique sur un objet posé pour le prendre.'
        : 'Clique là où tu le veux, même sur une table. Garde le clic pour le tourner.',
    says: `${props.view.placed} / ${MOST_THINGS}`,
    done: false,
  },
])
const seen = computed(() => ({ ...props.view, step: 'things' as const }))
watch(
  () => props.view.turned_away,
  (n, was) => n > was && tell(`Trop loin d'eux : il faut rester à moins de ${THINGS_REACH} m.`),
)

const SORTS: { is: ThingSort; icon: LucideIcon; label: string }[] = [
  { is: 'drugs', icon: Pill, label: 'Drogues' },
  { is: 'tools', icon: FlaskConical, label: 'Matériel' },
  { is: 'money', icon: Banknote, label: 'Argent' },
  { is: 'tables', icon: Table2, label: 'Meubles' },
  { is: 'crates', icon: Package, label: 'Caisses' },
]
const sort = ref<ThingSort>('drugs')
const shown = computed(() => objects.value.map((o, what) => ({ ...o, what })).filter((o) => o.sort === sort.value))
/** What the tools are for: the one in hand, else the one picked. */
const held = computed(() => props.view.hand ?? props.view.chosen)

const busy = ref(false)
async function save(): Promise<boolean> {
  busy.value = true
  const done = await attempt(() => ask('things.save', {}))
  busy.value = false
  if (done !== undefined) tell('Décor enregistré, tout le monde le voit.', true)
  return done !== undefined
}
const out = (): void => say('site.leave', {})
function leave(): void {
  if (!props.view.dirty) return out()
  question.value = {
    title: 'Enregistrer le décor ?',
    text: 'Ce que tu as changé n’est vu que par toi pour l’instant.',
    ways: [
      { label: 'Enregistrer', go: async () => (await save()) && out() },
      { label: 'Quitter sans enregistrer', bad: true, go: out },
    ],
  }
}
function clear(): void {
  question.value = {
    title: 'Retirer tous les objets ?',
    text: 'Tu peux encore revenir en arrière avec Ctrl Z.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Tout retirer', bad: true, go: () => lay({ do: 'clear' }) },
    ],
  }
}
onMounted(() => onLeave(leave))
</script>

<template>
  <Ground title="Jason et Lucia" :steps="steps" :view="seen" :keys="[['R', `tourner l'objet`], ['E et F', 'monter, baisser'], ['Suppr', 'retirer']]" @leave="leave">
    <div class="sorts">
      <button v-for="s in SORTS" :key="s.is" :class="{ on: s.is === sort }" @click="sort = s.is"><component :is="s.icon" size="1.25rem" /><b>{{ s.label }}</b></button>
    </div>
    <ul class="list">
      <li v-for="o in shown" :key="o.what">
        <button :class="{ on: o.what === view.hand }" :disabled="full" @click="lay({ do: 'hold', what: o.what === view.hand ? null : o.what })">{{ o.name }}</button>
      </li>
    </ul>
    <template #foot>
      <div class="held">
        <p :class="{ soft: held === null }">{{ held === null ? 'Aucun objet choisi' : named(held) }}</p>
        <button class="button bad" :disabled="!view.placed" @click="clear">Tout retirer</button>
      </div>
      <div class="tools">
        <button class="button square" title="Tourner à gauche (R)" :disabled="held === null" @click="lay({ do: 'turn', by: 15 })"><RotateCcw size="1.25rem" /></button>
        <button class="button square" title="Tourner à droite (Maj R)" :disabled="held === null" @click="lay({ do: 'turn', by: -15 })"><RotateCw size="1.25rem" /></button>
        <button class="button square" title="Monter (E)" :disabled="held === null" @click="lay({ do: 'raise', by: 5 })"><ArrowUp size="1.25rem" /></button>
        <button class="button square" title="Baisser (F)" :disabled="held === null" @click="lay({ do: 'raise', by: -5 })"><ArrowDown size="1.25rem" /></button>
        <button v-if="view.hand !== null" class="button square" title="Ne plus rien poser (Échap)" @click="lay({ do: 'hold', what: null })"><Hand size="1.25rem" /></button>
        <button v-else class="button square bad" title="Retirer (Suppr)" :disabled="view.chosen === null" @click="lay({ do: 'delete' })"><Trash2 size="1.25rem" /></button>
      </div>
      <button class="button main" :disabled="busy || !view.dirty" @click="save"><Check size="1.25rem" />{{ busy ? 'Envoi…' : view.dirty ? 'Enregistrer' : 'Tout est enregistré' }}</button>
    </template>
  </Ground>
</template>

<style scoped>
.sorts {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 0.375rem;
}
.sorts button {
  display: grid;
  place-items: center;
  gap: 0.25rem;
  padding: 0.625rem 0;
  border-radius: 0.75rem 0.1875rem;
  background: var(--press);
}
.sorts button:hover,
.list button:hover:enabled {
  background: var(--over);
}
.sorts .on,
.sorts .on:hover,
.list .on,
.list .on:hover:enabled {
  background: var(--chosen);
}
.sorts b {
  font-size: 0.8125rem;
  font-weight: 600;
}
.list {
  flex: 1 1 0;
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  min-height: 8rem;
  overflow-y: auto;
}
.list button {
  width: 100%;
  padding: 0.625rem 0.875rem;
  border-radius: 0.75rem 0.1875rem;
  background: var(--press);
  text-align: left;
  font-weight: 550;
}
.list button:disabled {
  opacity: 0.5;
}
.held {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.held p {
  flex: 1;
  font-weight: 650;
}
.tools {
  display: flex;
  gap: 0.5rem;
}
.tools .square {
  flex: 1;
}
</style>
