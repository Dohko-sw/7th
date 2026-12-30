<script setup lang="ts">
import { SquareParking, Warehouse } from 'lucide-vue-next'
import { dollars } from '../../format'
import Photo from '../group/Photo.vue'
import { ads, agency, open } from './estate'
import { place } from './places'

const ONLY = [
  { is: 'all', name: 'Tout' },
  { is: 'buy', name: 'À vendre' },
  { is: 'rent', name: 'À louer' },
] as const
</script>

<template>
  <div class="shop">
    <header><b class="title">Immobilier</b></header>
    <div class="only">
      <button v-for="o in ONLY" :key="o.is" :class="{ on: agency.only === o.is }" @click="agency.only = o.is">{{ o.name }}</button>
    </div>
    <div class="scroll tabbed">
      <button v-for="a in ads ?? []" :key="a.id" class="white ad" @click="open({ kind: 'ad', id: a.id })">
        <Photo :id="a.id" :has="a.photo" route="est.photo" />
        <span class="over"><Warehouse v-if="a.garage" /><SquareParking v-if="a.spots" /></span>
        <span class="told">
          <b>{{ a.name }}</b>
          <small v-if="place(a.id)">{{ place(a.id) }}</small>
          <span class="prices">
            <strong v-if="a.price !== null">{{ dollars(a.price) }}</strong>
            <strong v-if="a.rent !== null" :class="{ also: a.price !== null }">{{ dollars(a.rent) }} <i>par jour</i></strong>
          </span>
        </span>
      </button>
      <p v-if="ads && !ads.length" class="empty">Aucun logement {{ { all: 'à vendre ou à louer', buy: 'à vendre', rent: 'à louer' }[agency.only] }} pour le moment.</p>
    </div>
  </div>
</template>
