<script setup lang="ts" generic="S extends Step | MapStep | TrackStep | DropsStep | ThingsStep">
// What frames a drawing over the world from above: its steps on the left, the way it is seen on the right.
import { Check, LogOut, Redo2, Scan, Undo2, type LucideIcon } from 'lucide-vue-next'
import { computed } from 'vue'
import type { DropsStep, MapStep, Step, ThingsStep, TrackStep } from '@/messages'
import Switch from '@/parts/Switch.vue'
import { lay } from '@/store'

export interface Stage<S> { is: S; icon: LucideIcon; label: string; about: string; says: string; done: boolean; /** One may go on without. */ free?: boolean }
const props = defineProps<{ title: string; steps: Stage<S>[]; view: { step: S; undo: boolean; redo: boolean; top: boolean }; keys?: [string, string][] }>()
defineEmits<{ leave: [] }>()
const step = computed(() => props.steps.find((s) => s.is === props.view.step) ?? props.steps[0])
const KEYS: [string, string][] = [
  ['Clic droit', 'tourner'],
  ['Molette', 'zoomer'],
  ['Z Q S D', 'se déplacer'],
  ['Maj', 'plus vite'],
]
</script>

<template>
  <aside class="panel" data-own>
    <header>
      <h1>{{ title }}</h1>
      <button class="button square" title="Quitter" @click="$emit('leave')"><LogOut size="1.25rem" /></button>
    </header>
    <nav v-if="steps.length > 1" :class="{ four: steps.length === 4 }">
      <button v-for="s in steps" :key="s.is" :class="{ on: s.is === view.step }" @click="lay({ do: 'step', step: s.is })">
        <component :is="s.icon" size="1.375rem" /><b>{{ s.label }}</b>
        <Check v-if="s.done" class="done" size="1rem" />
      </button>
    </nav>
    <div class="body">
      <div v-if="step.about">
        <p class="says">{{ step.says }}</p>
        <p class="soft">{{ step.about }}</p>
      </div>
      <slot />
    </div>
    <footer><slot name="foot" /></footer>
  </aside>

  <div class="sight" data-own>
    <button class="button square" title="Annuler (Ctrl Z)" :disabled="!view.undo" @click="lay({ do: 'undo' })"><Undo2 size="1.25rem" /></button>
    <button class="button square" title="Refaire (Ctrl Y)" :disabled="!view.redo" @click="lay({ do: 'redo' })"><Redo2 size="1.25rem" /></button>
    <hr />
    <Switch label="Vue de dessus" :on="view.top" @set="(on) => lay({ do: 'top', on })" />
    <button class="button square" title="Recentrer (C)" @click="lay({ do: 'centre' })"><Scan size="1.25rem" /></button>
  </div>

  <ul class="keys">
    <li v-for="[key, what] in [...KEYS, ...(keys ?? [])]" :key="key"><kbd>{{ key }}</kbd>{{ what }}</li>
  </ul>
</template>

<style scoped>
.panel {
  position: absolute;
  top: 1.25rem;
  bottom: 1.25rem;
  left: 1.25rem;
  display: flex;
  flex-direction: column;
  gap: 1rem;
  width: 25rem;
  padding: 1.5rem;
  clip-path: polygon(0 0, 100% 0, 100% calc(100% - 3rem), calc(100% - 3rem * var(--slant)) 100%, 0 100%);
  border-radius: 1.25rem;
  background: var(--panel);
}
header {
  display: flex;
  align-items: center;
  gap: 1rem;
}
h1 {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
nav {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 0.5rem;
}
nav.four {
  grid-template-columns: repeat(4, 1fr);
}
nav button {
  position: relative;
  display: grid;
  place-items: center;
  align-content: center;
  gap: 0.375rem;
  min-width: 0;
  height: 4.25rem;
  border-radius: 0.75rem;
  background: var(--press);
}
nav button:hover {
  background: var(--over);
}
nav button.on {
  background: var(--chosen);
}
nav b {
  max-width: 100%;
  overflow: hidden;
  font-size: 0.9375rem;
  font-weight: 600;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.done {
  position: absolute;
  top: 0.375rem;
  right: 0.375rem;
}
.says {
  margin-bottom: 0.25rem;
  font-weight: 650;
}
.body {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 1rem;
  min-height: 0;
  overflow-y: auto;
  margin-right: -0.75rem;
  padding: 1rem 0.75rem 0 0;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
footer {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding-right: 1rem;
}
.sight {
  position: absolute;
  top: 1.25rem;
  right: 1.25rem;
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.625rem;
  border-radius: 1rem;
  background: var(--panel);
}
hr {
  width: 0.0625rem;
  height: 1.75rem;
  margin: 0 0.375rem;
  border: 0;
  background: rgb(124 180 255 / 25%);
}
.keys {
  position: absolute;
  right: 1.25rem;
  bottom: 1.25rem;
  display: flex;
  gap: 1.25rem;
  padding: 0.625rem 1.125rem;
  border-radius: 1rem;
  background: var(--panel);
  color: var(--soft);
}
kbd {
  margin-right: 0.5rem;
  color: var(--paper);
  font: inherit;
  font-weight: 650;
}
</style>
