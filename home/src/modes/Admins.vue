<script setup lang="ts">
import { ArrowLeft, ShieldCheck, UserPlus } from 'lucide-vue-next'
import { ref } from 'vue'
import { ask, say } from '@/host'
import type { Admin } from '@/messages'
import Sheet from '@/parts/Sheet.vue'
import { admins, attempt, me, question, tell } from '@/store'

const who = ref('')
const busy = ref(false)
async function add(): Promise<void> {
  const name = who.value.trim()
  if (!name || busy.value) return
  busy.value = true
  const done = await attempt(() => ask('admin.set', { who: name, on: true }))
  busy.value = false
  if (done === undefined) return
  who.value = ''
  tell(`${name} est maintenant administrateur.`, true)
}
function remove(a: Admin): void {
  question.value = {
    title: `Retirer ${a.login} ?`,
    text: 'Ce compte ne pourra plus dessiner ni poser de logements.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Retirer', bad: true, go: () => attempt(() => ask('admin.set', { who: a.login, on: false })) },
    ],
  }
}
</script>

<template>
  <Sheet title="Administrateurs" about="Ils dessinent les intérieurs et posent les logements." wide="40rem" @close="say('ui.close', {})">
    <form @submit.prevent="add">
      <input v-model="who" class="field" maxlength="32" placeholder="Identifiant ou nom du personnage" />
      <button class="button main" :disabled="!who.trim() || busy"><UserPlus size="1.25rem" />Ajouter</button>
    </form>
    <ul>
      <li v-for="a in admins" :key="a.login">
        <ShieldCheck size="1.5rem" color="var(--sky)" />
        <div>
          <h2 class="one-line">{{ a.login }}</h2>
          <p class="soft one-line">{{ a.playing ? `Joue ${a.playing}` : 'Hors ligne' }}</p>
        </div>
        <span v-if="a.login === me" class="soft">Toi</span>
        <button v-else class="button bad" @click="remove(a)">Retirer</button>
      </li>
    </ul>
    <div>
      <button class="button" @click="say('shells', {})"><ArrowLeft size="1.25rem" />Intérieurs</button>
    </div>
  </Sheet>
</template>

<style scoped>
form {
  display: flex;
  gap: 0.625rem;
}
ul {
  overflow-y: auto;
}
li {
  display: flex;
  align-items: center;
  gap: 1rem;
  min-height: 4.25rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
li div {
  flex: 1;
  min-width: 0;
}
</style>
