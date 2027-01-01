<script setup lang="ts">
// What a group makes better, as a tree: a node for each kind, its ring one part a step.
import { Check, CircleDollarSign, CopyCheck, Cross, Crosshair, Handshake, Lock, LockKeyhole, Package, Plus, Radar, Siren, Star, Truck, Users, type LucideIcon } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import logo from '@/assets/logo-7th.png'
import type { PerkNode } from '@/messages'
import { money as dollars, question, tell } from '@/store'
import Guard from './Guard.vue'
import { busy, crew, lacks, levelOf, may, money, nameOf, run, tablet, type Lack } from './state'

/** Where each is drawn, of a thousand by 760. */
const PLACES: Record<string, [number, number]> = {
  guards: [140, 356], alarm: [350, 356], weapons: [68, 618], safe: [212, 618], radar: [350, 618],
  members: [494, 356], medic: [616, 356], storage: [738, 356],
  haulage: [738, 618], fence: [908, 356],
}
const BRANCHES: Record<string, [number, number]> = { Défense: [245, 196], Organisation: [616, 196], Affaires: [908, 196] }
const ROOT: [number, number] = [616, 62]
const ICONS: Record<string, LucideIcon | typeof Guard> = {
  storage: Package, members: Users, medic: Cross, guards: Guard, weapons: Crosshair, safe: LockKeyhole, alarm: Siren, radar: Radar, fence: Handshake, haulage: Truck,
}
const BADGES: Record<Exclude<Lack, null> | 'open', LucideIcon> = { full: Check, before: Lock, tier: Star, money: CircleDollarSign, open: Plus }
const LEGEND: [keyof typeof BADGES, string][] = [
  ['open', 'Disponible'],
  ['full', 'Terminé'],
  ['money', 'Pas assez d’argent'],
  ['tier', 'Pas assez de réputation'],
  ['before', 'Bloquée par une autre'],
]

const nodes = computed(() =>
  (tablet.value?.tree ?? []).filter((n) => PLACES[n.id]).map((n) => ({ ...n, lack: lacks(n), at: PLACES[n.id], icon: ICONS[n.id] ?? CopyCheck })),
)
const chosen = ref('storage')
const now = computed(() => nodes.value.find((n) => n.id === chosen.value) ?? nodes.value[0])
/** Under the name of a node, where what comes after it hangs. */
const UNDER = 116
const way = ([ax, ay]: [number, number], [bx, by]: [number, number]): string => `M${ax} ${ay} C${ax} ${(ay + by) / 2} ${bx} ${(ay + by) / 2} ${bx} ${by}`
const links = computed(() => [
  ...Object.values(BRANCHES).map((b) => ({ d: way(ROOT, b), on: true })),
  ...nodes.value.map((n) =>
    n.after && PLACES[n.after[0]] ? { d: way([PLACES[n.after[0]][0], PLACES[n.after[0]][1] + UNDER], n.at), on: levelOf(n.after[0]) >= n.after[1] } : { d: way(BRANCHES[n.branch] ?? ROOT, n.at), on: true },
  ),
])
/** One part of the ring for each step, with a little between them. */
const RING = 2 * Math.PI * 46
function parts(n: PerkNode): { on: boolean; dash: string; off: number }[] {
  const gap = n.steps.length > 1 ? 9 : 0
  const long = RING / n.steps.length
  return n.steps.map((_, i) => ({ on: i < n.level, dash: `${long - gap} ${RING - long + gap}`, off: -(i * long + gap / 2) }))
}
const step = computed(() => now.value?.steps[now.value.level])
const tierName = (t: number): string => crew.value?.tiers[t - 1]?.name ?? ''
const needs = computed(() => {
  const [n, s] = [now.value, step.value]
  if (!n || !s) return []
  const all = [{ text: `Réputation ${tierName(s[1])}`, ok: (crew.value?.tier ?? 1) >= s[1] }]
  if (n.after) all.unshift({ text: `${nameOf(n.after[0])}, étape ${n.after[1]}`, ok: levelOf(n.after[0]) >= n.after[1] })
  all.push({ text: money.value === null ? `${dollars(s[0])} sur le compte` : `Compte du groupe : ${dollars(money.value)}`, ok: money.value === null || money.value >= s[0] })
  return all
})
const right = computed(() => may('base'))
function unlock(): void {
  const [n, s] = [now.value, step.value]
  if (!n || !s) return
  question.value = {
    title: `Débloquer ${n.name}, étape ${n.level + 1} ?`,
    text: `${dollars(s[0])} seront pris sur le compte du groupe.`,
    ways: [
      { label: 'Débloquer', go: async () => (await run('tab.unlock', { perk: n.id, level: n.level + 1 })) && tell(`${n.name} : étape ${n.level + 1} débloquée.`, true) },
      { label: 'Annuler', go: () => {} },
    ],
  }
}
</script>

<template>
  <div class="tree">
    <div class="stage">
      <div class="map">
        <svg viewBox="0 0 1000 760" preserveAspectRatio="none">
          <path v-for="l in links" :key="l.d" :d="l.d" :class="{ on: l.on }" />
        </svg>
        <span class="root" :style="{ left: `${ROOT[0] / 10}%`, top: `${ROOT[1] / 7.6}%` }"><img :src="logo" alt="" /></span>
        <b v-for="(at, name) in BRANCHES" :key="name" class="branch" :style="{ left: `${at[0] / 10}%`, top: `${at[1] / 7.6}%` }">{{ name }}</b>
        <button
          v-for="n in nodes"
          :key="n.id"
          class="node"
          :class="[n.lack ?? 'open', { on: n.id === now?.id, some: n.level > 0 }]"
          :style="{ left: `${n.at[0] / 10}%`, top: `${n.at[1] / 7.6}%` }"
          :aria-label="n.name"
          @click="chosen = n.id"
        >
          <span class="disc">
            <svg viewBox="0 0 100 100"><circle v-for="(p, i) in parts(n)" :key="i" cx="50" cy="50" r="46" :class="{ had: p.on }" :stroke-dasharray="p.dash" :stroke-dashoffset="p.off" /></svg>
            <component :is="n.icon" size="1.875rem" class="icon" />
            <em><component :is="BADGES[n.lack ?? 'open']" size="0.9375rem" /></em>
          </span>
          <b>{{ n.name }}</b>
          <small>{{ n.level }} / {{ n.steps.length }}</small>
        </button>
      </div>
      <ul class="legend">
        <li v-for="[is, text] in LEGEND" :key="is" :class="is"><em><component :is="BADGES[is]" size="0.8125rem" /></em>{{ text }}</li>
      </ul>
    </div>
    <aside v-if="now">
      <div class="head">
        <span><component :is="now.icon" size="1.75rem" /></span>
        <div>
          <h2>{{ now.name }}</h2>
          <small>{{ step ? `Étape ${now.level + 1} sur ${now.steps.length}` : 'Toutes les étapes sont débloquées' }}</small>
        </div>
      </div>
      <p class="soft">{{ now.about }}</p>
      <div class="change">
        <div><small>Maintenant</small><b>{{ now.gives[now.level] }}</b></div>
        <div v-if="step" class="then"><small>Ensuite</small><b>{{ now.gives[now.level + 1] }}</b></div>
      </div>
      <template v-if="step">
        <ul class="needs">
          <li v-for="n in needs" :key="n.text" :class="{ ok: n.ok }"><component :is="n.ok ? Check : Lock" size="1.125rem" />{{ n.text }}</li>
        </ul>
        <div class="buy">
          <strong>{{ dollars(step[0]) }}</strong>
          <button class="button main" :disabled="busy || !right || !!now.lack" @click="unlock">Débloquer</button>
          <small v-if="!right">Ton rôle ne permet pas de dépenser pour la base.</small>
        </div>
      </template>
    </aside>
  </div>
</template>

<style scoped>
.tree {
  flex: 1;
  display: flex;
  gap: 1.75rem;
  min-height: 0;
}
.stage {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.map {
  position: relative;
  flex: 1;
  min-height: 0;
}
.map > svg {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
path {
  fill: none;
  stroke: rgb(124 180 255 / 22%);
  stroke-width: 2.5;
  stroke-dasharray: 5 7;
  vector-effect: non-scaling-stroke;
}
path.on {
  stroke: #3d8ef2;
  stroke-dasharray: none;
}
.root,
.branch,
.node {
  position: absolute;
  translate: -50% -50%;
}
.root {
  display: grid;
  place-items: center;
  width: 5rem;
  height: 5rem;
  border-radius: 50%;
  background: radial-gradient(circle at 50% 30%, #1c55b8, #0a1a3c);
  box-shadow: 0 0 2.5rem rgb(43 134 255 / 45%);
}
.root img {
  width: 2.875rem;
  height: 2.875rem;
}
.branch {
  padding: 0.3125rem 1rem;
  border-radius: 1rem;
  background: #123a80;
  font-size: 0.9375rem;
  font-weight: 650;
}
.node {
  display: grid;
  justify-items: center;
  /* The disc is on the point, its name under it. */
  translate: -50% -2.625rem;
  width: 7.5rem;
  border-radius: 1rem;
  outline: none;
}
.node > b {
  margin-top: 0.5rem;
  font-size: 0.9375rem;
  font-weight: 650;
}
.node > small {
  color: var(--soft);
  font-size: 0.8125rem;
}
.disc {
  position: relative;
  display: grid;
  place-items: center;
  width: 5.25rem;
  height: 5.25rem;
  border-radius: 50%;
  background: radial-gradient(circle at 50% 25%, #173a78, #0a1630);
  transition: scale 140ms;
}
.disc > svg:first-child {
  position: absolute;
  inset: 0;
  rotate: -90deg;
}
circle {
  fill: none;
  stroke: #28457c;
  stroke-width: 5;
}
circle.had {
  stroke: #4fb2ff;
}
.icon {
  color: #86a3cf;
}
.some .icon,
.open .icon {
  color: var(--paper);
}
.full .disc {
  background: var(--chosen);
}
.full circle.had {
  stroke: #cfe8ff;
}
.open .disc {
  box-shadow: 0 0 1.75rem rgb(70 180 255 / 38%);
}
.node:hover .disc {
  scale: 1.05;
}
.node.on .disc,
.node:focus-visible .disc {
  outline: 0.1875rem solid var(--paper);
  outline-offset: 0.25rem;
}
em {
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: #24457f;
  color: #c9dbf7;
}
.disc em {
  position: absolute;
  right: -0.25rem;
  bottom: -0.125rem;
  width: 1.75rem;
  height: 1.75rem;
  box-shadow: 0 0 0 0.1875rem #081430;
}
.open em,
.full em {
  background: #2b86ff;
  color: #fff;
}
.full em {
  background: #fff;
  color: #1c6cf0;
}
em svg {
  stroke-width: 2.5;
}
.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem 1.125rem;
  padding-top: 0.75rem;
  color: var(--soft);
  font-size: 0.875rem;
}
.legend li {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.legend em {
  width: 1.375rem;
  height: 1.375rem;
}
aside {
  display: flex;
  flex-direction: column;
  gap: 1.125rem;
  align-self: flex-start;
  width: 21rem;
  padding: 1.5rem;
  border-radius: 1.5rem;
  background: linear-gradient(165deg, rgb(74 138 240 / 30%), rgb(20 46 98 / 42%) 60%);
}
.head {
  display: flex;
  align-items: center;
  gap: 1rem;
}
.head span {
  display: grid;
  place-items: center;
  width: 3.5rem;
  height: 3.5rem;
  border-radius: 50%;
  background: var(--chosen);
}
.head h2 {
  font-size: 1.5rem;
  line-height: 1.2;
}
.head small,
.change small,
.buy small {
  color: #bccff0;
  font-size: 0.875rem;
}
.change {
  display: grid;
  gap: 0.875rem;
}
.change b {
  display: block;
  font-size: 1.1875rem;
  font-weight: 620;
}
.then b {
  font-size: 1.625rem;
  line-height: 1.2;
  font-weight: 700;
  color: var(--sky);
}
.needs {
  display: grid;
  gap: 0.5rem;
}
.needs li {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  color: #d4a7b6;
  font-weight: 600;
}
.needs li.ok {
  color: var(--paper);
}
.needs li.ok svg {
  color: var(--sky);
}
.buy {
  display: grid;
  gap: 0.75rem;
}
.buy strong {
  font-size: 1.875rem;
  font-weight: 700;
  letter-spacing: -0.02em;
}
.buy .button {
  min-height: 3.25rem;
  border-radius: 1rem;
  font-size: 1.0625rem;
}
</style>
