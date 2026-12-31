// node tests/browser/hover.test.mjs: every text and icon can be read whatever the mouse is over, or has the focus
// (see readable.mjs). A new menu or screen needs a step here. `node tests/browser/hover.test.mjs page` runs one part.
import test from 'node:test'
import assert from 'node:assert/strict'
import { open, sleep } from './app.mjs'
import { reader } from './readable.mjs'
import { FG_HEX, BG_HEX } from '../../web/md.js'

const COL = Object.entries(FG_HEX).map(([n, c]) => `<span style="color: ${c}">${n}</span> [<span style="color: ${c}">${n} link</span>](https://z.example)`).concat(Object.entries(BG_HEX).map(([n, c]) => `<mark style="background: ${c}">${n}</mark> [<mark style="background: ${c}">${n} link</mark>](https://z.example)`)).join(' ')
const files = {
  'Trips/Trips.base': 'filters:\n  and:\n    - file.inFolder("Trips")\n    - file.ext == "md"\nproperties:\n  note.status:\n    type: select\n  note.tags:\n    type: multiselect\n  note.when:\n    type: date\n  note.done:\n    type: checkbox\n  note.link:\n    type: url\nviews:\n  - type: table\n    name: All\n    order:\n      - file.name\n      - status\n      - tags\n      - days\n      - when\n      - done\n      - link\n  - type: cards\n    name: Cards\n    order:\n      - file.name\n      - status\n      - tags\n      - when\n      - link\n  - type: list\n    name: List\n    order:\n      - file.name\n      - status\n  - type: table\n    name: Grouped\n    groupBy:\n      property: note.status\n      direction: ASC\n    order:\n      - file.name\n      - days\n',
  'Trips/Rome.md': '---\nstatus: planned\ntags: [food, sun]\ndays: 4\nwhen: 2027-01-04\ndone: true\nlink: https://example.com/rome\n---\nPasta\n',
  'Trips/Oslo.md': '---\nstatus: done\ntags: [snow]\ndays: 2\nwhen: 2027-02-04\ndone: false\n---\n',
  'Trips/Lima.md': '---\nstatus: planned\ndays: 12\n---\n',
  'Plans/Summer.md': 'Go to the *lake*\n', 'Plans/Winter.md': 'Ski\n', 'Plans/Deep/Down.md': 'x\n',
  'Contacts.md': 'Ann 123 ^ann\n\nother\n', 'data.csv': 'a,b\n1,2\n', 'pic.svg': '<svg xmlns="http://www.w3.org/2000/svg" width="90" height="60"><rect width="90" height="60" fill="#888"/></svg>',
  'Tables.md': '# Money\n\n| Item | Qty | Price |\n| - | - | - |\n| Milk | 2 | =B2*3 |\n| [x] Bread | 3 | =SUM(B2:B3) |\n\nafter\n',
  'Page.md': '---\ntags: [one, two]\nstatus: draft\ndate: 2027-01-02\ndone: true\ncount: 3\nurl: https://example.com\n---\n# Heading\n\nSome **bold** *text* with `code`, ==marked==, ~~gone~~, #tag, [[Contacts]], [[Nowhere]], [site](https://example.com) and $a^2$.\n\n## Second\n\n- one\n- two\n  - deeper\n\n1. first\n\n- [ ] todo 📅 2020-12-10\n- [ ] later 📅 2099-12-10 ⏰ 2099-12-10 09:00\n- [x] finished\n\n> a quote\n\n' +
    ['note', 'tip', 'important', 'warning', 'caution'].map(c => `> [!${c}]- Title ${c}\n> text in it with \`code\` and [[Contacts]]\n`).join('\n') +
    '\n```js\n// comment\nconst a = "text" + 1\nfunction go(x) { return new Map([x]) }\n```\n\n$$\nx = y^2\n$$\n\n![[Contacts#^ann]]\n\n![[Contacts]]\n\n![[pic.svg]]\n\n![[data.csv]]\n\n---\n\nLinks: [**bold**](https://a.example), [`code`](https://b.example), [==mark==](https://c.example), **[in bold](https://d.example)**, ==[in mark](https://e.example)==, [*it* ~~s~~](https://f.example), [[Contacts|`page`]].\n\n### [Head](https://g.example)\n\n> [!warning] [Call **out**](https://h.example)\n> [in **it**](https://i.example)\n\n| [cell **b**](https://j.example) | b |\n| - | - |\n| [`c`](https://k.example) | 1 |\n\n' + COL + '\n\nThe end\n',
}

const PARTS = {
  async page({ step, menu, app, hash }) {
    await app.stop(); await app.start({ BURROW_PASTE_URL: 'https://paste.example' }); await app.load()
    await hash('#/Page.md'); await step('page')
    for (const s of ['.bw-callout', '.bw-code', '.bw-mathb', '.bw-emb-sync', '.bw-table']) await step('page at ' + s, () => app.ev(`document.querySelector('.bw-editor ${s}').scrollIntoView()`))
    for (const s of ['.bw-co-icon', '.bw-code-lang', 'button.bw-prop-ic', '.bw-prop-add', '.bw-chip-add', '.page-btn', '.help']) await menu(s)
    await step('share', '.share-btn'); await step('new link', 'dialog[open] .new-link')
    await step('paste link', 'dialog[open] .new-paste')
  },
  async editor({ step, menu, app, hash, esc }) {
    const typed = (name, text) => step(name, async () => { await app.caretAfter('The end'); await app.key('Enter'); await app.type(text); await sleep(400) }).then(esc)
    await hash('#/Page.md')
    await step('format bar', async () => { await app.caretAfter('Some '); for (let i = 0; i < 6; i++) await app.key('ArrowRight', 'shift'); await sleep(300) })
    await menu('.fmtbar-color'); await esc()
    await typed('slash menu', '/'); await typed('link picker', '[[Co')
    await step('block menu', async () => { const b = await app.box('.bw-editor .bw-t'); await app.mouse('mouseMoved', b.x + 5, b.y + 5, { buttons: 0 }); await sleep(200); await app.click('.bw-handle') }); await esc()
    await step('link', async () => { const b = await app.box('.bw-editor a', 'site'); await app.mouse('mouseMoved', b.x + 5, b.y + 5, { buttons: 0 }); await sleep(900) }); await esc()
    await menu('.md-date')
    await hash('#/Tables.md'); await step('tables')
    await step('cell', '.bw-cell[data-r="1"][data-c="1"]')
    await step('table menu', '.bw-tmenu-btn'); await step('number format', '.bw-tmenu .menu-item', 'Format'); await esc(); await esc()
    await step('formula', async () => { await app.click('.bw-cell[data-r="1"][data-c="1"]'); await app.key('a', app.mod); await app.type('=SU') }); await esc()
    await step('column letters', '.bw-cell[data-r="1"][data-c="2"]'); await step('column', '.bw-fx-col')
  },
  async database({ step, menu, app, hash, esc }) {
    await hash('#/Trips/Trips.base'); await step('table')
    await step('view options', '.bv-more'); await step('filter', '.bv-pop button', 'Filter'); await esc(); await esc()
    await app.click('.bv-more'); await step('properties', '.bv-pop button', 'Properties'); await esc(); await esc()
    for (const s of ['.bv-tab-more', '.bv-tab-add', '.bv-new-more']) await menu(s)
    for (const v of ['Cards', 'List', 'Grouped']) await step(v, '.bv-tab', v)
  },
  async cells({ step, menu, app, hash, esc }) {
    await hash('#/Trips/Trips.base'); await menu('.bv-th', 'status')
    for (const t of ['Calculate', 'Rename', 'Relation', 'Formula', 'Insert column right']) { await app.click('.bv-th', { text: 'days' }); await step(t, '.bv-pop button', t); await esc(); await esc() }
    await step('row menu', () => app.ev(`document.querySelector('.bv-row-more').click()`)); await esc()
    const cell = n => `.bv-table tr[data-path="Trips/Rome.md"] td:nth-child(${n})`
    await step('select', cell(2)); await step('option', () => app.ev(`document.querySelector('.bv-opt-more').click()`)); await esc(); await esc()
    await menu(cell(3)); await menu(cell(5))
  },
  async around({ step, menu, app, hash, esc, sees }) {
    await hash('#/Plans/Summer.md'); await step('sidebar')
    await step('page menu', () => app.ev(`document.querySelector('.row .more').click()`)); await esc()
    await menu('.side-more')
    const search = async () => { await app.key('k', app.mod); await sleep(300); await app.type('te'); await sleep(500) }
    await step('search', search)
    for (const i of [0, 1, 2]) { await step('search filter ' + i, () => app.ev(`document.querySelectorAll('.sx-fbtn')[${i}].click()`)); await esc(); if (!await sees('dialog[open]')) await search() }
    while (await sees('dialog[open]')) await esc()
    await step('switcher', async () => { await app.key('p', app.mod); await sleep(300); await app.type('s'); await sleep(200) }); await esc()
    await step('selected pages', async () => { for (const p of ['Contacts.md', 'Tables.md']) { const b = await app.box(`.row[data-path="${p}"]`); for (const k of ['mousePressed', 'mouseReleased']) await app.mouse(k, b.x + 60, b.y + 10, { modifiers: process.platform === 'darwin' ? 4 : 2 }) } })
    await step('move', '.sel-bar button', 'Move'); await esc()
    await step('deleted', '.sel-bar button', 'Trash'); if (await sees('dialog[open]')) await app.key('Enter')
    await step('trash', '.side-foot .side-btn', 'Trash'); await step('trashed page', '.tr-row')
    await hash('#/.settings')
    for (const s of ['Profile', 'Claude', 'Users', 'Connected', 'About']) await step('settings, ' + s, '.set-tab', s)
    await app.ev(`fetch('/api/logout', { method: 'POST' })`); await app.nav(app.base); await sleep(800); await step('login')
  },
  async people({ step, menu, app, hash, esc, ask }) {
    const post = (u, b) => ask('POST', u, b)
    await post('/api/users', { username: 'maja', name: 'Maja Novak', password: 'maja-pass-1' }); await post('/api/users', { username: 'ben', name: 'Ben', password: 'ben-pass-12' })
    await post('/api/shares', { to_username: 'maja', perm: 'edit', items: [{ path: 'Page.md', perm: 'edit' }] })
    await post('/api/shares', { path: 'Plans/Summer.md', perm: 'read', password: 'link-pass' }); await post('/api/claude', { op: 'create', name: 'Laptop', write: true })
    await post('/api/comments', { path: 'Page.md', op: 'new', quote: 'The end', prefix: '', suffix: '', text: 'Is it, @maja?' })
    await post('/api/folder', { path: 'Locked' }); await post('/api/lock', { path: 'Locked', password: 'folder-pass' }); await ask('PUT', '/api/favorites', { paths: ['Page.md', 'Plans'] })
    await app.load(); await hash('#/Page.md')
    await step('sidebar with everything'); await menu('.row', 'Locked'); await hash('#/Page.md')
    await step('comments', '.cm-btn'); await step('comment', '.cm-card'); await step('delete a comment', () => app.ev(`document.querySelector('.cm-tool').click()`)); await esc()
    await app.click('.cm-btn')
    // an inbox with something of each kind in it
    await app.ev(`{ const real = window.fetch, items = ['mention', 'comment', 'reminder', 'share', 'backup'].map((kind, i) => ({ id: 'n' + i, kind, who: 'Maja', title: 'Page', page: 'Page.md', text: 'some text', at: Date.now(), read: i > 2 }))
      window.fetch = (u, o) => (String(u).includes('/api/inbox') ? Promise.resolve(Response.json({ items, unread: 3 })) : real(u, o)) }`)
    await step('inbox', '.side [aria-label^=Inbox]'); await app.see(`document.querySelectorAll('.ib-row').length === 5`); await esc()
    await step('mention', async () => { await app.caretAfter('The end'); await app.key('Enter'); await app.type('@'); await sleep(400) }); await esc()
    await step('share', '.share-btn'); await step('access', 'dialog[open] .person .dd'); await esc()
    await step('add someone', async () => { await app.click('dialog[open] .ap-input'); await app.type('b'); await sleep(400) }); for (let i = 0; i < 3; i++) await esc()
    await step('sharing', '.side-btn', 'Sharing'); for (let i = 0; i < 2; i++) await esc()
  },
  async accounts({ step, menu, app, hash, ask }) {
    await ask('POST', '/api/users', { username: 'maja', name: 'Maja Novak', password: 'maja-pass-1' }); await ask('POST', '/api/claude', { op: 'create', name: 'Laptop', write: true })
    await hash('#/Page.md'); await app.caretAfter('The end'); await app.type(' now'); await sleep(1500)
    await hash('#/.settings')
    for (const s of ['Users', 'Claude']) { await step(s, '.set-tab', s); await menu('.set-more') }
    await hash('#/Page.md'); await step('history', '.hist-btn'); await step('an earlier version', '.hp-item[data-id], .hp-list .hp-item:last-of-type')
  },
  async phone({ step, menu, app, hash, esc }) {
    await hash('#/Page.md'); await step('page')
    await menu('.page-btn')
    await step('sidebar', '.menu-btn'); await app.ev(`document.querySelector('.scrim')?.click()`); await sleep(300)
    await hash('#/Trips/Trips.base'); await step('table'); await step('cards', '.bv-tab', 'Cards')
    await hash('#/Page.md'); await step('keyboard bar', '.bw-editor .bw-t')
    await hash('#/.settings'); await step('settings')
  },
  // the system may say light: this look stays dark, and so must every colour in it
  async light({ step, menu, app, hash }) {
    await hash('#/Page.md'); await step('page'); await menu('.share-btn')
    await hash('#/Trips/Trips.base'); await step('table')
  },
}

async function run(part) {
  const app = await open(files, { mobile: part === 'phone', dark: part !== 'light' }), r = reader(app)
  const hash = async h => { await app.ev(`location.hash = ${JSON.stringify(h)}`); await sleep(500) }
  const sees = s => app.ev(`[...document.querySelectorAll(${JSON.stringify(s)})].some(n => n.checkVisibility())`)
  const esc = async () => { await app.key('Escape'); await sleep(80) }
  const ask = (method, u, b) => app.ev(`fetch(${JSON.stringify(u)}, { method: '${method}', headers: { 'content-type': 'application/json' }, body: ${JSON.stringify(JSON.stringify(b))} }).then(r => { if (!r.ok) throw new Error('${u} ' + r.status) })`)
  // `act`: what to click, or a function. Then everything on the screen
  const step = async (name, act, text) => {
    try { await (typeof act === 'string' ? app.click(act, { text }) : act?.()) } catch (e) { throw new Error(`${part}, ${name}: ${e.message}`) }
    await sleep(150); await r.sweep(name); await app.shot(`hover-${part}-${name.replace(/\W+/g, '_')}`)
  }
  const menu = (sel, text) => step(sel, sel, text).then(esc)
  try { await PARTS[part]({ app, hash, sees, esc, ask, step, menu }) } finally { await app.close() }
  assert.deepEqual(r.found(), [])
}

const only = Object.keys(PARTS).filter(p => process.argv.includes(p))
test('everything can be read, whatever the mouse is over', { concurrency: 5 }, t =>
  Promise.all((only.length ? only : Object.keys(PARTS)).map(p => t.test(p, () => run(p)))))
