<script setup lang="ts">
import { ref } from 'vue'
import { ChevronDown, Plus, UsersRound, Zap } from 'lucide-vue-next'
import { dollars } from '../../format'
import { state, type Kind } from '../../store'
import Face from '../bank/Face.vue'
import { count, enter, mayMake, mine, noMaps, open, teamsOf } from './activities'
import { KINDS } from './kinds'
import Mine from './Mine.vue'

/** The one that is unfolded. */
const on = ref<Kind | null>(null)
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
      <button class="main" :disabled="!mayMake" @click="enter('quick', { kind: null })"><i><Zap /></i>Jouer</button>
      <button :disabled="!mayMake || !state.group" @click="open({ kind: 'make', group: true })">
        <i><UsersRound /></i>Avec mon groupe<small v-if="!state.group">Pas de groupe</small>
      </button>
      <button :disabled="!mayMake" @click="open({ kind: 'make', group: false })"><i><Plus /></i>Créer un salon</button>
    </nav>
    <p v-if="mine" class="empty">Quitte ton salon pour en changer.</p>
    <p v-else-if="noMaps" class="empty">{{ noMaps }}</p>
    <h2>Choisis ton activité</h2>
    <div v-for="k in KINDS" :key="k.is" class="white kind" :class="{ on: on === k.is }">
      <button class="line" :disabled="!teamsOf(k.is)" :aria-expanded="on === k.is" @click="on = on === k.is ? null : k.is">
        <Face :icon="k.icon" />
        <span class="grow"
          ><b>{{ k.name }}</b
          ><small>{{ state.lobby && !teamsOf(k.is) ? (k.is === 'race' ? "En attente d'un circuit" : "En attente d'une map") : k.about }}</small></span
        >
        <ChevronDown />
      </button>
      <div v-if="on === k.is && teamsOf(k.is)">
        <p>{{ k.how }}</p>
        <button class="black" :disabled="!mayMake" @click="enter('quick', { kind: k.is })">Jouer</button>
        <button class="black pale" :disabled="!mayMake" @click="open({ kind: 'make', group: false, what: k.is })">Créer un salon</button>
      </div>
    </div>
    <p class="note">Armes et gilet sont prêtés, les mêmes pour tous. Aucune arme en course.</p>
  </div>
</template>
