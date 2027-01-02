// A photo of a home keeps what is written in its form, and it is what is sent once saved.
//   node home/test/photo.cjs <sky_phone checkout> <the built page>
// The checkout is the one home/build.py takes; the browser is the Edge of the computer.
const fs = require('fs'), http = require('http'), path = require('path')
const [from, page] = process.argv.slice(2)
const modules = path.resolve(from, 'frontend/node_modules') + path.sep
let pw
try { pw = require(modules + 'playwright') } catch { pw = require(modules + '@playwright/test') }
const root = path.resolve(page)
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2' }
const server = http.createServer((ask, answer) => {
  const name = decodeURIComponent(ask.url.split('?')[0])
  const file = path.join(root, name === '/' ? 'index.html' : name)
  if (!file.startsWith(root + path.sep) || !fs.existsSync(file)) return answer.writeHead(404).end()
  answer.writeHead(200, { 'content-type': types[path.extname(file)] ?? 'application/octet-stream' }).end(fs.readFileSync(file))
})

const photo = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7'
const shells = [{ id: 1, name: 'Studio', rev: 1, homes: 0 }]
const home = (id, more = {}) => ({
  id, shell: 1, name: id ? 'Le Phare' : '', about: id ? 'Vue.' : '', price: id ? 250000 : 0, place: 'ici', owned: false, base: false,
  tier: 1, tiers: ['A', 'B'], stores: [200, 400], rent: 0, sale: true, shells, block: null, bays: [], ...more,
})
const view = {
  step: 'sale', corners: 0, closed: false, area: 0, found: 0, keys: 0, door: true, garage: false, exit: false, spots: 0, chests: 0,
  flat: 0, flats: [], crowded: false, undo: false, redo: false, dirty: true, top: false, refused: '',
}
const CASES = [
  ['a new home', 'home_edit', home(0)],
  ['a home', 'home_edit', home(7)],
  ['a new home from above', 'site', home(0)],
  ['a base from above', 'site', home(8, { base: true })],
  ['a building from above', 'site', home(9, { block: { kinds: [{ shell: 1, price: 5000 }], bays: [] } })],
]
const WROTE = { name: 'Mon nom', about: 'Ma description', price: 123456 }

function check(what, is, want) {
  const ok = JSON.stringify(is) === JSON.stringify(want)
  console.log(ok ? 'ok  ' : 'FAIL', what, ok ? '' : JSON.stringify(is))
  if (!ok) process.exitCode = 1
}

async function one(browser, url, [what, mode, of]) {
  const p = await browser.newPage({ viewport: { width: 1920, height: 1080 } })
  p.setDefaultTimeout(5000)
  await p.addInitScript(() => {
    const all = []
    window.said = []
    window.push = (m) => all.forEach((f) => f({ data: JSON.stringify(m) }))
    window.chrome = window.chrome || {}
    window.chrome.webview = {
      addEventListener: (_, f) => all.push(f),
      postMessage: (text) => {
        const m = JSON.parse(text)
        window.said.push(m)
        if (m.n) setTimeout(() => window.push({ n: m.n, answer: null }), 10)
      },
    }
  })
  await p.goto(url)
  const push = (m) => p.evaluate((v) => window.push(v), m)
  const tell = async () => {
    await push({ push: 'shells', shells })
    await push({ push: 'home', home: of })
    if (mode === 'site') await push({ push: 'site', view })
  }
  await push({ push: 'stock', categories: [], objects: [], openings: [], finishes: [], uses: [], looks: [], ready: [] })
  await tell()
  await push({ push: 'mode', mode })
  const field = p.locator('input.field')
  await field.nth(0).fill(WROTE.name)
  await field.nth(1).fill(String(WROTE.price))
  await p.locator('textarea').fill(WROTE.about)
  const written = async () => ({
    name: await field.nth(0).inputValue(),
    about: await p.locator('textarea').inputValue(),
    price: Number((await field.nth(1).inputValue()).replace(/\D/g, '')),
  })
  for (const [when, came, again] of [['its first photo', photo, false], ['another one, told of it meanwhile', photo, true], ['none came', null, false]]) {
    await p.click('button:has-text("la photo")')
    await field.nth(0).waitFor({ state: 'hidden' })
    if (again) await tell()
    await push({ push: 'photo', home: came ? of.id : 0, photo: came })
    await field.nth(0).waitFor()
    check(`${what}: ${when}`, await written(), WROTE)
  }
  await p.click(`button.main:has-text("${of.id ? 'Enregistrer' : 'Créer'}")`)
  const sent = (await p.evaluate(() => window.said)).filter((m) => m.route === 'home.save').pop()?.data ?? {}
  check(`${what}: what is saved`, { name: sent.name, about: sent.about, price: of.block ? sent.block?.kinds[0]?.price : sent.price }, WROTE)
  await p.close()
}

async function main() {
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const browser = await pw.chromium.launch({ channel: 'msedge', headless: true })
  try {
    for (const c of CASES) await one(browser, `http://127.0.0.1:${server.address().port}/`, c)
  } finally {
    await browser.close()
    server.close()
  }
}
main().catch((e) => {
  console.log('FAIL', String(e).split('\n')[0])
  process.exit(1)
})
