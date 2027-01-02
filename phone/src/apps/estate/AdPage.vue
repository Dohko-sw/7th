<script setup lang="ts">
import { computed } from 'vue'
import { dollars } from '../../format'
import Way from '../cars/Way.vue'
import Photo from '../group/Photo.vue'
import { ad, agency, open, owned, visit } from './estate'
import Has from './Has.vue'
import Top from './Top.vue'

const props = defineProps<{ id: number }>()
const it = computed(() => ad(props.id))
const full = computed(() => owned.value >= (agency.has?.most ?? 0))
</script>

<template>
  <Top :title="it?.name ?? ''" />
  <template v-if="it">
    <div class="scroll">
      <Photo :id="it.id" :has="it.photo" route="est.photo" />
      <div class="prices">
        <strong v-if="it.price !== null">{{ dollars(it.price) }}</strong>
        <strong v-if="it.rent !== null" :class="{ also: it.price !== null }">{{ dollars(it.rent) }} <i>par jour</i></strong>
      </div>
      <Has :home="it" />
      <p v-if="it.about" class="about">{{ it.about }}</p>
      <div class="look">
        <button v-if="!it.world" class="black pale" :disabled="agency.busy" @click="visit(it.id)">Visiter</button>
        <Way :at="it.at" class="black pale" />
      </div>
      <p v-if="it.world" class="about">Fermée à clé : elle s’ouvre à celui qui l’achète ou la loue.</p>
    </div>
    <div class="foot">
      <p v-if="agency.bad" class="wrong dark">{{ agency.bad }}</p>
      <p v-else-if="full">Tu as déjà {{ agency.has?.most }} logements. Libère-en un d’abord.</p>
      <div>
        <button v-if="it.rent !== null" class="black" :class="{ pale: it.price !== null }" :disabled="full" @click="open({ kind: 'pay', id, way: 'rent' })">Louer</button>
        <button v-if="it.price !== null" class="black" :disabled="full" @click="open({ kind: 'pay', id, way: 'buy' })">Acheter</button>
      </div>
    </div>
  </template>
</template>
