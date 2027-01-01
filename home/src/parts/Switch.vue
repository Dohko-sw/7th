<script setup lang="ts">
defineProps<{ label: string; on: boolean; disabled?: boolean }>()
defineEmits<{ set: [on: boolean] }>()
</script>

<template>
  <button class="switch" role="switch" :aria-checked="on" :disabled="disabled" @click="$emit('set', !on)">
    <span>{{ label }}</span><i :class="{ on }" />
  </button>
</template>

<style scoped>
.switch {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.625rem;
  min-height: 2.75rem;
  font-weight: 600;
}
.switch:disabled {
  color: rgb(168 187 216 / 60%);
}
.switch:disabled i {
  opacity: 0.45;
}
i {
  position: relative;
  width: 2.75rem;
  height: 1.5rem;
  border-radius: 1rem;
  background: rgb(124 180 255 / 20%);
  transition: background 140ms;
}
i::after {
  content: '';
  position: absolute;
  top: 0.1875rem;
  left: 0.1875rem;
  width: 1.125rem;
  height: 1.125rem;
  border-radius: 50%;
  background: var(--paper);
  transition: translate 140ms;
}
i.on {
  background: var(--chosen);
}
i.on::after {
  translate: 1.25rem;
}
</style>
