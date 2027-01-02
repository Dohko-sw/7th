<script setup lang="ts">
import { onBeforeUnmount, watch } from 'vue'
import { PackageOpen, Truck } from 'lucide-vue-next'
import { SkyAppPage } from '@/ui'
import { state } from '../store'
import { haul, kinds, look } from './haul/haul'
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
      <Prepare v-else-if="haul.sight && kinds.length" :store="haul.sight.store" />
      <div v-else class="scroll">
        <header><b class="title">Livraisons</b></header>
        <template v-if="haul.sight">
          <div class="total">
            <Face :icon="PackageOpen" /><strong>Rien à livrer ici</strong>
            <span>{{ haul.sight.store ? 'Ce stockage et ton sac sont vides.' : 'Remplis ton sac, ou va au stockage de ton logement ou de ta base.' }}</span>
          </div>
          <div class="white line">
            <Face :icon="Truck" />
            <span class="grow"><b>Le butin se vend en livraison</b><small>Lance-la ici, puis suis le tracé sur ta carte. En route, les autres joueurs peuvent te le voler.</small></span>
          </div>
        </template>
        <p v-if="haul.bad" class="wrong dark">{{ haul.bad }}</p>
      </div>
    </div>
  </SkyAppPage>
</template>
