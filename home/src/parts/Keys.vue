<script setup lang="ts">
import { KeyRound, UserPlus } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { ask } from '@/host'
import type { Card } from '@/messages'
import { attempt, question, tell } from '@/store'

const props = defineProps<{ card: Card }>()
const who = ref('')
const busy = ref(false)
const near = computed(() => props.card.near.filter((n) => !props.card.keys.includes(n)).slice(0, 4))
async function give(to: string): Promise<void> {
  const name = to.trim()
  if (!name || busy.value) return
  busy.value = true
  const done = await attempt(() => ask('home.key', { id: props.card.id, who: name, give: true }))
  busy.value = false
  if (done === undefined) return
  who.value = ''
  tell(`${name} a un double des clés.`, true)
}
function take(name: string): void {
  question.value = {
    title: `Reprendre le double de ${name} ?`,
    text: 'Il ne servira plus à entrer. Si ce joueur est chez toi, il ressort.',
    ways: [
      { label: 'Lui laisser', go: () => {} },
      { label: 'Reprendre', bad: true, go: () => attempt(() => ask('home.key', { id: props.card.id, who: name, give: false })) },
    ],
  }
}
</script>

<template>
  <section>
    <div>
      <h2>Doubles des clés</h2>
      <p class="soft">Qui a un double entre quand il veut, même sans toi.</p>
    </div>
    <ul v-if="card.keys.length">
      <li v-for="name in card.keys" :key="name">
        <KeyRound size="1.25rem" color="var(--sky)" /><span class="one-line">{{ name }}</span>
        <button class="button bad" @click="take(name)">Reprendre</button>
      </li>
    </ul>
    <form @submit.prevent="give(who)">
      <input v-model="who" class="field" maxlength="32" placeholder="Nom du joueur" />
      <button class="button" :disabled="!who.trim() || busy"><UserPlus size="1.25rem" />Donner un double</button>
    </form>
    <div v-if="near.length" class="near">
      <span class="soft">Près de toi</span>
      <button v-for="name in near" :key="name" class="button" :disabled="busy" @click="give(name)">{{ name }}</button>
    </div>
  </section>
</template>

<style scoped>
section {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  padding-top: 1rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
ul {
  max-height: 10rem;
  overflow-y: auto;
}
li {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-height: 3.25rem;
}
li span {
  flex: 1;
  font-weight: 600;
}
form {
  display: flex;
  gap: 0.625rem;
}
.near {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
}
</style>
