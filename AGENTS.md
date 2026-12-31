# buwu

A personal fork of [panopticonism/burrow](https://github.com/panopticonism/burrow), a self-hosted Markdown notes app (Rust, with the frontend embedded). It **stays up to date with upstream** and adds a few personal preferences on top. It is not meant to go its own way: features and fixes that others would want belong upstream.

This repository is public. No notes, host names, addresses or other deployment details in commits, tests or screenshots.

## Branches

- `main`: upstream's `main`, unchanged. Never commit to it.
- `omarchy`: the fork. All our work, and what gets built and deployed.
- Remotes: `origin` is the fork, `upstream` is panopticonism/burrow.

## What is different from upstream

| Preference | Where it lives |
|---|---|
| The look: black, JetBrains Mono, square corners, hairlines, one orange accent, always dark | `web/omarchy.css`, loaded last; `web/theme.js` (no light theme, so Settings has no theme choice); `MERMAID_OMARCHY` in `web/editor.js`; the fonts in `web/vendor/jbm-*` |
| The name: "buwu" wherever people read "Burrow" | `src/buwu.rs`, applied by `build.rs` to the embedded web files and by the server to its messages |
| The icon: a bunny with a uwu face | `web/icons/icon.svg` (then run `scripts/icons.mjs`), and the same drawing as `LOGO` in `web/dom.js` |
| Ctrl+K (⌘K) opens search, instead of Ctrl+Shift+F; a link is Ctrl+Shift+K | the key handler and `KEYS` / `NAV_KEYS` in `web/app.js`, the link button in `web/fmtbar.js`, the hint in `web/switcher.js`, `docs/guide.md` |
| No glyph separators such as " · " in the UI: commas, parentheses or separate lines | small edits in `web/*.js`, the reminder title in `src/notify.rs` |
| An app can keep folders of its own here: `POST /api/sync` with a connection token, sharing a folder with everyone, keeping every version (`BURROW_HISTORY_ALL`), links written from the folder's root | `src/sync.rs` and `src/sync_tests.rs`; small hooks in `src/api.rs` (`move_real`), `src/auth.rs` (`grants_to`), `src/history.rs`, `src/mcp/conn.rs`, `src/main.rs`, `src/shares*.rs`, `src/trash.rs`; `resolveAppLink` in `web/pagelinks.js`. Its pages are shown by their heading, without the properties it keeps for itself: `dress` in `src/sync.rs`, `titled` and `hidden` in `web/app.js`, `web/editor-props.js` |
| **As a paste** in the Share dialog: a link to a [paste](https://github.com/topaz/paste) site with the page's text in it, when `BURROW_PASTE_URL` is set | `web/paste.js`, `web/vendor/lzma-c.min.js.gz`; hooks in `web/share.js`, `savedText` in `web/app.js`, `PASTE_URL` in `src/users_api.rs` |
| Notifications also work in Chromium builds that get Google's staging push server (`jmt17.google.com`) | `SERVICES` in `src/push.rs`; drop it once upstream has it |

Keep the list short and this table current.

## Rules

- **Stay compatible with upstream of the same version.** The API, the MCP tools, the pairing protocol and the files on disk must not change: it has to be possible to swap the upstream binary in and back on the same notes folder. What we add (`/api/sync`, shares with `"everyone"`) upstream's binary ignores: the app can't write and those folders aren't shared until ours is back, and nothing is lost.
- **Keep the diff small.** Prefer a file of our own (`omarchy.css`, `buwu.rs`) to editing upstream's. Don't reformat or tidy upstream code.
- **Write "Burrow" in the sources**, as upstream does; the build renames it. Only the capitalised word is display text. The lowercase `burrow` is in `.burrow/`, headers, cookies, tokens, page comments (`<!-- burrow:wide -->`), environment variables and `burrow-pair:` invites, and has to stay.
- `'Burrow'` in a comparison is the name a server without an owner name sends to others, so `src/buwu.rs` leaves it alone.
- Styles go in `web/omarchy.css`, inside its `@media screen { html:root { … } }`, which outranks upstream's rules. Printing keeps upstream's look.
- **Hover, open and selected are an inverted block, and nothing in it may be black on black or white on white.** A new control that should invert goes in the big selector list in `omarchy.css`, which also turns the colour tokens round; a box inside it with its own background needs its own rule there. `tests/browser/hover.test.mjs` moves the mouse over everything and measures the contrast: give new menus and screens a step in it.

## Taking in an upstream release

1. Read the release notes: some versions have migrations.
2. `git fetch upstream --tags`, then fast-forward `main` to `upstream/main` and push it.
3. On `omarchy`, `git merge vX.Y.Z` (the release tag). Merge, don't rebase: the branch is published. In a conflict take upstream's version and put our small change back on top.
4. If the number of assets changed, the array length in `src/assets.rs` is upstream's plus our 5.
5. Look for new " · " separators in `web/*.js` and for new screens that `omarchy.css` doesn't cover yet.
6. Run all the checks below and look at the app, on a desktop and a phone width.

## Checks

```sh
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --locked            # the browser tests run this binary
for t in tests/*.test.mjs tests/server/*.test.mjs tests/browser/*.test.mjs; do CHROME=/path/to/chromium node "$t" || echo "FAILED $t"; done
```

`tests/highlight.test.mjs` and `tests/history.test.mjs` have time limits that a slow laptop misses by a hair, on upstream's code too.

## Releases

Images are tagged `<upstream version>-omarchy.<n>`, built from `omarchy` with the `Dockerfile`. The version the app reports stays upstream's.

## Shipping

The owner's standing instruction (2026-12-31): once a change to this fork is done and the checks pass, commit it on `omarchy`, push, build the next image, deploy it and monitor it, without asking first. Report what was shipped.

Ask first when it risks loss: a migration or anything else that rewrites, moves or deletes notes or `.burrow/`; a change after which the previous image can't be put back on the same files; an upstream release that does either; anything that could show private pages to others. Never force-push.

The hosts and the steps are deployment details, so they are not in this public repository: they are in the owner's private homelab knowledge base, on the page about this service.
