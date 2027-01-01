<script setup lang="ts">
// Build mode: the name and saving above, the view beside, what one builds with below.
import { Check, Eye, Grid2x2, LogOut, Redo2, Save, Scan, SquareDashed, Undo2 } from 'lucide-vue-next'
import { computed, onMounted, ref } from 'vue'
import { ask, say } from '@/host'
import { MOST_NAME, type View, type Walls } from '@/messages'
import Choice from '@/parts/Choice.vue'
import Switch from '@/parts/Switch.vue'
import { act, attempt, controls, name, offered, onLeave, question, setKept, stores, studio, tell } from '@/store'
import Chosen from './editor/Chosen.vue'
import Controls from './editor/Controls.vue'
import Shelf from './editor/Shelf.vue'
import Storeys from './editor/Storeys.vue'
import Studio from './editor/Studio.vue'

const props = defineProps<{ view: View }>()
const saving = ref(false)
const field = ref<HTMLInputElement>()
const written = ref(name.value)
/** Its name is not the one it was saved under. */
const renamed = computed(() => name.value.trim() !== written.value)
async function save(): Promise<boolean> {
  const given = name.value.trim()
  if (!given) {
    tell("Donne un nom à l'intérieur pour l'enregistrer.")
    field.value?.focus()
    return false
  }
  if (props.view.unfinished) {
    tell(props.view.unfinished)
    return false
  }
  saving.value = true
  const kept = await attempt(() => ask('save', { name: given }))
  saving.value = false
  if (!kept) return false
  setKept(kept.name)
  written.value = kept.name
  tell('Intérieur enregistré.', true)
  return true
}
function leave(): void {
  const out = (): void => say('leave', {})
  if (!props.view.dirty) return out()
  question.value = {
    title: 'Quitter sans enregistrer ?',
    text: "Ce que tu as changé depuis le dernier enregistrement sera perdu.",
    ways: [
      { label: 'Enregistrer et quitter', go: async () => (await save()) && out() },
      { label: 'Rester', go: () => {} },
      { label: 'Quitter sans enregistrer', bad: true, go: out },
    ],
  }
}
onMounted(() => onLeave(leave))
/** Offered by itself only while there is no photo at all; then from a button of the shelf. */
const offers = computed(() => controls.is.value && !offered.is.value && studio.value.of > 0 && !studio.value.done)

const WALLS: { is: Walls; label: string; title: string }[] = [
  { is: 'up', label: 'Hauts', title: 'Tous les murs entiers' },
  { is: 'cut', label: 'Coupés', title: "Les murs qui cachent l'intérieur sont baissés" },
  { is: 'down', label: 'Bas', title: 'Tous les murs baissés' },
]
/** What the storage point in hand will take, before it is placed. */
const holds = computed(() => (props.view.tool.kind === 'stash' ? stores.value : ''))
const GRID = [50, 25, 10, 0].map((is) => ({ is, label: is ? `${is} cm` : 'Libre' }))
</script>

<template>
  <Transition name="pop"><Studio v-if="studio.on" /></Transition>
  <!-- Kept as it is while the furniture is photographed: a word being searched, the shelf's place. -->
  <div v-show="!studio.on" class="desk">
  <div class="top name" data-own>
    <input ref="field" v-model="name" class="field" :maxlength="MOST_NAME" placeholder="Nom de l'intérieur" @keydown.enter="save" />
    <button class="button main" :disabled="saving || (!view.dirty && !renamed)" @click="save">
      <component :is="view.dirty || renamed ? Save : Check" size="1.25rem" />{{ saving ? 'Envoi…' : view.dirty || renamed ? 'Enregistrer' : 'Enregistré' }}
    </button>
    <button class="button square" title="Quitter" @click="leave"><LogOut size="1.25rem" /></button>
  </div>

  <div class="top sight" data-own>
    <button class="button square" title="Annuler (Ctrl Z)" :disabled="!view.undo" @click="act({ do: 'undo' })"><Undo2 size="1.25rem" /></button>
    <button class="button square" title="Refaire (Ctrl Y)" :disabled="!view.redo" @click="act({ do: 'redo' })"><Redo2 size="1.25rem" /></button>
    <hr />
    <span class="soft" title="Murs"><Eye size="1.25rem" />Murs</span>
    <Choice :ways="WALLS" :now="view.walls" @set="(walls) => act({ do: 'walls', walls })" />
    <hr />
    <span class="soft"><Grid2x2 size="1.25rem" />Grille</span>
    <Choice :ways="GRID" :now="view.grid" @set="(step) => act({ do: 'grid', step })" />
    <hr />
    <Switch label="Éclairage" title="Éteint, on voit le logement avec ses lampes seules, comme en visite (L)" :on="view.lit" @set="(on) => act({ do: 'lit', on })" />
    <hr />
    <Switch label="Vue de dessus" :on="view.top" @set="(on) => act({ do: 'top', on })" />
    <button class="button square" title="Recentrer (C)" @click="act({ do: 'centre' })"><Scan size="1.25rem" /></button>
  </div>

  <Transition name="pop">
    <p v-if="view.refused || view.measure || holds" class="measure" :class="{ bad: view.refused }">
      <SquareDashed v-if="view.refused" size="1.25rem" />{{ view.refused ?? (view.measure || holds) }}
    </p>
  </Transition>

  <Chosen :view="view" />
  <Storeys :view="view" />
  <Shelf :view="view" />
  <Transition name="pop">
    <Controls v-if="!controls.is.value" />
    <Studio v-else-if="offers" />
  </Transition>
  </div>
</template>

<style scoped>
.desk {
  position: absolute;
  inset: 0;
}
.top {
  position: absolute;
  top: 1.25rem;
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.625rem;
  border-radius: 1rem;
  background: var(--panel);
}
.name {
  left: 1.25rem;
}
.name .field {
  width: 15rem;
  font-weight: 650;
}
.sight {
  right: 1.25rem;
}
.sight > span {
  display: flex;
  align-items: center;
  gap: 0.375rem;
}
hr {
  width: 0.0625rem;
  height: 1.75rem;
  margin: 0 0.375rem;
  border: 0;
  background: rgb(124 180 255 / 25%);
}
.measure {
  position: absolute;
  left: 50%;
  /* Over the hints. */
  bottom: calc(var(--shelf) + 6.75rem);
  translate: -50% 0;
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 1.25rem;
  border-radius: 2rem;
  background: var(--panel);
  font-size: 1.25rem;
  font-weight: 700;
}
.measure.bad {
  color: var(--bad);
  font-size: 1.0625rem;
}
.measure.bad::first-letter {
  text-transform: uppercase;
}
</style>
