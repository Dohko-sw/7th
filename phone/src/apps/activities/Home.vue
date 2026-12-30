<script setup lang="ts">
import { Plus, Swords, UsersRound, Zap } from 'lucide-vue-next'
import { dollars } from '../../format'
import { state } from '../../store'
import Face from '../bank/Face.vue'
import { count, enter, free, mine, noMaps, open } from './activities'
import Mine from './Mine.vue'
</script>

<template>
  <div class="scroll tabbed">
    <header><b class="title">Activités</b></header>
    <Mine v-if="mine" :room="mine" />
    <div class="total">
      <strong>{{ state.lobby ? dollars(state.lobby.score.earned) : '…' }}</strong>
      <span v-if="state.lobby?.score.played">{{ count(state.lobby.score.played, 'partie') }}, {{ count(state.lobby.score.won, 'gagnée') }}</span>
      <span v-else>{{ state.lobby ? 'Aucune partie pour le moment' : ' ' }}</span>
    </div>
    <nav class="ways">
      <button class="main" :disabled="!free" @click="enter('quick')"><i><Zap /></i>Jouer</button>
      <button :disabled="!free || !state.group" @click="open({ kind: 'make', group: true })">
        <i><UsersRound /></i>Avec mon groupe<small v-if="!state.group">Pas de groupe</small>
      </button>
      <button :disabled="!free" @click="open({ kind: 'make', group: false })"><i><Plus /></i>Créer un salon</button>
    </nav>
    <p v-if="mine" class="empty">Quitte ton salon pour en changer.</p>
    <p v-else-if="noMaps" class="empty">{{ noMaps }}</p>
    <div class="white about">
      <div>
        <Face :icon="Swords" />
        <span class="grow"><b>Braquage</b><small>De 1 contre 1 à 6 contre 6</small></span>
      </div>
      <p>Les attaquants volent l'argent de la base, les défenseurs les en empêchent.</p>
    </div>
  </div>
</template>
