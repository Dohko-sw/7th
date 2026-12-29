<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { classOf, lost, photo, unwant, want } from './cars'
import Shape from './Shape.vue'

const props = defineProps<{ id: string; back?: boolean }>()
const url = computed(() => photo(props.id, props.back))
const here = ref(false)
watch(url, () => (here.value = false))

// Asked for once it is on the screen, or just under it.
const box = ref<HTMLElement | null>(null)
let eye: IntersectionObserver | undefined
onMounted(() => {
  eye = new IntersectionObserver((seen) => (seen.at(-1)?.isIntersecting ? want : unwant)(props.id, props.back), {
    root: box.value!.closest('.scroll'),
    rootMargin: '60px 0px',
  })
  eye.observe(box.value!)
})
onBeforeUnmount(() => {
  eye?.disconnect()
  unwant(props.id, props.back)
})
</script>

<template>
  <span ref="box" class="shot" :class="{ here }">
    <Shape :of="classOf(id)" />
    <img v-if="url" :src="url" alt="" draggable="false" @load="here = true" @error="lost(id, !!back)" />
  </span>
</template>
