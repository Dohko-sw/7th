<script setup lang="ts">
// The door of a building where flats are sold: one goes home, rings at someone's, or chooses a flat.
import { BellRing, Building2, KeyRound, MapPin, Pencil, Smartphone } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { ask, say } from '@/host'
import type { BlockSays } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { attempt, money, photos } from '@/store'

const props = defineProps<{ block: BlockSays }>()
const photo = computed(() => photos.get(props.block.id))
const busy = ref(false)
async function go(what: () => Promise<null>): Promise<void> {
  busy.value = true
  await attempt(what)
  busy.value = false
}
const enter = (id: number): Promise<void> => go(() => ask('home.enter', { id }))
</script>

<template>
  <Sheet :title="block.name" wide="32rem" @close="say('ui.close', {})">
    <div class="photo">
      <img v-if="photo" :src="photo" alt="" />
      <Building2 v-else size="4rem" color="var(--sky)" />
      <span class="state">{{ block.mine === null ? 'Apparts à vendre' : 'Tu habites ici' }}</span>
    </div>
    <p class="soft place"><MapPin size="1.125rem" />{{ block.place }}</p>

    <div v-if="block.mine !== null" class="ways">
      <button class="button main big" :disabled="busy" @click="enter(block.mine)"><KeyRound size="1.375rem" />Entrer chez toi</button>
      <button class="button" @click="say('home.card', { id: block.mine })">Clés et serrure</button>
    </div>
    <template v-else>
      <p v-if="block.about" class="about">{{ block.about }}</p>
      <div class="ways">
        <button class="button main big" @click="say('block.phone', { id: block.id })"><Smartphone size="1.375rem" />Choisir un appart</button>
        <p class="soft">À partir de {{ money(block.from) }}{{ block.garages ? ', avec ou sans garage' : '' }}.</p>
      </div>
    </template>
    <div class="people">
      <div v-if="block.keys.length" class="ways">
        <button v-for="k in block.keys" :key="k.home" class="button" :disabled="busy" @click="enter(k.home)"><KeyRound size="1.25rem" /><span class="one-line">Entrer chez {{ k.who }}</span></button>
      </div>

      <section>
        <h2>Sonner chez quelqu'un</h2>
        <p v-if="!block.there" class="soft">On regarde qui est là…</p>
        <p v-else-if="!block.there.length" class="soft">Personne d'autre n'est chez lui.</p>
        <ul v-else>
          <li v-for="r in block.there" :key="r.home">
            <span class="one-line">{{ r.who }}</span>
            <button class="button" :disabled="busy" @click="go(() => ask('home.ring', { id: r.home }))"><BellRing size="1.125rem" />Sonner</button>
          </li>
        </ul>
      </section>
    </div>
    <button v-if="block.admin" class="button edit" :disabled="busy" @click="go(() => ask('site.open', { id: block.id }))"><Pencil size="1.125rem" />Modifier</button>
  </Sheet>
</template>

<style scoped>
.photo {
  position: relative;
  display: grid;
  place-items: center;
  flex: none;
  height: 14rem;
  overflow: hidden;
  border-radius: 1rem;
  background: linear-gradient(200deg, #17408f, #050913 80%);
}
img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.state {
  position: absolute;
  left: 0;
  bottom: 0;
  padding: 0.5rem 2rem 0.5rem 1rem;
  clip-path: polygon(0 0, 100% 0, calc(100% - 2.5rem * var(--slant)) 100%, 0 100%);
  background: var(--chosen);
  font-weight: 650;
}
.place {
  display: flex;
  align-items: center;
  gap: 0.375rem;
}
.about {
  display: -webkit-box;
  flex: none;
  overflow: hidden;
  line-height: 1.5;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}
/* However many they are, what is above and below stays in view. */
.people {
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
  min-height: 0;
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
.people > * {
  flex: none;
}
.ways {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 0.625rem;
}
.ways p {
  text-align: center;
}
.big {
  min-height: 3.75rem;
  font-size: 1.1875rem;
}
section {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding-top: 1rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
li {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-height: 3.25rem;
}
li span {
  flex: 1;
  font-weight: 600;
}
.edit {
  flex: none;
  align-self: flex-start;
}
</style>
