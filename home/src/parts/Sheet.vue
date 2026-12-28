<script setup lang="ts">
import { X } from 'lucide-vue-next'
import logo from '@/assets/logo-7th.png'

defineProps<{ title: string; about?: string; wide?: string }>()
defineEmits<{ close: [] }>()
</script>

<template>
  <section class="sheet" data-own :style="{ width: wide ?? '34rem' }">
    <header>
      <img :src="logo" alt="" />
      <div>
        <h1>{{ title }}</h1>
        <p v-if="about" class="soft">{{ about }}</p>
      </div>
      <button class="button square" title="Fermer" @click="$emit('close')"><X size="1.375rem" /></button>
    </header>
    <slot />
  </section>
</template>

<style scoped>
.sheet {
  position: absolute;
  top: 50%;
  left: 50%;
  translate: -50% -50%;
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
  max-height: calc(100% - 6rem);
  padding: 2rem;
  /* The corner cut along the 7. */
  clip-path: polygon(0 0, 100% 0, 100% calc(100% - 3.5rem), calc(100% - 3.5rem * var(--slant)) 100%, 0 100%);
  border-radius: 1.25rem;
  background: var(--panel);
}
header {
  display: flex;
  align-items: flex-start;
  gap: 1rem;
}
header > div {
  flex: 1;
  min-width: 0;
}
header p {
  margin-top: 0.25rem;
}
img {
  width: 3rem;
  height: 3rem;
}
</style>
