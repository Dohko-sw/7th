<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Landmark, MessageCircle, Plus, Star, Pencil } from 'lucide-vue-next'
import { SkyAppPage, SkyDialog, SkyDialogButton, SkyList, SkyListItem, SkyNavbar, SkyScrollArea, SkySearchbar, SkySheet } from '@/ui'
import { ask } from '../host'
import { digits } from '../format'
import { go, state, type Contact } from '../store'
import Avatar from './Avatar.vue'

const search = ref('')
const seen = ref<number | null>(null)
const one = computed(() => state.contacts.find((c) => c.id === seen.value))
const form = ref<{ id?: number; name: string; number: string; favorite: boolean } | null>(null)
const leaving = ref(false)
const bad = ref('')
const busy = ref(false)
watch(form, (f) => f || (bad.value = ''))

const groups = computed(() => {
  const q = search.value.trim().toLowerCase()
  const found = state.contacts.filter((c) => !q || c.name.toLowerCase().includes(q) || c.number.includes(q.replace(/\D/g, '') || '-'))
  return [
    { title: 'Favoris', list: found.filter((c) => c.favorite) },
    { title: 'Tous', list: found.filter((c) => !c.favorite) },
  ].filter((g) => g.list.length)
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

function edit(c?: Contact): void {
  bad.value = ''
  form.value = c ? { ...c, number: digits(c.number) } : { name: '', number: '', favorite: false }
}

const save = (): Promise<void> =>
  run(async () => {
    const f = form.value!
    // Without a number, the name is a player's: the server knows theirs.
    if (!f.number.trim()) {
      const found = await ask<{ name: string; number: string }>('find', { name: f.name })
      Object.assign(f, { name: found.name, number: digits(found.number) })
    }
    state.contacts = await ask<Contact[]>('contact.save', f)
    form.value = null
  })

const favorite = (c: Contact): Promise<void> =>
  run(async () => {
    state.contacts = await ask<Contact[]>('contact.save', { ...c, favorite: !c.favorite })
  })

const remove = (): Promise<void> =>
  run(async () => {
    const id = seen.value
    leaving.value = false
    state.contacts = await ask<Contact[]>('contact.delete', { id })
    seen.value = null
  })
</script>

<template>
  <SkyAppPage dark label="Contacts">
    <template v-if="one">
      <SkyNavbar show-back back-label="Retour" @back="seen = null">
        <template #right>
          <button class="round" aria-label="Favori" @click="favorite(one)"><Star :fill="one.favorite ? 'currentColor' : 'none'" /></button>
          <button class="round" aria-label="Modifier" @click="edit(one)"><Pencil /></button>
        </template>
      </SkyNavbar>
      <SkyScrollArea>
        <div class="person">
          <Avatar big :name="one.name" />
          <h2>{{ one.name }}</h2>
          <p class="fresh">{{ digits(one.number) }}</p>
        </div>
        <div class="actions">
          <button @click="go('messages', one.number)"><MessageCircle />Message</button>
          <button @click="go('bank', one.number)"><Landmark />Envoyer de l'argent</button>
        </div>
        <div class="form"><button class="go danger" @click="leaving = true">Supprimer le contact</button></div>
        <p v-if="bad" class="bad">{{ bad }}</p>
      </SkyScrollArea>
    </template>
    <template v-else>
      <SkyNavbar title="Contacts" variant="large">
        <template #right><button class="round" aria-label="Ajouter" @click="edit()"><Plus /></button></template>
      </SkyNavbar>
      <SkyScrollArea>
        <div style="padding: 0 16px 4px"><SkySearchbar v-model="search" placeholder="Rechercher" /></div>
        <p class="heading">Mon numéro : {{ digits(state.me.number) || '…' }}</p>
        <template v-for="g in groups" :key="g.title">
          <p class="heading">{{ g.title }}</p>
          <SkyList inset strong>
            <SkyListItem v-for="c in g.list" :key="c.id" link link-component="button" :title="c.name" :subtitle="digits(c.number)" @click="seen = c.id">
              <template #media><Avatar :name="c.name" /></template>
            </SkyListItem>
          </SkyList>
        </template>
        <p v-if="!state.contacts.length" class="note">Ajoute un joueur avec son nom de personnage ou son numéro.</p>
        <p v-else-if="!groups.length" class="note">Aucun contact trouvé.</p>
      </SkyScrollArea>
    </template>
    <SkySheet :opened="!!form" swipe-to-close aria-label="Contact" @backdropclick="form = null" @swipeclose="form = null">
      <form v-if="form" class="form" @submit.prevent="save">
        <h3>{{ form.id ? 'Modifier le contact' : 'Nouveau contact' }}</h3>
        <label>Nom<input v-model="form.name" maxlength="32" /></label>
        <label>Numéro<input v-model="form.number" maxlength="12" placeholder="Vide : trouvé avec le nom du joueur" /></label>
        <p v-if="bad" class="bad">{{ bad }}</p>
        <button class="go" :disabled="busy || form.name.trim().length < 2">Enregistrer</button>
      </form>
    </SkySheet>
    <SkyDialog :opened="leaving" title="Supprimer ce contact ?" content="Tes messages restent." @backdropclick="leaving = false">
      <template #buttons>
        <SkyDialogButton @click="leaving = false">Annuler</SkyDialogButton>
        <SkyDialogButton strong @click="remove">Supprimer</SkyDialogButton>
      </template>
    </SkyDialog>
  </SkyAppPage>
</template>
