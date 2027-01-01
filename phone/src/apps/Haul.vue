<script setup lang="ts">
import { onBeforeUnmount, watch } from 'vue'
import { PackageOpen, Truck } from 'lucide-vue-next'
import { SkyAppPage } from '@/ui'
import { state } from '../store'
import { haul, look } from './haul/haul'
import Face from './bank/Face.vue'
import Going from './haul/Going.vue'
import Prepare from './haul/Prepare.vue'
import './bank/bank.css'
import './activities/activities.css'
import './haul/haul.css'

const EVERY_MS = 3_000
Object.assign(haul, { sight: null, bad: '', busy: false, chosen: {}, now: Date.now() })

watch(
  () => state.open,
  (open) => open && void look(),
  { immediate: true },
)
const again = setInterval(() => state.open && !haul.busy && void look(), EVERY_MS)
const tick = setInterval(() => state.open && (haul.now = Date.now()), 500)
onBeforeUnmount(() => {
  clearInterval(again)
  clearInterval(tick)
})
</script>

<template>
  <SkyAppPage label="Livraisons">
    <div class="bank act haul">
      <Going v-if="haul.sight?.on" :on="haul.sight.on" />
      <Prepare v-else-if="haul.sight?.store?.kinds.length" :store="haul.sight.store" />
      <div v-else class="scroll">
        <header><b class="title">Livraisons</b></header>
        <template v-if="haul.sight">
          <div class="total">
            <Face :icon="PackageOpen" /><strong>Rien à livrer ici</strong>
            <span>{{ haul.sight.store ? 'Ce stockage est vide.' : 'Va au stockage de ton logement ou de ta base.' }}</span>
          </div>
          <div class="white line">
            <Face :icon="Truck" />
            <span class="grow"><b>Yasmani paie 10 % de plus</b><small>Apporte-lui ton butin à un point de livraison. En route, les autres joueurs peuvent te le voler.</small></span>
          </div>
        </template>
        <p v-if="haul.bad" class="wrong dark">{{ haul.bad }}</p>
      </div>
    </div>
  </SkyAppPage>
</template>
