<script setup lang="ts">
// What is sold in a building: its name, the interiors one may choose there, then the garages.
import { computed, reactive, watch } from 'vue'
import { MOST_ABOUT, MOST_KINDS, MOST_NAME, MOST_PRICE, type Block, type HomeForm } from '@/messages'
import Switch from '@/parts/Switch.vue'
import { counted, money, spaced } from '@/store'

export interface BlockSale { shell: 0; name: string; about: string; price: 0; base: false; rent: 0; sale: true; block: Required<Block> }
/** `garage`: the garage and its way out are both placed. */
const props = defineProps<{ home: HomeForm; garage: boolean }>()
const emit = defineEmits<{ change: [sale: BlockSale, missing: string] }>()

interface Line { id: number; name: string; on: boolean; price: string }
const line = (id: number, name: string, price?: number): Line => ({ id, name, on: price !== undefined, price: spaced(String(price || '')) })
const { home } = props
const form = reactive({
  name: home.name,
  about: home.about,
  kinds: home.shells.map((s) => line(s.id, s.name, home.block?.kinds.find((k) => k.shell === s.id)?.price)),
  bays: home.bays.map((b) => line(b.bay, `${b.name}, ${counted(b.places, 'place', 'places')}`, home.block?.bays?.find((x) => x.bay === b.bay)?.price)),
})
function write(e: Event, of: Line): void {
  const field = e.target as HTMLInputElement
  of.price = field.value = spaced(field.value)
}
const number = (l: Line): number => Number(l.price.replace(/\D/g, ''))
const kinds = computed(() => form.kinds.filter((k) => k.on))
const bays = computed(() => (props.garage ? form.bays.filter((b) => b.on) : []))
/** Why it cannot be saved yet. */
const missing = computed(() => {
  if (!form.name.trim()) return 'Donne-lui un nom.'
  if (!kinds.value.length) return 'Choisis au moins un intérieur à vendre.'
  if (kinds.value.length > MOST_KINDS) return `${MOST_KINDS} intérieurs au plus par immeuble.`
  const all = [...kinds.value, ...bays.value]
  const free = all.find((l) => !number(l))
  if (free) return `Donne un prix à « ${free.name} ».`
  return all.some((l) => number(l) > MOST_PRICE) ? `Un prix va jusqu'à ${money(MOST_PRICE)}.` : ''
})
const say = (): void => {
  const block = { kinds: kinds.value.map((k) => ({ shell: k.id, price: number(k) })), bays: bays.value.map((b) => ({ bay: b.id, price: number(b) })) }
  emit('change', { shell: 0, name: form.name.trim(), about: form.about.trim(), price: 0, base: false, rent: 0, sale: true, block }, missing.value)
}
watch([form, bays, missing], say, { immediate: true })
</script>

<template>
  <div class="sale">
    <label>Nom<input v-model="form.name" class="field" :maxlength="MOST_NAME" placeholder="Résidence du port" /></label>
    <label>
      Description
      <textarea v-model="form.about" class="field" rows="2" :maxlength="MOST_ABOUT" placeholder="Au calme, avec vue sur la mer." />
    </label>
    <section>
      <p class="over">Intérieurs à vendre<b v-if="form.kinds.length">{{ kinds.length }} sur {{ MOST_KINDS }}</b></p>
      <p v-if="!form.kinds.length" class="soft">Aucun intérieur : dessine-en un d'abord.</p>
      <ul v-else class="long">
        <li v-for="k in form.kinds" :key="k.id">
          <Switch :label="k.name" :on="k.on" :disabled="!k.on && kinds.length >= MOST_KINDS" @set="(on) => (k.on = on)" />
          <span v-if="k.on" class="price"><input :value="k.price" class="field" inputmode="numeric" maxlength="12" :aria-label="`Prix de ${k.name}`" placeholder="Prix" @input="write($event, k)" /><b>$</b></span>
        </li>
      </ul>
    </section>
    <section>
      <p class="over">Garages à vendre</p>
      <p v-if="!garage" class="soft">Place d'abord le garage et sa sortie.</p>
      <ul>
        <li v-for="b in form.bays" :key="b.id">
          <Switch :label="b.name" :on="b.on && garage" :disabled="!garage" @set="(on) => (b.on = on)" />
          <span v-if="b.on && garage" class="price"><input :value="b.price" class="field" inputmode="numeric" maxlength="12" :aria-label="`Prix de ${b.name}`" placeholder="Prix" @input="write($event, b)" /><b>$</b></span>
        </li>
      </ul>
    </section>
  </div>
</template>

<style scoped>
.sale {
  display: flex;
  flex-direction: column;
  gap: 1rem;
  font-weight: 600;
}
label .field {
  margin-top: 0.375rem;
}
.field,
.soft {
  font-weight: 500;
}
.over {
  display: flex;
  justify-content: space-between;
  margin-bottom: 0.25rem;
}
.over b {
  color: var(--sky);
}
.long {
  max-height: 20rem;
  overflow-y: auto;
  margin-right: -0.5rem;
  padding-right: 0.5rem;
}
li {
  padding: 0.125rem 0;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
li :deep(.switch) {
  width: 100%;
  text-align: left;
}
.price {
  position: relative;
  display: block;
  margin-bottom: 0.5rem;
}
.price b {
  position: absolute;
  right: 1rem;
  bottom: 0.8125rem;
  color: var(--soft);
}
</style>
