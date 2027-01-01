<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Archive, Crown, House, Landmark, Pencil, ShieldCheck, Tablet, UserPlus } from 'lucide-vue-next'
import { SkyAppPage, SkyDialog, SkyDialogButton, SkyList, SkyListItem, SkyNavbar, SkyScrollArea, SkySheet } from '@/ui'
import { ask, say } from '../host'
import { dollars, flatHas } from '../format'
import { go, loadCrew, may, state, type Base, type Flat, type Right } from '../store'
import Avatar from './Avatar.vue'
import Bases from './group/Bases.vue'
import Chest from './group/Chest.vue'
import Fame from './group/Fame.vue'
import FameCard from './group/FameCard.vue'
import Roles from './group/Roles.vue'
import { TASKS } from './group/words'

const FORMS = {
  create: { title: 'Créer un groupe', label: 'Nom du groupe', button: 'Créer' },
  rename: { title: 'Renommer le groupe', label: 'Nouveau nom', button: 'Renommer' },
  invite: { title: 'Inviter un joueur', label: 'Nom du joueur', button: 'Inviter' },
}
const PAGES = { fame: 'Réputation', base: 'Base', chest: 'Coffre', roles: 'Rôles' }
type Page = keyof typeof PAGES
type Sure = { title: string; text: string; yes: string; no: string; act: () => Promise<void> }

const page = ref<Page | null>(state.goal && state.goal in PAGES ? (state.goal as Page) : null)
const role = ref<number | null>(null)
const form = ref<{ what: keyof typeof FORMS; name: string } | null>(null)
const seen = ref<number | null>(null)
const sure = ref<Sure | null>(null)
/** The flat of the base that is being given. */
const flat = ref<Flat | null>(null)
const bad = ref('')
const busy = ref(false)
watch(form, (f) => f || (bad.value = ''))
watch([page, role], () => (bad.value = ''))
watch(
  () => state.group?.id,
  (id) => id || ((page.value = null), (role.value = null), (seen.value = null)),
)

const crew = computed(() => (state.crew && state.crew.id === state.group?.id ? state.crew : null))
const roleOf = (id: number): number => crew.value?.members.find((m) => m.id === id)?.role ?? (id === state.group?.chief ? 1 : 6)
const named = (n: number): string => crew.value?.roles.find((r) => r.role === n)?.name ?? (n === 1 ? 'Chef' : '')
const members = computed(() => [...(state.group?.members ?? [])].sort((a, b) => roleOf(a.id) - roleOf(b.id)))
const member = computed(() => state.group?.members.find((m) => m.id === seen.value))
const chief = computed(() => state.group?.chief === state.myId)
/** One acts on the ranks under one's own. */
const under = (id: number): boolean => {
  if (id === state.myId) return false
  if (!crew.value) return chief.value
  return roleOf(id) > crew.value.role && (chief.value || may('roles') || may('exclude'))
}
const title = computed(() => (page.value === 'roles' && role.value ? named(role.value) : page.value ? PAGES[page.value] : (state.group?.name ?? 'Groupe')))

async function run(route: string, data: object = {}): Promise<void> {
  if (busy.value) return
  busy.value = true
  bad.value = ''
  try {
    const said = await ask<unknown>(route, data)
    if (route.startsWith('crew.')) state.crew = said as typeof state.crew
    form.value = null
    seen.value = null
    flat.value = null
  } catch (e) {
    bad.value = (e as Error).message
  }
  sure.value = null
  busy.value = false
}
const act = (what: string, data: object = {}): Promise<void> => run(`group.${what}`, data)

const stored = computed(() => {
  const { kept = 0, piled = 0 } = crew.value ?? {}
  return [kept && `${kept} arme${kept > 1 ? 's' : ''}`, piled && `${piled} sorte${piled > 1 ? 's' : ''} d’affaires`].filter(Boolean).join(', ')
})
function write(what: keyof typeof FORMS): void {
  bad.value = ''
  form.value = { what, name: what === 'rename' ? (state.group?.name ?? '') : '' }
}
function back(): void {
  if (role.value) role.value = null
  else page.value = null
}
async function save(r: { role: number; name: string; rights: Right[] }): Promise<void> {
  await run('crew.rights', r)
  if (!bad.value) role.value = null
}
function buy(b: Base): void {
  sure.value = { title: `Acheter « ${b.name} » ?`, text: `${dollars(b.price)} seront pris sur le compte du groupe.`, yes: 'Acheter', no: 'Annuler', act: () => run('crew.buy', { id: b.id }) }
}
function sell(b: Base): void {
  const kept = stored.value ? ' Ce qui est dans le coffre y reste, pour la prochaine base.' : ''
  sure.value = { title: `Vendre « ${b.name} » ?`, text: `Le groupe récupère ${dollars(b.refund ?? 0)}, moins que le prix d'achat.${kept}`, yes: 'Vendre', no: 'Garder', act: () => run('crew.sell') }
}
function hand(id: number, name: string): void {
  sure.value = { title: `Nommer ${name} chef ?`, text: 'Il aura tous les droits et toi, le rôle juste en dessous.', yes: 'Nommer', no: 'Annuler', act: () => act('promote', { id }) }
}
function leave(): void {
  const last = state.group?.members.length === 1
  if (last && crew.value?.base && stored.value) {
    sure.value = { title: 'Vide d’abord le coffre', text: 'Tu es le dernier : le groupe disparaît quand tu pars, et le coffre avec lui. Va prendre ce qu’il contient.', yes: 'Voir le coffre', no: 'Annuler', act: async () => ((page.value = 'chest'), (sure.value = null), undefined) }
    return
  }
  const text = last
    ? `Tu es le dernier : le groupe disparaît.${crew.value?.base ? ' Sa base est vendue.' : ''} Son argent va sur ton compte${stored.value ? ', et ce qui reste dans le coffre est perdu : achète d’abord une base pour le reprendre' : ''}.`
    : chief.value
      ? 'Le membre au rang le plus haut devient chef. Il te faudra une invitation pour revenir.'
      : 'Il faudra une nouvelle invitation pour revenir.'
  sure.value = { title: 'Quitter le groupe ?', text, yes: 'Quitter', no: 'Rester', act: () => act('leave') }
}
const about = (id: number, level: number, online: boolean): string =>
  [named(roleOf(id)), `Niveau ${level}`, online ? 'En ligne' : 'Hors ligne'].filter(Boolean).join(' · ')

if (state.group) void loadCrew().catch(() => {})
</script>

<template>
  <SkyAppPage dark label="Groupe">
    <SkyNavbar :title="title" variant="large" :show-back="!!page" back-label="Groupe" @back="back">
      <template v-if="state.group && !page" #right>
        <button v-if="crew ? may('name') : chief" class="round" aria-label="Renommer" @click="write('rename')"><Pencil /></button>
        <button v-if="!crew || may('invite')" class="round" aria-label="Inviter" @click="write('invite')"><UserPlus /></button>
      </template>
    </SkyNavbar>
    <SkyScrollArea :key="`${page} ${role}`">
      <p v-if="bad && !form && !member && !flat" class="bad">{{ bad }}</p>
      <Fame v-if="page === 'fame'" />
      <Bases v-else-if="page === 'base'" :busy="busy" @buy="buy" @sell="sell" @flat="(f) => ((flat = f), (bad = ''))" />
      <Chest v-else-if="page === 'chest'" />
      <Roles v-else-if="page === 'roles'" :role="role" :busy="busy" @open="(r) => (role = r)" @save="save" />
      <template v-else>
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
          <template v-if="crew">
            <button class="wide" aria-label="Réputation" @click="page = 'fame'"><FameCard :crew="crew" /></button>
            <SkyList inset strong style="margin-top: 14px">
              <SkyListItem link link-component="button" title="Compte" :subtitle="crew.money === null ? 'Déposer de l’argent' : dollars(crew.money)" @click="go('bank', 'group')">
                <template #media><span class="avatar"><Landmark :size="20" /></span></template>
              </SkyListItem>
              <SkyListItem link link-component="button" title="Base" :subtitle="crew.base?.name ?? 'Choisir dans le catalogue'" @click="page = 'base'">
                <template #media><span class="avatar"><House :size="20" /></span></template>
              </SkyListItem>
              <SkyListItem v-if="state.tablet" link link-component="button" title="Tablette" subtitle="Améliorations et raids" @click="say('ui.tablet')">
                <template #media><span class="avatar"><Tablet :size="20" /></span></template>
              </SkyListItem>
              <SkyListItem v-if="may('chest')" link link-component="button" title="Coffre" :subtitle="stored || 'Vide'" @click="page = 'chest'">
                <template #media><span class="avatar"><Archive :size="20" /></span></template>
              </SkyListItem>
              <SkyListItem link link-component="button" title="Rôles" :subtitle="`Le tien : ${named(crew.role)}`" @click="page = 'roles'">
                <template #media><span class="avatar"><ShieldCheck :size="20" /></span></template>
              </SkyListItem>
            </SkyList>
          </template>
          <p class="heading">Membres : {{ state.group.members.length }} sur {{ state.most }}</p>
          <SkyList inset strong>
            <SkyListItem
              v-for="m in members"
              :key="m.id"
              :link="under(m.id)"
              link-component="button"
              :title="m.name"
              :subtitle="about(m.id, m.level, m.online)"
              @click="under(m.id) && ((seen = m.id), (bad = ''))"
            >
              <template #media><Avatar :name="m.name" :style="{ opacity: m.online ? 1 : 0.45 }" /></template>
              <template #after><Crown v-if="m.id === state.group.chief" :size="18" class="fresh" /></template>
            </SkyListItem>
          </SkyList>
          <template v-if="state.group.invited.length">
            <p class="heading">Invités, en attente</p>
            <p class="note" style="padding-top: 0">{{ state.group.invited.join(', ') }}</p>
          </template>
          <div class="form" style="padding-top: 18px"><button class="go danger" @click="leave">Quitter le groupe</button></div>
        </template>
        <template v-else>
          <p class="note">Joue avec tes amis : un compte commun, une base, et une réputation à faire monter ensemble.</p>
          <div class="form"><button class="go" @click="write('create')">Créer un groupe</button></div>
        </template>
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
        <div v-if="crew && may('roles')" class="pick">
          <button
            v-for="r in crew.roles.filter((r) => r.role > crew!.role)"
            :key="r.role"
            :class="{ on: r.role === roleOf(member.id) }"
            :disabled="busy"
            @click="r.role !== roleOf(member!.id) && run('crew.role', { id: member!.id, role: r.role })"
          >
            <b>{{ r.name }}</b><small>{{ TASKS[r.role - 1] }}</small>
          </button>
        </div>
        <button v-if="chief" class="go quiet" :disabled="busy" @click="hand(member.id, member.name)">Nommer chef</button>
        <button v-if="!crew || may('exclude')" class="go danger" :disabled="busy" @click="act('exclude', { id: member.id })">Exclure du groupe</button>
      </div>
    </SkySheet>
    <SkySheet :opened="!!flat" swipe-to-close aria-label="Appart" @backdropclick="flat = null" @swipeclose="flat = null">
      <div v-if="flat && crew?.base" class="form">
        <h3>Appart {{ flat.n }}</h3>
        <p class="note" style="padding: 0">{{ flat.who ? `À ${flat.who}` : 'Libre' }} · {{ flatHas(flat) }}. Seuls son habitant et le chef l’ouvrent.</p>
        <p v-if="bad" class="bad">{{ bad }}</p>
        <div class="pick">
          <button v-for="m in members" :key="m.id" :class="{ on: m.name === flat.who }" :disabled="busy" @click="m.name !== flat!.who && run('crew.flat', { id: crew!.base!.id, n: flat!.n, who: m.name })">
            <b>{{ m.name }}</b><small>{{ named(roleOf(m.id)) }}</small>
          </button>
        </div>
        <button v-if="flat.who" class="go danger" :disabled="busy" @click="run('crew.flat', { id: crew!.base!.id, n: flat!.n, who: null })">Reprendre l’appart</button>
      </div>
    </SkySheet>
    <SkyDialog :opened="!!sure" :title="sure?.title ?? ''" :content="sure?.text ?? ''" @backdropclick="sure = null">
      <template #buttons>
        <SkyDialogButton @click="sure = null">{{ sure?.no }}</SkyDialogButton>
        <SkyDialogButton strong @click="sure?.act()">{{ sure?.yes }}</SkyDialogButton>
      </template>
    </SkyDialog>
  </SkyAppPage>
</template>
