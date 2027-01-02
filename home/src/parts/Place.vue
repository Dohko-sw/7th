<script setup lang="ts">
// The card of one of all that is placed: what an administrator changes of it, whoever lives there.
import { ArrowLeft, Camera, Check, DoorOpen, Footprints, MapPinned, Pencil, Trash2, Warehouse } from 'lucide-vue-next'
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { ask } from '@/host'
import { MOST_ABOUT, MOST_NAME, MOST_PRICE, MOST_RENT, NO_SHELL, type Change, type HomeForm } from '@/messages'
import BlockSale, { type BlockSale as Sold } from '@/parts/BlockSale.vue'
import Interiors from '@/parts/Interiors.vue'
import Plan from '@/parts/Plan.vue'
import Sheet from '@/parts/Sheet.vue'
import Switch from '@/parts/Switch.vue'
import Tier from '@/parts/Tier.vue'
import { bayName, room, wantRoom, type Row } from '@/places'
import { attempt, back, counted, distance, filming, money, photos, places, question, shells, spaced, stock, tell } from '@/store'

const props = defineProps<{ row: Row }>()
/** `again`: the photo shown is one that was not kept. `open`: the building it is in. */
const emit = defineEmits<{ close: [again: boolean]; open: [id: number] }>()

const is = computed(() => props.row.is)
const sold = computed(() => props.row.sold)
const old = computed(() => places.value.old)
const block = computed(() => is.value.kind === 'block' && !sold.value)
/** A flat: its name, its price and its photo are its building's. */
const part = computed(() => !!is.value.of)
const base = computed(() => is.value.kind === 'base')
const lived = computed(() => !!is.value.who)
const world = computed(() => is.value.shell === NO_SHELL)

interface Form { name: string; about: string; price: string; rent: string; sale: boolean; let: boolean; tier: number; /** A number, or the key of one that is there at once. */ shell: number | string; bay: number }
const were = (r: Row): Form => ({
  name: r.sold ? r.name : r.is.name,
  about: r.sold ? (r.sold.about ?? '') : r.is.about,
  price: spaced(String(r.sold ? r.sold.price : r.is.price)),
  rent: spaced(String(r.is.rent || '')),
  sale: r.is.sale,
  let: r.is.rent > 0,
  tier: r.is.tier,
  shell: r.is.shell,
  bay: r.sold?.bay ?? r.is.bay,
})
const kept = ref(were(props.row))
let adopts = false
const form = reactive<Form>({ ...kept.value })
/** What another administrator changed meanwhile, but for what is being changed here. */
watch(() => props.row, (r) => {
  const now = were(r)
  for (const k of Object.keys(now) as (keyof Form)[]) if (form[k] === kept.value[k]) Object.assign(form, { [k]: now[k] })
  // The one that was there at once has a number since.
  if (adopts) [form.shell, adopts] = [now.shell, false]
  kept.value = now
})
function write(e: Event, of: 'price' | 'rent'): void {
  const field = e.target as HTMLInputElement
  form[of] = field.value = spaced(field.value)
}
const number = (text: string): number => Number(text.replace(/\D/g, ''))

// What is sold in a building has its own form.
const form0: HomeForm = {
  ...props.row.is, owned: false, base: false, tiers: [], rent: 0, sale: true, price: 0, shells: shells.value, block: props.row.is.block ?? null,
  bays: places.value.bays.map((b) => ({ ...b, name: bayName(props.row.is.block?.bays?.find((x) => x.bay === b.bay) ?? { bay: b.bay, price: 0 }, places.value.bays) })),
}
const sale = ref<Sold>()
const saleMissing = ref('')
const offers = computed(() => {
  const had = is.value.block?.bays ?? []
  const s = sale.value?.block
  return s && { kinds: s.kinds, bays: s.bays.map((b) => ({ ...had.find((h) => h.bay === b.bay), ...b })) }
})
/** As it was before it is changed here: another administrator may change it meanwhile. */
const offersKept = ref('')
function sell(s: Sold, why: string): void {
  ;[sale.value, saleMissing.value] = [s, why]
  offersKept.value ||= JSON.stringify(offers.value)
}

const change = computed((): Change => {
  const c: Change = { id: is.value.id }
  const was = kept.value
  if (block.value) {
    const s = sale.value
    if (!s) return c
    if (s.name !== is.value.name) c.name = s.name
    if (s.about !== is.value.about.trim()) c.about = s.about
    if (JSON.stringify(offers.value) !== offersKept.value) c.block = offers.value
    return c
  }
  const text = (k: 'name' | 'about'): boolean => form[k].trim() !== was[k].trim()
  if (sold.value) {
    const b = is.value.block!
    if (!text('name') && !text('about') && form.price === was.price && form.bay === was.bay) return c
    const usual = places.value.bays.find((x) => x.bay === sold.value!.bay)?.name
    // With its usual name, another garage has its own.
    const name = form.name.trim() === usual ? '' : form.name.trim()
    const now = { bay: form.bay, price: number(form.price), name, about: form.about.trim() }
    c.block = { kinds: b.kinds, bays: (b.bays ?? []).map((x) => (x.bay === sold.value!.bay ? now : x)) }
    return c
  }
  if (typeof form.shell === 'number' && form.shell !== was.shell) c.shell = form.shell
  if (part.value) {
    if (form.bay !== was.bay) c.bay = form.bay
    return c
  }
  if (text('name')) c.name = form.name.trim()
  if (text('about')) c.about = form.about.trim()
  if (number(form.price) !== number(was.price)) c.price = number(form.price)
  if (base.value) {
    if (form.tier !== was.tier) c.tier = form.tier
    return c
  }
  const rent = form.let ? number(form.rent) : 0
  if (rent !== is.value.rent) c.rent = rent
  if (form.sale !== was.sale) c.sale = form.sale
  return c
})
const shot = ref(false)
const ready = computed(() => (typeof form.shell === 'string' ? form.shell : undefined))
const dirty = computed(() => Object.keys(change.value).length > 1 || !!ready.value || shot.value)

/** Why it cannot be saved yet. */
const missing = computed(() => {
  if (block.value) return saleMissing.value
  if (part.value) {
    const many = places.value.bays.find((b) => b.bay === form.bay)?.places ?? 0
    return form.bay !== kept.value.bay && is.value.cars > many ? `${counted(is.value.cars, 'véhicule y est rangé', 'véhicules y sont rangés')} : ce garage n'a pas assez de places.` : ''
  }
  if (!form.name.trim()) return 'Donne-lui un nom.'
  if (number(form.price) > MOST_PRICE) return `Le prix va jusqu'à ${money(MOST_PRICE)}.`
  if (sold.value || base.value) return ''
  if (!form.sale && !form.let) return 'Mets-le à vendre, à louer, ou les deux.'
  if (form.let && !number(form.rent)) return 'Donne le loyer par jour.'
  return number(form.rent) > MOST_RENT ? `Le loyer va jusqu'à ${money(MOST_RENT)} par jour.` : ''
})

// Its interior, and the one chosen instead.
const picking = ref(false)
const made = computed(() => stock.value.ready.find((r) => r.key === ready.value))
watch(() => [form.shell, is.value.shell, form.bay], () => {
  if (old.value) return
  if (sold.value) return wantRoom(-form.bay, shells.value)
  for (const s of [form.shell, is.value.shell]) if (typeof s === 'number') wantRoom(s, shells.value)
}, { immediate: true })
const seen = computed(() => (made.value ? undefined : room(sold.value ? -form.bay : Number(form.shell), shells.value)))
const walls = computed(() => made.value?.walls ?? seen.value?.walls)
const inside = computed(() => made.value?.name ?? (form.shell === is.value.shell ? is.value.inside : shells.value.find((s) => s.id === form.shell)?.name) ?? '')
const other = computed(() => form.shell !== kept.value.shell)
/** What becomes of what is stored, said before it is saved. */
const warned = computed(() => {
  if (!other.value) return ''
  const now = made.value ? made.value.stores : room(Number(form.shell), shells.value)?.stores
  const was = room(is.value.shell, shells.value)?.stores ?? 0
  if (is.value.stored && now === 0) return 'Cet intérieur n’a pas de point de stockage : ce qui est rangé est gardé, et revient dès qu’il y en a un.'
  if (is.value.stored && now !== undefined && now < was) return `${counted(now, 'point', 'points')} de stockage au lieu de ${was} : tout ce qui est rangé y sera.`
  return lived.value ? 'Tout ce qui est rangé y reste. Ceux qui sont dedans se retrouvent devant la porte.' : ''
})

const busy = ref(false)
async function save(): Promise<void> {
  if (busy.value || missing.value || !dirty.value) return
  busy.value = true
  const wrote = JSON.stringify(offers.value)
  const moves = !!sold.value && form.bay !== kept.value.bay
  const done = await attempt(() => ask('place.save', { change: change.value, ready: ready.value, photo: shot.value }))
  busy.value = false
  if (done === undefined) return
  shot.value = false
  offersKept.value = wrote ?? ''
  adopts = !!ready.value
  tell('Enregistré.', true)
  // It is another line of the list now.
  if (moves) emit('close', false)
}
async function shoot(): Promise<void> {
  filming.value = true
  if ((await attempt(() => ask('place.photo', { id: is.value.id }))) === undefined) filming.value = false
}
const photo = computed(() => photos.get(props.row.photo))
// The one that comes as the camera is put away.
watch([filming, photo], ([on, now], [was, old]) => {
  if (was && !on && now !== old) shot.value = true
})

const go = (): unknown => attempt(() => ask('place.go', { id: is.value.id }))
const see = (shell?: number): unknown => attempt(() => ask('place.see', { id: is.value.id, shell }))
const outside = (): unknown => attempt(() => ask('site.open', { id: is.value.of || is.value.id }))
const lost = computed(() => {
  if (is.value.kind === 'block') return 'Tous ceux qui y habitent sont remboursés, et gardent leurs affaires et leurs véhicules. '
  if (!lived.value) return ''
  return base.value ? 'Un groupe l’a achetée : il est remboursé et garde son coffre. ' : "Quelqu'un y habite : il est mis dehors et remboursé, ses affaires l'attendent dans son prochain logement. "
})
function remove(): void {
  const unsell = async (): Promise<void> => {
    const done = await attempt(() => ask('place.save', { change: { id: is.value.id, block: { kinds: is.value.block!.kinds, bays: is.value.block!.bays!.filter((b) => b.bay !== sold.value!.bay) } }, photo: false }))
    if (done !== undefined) emit('close', false)
  }
  question.value = {
    title: sold.value ? `Ne plus vendre « ${props.row.name} » ?` : `Supprimer « ${props.row.name} » ?`,
    text: sold.value ? 'Ceux qui l’ont acheté gardent le leur.' : `${lost.value}${is.value.kind === 'block' ? "L'immeuble disparaît de la ville. Ses intérieurs restent" : `${base.value ? 'La base' : 'Le logement'} disparaît de la ville. Son intérieur reste`} dans la liste.`,
    ways: [
      { label: 'Garder', go: () => {} },
      { label: sold.value ? 'Ne plus le vendre' : 'Supprimer', bad: true, go: () => (sold.value ? unsell() : attempt(() => ask('home.delete', { id: is.value.id }))) },
    ],
  }
}
/** Away from the card, by any way: what is not saved is asked about. */
function away(to: () => unknown): void {
  if (!dirty.value) return void to()
  question.value = {
    title: 'Quitter sans enregistrer ?',
    text: 'Ce que tu viens de changer sur cette fiche sera perdu.',
    ways: [
      { label: 'Rester', go: () => {} },
      { label: 'Quitter', bad: true, go: to },
    ],
  }
}
const close = (): void => away(() => emit('close', shot.value))
onMounted(() => (back.value = () => (picking.value ? (picking.value = false) : close())))
onBeforeUnmount(() => (back.value = null))

const about = computed(() => [sold.value ? props.row.what : lived.value ? `${is.value.rented ? 'Loué par' : base.value ? 'Base de' : 'Habité par'} ${is.value.who}` : props.row.who || 'Libre', is.value.place, distance(is.value.far)].join(' · '))
/** The garages a flat may have, or that are not sold yet in this building. */
const bays = computed(() => {
  const all = places.value.bays
  if (!sold.value) return [{ bay: 0, name: 'Sans garage', places: 0 }, ...all]
  const taken = (is.value.block?.bays ?? []).map((b) => b.bay)
  return all.filter((b) => b.bay === sold.value!.bay || !taken.includes(b.bay))
})
const over = computed(() => places.value.places?.find((p) => p.id === is.value.of))
const has = computed(() => {
  const g = is.value.garage ? `Garage${is.value.cars ? `, ${counted(is.value.cars, 'véhicule rangé', 'véhicules rangés')}` : ''}` : 'Sans garage'
  return is.value.spots ? `${g} · ${counted(is.value.spots, 'place dehors', 'places dehors')}` : g
})
</script>

<template>
  <Interiors v-if="picking" :now="form.shell" @close="picking = false" @pick="(s) => ((form.shell = s), (picking = false))" />
  <Sheet v-else :title="row.name" :about="about" wide="68rem" @close="close">
    <div class="two">
      <div class="left">
        <div class="photo" :class="{ empty: !photo }">
          <img v-if="photo" :src="photo" alt="" />
          <p v-else class="soft">{{ part || sold ? 'Son immeuble n’a pas encore de photo.' : 'Pas encore de photo.' }}</p>
        </div>
        <button v-if="!part && !sold && !old" class="button" title="Place-toi devant la façade, puis prends la photo" @click="shoot"><Camera size="1.25rem" />{{ photo ? 'Reprendre la photo' : 'Prendre la photo' }}</button>
        <div class="ways">
          <button class="button" @click="away(go)"><Footprints size="1.25rem" />Y aller</button>
          <button v-if="!old && (sold || block || !world)" class="button" @click="away(() => see(sold ? -sold.bay : undefined))"><DoorOpen size="1.25rem" />Entrer</button>
          <button class="button" @click="away(outside)"><MapPinned size="1.25rem" />Déplacer / zone</button>
          <button v-if="!old && is.kind === 'unit' && is.bay" class="button" @click="away(() => see(-is.bay))"><Warehouse size="1.25rem" />Voir le garage</button>
        </div>
        <p v-if="!part && !sold && !block" class="has"><Warehouse size="1.25rem" />{{ has }}</p>
      </div>

      <p v-if="old" class="right soft">Ce serveur ne sait pas encore changer un logement d'ici. « Déplacer / zone » ouvre ce qu'il permet.</p>
      <BlockSale v-else-if="block" class="right" :home="form0" :garage="is.garage" @change="sell" />
      <div v-else class="right">
        <template v-if="!part">
          <label>Nom<input v-model="form.name" class="field" :maxlength="MOST_NAME" /></label>
          <Tier v-if="base" :tiers="places.tiers" :stores="places.stores" :now="form.tier" @set="(t) => (form.tier = t)" />
          <div class="prices">
            <div>
              <Switch v-if="!sold && !base" label="À vendre" :on="form.sale" @set="(on) => (form.sale = on)" />
              <label v-if="sold || base || form.sale">
                Prix
                <span class="price"><input :value="form.price" class="field" inputmode="numeric" maxlength="12" @input="write($event, 'price')" /><b>$</b></span>
              </label>
            </div>
            <div v-if="!sold && !base">
              <Switch label="À louer" :on="form.let" @set="(on) => (form.let = on)" />
              <label v-if="form.let">
                Loyer par jour
                <span class="price"><input :value="form.rent" class="field" inputmode="numeric" maxlength="9" placeholder="1 500" @input="write($event, 'rent')" /><b>$</b></span>
              </label>
            </div>
          </div>
          <label>Description<textarea v-model="form.about" class="field" rows="3" :maxlength="MOST_ABOUT" /></label>
        </template>
        <p v-else class="of soft">
          <span>{{ is.kind === 'unit' ? 'Son nom et sa photo sont ceux de l’immeuble.' : 'Son nom et sa photo sont ceux du bâtiment.' }}</span>
          <button v-if="over" class="button" @click="away(() => emit('open', over!.id))"><Pencil size="1.125rem" />Ouvrir « {{ over.name }} »</button>
        </p>

        <div v-if="!sold" class="inside">
          <Plan v-if="walls" :walls="walls" /><MapPinned v-else-if="world" class="town" size="2rem" /><span v-else />
          <div>
            <p>Intérieur</p>
            <b class="one-line">{{ world && !other ? 'Ses vraies pièces' : inside }}</b>
            <p v-if="world" class="soft small">Pour un intérieur à toi, place d'abord une entrée avec « Déplacer / zone ».</p>
          </div>
          <button v-if="!world" class="button" @click="picking = true">Changer</button>
        </div>
        <p v-if="warned" class="warned">{{ warned }}</p>

        <div v-if="sold || (is.kind === 'unit' && over?.garage)">
          <p>{{ sold ? 'Intérieur du garage' : 'Garage' }}</p>
          <div class="bays">
            <button v-for="b in bays" :key="b.bay" role="radio" :aria-checked="b.bay === form.bay" @click="form.bay = b.bay">
              <b>{{ b.name }}</b><small>{{ b.places ? counted(b.places, 'place', 'places') : 'Aucune place' }}</small>
            </button>
          </div>
        </div>
        <Plan v-if="sold" class="bay" :walls="walls" />
      </div>
    </div>
    <footer>
      <button class="button" @click="close"><ArrowLeft size="1.25rem" />Retour</button>
      <button v-if="!old" class="button main" :disabled="!!missing || !dirty || busy" @click="save"><Check size="1.25rem" />Enregistrer</button>
      <p class="soft">{{ missing }}</p>
      <button v-if="!part && !(old && sold)" class="button bad" @click="remove"><Trash2 size="1.125rem" />{{ sold ? 'Ne plus le vendre' : 'Supprimer' }}</button>
    </footer>
  </Sheet>
</template>

<style scoped>
.two {
  display: grid;
  grid-template-columns: 1fr 1.15fr;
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
  aspect-ratio: 16 / 9;
  overflow: hidden;
  border-radius: 1rem;
  background: linear-gradient(200deg, #17408f, #050913 80%);
}
.photo img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.ways {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0.625rem;
}
.has {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  min-height: 2.75rem;
  font-weight: 600;
}
.has svg {
  color: var(--sky);
}
.right {
  display: flex;
  flex-direction: column;
  gap: 1rem;
  max-height: 62vh;
  overflow-y: auto;
  padding-right: 0.5rem;
  font-weight: 600;
}
p.right {
  font-weight: 500;
}
label .field {
  margin-top: 0.375rem;
  font-weight: 500;
}
.prices {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 1.5rem;
}
.prices :deep(.switch) {
  width: 100%;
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
.of {
  display: grid;
  justify-items: start;
  gap: 0.75rem;
  font-weight: 500;
}
.of .button {
  color: var(--paper);
}
.inside {
  display: grid;
  grid-template-columns: 8rem 1fr auto;
  align-items: center;
  gap: 1rem;
  padding: 0.75rem 1rem;
  border-radius: 1rem;
  background: rgb(124 180 255 / 8%);
}
.inside > div {
  min-width: 0;
}
.inside b {
  display: block;
  font-size: 1.125rem;
}
.inside p {
  color: var(--soft);
}
.inside > svg {
  width: 100%;
  height: 4.5rem;
}
.inside .town {
  height: 2rem;
  color: var(--sky);
}
.small {
  font-size: 0.9375rem;
  font-weight: 500;
}
.warned {
  margin-top: -0.375rem;
  color: var(--sky);
}
.bays {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0.5rem;
  margin-top: 0.375rem;
}
.bays button {
  display: grid;
  padding: 0.5rem 0.875rem;
  border-radius: 0.75rem;
  background: var(--press);
  text-align: left;
}
.bays button:hover {
  background: var(--over);
}
.bays button[aria-checked='true'] {
  background: var(--chosen);
}
.bays small {
  color: var(--soft);
  font-size: 0.9375rem;
}
.bays [aria-checked='true'] small {
  color: var(--paper);
}
.bay {
  height: 8rem;
}
footer {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  padding-right: 1.5rem;
}
footer p {
  flex: 1;
  margin-left: 0.5rem;
}
</style>
