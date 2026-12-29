<script setup lang="ts">
import { computed } from 'vue'
import { ArrowDownUp, Banknote, ChartLine, ChevronRight, CreditCard, MessageCircle, Minus, PiggyBank, Plus, Send, Trophy, UsersRound } from 'lucide-vue-next'
import { dollars } from '../../format'
import { go, may, state } from '../../store'
import { aside, bank, common, crew, invested, mine, money, open, ours, percent, falls, pockets, rows, show, withGroup } from './bank'
import Face from './Face.vue'
import Rows from './Rows.vue'

const tier = computed(() => crew.value?.tiers[crew.value.tier]?.name ?? '')
const turn = (): unknown => (bank.account = ours.value ? 'mine' : 'group')
const count = (n: number, one: string): string => `${n} ${one}${n > 1 ? 's' : ''}`
</script>

<template>
  <div class="scroll tabbed">
    <header>
      <button class="me" aria-label="Mes infos" @click="show('activity')">{{ (ours ? (state.group?.name ?? '') : state.me.name).slice(0, 1).toUpperCase() }}</button>
      <button v-if="crew" class="glass pill" @click="turn">{{ ours ? state.group?.name : 'Mon compte' }}<ArrowDownUp /></button>
      <button class="glass circle" aria-label="Messages" @click="go('messages')"><MessageCircle /></button>
    </header>
    <div class="total">
      <strong>{{ ours && !may('see') ? 'Solde caché' : money === null ? '…' : dollars(money) }}</strong>
      <span v-if="ours">{{ may('see') ? 'Compte commun du groupe' : 'Ton rôle ne permet pas de le voir' }}</span>
      <span v-else>{{ state.bank ? `${dollars(state.bank.cash)} en main` : ' ' }}</span>
    </div>
    <button v-if="crew" class="glass account" @click="turn">
      <Face :icon="ours ? CreditCard : UsersRound" />
      <span class="grow"
        ><b>{{ ours ? 'Mon compte' : state.group?.name }}</b
        ><small>{{ ours ? 'Ton compte à toi' : 'Compte commun' }}</small></span
      >
      <b>{{ ours ? (mine === null ? '…' : dollars(mine)) : common === null ? 'Caché' : dollars(common) }}</b>
    </button>
    <div v-else class="glass account">
      <Face :icon="Banknote" />
      <span class="grow"><b>Espèces</b><small>À déposer dans un distributeur</small></span>
      <b>{{ state.bank ? dollars(state.bank.cash) : '…' }}</b>
    </div>
    <nav class="four">
      <button :disabled="!state.bank" @click="ours ? withGroup(false) : open({ kind: 'where', out: false })"><Plus />Déposer</button>
      <button :disabled="!state.bank || (ours && !may('spend'))" @click="ours ? withGroup(true) : open({ kind: 'where', out: true })"><Minus />Retirer</button>
      <button :disabled="!state.bank || (ours && !may('spend'))" @click="open({ kind: 'who' })"><Send />Envoyer</button>
      <button v-if="ours" @click="go('group')"><UsersRound />Groupe</button>
      <button v-else :disabled="!state.bank" @click="show('market')"><ChartLine />Investir</button>
    </nav>
    <div v-if="ours && crew" class="two">
      <button class="white" @click="go('group')">
        <span><Face :icon="UsersRound" /><b>Membres</b></span><strong>{{ state.group?.members.length }}</strong
        ><small>{{ count(state.group?.members.filter((m) => m.online).length ?? 0, 'connecté') }}</small>
      </button>
      <button class="white" @click="go('group')">
        <span><Face :icon="Trophy" /><b>Réputation</b></span><strong>{{ tier }}</strong
        ><small>Palier {{ crew.tier + 1 }} sur {{ crew.tiers.length }}</small>
      </button>
    </div>
    <div v-else class="two">
      <button class="white" @click="show('savings')">
        <span><Face :icon="PiggyBank" /><b>Épargne</b></span><strong>{{ dollars(aside) }}</strong
        ><small>{{ pockets.length ? count(pockets.length, 'cagnotte') : 'Rien de côté' }}</small>
      </button>
      <button class="white" @click="show('market')">
        <span><Face :icon="ChartLine" /><b>Placements</b></span><strong>{{ dollars(invested.worth) }}</strong
        ><small v-if="invested.paid" class="change" :class="{ down: falls(percent(invested.worth, invested.paid)) }">{{ percent(invested.worth, invested.paid) }}</small
        ><small v-else>Rien d'investi</small>
      </button>
    </div>
    <template v-if="!ours && state.bank && !pockets.length">
      <h2>Pour commencer</h2>
      <button class="white line" @click="open({ kind: 'goals' })">
        <Face :icon="PiggyBank" />
        <span class="grow"><b>Créer une cagnotte</b><small>Mets de l'argent de côté pour un projet</small></span>
        <ChevronRight class="next" />
      </button>
    </template>
    <template v-if="rows?.length">
      <h2>Derniers mouvements<button @click="show('activity')">Tout voir</button></h2>
      <div class="white list"><Rows :rows="rows.slice(0, 4)" /></div>
    </template>
  </div>
</template>
