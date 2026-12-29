<script setup lang="ts">
// A floor with a hole and its rail, drawn as the other tools' icons are.
defineProps<{ size?: string | number }>()
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 21V3M3 13h11v3H3M6 13V8h8v5M10 8v5M21 21H3" />
  </svg>
</template>
