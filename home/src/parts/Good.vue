<script setup lang="ts">
// The picture of a thing one owns: weapons in outline by their kind, a line drawing for the rest.
import { Banknote, BriefcaseMedical, CreditCard, FileText, FlaskConical, Gem, KeyRound, Leaf, Package, PawPrint, Pill, Utensils, Watch, Wrench, type LucideIcon } from 'lucide-vue-next'

defineProps<{ kind: string }>()

const ICONS: Record<string, LucideIcon> = {
  food: Utensils, care: BriefcaseMedical, drug: Pill, tool: Wrench, gem: Gem, paper: FileText, card: CreditCard, hunt: PawPrint, story: KeyRound,
  cash: Banknote, watch: Watch, weed: Leaf, powder: FlaskConical,
}
const PISTOL = 'M17 9h31v2.500h1v4H32l-1.500 6h-6L22 27h-8.500l3-12L15 11z'
/** On 64 by 32. */
const ARMS: Record<string, string> = {
  ammo: 'M17 28V15q0-7 4-11q4 4 4 11v13zM28 28V15q0-7 4-11q4 4 4 11v13zM39 28V15q0-7 4-11q4 4 4 11v13z',
  pistol: PISTOL,
  gun: PISTOL,
  revolver: 'M15 10l4-3h7l1-1h9l1 2h17v4H37v3q-3 3-9 1l-2 4h-3l-3 7h-8q0-9 3-14z',
  smg: 'M4 9h11v2h4V8h24v3h13v3H43v2h-3v11h-6V16h-5l-3 8h-6l2-8h-7v3H4z',
  rifle: 'M2 11l12-1l5-2h7V6h9v2h11v2h16v2H46v3H36l2 9h-6l-2-9h-4l-3 7h-5l2-7l-6 1l-12 4z',
  sniper: 'M1 14l14-3l4-1h4V8h-2V5h18v3h-2v2h9v1h17v2H46v2H30l-3 6h-5l1-5l-6 1L1 21z',
  shotgun: 'M1 14l15-4l3-1h43v2.500H50V15H33v-1.500h-7L22 17l-7 1L1 23z',
  heavy: 'M3 10h38l3-3h5v14h-5l-3-3H30l-2 8h-5l1-8h-6l-2 6h-5l1-6H3z',
  thrown: 'M27 9V5h9l6 4v9h-2.500V11L36 9q6 3 6 9.500Q42 28 32 28t-10-9.500Q22 12 27 9z',
  gold: 'M22 6h20l4 8H18zM12 17h18l4 9H8zM34 17h18l4 9H38z',
  blade: 'M4 19l16-2v-3h3v3l37-6q-6 9-17 10H23v2.500h-3V22L5 24q-3-2-1-5z',
  blunt: 'M4 24q-2-2 0-4l24-8q12-5 28-6q5 2 3 7q-14 6-27 7L7 26z',
}
</script>

<template>
  <svg v-if="ARMS[kind]" class="arm" viewBox="0 0 64 32" fill="currentColor"><path :d="ARMS[kind]" /></svg>
  <component :is="ICONS[kind] ?? Package" v-else size="2.25rem" />
</template>

<style scoped>
.arm {
  width: 4.75rem;
  height: 2.375rem;
}
</style>
