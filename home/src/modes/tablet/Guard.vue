<script setup lang="ts">
// Someone in front of a shield, drawn as the other icons are.
defineProps<{ size?: string | number }>()
</script>

<template>
  <svg :width="size ?? 24" :height="size ?? 24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">
    <path d="M12 2.5 20 5v6.5c0 5-3.4 8.3-8 10-4.6-1.7-8-5-8-10V5z" />
    <circle cx="12" cy="9.5" r="2.5" />
    <path d="M7.750 17c.4-2.4 2.1-3.750 4.250-3.750S15.850 14.6 16.250 17" />
  </svg>
</template>
