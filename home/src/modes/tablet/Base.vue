<script setup lang="ts">
// The base of the group: its picture, what is stored there, who guards it and who raided it.
import { House, Package, ShieldCheck, ShieldOff, Swords } from 'lucide-vue-next'
import { computed, ref, watch } from 'vue'
import { kilos } from '@/store'
import Guard from './Guard.vue'
import { crew, photo, saidAt, tablet, when } from './state'

const base = computed(() => crew.value?.base)
const src = ref('')
watch(
  base,
  (b) => {
    if (b?.photo) void photo(b.id, b.photo).then((s) => base.value?.id === b.id && (src.value = s), () => {})
    else src.value = ''
  },
  { immediate: true },
)
const t = computed(() => tablet.value!)
const part = computed(() => Math.min(t.value.used / Math.max(t.value.room, 1), 1))
const until = computed(() => (t.value.shield > 0 ? when(saidAt.value / 1_000 + t.value.shield) : ''))
const tier = computed(() => crew.value?.tiers[t.value.tier - 1]?.name)
const took = (all: [string, number][]): string => all.map(([name, n]) => `${n.toLocaleString('fr-FR')} × ${name}`).join(', ')
</script>

<template>
  <div class="base">
    <div class="left">
      <div class="photo"><img v-if="src" :src="src" alt="" /><House v-else size="4rem" />
        <p><b>{{ base?.name }}</b><small>Base {{ tier }}</small></p>
      </div>
      <div class="card">
        <p class="line"><Package size="1.5rem" /><span>Stockage</span><b>{{ kilos(Math.floor(t.used / 1_000)) }} / {{ kilos(t.room / 1_000) }}</b></p>
        <i class="gauge"><i :style="{ width: `${part * 100}%` }" /></i>
      </div>
    </div>
    <div class="right">
      <div class="two">
        <div class="card">
          <p class="line"><Guard size="1.5rem" /><span>Gardes</span></p>
          <strong>{{ t.guards }}</strong>
          <small>{{ t.arms }}</small>
        </div>
        <div class="card">
          <p class="line"><component :is="t.shield ? ShieldCheck : ShieldOff" size="1.5rem" /><span>Protection</span></p>
          <strong>{{ t.shield ? 'Active' : 'Aucune' }}</strong>
          <small>{{ t.shield ? `Aucun raid avant le ${until}` : 'Elle dure 24 h après un pillage' }}</small>
        </div>
      </div>
      <div class="card raids">
        <p class="line"><Swords size="1.5rem" /><span>Derniers raids</span></p>
        <p v-if="!t.raids.length" class="soft none">Personne n’a encore attaqué cette base. Un raid réussi emporte 5 % du butin stocké.</p>
        <ul v-else>
          <li v-for="r in t.raids" :key="`${r.at} ${r.by}`" :class="{ lost: r.took.length }">
            <div><b>{{ r.by }}</b><small>{{ when(r.at) }}</small></div>
            <p>{{ r.took.length ? `A emporté ${took(r.took)}` : 'Reparti sans rien' }}</p>
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>

<style scoped>
.base {
  flex: 1;
  display: grid;
  grid-template-columns: 1.1fr 1fr;
  gap: 1.5rem;
  min-height: 0;
}
.left,
.right {
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
  min-height: 0;
}
.photo {
  position: relative;
  flex: 1;
  display: grid;
  place-items: center;
  min-height: 0;
  border-radius: 1.5rem;
  overflow: hidden;
  background: linear-gradient(150deg, #1d4f9e, #0a1834);
  color: #7fa6e0;
}
.photo img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.photo p {
  position: absolute;
  inset: auto 0 0;
  padding: 4rem 1.5rem 1.25rem;
  background: linear-gradient(transparent, rgb(2 6 16 / 88%));
  color: var(--paper);
}
.photo b {
  display: block;
  font-size: 1.75rem;
  font-weight: 700;
  letter-spacing: -0.02em;
}
small {
  color: #bccff0;
  font-size: 0.9375rem;
}
.card {
  padding: 1.25rem 1.5rem;
  border-radius: 1.5rem;
  background: linear-gradient(165deg, rgb(74 138 240 / 26%), rgb(20 46 98 / 38%) 60%);
}
.line {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  font-weight: 620;
}
.line svg {
  color: var(--sky);
}
.line b {
  margin-left: auto;
  font-size: 1.125rem;
}
.gauge {
  display: block;
  height: 0.625rem;
  margin-top: 0.875rem;
  border-radius: 1rem;
  background: rgb(124 180 255 / 20%);
  overflow: hidden;
}
.gauge i {
  display: block;
  height: 100%;
  border-radius: 1rem;
  background: var(--chosen);
}
.two {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 1.5rem;
}
.card strong {
  display: block;
  margin: 0.5rem 0 0.125rem;
  font-size: 2rem;
  line-height: 1.2;
  font-weight: 700;
}
.raids {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.none {
  margin-top: 0.75rem;
}
ul {
  flex: 1;
  margin: 0.5rem -0.5rem 0 0;
  padding-right: 0.5rem;
  overflow-y: auto;
}
li {
  padding: 0.75rem 0;
}
li + li {
  border-top: 0.0625rem solid rgb(124 180 255 / 16%);
}
li div {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
}
li p {
  margin-top: 0.125rem;
  color: var(--sky);
}
li.lost p {
  color: #ffb1b1;
}
</style>
