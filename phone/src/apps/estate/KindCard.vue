<script setup lang="ts">
// An interior of a building, to be chosen: its plan seen from above, what it has and its price.
import { computed } from 'vue'
import { Eye } from 'lucide-vue-next'
import { dollars } from '../../format'
import { agency, counted, type KindAd } from './estate'
import { frame, look } from './looks'

/** `wide`: how much all the plans show, in centimetres, so that a large one looks larger. */
const props = defineProps<{ kind: KindAd; on: boolean; wide: number; ratio: number }>()
defineEmits<{ pick: []; visit: [] }>()
const plan = computed(() => look(props.kind))
const has = computed(() => {
  const l = plan.value
  if (!l) return ''
  return [l.area > 0 && `${l.area} m²`, l.rooms.length > 0 && counted(l.rooms.length, 'pièce'), l.storeys > 1 && `${l.storeys} niveaux`].flatMap((x) => (x ? x.replace(' ', '\u00a0') : [])).join(' · ')
})
</script>

<template>
  <div class="white option kind" :class="{ on }">
    <button class="all" :aria-pressed="on" @click="$emit('pick')">
      <span class="plan" :style="{ aspectRatio: ratio }">
        <!-- The north is up. -->
        <svg v-if="plan" :viewBox="frame(plan, wide, ratio)" aria-hidden="true">
          <line v-for="(w, i) in plan.walls" :key="i" :x1="w[0]" :y1="-w[1]" :x2="w[2]" :y2="-w[3]" :stroke-width="Math.max(w[4], wide / 70)" />
        </svg>
      </span>
      <span class="grow"
        ><b>{{ kind.name }}</b
        ><small>{{ has }}</small></span
      >
    </button>
    <div class="under">
      <strong>{{ dollars(kind.price) }}</strong>
      <button class="see" :disabled="agency.busy" @click="$emit('visit')"><Eye />Visiter</button>
    </div>
  </div>
</template>
