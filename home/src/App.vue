<script setup lang="ts">
import { Check, TriangleAlert } from 'lucide-vue-next'
import { say } from './host'
import Admins from './modes/Admins.vue'
import Arena from './modes/Arena.vue'
import Arenas from './modes/Arenas.vue'
import Block from './modes/Block.vue'
import Card from './modes/Card.vue'
import Drops from './modes/Drops.vue'
import Editor from './modes/Editor.vue'
import Fridge from './modes/Fridge.vue'
import Garage from './modes/Garage.vue'
import HomeEdit from './modes/HomeEdit.vue'
import Places from './modes/Places.vue'
import Shells from './modes/Shells.vue'
import Site from './modes/Site.vue'
import Stash from './modes/Stash.vue'
import Things from './modes/Things.vue'
import Tablet from './modes/Tablet.vue'
import Track from './modes/Track.vue'
import Tracks from './modes/Tracks.vue'
import Ask from './parts/Ask.vue'
import Loot from './parts/Loot.vue'
import Sheet from './parts/Sheet.vue'
import { arena, block, card, drawn, drops, filming, fridge, garage, home, loot, mode, party, question, site, stash, things, told, traced, track, view } from './store'
</script>

<template>
  <!-- Out of sight, not gone: what is being written in a card is still there after. -->
  <div v-show="!filming" class="all">
    <Editor v-if="mode === 'editor' && view" :view="view" />
    <Site v-if="mode === 'site' && site && home" :key="home.id" :view="site" :home="home" />
    <Arena v-if="mode === 'arena' && drawn && arena" :key="arena.id" :view="drawn" :arena="arena" />
    <Drops v-if="mode === 'drops' && drops" :view="drops.view" :saved="drops.saved" />
    <Things v-if="mode === 'things' && things" :view="things" />
    <Track v-if="mode === 'track' && traced && track" :key="track.id" :view="traced" :track="track" />
    <Transition name="pop">
      <Shells v-if="mode === 'shells'" />
      <HomeEdit v-else-if="mode === 'home_edit' && home" :key="home.id" :home="home" />
      <Card v-else-if="mode === 'card' && card" :key="card.id" :card="card" />
      <Block v-else-if="mode === 'block' && block" :key="block.id" :block="block" />
      <Admins v-else-if="mode === 'admins'" />
      <Places v-else-if="mode === 'bases'" />
      <Arenas v-else-if="mode === 'arenas'" />
      <Tracks v-else-if="mode === 'tracks'" />
      <Garage v-else-if="mode === 'garage' && garage" :garage="garage" />
      <Sheet v-else-if="mode === 'stash' && loot?.boot" :title="loot.name" wide="min(84rem, calc(100% - 6rem))" @close="say('ui.close', {})">
        <Loot :loot="loot" />
      </Sheet>
      <Fridge v-else-if="mode === 'fridge' && fridge" :fridge="fridge" />
      <Stash v-else-if="mode === 'stash' && stash" :stash="stash" :loot="loot" />
      <Tablet v-else-if="mode === 'tablet' && party?.group" :key="party.group.id" :party="party" />
    </Transition>
    <Transition name="pop">
      <Ask v-if="question" :question="question" />
    </Transition>
    <Transition name="pop">
      <p v-if="told" :key="told.n" class="told" :class="{ good: told.good }" role="status">
        <component :is="told.good ? Check : TriangleAlert" size="1.25em" />{{ told.text }}
      </p>
    </Transition>
  </div>
</template>

<style scoped>
.all {
  position: absolute;
  inset: 0;
}
.told {
  position: absolute;
  z-index: 9;
  top: 5.75rem;
  left: 50%;
  translate: -50% 0;
  display: flex;
  align-items: center;
  gap: 0.625rem;
  max-width: 44rem;
  padding: 0.75rem 1.25rem;
  border-radius: 0.75rem;
  background: var(--panel);
  color: var(--bad);
  font-weight: 600;
}
.told.good {
  color: var(--sky);
}
</style>
