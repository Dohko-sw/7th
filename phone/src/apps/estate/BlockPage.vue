<script setup lang="ts">
// A building: one chooses an interior, then a garage or none, and pays both together.
import { computed, ref, watch } from 'vue'
import { UsersRound, Warehouse } from 'lucide-vue-next'
import { dollars } from '../../format'
import Way from '../cars/Way.vue'
import Photo from '../group/Photo.vue'
import Bays from './Bays.vue'
import { agency, block, cheapest, counted, open, owned, visit } from './estate'
import Has from './Has.vue'
import KindCard from './KindCard.vue'
import { looks, widest } from './looks'
import Top from './Top.vue'

const RATIO = 1.3
const props = defineProps<{ id: number }>()
const it = computed(() => block(props.id))
const full = computed(() => owned.value >= (agency.has?.most ?? 0))
watch(
  () => it.value?.kinds,
  (kinds) => kinds && looks(kinds),
  { immediate: true },
)
const wide = computed(() => widest(it.value?.kinds ?? [], RATIO))

const shell = ref(0)
const bay = ref(0)
/** What is chosen may be sold no more; the only one there is needs no choice. */
const kind = computed(() => it.value?.kinds.find((k) => k.shell === shell.value) ?? (it.value?.kinds.length === 1 ? it.value.kinds[0] : undefined))
const garage = computed(() => it.value?.bays.find((b) => b.bay === bay.value))
const sum = computed(() => (kind.value?.price ?? 0) + (garage.value?.price ?? 0))
const go = (): unknown => kind.value && open({ kind: 'pay', id: props.id, way: 'take', shell: kind.value.shell, bay: garage.value?.bay ?? 0 })
</script>

<template>
  <Top :title="it?.name ?? ''" />
  <template v-if="it">
    <div class="scroll">
      <Photo :id="it.id" :has="it.photo" route="est.photo" />
      <Has :home="it">
        <li v-if="it.bays.length"><Warehouse />Garage en option</li>
        <li v-if="it.homes"><UsersRound />{{ counted(it.homes, 'habitant') }}</li>
      </Has>
      <p v-if="it.about" class="about">{{ it.about }}</p>
      <div class="look"><Way :at="it.at" class="black pale" /></div>
      <template v-if="it.mine === null">
        <h2 class="step"><i v-if="it.bays.length">1</i>Ton intérieur</h2>
        <KindCard v-for="k in it.kinds" :key="k.shell" :kind="k" :on="k === kind" :wide="wide" :ratio="RATIO" @pick="shell = k.shell" @visit="visit(id, k.shell)" />
        <template v-if="it.bays.length">
          <h2 class="step"><i>2</i>Ton garage</h2>
          <Bays :bays="it.bays" :at="id" :now="garage?.bay ?? 0" none @pick="(b) => (bay = b)" />
        </template>
      </template>
    </div>
    <div class="foot">
      <p v-if="agency.bad" class="wrong dark">{{ agency.bad }}</p>
      <template v-if="it.mine !== null">
        <p>Tu as déjà ton appart dans cet immeuble.</p>
        <button class="black" @click="open({ kind: 'mine', id: it.mine })">Voir mon appart</button>
      </template>
      <template v-else>
        <p v-if="full && !agency.bad">Tu as déjà {{ agency.has?.most }} logements. Libère-en un d’abord.</p>
        <div class="due">
          <span
            ><small>{{ kind ? 'Total' : 'À partir de' }}</small
            ><strong>{{ dollars(kind ? sum : cheapest(it)) }}</strong></span
          >
          <button class="black" :disabled="full || !kind" @click="go">{{ kind || full ? 'Acheter' : 'Choisis un intérieur' }}</button>
        </div>
      </template>
    </div>
  </template>
</template>
