<script setup lang="ts">
import { watch } from 'vue'
import { Building2, KeyRound } from 'lucide-vue-next'
import { SkyAppPage } from '@/ui'
import { state } from '../store'
import { agency, load, show } from './estate/estate'
import AdPage from './estate/AdPage.vue'
import FlatPage from './estate/FlatPage.vue'
import List from './estate/List.vue'
import Mine from './estate/Mine.vue'
import MinePage from './estate/MinePage.vue'
import Pay from './estate/Pay.vue'
import './bank/bank.css'
import './activities/activities.css'
import './cars/cars.css'
import './estate/estate.css'

Object.assign(agency, { tab: state.goal === 'mine' ? 'mine' : 'ads', only: 'all', layers: [], bad: '', down: '', busy: false })
watch(
  () => state.open,
  (open) => open && void load(),
  { immediate: true },
)
</script>

<template>
  <SkyAppPage label="Immobilier">
    <div class="bank act cars estate">
      <List v-if="agency.tab === 'ads'" />
      <Mine v-else />
      <button v-if="agency.down" class="wrong dark floating" @click="load">{{ agency.down }}</button>
      <nav class="tabs">
        <button :class="{ on: agency.tab === 'ads' }" @click="show('ads')"><Building2 />Annonces</button>
        <button :class="{ on: agency.tab === 'mine' }" @click="show('mine')"><KeyRound />Chez moi</button>
      </nav>
      <TransitionGroup name="up">
        <div v-for="l in agency.layers" :key="l.n" class="bank act cars estate layer">
          <AdPage v-if="l.kind === 'ad'" :id="l.id" />
          <Pay v-else-if="l.kind === 'pay'" :id="l.id" :way="l.way" />
          <FlatPage v-else-if="l.kind === 'flat'" :id="l.id" :n="l.flat" />
          <MinePage v-else :id="l.id" />
        </div>
      </TransitionGroup>
    </div>
  </SkyAppPage>
</template>
