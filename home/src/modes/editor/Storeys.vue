<script setup lang="ts">
// Beside the picture: the storeys from the top one down, and the one we are on.
import { Plus, Trash2 } from 'lucide-vue-next'
import { computed } from 'vue'
import { MOST_STOREYS, type View } from '@/messages'
import { act, question, take } from '@/store'
import { stairs } from './brush'

const props = defineProps<{ view: View }>()
const name = (n: number): string => (n ? `Étage ${n}` : 'Rez-de-chaussée')
const all = computed(() => Array.from({ length: props.view.storeys }, (_, i) => props.view.storeys - 1 - i))
const last = computed(() => props.view.storeys - 1)
const full = computed(() => props.view.storeys >= MOST_STOREYS)
/** What is missing is stairs: the button hands them. */
const stair = computed(() => !!props.view.no_storey && !full.value && /escalier/i.test(props.view.no_storey))
function add(): void {
  if (!props.view.no_storey) return act({ do: 'storey_add' })
  if (!stair.value) return
  // They go up from the last storey.
  if (props.view.storey !== last.value) act({ do: 'storey', to: last.value })
  take({ kind: 'stair', ...stairs })
}
function remove(): void {
  question.value = {
    title: `Supprimer l'étage ${last.value} ?`,
    text: 'Ses murs, ses meubles et ses lumières seront enlevés.',
    ways: [
      { label: "Garder l'étage", go: () => {} },
      { label: 'Supprimer', bad: true, go: () => act({ do: 'storey_remove' }) },
    ],
  }
}
</script>

<template>
  <div class="storeys" data-own>
    <button class="add" title="Un étage de plus au-dessus du dernier, avec les mêmes murs autour" :class="{ dim: view.no_storey }" :disabled="!!view.no_storey && !stair" @click="add">
      <Plus size="1.25rem" /><span>Ajouter un étage<small v-if="view.no_storey">{{ view.no_storey }}</small></span>
    </button>
    <div class="pills" role="radiogroup" aria-label="Étages">
      <i :style="{ '--at': last - view.storey }" />
      <div v-for="n in all" :key="n" class="pill">
        <button role="radio" :aria-checked="n === view.storey" :title="n === view.storey ? 'Tu dessines ici' : 'Y aller'" @click="act({ do: 'storey', to: n })">{{ name(n) }}</button>
        <button v-if="n && n === last" class="off" :title="`Supprimer l'étage ${n}`" @click="remove"><Trash2 size="1.125rem" /></button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.storeys {
  position: absolute;
  right: 1.25rem;
  /* In the middle of what the shelf leaves of the picture. */
  top: calc(50% - var(--shelf) / 2 + 1rem);
  translate: 0 -50%;
  display: grid;
  gap: 0.625rem;
  width: 13.5rem;
}
.add {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  min-height: 3rem;
  padding: 0.5rem 1rem;
  border-radius: 1.5rem;
  background: var(--panel);
  font-weight: 650;
  line-height: 1.25;
  text-align: left;
}
.add:hover:enabled {
  background: linear-gradient(155deg, rgb(24 62 136 / 97%), rgb(9 20 46 / 97%));
}
.add svg {
  color: var(--sky);
}
.add.dim {
  color: var(--soft);
}
.add.dim svg {
  color: inherit;
}
small {
  display: block;
  color: var(--sky);
  font-size: 0.875rem;
  font-weight: 550;
}
small::first-letter {
  text-transform: uppercase;
}
.pills {
  position: relative;
  display: grid;
  gap: 0.375rem;
}
i {
  position: absolute;
  inset: 0 0 auto;
  height: 3rem;
  border-radius: 1.5rem;
  background: var(--chosen);
  /* One pill and the space under it. */
  translate: 0 calc(var(--at) * 3.375rem);
  transition: translate 320ms cubic-bezier(0.22, 1, 0.36, 1);
  z-index: 1;
}
.pill {
  position: relative;
}
.pill > button:first-child {
  width: 100%;
  height: 3rem;
  padding: 0 1.25rem;
  border-radius: 1.5rem;
  background: rgb(13 24 48 / 88%);
  color: var(--soft);
  font-weight: 650;
  text-align: left;
}
.pill > button:first-child:hover {
  background: rgb(28 52 100 / 92%);
  color: var(--paper);
}
.pill > button[aria-checked='true'] {
  position: relative;
  z-index: 2;
  background: none !important;
  color: var(--paper);
}
.off {
  position: absolute;
  z-index: 3;
  top: 0.375rem;
  right: 0.375rem;
  display: grid;
  place-items: center;
  width: 2.25rem;
  height: 2.25rem;
  border-radius: 50%;
  color: inherit;
  opacity: 0.75;
}
.off:hover {
  background: rgb(4 6 11 / 45%);
  opacity: 1;
}
</style>
