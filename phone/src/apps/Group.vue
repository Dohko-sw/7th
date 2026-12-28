<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Crown, Pencil, UserPlus } from 'lucide-vue-next'
import { SkyAppPage, SkyDialog, SkyDialogButton, SkyList, SkyListItem, SkyNavbar, SkyScrollArea, SkySheet } from '@/ui'
import { ask } from '../host'
import { state } from '../store'
import Avatar from './Avatar.vue'

const FORMS = {
  create: { title: 'Créer un groupe', label: 'Nom du groupe', button: 'Créer' },
  rename: { title: 'Renommer le groupe', label: 'Nouveau nom', button: 'Renommer' },
  invite: { title: 'Inviter un joueur', label: 'Nom du joueur', button: 'Inviter' },
}
const form = ref<{ what: keyof typeof FORMS; name: string } | null>(null)
const seen = ref<number | null>(null)
const leaving = ref(false)
const bad = ref('')
const busy = ref(false)
watch(form, (f) => f || (bad.value = ''))
const chief = computed(() => state.group?.chief === state.myId)
const member = computed(() => state.group?.members.find((m) => m.id === seen.value))

async function act(what: string, data: object = {}): Promise<void> {
  if (busy.value) return
  busy.value = true
  bad.value = ''
  try {
    await ask(`group.${what}`, data)
    form.value = null
    seen.value = null
  } catch (e) {
    bad.value = (e as Error).message
  }
  leaving.value = false
  busy.value = false
}

function write(what: keyof typeof FORMS): void {
  bad.value = ''
  form.value = { what, name: what === 'rename' ? (state.group?.name ?? '') : '' }
}

const about = (id: number, level: number, online: boolean): string =>
  [id === state.group?.chief ? 'Chef' : '', `Niveau ${level}`, online ? 'En ligne' : 'Hors ligne'].filter(Boolean).join(' · ')
</script>

<template>
  <SkyAppPage dark label="Groupe">
    <SkyNavbar :title="state.group?.name ?? 'Groupe'" variant="large">
      <template v-if="state.group" #right>
        <button v-if="chief" class="round" aria-label="Renommer" @click="write('rename')"><Pencil /></button>
        <button class="round" aria-label="Inviter" @click="write('invite')"><UserPlus /></button>
      </template>
    </SkyNavbar>
    <SkyScrollArea>
      <p v-if="bad && !form && !member" class="bad">{{ bad }}</p>
      <template v-if="state.invites.length">
        <p class="heading">Mes invitations</p>
        <div v-for="i in state.invites" :key="i.id" class="card">
          <small>{{ i.from }} t'invite dans</small>
          <strong style="font-size: 24px">{{ i.name }}</strong>
          <div class="actions" style="padding: 14px 0 0">
            <button class="go quiet" :disabled="busy" @click="act('reply', { id: i.id, yes: false })">Refuser</button>
            <button class="go" :disabled="busy" @click="act('reply', { id: i.id, yes: true })">Accepter</button>
          </div>
        </div>
      </template>
      <template v-if="state.group">
        <p class="heading">Membres : {{ state.group.members.length }} sur {{ state.most }}</p>
        <SkyList inset strong>
          <SkyListItem
            v-for="m in state.group.members"
            :key="m.id"
            :link="chief && m.id !== state.myId"
            link-component="button"
            :title="m.name"
            :subtitle="about(m.id, m.level, m.online)"
            @click="chief && m.id !== state.myId && ((seen = m.id), (bad = ''))"
          >
            <template #media><Avatar :name="m.name" :style="{ opacity: m.online ? 1 : 0.45 }" /></template>
            <template #after><Crown v-if="m.id === state.group.chief" :size="18" class="fresh" /></template>
          </SkyListItem>
        </SkyList>
        <template v-if="state.group.invited.length">
          <p class="heading">Invités, en attente</p>
          <p class="note" style="padding-top: 0">{{ state.group.invited.join(', ') }}</p>
        </template>
        <div class="form" style="padding-top: 18px"><button class="go danger" @click="leaving = true">Quitter le groupe</button></div>
      </template>
      <template v-else>
        <p class="note">Joue avec tes amis : vous gagnez plus d'XP ensemble.</p>
        <div class="form"><button class="go" @click="write('create')">Créer un groupe</button></div>
      </template>
    </SkyScrollArea>
    <SkySheet :opened="!!form" swipe-to-close aria-label="Groupe" @backdropclick="form = null" @swipeclose="form = null">
      <form v-if="form" class="form" @submit.prevent="act(form.what, { name: form.name })">
        <h3>{{ FORMS[form.what].title }}</h3>
        <label>{{ FORMS[form.what].label }}<input v-model="form.name" maxlength="32" /></label>
        <div v-if="form.what === 'invite' && state.contacts.length" class="chips">
          <button v-for="c in state.contacts" :key="c.id" type="button" :class="{ on: c.name === form.name }" @click="form.name = c.name">{{ c.name }}</button>
        </div>
        <p v-if="bad" class="bad">{{ bad }}</p>
        <button class="go" :disabled="busy || form.name.trim().length < 2">{{ FORMS[form.what].button }}</button>
      </form>
    </SkySheet>
    <SkySheet :opened="!!member" swipe-to-close aria-label="Membre" @backdropclick="seen = null" @swipeclose="seen = null">
      <div v-if="member" class="form">
        <h3>{{ member.name }}</h3>
        <p v-if="bad" class="bad">{{ bad }}</p>
        <button class="go" :disabled="busy" @click="act('promote', { id: member.id })">Nommer chef</button>
        <button class="go danger" :disabled="busy" @click="act('exclude', { id: member.id })">Exclure du groupe</button>
      </div>
    </SkySheet>
    <SkyDialog :opened="leaving" title="Quitter le groupe ?" content="Il faudra une nouvelle invitation pour revenir." @backdropclick="leaving = false">
      <template #buttons>
        <SkyDialogButton @click="leaving = false">Rester</SkyDialogButton>
        <SkyDialogButton strong @click="act('leave')">Quitter</SkyDialogButton>
      </template>
    </SkyDialog>
  </SkyAppPage>
</template>
