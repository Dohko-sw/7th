<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { Check, Navigation } from 'lucide-vue-next'
import { guide } from './cars'

const props = defineProps<{ at: [number, number] }>()
const TOLD_MS = 2_500
const told = ref(false)
let timer: ReturnType<typeof setTimeout> | undefined
function go(): void {
  guide(props.at)
  told.value = true
  clearTimeout(timer)
  timer = setTimeout(() => (told.value = false), TOLD_MS)
}
onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <button @click="go"><component :is="told ? Check : Navigation" />{{ told ? 'Sur ta carte' : 'M’y guider' }}</button>
</template>
