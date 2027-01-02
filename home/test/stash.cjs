// A storage and a boot: each thing has its picture, and the bag itself is put there and taken back.
//   node home/test/stash.cjs <sky_phone checkout> <the built page> <folder for the pictures> [folder of photos]
// The photos, when there are any, are those the game keeps (data-online/shop-pictures-*), by key.
const fs = require('fs'), http = require('http'), path = require('path')
const [from, page, out, photos] = process.argv.slice(2)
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
const all = photos ? fs.readdirSync(photos).filter((f) => f.endsWith('.jpg') && !f.startsWith('73680003')) : []
const url = (f) => `data:image/jpeg;base64,${fs.readFileSync(path.join(photos, f)).toString('base64')}`
const article = (i) => `73680002${i.toString(16).padStart(8, '0')}`
const items = fs.readFileSync(path.resolve(__dirname, '../../crates/seventh-proto/src/items.tsv'), 'utf8').split('\n').map((l) => l.split('\t')).filter((l) => l.length > 2)

function check(what, is) {
  console.log(is ? 'ok  ' : 'FAIL', what)
  if (!is) process.exitCode = 1
}

async function open(browser, at) {
  const p = await browser.newPage({ viewport: { width: 1920, height: 1080 } })
  p.setDefaultTimeout(5000)
  p.on('pageerror', (e) => check(`no error: ${e}`, false))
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
  await p.goto(at)
  await p.addStyleTag({ content: 'body{background:#31465c!important}' })
  const push = (m) => p.evaluate((v) => window.push(v), m)
  await push({ push: 'stock', categories: [], objects: [], openings: [], finishes: [], uses: [], looks: [], ready: [] })
  const shown = async () => {
    await p.waitForTimeout(150)
    const keys = (await p.evaluate(() => window.said)).filter((m) => m.route === 'pictures').flatMap((m) => m.data.keys)
    const some = [...new Set(keys)].filter((k) => all.includes(`${k}.jpg`)).map((key) => ({ key, picture: url(`${key}.jpg`) }))
    if (some.length) await push({ push: 'pictures', pictures: some })
    if (some.length) await p.waitForFunction(() => !document.querySelector('li svg.arm, li svg.lucide'), null, { timeout: 15000 }).catch(() => {})
    await p.waitForTimeout(300)
    return keys
  }
  const said = async (route) => (await p.evaluate(() => window.said)).filter((m) => m.route === route)
  return { p, push, shown, said }
}

const good = (what, name, n, grams, price, i) => ({ what, kind: 'cash', name, n, grams, price, photo: article(i) })

async function main() {
  await new Promise((done) => server.listen(0, '127.0.0.1', done))
  const at = `http://127.0.0.1:${server.address().port}/`
  const browser = await pw.chromium.launch({ channel: 'msedge', headless: true })
  try {
    const failed = (what) => (e) => check(`${what}: ${String(e).split('\n')[0]}`, false)
    await boot(browser, at).catch(failed('boot'))
    for (const k of ['gem', 'tool', 'food', 'rest', ...(all.length ? ['arms'] : [])]) await things(browser, at, k).catch(failed(k))
  } finally {
    await browser.close()
    server.close()
  }
}

async function boot(browser, at) {
  const { p, push, shown, said } = await open(browser, at)
  const bills = good('bills', 'Billets marqués', 12, 1000, 500, 25)
  const load = [bills, good('jewel', 'Bijoux', 30, 50, 200, 26), good('gold', "Lingot d'or", 2, 12000, 30000, 29)]
  const view = (more) => ({ name: 'Coffre · Essai', boot: true, take: true, bag: { name: 'Sac de sport', load, room: 30000 }, there: { name: 'Coffre', load: [good('watch', 'Montre de luxe', 4, 100, 3000, 27)], room: 250000 }, wears: article(19), ...more })
  await push({ push: 'loot', loot: view({}) })
  await push({ push: 'stash', stash: { name: 'Coffre · Essai', take: true, whole: true, me: [], there: [] } })
  await push({ push: 'mode', mode: 'stash' })
  const tab = p.locator('button:has-text("Butin")')
  if (await tab.count()) await tab.first().click()
  await shown()
  await p.screenshot({ path: path.join(out, 'boot-worn.png') })
  await p.click('button:has-text("Ranger le sac ici")')
  check('the bag is put there', (await said('loot.lay')).length === 1)
  const sacks = [{ id: 31, name: 'Sac de sport', photo: article(19), load }, { id: 32, name: 'Petit sac', photo: article(18), load: [] }]
  await push({ push: 'loot', loot: view({ wears: undefined, bag: { name: 'Ton sac', load: [], room: 0 }, sacks }) })
  await shown()
  const fill = await p.locator('header .soft').innerText()
  check(`what is in it counts there: ${fill}`, fill.startsWith('37,9 / 250'))
  await p.locator('button.sack').first().click()
  await p.screenshot({ path: path.join(out, 'boot-laid.png') })
  await p.click('button:has-text("Vider ici")')
  await p.waitForTimeout(60)
  await p.click('button:has-text("Mettre sur le dos")')
  const [empty, wear] = [await said('loot.empty'), await said('loot.wear')]
  check('it is emptied, or worn again', empty.length === 1 && empty[0].data.id === 31 && wear.length === 1 && wear[0].data.id === 31)
  await push({ push: 'loot', loot: view({ sacks }) })
  await p.locator('button.sack').nth(1).dblclick()
  await p.waitForTimeout(60)
  check('not two bags on one back', (await said('loot.wear')).length === 1)
  await p.close()
}

/** Every different name of these kinds, small, to be looked at; and that each has a picture. */
async function things(browser, at, which) {
  const { p, push, shown } = await open(browser, at)
  const kinds = { gem: ['gem'], tool: ['tool', 'care', 'story'], food: ['food', 'drug'], rest: ['paper', 'card', 'hunt', 'thing', 'ammo'], arms: [] }[which]
  const few = { card: 16, hunt: 40, paper: 46 }
  const counts = {}
  const seen = new Set()
  const there = items.filter(([, kind, name]) => kinds.includes(kind) && !seen.has(name) && seen.add(name) && (counts[kind] = (counts[kind] ?? 0) + 1) <= (few[kind] ?? 999))
    .map(([hash, kind, name], i) => ({ id: 0, hash: parseInt(hash, 16), weapon: false, kind, name, n: 1, rounds: null }))
  const arms = which === 'arms' ? all.filter((_, i) => i % Math.ceil(all.length / 100) === 0).map((f, i) => ({ id: i + 1, hash: i + 1, weapon: true, kind: 'pistol', name: f.slice(8, 16), n: 1, rounds: 0, photo: f.slice(0, 16) })) : []
  await push({ push: 'loot', loot: null })
  await push({ push: 'stash', stash: { name: which, take: true, whole: true, me: [], there: [...there, ...arms] } })
  await push({ push: 'mode', mode: 'stash' })
  await p.addStyleTag({ content: '.sides{height:auto!important;grid-template-columns:0 1fr!important;gap:0!important}.sides section:first-child{visibility:hidden;padding:0!important}.sides ul{overflow:visible!important;grid-template-columns:repeat(14,1fr)!important}li{content-visibility:visible!important}' })
  await shown()
  const bare = await p.evaluate(() => [...document.querySelectorAll('li button')].filter((b) => !b.querySelector('img, svg.art, svg.arm')).map((b) => b.title))
  check(`${which}: each of ${there.length + arms.length} has a picture ${bare.slice(0, 5)}`, !bare.length)
  await p.setViewportSize({ width: 1920, height: 1500 })
  await p.locator('.sides section').nth(1).screenshot({ path: path.join(out, `${which}.png`) })
  await p.close()
}
main().catch((e) => {
  console.log('FAIL', String(e).split('\n')[0])
  process.exit(1)
})
