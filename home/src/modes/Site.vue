<script setup lang="ts">
// The outside of a base or of a home, drawn over the world from above: one step after the other, then its sale.
import { Camera, Check, CheckCheck, DoorOpen, KeyRound, RotateCcw, RotateCw, Scan, SquareDashed, SquareParking, Tag, Trash2, Warehouse } from 'lucide-vue-next'
import { computed, onMounted, ref } from 'vue'
import { ask, say } from '@/host'
import { MOST_SPOTS, type HomeForm, type SiteView, type Step } from '@/messages'
import Ground from '@/parts/Ground.vue'
import Sale, { type Sale as Sold } from '@/parts/Sale.vue'
import { attempt, filming, lay, onLeave, photos, question, tell } from '@/store'

const props = defineProps<{ view: SiteView; home: HomeForm }>()
const STEPS: { is: Step; icon: typeof Tag; label: string; about: string; must?: boolean }[] = [
  { is: 'zone', icon: SquareDashed, label: 'Zone', about: 'Clique au sol tout autour du terrain, puis reclique sur le premier point.' },
  { is: 'doors', icon: KeyRound, label: 'Portes à clé', about: "Clique sur les portes à verrouiller. Celui qui achète ou loue a la clé pour les ouvrir et les fermer." },
  { is: 'door', icon: DoorOpen, label: 'Entrée', about: 'Clique devant la porte du bâtiment : la flèche montre par où tu ressors.', must: true },
  { is: 'garage', icon: Warehouse, label: 'Garage', about: 'Clique là où tu veux ranger et ressortir les véhicules.' },
  { is: 'exit', icon: Scan, label: 'Sortie des véhicules', about: 'Clique là où les véhicules sortent du garage, et garde le clic pour tourner la flèche vers leur avant.' },
  { is: 'spots', icon: SquareParking, label: 'Parking', about: 'Clique pour poser une place : le véhicule que tu y laisses reste visible, fermé à clé, et personne ne monte dedans.' },
  { is: 'sale', icon: Tag, label: 'Offre', about: "Choisis l'intérieur, le prix, le loyer et la photo." },
]
const SPOT_KEYS: [string, string][] = [
  ['R ou clic gardé', 'tourner la place'],
  ['Suppr', 'la retirer'],
]
const now = computed(() => STEPS.findIndex((s) => s.is === props.view.step))
const step = computed(() => STEPS[now.value])
const steps = computed(() => STEPS.map((s) => ({ ...s, says: says(s.is), done: done(s.is) })))
const done = (s: Step): boolean =>
  ({ zone: props.view.closed, doors: props.view.keys > 0, door: props.view.door, garage: props.view.garage, exit: props.view.exit, spots: props.view.spots > 0, sale: false })[s]
const says = (s: Step): string => {
  if (s === 'zone') return props.view.closed ? `${props.view.area} m²` : props.view.corners ? `${props.view.corners} points` : 'Facultatif'
  if (s === 'doors') return props.view.keys ? `${props.view.keys} sur ${props.view.found}` : 'Facultatif'
  if (s === 'sale') return sold.value?.name || 'À remplir'
  if (s === 'spots') return props.view.spots ? `${props.view.spots} sur ${MOST_SPOTS}` : 'Facultatif'
  if (s === 'door') return done(s) ? 'Placée' : 'À placer'
  return done(s) ? (s === 'exit' ? 'Placée' : 'Placé') : 'Facultatif'
}
/** Those that point somewhere. */
const turns = computed(() => ['door', 'exit', 'spots'].includes(props.view.step))
const go = (s: Step): void => lay({ do: 'step', step: s })

const sold = ref<Sold>()
const missing = ref('')
function sell(s: Sold, why: string): void {
  sold.value = s
  missing.value = why
}
const photo = computed(() => photos.get(props.home.id))
async function shoot(): Promise<void> {
  filming.value = true
  const went = await attempt(() => ask('home.photo', {}))
  if (went === undefined) filming.value = false
}
const why = computed(() => props.view.refused || missing.value)
const busy = ref(false)
async function save(): Promise<void> {
  if (!sold.value || why.value) return tell(why.value)
  busy.value = true
  await attempt(() => ask('home.save', { id: props.home.id, here: false, ...sold.value! }))
  busy.value = false
}
function leave(): void {
  const out = (): void => say('site.leave', {})
  if (!props.view.dirty) return out()
  question.value = {
    title: 'Quitter sans enregistrer ?',
    text: 'Ce que tu as placé depuis le dernier enregistrement sera perdu.',
    ways: [
      { label: 'Rester', go: () => {} },
      { label: 'Quitter sans enregistrer', bad: true, go: out },
    ],
  }
}
onMounted(() => onLeave(leave))
</script>

<template>
  <Ground :title="home.id ? home.name : home.base ? 'Nouvelle base' : home.shell ? 'Nouveau logement' : 'Nouvelle maison'" :steps="steps" :view="view" :keys="view.step === 'spots' ? SPOT_KEYS : []" @leave="leave">
    <p v-if="view.step === 'doors' && !view.found" class="soft">{{ view.closed ? 'Aucune porte ici pour le moment. Approche la caméra du bâtiment.' : 'Dessine d’abord la zone autour du bâtiment.' }}</p>
    <div v-if="view.step !== 'sale'" class="tools">
      <button v-if="view.step === 'doors'" class="button" :disabled="!view.found || view.keys === view.found" @click="lay({ do: 'all' })"><CheckCheck size="1.125rem" />Toutes les portes</button>
      <template v-if="turns">
        <button class="button square" title="Tourner à gauche (R)" :disabled="!done(view.step)" @click="lay({ do: 'turn', by: 15 })"><RotateCcw size="1.25rem" /></button>
        <button class="button square" title="Tourner à droite (Maj R)" :disabled="!done(view.step)" @click="lay({ do: 'turn', by: -15 })"><RotateCw size="1.25rem" /></button>
      </template>
      <button class="button bad" :disabled="view.step === 'zone' ? !view.corners : !done(view.step)" @click="lay({ do: view.step === 'spots' ? 'delete' : 'clear' })">
        <Trash2 size="1.125rem" />{{ view.step === 'zone' ? 'Effacer la zone' : 'Retirer' }}
      </button>
    </div>
    <!-- Kept while another step is shown: what is written stays. -->
    <div v-show="view.step === 'sale'" class="sell">
      <Sale :home="home" :zone="view.closed" @change="sell" />
      <div class="photo" :class="{ empty: !photo }">
        <img v-if="photo" :src="photo" alt="" />
        <p v-else class="soft">Place la caméra devant le bâtiment, puis prends la photo.</p>
      </div>
      <button class="button" @click="shoot"><Camera size="1.25rem" />{{ photo ? 'Reprendre la photo' : 'Prendre la photo' }}</button>
    </div>
    <template #foot>
      <template v-if="view.step === 'sale'">
        <p v-if="why" class="soft">{{ why }}</p>
        <button class="button main" :disabled="!!why || busy" @click="save"><Check size="1.25rem" />{{ busy ? 'Envoi…' : home.id ? 'Enregistrer' : 'Créer' }}</button>
      </template>
      <template v-else>
        <p v-if="view.crowded || (home.id && why)" class="soft">{{ why }}</p>
        <button class="button" :class="{ main: !home.id }" :disabled="step.must && !done(step.is)" @click="go(STEPS[now + 1].is)">Suivant : {{ STEPS[now + 1].label.toLowerCase() }}</button>
        <!-- One that is there already may be kept from any step. -->
        <button v-if="home.id" class="button main" :disabled="!view.dirty || !!why || busy" @click="save"><Check size="1.25rem" />{{ busy ? 'Envoi…' : 'Enregistrer' }}</button>
      </template>
    </template>
  </Ground>
</template>

<style scoped>
.tools {
  display: flex;
  gap: 0.5rem;
}
.sell {
  display: flex;
  flex-direction: column;
  gap: 0.875rem;
}
.photo {
  flex: none;
  display: grid;
  place-items: center;
  aspect-ratio: 16 / 9;
  overflow: hidden;
  border-radius: 0.75rem;
  background: linear-gradient(200deg, #17408f, #050913 80%);
}
.photo p {
  max-width: 15rem;
  text-align: center;
}
.photo img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
</style>
