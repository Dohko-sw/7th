<script setup lang="ts">
import { Pencil } from 'lucide-vue-next'
import { open, POCKET_ICONS } from './bank'
import Face from './Face.vue'
import Top from './Top.vue'

const IDEAS = [
  { name: 'Nouvelle voiture', icon: 'car', goal: 25_000, about: 'Pour rouler dans mieux' },
  { name: 'Mon logement', icon: 'house', goal: 100_000, about: 'Pour avoir un chez-toi' },
  { name: 'Me faire plaisir', icon: 'gift', goal: 2_000, about: 'Tenues, bijoux, sorties' },
  { name: 'Grand projet', icon: 'gem', goal: 500_000, about: 'Quand tu vois loin' },
]
const start = (name: string, icon: string, goal: number): unknown => open({ kind: 'edit', id: null, name, icon, goal })
</script>

<template>
  <div class="scroll">
    <Top title="Pour quoi épargnes-tu ?" />
    <button class="glass advised" @click="start('Coup dur', 'cloud', 5000)">
      <span><component :is="POCKET_ICONS.cloud" /><em class="chip">Conseillé</em></span>
      <b>Coup dur</b>
      <small>De quoi te relever quand tout va mal.</small>
    </button>
    <h2 class="light">D'autres idées</h2>
    <div class="two">
      <button v-for="i in IDEAS" :key="i.name" class="white idea" @click="start(i.name, i.icon, i.goal)">
        <Face :icon="POCKET_ICONS[i.icon]" /><b>{{ i.name }}</b
        ><small>{{ i.about }}</small>
      </button>
    </div>
    <h2>Rien de tout ça ?</h2>
    <button class="white idea big" @click="start('', 'piggy', 0)">
      <Face :icon="Pencil" plain /><b>Partir de zéro</b><small>Choisis le nom, l'icône et l'objectif</small>
    </button>
  </div>
</template>
