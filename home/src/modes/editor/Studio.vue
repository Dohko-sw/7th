<script setup lang="ts">
// The photos of the furniture: offered once, and how far they are while the game takes them.
import { Camera, X } from 'lucide-vue-next'
import { computed, onUnmounted, ref, watch } from 'vue'
import { say } from '@/host'
import { offered, studio } from '@/store'

const COUNT = new Intl.NumberFormat('fr-FR')
const now = ref(performance.now())
const from = ref<{ at: number; done: number } | null>(null)
const stopping = ref(false)
const clock = setInterval(() => (now.value = performance.now()), 1_000)
onUnmounted(() => clearInterval(clock))
watch(
  () => studio.value.on,
  (on) => {
    from.value = null
    stopping.value = false
    if (on) offered.learn()
  },
  { immediate: true },
)
// Counted from the first photos: what comes before is longer than the rest.
watch(
  () => studio.value.done,
  (done) => {
    if (studio.value.on && !from.value) from.value = { at: performance.now(), done }
  },
)
const rest = computed(() => {
  const { done, of } = studio.value
  if (stopping.value || done >= of) return 'Ton intérieur revient…'
  const took = from.value ? now.value - from.value.at : 0
  const made = from.value ? done - from.value.done : 0
  if (took < 6_000 || made < 20) return 'Quelques minutes'
  const s = ((of - done) * took) / made / 1_000
  if (s < 50) return "Moins d'une minute"
  const minutes = Math.round(s / 60) || 1
  return `Encore ${minutes} minute${minutes > 1 ? 's' : ''} environ`
})
const part = computed(() => (studio.value.of ? studio.value.done / studio.value.of : 0))
function stop(): void {
  stopping.value = true
  say('studio', { on: false })
}
</script>

<template>
  <!-- Nothing of the editor is under the pointer meanwhile. -->
  <div v-if="studio.on" class="veil" data-own>
    <section class="run">
      <div class="line">
        <div>
          <h2>Photos des meubles</h2>
          <p class="soft">{{ rest }}</p>
        </div>
        <output>{{ COUNT.format(studio.done) }}<small class="soft"> sur {{ COUNT.format(studio.of) }}</small></output>
        <button class="button" :disabled="stopping" @click="stop"><X size="1.25rem" />Arrêter</button>
      </div>
      <div class="bar" role="progressbar" :aria-valuenow="studio.done" :aria-valuemax="studio.of"><i :style="{ width: `${part * 100}%` }" /></div>
    </section>
  </div>
  <section v-else class="offer" data-own>
    <span class="eye"><Camera size="2rem" /></span>
    <div>
      <h2>Photographier les meubles</h2>
      <p class="soft">
        Le jeu prend une photo de chaque meuble, pour que tu le voies avant de le poser. Environ 5 minutes, une seule fois : les autres
        administrateurs les reçoivent. Tu peux arrêter quand tu veux, ce qui est fait reste.
      </p>
      <div class="ways">
        <button class="button main" @click="say('studio', { on: true })">Photographier</button>
        <button class="button" @click="offered.learn()">Plus tard</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.veil {
  position: absolute;
  inset: 0;
  z-index: 7;
}
.run {
  position: absolute;
  left: 50%;
  bottom: 3rem;
  translate: -50% 0;
  width: 46rem;
  padding: 1.5rem;
  border-radius: 1.25rem;
  background: var(--panel);
}
.line {
  display: flex;
  align-items: center;
  gap: 1.5rem;
}
.line > div {
  flex: 1;
}
output {
  font-size: 1.75rem;
  font-weight: 700;
  letter-spacing: -0.02em;
}
small {
  font-size: 1rem;
  font-weight: 500;
  letter-spacing: 0;
}
.bar {
  overflow: hidden;
  height: 0.5rem;
  margin-top: 1.25rem;
  border-radius: 1rem;
  background: rgb(124 180 255 / 18%);
}
.bar i {
  display: block;
  height: 100%;
  border-radius: 1rem;
  background: linear-gradient(90deg, #2b86ff, #7cc4ff);
  transition: width 400ms ease-out;
}
.offer {
  position: absolute;
  left: 50%;
  bottom: calc(var(--shelf) + 6.75rem);
  translate: -50% 0;
  display: flex;
  gap: 1.25rem;
  width: 38rem;
  padding: 1.5rem;
  border-radius: 1.25rem;
  background: var(--panel);
}
.offer p {
  margin: 0.25rem 0 1.25rem;
}
.eye {
  flex: none;
  display: grid;
  place-items: center;
  width: 4rem;
  height: 4rem;
  border-radius: 1rem;
  background: var(--chosen);
}
.ways {
  display: flex;
  gap: 0.625rem;
}
</style>
