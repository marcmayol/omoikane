//! 1.23: what agents proposed on memories the person verified (`proposals`): seeing it, accepting it and
//! rejecting it.

mod common;
mod protected;

use omoikane::memory::{self, Changes, Kind, NewMemory, Scope};
use omoikane::protection::Actor;
use omoikane::recall::{self, HookInput};
use omoikane::{db, project, proposals};
use protected::{Env, changed};
use rusqlite::Connection;
use serde_json::{Value, json};

const GONE: &str = "that proposal isn't there any more";

fn accept(db: &mut Connection, id: &str, n: i64, verify: Option<&str>) -> Result<memory::Accepted, String> {
    memory::accept_proposal(db, &Scope::All, id, n, verify, None).map_err(|e| e.to_string())
}

fn reject(db: &mut Connection, id: &str, n: i64, why: &str) -> Result<(), String> {
    proposals::reject(db, &Scope::All, id, n, why).map_err(|e| e.to_string())
}

/// The agent proposes it; its number.
fn propose(e: &Env, from: &str, args: Value) -> i64 {
    let r = e.agent(from, "update", args);
    assert_eq!(r["proposed"], true, "{r}");
    r["proposal"].as_i64().unwrap()
}

#[test]
fn accepting_a_text() {
    let mut e = Env::new("p-accept");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["net"]);
    let n = propose(&e, &p, json!({ "id": id, "content": "It is 81.", "reason": "it moved" }));
    let stale = propose(&e, &p, json!({ "id": id, "content": "It is 82." }));
    let r = accept(&mut e.db, &id, n, None).unwrap();
    assert_eq!((r.memory.content.as_str(), r.memory.verified.is_some(), r.memory.tags.clone()), ("It is 81.", false, vec!["net".to_string()]));
    let h = memory::history(&e.db, &id).unwrap();
    assert_eq!((h[0].content.as_str(), h[0].reason.as_deref()), ("It is 80.", Some("it moved")));
    let found: i64 = e.db.query_row("SELECT count(*) FROM memory_fts WHERE memory_fts MATCH '81'", [], |f| f.get(0)).unwrap();
    assert_eq!(found, 1, "the word index has it");
    // Twice: once. And the other one, made on the text there was before, can only be rejected.
    assert_eq!(accept(&mut e.db, &id, n, None).unwrap_err(), GONE);
    let v = proposals::waiting(&e.db, &Scope::All, None).unwrap();
    assert_eq!((v.len(), v[0].proposal.n, v[0].stale), (1, stale, true));
    assert!(v[0].diff.contains("- It is 81.") && v[0].diff.contains("+ It is 82."), "against the text there is now: {}", v[0].diff);
    assert!(accept(&mut e.db, &id, stale, None).unwrap_err().contains("can't be accepted"));
    reject(&mut e.db, &id, stale, "").unwrap();
    // Verifying it in the same step: protected again.
    e.verify(&id);
    let n = propose(&e, &p, json!({ "id": id, "title": "Ports", "kind": "gotcha", "content": "Three." }));
    let m = accept(&mut e.db, &id, n, Some("Ana")).unwrap().memory;
    assert_eq!((m.title.as_str(), m.kind_str(), m.verified.as_ref().map(|v| v.by.as_str())), ("Ports", "gotcha", Some("Ana")));
    assert!(memory::get(&e.db, &id).unwrap().verified.is_some());
}

#[test]
fn accepting_a_forget() {
    let mut e = Env::new("p-forget");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &[]);
    let n = e.agent(&p, "forget", json!({ "id": id }))["proposal"].as_i64().unwrap();
    assert!(accept(&mut e.db, &id, n, Some("Ana")).unwrap_err().contains("nothing to verify"));
    // What doesn't change the text doesn't leave it out of date.
    e.agent(&p, "update", json!({ "id": id, "tags": ["net"], "evidence": [{ "kind": "user-said", "detail": "80" }] }));
    accept(&mut e.db, &id, n, None).unwrap();
    assert!(memory::get(&e.db, &id).is_err());
    assert_eq!(memory::trash(&e.db).unwrap().len(), 1);
    assert_eq!(accept(&mut e.db, &id, n, None).unwrap_err(), GONE);
}

#[test]
fn a_number_is_never_used_twice() {
    let mut e = Env::new("p-number");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &[]);
    let n = propose(&e, &p, json!({ "id": id, "content": "Harmless." }));
    memory::forget(&mut e.db, &id).unwrap();
    memory::restore(&mut e.db, &id, None).unwrap();
    assert!(e.get(&id).verified.is_some());
    let other = propose(&e, &p, json!({ "id": id, "content": "Something else." }));
    assert_ne!(n, other);
    assert_eq!(accept(&mut e.db, &id, n, None).unwrap_err(), GONE);
    assert_eq!(reject(&mut e.db, &id, n, "").unwrap_err(), GONE);
    assert_eq!(e.get(&id).content, "It is 80.");
}

#[test]
fn a_text_written_for_one_place_isnt_accepted_in_another() {
    let mut e = Env::new("p-place");
    let (a, a2) = (e.a.clone(), e.a2.clone());
    // The memory to another project of the same space, its project to another space, and who a trade one is for.
    let id = e.verified(&a, "Port", "It is 80.", &[]);
    let n = propose(&e, &a, json!({ "id": id, "content": "Of acme." }));
    e.person(&a, "update", json!({ "id": id, "project": a2 }));
    assert!(accept(&mut e.db, &id, n, None).unwrap_err().contains("moved"));
    e.person(&a, "update", json!({ "id": id, "project": a }));
    let v = proposals::waiting(&e.db, &Scope::All, None).unwrap();
    assert!(!v[0].stale, "back where it was, it holds again");
    // Rejected, and proposed again once it moves: it is another one.
    reject(&mut e.db, &id, n, "no").unwrap();
    assert_eq!(e.agent(&a, "update", json!({ "id": id, "content": "Of acme." }))["proposed"], false);
    let beta = project::find_space(&e.db, "beta").unwrap();
    let project_id = project::find(&e.db, "aweb").unwrap();
    let n = propose(&e, &a, json!({ "id": id, "content": "Still of acme." }));
    project::assign_space(&e.db, project_id, Some(beta)).unwrap();
    assert!(accept(&mut e.db, &id, n, None).unwrap_err().contains("moved"));
    assert_eq!(e.agent(&a, "update", json!({ "id": id, "content": "Of acme." }))["proposed"], true);
    let trade = e.verified("", "Clippy", "Before pushing.", &["trade:rust", "trade-for:client"]);
    std::fs::write(e.dir.join("aapi").join("Cargo.toml"), "[package]").unwrap();
    let n = propose(&e, &a2, json!({ "id": trade, "content": "After pushing." }));
    e.person(&a2, "update", json!({ "id": trade, "for": "both" }));
    assert!(accept(&mut e.db, &trade, n, None).unwrap_err().contains("moved"));
}

#[test]
fn leaks_are_looked_at_again() {
    let mut e = Env::new("p-leaks");
    let p = e.p.clone();
    std::fs::write(e.dir.join("plain").join("Cargo.toml"), "[package]").unwrap();
    let id = e.verified("", "Clippy", "Before pushing.", &["trade:rust"]);
    let r = e.agent(&p, "update", json!({ "id": id, "content": "As in aapi." }));
    assert!(r["trade_leaks"].is_array(), "a leak is told as always: {r}");
    assert_eq!(proposals::count(&e.db, &Scope::All).unwrap(), 0);
    let n = propose(&e, &p, json!({ "id": id, "content": "As in zaphodcorp." }));
    // Later there is a client called that.
    project::create_space(&e.db, "zaphodcorp").unwrap();
    let error = accept(&mut e.db, &id, n, None).unwrap_err();
    assert!(error.contains("zaphodcorp"), "{error}");
    assert_eq!(e.get(&id).content, "Before pushing.");
}

/// The second one waits for the first, and finds it isn't there any more.
#[test]
fn accepted_from_two_places_at_once() {
    for op in ["text", "forget"] {
        let mut e = Env::new(&format!("p-twice-{op}"));
        let p = e.p.clone();
        let id = e.verified(&p, "Port", "It is 80.", &[]);
        let n = if op == "text" { propose(&e, &p, json!({ "id": id, "content": "It is 81." })) } else { e.agent(&p, "forget", json!({ "id": id }))["proposal"].as_i64().unwrap() };
        // Someone else has the turn to write: both wait for it.
        let others: Vec<Connection> = (0..2).map(|_| db::open(&e.dir.join("o.db")).unwrap()).collect();
        e.db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let both: Vec<_> = others
            .into_iter()
            .map(|mut c| {
                let id = id.clone();
                std::thread::spawn(move || accept(&mut c, &id, n, None).map(|_| ()))
            })
            .collect();
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(both.iter().all(|t| !t.is_finished()));
        e.db.execute_batch("COMMIT").unwrap();
        let mut r: Vec<Result<(), String>> = both.into_iter().map(|t| t.join().unwrap()).collect();
        r.sort();
        assert_eq!(r, [Ok(()), Err(GONE.to_string())], "{op}");
        if op == "text" {
            assert_eq!(memory::history(&e.db, &id).unwrap().len(), 1);
        } else {
            assert_eq!(memory::trash(&e.db).unwrap().len(), 1);
        }
    }
}

/// A failure at any point leaves the memory, its indexes and the proposal as they were.
#[test]
fn a_failure_undoes_all_of_it() {
    let mut e = Env::new("p-failure");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["net"]);
    let text = propose(&e, &p, json!({ "id": id, "content": "It is 81." }));
    let forget = e.agent(&p, "forget", json!({ "id": id }))["proposal"].as_i64().unwrap();
    for (n, verify, trigger) in [
        (text, None, "BEFORE INSERT ON meta WHEN new.k LIKE 'propuesta:%'"),
        (text, Some("Ana"), "BEFORE UPDATE ON memory WHEN new.content = 'It is 81.' AND instr(new.extra, '\"verified\"') > 0"),
        (forget, None, "AFTER INSERT ON tombstone"),
    ] {
        e.db.execute_batch(&format!("CREATE TRIGGER broken {trigger} BEGIN SELECT RAISE(ABORT, 'broken on purpose'); END")).unwrap();
        let before = e.dump();
        let r = accept(&mut e.db, &id, n, verify);
        e.db.execute_batch("DROP TRIGGER broken").unwrap();
        assert!(r.as_ref().is_err_and(|x| x.contains("broken")), "{trigger}: {r:?}");
        assert_eq!(changed(&before, &e.dump()), Vec::<String>::new(), "{trigger}");
    }
    accept(&mut e.db, &id, text, None).unwrap();
}

#[test]
fn from_the_command_line() {
    let mut e = Env::new("p-cli");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &[]);
    assert!(e.cli(&p, &["proposals"]).contains("no proposals waiting"));
    propose(&e, &p, json!({ "id": id, "content": "It is 81.", "reason": "it moved" }));
    e.agent(&p, "forget", json!({ "id": id }));
    let out = e.cli(&p, &["proposals"]);
    for x in ["- It is 80.", "+ It is 81.", "why: it moved", "forget «Port»", "omoi proposals accept"] {
        assert!(out.contains(x), "{x}: {out}");
    }
    let v: Value = serde_json::from_str(&e.cli(&p, &["proposals", "list", "--json"])).unwrap();
    assert_eq!((v.as_array().unwrap().len(), &v[0]["n"], &v[0]["op"], &v[1]["op"]), (2, &json!(1), &json!("text"), &json!("forget")));
    // An agent's shell sees them, and decides nothing.
    assert_eq!(e.shell(&p, &["proposals"]).0, 0);
    let before = e.dump();
    for args in [["proposals", "accept", &id, "1"], ["proposals", "reject", &id, "1"]] {
        let (code, _, err) = e.shell(&p, &args);
        assert_eq!((code, err.contains("for a person")), (1, true), "{err}");
    }
    assert_eq!(changed(&before, &e.dump()), Vec::<String>::new());
    // Told where the agent and the person look.
    assert!(e.cli(&p, &["doctor"]).contains("2 proposals waiting"));
    assert_eq!(e.agent(&p, "get", json!({ "id": id }))["proposals"], 2);
    assert_eq!(e.agent(&p, "context", json!({}))["proposals_waiting"], 2);
    let start = recall::on_session_start(&mut e.db, &p, &HookInput { session_id: "s".into(), ..Default::default() }).unwrap().unwrap();
    assert!(start.contains("Proposals waiting for the user: 2."), "{start}");
    e.cli(&p, &["proposals", "reject", &id, "2", "--reason", "it is right"]);
    let r = e.agent(&p, "forget", json!({ "id": id }));
    assert_eq!((&r["proposed"], &r["rejected"]["reason"]), (&json!(false), &json!("it is right")));
    let out = e.cli(&p, &["proposals", "accept", &id[..12], "1", "--verify"]);
    assert!(out.contains("verified by"), "{out}");
    assert_eq!((e.get(&id).content.as_str(), e.get(&id).verified.is_some()), ("It is 81.", true));
}

#[test]
fn another_space_isnt_told() {
    let mut e = Env::new("p-told");
    let (a, b) = (e.a.clone(), e.b.clone());
    let id = e.verified("", "Style", "Short.", &[]);
    propose(&e, &a, json!({ "id": id, "content": "Long.", "reason": "Acme asked for it" }));
    let start = |e: &mut Env, from: &str| recall::on_session_start(&mut e.db, from, &HookInput { session_id: "s".into(), ..Default::default() }).unwrap().unwrap_or_default();
    assert!(start(&mut e, &a).contains("Proposals waiting for the user: 1."));
    assert!(!start(&mut e, &b).contains("Proposals waiting"));
    for from in [&a, &b] {
        let mine = from == &a;
        assert_eq!(e.agent(from, "get", json!({ "id": id })).get("proposals").is_some(), mine);
        assert_eq!(e.agent(from, "context", json!({})).get("proposals_waiting").is_some(), mine);
        assert_eq!(e.cli(from, &["proposals"]).contains("Acme asked for it"), mine);
    }
    let o = e.command(&b, &["proposals", "accept", &id, "1"]).output().unwrap();
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains(GONE));
    // A memory that isn't seen from there, the same.
    let theirs = e.verified(&a, "Theirs", "x", &[]);
    let n = propose(&e, &a, json!({ "id": theirs, "content": "y" }));
    let o = e.command(&b, &["proposals", "reject", &theirs, &n.to_string()]).output().unwrap();
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains(GONE));
}

#[test]
fn turning_it_off_leaves_them_to_be_decided() {
    let mut e = Env::new("p-off");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &[]);
    let n = propose(&e, &p, json!({ "id": id, "content": "It is 81." }));
    e.cli(&p, &["verify", "--protect", "off"]);
    assert!(e.cli(&p, &["doctor"]).contains("not protected; 1 proposals waiting"));
    memory::update(&mut e.db, &id, Changes { pinned: Some(true), actor: Actor::Agent, ..Default::default() }, None).unwrap();
    accept(&mut e.db, &id, n, None).unwrap();
    let other = memory::save(&mut e.db, NewMemory { project: p.clone(), kind: Some(Kind::Fact), title: "x".into(), content: "y".into(), ..Default::default() }, None).unwrap();
    assert!(other.verified.is_none());
}

/// What isn't seen from there isn't proposed either, nor does it answer what the person said about it.
#[test]
fn not_on_another_spaces_memory() {
    let mut e = Env::new("p-foreign");
    let (a, b) = (e.a.clone(), e.b.clone());
    let id = e.verified(&b, "Beta port", "It is 80.", &[]);
    let n = propose(&e, &b, json!({ "id": id, "content": "81." }));
    reject(&mut e.db, &id, n, "beta says no").unwrap();
    let before = e.dump();
    for args in [vec!["forget", &id, "--yes"], vec!["update", &id, "--content", "81."]] {
        let (code, out, err) = e.shell(&a, &args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(!format!("{out}{err}").contains("beta says no"), "{out}{err}");
    }
    assert_eq!(changed(&before, &e.dump()).into_iter().filter(|c| c.contains("propuesta")).collect::<Vec<_>>(), Vec::<String>::new());
}

/// Moved, or no longer verified, between reading it and proposing: nothing is left.
#[test]
fn it_moved_before_proposing() {
    let mut e = Env::new("p-moved");
    let (a, b) = (e.a.clone(), e.b.clone());
    let id = e.verified(&a, "Port", "It is 80.", &[]);
    let read = e.get(&id);
    let text = || proposals::Wanted::Text { title: "Port".into(), content: "81.".into(), kind: "fact".into(), leaks_allowed: false };
    memory::update(&mut e.db, &id, Changes { project: Some(b), ..Default::default() }, None).unwrap();
    assert!(proposals::add(&mut e.db, &Scope::All, &read, text(), "", "test").is_err());
    memory::update(&mut e.db, &id, Changes { project: Some(a), ..Default::default() }, None).unwrap();
    omoikane::verified::unverify(&mut e.db, &id).unwrap();
    assert!(proposals::add(&mut e.db, &Scope::All, &read, text(), "", "test").is_err());
    assert_eq!(proposals::count(&e.db, &Scope::All).unwrap(), 0);
}

/// Accepting a title doesn't rewrite the text there was, and what would not be stored as shown isn't accepted.
#[test]
fn accepted_as_shown() {
    let mut e = Env::new("p-shown");
    let p = e.p.clone();
    let secret = format!("AKIA{}", "Q3EGRIPWML7X2VBN");
    let id = e.save(&p, "Port", "x", &[]);
    // Saved with the redaction off.
    e.db.execute("UPDATE memory SET content = ?2 WHERE id = ?1", rusqlite::params![id, format!("The key is {secret}")]).unwrap();
    e.verify(&id);
    let n = propose(&e, &p, json!({ "id": id, "title": "Key" }));
    let m = accept(&mut e.db, &id, n, Some("Ana")).unwrap().memory;
    assert_eq!((m.title.as_str(), m.content.contains(&secret), m.verified.is_some()), ("Key", true, true));
    let n = propose(&e, &p, json!({ "id": id, "content": "None." }));
    e.db.execute("UPDATE meta SET v = replace(v, 'None.', ?1) WHERE k LIKE 'propuesta:%'", [&format!("Now {secret}")]).unwrap();
    assert!(accept(&mut e.db, &id, n, Some("Ana")).unwrap_err().contains("as it was shown"));
    assert_eq!(proposals::count(&e.db, &Scope::All).unwrap(), 1);
}

/// Another client's proposals aren't counted: neither in the limit nor by `doctor`.
#[test]
fn each_space_has_its_own_queue() {
    let mut e = Env::new("p-queue");
    let (a, b) = (e.a.clone(), e.b.clone());
    let id = e.verified("", "Everyone's", "x", &[]);
    for i in 0..proposals::MAX_WAITING {
        propose(&e, &a, json!({ "id": id, "content": format!("From a, {i}.") }));
    }
    assert!(e.call(&a, "update", json!({ "id": id, "content": "One more." }), Actor::Agent).1);
    assert!(e.cli(&b, &["doctor"]).contains("; 0 proposals"));
    assert!(e.cli(&a, &["doctor"]).contains("; 20 proposals"));
    propose(&e, &b, json!({ "id": id, "content": "From b." }));
}
