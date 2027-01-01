<script setup lang="ts">
// The tablet of a group that has a base: what it can make better, its base, its members and its
// account.
import { House, Landmark, Network, Users, X } from 'lucide-vue-next'
import { computed, onMounted, watch } from 'vue'
import logo from '@/assets/logo-7th.png'
import { say } from '@/host'
import type { Party } from '@/messages'
import { attempt, kilos, money as dollars, stirs } from '@/store'
import Account from './tablet/Account.vue'
import Base from './tablet/Base.vue'
import Members from './tablet/Members.vue'
import Tree from './tablet/Tree.vue'
import { crew, load, money, section, tablet, type Section } from './tablet/state'

const props = defineProps<{ party: Party }>()
const PARTS: { is: Section; icon: typeof House; label: string; about: string }[] = [
  { is: 'tree', icon: Network, label: 'Compétences', about: 'Chaque amélioration sert à tout le groupe et reste si vous changez de base.' },
  { is: 'base', icon: House, label: 'Base', about: 'Ce qu’elle protège, et qui l’a attaquée.' },
  { is: 'group', icon: Users, label: 'Groupe', about: 'Invite des joueurs et donne à chacun son rôle.' },
  { is: 'account', icon: Landmark, label: 'Compte', about: 'L’argent commun paie les améliorations.' },
]
const part = computed(() => PARTS.find((p) => p.is === section.value)!)
const tier = computed(() => crew.value?.tiers[crew.value.tier - 1])
const next = computed(() => crew.value?.tiers[crew.value.tier])
const share = computed(() => (crew.value && tier.value && next.value ? (crew.value.fame - tier.value.from) / (next.value.from - tier.value.from) : 1))
const under = (is: Section): string =>
  ({
    tree: `${tablet.value?.tree.reduce((n, p) => n + p.level, 0) ?? 0} sur ${tablet.value?.tree.reduce((n, p) => n + p.steps.length, 0) ?? 0}`,
    base: tablet.value ? kilos(Math.floor(tablet.value.used / 1_000)) : '',
    group: `${props.party.group?.members.length ?? 0} sur ${props.party.most}`,
    account: money.value === null ? '' : dollars(money.value),
  })[is]
let soon: ReturnType<typeof setTimeout> | undefined
/** What changes comes several at once: one question answers them all. */
watch(stirs, () => {
  clearTimeout(soon)
  soon = setTimeout(() => void load().catch(() => {}), 300)
})
onMounted(() => void attempt(load))
</script>

<template>
  <section class="tablet" data-own>
    <div class="screen">
      <nav>
        <div class="who">
          <img :src="logo" alt="" />
          <h2 class="one-line">{{ party.group?.name }}</h2>
        </div>
        <div v-if="crew && tier" class="fame">
          <p><span>Réputation</span><b>{{ tier.name }}</b></p>
          <i class="gauge"><i :style="{ width: `${Math.max(share * 100, 2)}%` }" /></i>
          <small>{{ next ? `${crew.fame.toLocaleString('fr-FR')} sur ${next.from.toLocaleString('fr-FR')}` : 'Dernier palier' }}</small>
        </div>
        <button v-for="p in PARTS" :key="p.is" class="part" :class="{ on: p.is === section }" @click="section = p.is">
          <component :is="p.icon" size="1.5rem" /><span>{{ p.label }}<small>{{ under(p.is) }}</small></span>
        </button>
        <button class="part shut" @click="say('ui.close', {})"><X size="1.5rem" /><span>Fermer</span></button>
      </nav>
      <main>
        <header>
          <h1>{{ part.label }}</h1>
          <p class="soft">{{ part.about }}</p>
        </header>
        <template v-if="crew && tablet">
          <Tree v-if="section === 'tree'" />
          <Base v-else-if="section === 'base'" />
          <Members v-else-if="section === 'group'" :party="party" />
          <Account v-else :party="party" />
        </template>
      </main>
    </div>
  </section>
</template>

<style scoped>
.tablet {
  position: absolute;
  top: 50%;
  left: 50%;
  translate: -50% -50%;
  width: min(94rem, 100vw - 3rem);
  height: min(56rem, 100vh - 3rem);
  padding: 0.875rem;
  border-radius: 2.5rem;
  background: linear-gradient(140deg, #2a3344, #0a0d14 22%, #05070b 78%, #20283a);
}
.screen {
  display: flex;
  height: 100%;
  border-radius: 1.75rem;
  overflow: hidden;
  background:
    radial-gradient(52rem 34rem at 92% -12%, rgb(43 134 255 / 42%), transparent 70%),
    radial-gradient(40rem 30rem at 8% 110%, rgb(28 108 240 / 26%), transparent 70%),
    linear-gradient(160deg, #0b1f49, #050914 58%);
}
nav {
  display: flex;
  flex-direction: column;
  gap: 0.375rem;
  width: 17rem;
  padding: 1.75rem 1.125rem 1.25rem;
  background: linear-gradient(180deg, rgb(0 0 0 / 34%), rgb(0 0 0 / 12%));
}
.who {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0 0.625rem;
}
.who img {
  width: 2.5rem;
  height: 2.5rem;
}
.who h2 {
  font-size: 1.25rem;
}
.fame {
  padding: 0.75rem 0.625rem 1.25rem;
}
.fame p {
  display: flex;
  justify-content: space-between;
  margin-bottom: 0.5rem;
  color: var(--soft);
  font-size: 0.9375rem;
}
.fame b {
  color: var(--paper);
  font-weight: 650;
}
.fame small,
.part small {
  display: block;
  color: var(--soft);
  font-size: 0.8125rem;
  font-weight: 500;
}
.gauge {
  display: block;
  height: 0.375rem;
  margin-bottom: 0.375rem;
  border-radius: 1rem;
  background: rgb(124 180 255 / 18%);
  overflow: hidden;
}
.gauge i {
  display: block;
  height: 100%;
  border-radius: 1rem;
  background: var(--chosen);
}
.part {
  display: flex;
  align-items: center;
  gap: 0.875rem;
  min-height: 3.75rem;
  padding: 0 0.875rem;
  border-radius: 1rem;
  font-weight: 620;
  text-align: left;
  color: var(--soft);
}
.part:hover {
  background: var(--press);
  color: var(--paper);
}
.part.on {
  background: var(--chosen);
  color: var(--paper);
}
.part.on small {
  color: rgb(248 251 255 / 82%);
}
.shut {
  margin-top: auto;
}
main {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  padding: 1.875rem 2rem 1.75rem;
}
header {
  margin-bottom: 1.25rem;
}
header h1 {
  font-size: 2rem;
}
header p {
  margin-top: 0.25rem;
}
</style>
