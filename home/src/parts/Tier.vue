<script setup lang="ts">
// The reputation a group must have reached to buy a base.
import { Package } from 'lucide-vue-next'
import { computed } from 'vue'
import Choice from '@/parts/Choice.vue'
import { kilos } from '@/store'

const props = defineProps<{ tiers: string[]; stores?: number[]; now: number }>()
defineEmits<{ set: [tier: number] }>()
const ways = computed(() => props.tiers.map((name, i) => ({ is: i + 1, label: String(i + 1), title: name })))
</script>

<template>
  <div>
    <p class="over">Réputation minimum<b>{{ tiers[now - 1] }}</b></p>
    <Choice :ways="ways" :now="now" @set="(t) => $emit('set', t)" />
    <p v-if="stores?.[now - 1]" class="holds"><Package size="1.125rem" />Stockage : {{ kilos(stores[now - 1]) }} pour une base {{ tiers[now - 1] }}</p>
    <p class="soft">{{ now === 1 ? 'Tous les groupes peuvent l’acheter.' : `Il faut avoir atteint le palier ${now}.` }}</p>
  </div>
</template>

<style scoped>
.over {
  display: flex;
  justify-content: space-between;
  margin-bottom: 0.375rem;
}
.over b {
  color: var(--sky);
}
.holds {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin-top: 0.5rem;
  font-weight: 600;
}
.holds svg {
  color: var(--sky);
}
.soft {
  margin-top: 0.375rem;
  font-size: 0.875rem;
  font-weight: 500;
}
</style>
