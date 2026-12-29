<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Search, X } from 'lucide-vue-next'
import { dollars } from '../../format'
import { classes, dear, open, purse, shop } from './cars'
import Photo from './Photo.vue'
import Shape from './Shape.vue'

const plain = (s: string): string => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase()
const words = computed(() => plain(shop.search).split(' ').filter(Boolean))
/** What is searched for is looked for in all the categories. */
const cars = computed(() => {
  if (!words.value.length) return classes.value?.[shop.at]?.cars ?? []
  return (classes.value ?? []).flatMap((c) => c.cars).filter((m) => words.value.every((w) => plain(m.name).includes(w)))
})

// The pointer has no finger to push the row with: it is dragged, the wheel turns it, and what is
// picked comes to its middle.
const DRAG_PX = 6
const row = ref<HTMLElement | null>(null)
let from: { x: number; left: number } | null = null
let dragged = false
function grab(e: PointerEvent): void {
  from = { x: e.clientX, left: row.value!.scrollLeft }
  dragged = false
}
function drag(e: PointerEvent): void {
  if (!from || !e.buttons) return
  const by = e.clientX - from.x
  if (Math.abs(by) > DRAG_PX) dragged = true
  if (dragged) row.value!.scrollLeft = from.left - by
}
function pick(i: number): void {
  if (dragged) return
  shop.at = i
  shop.search = ''
}
watch(
  () => shop.at,
  (i) => void nextTick(() => row.value?.children[i]?.scrollIntoView({ behavior: 'smooth', inline: 'center', block: 'nearest' })),
)
</script>

<template>
  <div class="shop">
    <header>
      <span><b>Concession</b><small>{{ purse === null ? '…' : `Tu as ${dollars(purse)}` }}</small></span>
    </header>
    <label class="glass search">
      <Search /><input v-model="shop.search" maxlength="30" placeholder="Chercher un véhicule" />
      <button v-if="shop.search" aria-label="Effacer" @click.prevent="shop.search = ''"><X /></button>
    </label>
    <nav ref="row" class="kinds-row" @pointerdown="grab" @pointermove="drag" @pointerup="from = null" @pointerleave="from = null" @wheel.prevent="row!.scrollLeft += $event.deltaY || $event.deltaX">
      <button v-for="(c, i) in classes" :key="c.name" :class="{ on: !words.length && shop.at === i }" @click="pick(i)"><Shape :of="c.name" /><i>{{ c.cars.length }}</i><b>{{ c.name }}</b></button>
    </nav>
    <div :key="words.length ? 'found' : shop.at" class="scroll tabbed">
      <div class="models">
        <button v-for="m in cars" :key="m.id" class="white model" :class="{ dear: dear(m) }" @click="open({ kind: 'car', car: m })">
          <Photo :id="m.id" /><b>{{ m.name }}</b
          ><small>{{ dollars(m.price) }}</small>
        </button>
      </div>
      <p v-if="classes && !cars.length" class="empty">Aucun véhicule de ce nom.</p>
    </div>
  </div>
</template>
