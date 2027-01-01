<script setup lang="ts">
// What a home is offered as: its name, for sale or for rent, who may have it and its interior.
import { Check, House, MapPinned } from 'lucide-vue-next'
import { computed, reactive, watch } from 'vue'
import { MOST_ABOUT, MOST_NAME, MOST_PRICE, MOST_RENT, NO_SHELL, type HomeForm } from '@/messages'
import Choice from '@/parts/Choice.vue'
import Switch from '@/parts/Switch.vue'
import Tier from '@/parts/Tier.vue'
import { money, spaced } from '@/store'

export interface Sale { shell: number; name: string; about: string; price: number; base: boolean; tier: number; rent: number; sale: boolean }
/** `zone`: it has grounds, so it may be a building of the map; `door`: a way in of ours is placed. */
const props = defineProps<{ home: HomeForm; zone: boolean; door?: boolean }>()
const emit = defineEmits<{ change: [sale: Sale, missing: string] }>()

const { home } = props
const form = reactive({ name: home.name, about: home.about, price: spaced(String(home.price || '')), shell: home.shell, base: home.base, tier: home.tier, rent: spaced(String(home.rent || '')), sale: home.sale, let: home.rent > 0 })
function write(e: Event, of: 'price' | 'rent'): void {
  const field = e.target as HTMLInputElement
  form[of] = field.value = spaced(field.value)
}
const number = (text: string): number => Number(text.replace(/\D/g, ''))
const price = computed(() => number(form.price))
const rent = computed(() => (form.let && !form.base ? number(form.rent) : 0))
const sale = computed(() => form.sale || form.base)
const world = computed(() => form.shell === NO_SHELL)
/** Whoever lives there keeps what they have: a building of the map, or an interior of ours. */
const inTown = !home.owned || home.shell === NO_SHELL
/** A new base has an interior once a way into it is placed, until one is chosen here. */
let chose = home.id !== 0 || !home.base || props.door === undefined
watch(() => props.door, (door) => { if (!chose) form.shell = door ? home.shell : NO_SHELL }, { immediate: true })
function choose(shell: number): void {
  chose = true
  form.shell = shell
}
const ours = computed(() => !(home.owned && home.shell === NO_SHELL))
/** Why it cannot be saved yet. */
const missing = computed(() => {
  if (!form.name.trim()) return 'Donne-lui un nom.'
  if (!sale.value && !(form.let && !form.base)) return 'Mets-le à vendre, à louer, ou les deux.'
  if (form.let && !form.base && !rent.value) return 'Donne le loyer par jour.'
  if (rent.value > MOST_RENT) return `Le loyer va jusqu'à ${money(MOST_RENT)} par jour.`
  if (price.value > MOST_PRICE) return `Le prix va jusqu'à ${money(MOST_PRICE)}.`
  if (world.value && !props.zone) return 'Dessine la zone autour du bâtiment.'
  if (!world.value && !props.home.shells.some((s) => s.id === form.shell)) return 'Choisis un intérieur.'
  return ''
})
const say = (): void =>
  emit('change', { shell: form.shell, name: form.name.trim(), about: form.about.trim(), price: price.value, base: form.base, tier: form.tier, rent: rent.value, sale: sale.value }, missing.value)
watch([form, missing, rent, sale], say, { immediate: true })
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
    <Tier v-if="form.base" :tiers="home.tiers" :stores="home.stores" :now="form.tier" @set="(t) => (form.tier = t)" />
    <Switch v-if="!form.base" label="À vendre" :on="form.sale" @set="(on) => (form.sale = on)" />
    <label v-if="sale">
      Prix
      <span class="price"><input :value="form.price" class="field" inputmode="numeric" maxlength="12" placeholder="250 000" @input="write($event, 'price')" /><b>$</b></span>
    </label>
    <template v-if="!form.base">
      <Switch label="À louer" :on="form.let" @set="(on) => (form.let = on)" />
      <label v-if="form.let">
        Loyer par jour
        <span class="price"><input :value="form.rent" class="field" inputmode="numeric" maxlength="9" placeholder="1 500" @input="write($event, 'rent')" /><b>$</b></span>
      </label>
    </template>
    <label>
      Description
      <textarea v-model="form.about" class="field" rows="2" :maxlength="MOST_ABOUT" placeholder="Grand parking, à deux pas de l'autoroute." />
    </label>
    <div>
      <p>Intérieur</p>
      <p v-if="!props.home.shells.length && !inTown" class="soft none">Aucun intérieur : dessine-en un d'abord.</p>
      <ul>
        <li v-if="inTown">
          <button :class="{ on: world }" @click="choose(NO_SHELL)">
            <MapPinned size="1.125rem" /><span>{{ form.base ? 'Le bâtiment de la ville' : 'La maison de la ville' }}<small class="soft">On entre par ses vraies portes.</small></span><Check v-if="world" size="1.125rem" />
          </button>
        </li>
        <li v-for="s in ours ? props.home.shells : []" :key="s.id">
          <button :class="{ on: s.id === form.shell }" @click="choose(s.id)">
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
li small {
  display: block;
  font-size: 0.8125rem;
  font-weight: 500;
}
li button:has(small) {
  min-height: 3.375rem;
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
