<script setup lang="ts">
// The map of an activity, drawn over the world from above as the outside of a base is, then its settings.
import { Banknote, Check, DoorOpen, RotateCcw, RotateCw, Settings2, Shield, SquareDashed, Swords, Trash2 } from 'lucide-vue-next'
import { computed, onMounted, reactive, ref } from 'vue'
import { ask, say } from '@/host'
import { ARENA_MINUTES, ARENA_MONEY, MOST_LOOT, MOST_NAME, MOST_OUTS, type Arena, type ArenaView, type MapStep } from '@/messages'
import Ground, { type Stage } from '@/parts/Ground.vue'
import Slide from '@/parts/Slide.vue'
import { attempt, counted, lay, minutes, money, onLeave, question, spaced, tell } from '@/store'

const props = defineProps<{ view: ArenaView; arena: Arena }>()
const form = reactive({ name: props.arena.name, money: spaced(String(props.arena.money)), minutes: minutes(props.arena.lasts) })
const before = JSON.stringify(form)
const sum = computed(() => Number(form.money.replace(/\D/g, '')))
function write(e: Event): void {
  const field = e.target as HTMLInputElement
  form.money = field.value = spaced(field.value)
}
/** Why its settings cannot be kept yet. */
const missing = computed(() => {
  if (!form.name.trim()) return 'Donne-lui un nom.'
  const [least, most] = ARENA_MONEY
  return sum.value < least || sum.value > most ? `L'argent va de ${money(least)} à ${money(most)}.` : ''
})
const steps = computed<Stage<MapStep>[]>(() => {
  const v = props.view
  const zone = v.closed ? `${spaced(String(v.area))} m²` : v.corners ? counted(v.corners, 'point', 'points') : 'À tracer'
  return [
    { is: 'zone', icon: SquareDashed, label: 'Zone', about: 'Clique au sol tout autour du lieu, puis reclique sur le premier point pour fermer.', says: zone, done: v.closed },
    { is: 'defence', icon: Shield, label: 'Départ des défenseurs', about: "Clique là où ils commencent, près de l'argent, et garde le clic pour les tourner.", says: v.defence ? 'Placé' : 'À placer', done: v.defence },
    { is: 'attack', icon: Swords, label: 'Départ des attaquants', about: "Clique là où ils commencent, loin de l'argent, et garde le clic pour les tourner.", says: v.attack ? 'Placé' : 'À placer', done: v.attack },
    { is: 'loot', icon: Banknote, label: 'Argent', about: `Clique à chaque endroit où il y a de l'argent à voler, ${MOST_LOOT} au plus.`, says: v.loot ? `${v.loot} sur ${MOST_LOOT}` : 'À placer', done: v.loot > 0 },
    { is: 'outs', icon: DoorOpen, label: 'Sorties', about: `Clique à chaque endroit par où s'enfuir, ${MOST_OUTS} au plus : à chaque partie, une seule est tirée au hasard.`, says: v.outs ? `${v.outs} sur ${MOST_OUTS}` : 'À placer', done: v.outs > 0 },
    { is: 'settings', icon: Settings2, label: 'Réglages', about: "Donne un nom à la map, puis choisis l'argent et la durée.", says: form.name.trim() || 'À remplir', done: !missing.value },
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
  const done = await attempt(() => ask('arena.save', { name: form.name.trim(), money: sum.value, lasts: form.minutes * 60 }))
  busy.value = false
  if (done !== undefined) tell('Map enregistrée.', true)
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
  <Ground :title="arena.id ? arena.name : 'Nouvelle map'" :steps="steps" :view="view" :keys="[['Suppr', 'retirer']]" @leave="leave">
    <div v-if="view.step === 'defence' || view.step === 'attack'" class="tools">
      <button class="button square" title="Tourner à gauche (R)" :disabled="!step.done" @click="lay({ do: 'turn', by: 15 })"><RotateCcw size="1.25rem" /></button>
      <button class="button square" title="Tourner à droite (Maj R)" :disabled="!step.done" @click="lay({ do: 'turn', by: -15 })"><RotateCw size="1.25rem" /></button>
      <button class="button bad" :disabled="!step.done" @click="lay({ do: 'clear' })"><Trash2 size="1.125rem" />Retirer</button>
    </div>
    <div v-else-if="view.step !== 'settings'" class="tools">
      <button class="button bad" :disabled="view.step === 'zone' ? !view.corners : !step.done" @click="lay({ do: 'clear' })">
        <Trash2 size="1.125rem" />{{ view.step === 'zone' ? 'Effacer la zone' : 'Tout retirer' }}
      </button>
    </div>
    <div v-else class="settings">
      <label>Nom<input v-model="form.name" class="field" :maxlength="MOST_NAME" placeholder="Entrepôt du port" /></label>
      <label>
        Argent en jeu
        <span class="money"><input :value="form.money" class="field" inputmode="numeric" maxlength="9" placeholder="30 000" @input="write" /><b>$</b></span>
      </label>
      <Slide label="Durée d'une partie" :value="form.minutes" :min="ARENA_MINUTES[0]" :max="ARENA_MINUTES[1]" :says="(v) => counted(v, 'minute', 'minutes')" @set="(m) => (form.minutes = m)" />
    </div>
    <template #foot>
      <template v-if="!next">
        <p v-if="why" class="soft">{{ why }}</p>
        <button class="button main" :disabled="!!why || busy" @click="save"><Check size="1.25rem" />{{ busy ? 'Envoi…' : 'Enregistrer la map' }}</button>
      </template>
      <button v-else class="button main" :disabled="!step.done" @click="lay({ do: 'step', step: next.is })">Suivant : {{ next.label.toLowerCase() }}</button>
    </template>
  </Ground>
</template>

<style scoped>
.tools {
  display: flex;
  gap: 0.5rem;
}
.settings {
  display: flex;
  flex-direction: column;
  gap: 1.125rem;
  font-weight: 600;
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
