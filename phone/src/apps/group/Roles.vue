<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { SkyList, SkyListItem, SkyToggle } from '@/ui'
import { state, type Right } from '../../store'
import { RIGHTS, TASKS } from './words'

const props = defineProps<{ role: number | null; busy: boolean }>()
const emit = defineEmits<{ open: [role: number]; save: [role: { role: number; name: string; rights: Right[] }] }>()

const one = computed(() => state.crew?.roles.find((r) => r.role === props.role))
/** The chief can do all, whoever looks. */
const mine = computed(() => state.crew?.role === 1 && props.role !== 1)
const name = ref('')
const rights = ref<Right[]>([])
watch(
  one,
  (r) => {
    name.value = r?.name ?? ''
    rights.value = [...(r?.rights ?? [])]
  },
  { immediate: true },
)
const changed = computed(
  () => !!one.value && (name.value.trim() !== one.value.name || [...rights.value].sort().join() !== [...one.value.rights].sort().join()),
)
const set = (key: Right, on: boolean): void => {
  rights.value = on ? [...rights.value, key] : rights.value.filter((r) => r !== key)
}
const held = (role: number): number => state.crew?.members.filter((m) => m.role === role).length ?? 0
</script>

<template>
  <template v-if="!one">
    <p class="note">Du plus haut au plus bas. Chacun agit seulement sur les rangs sous le sien.</p>
    <SkyList inset strong>
      <SkyListItem v-for="r in state.crew?.roles" :key="r.role" link link-component="button" :title="r.name" :subtitle="TASKS[r.role - 1]" @click="emit('open', r.role)">
        <template #media><span class="avatar">{{ r.role }}</span></template>
        <template #after><small v-if="held(r.role)">{{ held(r.role) }}</small></template>
      </SkyListItem>
    </SkyList>
  </template>
  <template v-else>
    <p class="note">{{ TASKS[one.role - 1] }}.{{ mine ? '' : one.role === 1 ? ' Il a tous les droits.' : ' Seul le chef peut changer ces droits.' }}</p>
    <div v-if="mine" class="form">
      <label>Nom du rôle<input v-model="name" maxlength="32" /></label>
    </div>
    <template v-for="g in RIGHTS" :key="g.group">
      <p class="heading">{{ g.group }}</p>
      <SkyList inset strong>
        <SkyListItem v-for="r in g.rights" :key="r.key" :title="r.title" :subtitle="r.about">
          <template #after>
            <SkyToggle :aria-label="r.title" :model-value="rights.includes(r.key)" :disabled="!mine || busy" @update:model-value="(on: boolean) => set(r.key, on)" />
          </template>
        </SkyListItem>
      </SkyList>
    </template>
    <div v-if="mine" class="form stay">
      <button class="go" :disabled="busy || !changed || name.trim().length < 2" @click="emit('save', { role: one.role, name: name.trim(), rights })">Enregistrer</button>
    </div>
  </template>
</template>
