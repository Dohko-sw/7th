<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { want } from './cars'
import Photo from './Photo.vue'

// Its two photos: one swipes, or says which.
const props = defineProps<{ id: string }>()
const SWIPE_PX = 30
const back = ref(false)
let from: number | null = null
function release(e: PointerEvent): void {
  const by = from === null ? 0 : e.clientX - from
  from = null
  if (Math.abs(by) > SWIPE_PX) back.value = by < 0
}
onMounted(() => want(props.id, true))
</script>

<template>
  <div class="views" @pointerdown="from = $event.clientX" @pointerup="release" @pointerleave="release">
    <div :class="{ back }"><Photo :id="id" /><Photo :id="id" back /></div>
  </div>
  <div class="glass halves wide">
    <button :class="{ on: !back }" @click="back = false">Avant</button>
    <button :class="{ on: back }" @click="back = true">Arrière</button>
  </div>
</template>
