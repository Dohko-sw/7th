<script setup lang="ts">
// The members of the group, their roles, and how many more it may be.
import { Crown, Network, UserPlus } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import type { Party } from '@/messages'
import { counted, question, tell } from '@/store'
import { busy, crew, may, run, section } from './state'

const props = defineProps<{ party: Party }>()
const roleOf = (id: number): number => crew.value?.members.find((m) => m.id === id)?.role ?? (id === props.party.group?.chief ? 1 : 7)
const named = (role: number): string => crew.value?.roles.find((r) => r.role === role)?.name ?? ''
const members = computed(() => [...(props.party.group?.members ?? [])].sort((a, b) => roleOf(a.id) - roleOf(b.id) || Number(b.online) - Number(a.online)))
const seen = ref<number | null>(null)
const member = computed(() => members.value.find((m) => m.id === seen.value))
/** One acts on the ranks under one's own. */
const under = (id: number): boolean => id !== props.party.me && roleOf(id) > (crew.value?.role ?? 7) && (may('roles') || may('exclude'))
const roles = computed(() => crew.value?.roles.filter((r) => r.role > (crew.value?.role ?? 7)) ?? [])
const left = computed(() => props.party.most - members.value.length)
const name = ref('')
async function invite(): Promise<void> {
  const who = name.value.trim()
  if (await run('group.invite', { name: who })) {
    name.value = ''
    tell(`Invitation envoyée à ${who}.`, true)
  }
}
function exclude(id: number, who: string): void {
  question.value = {
    title: `Exclure ${who} ?`,
    text: 'Il faudra une nouvelle invitation pour revenir.',
    ways: [
      { label: 'Exclure', bad: true, go: async () => (await run('group.exclude', { id })) && (seen.value = null) },
      { label: 'Annuler', go: () => {} },
    ],
  }
}
</script>

<template>
  <div class="group">
    <ul>
      <li v-for="m in members" :key="m.id">
        <button :disabled="!under(m.id)" :class="{ on: m.id === seen, off: !m.online }" @click="seen = m.id === seen ? null : m.id">
          <span class="face">{{ m.name.slice(0, 1).toUpperCase() }}<i v-if="m.online" /></span>
          <span class="name"><b class="one-line">{{ m.name }}</b><small>Niveau {{ m.level }} · {{ m.online ? 'En ligne' : 'Hors ligne' }}</small></span>
          <span class="role"><Crown v-if="roleOf(m.id) === 1" size="1.125rem" />{{ named(roleOf(m.id)) }}</span>
        </button>
      </li>
    </ul>
    <aside>
      <div v-if="member" class="card">
        <h2>{{ member.name }}</h2>
        <p class="soft">{{ may('roles') ? 'Choisis son rôle.' : `Son rôle : ${named(roleOf(member.id))}.` }}</p>
        <div v-if="may('roles')" class="roles">
          <button v-for="r in roles" :key="r.role" :class="{ on: r.role === roleOf(member.id) }" :disabled="busy" @click="r.role !== roleOf(member!.id) && run('crew.role', { id: member!.id, role: r.role })">{{ r.name }}</button>
        </div>
        <button v-if="may('exclude')" class="button bad" :disabled="busy" @click="exclude(member.id, member.name)">Exclure du groupe</button>
      </div>
      <div class="card">
        <strong>{{ members.length }} / {{ party.most }}</strong>
        <p class="soft">{{ left > 0 ? `${counted(left, 'place libre', 'places libres')} dans le groupe.` : 'Ton groupe est complet.' }}</p>
        <form v-if="may('invite') && left > 0" @submit.prevent="invite">
          <input v-model="name" class="field" maxlength="32" placeholder="Nom du joueur" />
          <button class="button main" :disabled="busy || name.trim().length < 2"><UserPlus size="1.25rem" />Inviter</button>
        </form>
        <button v-if="left <= 0 && party.most < 16" class="button main" @click="section = 'tree'"><Network size="1.25rem" />Améliorer Effectif</button>
        <p v-if="party.group?.invited.length" class="soft">En attente : {{ party.group.invited.join(', ') }}</p>
      </div>
    </aside>
  </div>
</template>

<style scoped>
.group {
  flex: 1;
  display: flex;
  gap: 1.75rem;
  min-height: 0;
}
ul {
  flex: 1;
  display: grid;
  align-content: start;
  gap: 0.5rem;
  min-width: 0;
  overflow-y: auto;
}
li button {
  display: flex;
  align-items: center;
  gap: 1rem;
  width: 100%;
  min-height: 4.25rem;
  padding: 0 1.25rem 0 0.875rem;
  border-radius: 1.25rem;
  background: linear-gradient(100deg, rgb(74 138 240 / 22%), rgb(20 46 98 / 26%));
  text-align: left;
}
li button:hover:enabled {
  background: linear-gradient(100deg, rgb(74 138 240 / 36%), rgb(20 46 98 / 40%));
}
li button.on {
  box-shadow: inset 0 0 0 0.125rem var(--sky);
}
.face {
  position: relative;
  display: grid;
  place-items: center;
  width: 2.875rem;
  height: 2.875rem;
  border-radius: 50%;
  background: var(--chosen);
  font-size: 1.1875rem;
  font-weight: 700;
}
.face i {
  position: absolute;
  right: 0;
  bottom: 0;
  width: 0.875rem;
  height: 0.875rem;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 0 0 0.1875rem #12305f;
}
.off .face {
  background: #24457f;
}
.off .name b {
  color: var(--soft);
}
.name {
  flex: 1;
  min-width: 0;
}
.name b {
  display: block;
  font-size: 1.0625rem;
  font-weight: 650;
}
small {
  color: #bccff0;
  font-size: 0.875rem;
}
.role {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  color: var(--sky);
  font-weight: 620;
}
aside {
  display: grid;
  align-content: start;
  gap: 1.25rem;
  width: 21rem;
  overflow-y: auto;
}
.card {
  display: grid;
  gap: 0.875rem;
  padding: 1.5rem;
  border-radius: 1.5rem;
  background: linear-gradient(165deg, rgb(74 138 240 / 30%), rgb(20 46 98 / 42%) 60%);
}
.card h2 {
  font-size: 1.375rem;
}
.card strong {
  font-size: 2.25rem;
  line-height: 1.1;
  font-weight: 700;
}
.roles {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}
.roles button {
  min-height: 2.5rem;
  padding: 0 1rem;
  border-radius: 1.25rem;
  background: var(--press);
  font-weight: 600;
}
.roles button:hover {
  background: var(--over);
}
.roles .on {
  background: var(--chosen);
}
form {
  display: grid;
  gap: 0.625rem;
}
.button {
  min-height: 3rem;
  border-radius: 1rem;
}
</style>
