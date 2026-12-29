<script setup lang="ts">
// What a home is sold as: its name, its price, who may buy it and the interior behind its door.
import { Check, House } from 'lucide-vue-next'
import { computed, reactive, watch } from 'vue'
import { MOST_ABOUT, MOST_NAME, MOST_PRICE, type HomeForm } from '@/messages'
import Choice from '@/parts/Choice.vue'
import Tier from '@/parts/Tier.vue'
import { money, spaced } from '@/store'

export interface Sale { shell: number; name: string; about: string; price: number; base: boolean; tier: number }
const props = defineProps<{ home: HomeForm }>()
const emit = defineEmits<{ change: [sale: Sale, missing: string] }>()

const { home } = props
const form = reactive({ name: home.name, about: home.about, price: spaced(String(home.price || '')), shell: home.shell, base: home.base, tier: home.tier })
function write(e: Event): void {
  const field = e.target as HTMLInputElement
  form.price = field.value = spaced(field.value)
}
const price = computed(() => Number(form.price.replace(/\D/g, '')))
/** Why it cannot be saved yet. */
const missing = computed(() => {
  if (!form.name.trim()) return 'Donne-lui un nom.'
  if (price.value > MOST_PRICE) return `Le prix va jusqu'à ${money(MOST_PRICE)}.`
  if (!props.home.shells.some((s) => s.id === form.shell)) return 'Choisis un intérieur.'
  return ''
})
const say = (): void =>
  emit('change', { shell: form.shell, name: form.name.trim(), about: form.about.trim(), price: price.value, base: form.base, tier: form.tier }, missing.value)
watch([form, missing], say, { immediate: true })
const BUYERS = [
  { is: 1, label: 'Un groupe' },
  { is: 0, label: 'Un joueur' },
]
</script>

<template>
  <div class="sale">
    <label>Nom<input v-model="form.name" class="field" :maxlength="MOST_NAME" placeholder="Entrepôt du port" /></label>
    <div v-if="!home.owned">
      <p class="over">Qui peut l'acheter</p>
      <Choice :ways="BUYERS" :now="form.base ? 1 : 0" @set="(b) => (form.base = b === 1)" />
    </div>
    <Tier v-if="form.base" :tiers="home.tiers" :now="form.tier" @set="(t) => (form.tier = t)" />
    <label>
      Prix
      <span class="price"><input :value="form.price" class="field" inputmode="numeric" maxlength="12" placeholder="250 000" @input="write" /><b>$</b></span>
    </label>
    <label>
      Description
      <textarea v-model="form.about" class="field" rows="2" :maxlength="MOST_ABOUT" placeholder="Grand parking, à deux pas de l'autoroute." />
    </label>
    <div>
      <p>Intérieur derrière la porte</p>
      <p v-if="!props.home.shells.length" class="soft none">Aucun intérieur : dessine-en un d'abord.</p>
      <ul>
        <li v-for="s in props.home.shells" :key="s.id">
          <button :class="{ on: s.id === form.shell }" @click="form.shell = s.id">
            <House size="1.125rem" /><span class="one-line">{{ s.name }}</span><Check v-if="s.id === form.shell" size="1.125rem" />
          </button>
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.sale {
  display: flex;
  flex-direction: column;
  gap: 0.875rem;
  font-weight: 600;
}
.over {
  margin-bottom: 0.375rem;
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
.none {
  font-weight: 500;
}
ul {
  max-height: 8.5rem;
  margin-top: 0.375rem;
  overflow-y: auto;
}
li button {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  width: 100%;
  min-height: 2.625rem;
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
</style>
