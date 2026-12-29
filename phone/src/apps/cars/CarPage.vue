<script setup lang="ts">
import { computed } from 'vue'
import { dollars } from '../../format'
import { classOf, dear, open, purse, shop, type Model } from './cars'
import Top from './Top.vue'
import Views from './Views.vue'

const props = defineProps<{ car: Model }>()
/** Its price may change while it is looked at. */
const now = computed(() => shop.classes?.flatMap((c) => c.cars).find((m) => m.id === props.car.id) ?? props.car)
const go = (): void => open(shop.room?.garages.length ? { kind: 'buy', car: now.value } : { kind: 'garage' })
</script>

<template>
  <Top :title="classOf(car.id)" />
  <div class="scroll">
    <Views :id="car.id" />
    <div class="total">
      <span>{{ now.name }}</span>
      <strong>{{ dollars(now.price) }}</strong>
    </div>
  </div>
  <div class="foot">
    <p v-if="dear(now)">Il te manque {{ dollars(now.price - (purse ?? 0)) }}.</p>
    <button class="black" :disabled="!shop.room || dear(now)" @click="go">Acheter</button>
  </div>
</template>
