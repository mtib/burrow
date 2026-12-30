//! An app and its folders: what it may do, who sees them, what is kept.

use super::*;
use crate::test_state;

struct T {
    st: AppState,
    app: App,
    dir: std::path::PathBuf,
}

impl Drop for T {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn add_user(st: &AppState, name: &str) -> User {
    let id = users::new_id();
    let u = User { id: id.clone(), username: name.into(), name: name.into(), pw: users::PwHash::new("password1"), space: space_of(&id), shares: Vec::new(), created_at: 1 };
    st.users.lock().unwrap().users.push(u.clone());
    u
}

fn start() -> T {
    let dir = std::env::temp_dir().join(format!("burrow-sync-{}", crate::auth::random_hex(6)));
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let st = test_state(&dir);
    st.users.lock().unwrap().owner.username = Some("olive".into());
    let token = new_app(&st, "wiki", "Wiki").unwrap();
    let (id, name, write) = crate::mcp::account_connection(&st, &token).unwrap();
    let user = st.users.lock().unwrap().find(&id).cloned().unwrap();
    let t = T { app: App { user, name, write }, st, dir };
    t.ok(json!({ "op": "setup", "folders": [
        { "path": "wiki-public", "everyone": true },
        { "path": "wiki-olive", "prefix": "@olive/", "to": ["olive"] },
        { "path": "wiki-sam", "prefix": "@sam/", "to": ["sam"] },
    ] }));
    t
}

impl T {
    fn go(&self, op: Value) -> ApiResult<Value> {
        run(&self.st, &self.app, serde_json::from_value(op).unwrap())
    }

    fn ok(&self, op: Value) -> Value {
        self.go(op).unwrap()
    }

    fn fails(&self, op: Value) -> String {
        self.go(op).unwrap_err().msg
    }

    fn new_page(&self, path: &str, text: &str) -> String {
        self.ok(json!({ "op": "write", "path": path, "text": text, "by": "olive" }))["version"].as_str().unwrap().into()
    }

    fn page(&self, path: &str) -> Value {
        self.ok(json!({ "op": "read", "paths": [path] }))["pages"][0].clone()
    }

    fn versions(&self, path: &str) -> Vec<String> {
        let ids: Vec<Value> = self.ok(json!({ "op": "versions" }))["versions"][path].as_array().cloned().unwrap_or_default();
        let items: Vec<Value> = ids.iter().map(|i| json!({ "path": path, "id": i })).collect();
        self.ok(json!({ "op": "version", "items": items }))["texts"].as_array().unwrap().iter().map(|t| t["text"].as_str().unwrap().into()).collect()
    }

    fn real(&self, path: &str) -> String {
        format!("{}/{path}", self.app.user.space)
    }
}

#[test]
fn folders_are_seen_by_those_they_are_shared_with() {
    let t = start();
    for f in ["wiki-public", "wiki-olive", "wiki-sam"] {
        t.new_page(&format!("{f}/a.md"), "x");
    }
    let sees = |s: &crate::shares::Scope| {
        let mut v: Vec<&str> = ["wiki-public", "wiki-olive", "wiki-sam"].into_iter().filter(|f| s.to_client(&t.real(&format!("{f}/a.md"))).is_some()).collect();
        v.sort_unstable();
        v
    };
    assert_eq!(sees(&t.st.owner_scope()), ["wiki-olive", "wiki-public"], "the owner doesn't see another's folder");
    // sam gets an account later: the public folder is there at once, their own with the next setup
    let sam = add_user(&t.st, "sam");
    assert_eq!(sees(&t.st.user_scope(&sam).unwrap()), ["wiki-public"]);
    let setup = json!({ "op": "setup", "folders": [{ "path": "wiki-sam", "prefix": "@sam/", "to": ["sam", "nobody"] }] });
    assert_eq!(t.ok(setup.clone())["missing"], json!(["nobody"]));
    t.ok(setup);
    assert_eq!(sees(&t.st.user_scope(&sam).unwrap()), ["wiki-public", "wiki-sam"]);
    let grants = t.st.grants.lock().unwrap().clone();
    assert_eq!(grants.len(), 3, "setting up again adds nothing: {grants:?}");
    assert!(t.st.user_scope(&sam).unwrap().can_edit_at(&t.real("wiki-public/a.md")));
}

#[test]
fn only_with_its_token_and_only_in_its_space() {
    let t = start();
    fs::write(t.dir.join("private.md"), "the owner's").unwrap();
    for p in ["../../private.md", "/../x.md", ".burrow/password.md", ""] {
        assert!(t.go(json!({ "op": "write", "path": p, "text": "x" })).is_err(), "{p}");
        assert!(t.go(json!({ "op": "read", "paths": [p] })).is_err(), "{p}");
    }
    assert_eq!(t.page("private.md"), Value::Null);
    assert!(!t.ok(json!({ "op": "list" }))["pages"].as_object().unwrap().contains_key("private.md"));
    assert_eq!(t.fails(json!({ "op": "write", "path": "wiki-public/x.txt", "text": "x" })), "notes must end in .md");
    assert!(crate::mcp::account_connection(&t.st, "burrow_nope").is_none());
    let ro = App { user: t.app.user.clone(), name: "Wiki".into(), write: false };
    let op = |v: Value| run(&t.st, &ro, serde_json::from_value(v).unwrap());
    assert!(op(json!({ "op": "list" })).is_ok());
    assert_eq!(op(json!({ "op": "write", "path": "wiki-public/x.md", "text": "x" })).unwrap_err().status, 403);
    assert_eq!(new_app(&t.st, "wiki", "Again").unwrap_err().status, 409);
}

#[test]
fn a_write_names_what_it_replaces_and_every_text_is_kept() {
    let t = start();
    let v1 = t.new_page("wiki-public/houses/a.md", "one");
    assert_eq!(t.fails(json!({ "op": "write", "path": "wiki-public/houses/a.md", "text": "x" })), "exists");
    // three texts within a second
    let v2 = t.ok(json!({ "op": "write", "path": "wiki-public/houses/a.md", "text": "two", "version": v1, "by": "olive", "agent": "tidy" }));
    let v3 = t.ok(json!({ "op": "write", "path": "wiki-public/houses/a.md", "text": "three", "version": v2["version"], "by": "sam" }));
    assert_eq!(t.fails(json!({ "op": "write", "path": "wiki-public/houses/a.md", "text": "x", "version": v1 })), "changed");
    assert_eq!(t.versions("wiki-public/houses/a.md"), ["one", "two"]);
    let p = t.page("wiki-public/houses/a.md");
    assert_eq!((p["text"].as_str(), p["version"].clone(), p["stamp"].clone(), p["app"].clone()), (Some("three"), v3["version"].clone(), v3["stamp"].clone(), json!(true)));
    // the same words again: nothing to keep
    t.ok(json!({ "op": "write", "path": "wiki-public/houses/a.md", "text": "three ", "version": v3["version"], "keep": false }));
    assert_eq!(t.versions("wiki-public/houses/a.md").len(), 2);
    // who wrote it, as people here see it
    let olive = t.app.writer(&t.st.users.lock().unwrap(), Some("olive"), Some("tidy"));
    let users = t.st.users.lock().unwrap().clone();
    assert_eq!(history::label(&olive, &Writer::owner(), &[], &users).1, "You · via Wiki (tidy)");
    let sam = t.app.writer(&users, Some("sam"), None);
    assert_eq!(history::label(&sam, &Writer::owner(), &[], &users).1, "Wiki · via Wiki (sam)");
    assert!(t.app.wrote(&sam) && t.app.wrote(&olive) && !t.app.wrote(&Writer::owner()));
}

#[test]
fn the_app_learns_what_people_changed() {
    let t = start();
    let v = t.new_page("wiki-olive/a.md", "one");
    let l = t.ok(json!({ "op": "list" }));
    let rev = l["rev"].clone();
    assert_eq!(l["pages"].as_object().unwrap().len(), 1);
    assert_eq!(t.ok(json!({ "op": "list", "rev": rev }))["same"], json!(true));
    let sc = t.st.owner_scope();
    let real = sc.to_real(".shared/wiki-olive/a.md").unwrap();
    crate::api::write_versioned(&t.st, &real, "two", v.as_str().into(), &Writer::from_scope(&sc)).unwrap();
    let l = t.ok(json!({ "op": "list", "rev": rev }));
    let p = t.page("wiki-olive/a.md");
    assert_eq!(l["pages"]["wiki-olive/a.md"], p["stamp"]);
    assert_eq!((p["text"].as_str(), p["app"].clone(), p["by"].as_str()), (Some("two"), json!(false), Some("olive")));
    // and later still who wrote which text, also when it is in the trash
    let v = t.ok(json!({ "op": "write", "path": "wiki-olive/a.md", "text": "three", "version": p["version"], "by": "sam" }));
    t.ok(json!({ "op": "delete", "path": "wiki-olive/a.md", "version": v["version"] }));
    let ids = t.ok(json!({ "op": "versions" }))["versions"]["wiki-olive/a.md"].clone();
    let items: Vec<Value> = ids.as_array().unwrap().iter().map(|i| json!({ "path": "wiki-olive/a.md", "id": i })).collect();
    let texts = t.ok(json!({ "op": "version", "items": items }))["texts"].clone();
    let app: Vec<bool> = texts.as_array().unwrap().iter().map(|t| t["app"].as_bool().unwrap()).collect();
    assert_eq!(app, [true, false, true]);
}

#[test]
fn deleted_pages_keep_their_versions() {
    let t = start();
    let v = t.new_page("wiki-public/houses/a.md", "one");
    let v = t.ok(json!({ "op": "write", "path": "wiki-public/houses/a.md", "text": "two", "version": v }))["version"].clone();
    assert_eq!(t.fails(json!({ "op": "delete", "path": "wiki-public/houses/a.md", "version": "0" })), "changed");
    t.ok(json!({ "op": "delete", "path": "wiki-public/houses/a.md", "version": v, "by": "olive" }));
    assert_eq!(t.page("wiki-public/houses/a.md"), Value::Null);
    assert!(!t.dir.join(t.real("wiki-public/houses")).exists() && t.dir.join(t.real("wiki-public")).exists());
    assert_eq!(t.versions("wiki-public/houses/a.md"), ["one", "two"]);
    // a new page at the path adds to them
    let v = t.new_page("wiki-public/houses/a.md", "three");
    t.ok(json!({ "op": "write", "path": "wiki-public/houses/a.md", "text": "four", "version": v }));
    assert_eq!(t.versions("wiki-public/houses/a.md"), ["one", "two", "three"]);
    // a person deletes the whole folder
    crate::api::delete_real(&t.st, &t.real("wiki-public/houses"), "owner").unwrap();
    assert_eq!(t.versions("wiki-public/houses/a.md"), ["one", "two", "three", "four"]);
}

#[test]
fn what_a_private_page_said_stays_behind_when_it_is_shared() {
    let t = start();
    let v = t.new_page("wiki-olive/offer.md", "our limit");
    let v = t.ok(json!({ "op": "write", "path": "wiki-olive/offer.md", "text": "offer", "version": v }))["version"].clone();
    let mv = |from: &str, to: &str, v: &Value, history: bool| t.go(json!({ "op": "move", "from": from, "to": to, "version": v, "text": "offer", "history": history }));
    let v = mv("wiki-olive/offer.md", "wiki-olive/b/offer.md", &v, true).unwrap()["version"].clone();
    assert_eq!(t.versions("wiki-olive/b/offer.md"), ["our limit"]);
    let v = mv("wiki-olive/b/offer.md", "wiki-public/offer.md", &v, false).unwrap()["version"].clone();
    assert!(t.versions("wiki-public/offer.md").is_empty());
    assert_eq!(t.versions("wiki-olive/b/offer.md"), ["our limit"]);
    t.new_page("wiki-public/taken.md", "x");
    assert_eq!(mv("wiki-public/offer.md", "wiki-public/taken.md", &v, true).unwrap_err().msg, "exists");
}

#[test]
fn links_follow_a_page_a_person_moves() {
    let t = start();
    t.new_page("wiki-olive/lab/nas.md", "x");
    t.new_page("wiki-olive/index.md", "[[@olive/lab/nas.md]] [nas](@olive/lab/nas.md) [[@olive/lab/nas.md#disks|disks]] [[lab/nas.md]] `@olive/lab/nas.md`");
    crate::api::move_real(&t.st, &t.real("wiki-olive/lab/nas.md"), &t.real("wiki-olive/lab/box.md")).unwrap();
    let text = |p: &str| t.page(p)["text"].as_str().unwrap().to_string();
    assert_eq!(text("wiki-olive/index.md"), "[[@olive/lab/box.md]] [nas](@olive/lab/box.md) [[@olive/lab/box.md#disks|disks]] [[lab/nas.md]] `@olive/lab/nas.md`");
    crate::api::move_real(&t.st, &t.real("wiki-olive/lab"), &t.real("wiki-olive/home")).unwrap();
    assert!(text("wiki-olive/index.md").starts_with("[[@olive/home/box.md]] [nas](@olive/home/box.md)"));
    assert_eq!(relink("[[a/b.md]] [x](/a/b.md) [[a/b.md.md]] [[c", "a/b.md", "d.md", true), "[[d.md]] [x](/d.md) [[a/b.md.md]] [[c");
}

#[test]
fn nothing_is_thinned_when_all_is_kept() {
    let day = 86_400_000u64;
    let now = 1000 * day;
    let ids: Vec<u64> = (0..80).map(|i| now - 800 * day + i * 10 * day).collect();
    // 80 versions ten days apart: the newest 50 stay whatever their age, older ones for a year
    assert_eq!(history::outdated(&ids, now, 365).len(), 30);
    let recent: Vec<u64> = (0..80).map(|i| now - 80 + i).collect();
    assert!(history::outdated(&recent, now, 365).is_empty() && history::outdated(&ids, now, 0).is_empty());
}

#[test]
fn pages_are_shown_by_their_heading() {
    let t = start();
    t.ok(json!({ "op": "setup", "folders": [{ "path": "wiki-public", "hidden": ["by"], "everyone": true }] }));
    t.new_page("wiki-public/trips/rome-2026.md", "---\nby: sam\n---\n# Trip to `Rome`\n\ntext\n");
    t.new_page("wiki-public/plain.md", "no heading\n# later\n");
    fs::write(t.dir.join("mine.md"), "# Mine\n").unwrap();
    let scope = t.st.owner_scope();
    let mut v = crate::api::tree_value(&t.st, &scope, false).unwrap();
    dress(&t.st, &scope, &mut v);
    let mut seen = BTreeMap::new();
    fn walk(v: &Value, seen: &mut BTreeMap<String, (Value, Value)>) {
        for n in v.as_array().unwrap() {
            match n.get("children") {
                Some(c) => walk(c, seen),
                None => drop(seen.insert(n["name"].as_str().unwrap().into(), (n["title"].clone(), n["app"].clone()))),
            }
        }
    }
    walk(&v, &mut seen);
    assert_eq!(seen["rome-2026.md"], (json!("Trip to Rome"), json!(["by"])));
    assert_eq!(seen["plain.md"], (Value::Null, json!(["by"])));
    // the owner's own pages stay as they are
    assert_eq!(seen["mine.md"], (Value::Null, Value::Null));
}
