<script setup lang="ts">
defineProps<{ name: string | null; big?: boolean }>()
</script>

<template>
  <span class="avatar" :class="{ big }">{{ (name ?? '#').trim().slice(0, 1).toUpperCase() }}</span>
</template>
