// A photo taken on white, without the white around the thing.
const WIDE = 320
/** As bright as this, and no colour: the wall behind it. Less bright, its shadow, which goes too. */
const WALL = 236
const SHADE = 200

const made = new Map<string, Promise<string>>()
/** One at a time: a full storage asks for a hundred at once. */
let last: Promise<unknown> = Promise.resolve()
/** The address of the cut photo; the photo itself when it cannot be cut. */
export function cut(key: string, url: string): Promise<string> {
  let is = made.get(key)
  if (!is) {
    is = last.then(() => work(url)).catch(() => url)
    last = is.then(() => new Promise((next) => setTimeout(next)))
    made.set(key, is)
  }
  return is
}

async function work(url: string): Promise<string> {
  const img = new Image()
  img.src = url
  await img.decode()
  const w = WIDE
  const h = Math.round((w * img.naturalHeight) / img.naturalWidth)
  const canvas = document.createElement('canvas')
  canvas.width = w
  canvas.height = h
  const on = canvas.getContext('2d', { willReadFrequently: true })
  if (!on) return url
  on.drawImage(img, 0, 0, w, h)
  const all = on.getImageData(0, 0, w, h)
  const box = clear(all.data, w, h)
  if (!box) return url
  lift(all.data)
  on.putImageData(all, 0, 0)
  const [x0, y0, x1, y1] = box
  const out = document.createElement('canvas')
  out.width = x1 - x0
  out.height = y1 - y0
  out.getContext('2d')?.drawImage(canvas, -x0, -y0)
  return out.toDataURL('image/png')
}

/** A black thing is all black on a dark tile: what is dark in it is lifted, the more so the darker it is. */
export function lift(d: Uint8ClampedArray): void {
  let sum = 0
  let n = 0
  for (let i = 0; i < d.length; i += 4) {
    if (d[i + 3] < 200) continue
    sum += Math.max(d[i], d[i + 1], d[i + 2])
    n++
  }
  const mean = n ? sum / n : 255
  if (mean >= 90) return
  const power = 0.45 + (mean / 90) * 0.5
  const to = Uint8ClampedArray.from({ length: 256 }, (_, v) => 255 * (v / 255) ** power)
  for (let i = 0; i < d.length; i += 4) {
    const high = Math.max(d[i], d[i + 1], d[i + 2], 1)
    // Its colours stay as they are.
    const by = to[high] / high
    for (let k = 0; k < 3; k++) d[i + k] *= by
  }
}

/** Clears what is joined to the border and looks like the wall: the box of what stays. */
export function clear(d: Uint8ClampedArray, w: number, h: number): [number, number, number, number] | null {
  const low = (i: number): number => Math.min(d[i * 4], d[i * 4 + 1], d[i * 4 + 2])
  const high = (i: number): number => Math.max(d[i * 4], d[i * 4 + 1], d[i * 4 + 2])
  const grey = (i: number): boolean => high(i) - low(i) < 14
  const gone = new Uint8Array(w * h)
  const todo: number[] = []
  const go = (i: number, from: number): void => {
    if (gone[i] || !grey(i)) return
    // The soft shadow changes little by little; the edge of a thing does not.
    if (low(i) < WALL && (low(i) < SHADE || from - low(i) > 7)) return
    gone[i] = 1
    todo.push(i)
  }
  for (let x = 0; x < w; x++) for (const y of [0, h - 1]) go(y * w + x, 255)
  for (let y = 0; y < h; y++) for (const x of [0, w - 1]) go(y * w + x, 255)
  while (todo.length) {
    const i = todo.pop()!
    const x = i % w
    const is = low(i)
    if (x) go(i - 1, is)
    if (x < w - 1) go(i + 1, is)
    if (i >= w) go(i - w, is)
    if (i < w * (h - 1)) go(i + w, is)
  }
  let [x0, y0, x1, y1] = [w, h, 0, 0]
  let stays = 0
  for (let i = 0; i < w * h; i++) {
    const x = i % w
    const y = (i / w) | 0
    if (gone[i]) {
      d[i * 4 + 3] = 0
      continue
    }
    stays++
    // The edge is half wall: softer, and without its white.
    const by = (x > 0 && gone[i - 1]) || (x < w - 1 && gone[i + 1]) || (y > 0 && gone[i - w]) || (y < h - 1 && gone[i + w])
    if (by) d[i * 4 + 3] = Math.max(40, Math.min(255, (255 - low(i)) * 3))
    x0 = Math.min(x0, x)
    y0 = Math.min(y0, y)
    x1 = Math.max(x1, x + 1)
    y1 = Math.max(y1, y + 1)
  }
  return stays > w * h * 0.004 && stays < w * h * 0.97 ? [x0, y0, x1, y1] : null
}
