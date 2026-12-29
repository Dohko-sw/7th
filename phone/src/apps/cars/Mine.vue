<script setup lang="ts">
import { computed } from 'vue'
import { ChevronRight } from 'lucide-vue-next'
import { open, owned, shop, show, type Owned } from './cars'
import Photo from './Photo.vue'

function place(c: Owned): string {
  if (c.out) return 'Dehors'
  if (c.spot) return 'Parking'
  if (c.group) return `Base de ${c.group}`
  return c.home ?? (shop.room?.garages.length ? 'Dans tes garages' : 'Sans garage')
}
/** Two homes may have the same name. */
const key = (c: Owned): string => (c.out || c.spot ? place(c) : `${place(c)}/${c.home_id ?? ''}`)
/** By where they are, those that are out first. */
const places = computed(() => {
  const all = new Map<string, Owned[]>()
  const last = (c: Owned): number => (c.out ? 0 : c.spot ? 1 : 2)
  for (const c of [...(owned.value ?? [])].sort((a, b) => last(a) - last(b))) all.set(key(c), [...(all.get(key(c)) ?? []), c])
  return [...all].map(([id, cars]) => {
    const g = cars[0].out || cars[0].spot ? undefined : shop.room?.garages.find((x) => x.home === cars[0].home_id)
    return { id, name: place(cars[0]), cars, room: g ? `${g.has}/${g.most}` : '' }
  })
})
const under = (c: Owned): string => (c.out || c.spot ? (c.group ? `Base de ${c.group}` : (c.home ?? '')) : '')
</script>

<template>
  <div class="shop">
    <header><b class="title">Mes véhicules</b></header>
    <div class="scroll tabbed">
      <template v-for="p in places" :key="p.id">
        <h2>
          <span>{{ p.name }}</span
          ><small v-if="p.room">{{ p.room }}</small>
        </h2>
        <button v-for="c in p.cars" :key="c.id" class="white line thing" @click="open({ kind: 'owned', car: c })">
          <Photo :id="c.model" />
          <span class="grow"
            ><b>{{ c.name }}</b
            ><small v-if="under(c)">{{ under(c) }}</small></span
          >
          <ChevronRight class="next" />
        </button>
      </template>
      <template v-if="owned && !owned.length">
        <p class="empty">Tu n’as pas encore de véhicule.</p>
        <button class="black" @click="show('list')">Voir le catalogue</button>
      </template>
    </div>
  </div>
</template>
