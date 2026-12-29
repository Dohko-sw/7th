<script setup lang="ts">
import { computed } from 'vue'
import type { Crew } from '../../store'

const props = defineProps<{ crew: Crew }>()
const now = computed(() => props.crew.tiers[props.crew.tier - 1])
const next = computed(() => props.crew.tiers[props.crew.tier])
const part = computed(() => (next.value ? (props.crew.fame - now.value.from) / (next.value.from - now.value.from) : 1))
</script>

<template>
  <div class="card">
    <small>Réputation, palier {{ crew.tier }} sur {{ crew.tiers.length }}</small>
    <strong style="font-size: 28px">{{ now.name }}</strong>
    <div class="gauge"><i :style="{ width: `${Math.max(part * 100, 1)}%` }" /></div>
    <small v-if="next">{{ crew.fame.toLocaleString('fr-FR') }} sur {{ next.from.toLocaleString('fr-FR') }} points</small>
    <small v-else>{{ crew.fame.toLocaleString('fr-FR') }} points, le dernier palier</small>
  </div>
</template>
