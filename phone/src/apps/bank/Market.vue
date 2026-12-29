<script setup lang="ts">
import { computed, ref } from 'vue'
import { Search } from 'lucide-vue-next'
import { dollars } from '../../format'
import type { Fund } from '../../store'
import { bank, day, falls, fundIcon, open, percent } from './bank'
import Face from './Face.vue'
import Spark from './Spark.vue'

type Kind = 'all' | Fund['kind']
const held = computed(() => bank.funds?.filter((f) => f.worth || f.paid) ?? [])
const mine = ref(held.value.length > 0)
const kind = ref<Kind>('all')
const typed = ref('')
const KINDS: [Kind, string][] = [
  ['all', 'Tout'],
  ['fund', 'Fonds'],
  ['stock', 'Actions'],
]
const plain = (s: string): string => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()
const sections = computed(() =>
  KINDS.slice(1)
    .filter(([k]) => kind.value === 'all' || kind.value === k)
    .map(([k, name]) => ({ k, name, funds: (bank.funds ?? []).filter((f) => f.kind === k && plain(`${f.name} ${f.about}`).includes(plain(typed.value.trim()))) }))
    .filter((s) => s.funds.length),
)
const worth = computed(() => held.value.reduce((n, f) => n + f.worth, 0))
const paid = computed(() => held.value.reduce((n, f) => n + f.paid, 0))
</script>

<template>
  <div class="scroll tabbed">
    <header>
      <div class="glass halves">
        <button :class="{ on: mine }" @click="mine = true">Portefeuille</button>
        <button :class="{ on: !mine }" @click="mine = false">Découverte</button>
      </div>
    </header>
    <template v-if="mine">
      <div class="total">
        <strong>{{ dollars(worth) }}</strong>
        <span>{{ held.length ? `${percent(worth, paid)} depuis tes achats` : 'Rien d’investi pour le moment' }}</span>
      </div>
      <button v-for="f in held" :key="f.id" class="white line" @click="open({ kind: 'fund', id: f.id })">
        <Face :icon="fundIcon(f)" />
        <span class="grow"
          ><b>{{ f.name }}</b
          ><small>{{ f.about }}</small></span
        >
        <span class="end"
          ><b>{{ dollars(f.worth) }}</b
          ><small class="change" :class="{ down: falls(percent(f.worth, f.paid)) }">{{ percent(f.worth, f.paid) }}</small></span
        >
      </button>
      <button v-if="!held.length" class="black" @click="mine = false">Découvrir les placements</button>
    </template>
    <template v-else>
      <label class="glass search"><Search /><input v-model="typed" maxlength="24" placeholder="Chercher…" /></label>
      <div class="kinds">
        <button v-for="[k, name] in KINDS" :key="k" class="glass" :class="{ on: kind === k }" @click="kind = k">{{ name }}</button>
      </div>
      <template v-for="(s, i) in sections" :key="s.k">
        <h2 :class="{ light: !i }">{{ s.name }}<button v-if="kind === 'all'" @click="kind = s.k">Tout voir</button></h2>
        <button v-for="f in s.funds" :key="f.id" class="white line" @click="open({ kind: 'fund', id: f.id })">
          <Face :icon="fundIcon(f)" />
          <span class="grow"
            ><b>{{ f.name }}</b
            ><small>{{ f.about }}</small></span
          >
          <Spark class="mini" :class="{ down: falls(day(f)) }" :line="f.line" />
          <span class="end"
            ><b class="change" :class="{ down: falls(day(f)) }">{{ day(f) }}</b></span
          >
        </button>
      </template>
      <p v-if="bank.funds && !sections.length" class="empty">Aucun placement ne porte ce nom.</p>
      <p class="empty">Les chiffres sont ceux du dernier jour. Un placement peut monter ou descendre : n'y mets que ce que tu peux perdre.</p>
    </template>
  </div>
</template>
