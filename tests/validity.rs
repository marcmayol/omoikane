//! When a memory holds (1.20.5, `valid`): saving and changing it through the agent's tools, "what held
//! on day X" (`as_of`), recall not offering as current what stopped holding, sync and the OKF bundle.
mod common;

use omoikane::recall::{self, HookInput};
use serde_json::{Value, json};
use std::path::PathBuf;

struct Fixture {
    _dir: common::TempDir,
    db: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let dir = common::TempDir::new(name);
        let project = dir.join("proy");
        std::fs::create_dir_all(project.join(".git")).unwrap();
        let db = dir.join("o.db");
        Fixture { _dir: dir, db, project }
    }
    fn call(&self, name: &str, args: Value) -> (Value, bool) {
        let (t, error) = match omoikane::mcp::run_tool(self.db.clone(), Some(self.project.clone()), Some(name), &args.to_string(), "test", omoikane::protection::Actor::Agent) {
            Ok(r) => r,
            Err(e) => (format!("{e:#}"), true),
        };
        (serde_json::from_str(&t).unwrap_or(Value::String(t)), error)
    }
    fn ok(&self, name: &str, args: Value) -> Value {
        let (v, error) = self.call(name, args);
        assert!(!error, "{name}: {v}");
        v
    }
    fn id(&self, args: Value) -> String {
        let r = self.ok("remember", args);
        assert_eq!(r["saved"], true, "{r}");
        r["id"].as_str().unwrap().to_string()
    }
    fn titles(&self, args: Value) -> Vec<String> {
        self.ok("search", args).as_array().unwrap().iter().map(|r| r["title"].as_str().unwrap().to_string()).collect()
    }
    fn on_prompt(&self, session: &str, prompt: &str) -> String {
        let mut db = omoikane::db::open(&self.db).unwrap();
        let project = omoikane::project::of_dir(&self.project).unwrap();
        let e = HookInput { session_id: session.into(), prompt: prompt.into(), ..Default::default() };
        recall::on_prompt(&mut db, &project, &e, None).unwrap().unwrap_or_default()
    }
}

/// Memories about other things, so the recall's word statistics are those of a real database: with
/// only the memories under test, no word of the message is rare and the recall brings nothing.
fn filler(f: &Fixture) {
    let mut db = omoikane::db::open(&f.db).unwrap();
    let project = omoikane::project::of_dir(&f.project).unwrap();
    for l in include_str!("searches.tsv").lines().filter(|l| l.starts_with("m\t")) {
        let c: Vec<&str> = l.split('\t').collect();
        let n = omoikane::memory::NewMemory { project: project.clone(), kind: Some(omoikane::memory::Kind::Fact), title: c[2].into(), content: c[3].into(), ..Default::default() };
        omoikane::memory::save(&mut db, n, None).unwrap();
    }
}

/// Who ran the shop's servers: Ana until June 2020, Luis from July 2020 (both long past "today" for
/// Ana, still holding for Luis), and a plan that only starts in 2099.
fn with_people(f: &Fixture) -> (String, String, String) {
    let ana = f.id(json!({ "kind": "fact", "title": "Ana runs the shop servers", "content": "Ana is on call for the shop servers and approves every deploy.", "valid_from": "2019-01-01", "valid_until": "2020-06-30" }));
    let luis = f.id(json!({ "kind": "fact", "title": "Luis runs the shop servers", "content": "Luis is on call for the shop servers and approves every deploy.", "valid_from": "2020-07-01" }));
    let plan = f.id(json!({ "kind": "decision", "title": "Shop servers move to the new datacenter", "content": "The shop servers move to the new datacenter; deploys freeze for a week.", "valid_from": "2099-01-01", "force": true }));
    (ana, luis, plan)
}

#[test]
fn saved_changed_and_removed_through_the_tools() {
    let f = Fixture::new("vigencia-herramientas");
    let (ana, luis, _) = with_people(&f);
    let g = f.ok("get", json!({ "id": ana }));
    assert_eq!(g["valid"], json!({ "from": "2019-01-01", "until": "2020-06-30" }), "{g}");
    assert!(f.ok("get", json!({ "id": luis }))["valid"].get("until").is_none());

    // A malformed day or a backwards range is an error, and nothing is saved or changed.
    let (e, error) = f.call("remember", json!({ "kind": "fact", "title": "Bad", "content": "Bad date.", "valid_until": "30/06/2020" }));
    assert!(error && e.as_str().unwrap().contains("YYYY-MM-DD"), "{e}");
    let (e, error) = f.call("update", json!({ "id": ana, "valid_from": "2021-01-01" }));
    assert!(error && e.as_str().unwrap().contains("after"), "{e}");
    assert_eq!(f.ok("get", json!({ "id": ana }))["valid"]["from"], "2019-01-01");

    // One end changes, the other is kept; "" removes it; with no ends left there is no `valid`.
    let before = f.ok("get", json!({ "id": luis }))["updated_at"].clone();
    f.ok("update", json!({ "id": luis, "valid_until": "2030-12-31T09:00:00Z" }));
    let g = f.ok("get", json!({ "id": luis }));
    assert_eq!(g["valid"], json!({ "from": "2020-07-01", "until": "2030-12-31" }), "{g}");
    assert_ne!(g["updated_at"], before, "what it says about now changed");
    f.ok("update", json!({ "id": luis, "valid_from": "", "valid_until": "" }));
    assert!(f.ok("get", json!({ "id": luis })).get("valid").is_none());
    // No new version: the text didn't change.
    assert!(f.ok("history", json!({ "id": luis })).as_array().is_none_or(Vec::is_empty));
}

#[test]
fn search_as_of_and_today() {
    let f = Fixture::new("vigencia-busqueda");
    with_people(&f);
    // On a day in 2020 only Ana held; the plan for 2099 didn't.
    assert_eq!(f.titles(json!({ "query": "shop servers", "as_of": "2020-03-15" })), ["Ana runs the shop servers"]);
    assert_eq!(f.titles(json!({ "query": "shop servers", "as_of": "2021-03-15" })), ["Luis runs the shop servers"]);
    assert_eq!(f.titles(json!({ "query": "shop servers", "as_of": "2099-06-01" })), ["Luis runs the shop servers", "Shop servers move to the new datacenter"]);
    let (e, error) = f.call("search", json!({ "query": "shop", "as_of": "March" }));
    assert!(error && e.as_str().unwrap().contains("as_of"), "{e}");

    // Without it, everything comes up, what holds today first, and the rest says why.
    let r = f.ok("search", json!({ "query": "shop servers" }));
    let r = r.as_array().unwrap();
    assert_eq!(r[0]["title"], "Luis runs the shop servers", "{r:?}");
    let note = |t: &str| r.iter().find(|x| x["title"] == t).unwrap()["note"].as_str().unwrap_or_default().to_string();
    assert!(note("Ana runs the shop servers").contains("no longer valid: it held until 2020-06-30"), "{r:?}");
    assert!(note("Shop servers move to the new datacenter").contains("not valid yet: from 2099-01-01"), "{r:?}");
    assert!(note("Luis runs the shop servers").is_empty(), "{r:?}");
}

#[test]
fn recall_does_not_offer_what_no_longer_holds() {
    let f = Fixture::new("vigencia-recall");
    filler(&f);
    with_people(&f);
    let t = f.on_prompt("s1", "who is on call and approves every deploy of the shop servers?");
    assert!(t.contains("Luis runs the shop servers"), "{t}");
    assert!(!t.contains("Ana runs the shop servers"), "ended: {t}");
    assert!(!t.contains("new datacenter"), "not yet: {t}");
}

#[test]
fn travels_with_okf_and_obsidian() {
    let f = Fixture::new("vigencia-okf");
    let (ana, ..) = with_people(&f);
    let db = omoikane::db::open(&f.db).unwrap();
    let scope = omoikane::memory::Scope::from_project(&db, &omoikane::project::of_dir(&f.project).unwrap()).unwrap();
    let m = omoikane::memory::get(&db, &ana).unwrap();
    assert_eq!(m.valid.as_ref().and_then(|v| v.until.as_deref()), Some("2020-06-30"));
    drop((db, scope));

    let out = f._dir.join("okf");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_omoi"))
        .args(["export", "--okf"])
        .arg(&out)
        .env("OMOIKANE_DB", &f.db)
        .current_dir(&f.project)
        .status()
        .unwrap();
    assert!(status.success());
    let text: String = walk(&out).into_iter().filter(|p| p.extension().is_some_and(|e| e == "md")).map(|p| std::fs::read_to_string(p).unwrap()).collect();
    assert!(text.contains("2020-06-30") && text.contains("valid"), "{text}");

    // Into a fresh database, the validity comes back.
    let other = f._dir.join("other.db");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_omoi"))
        .args(["import", "--okf"])
        .arg(&out)
        .env("OMOIKANE_DB", &other)
        .current_dir(&f.project)
        .status()
        .unwrap();
    assert!(status.success());
    let db = omoikane::db::open(&other).unwrap();
    // By title: whether the import keeps the id is the OKF tests' business.
    let id: String = db.query_row("SELECT id FROM memory WHERE title = 'Ana runs the shop servers'", [], |r| r.get(0)).unwrap();
    let m = omoikane::memory::get(&db, &id).unwrap();
    assert_eq!(m.valid.as_ref().map(|v| (v.from.as_deref(), v.until.as_deref())), Some((Some("2019-01-01"), Some("2020-06-30"))));

    // Obsidian shows it as two date properties.
    let vault = f._dir.join("vault");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_omoi"))
        .args(["export", "--obsidian"])
        .arg(&vault)
        .env("OMOIKANE_DB", &f.db)
        .current_dir(&f.project)
        .status()
        .unwrap();
    assert!(status.success());
    let notes: String = walk(&vault).into_iter().filter(|p| p.extension().is_some_and(|e| e == "md")).map(|p| std::fs::read_to_string(p).unwrap()).collect();
    assert!(notes.contains("valid_from: 2019-01-01
valid_until: 2020-06-30
"), "{notes}");
}

fn walk(d: &std::path::Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(d).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() { v.extend(walk(&p)) } else { v.push(p) }
    }
    v
}

/// What doesn't hold today is left out before the per-prompt cut (like what is on hold, 1.19): two
/// expired memories that match the message best don't take the place of the two that hold, and the
/// numbers say why they stayed out.
#[test]
fn recall_fills_its_places_with_what_holds() {
    let f = Fixture::new("vigencia-huecos");
    filler(&f);
    for (t, c, until) in [
        ("Kafka: rebalanceo lento en el consumidor", "El consumidor de Kafka tarda en el rebalanceo de particiones; rebalanceo lento.", Some("2020-01-31")),
        ("Kafka: rebalanceo de particiones del consumidor", "Con muchas particiones el consumidor de Kafka repite el rebalanceo; rebalanceo de particiones.", Some("2020-02-29")),
        ("Kafka: el rebalanceo bloquea", "Mientras dura el rebalanceo, el consumidor de Kafka no lee particiones.", None),
        ("Kafka: rebalanceo y latencia", "El rebalanceo del consumidor de Kafka sube la latencia de las particiones.", None),
    ] {
        let mut a = json!({ "kind": "gotcha", "title": t, "content": c, "force": true });
        if let Some(u) = until {
            a["valid_until"] = json!(u);
        }
        f.id(a);
    }
    let t = f.on_prompt("s1", "el consumidor de kafka hace rebalanceo de particiones sin parar");
    assert!(t.contains("el rebalanceo bloquea") && t.contains("rebalanceo y latencia"), "{t}");
    assert!(!t.contains("rebalanceo lento") && !t.contains("rebalanceo de particiones del consumidor"), "{t}");
    let line = t.lines().find(|l| l.starts_with("Recall:")).unwrap_or_else(|| panic!("{t}"));
    assert!(line.starts_with(&format!("Recall: {} of ", recall::MAX_PER_PROMPT)), "{line}");
    assert!(line.contains("2 not valid today") && !line.contains("already shown"), "{line}");
}

/// At session start the user's preferences and the pinned memories come in whole: one that ended is no
/// longer the user's, and one that doesn't hold yet isn't either.
#[test]
fn session_start_leaves_out_ended_preferences() {
    let f = Fixture::new("vigencia-inicio");
    f.id(json!({ "kind": "preference", "title": "Commits in Catalan", "content": "Write commit messages in Catalan.", "valid_until": "2020-12-31" }));
    f.id(json!({ "kind": "preference", "title": "Commits in English", "content": "Write commit messages in English.", "valid_from": "2021-01-01" }));
    f.id(json!({ "kind": "fact", "title": "Pinned freeze notice", "content": "Deploys are frozen for the audit.", "pinned": true, "valid_from": "2099-01-01", "force": true }));
    let mut db = omoikane::db::open(&f.db).unwrap();
    let project = omoikane::project::of_dir(&f.project).unwrap();
    let t = recall::on_session_start(&mut db, &project, &HookInput { session_id: "s1".into(), ..Default::default() }).unwrap().unwrap();
    // The list of preferences and pinned ones (the «Last worked on» list below shows what changed lately, whatever it is).
    let (_, list) = t.split_once("The user's preferences and the pinned memories:").unwrap_or_else(|| panic!("{t}"));
    let list = list.split("Last worked on").next().unwrap();
    assert!(list.contains("Commits in English"), "{t}");
    assert!(!list.contains("Commits in Catalan") && !list.contains("Pinned freeze notice"), "{t}");
    // The tool `context` gives the same list.
    let c = f.ok("context", json!({})).to_string();
    assert!(c.contains("Commits in English") && !c.contains("Commits in Catalan"), "{c}");
}

/// "What held on day X" keeps the 1.19 numbers and `explain`: what didn't hold that day is counted
/// apart, and the not-valid-today factor doesn't apply to a question about another day.
#[test]
fn as_of_with_numbers_and_explain() {
    let f = Fixture::new("vigencia-cuentas");
    let (ana, ..) = with_people(&f);
    let mut db = omoikane::db::open(&f.db).unwrap();
    let project = omoikane::project::of_dir(&f.project).unwrap();
    let scope = omoikane::memory::Scope::from_project(&db, &project).unwrap();
    let o = omoikane::search::SearchOptions { scope, kind: None, tags: Vec::new(), limit: 10 };
    let (v, c) = omoikane::search::search_as_of_counted(&mut db, "shop servers", &o, None, Some("2020-03-15"), true).unwrap();
    assert_eq!(v.iter().map(|r| r.memory.id.as_str()).collect::<Vec<_>>(), [ana.as_str()]);
    assert_eq!(c.dropped_by_other_day, 2, "{c:?}");
    assert_eq!(c.returned + c.dropped_by_limit + c.dropped_by_threshold + c.dropped_by_other_day, c.candidates_seen, "{c:?}");
    assert!(c.line().contains("2 that didn't hold that day"), "{}", c.line());
    let a = v[0].explain.as_ref().and_then(|e| e.adjustments.as_ref()).expect("explained");
    assert_eq!(a.not_now, 1.0);
    // Today, Ana's ranks behind and says why.
    let (v, _) = omoikane::search::search_as_of_counted(&mut db, "shop servers", &o, None, None, true).unwrap();
    let a = v.iter().find(|r| r.memory.id == ana).and_then(|r| r.explain.as_ref()).and_then(|e| e.adjustments.as_ref()).unwrap();
    assert_eq!(a.not_now, omoikane::validity::NOT_NOW_FACTOR);
    drop(db);

    // And the CLI says it.
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_omoi"))
        .args(["search", "shop", "servers", "--as-of", "2020-03-15", "--explain"])
        .env("OMOIKANE_DB", &f.db)
        .env("OMOIKANE_LANG", "en")
        .current_dir(&f.project)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}{}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("Ana runs the shop servers") && !out.contains("Luis runs"), "{out}");
    assert!(out.contains("2 that didn't hold that day"), "{out}");
}


/// 1.21: an impossible date that came in `extra` (a peer, a copy) is ignored the same way by the SQL
/// filter of `context` (session start) and by the reader (`from_column`): the memory has no validity
/// and holds, instead of being hidden as "not yet" or "ended" by a text comparison.
#[test]
fn impossible_dates_are_ignored_by_context_like_by_the_reader() {
    let dir = common::TempDir::new("vigencia-imposible");
    let mut db = omoikane::db::open(&dir.join("o.db")).unwrap();
    let mut ids = Vec::new();
    for (title, valid) in [
        ("Desde un mes 99", json!({ "from": "2999-99-99" })),
        ("Desde un 30 de febrero", json!({ "from": "2999-02-30" })),
        ("Hasta un 30 de febrero", json!({ "until": "2020-02-30" })),
        ("Hasta un día de verdad", json!({ "until": "2020-02-28" })),
    ] {
        let n = omoikane::memory::NewMemory { project: String::new(), kind: Some(omoikane::memory::Kind::Preference), title: title.into(), content: "Algo.".into(), ..Default::default() };
        let m = omoikane::memory::save(&mut db, n, None).unwrap();
        db.execute("UPDATE memory SET extra = ?2 WHERE id = ?1", rusqlite::params![m.id, json!({ "valid": valid }).to_string()]).unwrap();
        ids.push(m.id);
    }
    let context: Vec<String> = omoikane::memory::context(&db, &omoikane::memory::Scope::All, 30).unwrap().into_iter().map(|m| m.title).collect();
    for t in ["Desde un mes 99", "Desde un 30 de febrero", "Hasta un 30 de febrero"] {
        assert!(context.iter().any(|c| c == t), "{t}: {context:?}");
    }
    assert!(!context.iter().any(|c| c == "Hasta un día de verdad"), "a real date still ends it: {context:?}");
    for id in &ids[..3] {
        assert_eq!(omoikane::memory::get(&db, id).unwrap().valid, None);
    }
}

/// 1.21: "what held on day X" doesn't stop at the first 200 candidates: with 250 better matches that
/// only hold from 2021, the one that held in 2020 (and ranks after them) is still found.
#[test]
fn as_of_looks_past_the_first_candidates() {
    let f = Fixture::new("vigencia-mas-alla");
    let mut db = omoikane::db::open(&f.db).unwrap();
    let project = omoikane::project::of_dir(&f.project).unwrap();
    let valid = |from: &str, until: Option<&str>| Some(omoikane::validity::Validity { from: Some(from.into()), until: until.map(Into::into) });
    for i in 0..250 {
        let n = omoikane::memory::NewMemory {
            project: project.clone(),
            kind: Some(omoikane::memory::Kind::Fact),
            title: format!("Shop servers {i}"),
            content: format!("shop servers shop servers note {i}"),
            valid: valid("2021-01-01", None),
            ..Default::default()
        };
        omoikane::memory::save(&mut db, n, None).unwrap();
    }
    let n = omoikane::memory::NewMemory {
        project: project.clone(),
        kind: Some(omoikane::memory::Kind::Fact),
        title: "Ana".into(),
        content: "A long note about many other things of the daily work that, in passing, mentions the shop servers.".into(),
        valid: valid("2019-01-01", Some("2020-06-30")),
        ..Default::default()
    };
    omoikane::memory::save(&mut db, n, None).unwrap();
    let scope = omoikane::memory::Scope::from_project(&db, &project).unwrap();
    let o = omoikane::search::SearchOptions { scope, kind: None, tags: Vec::new(), limit: 5 };
    let (v, c) = omoikane::search::search_as_of_counted(&mut db, "shop servers", &o, None, Some("2020-03-15"), false).unwrap();
    assert_eq!(v.iter().map(|r| r.memory.title.as_str()).collect::<Vec<_>>(), ["Ana"], "{c:?}");
    assert_eq!(c.returned + c.dropped_by_limit + c.dropped_by_threshold + c.dropped_by_other_day, c.candidates_seen, "{c:?}");
}
