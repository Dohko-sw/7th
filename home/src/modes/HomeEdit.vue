<script setup lang="ts">
import { Camera, Check, Trash2, Warehouse } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { ask, say } from '@/host'
import { NO_SHELL, type HomeForm } from '@/messages'
import Sale, { type Sale as Sold } from '@/parts/Sale.vue'
import Sheet from '@/parts/Sheet.vue'
import Switch from '@/parts/Switch.vue'
import { attempt, filming, photos, question } from '@/store'

const props = defineProps<{ home: HomeForm }>()
const here = ref(!props.home.id)
const sold = ref<Sold>()
/** Why it cannot be saved yet. */
const missing = ref('')
function sell(s: Sold, why: string): void {
  ;[sold.value, missing.value] = [s, why]
}
const photo = computed(() => photos.get(props.home.id))
const busy = ref(false)
async function shoot(): Promise<void> {
  filming.value = true
  const went = await attempt(() => ask('home.photo', {}))
  if (went === undefined) filming.value = false
}
async function save(): Promise<void> {
  if (!sold.value) return
  busy.value = true
  await attempt(() => ask('home.save', { id: props.home.id, here: here.value, ...sold.value! }))
  busy.value = false
}
/** Seen from above: its door, its garage, where the vehicles come out and its parking places. */
function outside(): void {
  const { id } = props.home
  attempt(() => (id ? ask('site.open', { id }) : ask('site.new', { shell: sold.value?.shell })))
}
function remove(): void {
  question.value = {
    title: 'Supprimer ce logement ?',
    text: `${props.home.owned ? "Quelqu'un y habite : il est mis dehors et remboursé, ses affaires l'attendent dans son prochain logement. " : ''}Il disparaît de la ville. Son intérieur reste dans la liste.`,
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Supprimer', bad: true, go: () => attempt(() => ask('home.delete', { id: props.home.id })) },
    ],
  }
}
</script>

<template>
  <Sheet
    :title="home.id ? 'Modifier le logement' : 'Nouveau logement'"
    :about="home.id ? `Sa porte : ${home.place}.` : `Sa porte sera là où tu te tiens : ${home.place}.`"
    wide="62rem"
    @close="say('ui.close', {})"
  >
    <div class="two">
      <div class="left">
        <div class="photo" :class="{ empty: !photo }">
          <img v-if="photo" :src="photo" alt="" />
          <p v-else class="soft">Cadre la façade avec la caméra, puis prends la photo.</p>
        </div>
        <button class="button" @click="shoot"><Camera size="1.25rem" />{{ photo ? 'Reprendre la photo' : 'Prendre la photo' }}</button>
        <button class="button" @click="outside"><Warehouse size="1.25rem" />Zone, portes et garage</button>
        <Switch v-if="home.id" label="Déplacer sa porte là où je suis" :on="here" @set="(on) => (here = on)" />
      </div>
      <!-- Whether a house of the map still has its zone, the server knows. -->
      <Sale class="right" :home="home" :zone="home.shell === NO_SHELL" @change="sell" />
    </div>
    <footer>
      <button class="button main" :disabled="!!missing || busy" @click="save"><Check size="1.25rem" />{{ home.id ? 'Enregistrer' : 'Créer' }}</button>
      <button v-if="home.id" class="button bad" @click="remove"><Trash2 size="1.125rem" />Supprimer</button>
      <p class="soft">{{ missing || (home.owned ? "Quelqu'un y habite." : '') }}</p>
    </footer>
  </Sheet>
</template>

<style scoped>
.two {
  display: grid;
  grid-template-columns: 1.1fr 1fr;
  gap: 2rem;
  min-height: 0;
}
.left {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}
.photo {
  display: grid;
  place-items: center;
  aspect-ratio: 16 / 10;
  overflow: hidden;
  border-radius: 1rem;
  background: linear-gradient(200deg, #17408f, #050913 80%);
}
.photo p {
  max-width: 17rem;
  text-align: center;
}
.photo img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.right {
  max-height: 60vh;
  overflow-y: auto;
  padding-right: 0.5rem;
}
footer {
  display: flex;
  align-items: center;
  gap: 0.625rem;
}
footer p {
  margin-left: 0.5rem;
}
</style>
