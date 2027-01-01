// The activities, as the page tells them. Their rules are crates/seventh-house/src/heist.rs's.
import type { Component } from 'vue'
import { Briefcase, Flag, HandCoins, Skull, Swords, Trophy, Vault } from 'lucide-vue-next'
import type { Kind } from '../../store'

export type Activity = {
  is: Kind
  name: string
  icon: Component
  about: string
  /** Who plays, and how often one comes back. */
  how: string
  /** Each plays for themselves. */
  alone: boolean
  /** In seconds; without: the map says. */
  lasts?: number
  /** Nobody comes in once it goes on. */
  shut?: boolean
}

const THRICE = 'Tu peux revenir 3 fois.'
const ALWAYS = 'Tu reviens à chaque fois.'

/** Those played on what administrators draw: maps, and tracks for the races. */
export const KINDS: Activity[] = [
  { is: 'heist', name: 'Braquage', icon: Vault, about: "Vole l'argent, ou défends-le.", how: `2 équipes. ${THRICE}`, alone: false },
  { is: 'battle', name: 'Affrontement', icon: Swords, about: 'Élimine les autres équipes.', how: `De 2 à 4 équipes. ${THRICE}`, alone: false, lasts: 600, shut: true },
  { is: 'hold', name: 'Contrôle', icon: Flag, about: 'Prends des lieux et garde-les.', how: `De 2 à 4 équipes. ${ALWAYS}`, alone: false, lasts: 300 },
  { is: 'haul', name: 'Course au butin', icon: HandCoins, about: "Ramène l'argent à ton départ, vole celui des autres.", how: `De 2 à 4 équipes. ${ALWAYS}`, alone: false, lasts: 300 },
  { is: 'last', name: 'Dernier debout', icon: Skull, about: 'Chacun pour soi, le dernier en vie gagne.', how: `De 2 à 12 joueurs. ${THRICE}`, alone: true, lasts: 600, shut: true },
  { is: 'crown', name: 'Le magot', icon: Briefcase, about: 'Chacun pour soi, garde le sac le plus longtemps.', how: `De 2 à 12 joueurs. ${ALWAYS}`, alone: true, lasts: 300 },
  { is: 'race', name: 'Course', icon: Trophy, about: 'Le premier arrivé gagne.', how: 'De 1 à 12 pilotes, avec ton véhicule, un loué ou un prêté.', alone: true, shut: true },
]

export const kindOf = (kind: Kind): Activity => KINDS.find((k) => k.is === kind) ?? KINDS[0]
