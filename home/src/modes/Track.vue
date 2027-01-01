<script setup lang="ts">
// The track of a race, drawn over the world from above as the map of an activity is, then its settings.
import { Check, Flag, Minus, Plus, RotateCcw, RotateCw, Settings2, Waypoints } from 'lucide-vue-next'
import { computed, onMounted, reactive, ref } from 'vue'
import { ask, say } from '@/host'
import { GATE_WIDE, MOST_GATES, MOST_LAPS, MOST_NAME, MOST_TRACK_PRIZE, type Track, type TrackStep, type TrackView } from '@/messages'
import Ground, { type Stage } from '@/parts/Ground.vue'
import Slide from '@/parts/Slide.vue'
import Switch from '@/parts/Switch.vue'
import { attempt, counted, distance, lay, money, onLeave, question, spaced, tell } from '@/store'

const props = defineProps<{ view: TrackView; track: Track }>()
const form = reactive({ name: props.track.name, prize: spaced(String(props.track.prize)), laps: props.track.laps })
const before = JSON.stringify(form)
const sum = computed(() => Number(form.prize.replace(/\D/g, '')))
function write(e: Event): void {
  const field = e.target as HTMLInputElement
  form.prize = field.value = spaced(field.value)
}
/** Why its settings cannot be kept yet. */
const missing = computed(() => {
  if (!form.name.trim()) return 'Donne-lui un nom.'
  return sum.value > MOST_TRACK_PRIZE ? `Les gains vont jusqu'à ${money(MOST_TRACK_PRIZE)}.` : ''
})
const steps = computed<Stage<TrackStep>[]>(() => {
  const v = props.view
  return [
    { is: 'start', icon: Flag, label: 'Départ', about: 'Clique sur la route, là où part la première voiture, et garde le clic pour la tourner. Les 12 places se mettent derrière.', says: v.start ? 'Placé' : 'À placer', done: v.start },
    { is: 'gates', icon: Waypoints, label: 'Passages', about: "Clique sur la route à chaque endroit où il faut passer, dans l'ordre, et garde le clic pour tourner. Clique sur la ligne entre deux passages pour en ajouter un.", says: v.gates ? `${v.gates} sur ${MOST_GATES}, ${distance(v.long)}` : 'À placer', done: v.gates > 1 },
    { is: 'settings', icon: Settings2, label: 'Réglages', about: '', says: form.name.trim() || 'À remplir', done: !missing.value },
  ]
})
const now = computed(() => steps.value.findIndex((s) => s.is === props.view.step))
const step = computed(() => steps.value[now.value] ?? steps.value[0])
const next = computed(() => steps.value[now.value + 1])

const why = computed(() => props.view.refused || missing.value)
const busy = ref(false)
async function save(): Promise<void> {
  if (why.value) return tell(why.value)
  busy.value = true
  const done = await attempt(() => ask('track.save', { name: form.name.trim(), laps: form.laps, prize: sum.value }))
  busy.value = false
  if (done !== undefined) tell('Circuit enregistré.', true)
}
function leave(): void {
  const out = (): void => say('site.leave', {})
  if (!props.view.dirty && JSON.stringify(form) === before) return out()
  question.value = {
    title: 'Quitter sans enregistrer ?',
    text: 'Ce que tu as changé depuis le dernier enregistrement sera perdu.',
    ways: [
      { label: 'Rester', go: () => {} },
      { label: 'Quitter sans enregistrer', bad: true, go: out },
    ],
  }
}
onMounted(() => onLeave(leave))
</script>

<template>
  <Ground :title="track.id ? track.name : 'Nouveau circuit'" :steps="steps" :view="view" :keys="[['Suppr', 'retirer']]" @leave="leave">
    <template v-if="view.step !== 'settings'">
      <div class="tools">
        <button class="button square" title="Tourner à gauche (R)" :disabled="!step.done && !view.gate" @click="lay({ do: 'turn', by: 15 })"><RotateCcw size="1.25rem" /></button>
        <button class="button square" title="Tourner à droite (Maj R)" :disabled="!step.done && !view.gate" @click="lay({ do: 'turn', by: -15 })"><RotateCw size="1.25rem" /></button>
        <button v-if="view.step === 'gates'" class="button" :disabled="!view.gate" @click="lay({ do: 'delete' })">Retirer</button>
        <button v-if="view.step === 'gates'" class="button bad" :disabled="!view.gates" @click="lay({ do: 'clear' })">Tout retirer</button>
      </div>
      <template v-if="view.step === 'gates'">
        <div v-if="view.gate" class="wide">
          <span>Largeur du passage {{ view.gate }}</span>
          <button class="button square" title="Moins large" :disabled="view.wide <= GATE_WIDE[0]" @click="lay({ do: 'widen', by: -2 })"><Minus size="1.25rem" /></button>
          <b>{{ view.wide }} m</b>
          <button class="button square" title="Plus large" :disabled="view.wide >= GATE_WIDE[1]" @click="lay({ do: 'widen', by: 2 })"><Plus size="1.25rem" /></button>
        </div>
        <Switch label="Revenir au départ" :on="view.closed" @set="(on) => lay({ do: 'round', on })" />
        <p class="soft">{{ view.closed ? "C'est un circuit : la ligne d'arrivée est au départ." : 'La course finit au dernier passage, sans tours.' }}</p>
      </template>
    </template>
    <div v-else class="settings">
      <label>Nom<input v-model="form.name" class="field" :maxlength="MOST_NAME" placeholder="La boucle du port" /></label>
      <label>
        Gains, partagés entre les premiers
        <span class="money"><input :value="form.prize" class="field" inputmode="numeric" maxlength="7" placeholder="10 000" @input="write" /><b>$</b></span>
      </label>
      <Slide v-if="view.closed" label="Tours au maximum" :value="form.laps" :min="1" :max="MOST_LAPS" :says="(v) => counted(v, 'tour', 'tours')" @set="(n) => (form.laps = n)" />
      <p class="soft">Seul, on court contre la montre, sans gains. Ils sont entiers à partir de 4 pilotes.</p>
    </div>
    <template #foot>
      <template v-if="!next">
        <p v-if="why" class="soft">{{ why }}</p>
        <button class="button main" :disabled="!!why || busy" @click="save"><Check size="1.25rem" />{{ busy ? 'Envoi…' : 'Enregistrer le circuit' }}</button>
      </template>
      <button v-else class="button main" :disabled="!step.done" @click="lay({ do: 'step', step: next.is })">Suivant : {{ next.label.toLowerCase() }}</button>
    </template>
  </Ground>
</template>

<style scoped>
.tools,
.wide {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.tools .square {
  flex: none;
}
.wide span {
  flex: 1;
  font-weight: 600;
}
.wide b {
  min-width: 3.25rem;
  text-align: center;
}
.settings {
  display: flex;
  flex-direction: column;
  gap: 1.125rem;
  font-weight: 600;
}
.settings p {
  font-weight: 500;
}
.field {
  margin-top: 0.375rem;
  font-weight: 500;
}
/* As the other labels are. */
.settings :deep(.slide span) {
  color: inherit;
}
.money {
  position: relative;
  display: block;
}
.money b {
  position: absolute;
  right: 1rem;
  bottom: 0.8125rem;
  color: var(--soft);
}
</style>
