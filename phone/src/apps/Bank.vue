<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowDownLeft, ArrowUpRight, Banknote, CreditCard } from 'lucide-vue-next'
import { SkyAppPage, SkyList, SkyListItem, SkyNavbar, SkyScrollArea, SkySheet } from '@/ui'
import { ask } from '../host'
import { called, digits, dollars, when } from '../format'
import { loadBank, state, type Contact, type Move } from '../store'

type Form = { to: string; amount: string; note: string; sure: { name: string; number: string } | null }
const form = ref<Form | null>(null)
const bad = ref('')
const busy = ref(false)
watch(form, (f) => f || (bad.value = ''))

/** A purchase is noted "shop, item". */
function told(m: Move): { title: string; under: string } {
  if (m.kind === 'deposit') return { title: 'Dépôt', under: 'Espèces déposées' }
  if (m.kind === 'withdraw') return { title: 'Retrait', under: 'Espèces retirées' }
  if (m.kind !== 'card') return { title: called(m), under: m.note || (m.amount > 0 ? 'Virement reçu' : 'Virement envoyé') }
  const [shop, ...item] = m.note.split(', ')
  return { title: shop || 'Achat', under: item.join(', ') || 'Carte bancaire' }
}

const amount = computed(() => Number((form.value?.amount ?? '').replace(/\D/g, '')))

async function run(f: () => Promise<void>): Promise<void> {
  if (busy.value) return
  busy.value = true
  bad.value = ''
  try {
    await f()
  } catch (e) {
    bad.value = (e as Error).message
  }
  busy.value = false
}

function pay(number = ''): void {
  bad.value = ''
  const known = state.contacts.find((c) => c.number === number)
  form.value = { to: known?.name ?? digits(number), amount: '', note: '', sure: null }
}

/** First who it is, then the sending. */
const next = (): Promise<void> =>
  run(async () => {
    const f = form.value!
    if (!f.sure) {
      const typed = f.to.trim()
      const known = state.contacts.find((c) => c.name.toLowerCase() === typed.toLowerCase())
      const number = typed.replace(/\D/g, '')
      if (known) f.sure = known
      else if (/^[\d\s.-]{7,}$/.test(typed)) f.sure = { name: digits(number), number }
      else f.sure = await ask<Contact>('find', { name: typed })
      return
    }
    try {
      state.bank = await ask('bank.send', { number: f.sure.number, amount: amount.value, note: f.note })
      form.value = null
    } catch (e) {
      // It may have gone through: the list says.
      await loadBank().catch(() => {})
      f.sure = null
      throw e
    }
  })

void loadBank().catch((e: Error) => (bad.value = e.message))
if (state.goal) pay(state.goal)
</script>

<template>
  <SkyAppPage dark label="Banque">
    <SkyNavbar title="Banque" variant="large" />
    <SkyScrollArea>
      <div class="card">
        <small>{{ state.me.name }}</small>
        <strong>{{ state.bank ? dollars(state.bank.money) : '…' }}</strong>
        <small>{{ state.bank ? `En main : ${dollars(state.bank.cash)}` : 'Compte bancaire' }}</small>
      </div>
      <div class="form" style="padding: 10px 16px"><button class="go" :disabled="!state.bank" @click="pay()">Envoyer de l'argent</button></div>
      <p v-if="bad && !form" class="bad">{{ bad }}</p>
      <template v-if="state.bank">
        <p class="heading">Mouvements</p>
        <SkyList v-if="state.bank.moves.length" inset strong>
          <SkyListItem v-for="m in state.bank.moves" :key="m.kind + m.id" :title="told(m).title" :subtitle="told(m).under">
            <template #media>
              <span class="avatar"><CreditCard v-if="m.kind === 'card'" :size="20" /><Banknote v-else-if="m.kind !== 'transfer'" :size="20" /><ArrowDownLeft v-else-if="m.amount > 0" :size="20" /><ArrowUpRight v-else :size="20" /></span>
            </template>
            <template #after>
              <span style="text-align: right; font-variant-numeric: tabular-nums">
                <b :class="{ fresh: m.amount > 0 }">{{ m.amount > 0 ? '+' : '-' }}{{ dollars(m.amount) }}</b>
                <br /><small>{{ when(m.at) }}</small>
              </span>
            </template>
          </SkyListItem>
        </SkyList>
        <p v-else class="note">Aucun mouvement pour le moment.</p>
      </template>
    </SkyScrollArea>
    <SkySheet :opened="!!form" swipe-to-close aria-label="Envoyer de l'argent" @backdropclick="form = null" @swipeclose="form = null">
      <form v-if="form" class="form" @submit.prevent="next">
        <template v-if="!form.sure">
          <h3>Envoyer de l'argent</h3>
          <label>À qui ?<input v-model="form.to" maxlength="32" placeholder="Nom du joueur ou numéro" /></label>
          <div v-if="state.contacts.length" class="chips">
            <button v-for="c in state.contacts" :key="c.id" type="button" :class="{ on: c.name === form.to }" @click="form.to = c.name">{{ c.name }}</button>
          </div>
          <label>Montant<input v-model="form.amount" inputmode="numeric" maxlength="11" placeholder="0 $" /></label>
          <label>Motif<input v-model="form.note" maxlength="60" placeholder="Facultatif" /></label>
          <p v-if="bad" class="bad">{{ bad }}</p>
          <button class="go" :disabled="busy || !amount || form.to.trim().length < 2">Continuer</button>
        </template>
        <template v-else>
          <h3>{{ dollars(amount) }}</h3>
          <p class="note" style="text-align: center">à {{ form.sure.name }}, {{ digits(form.sure.number) }}</p>
          <button class="go" :disabled="busy">Envoyer</button>
          <button class="go quiet" type="button" :disabled="busy" @click="form.sure = null">Modifier</button>
        </template>
      </form>
    </SkySheet>
  </SkyAppPage>
</template>
