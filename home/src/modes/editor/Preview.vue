<script setup lang="ts">
// A piece seen large, beside the shelf.
import { Star } from 'lucide-vue-next'
import { computed, watch } from 'vue'
import { drawing } from '@/icons'
import type { Placed, Thing } from '@/messages'
import { favour, favourites, metres, picture, pictures, stock } from '@/store'

const props = defineProps<{ thing: Thing }>()
watch(
  () => props.thing.key,
  (k) => picture([k]),
  { immediate: true },
)
const PLACE: Record<Placed, string> = { floor: 'Se pose au sol', wall: "S'accroche au mur", ceiling: 'Se fixe au plafond', small: 'Se pose partout' }
const category = computed(() => stock.value.categories.find((c) => c.id === props.thing.category)?.title)
const sides = computed(() => {
  const [wide, deep, high] = props.thing.size
  return [
    ['Largeur', wide],
    ['Profondeur', deep],
    ['Hauteur', high],
  ] as const
})
const loved = computed(() => favourites.value.includes(props.thing.key))
</script>

<template>
  <figure class="preview">
    <div class="photo" :class="{ bare: !pictures.get(thing.key) }">
      <img v-if="pictures.get(thing.key)" :src="pictures.get(thing.key) ?? ''" alt="" />
      <component :is="drawing(thing)" v-else size="6rem" />
    </div>
    <figcaption>
      <h2>{{ thing.name }}</h2>
      <p class="soft">{{ category }}</p>
      <dl>
        <template v-for="[label, cm] in sides" :key="label">
          <dt class="soft">{{ label }}</dt>
          <dd>{{ metres(cm) }}</dd>
        </template>
      </dl>
      <p class="place">{{ thing.good_for ?? PLACE[thing.place] }}</p>
      <button class="love" :class="{ on: loved }" @click="favour(thing.key)"><Star size="1.125rem" />{{ loved ? 'En favori' : 'Favori' }}</button>
    </figcaption>
  </figure>
</template>

<style scoped>
.preview {
  flex: none;
  display: flex;
  gap: 1rem;
  width: 25.5rem;
}
.photo {
  flex: none;
  display: grid;
  place-items: center;
  overflow: hidden;
  height: 100%;
  aspect-ratio: 1;
  border-radius: 1rem;
  background: var(--studio);
}
.photo.bare {
  background: var(--press);
  color: var(--sky);
}
img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
svg {
  stroke-width: 1.1;
}
figcaption {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
h2 {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-height: 1.2;
}
dl {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 0.125rem 0.5rem;
  margin: 0.75rem 0 0.5rem;
  font-size: 0.9375rem;
}
dd {
  font-weight: 650;
}
.place {
  font-size: 0.9375rem;
}
.love {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  margin-top: auto;
  color: var(--soft);
  font-weight: 600;
}
.love svg {
  stroke-width: 1.75;
}
.love:hover,
.love.on {
  color: var(--sky);
}
.love.on svg {
  fill: currentColor;
}
</style>
