<script setup lang="ts">
import { ChevronRight } from 'lucide-vue-next'
import Photo from '../group/Photo.vue'
import { agency, front, lasts, open, owned, show, type Mine } from './estate'

const under = (m: Mine): string =>
  m.block && m.inside && !m.of ? [m.inside, m.bay?.name].filter(Boolean).join(' · ') : m.flat ? `Ton appart, donné par ${m.of}` : m.of ? `Clés données par ${m.of}` : m.left === null ? 'Il est à toi' : `Loué encore ${lasts(m.left)}`
</script>

<template>
  <div class="shop">
    <header>
      <b class="title">Chez moi{{ agency.has ? ` · ${owned}/${agency.has.most}` : '' }}</b>
    </header>
    <div class="scroll tabbed">
      <button v-for="m in agency.has?.mine ?? []" :key="m.id" class="white line shown" @click="open({ kind: 'mine', id: m.id })">
        <Photo v-bind="front(m)" route="est.photo" />
        <span class="grow"
          ><b>{{ m.name }}</b
          ><small>{{ under(m) }}</small></span
        >
        <ChevronRight class="next" />
      </button>
      <template v-if="agency.has && !agency.has.mine.length">
        <p class="empty">Tu n’as pas encore de logement.</p>
        <button class="black" @click="show('ads')">Voir les annonces</button>
      </template>
    </div>
  </div>
</template>
