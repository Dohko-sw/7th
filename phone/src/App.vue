<script setup lang="ts">
import { computed, onMounted, ref, watch, type Component } from 'vue'
import { Building2, CarFront, ContactRound, Landmark, MessageCircle, Swords, Truck, UsersRound, Wifi } from 'lucide-vue-next'
import { SkyApp, SkyProvider } from '@/ui'
import frame from '@/assets/img/frames/black.webp'
import logo from '@/assets/logo-7th.png'
import { clock, day } from './format'
import { dismiss, go, state, unread, type AppId } from './store'
import Contacts from './apps/Contacts.vue'
import Messages from './apps/Messages.vue'
import Bank from './apps/Bank.vue'
import Group from './apps/Group.vue'
import Activities from './apps/Activities.vue'
import Cars from './apps/Cars.vue'
import Estate from './apps/Estate.vue'
import Haul from './apps/Haul.vue'

const APPS: { id: AppId; name: string; icon: Component; page: Component }[] = [
  { id: 'contacts', name: 'Contacts', icon: ContactRound, page: Contacts },
  { id: 'messages', name: 'Messages', icon: MessageCircle, page: Messages },
  { id: 'bank', name: 'Banque', icon: Landmark, page: Bank },
  { id: 'group', name: 'Groupe', icon: UsersRound, page: Group },
  { id: 'activities', name: 'Activités', icon: Swords, page: Activities },
  { id: 'cars', name: 'Concession', icon: CarFront, page: Cars },
  { id: 'estate', name: 'Immobilier', icon: Building2, page: Estate },
  { id: 'haul', name: 'Livraisons', icon: Truck, page: Haul },
]
const app = computed(() => APPS.find((a) => a.id === state.app))
const count = (id: AppId): number => (id === 'messages' ? unread() : id === 'group' ? state.invites.length : 0)

const now = ref(new Date())
setInterval(() => (now.value = new Date()), 1000)

// The page is as high as its part of the game's window: the phone is 844 of it, with its margins.
const zoom = ref(1)
const fit = (): void => {
  zoom.value = Math.min(innerWidth / 432, innerHeight / 872)
}
onMounted(fit)
addEventListener('resize', fit)

// Raised one frame after the page is on the screen, so that it is seen going up.
const up = ref(false)
watch(
  () => state.open,
  (open) => (open ? requestAnimationFrame(() => (up.value = state.open)) : (up.value = false)),
)

function follow(): void {
  const b = state.banner
  if (!b) return
  dismiss()
  go(b.app, b.app === 'bank' ? null : b.number || null)
}
</script>

<template>
  <SkyProvider dark accent="#3d8bff" accent-soft="#3d8bff2e">
    <div class="stage" :class="{ up, peek: !up && state.banner }" :style="{ '--zoom': zoom }">
      <div class="device">
        <img :src="frame" alt="" />
        <div class="screen">
          <div class="status">
            <span>{{ clock(now) }}</span>
            <Wifi />
          </div>
          <div class="home">
            <p class="day">{{ day(now) }}</p>
            <time>{{ clock(now) }}</time>
            <img class="logo" :src="logo" alt="" />
            <nav>
              <button v-for="a in APPS" :key="a.id" class="icon" @click="go(a.id)">
                <span :class="`tile-${a.id}`"><component :is="a.icon" /></span>
                <span>{{ a.name }}</span>
                <i v-if="count(a.id)">{{ count(a.id) }}</i>
              </button>
            </nav>
          </div>
          <Transition name="app-in">
            <SkyApp v-if="app" :key="`${app.id} ${state.goal ?? ''}`" class="apps" dark accent="#3d8bff" accent-soft="#3d8bff2e">
              <component :is="app.page" />
            </SkyApp>
          </Transition>
          <Transition name="drop">
            <button v-if="state.banner" class="banner" @click="follow">
              <span :class="`tile-${state.banner.app}`"><component :is="APPS.find((a) => a.id === state.banner?.app)?.icon" /></span>
              <span
                ><b>{{ state.banner.title }}</b
                ><em>{{ state.banner.text }}</em></span
              >
            </button>
          </Transition>
          <button v-if="app" class="bar" :class="{ ink: app.id === 'bank' }" aria-label="Accueil" @click="go(null)" />
        </div>
      </div>
    </div>
  </SkyProvider>
</template>
