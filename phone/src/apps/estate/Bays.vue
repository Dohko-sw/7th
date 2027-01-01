<script setup lang="ts">
// The garages one may have with a flat.
import { Ban, Eye, Warehouse } from 'lucide-vue-next'
import { dollars } from '../../format'
import Face from '../bank/Face.vue'
import { agency, counted, visit, type BayAd } from './estate'

/** `at`: the building they are in. `none`: one may do without. 0 is none, null nothing chosen yet. */
defineProps<{ bays: BayAd[]; at: number; now: number | null; none?: boolean }>()
defineEmits<{ pick: [bay: number] }>()
</script>

<template>
  <button v-if="none" class="white option bay" :class="{ on: now === 0 }" :aria-pressed="now === 0" @click="$emit('pick', 0)">
    <Face :icon="Ban" /><span class="grow"><b>Sans garage</b><small>Tu pourras en ajouter un plus tard</small></span>
  </button>
  <div v-for="b in bays" :key="b.bay" class="white option bay" :class="{ on: now === b.bay }">
    <button class="all" :aria-pressed="now === b.bay" @click="$emit('pick', b.bay)">
      <Face :icon="Warehouse" /><span class="grow"
        ><b>{{ b.name }}</b
        ><small>{{ counted(b.places, 'place') }} · {{ dollars(b.price) }}</small></span
      >
    </button>
    <button class="see" :disabled="agency.busy" @click="visit(at, -b.bay)"><Eye />Voir</button>
  </div>
</template>
