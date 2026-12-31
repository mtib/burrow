// This fork's "As a paste" in the Share dialog: a link to a paste site (https://github.com/topaz/paste)
// that carries the page's text itself, LZMA-compressed after the #. A browser never sends that part to a
// server, so nothing is uploaded and nothing can be taken back. The site is BURROW_PASTE_URL.
import { splitFrontmatter } from './fm.js'

// browsers stop at about 2 MB; chat and mail programs often much sooner
export const MAX_LINK = 2_000_000, LONG_LINK = 8000

let P = null
function loadLzma() {
  if (window.LZMA) return Promise.resolve(window.LZMA)
  return (P ||= new Promise((res, rej) => {
    const s = document.createElement('script')
    const fail = () => { P = null; s.remove(); rej(new Error('Couldn’t load the compressor.')) }
    s.src = new URL('./lzma-c.min.js', import.meta.url).href
    s.onload = () => (window.LZMA ? res(window.LZMA) : fail())
    s.onerror = fail
    document.head.append(s)
  }))
}

/** What goes in the paste: the page's Markdown, with its name as a heading unless it starts with it. */
export function pasteText(title, md) {
  const fm = splitFrontmatter(md) || '', body = md.slice(fm.length)
  const first = /^\s*#[ \t]+(.*?)[ \t]*$/m.exec(body)
  if (first && !body.slice(0, first.index).trim() && first[1] === title) return md
  return fm + '# ' + title + '\n\n' + body.replace(/^\s*\n/, '')
}

/** The link that opens `text` on the paste site at `site`. */
export async function pasteLink(site, text) {
  const lzma = await loadLzma()
  const bytes = await new Promise((res, rej) => lzma.compress(text, 1, (r, e) => (e || !r ? rej(new Error('Couldn’t compress this page.')) : res(r))))
  let bin = ''
  for (const b of bytes) bin += String.fromCharCode(b & 255) // they come signed
  return site + '#' + btoa(bin)
}

/** The dialog's section. `text`: a promise of the page's Markdown as saved. */
export function pasteSection({ el, fill, iconPlus, copyLink, toastErr }, { site, title, text }) {
  const about = 'The link holds the page’s text as it is now. Anyone who has it can read the text, and it can’t be revoked.'
  const out = el('div.links', {}, el('p.muted', { text: about }))
  const make = el('button.btn.small.new-link.new-paste', {
    type: 'button', onclick: async () => {
      make.disabled = true
      try {
        const link = await pasteLink(site, pasteText(title, await text()))
        if (link.length > MAX_LINK) throw new Error('This page is too long for a paste link.')
        const inp = el('input.link-url', { type: 'text', readOnly: true, value: link, 'aria-label': 'Paste link', onfocus: e => e.target.select() })
        const copy = el('button.btn.small', { type: 'button', text: 'Copy', onclick: () => copyLink(inp, copy) })
        fill(out, el('div.link', {},
          el('div.link-actions', {}, inp, copy, el('a.btn.small', { href: link, target: '_blank', rel: 'noopener noreferrer', text: 'Open' }))),
          el('p.muted', { text: about + (link.length > LONG_LINK ? ` It is ${link.length.toLocaleString()} characters long, which some chat and mail programs cut off.` : '') }))
        copyLink(inp, copy)
      } catch (e) { toastErr(e) }
      make.disabled = false
    },
  }, el('span', { html: iconPlus }), 'Paste link')
  return [el('h3', {}, el('span', { text: 'As a paste' }), make), out]
}
