<script setup lang="ts">
import { DoorOpen, House, MapPin, MapPinned, Pencil, Plus, Sofa, Trash2, UsersRound } from 'lucide-vue-next'
import { nextTick, ref } from 'vue'
import { ask, say } from '@/host'
import { MOST_NAME, type ShellCard } from '@/messages'
import ReadyMade from '@/parts/Ready.vue'
import Sheet from '@/parts/Sheet.vue'
import { attempt, question, shells, tell } from '@/store'

/** The list of those already made is open. */
const made = ref(false)
const naming = ref<number | null>(null)
const word = ref('')
function rename(s: ShellCard): void {
  ;[naming.value, word.value] = [s.id, s.name]
  nextTick(() => document.querySelector<HTMLInputElement>('.naming')?.select())
}
async function named(s: ShellCard): Promise<void> {
  if (naming.value !== s.id) return
  naming.value = null
  const name = word.value.trim()
  if (name && name !== s.name) await attempt(() => ask('shell.rename', { id: s.id, name }))
}
function remove(s: ShellCard): void {
  if (s.homes) return tell(`« ${s.name} » sert à un logement : supprime d'abord ce logement.`)
  question.value = {
    title: `Supprimer « ${s.name} » ?`,
    text: 'Cet intérieur sera perdu pour toujours.',
    ways: [
      { label: 'Garder', go: () => {} },
      { label: 'Supprimer', bad: true, go: () => attempt(() => ask('shell.delete', { id: s.id })) },
    ],
  }
}
const homes = (n: number): string => (n === 0 ? 'Aucun logement' : n === 1 ? '1 logement' : `${n} logements`)
</script>

<template>
  <ReadyMade v-if="made" @close="made = false" />
  <Sheet v-else title="Intérieurs" about="Dessine un intérieur, puis pose-le devant une porte de la ville. Tu peux aussi vendre ou louer une maison de la ville." wide="64rem" @close="say('ui.close', {})">
    <div class="top">
      <button class="button main" @click="attempt(() => ask('shell.new', {}))"><Plus size="1.25rem" />Nouvel intérieur</button>
      <button class="button" title="Maisons et bases déjà meublées et éclairées, à garder ou à changer" @click="made = true"><Sofa size="1.25rem" />Intérieurs tout faits</button>
      <button class="button" title="Une maison qui existe déjà en ville : sa zone, ses portes à clé, son prix" @click="attempt(() => ask('site.new', { house: true }))"><MapPinned size="1.25rem" />Maison de la ville</button>
      <button class="button" @click="say('admins', {})"><UsersRound size="1.25rem" />Administrateurs</button>
    </div>
    <p v-if="!shells.length" class="none soft">Aucun intérieur pour le moment. Commence par en dessiner un.</p>
    <ul v-else>
      <li v-for="s in shells" :key="s.id">
        <House size="1.625rem" color="var(--sky)" />
        <input
          v-if="naming === s.id"
          v-model="word"
          class="field naming"
          :maxlength="MOST_NAME"
          @keydown.enter="named(s)"
          @keydown.esc="naming = null"
          @blur="named(s)"
        />
        <div v-else class="who">
          <h2 class="one-line">{{ s.name }}</h2>
          <p class="soft">{{ homes(s.homes) }}</p>
        </div>
        <button class="button square" title="Renommer" @click="rename(s)"><Pencil size="1.125rem" /></button>
        <button class="button square bad" title="Supprimer" @click="remove(s)"><Trash2 size="1.125rem" /></button>
        <button class="button" @click="attempt(() => ask('shell.open', { id: s.id }))"><DoorOpen size="1.25rem" />Modifier</button>
        <button class="button main" @click="attempt(() => ask('shell.place', { id: s.id }))"><MapPin size="1.25rem" />Poser ce logement ici</button>
      </li>
    </ul>
  </Sheet>
</template>

<style scoped>
.top {
  display: flex;
  gap: 0.625rem;
}
ul {
  overflow-y: auto;
  margin-right: -0.75rem;
  padding-right: 0.75rem;
}
li {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  min-height: 4.75rem;
  box-shadow: inset 0 0.0625rem rgb(124 180 255 / 16%);
}
.who,
.naming {
  flex: 1;
  min-width: 0;
  margin-left: 0.375rem;
}
.none {
  padding: 2.5rem 0 3rem;
}
</style>
