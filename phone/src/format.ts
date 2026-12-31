/** 5551234 as 555-1234. */
export const digits = (n: string): string => (n.length === 7 ? `${n.slice(0, 3)}-${n.slice(3)}` : n)

export const called = (t: { name: string | null; number: string }): string => t.name ?? digits(t.number)

export const dollars = (n: number): string => `${Math.abs(n).toLocaleString('fr-FR')} $`

/** What is left of a time in milliseconds, as 0:42. */
export function timer(ms: number): string {
  const s = Math.ceil(ms / 1000)
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`
}

export const clock = (d: Date): string => d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })

export const day = (d: Date): string => d.toLocaleDateString('fr-FR', { weekday: 'long', day: 'numeric', month: 'long' })

/** The hour today, else the day. */
export function when(at: number): string {
  const d = new Date(at * 1000)
  const today = new Date()
  if (d.toDateString() === today.toDateString()) return clock(d)
  today.setDate(today.getDate() - 1)
  if (d.toDateString() === today.toDateString()) return 'Hier'
  return d.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' })
}

/** What a flat has, in words. */
export const flatHas = (f: { doors: number; inside: boolean; chest: boolean }): string =>
  [f.doors && (f.doors === 1 ? '1 porte' : `${f.doors} portes`), f.inside && 'intérieur', f.chest && 'stockage'].filter(Boolean).join(', ')
