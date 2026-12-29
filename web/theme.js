// This fork is dark only. The upstream styles follow the system's theme (@media (prefers-color-scheme: dark)),
// so those rules are switched on whatever the system says; omarchy.css goes on top. Loaded before the page is
// first drawn (a plain script, not a module). Upstream's choice of theme (burrow:theme) is ignored, not deleted.
(() => {
  const DARK = 'prefers-color-scheme: dark'
  const apply = () => {
    for (const s of document.styleSheets) {
      let list = []
      try { list = s.cssRules } catch {} // another origin's, or not loaded yet
      for (const r of list) if (r.media?.mediaText.includes(DARK)) r.media.mediaText = 'all'
    }
  }
  window.burrowTheme = { get: () => 'dark', set() {}, dark: () => true }
  // stylesheets loaded later (search, settings, history…)
  document.addEventListener('load', e => { if (e.target.nodeName === 'LINK') apply() }, true)
  apply()
})()
