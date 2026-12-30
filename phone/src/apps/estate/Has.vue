<script setup lang="ts">
// What a home has besides its rooms.
import { House, MapPin, SquareParking, Warehouse } from 'lucide-vue-next'
import type { Home } from './estate'
import { place } from './places'

defineProps<{ home: Home }>()
</script>

<template>
  <ul class="has">
    <li v-if="place(home.id)"><MapPin />{{ place(home.id) }}</li>
    <li><House />{{ home.world ? 'Maison de la ville' : 'Intérieur privé' }}</li>
    <li v-if="home.garage"><Warehouse />Garage</li>
    <li v-if="home.spots"><SquareParking />{{ home.spots === 1 ? '1 place' : `${home.spots} places` }}</li>
  </ul>
</template>
