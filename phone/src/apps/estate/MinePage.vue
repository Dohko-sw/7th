<script setup lang="ts">
import { computed, ref } from 'vue'
import { CalendarClock, ChevronRight, DoorOpen, KeyRound, LayoutPanelLeft, Warehouse } from 'lucide-vue-next'
import { dollars, flatHas } from '../../format'
import Face from '../bank/Face.vue'
import Way from '../cars/Way.vue'
import Photo from '../group/Photo.vue'
import { agency, counted, front, lasts, leave, mine, open, otherBays } from './estate'
import Has from './Has.vue'
import Top from './Top.vue'

const props = defineProps<{ id: number }>()
const it = computed(() => mine(props.id))
const how = computed(() => {
  const m = it.value
  if (!m) return null
  if (m.flat) return { icon: KeyRound, name: 'Ton appart', under: `Donné par ${m.of}` }
  if (m.of) return { icon: KeyRound, name: 'Tu as un double des clés', under: `Il est à ${m.of}` }
  if (m.left !== null) return { icon: CalendarClock, name: `Encore ${lasts(m.left)}`, under: `${dollars(m.rent)} par jour` }
  return { icon: KeyRound, name: 'Il est à toi', under: m.world ? 'Ta clé ouvre et ferme ses portes' : 'Donne un double des clés à sa porte' }
})
const others = computed(() => (it.value ? otherBays(it.value) : []))
const sure = ref(false)
function start(): void {
  agency.bad = ''
  sure.value = true
}
async function go(): Promise<void> {
  if (it.value) await leave(it.value)
  sure.value = false
}
</script>

<template>
  <Top :title="it?.name ?? ''" />
  <template v-if="it && how">
    <div class="scroll">
      <Photo v-bind="front(it)" route="est.photo" />
      <div class="white line">
        <Face :icon="how.icon" />
        <span class="grow"
          ><b>{{ how.name }}</b
          ><small>{{ how.under }}</small></span
        >
      </div>
      <Has :home="it" />
      <div v-if="it.block && it.inside" class="white line">
        <Face :icon="LayoutPanelLeft" />
        <span class="grow"
          ><b>{{ it.inside }}</b
          ><small>Ton intérieur</small></span
        >
      </div>
      <div v-if="it.block && it.bay" class="white line garage">
        <Face :icon="Warehouse" />
        <span class="grow"
          ><b>{{ it.bay.name }}</b
          ><small>{{ it.bay.cars ? counted(it.bay.cars, 'véhicule') : 'Vide' }}, {{ counted(it.bay.places, 'place') }}</small></span
        >
        <button v-if="others.length" class="see" @click="open({ kind: 'bay', id })" aria-label="Changer de garage">Changer</button>
      </div>
      <button v-else-if="it.block && others.length" class="white line garage" @click="open({ kind: 'bay', id })">
        <Face :icon="Warehouse" />
        <span class="grow"><b>Ajouter un garage</b><small>Pour y ranger tes véhicules</small></span>
        <ChevronRight class="next" />
      </button>
      <template v-if="it.flats?.length">
        <h2 class="light">Ses apparts</h2>
        <button v-for="f in it.flats" :key="f.n" class="white line" @click="open({ kind: 'flat', id, flat: f.n })">
          <Face :icon="DoorOpen" />
          <span class="grow"
            ><b>Appart {{ f.n }}</b
            ><small>{{ f.who ? `À ${f.who}` : `Libre · ${flatHas(f)}` }}</small></span
          >
          <ChevronRight class="next" />
        </button>
      </template>
    </div>
    <div class="foot">
      <p v-if="agency.bad" class="wrong dark">{{ agency.bad }}</p>
      <template v-if="sure">
        <p>{{ it.left === null ? `Tu récupères ${dollars(it.back)} sur ton compte.` : 'Le reste de ta location n’est pas remboursé.' }} Tes véhicules et tes affaires sont gardés.</p>
        <div>
          <button class="black pale" :disabled="agency.busy" @click="sure = false">Garder</button>
          <button class="black sure" :disabled="agency.busy" @click="go">{{ it.left === null ? 'Vendre' : 'Rendre' }}</button>
        </div>
      </template>
      <template v-else>
        <div>
          <Way :at="it.at" class="black" :class="{ pale: it.left !== null && it.rent }" />
          <button v-if="it.left !== null && it.rent" class="black" @click="open({ kind: 'pay', id, way: 'rent' })">Prolonger</button>
        </div>
        <button v-if="!it.of" class="black pale red" @click="start">{{ it.left === null ? 'Vendre' : 'Rendre le logement' }}</button>
      </template>
    </div>
  </template>
</template>
