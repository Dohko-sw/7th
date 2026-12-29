<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Minus, Pencil, Plus, Trash2 } from 'lucide-vue-next'
import { ask } from '../../host'
import { dollars } from '../../format'
import { state } from '../../store'
import { back, open, pocketIcon, pockets, withPocket } from './bank'
import Face from './Face.vue'
import Top from './Top.vue'

const props = defineProps<{ id: number }>()
const p = computed(() => pockets.value.find((x) => x.id === props.id))
const sure = ref(false)
const bad = ref('')
const part = computed(() => (p.value?.goal ? Math.min(100, Math.floor((p.value.money / p.value.goal) * 100)) : 0))
watch(p, (now) => now || back())

async function close(): Promise<void> {
  if (!sure.value) {
    sure.value = true
    return
  }
  sure.value = false
  bad.value = ''
  try {
    state.bank = await ask('bank.pocket.close', { id: props.id })
  } catch (e) {
    bad.value = (e as Error).message
  }
}
</script>

<template>
  <div v-if="p" class="scroll">
    <Top :title="p.name" />
    <div class="total"><Face :icon="pocketIcon(p)" /><strong>{{ dollars(p.money) }}</strong><span>de côté</span></div>
    <div v-if="p.goal" class="glass goal">
      <span
        ><b>{{ part >= 100 ? 'Objectif atteint' : `${part} % de l'objectif` }}</b
        ><small>{{ dollars(p.goal) }}</small></span
      >
      <i class="gauge"><i :style="{ width: `${part}%` }" /></i>
    </div>
    <nav class="four">
      <button @click="withPocket(p, false)"><Plus />Déposer</button>
      <button :disabled="!p.money" @click="withPocket(p, true)"><Minus />Retirer</button>
      <button @click="open({ kind: 'edit', id: p.id, name: p.name, icon: p.icon, goal: p.goal })"><Pencil />Modifier</button>
      <button :class="{ sure }" @click="close"><Trash2 />{{ sure ? 'Sûr ?' : 'Fermer' }}</button>
    </nav>
    <p v-if="sure" class="empty">{{ p.money ? `Les ${dollars(p.money)} reviendront sur ton compte.` : 'La cagnotte est vide.' }} Appuie encore pour la fermer.</p>
    <p v-if="bad" class="wrong dark">{{ bad }}</p>
  </div>
</template>
