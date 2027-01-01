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
  'unknown route': 'Le serveur ne connaît pas encore cette application.',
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
  'account full': 'Ce compte ne peut pas recevoir autant.',
  'pocket name': 'Le nom doit faire entre 1 et 24 caractères.',
  'pocket gone': "Cette cagnotte n'existe plus.",
  'pocket: not enough': "Il n'y a pas assez dans cette cagnotte.",
  'too many pockets': 'Tu as déjà 8 cagnottes. Ferme-en une d’abord.',
  'fund: not enough': "Tu n'as pas autant dans ce placement.",
  'they have too much': 'Cette personne ne peut pas recevoir autant.',
  'group: none': "Tu n'es pas dans un groupe.",
  'group: chief only': 'Seul le chef peut le faire.',
  'group: already in one': "Quitte d'abord ton groupe actuel.",
  'group: nobody of that name': 'Aucun joueur ne porte ce nom.',
  'group: already a member': 'Ce joueur est déjà dans le groupe.',
  'group: already invited': 'Ce joueur est déjà invité.',
  'group: full': 'Le groupe est complet : il faut améliorer Effectif.',
  'group: too many invitations': "Ce joueur a trop d'invitations en attente.",
  'group: invitation gone': "Cette invitation n'existe plus.",
  'group: not a member': "Ce joueur n'est plus dans le groupe.",
  'group: no right': 'Ton rôle ne le permet pas. Demande à ton chef.',
  'group: rank': 'Tu ne peux agir que sur un rang plus bas que le tien.',
  'group: gone': "Ce groupe n'existe plus.",
  'group: your own': "C'est ton propre groupe.",
  'group: has a base': 'Ton groupe a déjà une base. Vends-la d’abord.',
  'group: base gone': "Cette base n'est plus à vendre.",
  'group: reputation': 'Ton groupe n’a pas encore la réputation demandée pour cette base.',
  'group: no base': "Ton groupe n'a pas de base.",
  'group: account full': 'Ce compte ne peut pas recevoir autant.',
  'group: not enough money': "Le compte du groupe n'a pas assez d'argent.",
  'group: not in the base': 'Le coffre ne s’ouvre que dans la base.',
  'group: not on you': "Tu n'as plus cette arme.",
  'group: chest full': 'Le coffre ne peut rien prendre de plus.',
  'group: chest not empty': 'Vide d’abord le coffre de la base : ce qu’il contient serait perdu.',
  'group: taken': "Quelqu'un l'a déjà prise.",
  'group: hands full': 'Tu as déjà trop d’armes.',
  'group: has it already': 'Tu as déjà cette arme.',
}

function words(why: string): string {
  if (why.startsWith('name: ')) return WORDS.name
  // Already a sentence for the player.
  if (/^(act|car|est): /.test(why)) return why.charAt(5).toUpperCase() + why.slice(6)
  return WORDS[why] ?? "Le serveur n'a pas pu le faire. Réessaie."
}
