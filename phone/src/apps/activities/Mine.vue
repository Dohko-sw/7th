<script setup lang="ts">
import { ChevronRight } from 'lucide-vue-next'
import type { Room } from '../../store'
import { mapOf, nameOf, open, places, told, versus } from './activities'

defineProps<{ room: Room }>()
</script>

<template>
  <button class="mine" @click="open({ kind: 'room', id: room.id })">
    <span class="grow"
      ><small>Ton salon : {{ nameOf(room) }}</small><b>{{ told(room) }}</b
      ><small>{{ versus(room.sides) }}, {{ mapOf(room) }}</small></span
    >
    <strong>{{ room.players.length }}/{{ places(room) }}</strong>
    <ChevronRight />
  </button>
</template>
