<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronRight, Send } from 'lucide-vue-next'
import { digits, dollars } from '../../format'
import { may, state } from '../../store'
import { aside, invested, money, open, ours, rows, type Row } from './bank'
import Face from './Face.vue'
import Rows from './Rows.vue'

const infos = ref(false)
const months = computed(() => {
  const all: { name: string; rows: Row[] }[] = []
  for (const r of rows.value ?? []) {
    const name = new Date(r.at * 1000).toLocaleDateString('fr-FR', { month: 'long', year: 'numeric' })
    if (all.at(-1)?.name !== name) all.push({ name, rows: [] })
    all.at(-1)!.rows.push(r)
  }
  return all
})
const facts = computed<[string, string][]>(() => {
  const g = state.group
  if (ours.value)
    return [
      ['Groupe', g?.name ?? ''],
      ['Chef', g?.members.find((m) => m.id === g.chief)?.name ?? ''],
      ['Membres', `${g?.members.length ?? 0}`],
      ['Sur le compte', money.value === null ? 'Caché' : dollars(money.value)],
    ]
  const b = state.bank
  if (!b) return []
  return [
    ['Titulaire', state.me.name],
    ['Numéro', digits(state.me.number)],
    ['En main', dollars(b.cash)],
    ['Sur le compte', dollars(b.money)],
    ['Épargne', dollars(aside.value)],
    ['Placements', dollars(invested.value.worth)],
    ['En tout', dollars(b.cash + b.money + aside.value + invested.value.worth)],
  ]
})
</script>

<template>
  <div class="scroll tabbed">
    <header>
      <div class="glass halves">
        <button :class="{ on: !infos }" @click="infos = false">Activité</button>
        <button :class="{ on: infos }" @click="infos = true">Infos</button>
      </div>
    </header>
    <div v-if="infos" class="white facts">
      <p v-for="[name, what] in facts" :key="name">
        <span>{{ name }}</span
        ><b>{{ what }}</b>
      </p>
    </div>
    <template v-else>
      <button v-if="!ours || may('spend')" class="white line" @click="open({ kind: 'who' })">
        <Face :icon="Send" />
        <span class="grow"><b>Envoyer de l'argent</b><small>À un joueur ou à un groupe, tout de suite</small></span>
        <ChevronRight class="next" />
      </button>
      <div v-for="m in months" :key="m.name" class="white list month">
        <h3>{{ m.name }}</h3>
        <Rows :rows="m.rows" />
      </div>
      <p v-if="!months.length" class="empty">{{ ours && !may('see') ? 'Ton rôle ne permet pas de voir les mouvements.' : 'Aucun mouvement pour le moment.' }}</p>
    </template>
  </div>
</template>
