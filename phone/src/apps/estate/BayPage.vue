<script setup lang="ts">
// A garage for the flat one bought, or another one.
import { computed, ref } from 'vue'
import { dollars } from '../../format'
import Bays from './Bays.vue'
import { agency, counted, mine, open, otherBays } from './estate'
import Top from './Top.vue'

const props = defineProps<{ id: number }>()
const it = computed(() => mine(props.id))
const others = computed(() => (it.value ? otherBays(it.value) : []))
const bay = ref<number | null>(null)
const chosen = computed(() => others.value.find((b) => b.bay === bay.value))
const has = computed(() => it.value?.bay)
const tight = computed(() => !!chosen.value && (has.value?.cars ?? 0) > chosen.value.places)
</script>

<template>
  <Top :title="has ? 'Changer de garage' : 'Ajouter un garage'" />
  <template v-if="it">
    <div class="scroll">
      <p class="about">{{ has ? `Aujourd’hui : ${has.name}, ${counted(has.places, 'place')}. Le nouveau le remplace.` : 'Tu y entres en voiture, et tous tes véhicules rangés y sont.' }}</p>
      <Bays :bays="others" :at="it.block ?? 0" :now="chosen?.bay ?? null" @pick="(b) => (bay = b)" />
    </div>
    <div class="foot">
      <p v-if="agency.bad" class="wrong dark">{{ agency.bad }}</p>
      <p v-else-if="tight && chosen">Tu y ranges {{ counted(has?.cars ?? 0, 'véhicule') }}, et il n’a que {{ counted(chosen.places, 'place') }}.</p>
      <button class="black" :disabled="!chosen" @click="chosen && open({ kind: 'pay', id, way: 'bay', bay: chosen.bay })">{{ chosen ? `Acheter pour ${dollars(chosen.price)}` : 'Choisis un garage' }}</button>
    </div>
  </template>
</template>
