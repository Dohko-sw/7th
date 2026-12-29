<script setup lang="ts">
import { dollars, when } from '../../format'
import { openRow, type Row } from './bank'
import Face from './Face.vue'

defineProps<{ rows: Row[] }>()
</script>

<template>
  <button v-for="r in rows" :key="r.key" class="row" @click="openRow(r)">
    <Face :icon="r.icon" />
    <span class="grow"
      ><b>{{ r.title }}</b
      ><small>{{ r.under }} · {{ when(r.at) }}</small></span
    >
    <b class="sum" :class="{ up: r.amount > 0 }">{{ r.amount > 0 ? '+' : '-' }}{{ dollars(r.amount) }}</b>
  </button>
</template>
