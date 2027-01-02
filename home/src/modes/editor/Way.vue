<script setup lang="ts">
// A storey or a mezzanine more: by what one goes up to it. The editor makes both at once.
import { X } from 'lucide-vue-next'
import { ref, watch } from 'vue'
import type { View } from '@/messages'
import { act } from '@/store'
import { raise } from './brush'

const props = defineProps<{ view: View }>()
const TITLE = { storey: 'Nouvel étage', mezzanine: 'Mezzanine' }
/** What was asked and did not fit. */
const no = ref<{ ladder: boolean; why: string } | null>(null)
const asked = ref<boolean | null>(null)
function make(ladder: boolean): void {
  // Refused the same way twice, nothing of the view changes.
  if (no.value?.ladder !== ladder) no.value = null
  asked.value = ladder
  act({ do: 'up', ladder, mezzanine: raise.what === 'mezzanine' })
}
watch(
  () => [props.view.storeys, props.view.refused] as const,
  ([now, why], [was]) => {
    if (now !== was) raise.what = null
    else if (why && asked.value !== null) no.value = { ladder: asked.value, why }
  },
)
const steps = 'v-7h9'.repeat(7)
const rungs = Array.from({ length: 7 }, (_, i) => `M${68 - i * 1.1} ${80 - i * 8}h15`).join('')
</script>

<template>
  <section v-if="raise.what" class="ways" data-own>
    <header>
      <h2>{{ TITLE[raise.what] }}</h2>
      <button title="Fermer" @click="raise.what = null"><X size="1.25rem" /></button>
    </header>
    <p v-if="no" class="bad">{{ no.why }}</p>
    <p v-else class="soft">Comment veux-tu y monter ?</p>
    <div class="tiles">
      <button :class="{ out: no && !no.ladder }" @click="make(false)">
        <svg viewBox="0 0 100 100" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round">
          <path d="M8 88h84M70 39h22M70 39V24h22M81 24v15" class="floor" />
          <path :d="`M10 88${steps}`" class="way" />
        </svg>
        <span>Escalier</span>
      </button>
      <button :class="{ out: no?.ladder, next: no && !no.ladder }" @click="make(true)">
        <svg viewBox="0 0 100 100" fill="none" stroke="currentColor" stroke-linejoin="round" stroke-linecap="round">
          <path d="M8 88h84M8 32h44M8 32V17h44M30 17v15" class="floor" />
          <path :d="`M66 88 54 12M84 88 72 12${rungs}`" class="way" />
        </svg>
        <span>Échelle</span>
      </button>
    </div>
  </section>
</template>

<style scoped>
.ways {
  position: absolute;
  top: 0;
  right: calc(100% + 0.75rem);
  width: 22rem;
  padding: 1.25rem;
  border-radius: 1.25rem;
  background: var(--panel);
}
header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
header button {
  display: grid;
  place-items: center;
  width: 2.25rem;
  height: 2.25rem;
  border-radius: 50%;
  color: var(--soft);
}
header button:hover {
  background: var(--press);
  color: var(--paper);
}
p {
  margin: 0.25rem 0 1rem;
  line-height: 1.35;
}
.bad {
  color: var(--bad);
  font-weight: 600;
}
.bad::first-letter {
  text-transform: uppercase;
}
.tiles {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0.75rem;
}
.tiles button {
  display: grid;
  justify-items: center;
  gap: 0.25rem;
  padding: 1rem 0.5rem 0.875rem;
  border-radius: 1.25rem;
  background: var(--press);
  font-weight: 650;
}
.tiles button:not(.out):hover,
.tiles .next {
  background: var(--chosen);
}
.out {
  opacity: 0.45;
}
.tiles svg {
  width: 7rem;
  height: 7rem;
  stroke-width: 3;
}
.floor {
  opacity: 0.55;
}
.way {
  stroke: var(--sky);
  stroke-width: 4;
}
.tiles button:not(.out):hover .way,
.next .way {
  stroke: var(--paper);
}
</style>
