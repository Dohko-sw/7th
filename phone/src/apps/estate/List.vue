<script setup lang="ts">
import { Building2, SquareParking, Warehouse } from 'lucide-vue-next'
import { dollars } from '../../format'
import Photo from '../group/Photo.vue'
import { agency, counted, offers, open } from './estate'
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
      <template v-for="{ ad: a, block: b, price } in offers ?? []" :key="(a ?? b)?.id">
        <button v-if="b" class="white ad" @click="open({ kind: 'block', id: b.id })">
          <Photo :id="b.id" :has="b.photo" route="est.photo" />
          <span class="mark"><Building2 />Immeuble</span>
          <span class="over"><Warehouse v-if="b.bays.length" /></span>
          <span class="told">
            <b>{{ b.name }}</b>
            <small v-if="place(b.id)">{{ place(b.id) }}</small>
            <span class="prices">
              <strong><i>À partir de</i> {{ dollars(price) }}</strong>
            </span>
            <small>{{ b.mine === null ? `${counted(b.kinds.length, 'intérieur')} au choix` : 'Tu y as ton appart' }}</small>
          </span>
        </button>
        <button v-else-if="a" class="white ad" @click="open({ kind: 'ad', id: a.id })">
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
      </template>
      <p v-if="offers && !offers.length" class="empty">Aucun logement {{ { all: 'à vendre ou à louer', buy: 'à vendre', rent: 'à louer' }[agency.only] }} pour le moment.</p>
    </div>
  </div>
</template>
