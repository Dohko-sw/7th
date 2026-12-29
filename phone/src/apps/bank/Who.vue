<script setup lang="ts">
import { ref } from 'vue'
import { ChevronRight, Search, UserRound, UsersRound } from 'lucide-vue-next'
import { ask } from '../../host'
import { digits } from '../../format'
import { state, type Contact, type FoundGroup } from '../../store'
import { crew, ours, send, sendTo } from './bank'
import Face from './Face.vue'
import Top from './Top.vue'

const toGroup = ref(false)
const typed = ref('')
const found = ref<FoundGroup[]>([])
const bad = ref('')
const busy = ref(false)

const pick = (g: FoundGroup): void => send({ name: g.name, under: `Groupe de ${g.chief}`, data: { group: g.id } })

async function find(): Promise<void> {
  const name = typed.value.trim()
  if (busy.value || name.length < 2) return
  busy.value = true
  bad.value = ''
  try {
    if (toGroup.value) {
      const all = await ask<FoundGroup[]>('crew.find', { name })
      found.value = all.filter((g) => !ours.value || g.id !== crew.value?.id)
      if (!found.value.length) throw new Error('Aucun groupe ne porte ce nom.')
      if (found.value.length === 1) pick(found.value[0])
    } else {
      const known = state.contacts.find((c) => c.name.toLowerCase() === name.toLowerCase())
      if (known) sendTo(known.number)
      else if (/^[\d\s.-]{7,}$/.test(name)) sendTo(name.replace(/\D/g, ''))
      else {
        const who = await ask<Contact>('find', { name })
        send({ name: who.name, under: digits(who.number), data: { number: who.number } })
      }
    }
  } catch (e) {
    bad.value = (e as Error).message
  }
  busy.value = false
}

function turn(on: boolean): void {
  toGroup.value = on
  found.value = []
  bad.value = ''
}
</script>

<template>
  <div class="scroll">
    <Top title="À qui ?" />
    <div class="glass halves wide">
      <button :class="{ on: !toGroup }" @click="turn(false)">Un joueur</button>
      <button :class="{ on: toGroup }" @click="turn(true)">Un groupe</button>
    </div>
    <form @submit.prevent="find">
      <label class="glass search"><Search /><input v-model="typed" maxlength="32" :placeholder="toGroup ? 'Nom du groupe' : 'Nom du joueur ou numéro'" @input="((found = []), (bad = ''))" /></label>
      <p v-if="bad" class="glass wrong">{{ bad }}</p>
      <button class="black" :disabled="busy || typed.trim().length < 2">Continuer</button>
    </form>
    <template v-if="toGroup && found.length > 1">
      <h2 class="light">Quel groupe ?</h2>
      <button v-for="g in found" :key="g.id" class="white line" @click="pick(g)">
        <Face :icon="UsersRound" /><span class="grow"
          ><b>{{ g.name }}</b
          ><small>Chef : {{ g.chief }}</small></span
        ><ChevronRight class="next" />
      </button>
    </template>
    <template v-else-if="!toGroup && state.contacts.length">
      <h2 class="light">Tes contacts</h2>
      <button v-for="c in state.contacts" :key="c.id" class="white line" @click="sendTo(c.number)">
        <Face :icon="UserRound" /><span class="grow"
          ><b>{{ c.name }}</b
          ><small>{{ digits(c.number) }}</small></span
        ><ChevronRight class="next" />
      </button>
    </template>
  </div>
</template>
