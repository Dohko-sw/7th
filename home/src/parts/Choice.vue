<script setup lang="ts" generic="T extends string | number">
defineProps<{ ways: { is: T; label: string; title?: string }[]; now: T }>()
defineEmits<{ set: [to: T] }>()
</script>

<template>
  <div class="choice" role="radiogroup">
    <button v-for="w in ways" :key="w.is" role="radio" :aria-checked="w.is === now" :title="w.title" @click="$emit('set', w.is)">
      <slot :way="w">{{ w.label }}</slot>
    </button>
  </div>
</template>

<style scoped>
.choice {
  display: flex;
  padding: 0.1875rem;
  border-radius: 0.75rem;
  background: rgb(0 0 0 / 40%);
}
button {
  flex: 1 0 auto;
  display: grid;
  place-items: center;
  min-width: 2.75rem;
  min-height: 2.375rem;
  padding: 0 0.75rem;
  border-radius: 0.5625rem;
  color: var(--soft);
  font-weight: 600;
  white-space: nowrap;
}
button:hover {
  color: var(--paper);
}
button[aria-checked='true'] {
  background: var(--chosen);
  color: var(--paper);
}
</style>
