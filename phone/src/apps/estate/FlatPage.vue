<script setup lang="ts">
// A flat of one's building: who has it, given and taken back.
import { computed, ref } from 'vue'
import { DoorOpen, UserRound } from 'lucide-vue-next'
import { flatHas } from '../../format'
import { state } from '../../store'
import Face from '../bank/Face.vue'
import { agency, give, mine } from './estate'
import Top from './Top.vue'

const props = defineProps<{ id: number; n: number }>()
const flat = computed(() => mine(props.id)?.flats?.find((f) => f.n === props.n))
const name = ref('')
async function to(who: string | null): Promise<void> {
  if (await give(props.id, props.n, who)) name.value = ''
}
</script>

<template>
  <Top :title="`Appart ${n}`" />
  <template v-if="flat">
    <div class="scroll">
      <div class="white line">
        <Face :icon="flat.who ? UserRound : DoorOpen" />
        <span class="grow"
          ><b>{{ flat.who ? `À ${flat.who}` : 'Libre' }}</b
          ><small>{{ flatHas(flat) }}</small></span
        >
      </div>
      <p class="soft">{{ flat.who ? 'Vous êtes les deux seuls à ouvrir cet appart.' : 'Donne-le à un joueur : lui et toi serez les seuls à l’ouvrir.' }}</p>
      <form v-if="!flat.who" class="white fields" @submit.prevent="to(name.trim())">
        <label>Nom du joueur<input v-model="name" maxlength="32" placeholder="Nom de son personnage" /></label>
      </form>
      <template v-if="!flat.who && state.contacts.length">
        <h2 class="light">Tes contacts</h2>
        <button v-for="c in state.contacts" :key="c.id" class="white line" @click="name = c.name">
          <Face :icon="UserRound" /><span class="grow"
            ><b>{{ c.name }}</b></span
          >
        </button>
      </template>
    </div>
    <div class="foot">
      <p v-if="agency.bad" class="wrong dark">{{ agency.bad }}</p>
      <template v-if="flat.who">
        <p>Repris, {{ flat.who }} ne pourra plus l’ouvrir. Ses affaires l’attendront dans son prochain logement.</p>
        <button class="black pale red" :disabled="agency.busy" @click="to(null)">Reprendre l’appart</button>
      </template>
      <button v-else class="black" :disabled="agency.busy || name.trim().length < 2" @click="to(name.trim())">{{ name.trim().length < 2 ? 'Donner l’appart' : `Donner à ${name.trim()}` }}</button>
    </div>
  </template>
</template>
