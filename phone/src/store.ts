import { reactive } from 'vue'
import { ask, onPush, say } from './host'
import { called, dollars } from './format'

export type Contact = { id: number; name: string; number: string; favorite: boolean }
export type Talk = { number: string; name: string | null; text: string; at: number; mine: boolean; unread: number }
export type Text = { id: number; text: string; at: number; mine: boolean }
/** What changed the account: between two characters, a purchase, or cash at a machine. */
export type MoveKind = 'transfer' | 'card' | 'deposit' | 'withdraw'
export type Move = { id: number; kind: MoveKind; number: string; name: string | null; amount: number; note: string; at: number }
export type Member = { id: number; name: string; level: number; online: boolean }
export type Group = { id: number; name: string; chief: number; members: Member[]; invited: string[] }
export type Invite = { id: number; name: string; from: string }
export type AppId = 'contacts' | 'messages' | 'bank' | 'group'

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
  bank: null as { money: number; cash: number; moves: Move[] } | null,
  group: null as Group | null,
  invites: [] as Invite[],
  myId: 0,
  most: 16,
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
      if (state.app === 'messages' && state.talk) void openTalk(state.talk.number).catch(() => {})
      break
    case 'closed':
      state.open = false
      ;(document.activeElement as HTMLElement | null)?.blur()
      say('ui.peek', { on: false })
      break
    case 'who':
      Object.assign(state, { app: null, goal: null, contacts: [], talks: [], talk: null, bank: null, group: null, invites: [], banner: null })
      if (m.name) void comeIn(m.name as string).catch(() => {})
      break
    case 'group':
      Object.assign(state, { group: m.group, invites: m.invites, myId: m.me, most: m.most })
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
