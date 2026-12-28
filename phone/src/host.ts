// The game's side: questions with an answer, and what it says by itself (crates/larp-online/src/phone.rs).

type Message = { n?: number; answer?: unknown; error?: string; push?: string; [key: string]: unknown }
type Bridge = { postMessage(text: string): void; addEventListener(type: 'message', f: (e: { data: unknown }) => void): void }

const bridge = (window as unknown as { chrome?: { webview?: Bridge } }).chrome?.webview
const waiting = new Map<number, { done: (v: unknown) => void; no: (e: Error) => void }>()
const listeners: ((m: Message) => void)[] = []
const ANSWER_MS = 12_000
let count = 0

export function say(route: string, data: unknown = {}): void {
  bridge?.postMessage(JSON.stringify({ n: 0, route, data }))
}

/** Asks; fails with an Error the player can read. */
export function ask<T>(route: string, data: unknown = {}): Promise<T> {
  const n = ++count
  return new Promise<T>((done, no) => {
    waiting.set(n, { done: done as (v: unknown) => void, no })
    setTimeout(() => settle(n, (w) => w.no(new Error(words('no answer')))), ANSWER_MS)
    bridge?.postMessage(JSON.stringify({ n, route, data }))
  })
}

export function onPush(f: (m: Message) => void): void {
  listeners.push(f)
}

function settle(n: number, f: (w: { done: (v: unknown) => void; no: (e: Error) => void }) => void): void {
  const w = waiting.get(n)
  if (!w) return
  waiting.delete(n)
  f(w)
}

bridge?.addEventListener('message', (e) => {
  const m = (typeof e.data === 'string' ? JSON.parse(e.data) : e.data) as Message
  if (m.push) listeners.forEach((f) => f(m))
  else if (m.n) settle(m.n, (w) => (m.error === undefined ? w.done(m.answer) : w.no(new Error(words(m.error)))))
})

const WORDS: Record<string, string> = {
  'no answer': 'Le serveur ne répond pas. Réessaie.',
  'not in the world': "Tu n'es pas connecté au serveur.",
  'too fast': 'Doucement ! Attends quelques secondes.',
  'nobody of that name': 'Aucun joueur ne porte ce nom.',
  yourself: "C'est ton propre numéro.",
  'number unknown': "Ce numéro n'est pas attribué.",
  'already a contact': 'Ce numéro est déjà dans tes contacts.',
  'too many contacts': 'Ton carnet est plein.',
  name: 'Le nom doit faire entre 2 et 32 caractères.',
  text: 'Le texte est trop long.',
  amount: 'Entre un montant valable.',
  'not enough money': "Tu n'as pas assez d'argent.",
  'they have too much': 'Cette personne ne peut pas recevoir autant.',
  'group: none': "Tu n'es pas dans un groupe.",
  'group: chief only': 'Seul le chef peut le faire.',
  'group: already in one': "Quitte d'abord ton groupe actuel.",
  'group: nobody of that name': 'Aucun joueur ne porte ce nom.',
  'group: already a member': 'Ce joueur est déjà dans le groupe.',
  'group: already invited': 'Ce joueur est déjà invité.',
  'group: full': 'Le groupe est complet.',
  'group: too many invitations': "Ce joueur a trop d'invitations en attente.",
  'group: invitation gone': "Cette invitation n'existe plus.",
  'group: not a member': "Ce joueur n'est plus dans le groupe.",
}

function words(why: string): string {
  if (why.startsWith('name: ')) return WORDS.name
  return WORDS[why] ?? "Le serveur n'a pas pu le faire. Réessaie."
}
