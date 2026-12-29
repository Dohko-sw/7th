<script setup lang="ts">
// The reputation a group must have reached to buy a base.
import { computed } from 'vue'
import Choice from '@/parts/Choice.vue'

const props = defineProps<{ tiers: string[]; now: number }>()
defineEmits<{ set: [tier: number] }>()
const ways = computed(() => props.tiers.map((name, i) => ({ is: i + 1, label: String(i + 1), title: name })))
</script>

<template>
  <div>
    <p class="over">Réputation minimum<b>{{ tiers[now - 1] }}</b></p>
    <Choice :ways="ways" :now="now" @set="(t) => $emit('set', t)" />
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
.soft {
  margin-top: 0.375rem;
  font-size: 0.875rem;
  font-weight: 500;
}
</style>
