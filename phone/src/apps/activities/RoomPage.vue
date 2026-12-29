<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Check, Crown, X } from 'lucide-vue-next'
import { state } from '../../store'
import Avatar from '../Avatar.vue'
import { act, count, enter, full, mapOf, mine, open, run, told, versus } from './activities'

const props = defineProps<{ id: number }>()
const LEAST = 6
const inside = computed(() => mine.value?.id === props.id)
const room = computed(() => (inside.value ? mine.value : state.lobby?.rooms.find((r) => r.id === props.id)))
const me = computed(() => room.value?.players.find((p) => p.me))
const left = computed(() => (room.value ? Math.max(0, room.value.size * 2 - room.value.players.length) : 0))
const ready = computed(() => room.value?.players.filter((p) => p.ready).length ?? 0)
const enough = computed(() => ready.value >= LEAST && ready.value % 2 === 0)
const plays = computed(() => room.value?.state === 'plays')
const sure = ref(false)
watch(plays, () => (sure.value = false))

/** In the middle of a game it is asked twice. */
async function leave(): Promise<void> {
  if (plays.value && !sure.value) sure.value = true
  else if (await run('leave')) open(null)
}
</script>

<template>
  <header>
    <b class="title">{{ me?.host ? 'Ton salon' : room ? `Salon de ${room.host}` : 'Salon' }}</b>
    <button class="glass circle" aria-label="Fermer" @click="open(null)"><X /></button>
  </header>
  <div class="scroll">
    <p v-if="!room" class="empty">Ce salon n'existe plus.</p>
    <template v-else>
      <div class="total">
        <strong>{{ told(room) }}</strong>
        <span>{{ versus(room) }}, {{ mapOf(room) }}</span>
      </div>
      <div class="white seats">
        <div v-for="(p, i) in room.players" :key="i">
          <Avatar :name="p.name" />
          <span class="grow"
            ><b
              ><span>{{ p.name }}</span
              ><Crown v-if="p.host" /><em v-if="p.me || p.mate">{{ p.me ? 'toi' : 'groupe' }}</em></b
            ><small>Niveau {{ p.level }}</small></span
          >
          <span v-if="p.ready" class="ready"><Check />Prêt</span>
          <span v-else class="late">Pas prêt</span>
        </div>
        <div v-if="left" class="left"><i v-for="n in left" :key="n" />{{ count(left, 'place') }} {{ left > 1 ? 'libres' : 'libre' }}</div>
      </div>
    </template>
  </div>
  <div v-if="room" class="foot">
    <p v-if="act.bad" class="wrong dark">{{ act.bad }}</p>
    <template v-if="!inside">
      <p v-if="mine">Quitte ton salon pour rejoindre celui-ci.</p>
      <button class="black" :disabled="!!mine || full(room) || act.busy" @click="enter('join', { room: id })">{{ full(room) ? 'Complet' : 'Rejoindre' }}</button>
    </template>
    <template v-else>
      <template v-if="!plays && me?.host">
        <button class="black" :class="{ pale: !me.ready }" :disabled="!enough || act.busy" @click="run('start')">Lancer maintenant</button>
        <p v-if="!enough">Il faut au moins {{ LEAST }} joueurs prêts, et un nombre pair.</p>
      </template>
      <div>
        <button class="black" :class="{ sure, pale: !sure }" :disabled="act.busy" @click="leave">{{ sure ? 'Quitter la partie ?' : 'Quitter' }}</button>
        <button v-if="!plays" class="black" :class="{ pale: me?.ready }" :disabled="act.busy" @click="run('ready', { on: !me?.ready })">{{ me?.ready ? 'Pas prêt' : 'Je suis prêt' }}</button>
      </div>
      <button v-if="!plays && state.lobby?.admin" class="trial" :disabled="act.busy" @click="run('start', { trial: true })">
        <b>Lancer un essai</b><small>Avec ceux qui sont là, sans rien gagner</small>
      </button>
    </template>
  </div>
</template>
