<script setup lang="ts">
import { computed } from 'vue'
import { Banknote, ChevronRight, Plus, UsersRound } from 'lucide-vue-next'
import { dollars } from '../../format'
import { may, state } from '../../store'
import { common, crew, open, pocketIcon, pockets, withGroup, withPocket } from './bank'
import Face from './Face.vue'
import Top from './Top.vue'

const props = defineProps<{ out: boolean }>()
const from = computed(() => pockets.value.filter((p) => !props.out || p.money > 0))
const group = computed(() => !!crew.value && (!props.out || may('spend')))
</script>

<template>
  <div class="scroll">
    <Top :title="out ? 'Retirer d’où ?' : 'Déposer où ?'" />
    <button v-for="p in from" :key="p.id" class="white line" @click="withPocket(p, out)">
      <Face :icon="pocketIcon(p)" />
      <span class="grow"
        ><b>{{ p.name }}</b
        ><small>{{ dollars(p.money) }} de côté</small></span
      >
      <ChevronRight class="next" />
    </button>
    <button v-if="group" class="white line" @click="withGroup(out)">
      <Face :icon="UsersRound" />
      <span class="grow"
        ><b>{{ state.group?.name }}</b
        ><small>{{ common === null ? 'Compte du groupe' : `${dollars(common)} sur le compte` }}</small></span
      >
      <ChevronRight class="next" />
    </button>
    <button v-if="!out" class="white line" @click="open({ kind: 'goals' })">
      <Face :icon="Plus" plain />
      <span class="grow"><b>Nouvelle cagnotte</b><small>Mets de l'argent de côté</small></span>
      <ChevronRight class="next" />
    </button>
    <div class="glass account">
      <Face :icon="Banknote" />
      <span class="grow"><b>Tes espèces</b><small>Va à un distributeur pour en déposer ou en retirer</small></span>
    </div>
  </div>
</template>
