// What the bank's screens share: the account in view, the screens on top of it, what it can do.
import { computed, reactive, type Component } from 'vue'
import {
  ArrowDownLeft,
  ArrowUpRight,
  Banknote,
  Bike,
  CarFront,
  ChartLine,
  CloudRain,
  Cpu,
  CreditCard,
  Flame,
  Gem,
  Gift,
  House,
  Palmtree,
  PiggyBank,
  Plane,
  Scale,
  ShieldCheck,
  Ship,
  Sparkles,
  Star,
  Swords,
  Truck,
  Tv,
  UserRound,
  UsersRound,
} from 'lucide-vue-next'
import { ask } from '../../host'
import { called, digits, dollars } from '../../format'
import { loadBank, loadCrew, loadCrewBank, may, state, type CrewMove, type Fund, type Move, type Pocket } from '../../store'

/** The icons a pocket can have; the server keeps their names. */
export const POCKET_ICONS: Record<string, Component> = {
  cloud: CloudRain,
  car: CarFront,
  bike: Bike,
  house: House,
  gift: Gift,
  plane: Plane,
  ship: Ship,
  gem: Gem,
  star: Star,
  piggy: PiggyBank,
}
export const FUND_ICONS: Record<string, Component> = { shield: ShieldCheck, scale: Scale, flame: Flame, car: CarFront, plane: Plane, palm: Palmtree, tv: Tv, chip: Cpu }
export const pocketIcon = (p: { icon: string }): Component => POCKET_ICONS[p.icon] ?? PiggyBank
export const fundIcon = (f: { icon: string }): Component => FUND_ICONS[f.icon] ?? ChartLine

/** One end of an operation. */
export type Side = { icon: Component; name: string; under: string }
export type Step = { title: string; text: string; done: boolean }
/** Money from one place to another, once the amount is given. */
export type Op = {
  title: string
  /** The same on its receipt. */
  what: string
  from: Side
  to: Side
  /** The most there is to move, unless one may not know. */
  most: number | null
  go: string
  noted: boolean
  /** Chosen on a screen before, where one goes back to change it. */
  chosen?: boolean
  run: (amount: number, note: string, all: boolean) => Promise<void>
  done: (amount: number) => { title: string; text: string }[]
}
export type Receipt = { icon: Component; amount: number; sign: '' | '+' | '-'; what: string; state: string; steps: Step[] }
export type Layer =
  | { kind: 'who' }
  | { kind: 'where'; out: boolean }
  | { kind: 'amount'; op: Op }
  | { kind: 'receipt'; receipt: Receipt }
  | { kind: 'goals' }
  | { kind: 'edit'; id: number | null; name: string; icon: string; goal: number }
  | { kind: 'pocket'; id: number }
  | { kind: 'fund'; id: number }
export type Tab = 'home' | 'activity' | 'market' | 'savings'

export const bank = reactive({
  account: 'mine' as 'mine' | 'group',
  tab: 'home' as Tab,
  /** The last is on top. `n` stays a screen's when those under it go. */
  layers: [] as (Layer & { n: number })[],
  funds: null as Fund[] | null,
  bad: '',
})

export const crew = computed(() => (state.crew && state.group?.id === state.crew.id ? state.crew : null))
export const ours = computed(() => bank.account === 'group' && !!crew.value)
export const mine = computed(() => state.bank?.money ?? null)
/** Of the group, for who may see it. */
export const common = computed(() => state.crewBank?.money ?? crew.value?.money ?? null)
export const money = computed(() => (ours.value ? common.value : mine.value))
export const pockets = computed<Pocket[]>(() => state.bank?.pockets ?? [])
export const aside = computed(() => pockets.value.reduce((n, p) => n + p.money, 0))
export const invested = computed(() => state.bank?.invested ?? { worth: 0, paid: 0 })

export const percent = (now: number, was: number): string => {
  const p = was ? ((now - was) / was) * 100 : 0
  return `${p < -0.004 ? '-' : '+'}${Math.abs(p).toLocaleString('fr-FR', { minimumFractionDigits: 2, maximumFractionDigits: 2 })} %`
}
export const day = (f: Fund): string => percent(f.price, f.line[0] ?? f.price)
export const falls = (text: string): boolean => text.startsWith('-')

let opened = 0
export function open(l: Layer): void {
  // Enter must not press again what is now under it.
  ;(document.activeElement as HTMLElement | null)?.blur()
  bank.layers.push({ ...l, n: ++opened })
}
export const back = (): unknown => bank.layers.pop()
export function show(tab: Tab): void {
  // Pockets and funds are one's own.
  if (tab === 'market' || tab === 'savings') bank.account = 'mine'
  bank.tab = tab
}

export async function reload(): Promise<void> {
  await Promise.all([loadBank(), state.group ? loadCrew() : undefined])
  if (may('see')) await loadCrewBank()
}
export async function loadFunds(): Promise<void> {
  bank.funds = (await ask<{ funds: Fund[] }>('bank.funds')).funds
}

// ---- what is told of a move --------------------------------------------------------------------

export type Row = { key: string; icon: Component; title: string; under: string; note: string; amount: number; at: number }

/** A purchase is noted "shop, item". */
function told(m: Move): Row {
  const row = { key: m.kind + m.id, amount: m.amount, at: m.at, note: '' }
  const got = m.amount > 0
  switch (m.kind) {
    case 'deposit':
      return { ...row, icon: Banknote, title: 'Dépôt', under: 'Espèces déposées' }
    case 'withdraw':
      return { ...row, icon: Banknote, title: 'Retrait', under: 'Espèces retirées' }
    case 'group':
      return { ...row, icon: UsersRound, title: m.name || 'Groupe', under: got ? 'Du compte du groupe' : 'Vers le compte du groupe', note: m.note }
    case 'pocket':
      return { ...row, icon: PiggyBank, title: m.name || 'Cagnotte', under: got ? 'Repris de la cagnotte' : 'Mis de côté' }
    case 'fund':
      return { ...row, icon: ChartLine, title: m.name || 'Placement', under: got ? 'Vente' : 'Achat' }
    case 'card': {
      const [shop, ...item] = m.note.split(', ')
      return { ...row, icon: CreditCard, title: shop || 'Achat', under: item.join(', ') || 'Carte bancaire' }
    }
    case 'gift':
      return { ...row, icon: Banknote, title: 'Administration', under: 'Argent reçu' }
    case 'home':
      return { ...row, icon: House, title: m.note || 'Logement', under: 'Logement vendu' }
    case 'haul':
      return { ...row, icon: Truck, title: 'Yasmani', under: m.note }
    case 'heist':
      return { ...row, icon: Swords, title: m.note.includes(' : ') ? m.note.split(' : ')[0] : 'Braquage', under: m.note.includes('gagné') ? 'Partie gagnée' : 'Partie perdue' }
    default:
      return { ...row, icon: got ? ArrowDownLeft : ArrowUpRight, title: called(m), under: got ? 'Virement reçu' : 'Virement envoyé', note: m.note }
  }
}

function toldOurs(m: CrewMove): Row {
  const row = { key: `g${m.id}`, amount: m.amount, at: m.at, note: m.note }
  switch (m.kind) {
    case 'in':
      return { ...row, icon: ArrowDownLeft, title: m.who, under: 'Dépôt au groupe' }
    case 'out':
      return { ...row, icon: ArrowUpRight, title: m.who, under: 'Retrait vers son compte' }
    case 'got':
      return { ...row, icon: ArrowDownLeft, title: m.name, under: 'Virement reçu' }
    case 'haul':
      return { ...row, icon: Truck, title: m.name, under: `Livraison lancée par ${m.who}` }
    case 'sent':
      return { ...row, icon: ArrowUpRight, title: m.name, under: `Virement par ${m.who}` }
    case 'perk':
      return { ...row, icon: Sparkles, title: m.name, under: `Amélioration débloquée par ${m.who}` }
    default:
      return { ...row, icon: House, title: m.name, under: `${m.kind === 'base' ? 'Base achetée' : 'Base vendue'} par ${m.who}` }
  }
}
export const rows = computed<Row[] | null>(() => (ours.value ? (state.crewBank?.moves.map(toldOurs) ?? null) : (state.bank?.moves.map(told) ?? null)))

export function openRow(r: Row): void {
  const at = new Date(r.at * 1000).toLocaleString('fr-FR', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })
  const steps = [{ title: r.title, text: r.under, done: true }]
  if (r.note) steps.push({ title: 'Motif', text: r.note, done: true })
  steps.push({ title: 'Terminé', text: `Le ${at}`, done: true })
  open({ kind: 'receipt', receipt: { icon: r.icon, amount: Math.abs(r.amount), sign: r.amount > 0 ? '+' : '-', what: r.amount > 0 ? 'Argent reçu' : 'Argent dépensé', state: 'Terminé', steps } })
}

// ---- the operations ----------------------------------------------------------------------------

const account = (): Side => ({ icon: CreditCard, name: 'Mon compte', under: mine.value === null ? '' : `${dollars(mine.value)} disponibles` })
const group = (): Side => ({ icon: UsersRound, name: state.group?.name ?? 'Groupe', under: common.value === null ? 'Compte du groupe' : `${dollars(common.value)} disponibles` })
const pocket = (p: Pocket): Side => ({ icon: pocketIcon(p), name: p.name, under: `${dollars(p.money)} de côté` })
const left = (from: string): { title: string; text: string } => ({ title: 'Argent débité', text: `La somme a quitté ${from}.` })

export type Target = { name: string; under: string; data: { number?: string; group?: number } }

export function send(to: Target): void {
  const byGroup = ours.value
  open({
    kind: 'amount',
    op: {
      title: 'Envoyer',
      what: 'Virement',
      from: byGroup ? group() : account(),
      to: { icon: to.data.group ? UsersRound : UserRound, name: to.name, under: to.under },
      most: byGroup ? common.value : mine.value,
      go: 'Envoyer',
      noted: true,
      chosen: true,
      run: async (amount, note) => {
        const route = byGroup ? 'crew.send' : to.data.group ? 'bank.group' : 'bank.send'
        await ask(route, { ...to.data, amount, note })
      },
      done: () => [left(byGroup ? 'le compte du groupe' : 'ton compte'), { title: 'Argent reçu', text: `${to.name} l'a sur son compte.` }],
    },
  })
}

export function withGroup(out: boolean): void {
  open({
    kind: 'amount',
    op: {
      title: out ? 'Retirer' : 'Déposer',
      what: out ? 'Retrait' : 'Dépôt',
      from: out ? group() : account(),
      to: out ? account() : group(),
      most: out ? common.value : mine.value,
      go: out ? 'Retirer' : 'Déposer',
      noted: true,
      run: async (amount, note) => {
        await (out ? ask('crew.take', { amount, note }) : ask('bank.group', { group: crew.value?.id, amount, note }))
      },
      done: () => [
        left(out ? 'le compte du groupe' : 'ton compte'),
        { title: 'Argent reçu', text: out ? 'La somme est sur ton compte.' : 'La somme est sur le compte du groupe.' },
      ],
    },
  })
}

export function withPocket(p: Pocket, out: boolean): void {
  open({
    kind: 'amount',
    op: {
      title: out ? 'Retirer' : 'Déposer',
      what: out ? 'Retrait' : 'Dépôt',
      from: out ? pocket(p) : account(),
      to: out ? account() : pocket(p),
      most: out ? p.money : mine.value,
      go: out ? 'Retirer' : 'Mettre de côté',
      noted: false,
      run: async (amount) => {
        await ask('bank.pocket.move', { id: p.id, amount, out })
      },
      done: () => [
        left(out ? 'la cagnotte' : 'ton compte'),
        { title: 'Argent rangé', text: out ? 'La somme est de nouveau sur ton compte.' : `La somme est dans « ${p.name} ». Tu peux la reprendre quand tu veux.` },
      ],
    },
  })
}

export function withFund(f: Fund, out: boolean): void {
  const side: Side = { icon: fundIcon(f), name: f.name, under: f.worth ? `Tu as ${dollars(f.worth)}` : f.about }
  open({
    kind: 'amount',
    op: {
      title: out ? 'Vendre' : 'Investir',
      what: out ? 'Vente' : 'Placement',
      from: out ? side : account(),
      to: out ? account() : side,
      most: out ? f.worth : mine.value,
      go: out ? 'Vendre' : 'Investir',
      noted: false,
      run: async (amount, _note, all) => {
        bank.funds = (await ask<{ funds: Fund[] }>(out ? 'bank.fund.sell' : 'bank.fund.buy', { fund: f.id, amount, all: out && all })).funds
      },
      done: () =>
        out
          ? [
              { title: 'Parts vendues', text: `Au prix actuel de « ${f.name} ».` },
              { title: 'Argent reçu', text: 'La somme est sur ton compte.' },
            ]
          : [left('ton compte'), { title: 'Parts achetées', text: `Au prix actuel de « ${f.name} ». Leur valeur peut monter ou descendre.` }],
    },
  })
}

/** Opens on someone: from a contact's page, or a conversation's. */
export function sendTo(number: string): void {
  const known = state.contacts.find((c) => c.number === number)
  send({ name: known?.name ?? digits(number), under: digits(number), data: { number } })
}
