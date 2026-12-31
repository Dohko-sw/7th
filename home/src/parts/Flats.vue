<script setup lang="ts">
// The flats of a building: which there are, and for the one that is open its doors, its way in and its storage.
import { Archive, ArrowLeft, Check, DoorOpen, House, KeyRound, Plus, RotateCcw, RotateCw, Trash2, type LucideIcon } from 'lucide-vue-next'
import { computed } from 'vue'
import { MOST_FLATS, NO_SHELL, type FlatView, type ShellCard, type SiteView } from '@/messages'
import { counted, lay } from '@/store'

type Part = 'doors' | 'way' | 'chest'
const props = defineProps<{ view: SiteView; shells: ShellCard[] }>()
const open = computed(() => props.view.flats.find((f) => f.n === props.view.flat))
const PARTS: { is: Part; icon: LucideIcon; label: string; about: string }[] = [
  { is: 'doors', icon: KeyRound, label: 'Portes', about: 'Clique sur les vraies portes de cet appart, celles qui ferment à clé.' },
  { is: 'way', icon: DoorOpen, label: 'Intérieur', about: "Clique là où l'on entre, puis choisis l'intérieur qui s'ouvre." },
  { is: 'chest', icon: Archive, label: 'Stockage', about: "Clique au sol là où s'ouvre son stockage." },
]
const part = computed(() => PARTS.find((p) => p.is === props.view.step))
const has = (f: FlatView, p: Part): boolean => (p === 'doors' ? f.doors > 0 : p === 'way' ? f.way && f.shell !== NO_SHELL : f.chest)
const says = (f: FlatView): string =>
  [f.doors && counted(f.doors, 'porte', 'portes'), f.way && (props.shells.find((s) => s.id === f.shell)?.name ?? 'intérieur à choisir'), f.chest && 'stockage'].filter(Boolean).join(' · ') || 'Rien pour le moment'
const go = (flat: number, step: Part): void => lay({ do: 'of', flat, step })
</script>

<template>
  <template v-if="open">
    <div class="head">
      <button class="button square" title="Tous les apparts" @click="lay({ do: 'step', step: 'flats' })"><ArrowLeft size="1.25rem" /></button>
      <h2>Appart {{ open.n }}</h2>
      <button class="button square bad" title="Supprimer cet appart" @click="lay({ do: 'drop_flat', flat: open.n })"><Trash2 size="1.125rem" /></button>
    </div>
    <div class="parts">
      <button v-for="p in PARTS" :key="p.is" :class="{ on: p.is === view.step }" @click="go(open.n, p.is)">
        <component :is="p.icon" size="1.375rem" />{{ p.label }}
        <Check v-if="has(open, p.is)" class="done" size="1rem" />
      </button>
    </div>
    <p v-if="part" class="soft">{{ part.is === 'doors' && !view.found ? 'Aucune porte ici : dessine la zone et approche la caméra du bâtiment.' : part.about }}</p>
    <ul v-if="view.step === 'way'">
      <li v-for="s in shells" :key="s.id">
        <button :class="{ on: s.id === open.shell }" @click="lay({ do: 'shell', flat: open.n, shell: s.id === open.shell ? NO_SHELL : s.id })">
          <House size="1.125rem" /><span class="one-line">{{ s.name }}</span><Check v-if="s.id === open.shell" size="1.125rem" />
        </button>
      </li>
      <li v-if="!shells.length" class="soft">Aucun intérieur : dessine-en un d'abord.</li>
    </ul>
    <div v-if="part" class="tools">
      <template v-if="part.is === 'way'">
        <button class="button square" title="Tourner à gauche (R)" :disabled="!open.way" @click="lay({ do: 'turn', by: 15 })"><RotateCcw size="1.25rem" /></button>
        <button class="button square" title="Tourner à droite (Maj R)" :disabled="!open.way" @click="lay({ do: 'turn', by: -15 })"><RotateCw size="1.25rem" /></button>
      </template>
      <button class="button bad" :disabled="part.is === 'doors' ? !open.doors : part.is === 'way' ? !open.way : !open.chest" @click="lay({ do: 'clear' })"><Trash2 size="1.125rem" />Retirer</button>
    </div>
  </template>
  <template v-else>
    <ul v-if="view.flats.length" class="all">
      <li v-for="f in view.flats" :key="f.n">
        <button @click="go(f.n, view.found ? 'doors' : 'way')">
          <b>{{ f.n }}</b><span>Appart {{ f.n }}<small class="soft one-line">{{ says(f) }}</small></span>
        </button>
      </li>
    </ul>
    <button class="button" :disabled="view.flats.length >= MOST_FLATS" @click="lay({ do: 'add_flat' })"><Plus size="1.25rem" />Ajouter un appart</button>
  </template>
</template>

<style scoped>
.head {
  display: flex;
  align-items: center;
  gap: 0.75rem;
}
.head h2 {
  flex: 1;
}
.parts {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 0.5rem;
}
.parts button {
  position: relative;
  display: grid;
  justify-items: center;
  gap: 0.375rem;
  padding: 0.75rem 0.25rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-weight: 600;
}
.parts button:hover {
  background: var(--over);
}
.parts button.on,
li button.on {
  background: var(--chosen);
}
.done {
  position: absolute;
  top: 0.375rem;
  right: 0.375rem;
}
.tools {
  display: flex;
  gap: 0.5rem;
}
li button {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  width: 100%;
  min-height: 2.625rem;
  padding: 0.25rem 0.875rem;
  border-radius: 0.625rem;
  font-weight: 600;
  text-align: left;
}
li button:not(.on):hover {
  background: var(--press);
}
li span {
  flex: 1;
  min-width: 0;
}
.all button {
  min-height: 3.5rem;
}
.all b {
  display: grid;
  place-items: center;
  width: 2.25rem;
  height: 2.25rem;
  border-radius: 0.625rem;
  background: var(--chosen);
}
.all small {
  display: block;
  font-size: 0.8125rem;
  font-weight: 500;
}
</style>
