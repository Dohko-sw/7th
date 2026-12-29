<script setup lang="ts">
import { computed, ref } from 'vue'
import { MapPin, SquareParking, UsersRound, Warehouse } from 'lucide-vue-next'
import Face from '../bank/Face.vue'
import { back, giveUp, shop, type Owned } from './cars'
import Top from './Top.vue'
import Views from './Views.vue'
import Way from './Way.vue'

const props = defineProps<{ car: Owned }>()
const it = computed(() => shop.room?.cars.find((c) => c.id === props.car.id) ?? props.car)
const where = computed(() => {
  const { out, spot, home, group } = it.value
  const from = group ? `Base de ${group}` : home
  if (out) return { icon: MapPin, name: 'Dehors', under: from ? `Son garage : ${from}` : '' }
  if (spot) return { icon: SquareParking, name: 'Sur une place de parking', under: from ?? '' }
  if (group) return { icon: UsersRound, name: from!, under: 'Il est à ton groupe' }
  if (home) return { icon: Warehouse, name: home, under: 'Dans le garage' }
  if (shop.room?.garages.length) return { icon: Warehouse, name: 'Dans tes garages', under: 'Tu peux le sortir de n’importe lequel' }
  return { icon: Warehouse, name: 'Sans garage', under: 'Achète un garage pour le retrouver' }
})

const sure = ref(false)
async function give(): Promise<void> {
  if (await giveUp(it.value)) back()
  else sure.value = false
}
function start(): void {
  shop.bad = ''
  sure.value = true
}
</script>

<template>
  <Top :title="it.name" />
  <div class="scroll">
    <Views :id="it.model" />
    <div class="white line">
      <Face :icon="where.icon" />
      <span class="grow"
        ><b>{{ where.name }}</b
        ><small v-if="where.under">{{ where.under }}</small></span
      >
    </div>
  </div>
  <div class="foot">
    <p v-if="shop.bad" class="wrong dark">{{ shop.bad }}</p>
    <template v-if="sure">
      <p>Tu le perds pour toujours, sans être remboursé.</p>
      <div>
        <button class="black pale" :disabled="shop.busy" @click="sure = false">Garder</button>
        <button class="black sure" :disabled="shop.busy" @click="give">Abandonner</button>
      </div>
    </template>
    <template v-else>
      <Way v-if="it.at" :at="it.at" class="black" />
      <button class="black pale red" @click="start">Abandonner</button>
    </template>
  </div>
</template>
