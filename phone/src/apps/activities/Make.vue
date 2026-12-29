<script setup lang="ts">
import { ref } from 'vue'
import { Dices, MapPin, X } from 'lucide-vue-next'
import { SkyToggle } from '@/ui'
import { dollars } from '../../format'
import { state } from '../../store'
import Face from '../bank/Face.vue'
import { act, enter, lasting, open } from './activities'

const props = defineProps<{ group: boolean }>()
const SIZES = [3, 4, 5, 6]
// For a group, the size that holds all those who are there.
const there = props.group ? (state.group?.members.filter((m) => m.online).length ?? 0) : 0
const size = ref(Math.min(6, Math.max(3, Math.ceil(there / 2))))
const map = ref<number | null>(null)
const all = ref(!props.group)
const invite = ref(props.group)
</script>

<template>
  <header>
    <b class="title">{{ group ? 'Jouer avec mon groupe' : 'Créer un salon' }}</b>
    <button class="glass circle" aria-label="Fermer" @click="open(null)"><X /></button>
  </header>
  <div class="scroll">
    <h2>Joueurs par équipe</h2>
    <div class="glass halves wide">
      <button v-for="n in SIZES" :key="n" :class="{ on: size === n }" @click="size = n">{{ n }}</button>
    </div>
    <h2>Map</h2>
    <button class="white line pick" :class="{ on: map === null }" @click="map = null">
      <Face :icon="Dices" /><span class="grow"><b>Au hasard</b><small>Choisie au début de la partie</small></span>
    </button>
    <button v-for="m in state.lobby?.maps" :key="m.id" class="white line pick" :class="{ on: map === m.id }" @click="map = m.id">
      <Face :icon="MapPin" />
      <span class="grow"
        ><b>{{ m.name }}</b
        ><small>{{ dollars(m.money) }} à voler, {{ lasting(m.lasts) }}</small></span
      >
    </button>
    <template v-if="!group">
      <h2>Joueurs</h2>
      <div class="white line">
        <span class="grow"
          ><b>Ouvert à tous</b><small>{{ all ? 'Tout le monde peut venir' : state.group ? 'Seulement ton groupe' : 'Sans groupe, personne ne pourra venir' }}</small></span
        >
        <SkyToggle v-model="all" aria-label="Ouvert à tous" />
      </div>
      <div v-if="state.group" class="white line">
        <span class="grow"><b>Inviter mon groupe</b><small>Chacun reçoit une invitation</small></span>
        <SkyToggle v-model="invite" aria-label="Inviter mon groupe" />
      </div>
    </template>
  </div>
  <div class="foot">
    <p v-if="act.bad" class="wrong dark">{{ act.bad }}</p>
    <button class="black" :disabled="act.busy" @click="enter('make', { size, map, open: all, invite: invite && !!state.group })">{{ group ? 'Inviter mon groupe' : 'Créer le salon' }}</button>
  </div>
</template>
