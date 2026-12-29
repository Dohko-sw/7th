<script setup lang="ts">
import { CheckCheck, Clock3, X } from 'lucide-vue-next'
import { back, type Model, type Step } from './cars'
import Photo from './Photo.vue'
import Way from './Way.vue'

defineProps<{ car: Model; steps: Step[]; at: [number, number] | null }>()
</script>

<template>
  <div class="paper">
    <div class="sheet">
      <button v-if="at" class="circle grey" aria-label="Fermer" @click="back"><X /></button>
      <div class="scroll">
        <Photo :id="car.id" />
        <strong>{{ car.name }}</strong>
        <p class="state">
          <b>Achat</b><span>{{ at ? 'Terminé' : 'En cours' }}</span>
        </p>
        <ol>
          <li v-for="s in steps" :key="s.title" :class="{ done: s.done }">
            <i><CheckCheck v-if="s.done" /><Clock3 v-else /></i>
            <span
              ><b>{{ s.title }}</b
              ><small>{{ s.text }}</small></span
            >
          </li>
        </ol>
        <Way v-if="at" :at="at" class="black" />
      </div>
    </div>
  </div>
</template>
