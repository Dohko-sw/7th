<script setup lang="ts">
import { Check, Lock } from 'lucide-vue-next'
import { SkyList, SkyListItem } from '@/ui'
import { state } from '../../store'
import FameCard from './FameCard.vue'

const points = (n: number): string => n.toLocaleString('fr-FR')
</script>

<template>
  <template v-if="state.crew">
    <FameCard :crew="state.crew" />
    <p class="note">Joue près d'un membre du groupe : toute l'XP que tu gagnes compte aussi pour la réputation.</p>
    <p class="heading">Les 7 paliers</p>
    <SkyList inset strong>
      <SkyListItem
        v-for="(t, i) in state.crew.tiers"
        :key="t.name"
        :title="t.name"
        :subtitle="`${points(t.from)} points`"
        :style="{ opacity: i < state.crew.tier ? 1 : 0.55 }"
      >
        <template #media><span class="avatar">{{ i + 1 }}</span></template>
        <template #after><Check v-if="i < state.crew.tier" :size="20" class="fresh" /><Lock v-else :size="17" /></template>
      </SkyListItem>
    </SkyList>
  </template>
</template>
