<script setup lang="ts">
import { onBeforeUnmount, watch } from 'vue'
import { DoorOpen, House } from 'lucide-vue-next'
import { SkyAppPage } from '@/ui'
import { state } from '../store'
import { act, load, show } from './activities/activities'
import Home from './activities/Home.vue'
import Rooms from './activities/Rooms.vue'
import Make from './activities/Make.vue'
import RoomPage from './activities/RoomPage.vue'
import './bank/bank.css'
import './activities/activities.css'

const EVERY_MS = 2_500
const invited = Number(state.goal)
Object.assign(act, { tab: 'home', layer: invited ? { kind: 'room', id: invited } : null, bad: '', down: '', busy: false, now: Date.now() })
// What was there the last time is long gone.
state.lobby = null

watch(
  () => state.open,
  (open) => open && void load(),
  { immediate: true },
)
const again = setInterval(() => state.open && void load(), EVERY_MS)
const tick = setInterval(() => state.open && (act.now = Date.now()), 250)
onBeforeUnmount(() => {
  clearInterval(again)
  clearInterval(tick)
})
</script>

<template>
  <SkyAppPage label="Activités">
    <div class="bank act">
      <Home v-if="act.tab === 'home'" />
      <Rooms v-else />
      <button v-if="act.bad || act.down" class="wrong dark floating" @click="((act.bad = ''), load())">{{ act.bad || act.down }}</button>
      <nav class="tabs">
        <button :class="{ on: act.tab === 'home' }" @click="show('home')"><House />Accueil</button>
        <button :class="{ on: act.tab === 'rooms' }" @click="show('rooms')"><DoorOpen />Salons</button>
      </nav>
      <Transition name="up">
        <div v-if="act.layer && state.lobby" :key="act.layer.kind" class="bank act layer">
          <Make v-if="act.layer.kind === 'make'" :group="act.layer.group" :what="act.layer.what" />
          <RoomPage v-else :id="act.layer.id" />
        </div>
      </Transition>
    </div>
  </SkyAppPage>
</template>
