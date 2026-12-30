<script setup lang="ts">
import { dollars } from '../../format'
import { go } from '../../store'
import { shop } from './cars'
import Top from './Top.vue'
import Way from './Way.vue'
</script>

<template>
  <Top title="Il te faut un garage" />
  <div class="scroll">
    <p v-if="!shop.room?.sale.length" class="empty">Aucun logement avec un garage n’est à vendre pour le moment.</p>
    <template v-else>
      <p class="empty">Un garage s’achète avec son logement.</p>
      <div v-for="s in shop.room.sale" :key="s.home" class="white line">
        <span class="grow"
          ><b>{{ s.name }}</b
          ><small>{{ dollars(s.price) }}</small></span
        >
        <Way :at="s.at" class="way" />
      </div>
      <button class="black" @click="go('estate')">Ouvrir Immobilier</button>
    </template>
  </div>
</template>
