<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { ChevronRight, Delete } from 'lucide-vue-next'
import { dollars } from '../../format'
import { back, bank, money, open, ours, reload, type Op, type Receipt } from './bank'
import Face from './Face.vue'
import Top from './Top.vue'

const props = defineProps<{ op: Op }>()
const MOST_DIGITS = 9
const typed = ref('')
const note = ref('')
const all = ref(false)
const bad = ref('')
const busy = ref(false)
const amount = computed(() => Number(typed.value || 0))
const over = computed(() => props.op.most !== null && amount.value > props.op.most)

function press(key: string): void {
  bad.value = ''
  all.value = false
  if (key === 'del') typed.value = typed.value.slice(0, -1)
  else typed.value = (typed.value + key).replace(/^0+/, '').slice(0, MOST_DIGITS)
}
function everything(): void {
  typed.value = String(props.op.most || '')
  all.value = true
}

/** What the server has done is told once it says so, one line after the other. */
async function start(): Promise<void> {
  if (busy.value || !amount.value || over.value) return
  busy.value = true
  bad.value = ''
  const sum = amount.value
  const byGroup = ours.value
  const receipt: Receipt = {
    icon: props.op.to.icon,
    amount: sum,
    sign: '',
    what: props.op.what,
    state: 'En cours',
    steps: [{ title: 'Demande envoyée', text: 'La banque s’en occupe.' }, ...props.op.done(sum), { title: 'Terminé', text: '' }].map((s, i) => ({ ...s, done: i === 0 })),
  }
  open({ kind: 'receipt', receipt })
  const top = bank.layers.at(-1)
  const shown = top?.kind === 'receipt' ? top.receipt : receipt
  try {
    await props.op.run(sum, note.value.trim(), all.value)
  } catch (e) {
    // It may have gone through: the list says.
    bad.value = (e as Error).message
    if (bank.layers.at(-1) === top) back()
    await reload().catch(() => {})
    busy.value = false
    return
  }
  await reload().catch(() => {})
  const now = ours.value === byGroup ? money.value : null
  shown.steps.at(-1)!.text = now === null ? 'C’est fait.' : `${byGroup ? 'Le compte du groupe a' : 'Ton compte a'} maintenant ${dollars(now)}.`
  for (const s of shown.steps.slice(1)) {
    await new Promise((r) => setTimeout(r, 220))
    s.done = true
  }
  shown.state = 'Terminé'
  // Nothing is left of what led here: closing the receipt shows where one was.
  const keep = bank.layers.findIndex((l) => l.kind === 'pocket' || l.kind === 'fund')
  if (bank.layers.at(-1) === top) bank.layers.splice(keep + 1, bank.layers.length - keep - 2)
}

// The game types into the field that has the focus, not into the page: an unseen one takes it.
const field = ref<HTMLInputElement | null>(null)
const focus = (): void => field.value?.focus({ preventScroll: true })
function type(): void {
  bad.value = ''
  all.value = false
  typed.value = field.value!.value.replace(/\D/g, '').replace(/^0+/, '').slice(0, MOST_DIGITS)
  field.value!.value = typed.value
}
onMounted(focus)
watch(bad, () => void nextTick(focus))
</script>

<template>
  <div class="pay">
    <Top :title="op.title" />
    <div class="glass from">
      <em>De</em>
      <div>
        <Face :icon="op.from.icon" />
        <span class="grow"
          ><b>{{ op.from.name }}</b
          ><small>{{ op.from.under }}</small></span
        >
        <button v-if="op.most" class="chip" @mousedown.prevent @click="everything">Tout</button>
      </div>
    </div>
    <p class="amount" :class="{ long: typed.length > 6 }" @click="focus">
      <input ref="field" :value="typed" class="unseen" inputmode="numeric" aria-label="Montant" @input="type" @keydown.enter.prevent="start" />
      <span>{{ amount.toLocaleString('fr-FR') }}<i />&nbsp;$</span>
      <small v-if="bad || over" class="glass wrong">{{ bad || 'Il n’y a pas assez d’argent.' }}</small>
    </p>
    <div class="white line">
      <Face :icon="op.to.icon" />
      <span class="grow"
        ><small>Vers</small><b>{{ op.to.name }}</b></span
      >
      <button v-if="op.chosen" class="chip" @click="back">Modifier</button>
    </div>
    <input v-if="op.noted" v-model="note" class="white motif" maxlength="60" placeholder="Motif (facultatif)" @keydown.enter.prevent="focus" />
    <div class="white keys" @mousedown.prevent @click="focus">
      <button v-for="k in ['1', '2', '3', '4', '5', '6', '7', '8', '9', '00', '0', 'del']" :key="k" :aria-label="k === 'del' ? 'Effacer' : k" @click="press(k)"><Delete v-if="k === 'del'" /><template v-else>{{ k }}</template></button>
    </div>
    <button class="black" :disabled="busy || !amount || over" @click="start">{{ op.go }}<ChevronRight /></button>
  </div>
</template>
