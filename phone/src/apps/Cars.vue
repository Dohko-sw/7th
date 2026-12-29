<script setup lang="ts">
import { watch } from 'vue'
import { CarFront, Warehouse } from 'lucide-vue-next'
import { SkyAppPage } from '@/ui'
import { state } from '../store'
import { askAgain, load, shop, show } from './cars/cars'
import List from './cars/List.vue'
import Mine from './cars/Mine.vue'
import CarPage from './cars/CarPage.vue'
import Buy from './cars/Buy.vue'
import NoGarage from './cars/NoGarage.vue'
import Done from './cars/Done.vue'
import OwnedPage from './cars/OwnedPage.vue'
import './bank/bank.css'
import './activities/activities.css'
import './cars/cars.css'

Object.assign(shop, { tab: 'list', at: 0, search: '', layers: [], bad: '', down: '', busy: false })
askAgain()

watch(
  () => state.open,
  (open) => open && void load(),
  { immediate: true },
)
</script>

<template>
  <SkyAppPage label="Concession">
    <div class="bank act cars">
      <List v-if="shop.tab === 'list'" />
      <Mine v-else />
      <button v-if="shop.down" class="wrong dark floating" @click="load">{{ shop.down }}</button>
      <nav class="tabs">
        <button :class="{ on: shop.tab === 'list' }" @click="show('list')"><CarFront />Catalogue</button>
        <button :class="{ on: shop.tab === 'mine' }" @click="show('mine')"><Warehouse />Mes véhicules</button>
      </nav>
      <TransitionGroup name="up">
        <div v-for="l in shop.layers" :key="l.n" class="bank act cars layer">
          <CarPage v-if="l.kind === 'car'" :car="l.car" />
          <Buy v-else-if="l.kind === 'buy'" :car="l.car" />
          <NoGarage v-else-if="l.kind === 'garage'" />
          <Done v-else-if="l.kind === 'done'" :car="l.car" :steps="l.steps" :at="l.at" />
          <OwnedPage v-else :car="l.car" />
        </div>
      </TransitionGroup>
    </div>
  </SkyAppPage>
</template>
