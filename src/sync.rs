//! `POST /api/sync`: an app that keeps pages of its own here, with a connection token (Settings → Claude; the
//! same tokens as `/mcp`). It works on the private space of the account the token belongs to, and on nothing
//! else. That account shares the app's folders with people here, who read and edit them like any shared folder.
//!
//! Beyond what a connection can do over MCP, an app may replace and delete its pages, and it is told what
//! changed. Every text it replaces is kept in the history, however soon after the last one.
//!
//! `burrow app <username> <name>` (with the server stopped) makes such an account and prints its token.
//!
//! Links in an app's folders are written from the folder's root (`[[plans/trip.md]]`, or with the folder's
//! prefix, `[[@sam/plans/trip.md]]`). `.burrow/sync.json` remembers the folders and their prefixes, so a
//! page renamed by a person takes its links along in that form.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, header};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::AppState;
use crate::api::{blocking, trash_real, update_shares};
use crate::error::{ApiError, ApiResult, J};
use crate::history::{self, Writer};
use crate::notes::{self, atomic_write, basename, clean, is_at_or_under, join, md_files, parent, resolve, version};
use crate::shares::{self, Grant, Perm};
use crate::users::{self, User, Users, space_of};
use crate::util::now_ms;

type St = State<Arc<AppState>>;

const FILE: &str = ".burrow/sync.json";
/// Pages or versions one request may ask for.
const MAX_ITEMS: usize = 200;

/// A folder an app keeps pages in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Folder {
    /// Real path.
    path: String,
    /// What links to its pages start with ("" or "@sam/").
    #[serde(default)]
    prefix: String,
    /// Properties the app keeps for itself: not shown on the page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hidden: Vec<String>,
}

#[derive(Deserialize)]
pub struct FolderIn {
    path: String,
    #[serde(default)]
    prefix: String,
    /// Properties that are the app's own business: kept in the page, not shown.
    #[serde(default)]
    hidden: Vec<String>,
    /// Usernames here that may edit it.
    #[serde(default)]
    to: Vec<String>,
    /// Everyone with an account here may edit it.
    #[serde(default)]
    everyone: bool,
}

#[derive(Deserialize)]
pub struct VersionRef {
    path: String,
    id: String,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Make the app's folders and share them (what is shared already stays) → `{missing: [username]}`
    Setup { folders: Vec<FolderIn> },
    /// Every page and its stamp, or `{same: true}` when nothing changed since `rev`
    List {
        #[serde(default)]
        rev: Option<String>,
    },
    Read { paths: Vec<String> },
    /// Replace the page whose version is `version`; without one, make a new page
    Write {
        path: String,
        text: String,
        #[serde(default)]
        version: Option<String>,
        /// Who wrote it: a username here
        #[serde(default)]
        by: Option<String>,
        /// What of the app wrote it, if not the person
        #[serde(default)]
        agent: Option<String>,
        /// Keep the text it replaces in the history
        #[serde(default = "yes")]
        keep: bool,
    },
    Move {
        from: String,
        to: String,
        version: String,
        text: String,
        #[serde(default)]
        by: Option<String>,
        /// The history goes along; otherwise it stays with the old path
        #[serde(default = "yes")]
        history: bool,
    },
    Delete {
        path: String,
        version: String,
        #[serde(default)]
        by: Option<String>,
    },
    /// Every kept version, also of pages in the trash → `{versions: {path: [id]}}`, oldest first; an id is when
    /// the text was replaced (unix ms)
    Versions,
    Version { items: Vec<VersionRef> },
}

fn yes() -> bool {
    true
}

/// The app behind a request: its account and the connection's name.
struct App {
    user: User,
    name: String,
    write: bool,
}

impl App {
    /// Real path of one of the app's pages.
    fn real(&self, path: &str) -> ApiResult<String> {
        let p = clean(path)?;
        if p.is_empty() { Err(ApiError::bad("invalid path")) } else { Ok(join(&self.user.space, &p)) }
    }

    fn page(&self, path: &str) -> ApiResult<String> {
        let r = self.real(path)?;
        if notes::is_md(&r) { Ok(r) } else { Err(ApiError::bad("notes must end in .md")) }
    }

    /// The path the app knows, of a real path in its space.
    fn own<'a>(&self, real: &'a str) -> Option<&'a str> {
        real.strip_prefix(&self.user.space)?.strip_prefix('/')
    }

    /// Who history says wrote it: the person's account here, through the app; the app itself when they have none.
    fn writer(&self, users: &Users, by: Option<&str>, agent: Option<&str>) -> Writer {
        let account = by.and_then(|b| users.account(b));
        // someone without an account here is named with the app
        let who: Vec<&str> = [by.filter(|_| account.is_none()), agent].into_iter().flatten().map(str::trim).filter(|a| !a.is_empty()).collect();
        let via = if who.is_empty() { self.name.clone() } else { format!("{} ({})", self.name, who.join(", ")) };
        let mut w = match account {
            Some(to) if to == shares::TO_OWNER => Writer::owner(),
            Some(id) => Writer { by: format!("user:{id}"), name: Some(users.display_name(Some(&id))), person: true, ..Writer::owner() },
            None => Writer { by: format!("user:{}", self.user.id), name: Some(self.user.name.clone()), person: true, ..Writer::owner() },
        };
        w.via = Some(via);
        w
    }

    /// Whether `w` wrote through this app.
    fn wrote(&self, w: &Writer) -> bool {
        w.via.as_deref().is_some_and(|v| v.strip_prefix(&self.name).is_some_and(|r| r.is_empty() || r.starts_with(" (")))
    }
}

/// `POST /api/sync`.
pub async fn post(State(st): St, headers: HeaderMap, J(op): J<Op>) -> ApiResult<Json<Value>> {
    let token = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(|t| t.trim().to_string());
    let Some(token) = token else { return Err(ApiError::unauthorized("token")) };
    if headers.contains_key(header::ORIGIN) {
        return Err(ApiError::forbidden("not for browsers"));
    }
    blocking(move || {
        let (id, name, write) = crate::mcp::account_connection(&st, &token).ok_or_else(|| ApiError::unauthorized("token"))?;
        let user = st.users.lock().unwrap().find(&id).cloned().ok_or_else(|| ApiError::forbidden("not for the owner's connections"))?;
        if !users::valid_id(&user.id) || user.space != space_of(&user.id) {
            return Err(ApiError::internal());
        }
        run(&st, &App { user, name, write }, op).map(Json)
    })
    .await
}

fn run(st: &AppState, app: &App, op: Op) -> ApiResult<Value> {
    if !app.write && !matches!(op, Op::List { .. } | Op::Read { .. } | Op::Versions | Op::Version { .. }) {
        return Err(ApiError::forbidden("read only"));
    }
    match op {
        Op::Setup { folders } => setup(st, app, folders),
        Op::List { rev } => list(st, app, rev.as_deref()),
        Op::Read { paths } => read(st, app, &paths),
        Op::Write { path, text, version, by, agent, keep } => write(st, app, &path, &text, version.as_deref(), by.as_deref(), agent.as_deref(), keep),
        Op::Move { from, to, version, text, by, history } => move_page(st, app, &from, &to, &version, &text, by.as_deref(), history),
        Op::Delete { path, version, by } => delete(st, app, &path, &version, by.as_deref()),
        Op::Versions => versions(st, app),
        Op::Version { items } => version_texts(st, app, &items),
    }
}

fn load(root: &Path) -> Vec<Folder> {
    fs::read(root.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn setup(st: &AppState, app: &App, folders: Vec<FolderIn>) -> ApiResult<Value> {
    let mut missing: Vec<String> = Vec::new();
    let _w = st.write_lock.lock().unwrap();
    let mut known: Vec<Folder> = load(&st.root);
    let before = known.clone();
    for f in &folders {
        let real = app.real(&f.path)?;
        fs::create_dir_all(resolve(&st.root, &real)?)?;
        known.retain(|k| k.path != real);
        known.push(Folder { path: real.clone(), prefix: f.prefix.clone(), hidden: f.hidden.clone() });
        let mut to: Vec<String> = Vec::new();
        if f.everyone {
            to.push(shares::EVERYONE.into());
        }
        for name in &f.to {
            match st.users.lock().unwrap().account(name) {
                Some(id) if id != app.user.id => to.push(id),
                Some(_) => {}
                None => missing.push(name.clone()),
            }
        }
        for id in to {
            share(st, app, &real, id)?;
        }
    }
    known.sort_by(|a, b| a.path.cmp(&b.path));
    if known != before {
        atomic_write(&st.root.join(FILE), &serde_json::to_vec_pretty(&known).map_err(std::io::Error::other)?)?;
    }
    missing.dedup();
    Ok(json!({ "missing": missing }))
}

/// Share folder `real` with account `to`, for editing, unless it is already.
fn share(st: &AppState, app: &App, real: &str, to: String) -> ApiResult<()> {
    let name = match to.as_str() {
        shares::EVERYONE => shares::EVERYONE_NAME.to_string(),
        shares::TO_OWNER => st.users.lock().unwrap().display_name(None),
        id => st.users.lock().unwrap().display_name(Some(id)),
    };
    let by = Some(app.user.id.clone());
    let item = crate::shares_api::new_item(st, real.to_string(), Perm::Edit)?;
    crate::shares_api::update_grants(st, |v| {
        let i = v.iter().position(|g| g.by == by && g.to == to).unwrap_or_else(|| {
            let id = format!("{}{}", shares::GRANT_PREFIX, crate::auth::random_hex(16));
            v.push(Grant { id, by, to, name, perm: Perm::Edit, items: Vec::new(), created_at: crate::auth::now() });
            v.len() - 1
        });
        if v[i].items.iter().any(|x| x.path == item.path) {
            return false;
        }
        crate::shares_api::add_item(&mut v[i].items, item);
        true
    })?;
    Ok(())
}

/// Changes whenever the file is replaced or written to.
fn stamp(m: &fs::Metadata) -> String {
    let ns = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    #[cfg(unix)]
    let ino = std::os::unix::fs::MetadataExt::ino(m);
    #[cfg(not(unix))]
    let ino = 0;
    format!("{ns}-{}-{ino}", m.len())
}

fn list(st: &AppState, app: &App, rev: Option<&str>) -> ApiResult<Value> {
    let _w = st.write_lock.lock().unwrap();
    let abs = resolve(&st.root, &app.user.space)?;
    let mut files = Vec::new();
    if abs.exists() {
        // an unreadable folder is an error, never "no pages"
        fs::read_dir(&abs)?;
        md_files(&abs, "", &mut files);
    }
    let mut pages: BTreeMap<String, String> = BTreeMap::new();
    let mut all = String::new();
    for (path, abs) in files {
        let s = stamp(&fs::metadata(&abs)?);
        all.push_str(&format!("{path}\0{s}\n"));
        pages.insert(path, s);
    }
    let now = version(all.as_bytes());
    if rev == Some(now.as_str()) {
        return Ok(json!({ "rev": now, "same": true }));
    }
    Ok(json!({ "rev": now, "pages": pages }))
}

fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// The username of whoever wrote, as far as there is one.
fn username(st: &AppState, w: &Writer) -> Option<String> {
    let users = st.users.lock().unwrap().clone();
    if w.remote.is_some() || w.by.starts_with("share:") {
        // someone on a connected Burrow, by their username there
        let prefix = w.by.strip_prefix("share:").filter(|p| !p.is_empty())?;
        if let Some(un) = st.shares.lock().unwrap().iter().find(|s| s.token.starts_with(prefix)).and_then(|s| s.to_remote.clone()) {
            return Some(un);
        }
    }
    if w.by == shares::TO_OWNER { users.username_of(shares::TO_OWNER) } else { users.user_of_writer(&w.by).map(|u| u.username.clone()) }
}

fn read(st: &AppState, app: &App, paths: &[String]) -> ApiResult<Value> {
    few(paths.len())?;
    let _w = st.write_lock.lock().unwrap();
    let mut pages = Vec::new();
    for p in paths {
        let real = app.page(p)?;
        let abs = resolve(&st.root, &real)?;
        let Ok(meta) = fs::metadata(&abs) else { continue };
        if !meta.is_file() {
            continue;
        }
        let bytes = fs::read(&abs)?;
        let w = history::author(&st.root, &real);
        pages.push(json!({
            "path": p, "stamp": stamp(&meta), "version": version(&bytes), "text": text_of(bytes),
            // written by the app itself, or else by whom here
            "app": app.wrote(&w), "by": username(st, &w),
        }));
    }
    Ok(json!({ "pages": pages }))
}

fn few(n: usize) -> ApiResult<()> {
    if n > MAX_ITEMS { Err(ApiError::bad(format!("at most {MAX_ITEMS} at once"))) } else { Ok(()) }
}

/// The page's bytes, if it is still at `expected`. Called with the write lock held.
fn current(st: &AppState, real: &str, expected: &str) -> ApiResult<Vec<u8>> {
    match fs::read(resolve(&st.root, real)?) {
        Ok(cur) if version(&cur) == expected => Ok(cur),
        Ok(_) => Err(ApiError::conflict("changed")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(ApiError::conflict("deleted")),
        Err(e) => Err(e.into()),
    }
}

/// Put `text` at `real`, written by `w`. Called with the write lock held.
fn put(st: &AppState, real: &str, text: &str, w: &Writer) -> ApiResult<Value> {
    let abs = resolve(&st.root, real)?;
    history::replace(&st.root, real, &abs, text.as_bytes())?;
    history::set_author(&st.root, real, w)?;
    Ok(json!({ "stamp": stamp(&fs::metadata(&abs)?), "version": version(text.as_bytes()) }))
}

fn make_parent(st: &AppState, real: &str) -> ApiResult<()> {
    fs::create_dir_all(resolve(&st.root, parent(real))?).map_err(|_| ApiError::conflict("a file is in the way of its folder"))
}

#[allow(clippy::too_many_arguments)]
fn write(st: &AppState, app: &App, path: &str, text: &str, expected: Option<&str>, by: Option<&str>, agent: Option<&str>, keep: bool) -> ApiResult<Value> {
    let real = app.page(path)?;
    let w = app.writer(&st.users.lock().unwrap(), by, agent);
    let _w = st.write_lock.lock().unwrap();
    match expected {
        Some(v) => {
            let cur = current(st, &real, v)?;
            if keep {
                // before the text goes: when it can't be kept, it stays
                history::keep(&st.root, &real, &cur, now_ms(), st.history_days)?;
            }
        }
        None => {
            if fs::symlink_metadata(resolve(&st.root, &real)?).is_ok() {
                return Err(ApiError::conflict("exists"));
            }
            make_parent(st, &real)?;
        }
    }
    put(st, &real, text, &w)
}

#[allow(clippy::too_many_arguments)]
fn move_page(st: &AppState, app: &App, from: &str, to: &str, expected: &str, text: &str, by: Option<&str>, along: bool) -> ApiResult<Value> {
    let (from, to) = (app.page(from)?, app.page(to)?);
    let w = app.writer(&st.users.lock().unwrap(), by, None);
    let _w = st.write_lock.lock().unwrap();
    current(st, &from, expected)?;
    let (af, at) = (resolve(&st.root, &from)?, resolve(&st.root, &to)?);
    if fs::symlink_metadata(&at).is_ok() {
        return Err(ApiError::conflict("exists"));
    }
    make_parent(st, &to)?;
    fs::rename(&af, &at)?;
    if along {
        update_shares(st, |v| shares::rewrite_moved(v, &from, &to))?;
        crate::shares_api::update_grants(st, |v| shares::rewrite_moved_grants(v, &from, &to))?;
        history::moved(&st.root, &from, &to);
    } else {
        // who could see it by itself doesn't follow it to where others are, nor does what it said before
        update_shares(st, |v| shares::drop_under(v, &from))?;
        crate::shares_api::update_grants(st, |v| shares::drop_under_grants(v, &from))?;
    }
    tidy(st, app, &from);
    put(st, &to, text, &w)
}

fn delete(st: &AppState, app: &App, path: &str, expected: &str, by: Option<&str>) -> ApiResult<Value> {
    let real = app.page(path)?;
    let w = app.writer(&st.users.lock().unwrap(), by, None);
    let _w = st.write_lock.lock().unwrap();
    current(st, &real, expected)?;
    trash_real(st, &real, &w.by)?;
    tidy(st, app, &real);
    Ok(json!({ "ok": true }))
}

/// Remove the folders a page left empty, up to the app's own folders.
fn tidy(st: &AppState, app: &App, real: &str) {
    let own: Vec<Folder> = load(&st.root);
    let mut d = parent(real);
    while is_at_or_under(d, &app.user.space) && d != app.user.space && !own.iter().any(|f| f.path == d) {
        if fs::remove_dir(st.root.join(d)).is_err() {
            break;
        }
        d = parent(d);
    }
}

/// A kept text of one of the app's pages.
struct Kept {
    path: String,
    id: u64,
    file: std::path::PathBuf,
    /// Where who wrote it is kept.
    writer: std::path::PathBuf,
}

/// Every version of the app's pages, in the history and in the trash.
fn all_versions(st: &AppState, app: &App) -> Vec<Kept> {
    let mut out = Vec::new();
    let mut walk = |dir: &Path, base: &str| {
        let mut files = Vec::new();
        md_files(dir, "", &mut files);
        for (rel, abs) in files {
            // <page>.md/<id>.md
            let Some(id) = basename(&rel).strip_suffix(".md").and_then(|i| history::parse_id(i).ok()) else { continue };
            let page = join(base, parent(&rel));
            if notes::is_md(&page) {
                out.push(Kept { path: page, id, writer: abs.with_extension("json"), file: abs });
            }
        }
    };
    walk(&history::dir(&st.root, &app.user.space), "");
    let trash = crate::trash::user_trash(st, &app.user.id);
    let gone = crate::trash::records(&trash);
    for (entry, r) in &gone {
        if let Some(own) = app.own(&r.path) {
            walk(&history::trash_sibling(entry), own);
        }
    }
    // the text a page had when it was deleted
    for (entry, r) in gone {
        let Some(own) = app.own(&r.path) else { continue };
        let kept = history::trash_sibling(&entry);
        if !r.is_dir {
            if notes::is_md(own) {
                out.push(Kept { path: own.to_string(), id: r.deleted_at, file: entry, writer: kept.join(history::HEAD) });
            }
            continue;
        }
        let mut files = Vec::new();
        md_files(&entry, "", &mut files);
        out.extend(files.into_iter().map(|(p, file)| Kept { path: join(own, &p), id: r.deleted_at, file, writer: kept.join(p).join(history::HEAD) }));
    }
    out.sort_by(|a, b| a.path.cmp(&b.path).then(a.id.cmp(&b.id)));
    out
}

fn versions(st: &AppState, app: &App) -> ApiResult<Value> {
    let _w = st.write_lock.lock().unwrap();
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for v in all_versions(st, app) {
        out.entry(v.path).or_default().push(v.id.to_string());
    }
    Ok(json!({ "versions": out }))
}

fn version_texts(st: &AppState, app: &App, items: &[VersionRef]) -> ApiResult<Value> {
    few(items.len())?;
    let _w = st.write_lock.lock().unwrap();
    let all = all_versions(st, app);
    let texts: Vec<Option<Value>> = items
        .iter()
        .map(|i| {
            let (path, id) = (clean(&i.path).ok()?, history::parse_id(&i.id).ok()?);
            let v = all.iter().find(|v| v.path == path && v.id == id)?;
            let w = history::read_writer(&v.writer);
            Some(json!({ "text": text_of(fs::read(&v.file).ok()?), "app": app.wrote(&w), "by": username(st, &w) }))
        })
        .collect();
    Ok(json!({ "texts": texts }))
}

// ---------- how an app's pages look ----------

/// The first heading of a page that starts with one ("# Trip to Rome").
fn heading(abs: &Path) -> Option<String> {
    use std::io::Read;
    let mut head = Vec::new();
    fs::File::open(abs).ok()?.take(4096).read_to_end(&mut head).ok()?;
    let text = String::from_utf8_lossy(&head);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let body = match text.strip_prefix("---\n") {
        Some(r) => r.split_once("\n---\n")?.1,
        None => text,
    };
    let t = body.trim_start().strip_prefix("# ")?.lines().next()?.trim();
    (!t.is_empty()).then(|| t.chars().filter(|c| !matches!(c, '`' | '*')).collect())
}

/// An app names its files for itself ("trip-to-rome.md") and starts a page with its title. In a tree, `title` is that
/// title, and `app` the properties not to show.
pub fn dress(st: &AppState, scope: &shares::Scope, tree: &mut Value) {
    let folders = load(&st.root);
    if !folders.is_empty() {
        dress_nodes(&st.root, scope, &folders, tree);
    }
}

fn dress_nodes(root: &Path, scope: &shares::Scope, folders: &[Folder], v: &mut Value) {
    for n in v.as_array_mut().into_iter().flatten() {
        if let Some(c) = n.get_mut("children") {
            dress_nodes(root, scope, folders, c);
            continue;
        }
        let Some(real) = n["path"].as_str().filter(|p| notes::is_md(p)).and_then(|p| scope.to_real_unlocked(p).ok()) else { continue };
        let Some(f) = folders.iter().find(|f| is_at_or_under(&real, &f.path)) else { continue };
        n["app"] = json!(f.hidden);
        if let Some(t) = resolve(root, &real).ok().and_then(|abs| heading(&abs)) {
            n["title"] = json!(t);
        }
    }
}

// ---------- links when a person moves something in an app's folder ----------

/// The links to `from` in the app folder it is in, now that it is at `to`: None when it isn't in one.
pub fn after_move(root: &Path, from: &str, to: &str) -> Option<Vec<String>> {
    let folder = load(root).into_iter().find(|f| is_at_or_under(from, &f.path) && from != f.path)?;
    let link = |real: &str| real.strip_prefix(&folder.path).and_then(|r| r.strip_prefix('/')).map(|r| format!("{}{r}", folder.prefix));
    let (Some(a), Some(b)) = (link(from), link(to)) else { return Some(Vec::new()) };
    let page = notes::is_md(from);
    let mut files = Vec::new();
    md_files(&root.join(&folder.path), &folder.path, &mut files);
    let mut updated = Vec::new();
    for (real, abs) in files {
        let Ok(text) = fs::read_to_string(&abs) else { continue };
        let new = relink(&text, &a, &b, page);
        if new != text {
            match history::replace(root, &real, &abs, new.as_bytes()) {
                Ok(()) => updated.push(real),
                Err(e) => eprintln!("link rewrite: writing {real}: {e}"),
            }
        }
    }
    Some(updated)
}

/// `[[a`, `](a` and `](/a` pointed at `b`: the page itself, or for a folder what is in it.
fn relink(text: &str, a: &str, b: &str, page: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = [rest.find("[["), rest.find("](")].into_iter().flatten().min() {
        let (head, tail) = rest.split_at(i + 2);
        out.push_str(head);
        let slash = tail.starts_with('/') as usize;
        let t = &tail[slash..];
        let ends = |c: Option<char>| if page { matches!(c, Some(']' | ')' | '#' | '|' | ' ')) } else { c == Some('/') };
        if t.strip_prefix(a).is_some_and(|r| ends(r.chars().next())) {
            out.push_str(&tail[..slash]);
            out.push_str(b);
            rest = &t[a.len()..];
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

// ---------- `burrow app` ----------

/// `burrow app <username> <name>`: an account for an app, and its token.
pub fn new_app(st: &AppState, username: &str, name: &str) -> ApiResult<String> {
    let username = users::clean_username(username)?;
    let name = shares::clean_name(name)?;
    let id = users::new_id();
    // nobody knows this password: the app has its token, and the owner can set another one under Users
    let pw = users::PwHash::new(&crate::auth::random_password(32));
    let user = User { id: id.clone(), username: username.clone(), name: name.clone(), pw, space: space_of(&id), shares: Vec::new(), created_at: crate::auth::now() };
    let added = crate::api::update_users(st, |u| {
        let free = !u.taken(&username, None);
        if free {
            u.users.push(user);
        }
        free
    })?;
    if !added {
        return Err(ApiError::conflict("that username is taken"));
    }
    fs::create_dir_all(resolve(&st.root, &space_of(&id))?)?;
    crate::mcp::new_connection(st, &id, &name)
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
