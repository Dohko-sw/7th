<script setup lang="ts">
import { ChevronRight } from 'lucide-vue-next'
import type { Room } from '../../store'
import { mapOf, open, told, versus } from './activities'

defineProps<{ room: Room }>()
</script>

<template>
  <button class="mine" @click="open({ kind: 'room', id: room.id })">
    <span class="grow"
      ><small>Ton salon</small><b>{{ told(room) }}</b
      ><small>{{ versus(room) }}, {{ mapOf(room) }}</small></span
    >
    <strong>{{ room.players.length }}/{{ room.size * 2 }}</strong>
    <ChevronRight />
  </button>
</template>
