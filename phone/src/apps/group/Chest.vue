<script setup lang="ts">
import { ref, watch } from 'vue'
import { ArrowDownToLine, ArrowUpFromLine } from 'lucide-vue-next'
import { SkyList, SkyListItem } from '@/ui'
import { ask } from '../../host'
import { state } from '../../store'

type Laid = { id: number; name: string; rounds: number | null; by: string }
type Held = { weapon: number; name: string; rounds: number | null }
type Pile = { item: number; name: string; n: number }
/** `there` and `items`: the first of them; `weapons` and `piled`: how many there are. */
type Chest = { there: Laid[]; weapons: number; items: Pile[]; piled: number; hand: Held[]; take: boolean }

const chest = ref<Chest | null>(null)
const bad = ref('')
const busy = ref(false)
const rounds = (n: number | null): string => (n === null ? '' : n === 1 ? '1 balle' : `${n} balles`)

async function run(route: string, data: object = {}): Promise<void> {
  if (busy.value) return
  busy.value = true
  bad.value = ''
  try {
    chest.value = await ask<Chest>(route, data)
  } catch (e) {
    bad.value = (e as Error).message
    if (route !== 'crew.chest') chest.value = await ask<Chest>('crew.chest').catch(() => chest.value)
  }
  busy.value = false
}
/** The next weapons of a long list. */
async function more(): Promise<void> {
  const now = chest.value
  if (!now || busy.value) return
  busy.value = true
  try {
    const next = await ask<Chest>('crew.chest', { after: now.there.at(-1)?.id ?? 0 })
    if (chest.value === now) chest.value = { ...next, there: [...now.there, ...next.there] }
  } catch (e) {
    bad.value = (e as Error).message
  }
  busy.value = false
}
const number = (n: number): string => n.toLocaleString('fr-FR')
watch(
  () => [state.crew?.inside, state.crew?.kept, state.crew?.piled, state.open],
  () => {
    if (state.crew?.inside && state.open) void run('crew.chest')
    else if (!state.crew?.inside) chest.value = null
  },
  { immediate: true },
)
</script>

<template>
  <p v-if="bad" class="bad">{{ bad }}</p>
  <p v-if="!state.crew?.base" class="note">Il faut d'abord une base : le coffre est à l'intérieur.</p>
  <p v-else-if="!state.crew.inside" class="note">Va dans la base du groupe pour ouvrir le coffre. Elle est marquée sur ta carte.</p>
  <template v-else-if="chest">
    <SkyList v-if="chest.there.length || chest.items.length" inset strong>
      <SkyListItem v-for="t in chest.there" :key="t.id" :title="t.name" :subtitle="[rounds(t.rounds), `rangé par ${t.by}`].filter(Boolean).join(' · ')">
        <template v-if="chest.take" #after>
          <button class="small" :disabled="busy" @click="run('crew.chest.take', { id: t.id })"><ArrowUpFromLine :size="17" />Prendre</button>
        </template>
      </SkyListItem>
      <SkyListItem v-if="chest.there.length < chest.weapons" link link-component="button" title="Voir la suite" :subtitle="`${number(chest.weapons)} armes en tout`" @click="more" />
      <SkyListItem v-for="i in chest.items" :key="`i${i.item}`" :title="i.name" :subtitle="`×${number(i.n)}`" />
      <SkyListItem v-if="chest.items.length < chest.piled" :title="chest.piled - chest.items.length === 1 ? 'Et une autre sorte' : `Et ${number(chest.piled - chest.items.length)} autres sortes`" />
    </SkyList>
    <p v-else class="note">Il est vide.</p>
    <p v-if="chest.items.length" class="note">Nourriture, munitions et le reste se prennent sur place, au point de stockage ou au coffre de la base.</p>
    <p class="heading">Sur toi</p>
    <SkyList v-if="chest.hand.length" inset strong>
      <SkyListItem v-for="h in chest.hand" :key="h.weapon" :title="h.name" :subtitle="rounds(h.rounds)">
        <template #after>
          <button class="small" :disabled="busy" @click="run('crew.chest.put', { weapon: h.weapon })"><ArrowDownToLine :size="17" />Ranger</button>
        </template>
      </SkyListItem>
    </SkyList>
    <p v-else class="note">Tu n'as pas d'arme.</p>
    <p v-if="!chest.take" class="note">Ton rôle permet de ranger, pas de prendre.</p>
  </template>
</template>
