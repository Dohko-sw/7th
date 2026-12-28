<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { SendHorizontal, SquarePen, Trash2, UserPlus } from 'lucide-vue-next'
import { SkyAppPage, SkyDialog, SkyDialogButton, SkyList, SkyListItem, SkyNavbar, SkyScrollArea, SkySheet } from '@/ui'
import { ask } from '../host'
import { called, digits, when } from '../format'
import { loadTalks, openTalk, state, type Contact, type Talk, type Text } from '../store'
import Avatar from './Avatar.vue'

const draft = ref('')
const fresh = ref<string | null>(null)
const leaving = ref(false)
const bad = ref('')
const busy = ref(false)
const end = ref<HTMLElement | null>(null)

const unknown = computed(() => !!state.talk && !state.contacts.some((c) => c.number === state.talk!.number))
const matches = computed(() => {
  const q = (fresh.value ?? '').trim().toLowerCase()
  return state.contacts.filter((c) => !q || c.name.toLowerCase().includes(q))
})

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

const open = (number: string): Promise<void> =>
  run(async () => {
    await openTalk(number)
    fresh.value = null
  })

/** A number, a contact's name or a player's. */
const start = (): Promise<void> =>
  run(async () => {
    const typed = fresh.value!.trim()
    const known = state.contacts.find((c) => c.name.toLowerCase() === typed.toLowerCase())
    const number = known?.number ?? (/^[\d\s.-]{7,}$/.test(typed) ? typed : (await ask<Contact>('find', { name: typed })).number)
    await openTalk(number)
    fresh.value = null
  })

const send = (): Promise<void> =>
  run(async () => {
    const talk = state.talk!
    const text = draft.value.trim()
    if (!text) return
    const t = await ask<Text>('send', { number: talk.number, text })
    talk.texts.push(t)
    draft.value = ''
    void loadTalks().catch(() => {})
  })

const add = (): Promise<void> =>
  run(async () => {
    const { number, name } = state.talk!
    state.contacts = await ask<Contact[]>('contact.save', { name: name ?? digits(number), number, favorite: false })
  })

const remove = (): Promise<void> =>
  run(async () => {
    leaving.value = false
    state.talks = await ask<Talk[]>('talk.delete', { number: state.talk!.number })
    state.talk = null
  })

/** The hour, before the first message and after a silence. */
const gap = (i: number): boolean => {
  const t = state.talk!.texts
  return i === 0 || t[i].at - t[i - 1].at > 900
}

watch(
  () => state.talk?.texts.length,
  () => nextTick(() => end.value?.scrollIntoView({ block: 'end' })),
)
state.talk = null
void loadTalks().catch(() => {})
if (state.goal) void open(state.goal)
onUnmounted(() => (state.talk = null))
</script>

<template>
  <SkyAppPage dark label="Messages">
    <template v-if="state.talk">
      <SkyNavbar show-back back-label="Retour" :title="called(state.talk)" @back="state.talk = null">
        <template #right>
          <button v-if="unknown" class="round" aria-label="Ajouter aux contacts" @click="add"><UserPlus /></button>
          <button class="round" aria-label="Supprimer" @click="leaving = true"><Trash2 /></button>
        </template>
      </SkyNavbar>
      <SkyScrollArea>
        <div class="thread">
          <p v-if="!state.talk.texts.length" class="note" style="text-align: center">Écris le premier message.</p>
          <template v-for="(t, i) in state.talk.texts" :key="t.id">
            <time v-if="gap(i)">{{ when(t.at) }}</time>
            <p class="bubble" :class="{ mine: t.mine }">{{ t.text }}</p>
          </template>
          <span ref="end" />
        </div>
      </SkyScrollArea>
      <p v-if="bad" class="bad">{{ bad }}</p>
      <form class="write" @submit.prevent="send">
        <input v-model="draft" maxlength="300" placeholder="Message" />
        <button :disabled="busy || !draft.trim()" aria-label="Envoyer"><SendHorizontal /></button>
      </form>
    </template>
    <template v-else>
      <SkyNavbar title="Messages" variant="large">
        <template #right><button class="round" aria-label="Nouveau message" @click="fresh = ''"><SquarePen /></button></template>
      </SkyNavbar>
      <SkyScrollArea>
        <SkyList v-if="state.talks.length" inset strong>
          <SkyListItem
            v-for="t in state.talks"
            :key="t.number"
            link
            link-component="button"
            :chevron="false"
            :title="called(t)"
            :subtitle="(t.mine ? 'Toi : ' : '') + t.text"
            @click="open(t.number)"
          >
            <template #media><Avatar :name="t.name" /></template>
            <template #after>
              <span v-if="t.unread" class="dot">{{ t.unread }}</span>
              <span v-else style="font-size: 13px">{{ when(t.at) }}</span>
            </template>
          </SkyListItem>
        </SkyList>
        <p v-else class="note">Aucune conversation. Touche le crayon pour écrire à un joueur.</p>
        <p v-if="bad" class="bad">{{ bad }}</p>
      </SkyScrollArea>
    </template>
    <SkySheet :opened="fresh !== null" swipe-to-close aria-label="Nouveau message" @backdropclick="fresh = null" @swipeclose="fresh = null">
      <form v-if="fresh !== null" class="form" @submit.prevent="start">
        <h3>Nouveau message</h3>
        <label>À qui ?<input v-model="fresh" maxlength="32" placeholder="Nom du joueur ou numéro" /></label>
        <div v-if="matches.length" class="chips">
          <button v-for="c in matches" :key="c.id" type="button" @click="open(c.number)">{{ c.name }}</button>
        </div>
        <p v-if="bad" class="bad">{{ bad }}</p>
        <button class="go" :disabled="busy || fresh.trim().length < 2">Écrire</button>
      </form>
    </SkySheet>
    <SkyDialog :opened="leaving" title="Supprimer la conversation ?" content="L'autre personne garde la sienne." @backdropclick="leaving = false">
      <template #buttons>
        <SkyDialogButton @click="leaving = false">Annuler</SkyDialogButton>
        <SkyDialogButton strong @click="remove">Supprimer</SkyDialogButton>
      </template>
    </SkyDialog>
  </SkyAppPage>
</template>
