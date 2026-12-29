// node tests/browser/shell.test.mjs: around the page: the sidebar, the theme, search and the switcher
import test, { after, before } from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { open, sleep, until } from './app.mjs'

let app
before(async () => {
  app = await open({ 'Sections.md': '# Plan\n\n- [ ] call Ann\n\n<details>\n<summary>More</summary>\n\ninside\n\n</details>\n', 'Alpha.md': 'the quick fox\n', 'Folder/Beta.md': 'a lazy dog\n' })
  await app.go('Alpha.md')
})
after(() => app?.close())

const width = () => app.ev(`document.querySelector('.side').getBoundingClientRect().width`)

test('the sidebar hides with its button and with the keyboard, and stays so after a reload', async () => {
  await app.click('.side-hide')
  assert.equal(await width(), 0)
  await app.load('#/Alpha.md'); await app.see(`!!document.querySelector('.bw-editor')`)
  assert.equal(await width(), 0)
  await app.shot('side-hidden')
  await app.click('.menu-btn')
  assert.equal(await width(), 260)
  await app.key('.', app.mod)
  assert.equal(await width(), 0)
  await app.key('.', app.mod)
  assert.equal(await width(), 260)
})

test('its edge drags wider, within limits, and is remembered; a double-click resets it', async () => {
  const drag = async by => {
    const g = await app.box('.side-grip'), x = g.x + g.w / 2
    await app.mouse('mouseMoved', x, 400, { buttons: 0 }); await app.mouse('mousePressed', x, 400)
    for (let i = 1; i <= 5; i++) await app.mouse('mouseMoved', x + by * i / 5, 400)
    await app.mouse('mouseReleased', x + by, 400); await sleep(50)
  }
  await drag(80)
  assert.equal(await width(), 340)
  await app.shot('side-wide')
  await app.load('#/Alpha.md'); await app.see(`!!document.querySelector('.bw-editor')`)
  assert.equal(await width(), 340)
  await drag(900)
  assert.equal(await width(), 480)
  const g = await app.box('.side-grip')
  for (const n of [1, 2]) for (const t of ['mousePressed', 'mouseReleased']) await app.mouse(t, g.x + 3, 400, { clickCount: n })
  await until(async () => await width() === 260)
})

test('search finds text in a page and opens it', async () => {
  await app.click('.search-btn')
  await app.see(`document.activeElement.matches('dialog input')`)
  await app.type('lazy')
  await app.see(`document.querySelector('dialog[open]').innerText.includes('Beta')`)
  await app.key('Enter')
  await app.see(`location.hash.startsWith('#/Folder/Beta.md')`)
})

test('Ctrl+K searches, also from inside the text; Ctrl+Shift+K and the toolbar’s button make a link', async () => {
  const searching = `document.activeElement.matches('dialog.sx[open] input')`, none = `!document.querySelector('dialog[open]')`
  await app.go('Alpha.md')
  await app.click('.bw-editor .bw-t')
  await app.key('k', app.mod)
  await app.see(searching)
  await app.key('Escape'); await app.key('Escape')
  await app.see(none)
  await app.key('f', app.mod + ' shift'); await sleep(200)
  assert.ok(await app.ev(none), 'upstream’s shortcut is gone')
  const picker = `!!document.querySelector('[placeholder="Paste a link or search pages"]')`
  await app.click('.bw-editor .bw-t')
  await app.key('k', app.mod + ' shift')
  await app.see(picker)
  assert.ok(await app.ev(none), 'not the search')
  await app.key('Escape')
  await app.see('!(' + picker + ')')
  await app.ev(`(() => { const t = document.querySelector('.bw-editor .bw-t'); t.focus(); getSelection().selectAllChildren(t) })()`)
  await app.see(`!!document.querySelector('.fmtbar')?.checkVisibility()`)
  await app.click('.fmtbar [aria-label^="Link"], .fmtbar [title^="Link"]')
  await app.see(picker)
  assert.ok(await app.ev(none), 'not the search')
  await app.key('Escape')
})

test('the switcher jumps to a page by a few of its letters', async () => {
  await app.key('p', app.mod)
  await app.see(`document.activeElement.matches('dialog input')`)
  await app.type('alp'); await sleep(200)
  await app.key('Enter')
  await app.see(`location.hash === '#/Alpha.md'`)
})

test('always dark and in this fork’s look, whatever the system or an upstream setting says, also in styles loaded later', async () => {
  const style = (sel, p) => app.ev(`getComputedStyle(document.querySelector('${sel}'))['${p}']`)
  await app.scheme('light')
  await app.ev(`localStorage.setItem('burrow:theme', 'light')`)
  await app.load('#/Alpha.md'); await app.see(`!!document.querySelector('.bw-editor')`)
  assert.equal(await style('body', 'backgroundColor'), 'rgb(0, 0, 0)')
  assert.match(await style('body', 'fontFamily'), /^JBM/)
  assert.ok(await app.ev(`document.fonts.load('700 14px JBM').then(f => f.length > 0)`), 'the font is served')
  await app.click('.acct-btn')
  await app.see(`!!document.querySelector('.set-card')`)
  assert.equal(await app.ev(`document.querySelector('.cm-btn').offsetParent`), null, 'no Comments button in Settings')
  assert.equal(await app.ev(`document.querySelector('input[name=theme]')`), null, 'no theme to pick')
  assert.equal(await style('.set-card', 'borderRadius'), '0px')
  await app.shot('omarchy-settings')
  await app.load('#/Alpha.md'); await app.see(`!!document.querySelector('.bw-editor')`)
  await app.click('.hist-btn')
  await app.see(`getComputedStyle(document.documentElement).getPropertyValue('--hp-add-fg').trim() === '#f2f2f2'`)
  await app.ev(`localStorage.removeItem('burrow:theme')`)
  await app.scheme('dark')
})

test('the trash has no Comments button either', async () => {
  await app.go('Alpha.md')
  await app.ev(`[...document.querySelectorAll('.side-btn')].find(b => b.textContent.startsWith('Trash')).click()`)
  await app.see(`!document.querySelector('.trash-host').hidden`)
  assert.equal(await app.ev(`document.querySelector('.cm-btn').offsetParent`), null)
})

test('an open comments panel follows to the next page', async () => {
  await app.go('Alpha.md')
  await app.see(`document.querySelector('.cm-btn').offsetParent`)
  await app.ev(`fetch('/api/comments', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ path: 'Folder/Beta.md', op: 'new', quote: 'lazy', prefix: 'a ', suffix: ' dog', text: 'Is it?' }) }).then(r => r.text())`)
  await app.click('.cm-btn')
  await app.see(`!!document.querySelector('.cm .cm-list')`)
  await app.go('Folder/Beta.md')
  await app.see(`document.querySelector('.cm')?.innerText.includes('Is it?')`)
  await app.shot('comments')
})

test('hovering a block scrolled under the top bar puts nothing on the bar', async () => {
  const long = '\n' + 'line\n\n'.repeat(40)
  app.write('Long.md', 'First words\n' + long + '| a | b |\n| - | - |\n' + '| 1 | 2 |\n'.repeat(12) + long + '```js\n' + 'x = 1\n'.repeat(12) + '```\n' + long + '> [!note] Title\n> ' + 'text '.repeat(400) + '\n' + long)
  await app.load('#/Long.md'); await app.see(`!!document.querySelector('.bw-table-box')`)
  const bar = await app.box('.top')
  const onBar = () => app.ev(`[...Array(140).keys()].flatMap(i => [4, 14, 24, 34, 44].map(y => document.elementFromPoint(${bar.x} + i * ${bar.w} / 140, y))).filter(n => n && !n.closest('.top, .side')).map(n => n.className).join()`)
  for (const sel of ['.bw-table-box', '.bw-code-body', '.bw-co-head']) {
    await app.ev(`(() => { const s = document.querySelector('.scroll'), b = document.querySelector('${sel}').getBoundingClientRect(); s.scrollTop += b.top - s.getBoundingClientRect().top + 24 })()`)
    await sleep(100)
    for (const y of [4, 20, 60]) {
      await app.mouse('mouseMoved', bar.x + bar.w / 2, bar.y + bar.h + y + 1, { buttons: 0 }); await app.mouse('mouseMoved', bar.x + bar.w / 2 - 30, bar.y + bar.h + y, { buttons: 0 }); await sleep(250)
      assert.equal(await onBar(), '', sel + ' ' + y)
    }
    await app.shot('bar' + sel)
  }
  await app.ev(`document.querySelector('.scroll').scrollTop = 0`); await sleep(100)
  const p = await app.box('.bw-t')
  await app.mouse('mouseMoved', p.x + 20, p.y + 10, { buttons: 0 })
  await app.see(`!document.querySelector('.bw-handle').hidden`)
})

test('one ⋯ in the sidebar has everything that isn’t a new page', async () => {
  assert.equal(await app.ev(`document.querySelectorAll('.brand .brand-more').length`), 0)
  await app.click('.side-more')
  assert.equal(await app.ev(`[...document.querySelectorAll('.menu .menu-item')].map(n => n.textContent).join(', ')`), 'New folder, New database, New journal, Link from another buwu, Export all notes (.zip)')
  await app.shot('side-menu')
  await app.key('Escape')
})

// what a screen reader is told, beyond the names of buttons
test('the sidebar is a tree with one current page, and opening a page is announced', async () => {
  await app.go('Alpha.md'); await app.go('Sections.md')
  await app.see(`document.querySelector('.say')?.textContent === 'Sections'`)
  const rows = await app.ev(`[...document.querySelectorAll('.tree [role=tree] > [role=treeitem]')].map(r => [r.getAttribute('aria-label'), r.getAttribute('aria-level'), r.getAttribute('aria-current')].join(' '))`)
  assert.ok(rows.includes('Folder 1 ') && rows.includes('Sections 1 page'), rows.join(', '))
  assert.equal(rows.filter(r => r.endsWith('page')).length, 1, rows.join(', '))
})

test('headings are headings; a task and a toggle are called by their text', async () => {
  const name = sel => app.ev(`(() => { const x = document.querySelector('${sel}'); return document.getElementById(x.getAttribute('aria-labelledby')).textContent })()`)
  assert.equal(await app.ev(`document.querySelector('.bw-editor [role=heading][aria-level="1"]').textContent`), 'Plan')
  assert.equal(await name('.bw-check'), 'call Ann')
  assert.equal(await name('.bw-tog'), 'More')
  await app.caretAfter('Ann'); await app.type(' today')
  assert.equal(await name('.bw-check'), 'call Ann today')
})

test('Settings tells about backups, and makes one', async () => {
  const card = `document.querySelector('.set-panel .set-sec')`
  await app.stop(); await app.start({ BURROW_BACKUP_DIR: 'off' })
  await app.load('#/.settings/about')
  await app.see(`/Off. buwu saves/.test(${card}?.textContent)`)
  await app.shot('backup-off')
  const dir = path.join(app.tmp, 'copies')
  await app.stop(); await app.start({ BURROW_BACKUP_DIR: dir })
  await app.load('#/.settings/about')
  await app.see(`/The last backup failed. The folder .* doesn’t exist/.test(${card}?.textContent)`)
  await app.shot('backup-failed')
  await app.click('.side [aria-label^=Inbox]')
  await app.see(`/The backup failed/.test(document.querySelector('.ib-row')?.textContent)`)
  await app.shot('backup-inbox')
  await app.key('Escape')
  fs.mkdirSync(dir)
  await app.ev(`${card}.querySelector('button').click()`)
  await app.see(`/Last backupToday/.test(${card}?.textContent) && !/failed/.test(${card}.textContent)`)
  await app.shot('backup-done')
  assert.equal(fs.readdirSync(dir).length, 1)
})

test('nothing threw in the page', () => assert.deepEqual(app.errors, []))
