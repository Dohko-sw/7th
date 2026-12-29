<script setup lang="ts">
import { CheckCheck, Clock3, X } from 'lucide-vue-next'
import { dollars } from '../../format'
import { back, type Receipt } from './bank'
import Face from './Face.vue'

defineProps<{ receipt: Receipt }>()
</script>

<template>
  <div class="paper">
    <div class="sheet">
      <button class="circle grey" aria-label="Fermer" @click="back"><X /></button>
      <div class="scroll">
        <Face :icon="receipt.icon" plain />
        <strong>{{ receipt.sign }}{{ dollars(receipt.amount) }}</strong>
        <p class="state">
          <b>{{ receipt.what }}</b
          ><span>{{ receipt.state }}</span>
        </p>
        <ol>
          <li v-for="s in receipt.steps" :key="s.title" :class="{ done: s.done }">
            <i><CheckCheck v-if="s.done" /><Clock3 v-else /></i>
            <span
              ><b>{{ s.title }}</b
              ><small>{{ s.text }}</small></span
            >
          </li>
        </ol>
      </div>
    </div>
  </div>
</template>
