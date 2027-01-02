<script setup lang="ts">
// Beside the picture: the storeys from the top one down, and the one we are on.
import { Plus, Trash2 } from 'lucide-vue-next'
import { computed } from 'vue'
import type { View } from '@/messages'
import { act, question } from '@/store'
import { raise } from './brush'
import Mezzanine from './Mezzanine.vue'
import Way from './Way.vue'

const props = defineProps<{ view: View }>()
const name = (n: number): string => (n ? `Étage ${n}` : 'Rez-de-chaussée')
const all = computed(() => Array.from({ length: props.view.storeys }, (_, i) => props.view.storeys - 1 - i))
const last = computed(() => props.view.storeys - 1)
/** Why there cannot be one more; stairs that are missing are made with it. */
const no = computed(() => (props.view.no_way_up ? null : props.view.no_storey))
function add(): void {
  if (!props.view.no_way_up) return act({ do: 'storey_add' })
  ask('storey')
}
function ask(what: 'storey' | 'mezzanine'): void {
  raise.what = raise.what === what ? null : what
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
    <Transition name="pop"><Way v-if="raise.what" :key="raise.what" :view="view" /></Transition>
    <button class="add" title="Un étage de plus au-dessus du dernier, avec les mêmes murs autour" :class="{ dim: no, on: raise.what === 'storey' }" :disabled="!!no" @click="add">
      <Plus size="1.25rem" /><span>Ajouter un étage<small v-if="no">{{ no }}</small></span>
    </button>
    <button class="add" title="Un étage ouvert sur la pièce du dessous" :class="{ dim: no, on: raise.what === 'mezzanine' }" :disabled="!!no" @click="ask('mezzanine')">
      <Mezzanine size="1.25rem" /><span>Mezzanine</span>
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
.add.on,
.add.on:hover:enabled {
  background: var(--chosen);
}
.add.on svg {
  color: inherit;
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
