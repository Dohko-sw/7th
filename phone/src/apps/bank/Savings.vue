<script setup lang="ts">
import { Plus } from 'lucide-vue-next'
import { dollars } from '../../format'
import { state } from '../../store'
import { aside, open, pocketIcon, pockets } from './bank'
import Face from './Face.vue'
</script>

<template>
  <div class="scroll tabbed">
    <header><b class="title">Épargne</b></header>
    <div class="total">
      <strong>{{ dollars(aside) }}</strong>
      <span>mis de côté</span>
    </div>
    <button v-for="p in pockets" :key="p.id" class="white line" @click="open({ kind: 'pocket', id: p.id })">
      <Face :icon="pocketIcon(p)" />
      <span class="grow"
        ><b>{{ p.name }}</b
        ><small>{{ p.goal ? `Objectif : ${dollars(p.goal)}` : 'Sans objectif' }}</small
        ><i v-if="p.goal" class="gauge"><i :style="{ width: `${Math.min(100, (p.money / p.goal) * 100)}%` }" /></i
      ></span>
      <b>{{ dollars(p.money) }}</b>
    </button>
    <button class="white line" :disabled="!state.bank" @click="open({ kind: 'goals' })">
      <Face :icon="Plus" plain />
      <span class="grow"><b>Nouvelle cagnotte</b><small>Reprends ton argent quand tu veux</small></span>
    </button>
  </div>
</template>
