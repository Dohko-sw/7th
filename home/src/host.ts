// The game's side: what is said to it, asked of it, and what it says by itself.
import type { Asks, Push, Says } from './messages'

type Bridge = { postMessage(text: string): void; addEventListener(type: 'message', f: (e: { data: unknown }) => void): void }
type Word = { n?: number; answer?: unknown; error?: string; push?: string }

const bridge = (window as unknown as { chrome?: { webview?: Bridge } }).chrome?.webview
const waiting = new Map<number, { done: (v: unknown) => void; no: (e: Error) => void }>()
const listeners: ((p: Push) => void)[] = []
// A large interior goes to the server in many pieces.
const ANSWER_MS = 45_000
let count = 0

export function say<R extends keyof Says>(route: R, data: Says[R]): void {
  bridge?.postMessage(JSON.stringify({ n: 0, route, data }))
}

/** Asks; fails with an Error the player can read. */
export function ask<R extends keyof Asks>(route: R, data: Asks[R][0]): Promise<Asks[R][1]> {
  const n = ++count
  return new Promise((done, no) => {
    waiting.set(n, { done: done as (v: unknown) => void, no })
    setTimeout(() => settle(n, (w) => w.no(new Error('Pas de réponse. Réessaie.'))), ANSWER_MS)
    bridge?.postMessage(JSON.stringify({ n, route, data }))
  })
}

export function onPush(f: (p: Push) => void): void {
  listeners.push(f)
}

function settle(n: number, f: (w: { done: (v: unknown) => void; no: (e: Error) => void }) => void): void {
  const w = waiting.get(n)
  if (!w) return
  waiting.delete(n)
  f(w)
}

bridge?.addEventListener('message', (e) => {
  const m = (typeof e.data === 'string' ? JSON.parse(e.data) : e.data) as Word
  if (m.push) listeners.forEach((f) => f(m as unknown as Push))
  else if (m.n) settle(m.n, (w) => (m.error === undefined ? w.done(m.answer) : w.no(new Error(m.error))))
})

/** Tells which parts of the window are the page's (`data-own`), when they change. */
export function watchAreas(): void {
  let last = ''
  const look = (): void => {
    const k = devicePixelRatio
    const areas: [number, number, number, number][] = []
    for (const e of document.querySelectorAll<HTMLElement>('[data-own]')) {
      const r = e.getBoundingClientRect()
      if (r.width && r.height) areas.push([Math.floor(r.left * k), Math.floor(r.top * k), Math.ceil(r.width * k), Math.ceil(r.height * k)])
    }
    const on = document.activeElement
    const typing = on instanceof HTMLTextAreaElement || (on instanceof HTMLInputElement && on.type !== 'range')
    const now = JSON.stringify({ areas, typing })
    if (now !== last) say('ui.areas', JSON.parse((last = now)))
  }
  // Some move by themselves (a list that opens): looked at often, said seldom.
  setInterval(look, 100)
  for (const type of ['focusin', 'focusout', 'resize']) addEventListener(type, () => setTimeout(look))
}
