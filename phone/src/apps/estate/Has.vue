<script setup lang="ts">
// What a home has besides its rooms.
import { computed } from 'vue'
import { Building2, House, MapPin, SquareParking, Warehouse } from 'lucide-vue-next'
import { counted, type BlockAd, type Home, type Mine } from './estate'
import { place } from './places'

const props = defineProps<{ home: Home | BlockAd | Mine }>()
const kinds = computed(() => ('kinds' in props.home ? props.home.kinds.length : 0))
/** What a flat in a building has is told apart. */
const unit = computed(() => 'block' in props.home && !!props.home.block)
</script>

<template>
  <ul class="has">
    <li v-if="place(home.id)"><MapPin />{{ place(home.id) }}</li>
    <li v-if="kinds"><Building2 />{{ counted(kinds, 'intérieur') }} au choix</li>
    <li v-else-if="!unit"><House />{{ home.world ? 'Maison de la ville' : 'Intérieur privé' }}</li>
    <li v-if="home.garage && !kinds && !unit"><Warehouse />Garage</li>
    <li v-if="home.spots"><SquareParking />{{ counted(home.spots, 'place') }}</li>
    <slot />
  </ul>
</template>
