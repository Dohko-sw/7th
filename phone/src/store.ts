import { reactive } from 'vue'
import { ask, onPush, say } from './host'
import { called, dollars } from './format'
import type { Class } from './apps/activities/race/race'

export type Contact = { id: number; name: string; number: string; favorite: boolean }
export type Talk = { number: string; name: string | null; text: string; at: number; mine: boolean; unread: number }
export type Text = { id: number; text: string; at: number; mine: boolean }
/** What changed the account: between two characters, a purchase, cash at a machine, or put aside. */
export type MoveKind = 'pocket' | 'fund' | 'group' | 'transfer' | 'card' | 'deposit' | 'withdraw' | 'heist' | 'gift' | 'home' | 'haul'
export type Move = { id: number; kind: MoveKind; number: string; name: string | null; amount: number; note: string; at: number }
/** Money put aside, by the server (online/server/src/savings.rs). */
export type Pocket = { id: number; name: string; icon: string; goal: number; money: number }
/** Prices in cents, the last day's in `line`; `worth` and `paid` of what one has of it. */
export type Fund = { id: number; name: string; about: string; kind: 'fund' | 'stock'; icon: string; risk: number; price: number; line: number[]; worth: number; paid: number }
export type Member = { id: number; name: string; level: number; online: boolean }
export type Group = { id: number; name: string; chief: number; members: Member[]; invited: string[] }
export type Invite = { id: number; name: string; from: string }
export type Role = { role: number; name: string; rights: Right[] }
export type Right = 'invite' | 'exclude' | 'roles' | 'name' | 'see' | 'spend' | 'base' | 'enter' | 'chest' | 'take'
/** A part of a building that is one person's (crates/seventh-house/src/estate.rs). */
export type Flat = { n: number; who: string | null; doors: number; inside: boolean; chest: boolean }
export type Base = { id: number; name: string; about: string; price: number; photo: boolean; at: [number, number]; refund?: number; tier: number; flats?: Flat[] }
/** What the group is beyond its members' names, by the server (online/server/src/crew.rs). */
export type Crew = {
  id: number
  fame: number
  tier: number
  tiers: { name: string; from: number }[]
  role: number
  rights: Right[]
  roles: Role[]
  members: { id: number; role: number }[]
  /** Not for all to see. */
  money: number | null
  inside: boolean
  base: Base | null
  /** In the chest: weapons, and sorts of other things. */
  kept: number
  piled: number
}
export type CrewMove = { id: number; who: string; kind: 'in' | 'out' | 'got' | 'sent' | 'base' | 'sale' | 'haul' | 'perk'; amount: number; name: string; note: string; at: number }
export type CrewBank = { money: number; moves: CrewMove[] }
export type FoundGroup = { id: number; name: string; chief: string; members: number }
/** The rooms of the activities (crates/seventh-house/src/heist.rs). Times are what is left, in milliseconds. */
export type Seat = { name: string; level: number; host: boolean; me: boolean; mate: boolean; ready: boolean }
export type Kind = 'heist' | 'battle' | 'hold' | 'haul' | 'last' | 'crown' | 'race'
/** `sides`: the places of each team; only one, of everyone, where each plays for themselves. */
export type Room = { id: number; kind: Kind; host: string; map: string | null; sides: number[]; open: boolean; players: Seat[]; state: 'waits' | 'soon' | 'plays'; left: number; race: RaceSays | null }
/** What the host of a race picked; `track` null: one by chance. */
export type RaceSays = { track: string | null; id: number | null; closed: boolean; long: number; laps: number; prize: number; class: Class; class_name: string; rent: boolean; own: boolean; solid: boolean }
/** `plays`: what can be played on it, and the most teams. */
export type ActMap = { id: number; name: string; money: number; lasts: number; plays: [Kind, number][] }
export type Lobby = { score: { played: number; won: number; earned: number }; maps: ActMap[]; rooms: Room[]; mine: Room | null; /** To race on. */ tracks: number; admin: boolean }
export type AppId = 'contacts' | 'messages' | 'bank' | 'group' | 'activities' | 'cars' | 'estate' | 'haul'

const PEEK_MS = 6_000

export const state = reactive({
  open: false,
  app: null as AppId | null,
  /** What the application opens on: a number to write to or to pay. */
  goal: null as string | null,
  me: { number: '', name: '' },
  contacts: [] as Contact[],
  talks: [] as Talk[],
  talk: null as { number: string; name: string | null; texts: Text[] } | null,
  bank: null as { money: number; cash: number; moves: Move[]; pockets?: Pocket[]; invested?: { worth: number; paid: number } } | null,
  group: null as Group | null,
  crew: null as Crew | null,
  crewBank: null as CrewBank | null,
  invites: [] as Invite[],
  lobby: null as Lobby | null,
  /** When it was said: its times go down from there. */
  lobbyAt: 0,
  myId: 0,
  /** How many the group may be: the server says it; and whether it has the tablet of a base. */
  most: 6,
  tablet: false,
  banner: null as { app: AppId; number: string; title: string; text: string } | null,
})

let peek: ReturnType<typeof setTimeout> | undefined

export function go(app: AppId | null, goal: string | null = null): void {
  state.goal = goal
  state.app = app
}

export const unread = (): number => state.talks.reduce((n, t) => n + t.unread, 0)

export function banner(b: NonNullable<typeof state.banner>): void {
  state.banner = b
  clearTimeout(peek)
  if (!state.open) say('ui.peek', { on: true })
  peek = setTimeout(dismiss, PEEK_MS)
}

export function dismiss(): void {
  clearTimeout(peek)
  state.banner = null
  // Once it has gone down.
  peek = setTimeout(() => say('ui.peek', { on: false }), 400)
}

export async function loadTalks(): Promise<void> {
  state.talks = await ask<Talk[]>('talks')
}

export async function openTalk(number: string): Promise<void> {
  const talk = await ask<NonNullable<typeof state.talk>>('talk', { number })
  state.talk = talk
  const t = state.talks.find((x) => x.number === talk.number)
  if (t) t.unread = 0
}

export async function loadBank(): Promise<void> {
  state.bank = await ask('bank')
}

export const may = (right: Right): boolean => !!state.crew?.rights.includes(right)

/** Of several asked close together only the last is right. */
let crewAsked = 0
export async function loadCrew(): Promise<void> {
  const n = ++crewAsked
  const crew = await ask<Crew | null>('crew')
  if (n !== crewAsked) return
  state.crew = crew
  if (!crew?.rights.includes('see')) state.crewBank = null
}

export async function loadCrewBank(): Promise<void> {
  state.crewBank = await ask<CrewBank>('crew.bank')
}

let lobbyAsked = 0
let lobbySaid = 0
/** Every question about the rooms answers with all of them; one that comes after a later one is dropped. */
export async function askLobby(route: string, data: object = {}): Promise<void> {
  const n = ++lobbyAsked
  const lobby = await ask<Lobby>(route, data)
  if (n < lobbySaid) return
  lobbySaid = n
  Object.assign(state, { lobby, lobbyAt: Date.now() })
}
export const loadLobby = (): Promise<void> => askLobby('act.home')

let soon: ReturnType<typeof setTimeout> | undefined
/** Pushes come several at once: one question answers them all. */
function crewSoon(): void {
  clearTimeout(soon)
  soon = setTimeout(() => {
    void loadCrew()
      .then(() => (state.app === 'bank' && may('see') ? loadCrewBank() : undefined))
      .catch(() => {})
  }, 250)
}

async function comeIn(name: string): Promise<void> {
  state.me = { number: '', name }
  const [me, contacts] = await Promise.all([
    ask<typeof state.me>('me'),
    ask<Contact[]>('contacts'),
    loadTalks(),
  ])
  state.me = me
  state.contacts = contacts
}

onPush((m) => {
  switch (m.push) {
    case 'opened':
      state.open = true
      clearTimeout(peek)
      if (state.banner) peek = setTimeout(dismiss, PEEK_MS)
      if (state.app === 'bank') void loadBank().catch(() => {})
      if (state.app === 'bank' || state.app === 'group') crewSoon()
      if (state.app === 'messages' && state.talk) void openTalk(state.talk.number).catch(() => {})
      break
    case 'closed':
      state.open = false
      ;(document.activeElement as HTMLElement | null)?.blur()
      say('ui.peek', { on: false })
      break
    case 'who':
      lobbySaid = ++lobbyAsked
      Object.assign(state, { app: null, goal: null, contacts: [], talks: [], talk: null, bank: null, group: null, crew: null, crewBank: null, invites: [], lobby: null, banner: null })
      if (m.name) void comeIn(m.name as string).catch(() => {})
      break
    case 'group':
      Object.assign(state, { group: m.group, invites: m.invites, myId: m.me, most: m.most, tablet: !!m.tablet })
      if (state.group) crewSoon()
      else {
        crewAsked++
        clearTimeout(soon)
        Object.assign(state, { crew: null, crewBank: null })
      }
      break
    case 'crew':
      crewSoon()
      if (m.title) banner({ app: 'group', number: 'fame', title: m.title as string, text: (m.text as string) ?? '' })
      break
    case 'act':
      if (state.open && state.app === 'activities') void loadLobby().catch(() => {})
      if (m.title) banner({ app: 'activities', number: m.room ? String(m.room) : '', title: m.title as string, text: (m.text as string) ?? '' })
      break
    case 'est':
      banner({ app: 'estate', number: 'mine', title: m.title as string, text: (m.text as string) ?? '' })
      break
    case 'haul':
      banner({ app: 'haul', number: '', title: m.title as string, text: (m.text as string) ?? '' })
      if (state.app === 'bank') void loadBank().catch(() => {})
      break
    case 'goto':
      go(m.app as AppId, (m.page as string) ?? null)
      break
    case 'text': {
      const t = m as unknown as Text & { number: string; name: string | null }
      const reading = state.open && state.app === 'messages' && state.talk?.number === t.number
      if (reading) void openTalk(t.number).catch(() => {})
      else banner({ app: 'messages', number: t.number, title: called(t), text: t.text })
      void loadTalks().catch(() => {})
      break
    }
    case 'money': {
      const t = m as unknown as Move
      banner({ app: 'bank', number: t.number, title: `${called(t)} t'a envoyé ${dollars(t.amount)}`, text: t.note || 'Virement reçu' })
      if (state.app === 'bank') void loadBank().catch(() => {})
      break
    }
  }
})
