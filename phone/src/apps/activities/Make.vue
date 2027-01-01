<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Dices, MapPin, Minus, Plus, X } from 'lucide-vue-next'
import { SkyToggle } from '@/ui'
import { dollars } from '../../format'
import { state, type ActMap, type Kind } from '../../store'
import Face from '../bank/Face.vue'
import { act, enter, lasting, open, playable, sum, teamsOf, versus } from './activities'
import { KINDS, kindOf } from './kinds'
import Choices from './race/Choices.vue'
import type { Setup } from './race/race'

const props = defineProps<{ group: boolean; what?: Kind }>()
/** Players of a team, and where each plays for themselves. */
const MOST = 6
const alone = computed(() => [kind.value === 'race' ? 1 : 2, 12] as const)
const within = (n: number, [least, most]: readonly [number, number]): number => Math.min(most, Math.max(least, n))

// What was asked; what it gives follows from the maps there are, so nothing impossible is chosen.
const asked = ref<Kind>(props.what ?? 'heist')
const askedTeams = ref(2)
const askedMap = ref<number | null>(null)
const kind = computed(() => (teamsOf(asked.value) ? asked.value : (playable.value[0]?.is ?? 'heist')))
const is = computed(() => kindOf(kind.value))
const mostTeams = computed(() => Math.max(2, teamsOf(kind.value)))
const teams = computed(() => Math.min(askedTeams.value, mostTeams.value))
const maps = computed(() => (state.lobby?.maps ?? []).filter((m) => m.plays.some(([k, n]) => k === kind.value && (is.value.alone || n >= teams.value))))
const map = computed(() => (maps.value.some((m) => m.id === askedMap.value) ? askedMap.value : null))

// For a group, teams that hold all those who are there.
const there = props.group ? (state.group?.members.filter((m) => m.online).length ?? 0) : 0
const sized = (n: number, last: number[]): number[] =>
  Array.from({ length: n }, (_, i) => (there > 1 ? within(Math.ceil((there - i) / n), [1, MOST]) : (last[i] ?? last.at(-1) ?? 3)))
const sizes = ref(sized(teams.value, []))
watch(teams, (n) => (sizes.value = sized(n, sizes.value)))
const players = ref(there > 1 ? within(there, [2, 12]) : 8)
watch(kind, () => (players.value = within(players.value, alone.value)))
const sides = computed(() => (is.value.alone ? [players.value] : sizes.value))
const same = computed(() => sizes.value.every((n) => n === sizes.value[0]))
const short = computed(() => there - sum(sides.value))

const teamName = (i: number): string => (kind.value === 'heist' ? ['Attaque', 'Défense'][i] : `Équipe ${i + 1}`)
const mapSays = (m: ActMap): string => `${dollars(m.money)} à ${kind.value === 'heist' ? 'voler' : 'gagner'}, ${lasting(is.value.lasts ?? m.lasts)}`

const race = ref<Setup>({ track: null, class: 'open', laps: 3, rent: true, own: true, solid: false })
const ready = computed(() => (kind.value === 'race' ? !!state.lobby?.tracks : !!maps.value.length))

const all = ref(!props.group)
const invite = ref(props.group)
const make = (): Promise<void> =>
  enter('make', { kind: kind.value, sides: sides.value, map: map.value, open: all.value, invite: invite.value && !!state.group, race: kind.value === 'race' ? race.value : null })
</script>

<template>
  <header>
    <b class="title">{{ group ? 'Jouer avec mon groupe' : 'Créer un salon' }}</b>
    <button class="glass circle" aria-label="Fermer" @click="open(null)"><X /></button>
  </header>
  <div class="scroll">
    <h2>Activité</h2>
    <div class="what">
      <button v-for="k in KINDS" :key="k.is" class="white pick" :class="{ on: kind === k.is }" :disabled="!teamsOf(k.is)" @click="asked = k.is"><component :is="k.icon" />{{ k.name }}</button>
    </div>
    <p class="note">{{ is.about }}</p>

    <template v-if="is.alone">
      <h2>Joueurs</h2>
      <div class="white line players">
        <button class="glass circle" aria-label="Un de moins" :disabled="players <= alone[0]" @click="players--"><Minus /></button>
        <b>{{ versus(sides) }}</b>
        <button class="glass circle" aria-label="Un de plus" :disabled="players >= alone[1]" @click="players++"><Plus /></button>
      </div>
    </template>
    <template v-else>
      <h2>Équipes</h2>
      <div v-if="mostTeams > 2" class="glass halves wide">
        <button v-for="n in mostTeams - 1" :key="n" :class="{ on: teams === n + 1 }" @click="askedTeams = n + 1">{{ n + 1 }} équipes</button>
      </div>
      <div class="sides">
        <template v-for="(size, i) in sizes" :key="i">
          <span>{{ teamName(i) }}</span>
          <div class="glass halves wide">
            <button v-for="n in MOST" :key="n" :class="{ on: size === n }" @click="sizes[i] = n">{{ n }}</button>
          </div>
        </template>
      </div>
      <p class="note">{{ versus(sizes) }}<br />{{ kind === 'heist' && same ? "L'équipe qui attaque est tirée au sort." : 'Les joueurs sont répartis au hasard.' }}</p>
    </template>
    <p v-if="group && short > 0" class="note warn">Vous êtes {{ there }} en ligne : il manque {{ short }} {{ short > 1 ? 'places' : 'place' }}.</p>

    <Choices v-if="kind === 'race'" v-model="race" />
    <template v-else>
      <h2>Map</h2>
      <button class="white line pick" :class="{ on: map === null }" @click="askedMap = null">
        <Face :icon="Dices" /><span class="grow"><b>Au hasard</b><small>Choisie au début de la partie</small></span>
      </button>
      <button v-for="m in maps" :key="m.id" class="white line pick" :class="{ on: map === m.id }" @click="askedMap = m.id">
        <Face :icon="MapPin" />
        <span class="grow"
          ><b>{{ m.name }}</b
          ><small>{{ mapSays(m) }}</small></span
        >
      </button>
    </template>
    <template v-if="!group">
      <h2>Qui peut venir</h2>
      <div class="white line">
        <span class="grow"
          ><b>Ouvert à tous</b><small>{{ all ? 'Tout le monde peut venir' : state.group ? 'Seulement ton groupe' : 'Sans groupe, personne ne pourra venir' }}</small></span
        >
        <SkyToggle v-model="all" aria-label="Ouvert à tous" />
      </div>
      <div v-if="state.group" class="white line">
        <span class="grow"><b>Inviter mon groupe</b><small>Chacun reçoit une invitation</small></span>
        <SkyToggle v-model="invite" aria-label="Inviter mon groupe" />
      </div>
    </template>
  </div>
  <div class="foot">
    <p v-if="act.bad" class="wrong dark">{{ act.bad }}</p>
    <button class="black" :disabled="act.busy || !ready" @click="make">{{ group ? 'Inviter mon groupe' : 'Créer le salon' }}</button>
  </div>
</template>
