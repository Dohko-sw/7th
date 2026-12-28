<script setup lang="ts">
// Stairs, drawn as the other tools' icons are.
defineProps<{ size?: string | number }>()
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 20h4.5v-4.5H12V11h4.5V6.5H21" />
  </svg>
</template>
