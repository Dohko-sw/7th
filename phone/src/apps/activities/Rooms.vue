<script setup lang="ts">
import { computed } from 'vue'
import { Plus, UsersRound } from 'lucide-vue-next'
import { state } from '../../store'
import { enter, free, full, mapOf, mayMake, mine, nameOf, noMaps, open, places, told, versus } from './activities'
import { kindOf } from './kinds'
import Mine from './Mine.vue'

const sections = computed(() => {
  const rooms = state.lobby?.rooms ?? []
  return [
    { name: 'En attente', rooms: rooms.filter((r) => r.state !== 'plays') },
    { name: 'En cours', rooms: rooms.filter((r) => r.state === 'plays') },
  ].filter((s) => s.rooms.length)
})
const make = (): void => open({ kind: 'make', group: false })
</script>

<template>
  <div class="scroll tabbed">
    <header>
      <b class="title">Salons</b>
      <button v-if="sections.length && mayMake" class="glass circle" aria-label="Créer un salon" @click="make"><Plus /></button>
    </header>
    <Mine v-if="mine" :room="mine" />
    <template v-for="s in sections" :key="s.name">
      <h2>{{ s.name }}</h2>
      <div v-for="r in s.rooms" :key="r.id" class="white line room">
        <span class="grow"
          ><b><component :is="kindOf(r.kind).icon" />{{ nameOf(r) }}</b
          ><small>{{ versus(r.sides) }}</small
          ><small>{{ mapOf(r) }}</small
          ><small>Salon de {{ r.host }}{{ r.open ? '' : ', ton groupe' }}</small
          ><small v-if="r.state !== 'waits'" class="time">{{ told(r) }}</small></span
        >
        <span class="side"
          ><span><UsersRound />{{ r.players.length }}/{{ places(r) }}</span
          ><button :disabled="!free || full(r)" @click="enter('join', { room: r.id })">{{ full(r) ? 'Complet' : 'Rejoindre' }}</button></span
        >
      </div>
    </template>
    <p v-if="sections.length && mine" class="empty">Quitte ton salon pour en rejoindre un autre.</p>
    <template v-if="state.lobby && !sections.length">
      <p class="empty">{{ mine ? 'Aucun autre salon pour le moment.' : noMaps || 'Aucun salon pour le moment. Crée le tien, les autres pourront te rejoindre.' }}</p>
      <button v-if="!mine && !noMaps" class="black" :disabled="!mayMake" @click="make">Créer un salon</button>
    </template>
  </div>
</template>
