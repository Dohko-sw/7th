<script setup lang="ts">
import { computed, ref } from 'vue'
import { ask } from '../../host'
import { state } from '../../store'
import { back, bank, open, POCKET_ICONS, pockets } from './bank'
import Top from './Top.vue'

const props = defineProps<{ id: number | null; name: string; icon: string; goal: number }>()
const name = ref(props.name)
const icon = ref(props.icon)
const goal = ref(props.goal ? props.goal.toLocaleString('fr-FR') : '')
const bad = ref('')
const busy = ref(false)
const sum = computed(() => Number(goal.value.replace(/\D/g, '')))
const spaced = (): unknown => (goal.value = sum.value ? sum.value.toLocaleString('fr-FR') : '')

async function save(): Promise<void> {
  if (busy.value || !name.value.trim()) return
  busy.value = true
  bad.value = ''
  try {
    state.bank = await ask('bank.pocket', { id: props.id, name: name.value, icon: icon.value, goal: sum.value })
    if (props.id === null) {
      bank.layers = []
      bank.tab = 'savings'
      const made = pockets.value.at(-1)
      if (made) open({ kind: 'pocket', id: made.id })
    } else back()
  } catch (e) {
    bad.value = (e as Error).message
  }
  busy.value = false
}
</script>

<template>
  <form class="scroll" @submit.prevent="save">
    <Top :title="id === null ? 'Nouvelle cagnotte' : 'Modifier la cagnotte'" />
    <div class="white fields">
      <label>Nom<input v-model="name" maxlength="24" placeholder="Ex. Vacances" /></label>
      <span>Icône</span>
      <div class="icons">
        <button v-for="(i, key) in POCKET_ICONS" :key="key" type="button" :class="{ on: key === icon }" :aria-label="String(key)" @click="icon = String(key)"><component :is="i" /></button>
      </div>
      <label>Objectif en dollars<input v-model="goal" inputmode="numeric" maxlength="11" placeholder="Facultatif" @input="spaced" /></label>
    </div>
    <p v-if="bad" class="wrong dark">{{ bad }}</p>
    <button class="black" :disabled="busy || !name.trim()">{{ id === null ? 'Créer la cagnotte' : 'Enregistrer' }}</button>
  </form>
</template>
