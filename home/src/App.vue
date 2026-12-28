<script setup lang="ts">
import { Check, TriangleAlert } from 'lucide-vue-next'
import Admins from './modes/Admins.vue'
import Card from './modes/Card.vue'
import Editor from './modes/Editor.vue'
import HomeEdit from './modes/HomeEdit.vue'
import Shells from './modes/Shells.vue'
import Ask from './parts/Ask.vue'
import { card, filming, home, mode, question, told, view } from './store'
</script>

<template>
  <div v-if="!filming" class="all">
    <Editor v-if="mode === 'editor' && view" :view="view" />
    <Transition name="pop">
      <Shells v-if="mode === 'shells'" />
      <HomeEdit v-else-if="mode === 'home_edit' && home" :key="home.id" :home="home" />
      <Card v-else-if="mode === 'card' && card" :key="card.id" :card="card" />
      <Admins v-else-if="mode === 'admins'" />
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
