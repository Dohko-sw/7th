<script setup lang="ts">
// The picture of a food.
import { Apple, Beer, Citrus, Cookie, CookingPot, CupSoda, Egg, GlassWater, IceCreamBowl, Microwave, Milk, Pizza, Salad, Sandwich, type LucideIcon } from 'lucide-vue-next'
import type { FoodLook } from '@/messages'

defineProps<{ look: FoodLook }>()
const ICONS: Record<Exclude<FoodLook, 'cheese'>, LucideIcon> = {
  water: GlassWater, soda: CupSoda, juice: Citrus, milk: Milk, apple: Apple, sandwich: Sandwich, pizza: Pizza, salad: Salad, yoghurt: IceCreamBowl,
  eggs: Egg, ready: Microwave, dish: CookingPot, can: Beer, pack: Cookie,
}
</script>

<template>
  <svg v-if="look === 'cheese'" class="cheese" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 13 15 4c4 0 7 3 7 7v8H2zM2 13h20" /><circle cx="8" cy="16" r="1" /><path d="M14 19a2 2 0 0 1 4 0" />
  </svg>
  <component :is="ICONS[look] ?? Cookie" v-else size="2.25rem" />
</template>

<style scoped>
.cheese {
  width: 2.25rem;
  height: 2.25rem;
}
</style>
