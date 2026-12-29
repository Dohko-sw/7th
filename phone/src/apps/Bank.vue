<script setup lang="ts">
import { onBeforeUnmount, watch, type Component } from 'vue'
import { ChartLine, HandCoins, House, PiggyBank } from 'lucide-vue-next'
import { SkyAppPage } from '@/ui'
import { may, state } from '../store'
import { bank, crew, loadFunds, reload, sendTo, show, type Tab } from './bank/bank'
import Home from './bank/Home.vue'
import Activity from './bank/Activity.vue'
import Market from './bank/Market.vue'
import Savings from './bank/Savings.vue'
import Who from './bank/Who.vue'
import Where from './bank/Where.vue'
import Amount from './bank/Amount.vue'
import Paper from './bank/Paper.vue'
import Goals from './bank/Goals.vue'
import Edit from './bank/Edit.vue'
import PocketPage from './bank/PocketPage.vue'
import FundPage from './bank/FundPage.vue'
import './bank/bank.css'

const TABS: { id: Tab; name: string; icon: Component }[] = [
  { id: 'home', name: 'Accueil', icon: House },
  { id: 'activity', name: 'Activité', icon: HandCoins },
  { id: 'market', name: 'Placements', icon: ChartLine },
  { id: 'savings', name: 'Épargne', icon: PiggyBank },
]
const PAGES: Record<Tab, Component> = { home: Home, activity: Activity, market: Market, savings: Savings }

Object.assign(bank, { account: 'mine', tab: 'home', layers: [], funds: null, bad: '' })
watch(crew, (c) => c || (bank.account = 'mine'))

const load = async (): Promise<void> => {
  try {
    await reload()
    bank.bad = ''
  } catch (e) {
    bank.bad = (e as Error).message
  }
}
void load().then(() => state.goal === 'group' && crew.value && may('see') && (bank.account = 'group'))
if (state.goal === 'group') bank.account = 'group'
else if (state.goal) sendTo(state.goal)

watch(
  () => bank.tab,
  (tab) => tab === 'market' && void loadFunds().catch((e: Error) => (bank.bad = e.message)),
)
// Prices change on their own: what is on the screen follows.
const again = setInterval(() => state.open && bank.funds && void loadFunds().catch(() => {}), 60_000)
onBeforeUnmount(() => clearInterval(again))
</script>

<template>
  <SkyAppPage label="Banque">
    <div class="bank">
      <component :is="PAGES[bank.tab]" :key="bank.tab + (bank.funds ? 1 : 0)" />
      <button v-if="bank.bad" class="wrong dark floating" @click="load">{{ bank.bad }}</button>
      <nav class="tabs">
        <button v-for="t in TABS" :key="t.id" :class="{ on: bank.tab === t.id }" :aria-label="t.name" @click="show(t.id)"><component :is="t.icon" /></button>
      </nav>
      <TransitionGroup name="up">
        <div v-for="l in bank.layers" :key="l.n" class="bank layer">
          <Who v-if="l.kind === 'who'" />
          <Where v-else-if="l.kind === 'where'" :out="l.out" />
          <Amount v-else-if="l.kind === 'amount'" :op="l.op" />
          <Paper v-else-if="l.kind === 'receipt'" :receipt="l.receipt" />
          <Goals v-else-if="l.kind === 'goals'" />
          <Edit v-else-if="l.kind === 'edit'" :id="l.id" :name="l.name" :icon="l.icon" :goal="l.goal" />
          <PocketPage v-else-if="l.kind === 'pocket'" :id="l.id" />
          <FundPage v-else-if="l.kind === 'fund'" :id="l.id" />
        </div>
      </TransitionGroup>
    </div>
  </SkyAppPage>
</template>
