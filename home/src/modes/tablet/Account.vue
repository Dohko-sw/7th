<script setup lang="ts">
// The account of the group: what is on it, what moved, and money given to it.
import { ArrowDownLeft, ArrowUpRight, House, Sparkles, type LucideIcon } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import type { Move, Party } from '@/messages'
import { money as dollars, spaced, tell } from '@/store'
import { busy, may, money, moves, run, when } from './state'

const props = defineProps<{ party: Party }>()
const text = ref('')
const amount = computed(() => Number(text.value.replace(/\D/g, '')))
function write(e: Event): void {
  const field = e.target as HTMLInputElement
  text.value = field.value = spaced(field.value)
}
async function give(): Promise<void> {
  const n = amount.value
  if (await run('bank.group', { group: props.party.group?.id, amount: n, note: '' })) {
    text.value = ''
    tell(`${dollars(n)} déposés sur le compte du groupe.`, true)
  }
}
function row(m: Move): { icon: LucideIcon; title: string; under: string } {
  const by = `Par ${m.who}`
  switch (m.kind) {
    case 'perk':
      return { icon: Sparkles, title: `Amélioration : ${m.name}`, under: by }
    case 'base':
      return { icon: House, title: m.name, under: `Base achetée par ${m.who}` }
    case 'sale':
      return { icon: House, title: m.name, under: `Base vendue par ${m.who}` }
  }
  const came = m.amount > 0
  return { icon: came ? ArrowDownLeft : ArrowUpRight, title: m.name || (came ? 'Dépôt' : 'Retrait'), under: [by, m.note].filter(Boolean).join(' · ') }
}
</script>

<template>
  <div class="account">
    <aside>
      <div class="card">
        <small>Solde</small>
        <strong v-if="money !== null">{{ dollars(money) }}</strong>
        <p v-else class="soft">Ton rôle ne permet pas de le voir.</p>
      </div>
      <form class="card" @submit.prevent="give">
        <h2>Déposer</h2>
        <p class="soft">Depuis ton compte en banque. Tout le groupe en profite.</p>
        <span class="price"><input :value="text" class="field" inputmode="numeric" maxlength="12" placeholder="10 000" @input="write" /><b>$</b></span>
        <div class="quick"><button v-for="n in [1_000, 10_000, 50_000]" :key="n" type="button" @click="text = spaced(String(n))">{{ dollars(n) }}</button></div>
        <button class="button main" :disabled="busy || !amount">Déposer {{ amount ? dollars(amount) : '' }}</button>
      </form>
    </aside>
    <div class="card moves">
      <h2>Mouvements</h2>
      <p v-if="!may('see')" class="soft">Ton rôle ne permet pas de les voir.</p>
      <p v-else-if="!moves.length" class="soft">Rien pour le moment.</p>
      <ul v-else>
        <li v-for="m in moves" :key="m.id">
          <span class="icon" :class="{ in: m.amount > 0 }"><component :is="row(m).icon" size="1.25rem" /></span>
          <span class="what"><b class="one-line">{{ row(m).title }}</b><small class="one-line">{{ row(m).under }}</small></span>
          <span class="sum"><b :class="{ in: m.amount > 0 }">{{ m.amount > 0 ? '+' : '−' }}{{ dollars(Math.abs(m.amount)) }}</b><small>{{ when(m.at) }}</small></span>
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.account {
  flex: 1;
  display: flex;
  gap: 1.75rem;
  min-height: 0;
}
aside {
  display: grid;
  align-content: start;
  gap: 1.25rem;
  width: 24rem;
}
.card {
  display: grid;
  gap: 0.875rem;
  padding: 1.5rem;
  border-radius: 1.5rem;
  background: linear-gradient(165deg, rgb(74 138 240 / 30%), rgb(20 46 98 / 42%) 60%);
}
.card strong {
  font-size: 2.5rem;
  line-height: 1.15;
  font-weight: 700;
  letter-spacing: -0.03em;
}
.card h2 {
  font-size: 1.375rem;
}
small {
  display: block;
  color: #bccff0;
  font-size: 0.875rem;
}
.price {
  position: relative;
}
.price b {
  position: absolute;
  top: 50%;
  right: 1rem;
  translate: 0 -50%;
  color: var(--soft);
}
.quick {
  display: flex;
  gap: 0.5rem;
}
.quick button {
  flex: 1;
  min-height: 2.5rem;
  border-radius: 1.25rem;
  background: var(--press);
  font-size: 0.9375rem;
  font-weight: 600;
}
.quick button:hover {
  background: var(--over);
}
.button {
  min-height: 3rem;
  border-radius: 1rem;
}
.moves {
  flex: 1;
  grid-template-rows: auto 1fr;
  min-width: 0;
  min-height: 0;
}
ul {
  margin-right: -0.5rem;
  padding-right: 0.5rem;
  overflow-y: auto;
}
li {
  display: flex;
  align-items: center;
  gap: 1rem;
  min-height: 4rem;
}
li + li {
  border-top: 0.0625rem solid rgb(124 180 255 / 16%);
}
.icon {
  display: grid;
  place-items: center;
  width: 2.625rem;
  height: 2.625rem;
  border-radius: 50%;
  background: rgb(124 180 255 / 16%);
}
.icon.in {
  background: var(--chosen);
}
.what {
  flex: 1;
  min-width: 0;
}
.what b {
  display: block;
  font-weight: 620;
}
.sum {
  text-align: right;
}
.sum b.in {
  color: var(--sky);
}
</style>
