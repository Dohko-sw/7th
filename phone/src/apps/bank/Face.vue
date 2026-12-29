<script setup lang="ts">
import type { Component } from 'vue'

defineProps<{ icon: Component; plain?: boolean }>()
</script>

<template>
  <span class="face" :class="{ plain }"><component :is="icon" /></span>
</template>
