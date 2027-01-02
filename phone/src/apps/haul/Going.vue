<script setup lang="ts">
import { computed, ref, type Component } from 'vue'
import { Backpack, CircleParking, PackageOpen, Siren, Truck, Warehouse } from 'lucide-vue-next'
import { dollars, timer } from '../../format'
import Face from '../bank/Face.vue'
import { haul, kilos, look, type Going, type Part } from './haul'

const props = defineProps<{ on: Going }>()
const full = computed(() => props.on.lots.filter((l) => l.is !== 'empty'))
const value = computed(() => full.value.reduce((n, l) => n + l.value, 0))
const left = (l: Part): string => timer(Math.max(0, l.left - (haul.now - haul.at)))

const SAYS: Record<Part['is'], [Component, (l: Part) => string]> = {
  empty: [Truck, () => 'Camion à charger'],
  goes: [props.on.by === 'bag' ? Backpack : Truck, (l) => (props.on.by === 'bag' ? 'Dans ton sac' : l.who ? `Conduit par ${l.who}` : 'En route')],
  stands: [CircleParking, () => (props.on.by === 'bag' ? 'Dans ton sac' : 'Personne au volant')],
  taken: [Siren, () => 'Volé : reprends-le'],
  lies: [PackageOpen, () => 'Au sol : ramasse-le avec un sac'],
}
/** What is in the storage still: brought by whom, or by what. */
const rest = computed(() => {
  if (props.on.by === 'own') return 'Arrête un véhicule devant le stockage'
  return props.on.trucks ? `${props.on.trucks} ${props.on.trucks > 1 ? 'camions attendent' : 'camion attend'} un conducteur` : 'Arrête le camion près du stockage'
})

const sure = ref(false)
function stop(): void {
  if (!sure.value) {
    sure.value = true
    setTimeout(() => (sure.value = false), 4_000)
    return
  }
  sure.value = false
  void look('haul.stop')
}
</script>

<template>
  <div class="scroll prepare">
    <header><b class="title">Livraison en cours</b></header>
    <div class="total">
      <strong>{{ value ? dollars(value) : kilos(on.waits) }}</strong>
      <span>{{ on.who }}, depuis {{ on.from }}</span>
    </div>
    <div v-if="on.waits" class="white line">
      <Face :icon="Warehouse" />
      <span class="grow"
        ><b>{{ kilos(on.waits) }} à charger</b><small>{{ rest }}</small></span
      >
    </div>
    <div v-for="(l, i) in on.lots" :key="i" class="white line" :class="{ alarm: l.is === 'taken' }">
      <Face :icon="SAYS[l.is][0]" />
      <span class="grow"
        ><b>{{ l.is === 'empty' ? 'Camion loué' : kilos(l.grams) }}</b
        ><small>{{ SAYS[l.is][1](l) }}</small></span
      >
      <strong v-if="l.is !== 'empty'">{{ left(l) }}</strong>
    </div>
    <p class="note">{{ on.by === 'bag' ? 'Suis le tracé sur ta carte, puis reste 5 secondes dans le cercle.' : 'Le tracé vers le point est sur ta carte dès que tu conduis un véhicule chargé.' }}</p>
  </div>
  <div class="foot">
    <p v-if="haul.bad" class="wrong dark">{{ haul.bad }}</p>
    <button v-if="on.trucks" class="black" :disabled="haul.busy" @click="look('haul.truck')"><Truck />Conduire un camion</button>
    <button v-if="on.may_stop" class="black pale" :class="{ sure }" :disabled="haul.busy" @click="stop">{{ sure ? 'Appuie encore pour arrêter' : on.by === 'bag' ? 'Arrêter la livraison' : 'Arrêter le chargement' }}</button>
  </div>
</template>
