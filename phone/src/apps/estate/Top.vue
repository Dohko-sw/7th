<script setup lang="ts">
import { X } from 'lucide-vue-next'
import { back } from './estate'

defineProps<{ title: string }>()
</script>

<template>
  <header>
    <b class="title">{{ title }}</b>
    <button class="glass circle" aria-label="Fermer" @click="back"><X /></button>
  </header>
</template>
