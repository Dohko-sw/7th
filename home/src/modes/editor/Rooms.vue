<script setup lang="ts">
// The rooms of the storey: those there are, what each is for, and finishes that go together.
import {
  Archive, Bath, BedDouble, Car, CookingPot, DoorOpen, Dumbbell, Gamepad2, LampDesk, MoveHorizontal, Plus, Shirt, Sofa, Square, Toilet,
  Utensils, WashingMachine, Wine,
} from 'lucide-vue-next'
import { computed } from 'vue'
import type { Use, View } from '@/messages'
import { act, set, stock, surface, take } from '@/store'

const props = defineProps<{ view: View }>()
const ICON: Record<Use, typeof Sofa> = {
  living: Sofa, kitchen: CookingPot, dining: Utensils, bedroom: BedDouble, bathroom: Bath, toilet: Toilet, office: LampDesk, hall: DoorOpen,
  corridor: MoveHorizontal, dressing: Shirt, laundry: WashingMachine, storage: Archive, garage: Car, games: Gamepad2, gym: Dumbbell, bar: Wine,
  other: Square,
}
const room = computed(() => (props.view.chosen?.kind === 'room' ? props.view.chosen : null))
const now = computed(() => room.value?.is ?? (props.view.tool.kind === 'room' ? props.view.tool.is : null))
const pick = (is: Use): void => (room.value ? set({ what: 'use', is }) : take({ kind: 'room', is }))
const swatch = (finish: number | null): string => (finish === null ? '' : `url("${stock.value.finishes[finish]?.picture ?? ''}")`)
const worn = (l: { walls: number; floor: number; ceiling: number }): boolean =>
  room.value?.walls === l.walls && room.value.floor === l.floor && room.value.ceiling === l.ceiling
</script>

<template>
  <div class="rooms">
    <section class="mine">
      <h2>Tes pièces</h2>
      <ul>
        <li v-for="(r, i) in view.rooms" :key="i">
          <button :class="{ on: room?.room === i }" @click="act({ do: 'room', room: i })">
            <component :is="ICON[r.is]" size="1.375rem" />
            <span class="one-line">{{ r.name }}<small>{{ surface(r.area) }}</small></span>
            <i :style="{ backgroundImage: swatch(r.walls) }" /><i :style="{ backgroundImage: swatch(r.floor) }" />
          </button>
        </li>
        <li v-if="!view.rooms.length" class="soft">Aucune pièce fermée à cet étage.</li>
      </ul>
    </section>
    <section class="uses">
      <header>
        <h2>{{ room ? `${room.name} : à quoi sert-elle ?` : 'Ajouter une pièce' }}</h2>
        <button v-if="room" class="button" @click="take({ kind: 'room', is: 'living' })"><Plus size="1.125rem" />Nouvelle pièce</button>
        <p v-else class="soft">Choisis un type, puis trace-la au sol. Un clic dans une pièce lui donne ce type.</p>
      </header>
      <div class="grid kinds">
        <button v-for="u in stock.uses" :key="u.is" :class="{ on: now === u.is }" @click="pick(u.is)"><component :is="ICON[u.is]" size="1.5rem" />{{ u.name }}</button>
      </div>
    </section>
    <section class="looks">
      <header>
        <h2>Ambiance</h2>
        <p class="soft">{{ room ? 'Murs, sol et plafond en un clic.' : "Choisis d'abord une de tes pièces." }}</p>
      </header>
      <div class="grid styles">
        <button v-for="(l, i) in stock.looks" :key="l.name" :disabled="!room" :class="{ on: worn(l) }" @click="set({ what: 'look', look: i })">
          <i :style="{ backgroundImage: swatch(l.walls) }" /><i :style="{ backgroundImage: swatch(l.floor) }" /><span>{{ l.name }}</span>
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.rooms {
  flex: 1;
  min-width: 0;
  display: grid;
  grid-template-columns: 17rem minmax(0, 1.35fr) minmax(0, 1fr);
  gap: 1.5rem;
}
section {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}
header {
  display: flex;
  align-items: center;
  gap: 1rem;
  min-height: 2.25rem;
}
h2 {
  flex: none;
}
.mine h2 {
  line-height: 2.25rem;
}
header p {
  line-height: 1.25;
}
header .button {
  margin-left: auto;
  min-height: 2.25rem;
}
ul,
.grid {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding-right: 0.5rem;
}
li button {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  width: 100%;
  margin-bottom: 0.375rem;
  padding: 0.5rem 0.625rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-weight: 600;
  text-align: left;
}
li span {
  flex: 1;
}
small {
  display: block;
  color: var(--soft);
  font-size: 0.8125rem;
  font-weight: 500;
}
.on small {
  color: inherit;
}
li i {
  width: 1.75rem;
  height: 1.75rem;
  border-radius: 0.375rem;
  background: linear-gradient(135deg, #e8eefb 50%, #3a5fa8 50%) center / cover;
}
.grid {
  display: grid;
  align-content: start;
  gap: 0.5rem;
}
.kinds {
  grid-template-columns: repeat(auto-fill, minmax(6.75rem, 1fr));
  grid-auto-rows: 4.875rem;
}
.kinds button {
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 0.3125rem;
  border-radius: 0.75rem;
  background: var(--press);
  font-size: 0.875rem;
  font-weight: 600;
  line-height: 1.15;
}
.kinds svg {
  color: var(--sky);
}
li button:hover,
.kinds button:hover {
  background: var(--over);
}
li button.on,
.kinds button.on {
  background: var(--chosen);
}
.kinds .on svg {
  color: inherit;
}
.styles {
  grid-template-columns: repeat(auto-fill, minmax(7rem, 1fr));
  grid-auto-rows: 6rem;
}
.styles button {
  position: relative;
  overflow: hidden;
  display: grid;
  grid-template-rows: 3fr 2fr;
  border-radius: 0.75rem;
}
.styles i {
  background: center / 5rem;
}
.styles i + i {
  box-shadow: 0 -0.125rem 0 rgb(255 255 255 / 70%);
}
.styles span {
  position: absolute;
  inset: auto 0 0;
  padding: 1.125rem 0.625rem 0.375rem;
  background: linear-gradient(transparent, rgb(4 6 11 / 88%) 60%);
  font-size: 0.875rem;
  font-weight: 600;
  text-align: left;
}
.styles button:disabled {
  opacity: 0.4;
}
.styles button.on {
  outline: 0.1875rem solid var(--sky);
  outline-offset: -0.1875rem;
}
</style>
