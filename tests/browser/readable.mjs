// Can everything on the screen be read, whatever the mouse is over? `sweep` moves a real mouse over one of each
// kind of thing that shows and measures every text and icon against what is really behind it.

// Runs in the page: what is too close to its background, as { "what": ratio }
function measure() {
  const cv = measure.cv ||= Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d', { willReadFrequently: true })
  const cache = measure.cache ||= new Map()
  const rgba = s => {
    if (!cache.has(s)) { cv.clearRect(0, 0, 1, 1); cv.fillStyle = '#000'; cv.fillStyle = s; cv.fillRect(0, 0, 1, 1); const d = cv.getImageData(0, 0, 1, 1).data; cache.set(s, [d[0], d[1], d[2], d[3] / 255]) }
    return cache.get(s)
  }
  const over = (a, b, o = 1) => a.slice(0, 3).map((c, i) => c * a[3] * o + b[i] * (1 - a[3] * o)).concat(1)
  const lum = c => c.slice(0, 3).map(v => v / 255).map(v => (v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4)).reduce((s, v, i) => s + v * [.2126, .7152, .0722][i], 0)
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + .05) / (y + .05) }
  const seen = new Map(), out = {}
  // behind an element: its own background over its ancestors', and how opaque it all is
  const behind = el => {
    if (!el || el === document) return { bg: [0, 0, 0, 1], o: 1 }
    if (seen.has(el)) return seen.get(el)
    const s = getComputedStyle(el), up = behind(el.parentElement), o = up.o * +s.opacity
    let bg = up.bg
    if (s.backgroundColor !== 'rgba(0, 0, 0, 0)') bg = over(rgba(s.backgroundColor), bg, +s.opacity)
    const g = /^linear-gradient\((?:[^,(]+deg, |to \w+, )?((?:rgba?|color)\([^)]*\)|#\w+)/.exec(s.backgroundImage)
    if (g && s.webkitBackgroundClip !== 'text') bg = over(rgba(g[1]), bg, +s.opacity)
    const r = { bg, o, s, photo: up.photo || /url\(/.test(s.backgroundImage) && s.backgroundSize === 'cover' }
    seen.set(el, r); return r
  }
  const check = (el, color, what, min) => {
    const { bg, o, photo } = behind(el)
    if (photo || o < .1) return
    const c = rgba(color); if (!c[3]) return
    const r = ratio(over(c, bg, o), bg)
    if (r < min) { const k = `${sig(el)}${what}`; if (!(out[k] <= r)) out[k] = +r.toFixed(2) }
  }
  for (const el of document.body.querySelectorAll('*')) {
    const at = el.getBoundingClientRect()
    if (!at.width || !at.height || at.bottom < 0 || at.top > innerHeight || el.closest('[disabled], [aria-disabled=true], .mermaid, .bw-mermaid, script, style')) continue
    const { s } = behind(el)
    if (s.visibility !== 'visible') continue
    if (el instanceof SVGElement) {
      if (el.tagName === 'svg' || el.tagName === 'g' || !el.getBBox || el.closest('.logo, defs')) continue
      if (el.namespaceURI && el.closest('svg').getBoundingClientRect().width > 48) continue // a drawing, not an icon
      if (s.stroke !== 'none') check(el.closest('svg'), s.stroke, ' icon', 3)
      else if (s.fill !== 'none') check(el.closest('svg'), s.fill, ' icon', 3)
      continue
    }
    if ([...el.childNodes].some(n => n.nodeType === 3 && n.data.trim())) check(el, s.webkitTextFillColor, '', 4.5)
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName) && !/checkbox|radio|file|color/.test(el.type)) {
      if (el.value) check(el, s.color, ' value', 4.5)
      else if (el.placeholder) check(el, getComputedStyle(el, '::placeholder').color, ' placeholder', 3)
    }
    for (const p of ['::before', '::after']) {
      const q = getComputedStyle(el, p)
      if (q.content === 'none' || q.content === 'normal' || q.display === 'none' || +q.opacity < .1) continue
      if (/^"\s*[^"\s]/.test(q.content) || /^attr/.test(q.content)) check(el, q.color, p, q.position === 'absolute' ? 3 : 4.5)
      else if (q.maskImage !== 'none') check(el, q.backgroundColor, p + ' icon', 3)
      else if (/switch/.test(el.className)) check(el, q.backgroundColor, p + ' knob', 3)
    }
    if (s.maskImage !== 'none' && !/gradient/.test(s.maskImage)) { const c = s.backgroundColor, up = behind(el.parentElement); if (ratio(over(rgba(c), up.bg, up.o), up.bg) < 3) out[sig(el) + ' mask'] = 1 }
  }
  return out
  function sig(el) {
    const one = n => n.tagName.toLowerCase() + [...n.classList].map(c => '.' + c).join('') + ['selected', 'expanded', 'pressed', 'checked', 'current'].map(a => (n.getAttribute('aria-' + a) ? `[${a}=${n.getAttribute('aria-' + a)}]` : '')).join('')
    return (el.parentElement ? one(el.parentElement) + ' > ' : '') + one(el)
  }
}

// One point on each kind of thing: { x, y, k }
function kinds() {
  const out = [], done = window.__kinds ||= new Set()
  const one = n => n.tagName + [...n.classList].join('.') + [...n.attributes].filter(a => /^aria-(sel|exp|pre|che|cur)/.test(a.name)).map(a => a.name + a.value).join()
  const top = [...document.querySelectorAll('dialog[open]')].at(-1)
  for (const el of (top || document.body).querySelectorAll('*')) {
    if (el instanceof SVGElement && el.tagName !== 'svg' || el.closest('.hl, [class^=hl-], svg svg')) continue
    const r = el.getBoundingClientRect(); if (!r.width || !r.height) continue
    const x = Math.min(r.x + r.width / 2, innerWidth - 2), y = Math.min(r.y + r.height / 2, innerHeight - 2)
    if (x < 1 || y < 1) continue
    const hit = document.elementFromPoint(x, y)
    if (!hit || hit !== el && !el.contains(hit)) continue
    const k = [el, el.parentElement, el.closest('.row, button, li, tr, [role]')].map(n => (n ? one(n) : '')).join(' < ')
    if (done.has(k)) continue
    done.add(k); out.push({ x, y, k: one(el) })
  }
  return out
}

export function reader(app) {
  const found = new Map()
  const note = (where, bad) => { for (const k in bad) if (!found.has(k)) found.set(k, `${bad[k]}  ${k}   (${where})`) }
  const ready = () => app.ev(`(() => {
    if (!window.__measure) { window.__measure = ${measure}; window.__kindsOf = ${kinds} }
    if (!document.querySelector('#still')) { const s = document.createElement('style'); s.id = 'still'; s.textContent = 'html:root *, html:root *::before, html:root *::after { transition: none !important; animation: none !important; caret-color: transparent }'; document.head.append(s) }
  })()`)
  const look = async where => { await ready(); note(where, await app.ev('__measure()')) }
  // the mouse over everything, then the keyboard's focus on everything
  const sweep = async (where, { focus = true } = {}) => {
    await app.mouse('mouseMoved', 1, 1, { buttons: 0 })
    await look(where)
    const pts = await app.ev('__kindsOf()')
    for (const p of pts) {
      await app.mouse('mouseMoved', p.x, p.y, { buttons: 0 })
      note(`${where}, mouse over ${p.k}`, await app.ev('__measure()'))
    }
    await app.mouse('mouseMoved', 1, 1, { buttons: 0 })
    if (focus) {
      await app.key('Shift')
      note(`${where}, focus`, await app.ev(`(() => {
        const all = {}, was = document.activeElement, done = new Set(), top = [...document.querySelectorAll('dialog[open]')].at(-1) || document
        for (const el of top.querySelectorAll('button, a[href], input, select, textarea, [tabindex]')) {
          const k = el.tagName + el.className + el.getAttribute('aria-selected') + el.getAttribute('aria-expanded'); if (done.has(k) || !el.checkVisibility()) continue
          done.add(k); el.focus({ preventScroll: true }); const m = __measure(); for (const i in m) all[i] ??= m[i]
        }
        was?.focus?.({ preventScroll: true }); return all })()`))
    }
    return pts.length
  }
  return { look, sweep, found: () => [...found.values()].sort((a, b) => parseFloat(a) - parseFloat(b)) }
}
