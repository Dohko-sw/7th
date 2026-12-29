<script setup lang="ts">
import { Camera, Check, House, Trash2, Warehouse } from 'lucide-vue-next'
import { computed, reactive, ref } from 'vue'
import { ask, say } from '@/host'
import { MOST_ABOUT, MOST_NAME, MOST_PRICE, type HomeForm } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import Switch from '@/parts/Switch.vue'
import Tier from '@/parts/Tier.vue'
import { attempt, filming, money, photos, question, spaced } from '@/store'

const props = defineProps<{ home: HomeForm }>()
const form = reactive({ name: props.home.name, about: props.home.about, price: spaced(String(props.home.price || '')), shell: props.home.shell, here: !props.home.id, base: props.home.base, tier: props.home.tier })
const photo = computed(() => photos.get(props.home.id))
const busy = ref(false)
function write(e: Event): void {
  const field = e.target as HTMLInputElement
  form.price = field.value = spaced(field.value)
}
const price = computed(() => Number(form.price.replace(/\D/g, '')))
/** Why it cannot be saved yet. */
const missing = computed(() => {
  if (!form.name.trim()) return 'Donne un nom au logement.'
  if (price.value > MOST_PRICE) return `Le prix va jusqu'à ${money(MOST_PRICE)}.`
  if (!props.home.shells.some((s) => s.id === form.shell)) return 'Choisis un intérieur.'
  return ''
})
async function shoot(): Promise<void> {
  filming.value = true
  const went = await attempt(() => ask('home.photo', {}))
  if (went === undefined) filming.value = false
}
async function save(): Promise<void> {
  busy.value = true
  const { id } = props.home
  await attempt(() => ask('home.save', { id, shell: form.shell, name: form.name.trim(), about: form.about.trim(), price: price.value, here: form.here, base: form.base, tier: form.tier }))
  busy.value = false
}
/** Seen from above: its door, its garage, where the vehicles come out and its parking places. */
function outside(): void {
  const { id } = props.home
  attempt(() => (id ? ask('site.open', { id }) : ask('site.new', { shell: form.shell })))
}
function remove(): void {
  question.value = {
    title: 'Supprimer ce logement ?',
    text: "Il disparaît de la ville. Son intérieur reste dans la liste.",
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
        <button class="button" @click="outside"><Warehouse size="1.25rem" />Garage et parking</button>
        <Switch v-if="home.id" label="Déplacer sa porte là où je suis" :on="form.here" @set="(on) => (form.here = on)" />
      </div>
      <div class="right">
        <label>Nom<input v-model="form.name" class="field" :maxlength="MOST_NAME" placeholder="Villa du port" /></label>
        <Switch v-if="!home.owned" label="Base de groupe" :on="form.base" @set="(on) => (form.base = on)" />
        <p v-if="form.base" class="soft hint">Seul un groupe peut l'acheter, dans l'appli Groupe du téléphone.</p>
        <Tier v-if="form.base" :tiers="home.tiers" :now="form.tier" @set="(t) => (form.tier = t)" />
        <label>
          Prix
          <span class="price"><input :value="form.price" class="field" inputmode="numeric" maxlength="12" placeholder="250 000" @input="write" /><b>$</b></span>
        </label>
        <label>
          Description
          <textarea v-model="form.about" class="field" rows="3" :maxlength="MOST_ABOUT" placeholder="Deux chambres, vue sur la mer." />
        </label>
        <div>
          <p>Intérieur</p>
          <ul>
            <li v-for="s in home.shells" :key="s.id">
              <button :class="{ on: s.id === form.shell }" @click="form.shell = s.id">
                <House size="1.125rem" /><span class="one-line">{{ s.name }}</span><Check v-if="s.id === form.shell" size="1.125rem" />
              </button>
            </li>
          </ul>
        </div>
      </div>
    </div>
    <footer>
      <button class="button main" :disabled="!!missing || busy" @click="save"><Check size="1.25rem" />{{ home.id ? 'Enregistrer' : 'Mettre en vente' }}</button>
      <button v-if="home.id && !home.owned" class="button bad" @click="remove"><Trash2 size="1.125rem" />Supprimer</button>
      <p class="soft">{{ missing || (home.owned ? "Quelqu'un y habite : il ne peut pas être supprimé." : '') }}</p>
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
  display: flex;
  flex-direction: column;
  gap: 1.125rem;
  font-weight: 600;
}
.hint {
  margin-top: -0.75rem;
  font-weight: 500;
}
.field {
  margin-top: 0.375rem;
  font-weight: 500;
}
.price {
  position: relative;
  display: block;
}
.price b {
  position: absolute;
  right: 1rem;
  bottom: 0.8125rem;
  color: var(--soft);
}
ul {
  max-height: 11.5rem;
  margin-top: 0.375rem;
  overflow-y: auto;
}
li button {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  width: 100%;
  min-height: 2.75rem;
  padding: 0 0.875rem;
  border-radius: 0.625rem;
  font-weight: 600;
  text-align: left;
}
li button:hover {
  background: var(--press);
}
li button.on {
  background: var(--chosen);
}
li span {
  flex: 1;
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
