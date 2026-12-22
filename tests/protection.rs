//! 1.23: verified memories, protected from agents (`protection`): what each way in leaves as a proposal
//! (`proposals`), what it refuses, and that a refusal writes nothing.

mod common;
mod protected;

use omoikane::memory::{self, Changes, Kind, NewMemory, Scope};
use omoikane::protection::{self, Actor};
use omoikane::proposals;
use omoikane::verdicts::{self, CONTRADICTS, SUPERSEDED};
use omoikane::{db, project, verified};
use rusqlite::Connection;
use protected::{Env, changed};
use serde_json::{Value, json};

#[test]
fn off_an_agent_does_what_it_always_did() {
    let mut e = Env::off("off");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["x"]);
    let r = e.agent(&p, "update", json!({ "id": id, "content": "It is 81.", "tags": ["y"], "reason": "changed" }));
    assert!(r["unverified"].as_str().unwrap().contains("Ana"), "{r}");
    assert_eq!((e.get(&id).content.as_str(), e.get(&id).verified.is_some()), ("It is 81.", false));
    e.verify(&id);
    assert_eq!(e.agent(&p, "forget", json!({ "id": id }))["forgotten"], json!(id));
}

#[test]
fn a_new_text_waits_for_the_person() {
    let mut e = Env::new("text");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.\nOver TCP.", &["net"]);
    e.agent(&p, "context", json!({}));
    let before = e.dump();
    let r = e.agent(&p, "update", json!({ "id": id, "replace": [{ "find": "80", "with": "81" }], "reason": "it moved" }));
    assert_eq!((&r["proposed"], &r["proposal"], &r["id"]), (&json!(true), &json!(1), &json!(id)), "{r}");
    assert_eq!(changed(&before, &e.dump()), [format!("meta: propuesta:{id}"), "meta: propuesta_ultima".into()]);
    let v = proposals::waiting(&e.db, &e.scope(&p), None).unwrap();
    assert_eq!((v[0].proposal.content.as_str(), v[0].proposal.reason.as_str(), v[0].stale), ("It is 81.\nOver TCP.", "it moved", false));
    assert!(v[0].diff.contains("- It is 80.") && v[0].diff.contains("+ It is 81."), "{}", v[0].diff);
    // The same one again: the same number, and nothing written.
    let before = e.dump();
    assert_eq!(e.agent(&p, "update", json!({ "id": id, "content": "It is 81.\nOver TCP.", "reason": "other words" }))["proposal"], 1);
    assert_eq!(changed(&before, &e.dump()), Vec::<String>::new());
    // The title, the kind and `append`, each on its own.
    for (n, args) in [(2, json!({ "title": "Ports" })), (3, json!({ "kind": "gotcha" })), (4, json!({ "append": "And UDP." }))] {
        let mut args = args;
        args["id"] = json!(id);
        assert_eq!(e.agent(&p, "update", args)["proposal"], n);
    }
    // Rejected: the agent proposing it again is told, and why.
    proposals::reject(&mut e.db, &Scope::All, &id, 1, "no, 80").unwrap();
    let before = e.dump();
    let r = e.agent(&p, "update", json!({ "id": id, "content": "It is 81.\nOver TCP." }));
    assert_eq!((&r["proposed"], &r["rejected"]["reason"]), (&json!(false), &json!("no, 80")), "{r}");
    assert_eq!(changed(&before, &e.dump()), Vec::<String>::new());
    let m = e.get(&id);
    assert_eq!((m.title.as_str(), m.content.as_str(), m.verified.is_some()), ("Port", "It is 80.\nOver TCP.", true));
    // As the person, it is changed.
    e.person(&p, "update", json!({ "id": id, "content": "It is 82." }));
    assert_eq!(e.get(&id).content, "It is 82.");
}

#[test]
fn forgetting_waits_for_the_person() {
    let mut e = Env::new("forget");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["port"]);
    e.save(&p, "Other", "See [[port]].", &[]);
    e.agent(&p, "context", json!({}));
    let before = e.dump();
    let r = e.agent(&p, "forget", json!({ "id": id }));
    assert_eq!((&r["proposed"], &r["op"], &r["proposal"]), (&json!(true), &json!("forget"), &json!(1)), "{r}");
    assert!(r["consequences"]["broken_links"].is_object() || r["consequences"]["broken_links"].is_array(), "{r}");
    assert_eq!(changed(&before, &e.dump()), [format!("meta: propuesta:{id}"), "meta: propuesta_ultima".into()]);
    assert_eq!(e.agent(&p, "forget", json!({ "id": id, "dry_run": true }))["would_forget"], json!(id));
    // From a shell: `--purge` is refused, and forgetting it, the same proposal.
    e.shell_refused(&p, &["forget", &id, "--yes", "--purge"]);
    let (code, out, _) = e.shell(&p, &["forget", &id, "--yes", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["proposal"], 1);
    assert_eq!(e.person(&p, "forget", json!({ "id": id }))["forgotten"], json!(id));
    assert_eq!(e.meta(&format!("propuesta:{id}")), None);
}

#[test]
fn a_text_with_anything_else_is_refused_whole() {
    let mut e = Env::new("mixed");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["net"]);
    let other = e.save(&p, "Other", "Nothing to do with it.", &[]);
    for more in [
        json!({ "tags": ["net", "new"] }),
        json!({ "paths": ["src/a.rs"] }),
        json!({ "pinned": true }),
        json!({ "data": { "a": 1 } }),
        json!({ "project": "" }),
        json!({ "valid_until": "2030-01-01" }),
        json!({ "evidence": [{ "kind": "user-said", "detail": "81" }] }),
        json!({ "compatible": [other] }),
        json!({ "supersedes": [other] }),
        json!({ "absorb": [other] }),
        json!({ "trade": "rust" }),
    ] {
        let mut args = more;
        args["id"] = json!(id);
        args["content"] = json!("It is 81.");
        e.refused(&p, "update", args);
    }
    // What says the same as now doesn't count.
    let r = e.agent(&p, "update", json!({ "id": id, "content": "It is 81.", "tags": ["#Net"], "pinned": false, "project": p, "data": null, "kind": "fact" }));
    assert_eq!(r["proposed"], true, "{r}");
    // And the same text isn't a new text: the rest is applied.
    let r = e.agent(&p, "update", json!({ "id": id, "content": "It is 80.", "pinned": true }));
    assert_eq!((r.get("proposed"), e.get(&id).pinned, e.get(&id).verified.is_some()), (None, true, true));
}

#[test]
fn what_would_take_it_out_of_recall_is_refused() {
    let mut e = Env::new("refused");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["net", "topic:port"]);
    let other = e.save(&p, "Other", "It is 81.", &[]);
    for args in [
        json!({ "id": id, "project": "" }),
        json!({ "id": id, "trade": "rust" }),
        json!({ "id": id, "valid_until": "2020-01-01" }),
        json!({ "id": id, "valid_from": "2030-01-01" }),
        json!({ "id": id, "tags": ["net"] }),
        json!({ "id": id, "tags": ["net", "topic:port", "topic:more"] }),
        json!({ "id": id, "absorb": [other], "content": "Both." }),
        json!({ "id": other, "absorb": [id], "content": "Both." }),
        json!({ "id": other, "supersedes": [id], "content": "It is 82." }),
        json!({ "id": other, "contradicts": [id], "pinned": true }),
        json!({ "id": other, "tags": ["topic:port"] }),
    ] {
        let t = e.refused(&p, "update", args);
        assert!(t.contains("«Port», verified by Ana"), "{t}");
    }
    for more in [json!({ "supersedes": [id] }), json!({ "contradicts": [id] }), json!({ "key": "port" }), json!({ "tags": ["topic:port"] })] {
        let mut args = more;
        for (k, v) in [("title", "New"), ("content", "It is 83."), ("kind", "fact")] {
            args[k] = json!(v);
        }
        args["force"] = json!(true);
        e.refused(&p, "remember", args);
    }
    verdicts::set(&e.db, &id, &other, CONTRADICTS, "", "test").unwrap();
    e.refused(&p, "decisions", json!({ "contradiction": [id, other], "keep": other, "answer": "81" }));
    // Against the other one, or both: as always.
    e.agent(&p, "decisions", json!({ "contradiction": [id, other], "keep": id, "answer": "80" }));
    // What neither moves it nor takes it out: as always, and still verified.
    e.agent(&p, "update", json!({ "id": id, "tags": ["topic:port", "new"], "paths": ["src/a.rs"], "pinned": true, "data": { "a": 1 }, "evidence": [{ "kind": "user-said", "detail": "80" }] }));
    e.agent(&p, "update", json!({ "id": id, "compatible": [other] }));
    let m = e.get(&id);
    assert_eq!((m.verified.is_some(), m.pinned, m.tags.contains(&"new".to_string())), (true, true, true));
    // The same key in another place is another memory.
    e.agent(&p, "remember", json!({ "title": "Port here", "content": "It is 90.", "kind": "fact", "key": "port", "global": true }));
    // And the person does all of it.
    e.person(&p, "update", json!({ "id": other, "supersedes": [id], "content": "It is 82." }));
    e.person(&p, "update", json!({ "id": id, "tags": [], "valid_until": "2030-01-01", "project": "" }));
}

#[test]
fn a_verified_decision_is_resolved_by_the_person() {
    let mut e = Env::new("decision");
    let p = e.p.clone();
    let id = e.save_kind(&p, Kind::Decision, "Which port?", "80 or 81.", &["open"]);
    e.verify(&id);
    e.refused(&p, "decisions", json!({ "resolve": id, "answer": "81" }));
    e.refused(&p, "update", json!({ "id": id, "tags": ["open", "blocking"] }));
    e.refused(&p, "update", json!({ "id": id, "tags": ["resolved"] }));
    e.shell_refused(&p, &["decisions", "--resolve", &id, "--answer", "81"]);
    // `tags --merge` from or to `resolved`: none of them changes, the ordinary ones either.
    let ordinary: Vec<String> = (0..3).map(|i| e.save_kind(&p, Kind::Decision, &format!("D{i}"), "x", &["done"])).collect();
    e.person(&p, "update", json!({ "id": id, "tags": ["done"] }));
    e.shell_refused(&p, &["tags", "--merge", "done", "resolved"]);
    e.person(&p, "update", json!({ "id": id, "tags": ["resolved"] }));
    e.shell_refused(&p, &["tags", "--merge", "resolved", "done"]);
    assert!(ordinary.iter().all(|o| e.get(o).tags == ["done"]));
    e.cli(&p, &["tags", "--merge", "done", "resolved"]);
    assert!(ordinary.iter().all(|o| e.get(o).tags == ["resolved"]));
}

#[test]
fn from_an_agents_shell() {
    let mut e = Env::new("shell");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["topic:port"]);
    let (code, out, _) = e.shell(&p, &["update", &id, "--content", "It is 81.", "--reason", "moved"]);
    assert_eq!((code, out.contains("proposal 1")), (2, true), "{out}");
    let (code, out, _) = e.shell(&p, &["update", &id, "--content", "It is 81.", "--json"]);
    assert_eq!((code, serde_json::from_str::<Value>(&out).unwrap()["proposal"].clone()), (2, json!(1)));
    e.shell_refused(&p, &["update", &id, "--content", "It is 81.", "--pin"]);
    e.shell_refused(&p, &["update", &id, "--valid-until", "2020-01-01", "--pin", "--data", "{\"a\":1}"]);
    e.shell_refused(&p, &["update", &id, "--global"]);
    e.shell_refused(&p, &["update", &id, "--no-tags"]);
    e.shell_refused(&p, &["remember", "--kind", "fact", "--title", "New", "--key", "port", "It is 90."]);
    e.shell_refused(&p, &["remember", "--kind", "fact", "--title", "New", "--tag", "topic:port", "It is 90."]);
    e.shell_refused(&p, &["tui"]);
    let file = e.dir.join("export.json");
    std::fs::write(&file, e.cli(&p, &["export"])).unwrap();
    let file = file.to_str().unwrap();
    e.shell_refused(&p, &["import", file]);
    e.shell_refused(&p, &["import", "--okf", e.dir.to_str().unwrap()]);
    e.shell_refused(&p, &["import", "--obsidian", e.dir.to_str().unwrap()]);
    let (code, _, err) = e.shell(&p, &["import", file, "--dry-run"]);
    assert_eq!(code, 0, "{err}");
    // In the person's terminal, all of it.
    e.cli(&p, &["update", &id, "--content", "It is 81.", "--pin"]);
    e.cli(&p, &["import", file]);
}

#[test]
fn only_the_person_turns_it_on_or_off() {
    let e = Env::off("switch");
    let p = e.p.clone();
    for v in verified::AGENT_ENV_VARS {
        for m in ["on", "off"] {
            let o = e.command(&p, &["verify", "--protect", m]).env(v, "1").output().unwrap();
            assert!(!o.status.success(), "{v} {m}");
        }
    }
    assert!(!protection::is_on(&e.db).unwrap());
    assert!(e.cli(&p, &["verify", "--protect", "on"]).contains("are protected"));
    assert!(protection::is_on(&e.db).unwrap());
    let o = e.command(&p, &["verify", "--protect", "status", "--json"]).env("CLAUDECODE", "1").output().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&o.stdout).unwrap(), json!({ "protect": true }));
    e.cli(&p, &["verify", "--protect", "off"]);
    assert!(!protection::is_on(&e.db).unwrap());
    assert!(!e.command(&p, &["verify"]).output().unwrap().status.success(), "without an id, only --protect");
}

#[test]
fn only_a_seal_that_holds_protects() {
    let mut e = Env::new("seal");
    let p = e.p.clone();
    let plain = e.save(&p, "Plain", "One.", &[]);
    let expired = e.verified(&p, "Expired", "Two.", &[]);
    e.person(&p, "update", json!({ "id": expired, "content": "Two bis." }));
    // Someone else's: written with a signature that isn't this database's.
    let foreign = e.verified(&p, "Foreign", "Three.", &[]);
    e.db.execute("UPDATE memory SET content = 'Three, edited underneath.' WHERE id = ?1", [&foreign]).unwrap();
    for id in [plain, expired, foreign] {
        assert!(e.get(&id).verified.is_none());
        let r = e.agent(&p, "update", json!({ "id": id, "content": "Changed.", "pinned": true }));
        assert_eq!((r.get("proposed"), e.get(&id).content.as_str()), (None, "Changed."));
    }
}

#[test]
fn a_request_with_an_error_proposes_nothing() {
    let mut e = Env::new("errors");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &[]);
    e.agent(&p, "context", json!({}));
    let before = e.dump();
    for args in [json!({ "replace": [{ "find": "nothing", "with": "x" }] }), json!({ "title": "  " }), json!({ "content": "x".repeat(70_000) }), json!({ "content": "x", "valid_from": "tomorrow" })] {
        let mut args = args;
        args["id"] = json!(id);
        let (v, error) = e.call(&p, "update", args.clone(), Actor::Agent);
        assert!(error, "{}: {v}", args.to_string().chars().take(80).collect::<String>());
    }
    assert_eq!(changed(&before, &e.dump()), Vec::<String>::new());
    // Twenty, and no more.
    for i in 0..proposals::MAX_WAITING {
        e.agent(&p, "update", json!({ "id": id, "content": format!("It is {i}.") }));
    }
    let (v, error) = e.call(&p, "update", json!({ "id": id, "content": "One more." }), Actor::Agent);
    assert!(error && v.as_str().unwrap().contains("20 proposals"), "{v}");
}

#[test]
fn a_secret_never_gets_to_the_proposal() {
    let mut e = Env::new("secret");
    let p = e.p.clone();
    let id = e.verified(&p, "Token", "Ask Ana.", &[]);
    let token = "gh~p_abcdefghijklmnopqrstuvwxyz0123456789".replace('~', "");
    e.agent(&p, "update", json!({ "id": id, "content": format!("It is {token}"), "reason": format!("was {token}") }));
    let v = e.meta(&format!("propuesta:{id}")).unwrap();
    assert!(!v.contains(&token) && v.contains("It is "), "{v}");
}

#[test]
fn each_space_sees_its_own_proposals() {
    let mut e = Env::new("visible");
    let (a, a2, b, p) = (e.a.clone(), e.a2.clone(), e.b.clone(), e.p.clone());
    let id = e.verified("", "Style", "Short.", &[]);
    for (from, n) in [(&a, 1), (&b, 2), (&p, 3)] {
        let r = e.agent(from, "update", json!({ "id": id, "content": "Long.", "reason": format!("asked by client {n}") }));
        assert_eq!(r["proposal"], n, "the same text from another space is another proposal");
    }
    let seen = |s: &Scope| -> Vec<i64> { proposals::waiting(&e.db, s, None).unwrap().iter().map(|x| x.proposal.n).collect() };
    assert_eq!((seen(&e.scope(&a)), seen(&e.scope(&a2)), seen(&e.scope(&b)), seen(&e.scope(&p)), seen(&Scope::All)), (vec![1], vec![1], vec![2], vec![3], vec![1, 2, 3]));
    let from_b = e.scope(&b);
    let gone = proposals::reject(&mut e.db, &from_b, &id, 99, "").unwrap_err().to_string();
    assert_eq!(proposals::reject(&mut e.db, &from_b, &id, 1, "").unwrap_err().to_string(), gone, "one from another space answers like one that isn't there");
    assert_eq!(memory::accept_proposal(&mut e.db, &from_b, &id, 1, None, None).unwrap_err().to_string(), gone);
    // A rejection isn't told to another space either.
    let from_a = e.scope(&a);
    proposals::reject(&mut e.db, &from_a, &id, 1, "acme says no").unwrap();
    let r = e.agent(&b, "update", json!({ "id": id, "content": "Long." }));
    assert_eq!(r["proposal"], 2, "{r}");
}

#[test]
fn a_refusal_doesnt_name_what_isnt_seen() {
    let mut e = Env::new("unseen");
    let (a, p) = (e.a.clone(), e.p.clone());
    e.verified(&a, "Secret plan", "Of acme.", &[]);
    let trade = e.save("", "Trade", "Plain.", &[]);
    // From the shell, taking acme's project out of its space.
    let (code, _, err) = e.shell(&p, &["space", "unassign", "aweb", "--force"]);
    assert_eq!(code, 1);
    assert!(err.contains("protected") && !err.contains("Secret plan"), "{err}");
    assert!(e.get(&trade).global());
}

#[test]
fn projects_and_spaces_dont_hide_a_verified_one() {
    let mut e = Env::new("spaces");
    let (a, a2, p) = (e.a.clone(), e.a2.clone(), e.p.clone());
    std::fs::write(e.dir.join("aapi").join("Cargo.toml"), "[package]").unwrap();
    std::fs::write(e.dir.join("plain").join("Cargo.toml"), "[package]").unwrap();
    for f in [&a2, &p] {
        e.cli(f, &["trades", "list"]);
    }
    e.save(&a, "Ordinary", "One.", &[]);
    let own = e.verified(&a, "Own", "Two.", &[]);
    e.shell_refused(&a, &["projects", "merge", "aweb", "aapi"]);
    e.shell_refused(&a, &["projects", "merge", "aapi", "aweb"]);
    std::fs::create_dir(e.dir.join("moved")).unwrap();
    e.shell_refused(&a, &["projects", "move", "aweb", e.dir.join("moved").to_str().unwrap()]);
    e.shell_refused(&a, &["space", "assign", "beta", "aweb", "--force"]);
    e.shell_refused(&a, &["space", "unassign", "aweb", "--force"]);
    e.cli(&a, &["forget", &own, "--yes"]);
    // Without its own ones: the trade ones that only clients, or only personal projects, see.
    let personal = e.verified("", "Personal", "Three.", &["trade:rust", "trade-for:personal"]);
    e.shell_refused(&p, &["space", "assign", "acme", "plain"]);
    e.shell_refused(&p, &["trades", "set", "web"]);
    e.shell_refused(&p, &["trades", "remove", "rust"]);
    e.cli(&p, &["forget", &personal, "--yes"]);
    let client = e.verified("", "Client", "Four.", &["trade:rust", "trade-for:client"]);
    e.shell_refused(&a2, &["space", "unassign", "--force"]);
    e.cli(&p, &["forget", &client, "--yes"]);
    // And one of the space itself.
    let acme = project::find_space(&e.db, "acme").unwrap();
    let shared = memory::save(&mut e.db, NewMemory { space_id: Some(acme), kind: Some(Kind::Fact), title: "Of acme".into(), content: "Five.".into(), ..Default::default() }, None).unwrap().id;
    e.verify(&shared);
    e.shell_refused(&a2, &["space", "unassign", "--force"]);
    e.cli(&p, &["forget", &shared, "--yes"]);
    // Nothing is lost now: an agent's shell does it as always.
    let (code, _, err) = e.shell(&a2, &["space", "unassign", "--force"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = e.shell(&p, &["trades", "set", "web"]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn restoring_doesnt_get_round_it() {
    let mut e = Env::new("restore");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["topic:port"]);
    // One that superseded it, and one with its key, both in the trash since before.
    let newer = e.save(&p, "Newer", "It is 81.", &[]);
    verdicts::set(&e.db, &id, &newer, SUPERSEDED, "", "test").unwrap();
    e.person(&p, "forget", json!({ "id": newer }));
    e.refused(&p, "update", json!({ "id": newer, "restore": true }));
    e.shell_refused(&p, &["restore", &newer]);
    let same_key = e.save(&p, "Same key", "It is 82.", &["topic:port"]);
    e.person(&p, "forget", json!({ "id": same_key }));
    e.refused(&p, "update", json!({ "id": same_key, "restore": true }));
    let plain = e.save(&p, "Plain", "x", &[]);
    e.person(&p, "forget", json!({ "id": plain }));
    e.agent(&p, "update", json!({ "id": plain, "restore": true }));
    e.person(&p, "update", json!({ "id": newer, "restore": true }));
}

#[test]
fn trades_by_what_they_end_up_as() {
    let mut e = Env::new("trades");
    let a = e.a.clone();
    for n in ["aweb", "plain"] {
        std::fs::write(e.dir.join(n).join("Cargo.toml"), "[package]").unwrap();
    }
    let id = e.verified("", "Clippy", "Before pushing.", &["trade:rust", "trade:web", "trade-for:client"]);
    e.refused(&a, "update", json!({ "id": id, "for": "personal" }));
    e.refused(&a, "update", json!({ "id": id, "for": "both" }));
    e.refused(&a, "update", json!({ "id": id, "trade": "android" }));
    e.refused(&a, "update", json!({ "id": id, "trade": "", "project": a }));
    // The same ones, in another order.
    e.agent(&a, "update", json!({ "id": id, "tags": ["trade:web", "trade-for:client", "trade:rust", "extra"] }));
    assert!(e.get(&id).verified.is_some() && e.get(&id).tags.contains(&"extra".to_string()));
    // Promoting a client's one makes another, and that one stays as it was.
    let theirs = e.verified(&a, "Fmt", "Not in this one.", &[]);
    let other = e.verified("", "Other", "x", &[]);
    e.refused(&a, "update", json!({ "id": theirs, "trade": "rust", "supersedes": [other] }));
    let r = e.agent(&a, "update", json!({ "id": theirs, "trade": "rust", "title": "Format", "content": "Never." }));
    assert_eq!(r["created"], true, "{r}");
    assert_eq!((e.get(&theirs).title.as_str(), e.get(&theirs).verified.is_some()), ("Fmt", true));
}

#[test]
fn the_same_key_twice_is_left_to_the_person() {
    let mut e = Env::new("keys");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &["topic:port"]);
    // As sync would leave it: written underneath.
    let newer = e.save(&p, "Something else altogether", "Nothing in common with it.", &[]);
    e.db.execute("UPDATE memory SET tags = '[\"topic:other\",\"topic:port\"]', updated_at = '2099-01-01T00:00:00.000Z' WHERE id = ?1", [&newer]).unwrap();
    let hlc = |e: &Env| -> Vec<String> { e.db.prepare("SELECT hlc FROM memory ORDER BY id").unwrap().query_map([], |f| f.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap() };
    let before = hlc(&e);
    for _ in 0..3 {
        assert_eq!(memory::resolve_repeated_keys(&e.db).unwrap(), 0);
    }
    assert_eq!((verdicts::pairs(&e.db).unwrap().len(), hlc(&e)), (0, before));
    let notices = omoikane::review::notices(&e.db, &e.scope(&p)).unwrap();
    assert!(notices.iter().any(|n| serde_json::to_value(n).unwrap().to_string().contains("both have the key «port»")), "{:?}", serde_json::to_value(&notices));
    // The agent can't write in the one that already clashes, either.
    e.refused(&p, "update", json!({ "id": newer, "content": "More." }));
    // Not even without touching its text: whatever makes it the last one changed would win it the key.
    e.refused(&p, "update", json!({ "id": newer, "data": { "revision": 2 } }));
    e.refused(&p, "update", json!({ "id": newer, "evidence": [{ "kind": "user-said", "detail": "yes" }] }));
    e.shell_refused(&p, &["update", &newer, "--data", "{\"revision\":2}"]);
    // Nor with something after it that fails.
    e.shell_refused(&p, &["update", &newer, "--data", "{\"revision\":2}", "--review-reason", "Tomorrow"]);
    protection::set(&e.db, false).unwrap();
    // Off, the newest wins, as always (`key_of` only looks at the first one).
    e.db.execute("UPDATE memory SET tags = '[\"topic:port\"]' WHERE id = ?1", [&newer]).unwrap();
    assert_eq!(memory::resolve_repeated_keys(&e.db).unwrap(), 1);
    assert_eq!(verdicts::pairs(&e.db).unwrap().len(), 1);
    assert!(e.get(&id).verified.is_some());
}

#[test]
fn proposals_go_with_their_memory() {
    let mut e = Env::new("life");
    let p = e.p.clone();
    let key = |id: &str| format!("propuesta:{id}");
    let propose = |e: &Env, id: &str| {
        e.agent(&p, "update", json!({ "id": id, "content": "Proposed." }));
        assert!(e.meta(&key(id)).is_some());
    };
    let (one, two, three, four) = (e.verified(&p, "One", "1.", &[]), e.verified(&p, "Two", "2.", &[]), e.verified(&p, "Three", "3.", &[]), e.verified(&p, "Four", "4.", &[]));
    for id in [&one, &two, &three, &four] {
        propose(&e, id);
    }
    memory::forget(&mut e.db, &one).unwrap();
    memory::absorb(&mut e.db, &four, std::slice::from_ref(&two), Changes { content: Some("2 and 4.".into()), ..Default::default() }, None).unwrap();
    memory::forget_for_good(&mut e.db, &three).unwrap();
    assert_eq!([&one, &two, &three, &four].map(|id| e.meta(&key(id)).is_some()), [false, false, false, true], "the one that stays keeps its own");
    assert!(proposals::waiting(&e.db, &Scope::All, None).unwrap()[0].stale);
    // Redacting: the proposal may carry the secret.
    let token = "gh~p_abcdefghijklmnopqrstuvwxyz0123456789".replace('~', "");
    let five = e.save(&p, "Five", "x", &[]);
    e.db.execute("UPDATE memory SET content = ?2 WHERE id = ?1", [&five, &format!("It is {token}")]).unwrap();
    e.verify(&five);
    propose(&e, &five);
    memory::redact(&mut e.db, &five, None).unwrap();
    assert_eq!(e.meta(&key(&five)), None);
    // Left behind by an earlier version that forgot it: ignored, and pruned.
    e.db.execute("INSERT INTO meta(k, v) SELECT 'propuesta:' || ?1, v FROM meta WHERE k = ?2", [&one, &key(&four)]).unwrap();
    assert_eq!(proposals::waiting(&e.db, &Scope::All, None).unwrap().len(), 1);
    assert_eq!(proposals::prune(&e.db).unwrap(), 1);
    assert!(e.meta("propuesta_ultima").is_some() && e.meta(&key(&four)).is_some());
}

#[test]
fn proposals_dont_leave_this_database() {
    let mut e = Env::new("travel");
    let p = e.p.clone();
    let id = e.verified(&p, "Port", "It is 80.", &[]);
    e.agent(&p, "update", json!({ "id": id, "content": "Unmistakable proposed words." }));
    let mut written = e.cli(&p, &["export", "--all"]);
    for (flag, name) in [("--okf", "okf"), ("--obsidian", "vault")] {
        let to = e.dir.join(name);
        e.cli(&p, &["export", flag, to.to_str().unwrap()]);
        let mut left = vec![to];
        while let Some(f) = left.pop() {
            if f.is_dir() {
                left.extend(std::fs::read_dir(&f).unwrap().map(|x| x.unwrap().path()));
            } else {
                written += &String::from_utf8_lossy(&std::fs::read(&f).unwrap());
            }
        }
    }
    assert!(written.contains("It is 80.") && !written.contains("Unmistakable") && !written.contains("propuesta"));
}

/// The person verifies it after the agent looked at it and before it writes: what decides is inside the
/// transaction, so nothing of the agent's stays.
#[test]
fn verified_while_the_agent_was_changing_it() {
    type Change = fn(&mut Connection, &str, &str) -> anyhow::Result<()>;
    let changes: [Change; 3] = [
        |db, id, _| memory::update_all(db, id, Changes { content: Some("Agent's.".into()), actor: Actor::Agent, ..Default::default() }, true, Default::default(), None).map(|_| ()),
        |db, id, _| {
            let x = memory::Extras { valid_until: Some("2020-01-01".into()), data: Some(Some(json!({ "a": 1 }))), ..Default::default() };
            memory::update_all(db, id, Changes { pinned: Some(true), actor: Actor::Agent, ..Default::default() }, true, x, None).map(|_| ())
        },
        |db, id, other| verdicts::resolve(db, id, other, &verdicts::Keep::One(other.into()), "", "test", Actor::Agent).map(|_| ()),
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let mut e = Env::new(&format!("race{n}"));
        let p = e.p.clone();
        let (id, other) = (e.save(&p, "Port", "It is 80.", &[]), e.save(&p, "Other", "Another.", &[]));
        // The seal the person puts, and the memory as it was before it.
        let write = |e: &Env, extra: &str| e.db.execute("UPDATE memory SET extra = ?2 WHERE id = ?1", [id.as_str(), extra]).unwrap();
        let read = |e: &Env| -> String { e.db.query_row("SELECT extra FROM memory WHERE id = ?1", [&id], |f| f.get(0)).unwrap() };
        let plain = read(&e);
        e.verify(&id);
        let sealed = read(&e);
        write(&e, &plain);
        let mut agents = db::open(&e.dir.join("o.db")).unwrap();
        assert!(memory::get(&agents, &id).unwrap().verified.is_none(), "what the agent saw");
        e.db.execute_batch("BEGIN IMMEDIATE").unwrap();
        write(&e, &sealed);
        let (i, o) = (id.clone(), other.clone());
        let agent = std::thread::spawn(move || change(&mut agents, &i, &o));
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(!agent.is_finished(), "it waits for the person");
        e.db.execute_batch("COMMIT").unwrap();
        let before = e.dump();
        let error = agent.join().unwrap().unwrap_err();
        assert!(protection::is_denied(&error), "{n}: {error:#}");
        assert_eq!(changed(&before, &e.dump()), Vec::<String>::new(), "{n}");
        assert!(e.get(&id).verified.is_some());
    }
}

/// The review of the code (Codex, 22-dec-2026): the ways round it that it found.
#[test]
fn verified_while_the_tui_was_open() {
    use omoikane::tui::State;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let mut e = Env::new("tui-open");
    let p = e.p.clone();
    let id = e.save(&p, "Port", "It is 80.", &[]);
    let mut agents = db::open(&e.dir.join("o.db")).unwrap();
    let mut tui = State::new(p);
    tui.load(&mut agents, None).unwrap();
    e.verify(&id);
    let mut refused = false;
    for k in ['d', 's', 'y'] {
        refused |= tui.key(KeyEvent::new(KeyCode::Char(k), KeyModifiers::NONE), &mut agents, None).is_err();
    }
    assert!(refused, "the key that forgets it");
    assert!(e.get(&id).verified.is_some());
}

#[test]
fn verified_during_an_import() {
    let mut e = Env::new("import-race");
    let p = e.p.clone();
    let id = e.save(&p, "Port", "It is 80.", &[]);
    // One whose seal isn't valid here doesn't count.
    let odd = e.save(&p, "Odd", "Sealed for another text.", &[]);
    e.db.execute("UPDATE memory SET extra = '{\"verified\":{\"by\":\"Ana\",\"at\":\"2026-01-01\",\"text\":\"nothing\"}}' WHERE id = ?1", [&odd]).unwrap();
    let odd_counts = e.get(&odd).verified.is_some();
    assert!(!odd_counts);
    let mut import = db::open(&e.dir.join("o.db")).unwrap();
    protection::guard(&import, Actor::Agent).unwrap();
    let text = |t: &str| Changes { content: Some(t.into()), ..Default::default() };
    // As the imports write: without saying who asks.
    memory::update(&mut import, &id, text("It is 81."), None).unwrap();
    e.verify(&id);
    let before = e.dump();
    assert!(memory::update(&mut import, &id, text("It is 82."), None).unwrap_err().to_string().contains("protected"));
    assert!(memory::forget(&mut import, &id).unwrap_err().to_string().contains("protected"));
    let n = NewMemory { project: p.clone(), kind: Some(Kind::Fact), title: "New".into(), content: "x".into(), ..Default::default() };
    assert!(memory::save(&mut import, n, None).is_err());
    assert_eq!(changed(&before, &e.dump()), Vec::<String>::new());
    assert!(verdicts::set(&import, &id, &odd, SUPERSEDED, "", "x").is_err());
    // Nobody else has it, the person's import neither, and turned off it lets go.
    protection::guard(&e.db, Actor::Person).unwrap();
    memory::update(&mut e.db, &odd, text("Changed."), None).unwrap();
    protection::set(&e.db, false).unwrap();
    memory::update(&mut import, &id, text("It is 82."), None).unwrap();
    // The one whose seal wasn't valid when it began, verified meanwhile: it counts too, with no other one.
    let odd = e.save(&p, "Odd again", "Sealed for another text.", &[]);
    e.db.execute("UPDATE memory SET extra = '{\"verified\":{\"by\":\"Ana\",\"at\":\"2026-01-01\",\"text\":\"nothing\"}}' WHERE id = ?1", [&odd]).unwrap();
    protection::set(&e.db, true).unwrap();
    let mut import = db::open(&e.dir.join("o.db")).unwrap();
    protection::guard(&import, Actor::Agent).unwrap();
    memory::update(&mut import, &id, text("It is 83."), None).unwrap();
    e.verify(&odd);
    assert!(memory::update(&mut import, &odd, text("Other."), None).unwrap_err().to_string().contains("protected"));
    assert!(memory::forget(&mut import, &odd).is_err());
}

/// Between checking a seal and noting it as not valid nobody can write: it would note the one just put.
#[test]
fn the_guard_of_an_import_is_set_in_one_transaction() {
    let e = Env::new("import-lock");
    let import = db::open(&e.dir.join("o.db")).unwrap();
    import.busy_timeout(std::time::Duration::ZERO).unwrap();
    e.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(protection::guard(&import, Actor::Agent).is_err(), "someone is writing");
    e.db.execute_batch("COMMIT").unwrap();
    protection::guard(&import, Actor::Agent).unwrap();
    assert!(import.is_autocommit());
}

/// With nothing verified, an agent's shell imports as always, also a file that brings a person's seals.
#[test]
fn an_agent_still_imports_with_nothing_verified() {
    let mut from = Env::off("import-from");
    let p = from.p.clone();
    for i in 0..3 {
        from.verified(&p, &format!("Memory {i}"), &format!("Text number {i}."), &[]);
    }
    let file = from.dir.join("export.json");
    std::fs::write(&file, from.cli(&p, &["export"])).unwrap();
    let e = Env::new("import-into");
    let (code, out, err) = e.shell(&e.p, &["import", file.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(e.db.query_row("SELECT count(*) FROM memory", [], |f| f.get::<_, i64>(0)).unwrap(), 3);
}

#[test]
fn an_earlier_mistake_does_not_hide_a_protected_one() {
    let mut e = Env::new("two-targets");
    let p = e.p.clone();
    let a = e.save(&p, "Plain", "Nothing.", &[]);
    let id = e.verified(&p, "Port", "It is 80.", &[]);
    for field in ["supersedes", "contradicts"] {
        e.refused(&p, "update", json!({ "id": a, "title": "Changed", field: [a, id] }));
    }
    assert_eq!(e.get(&a).title, "Plain");
}

/// `remember` with its key would replace it, even saying the same.
#[test]
fn the_same_text_by_key_is_refused_too() {
    let mut e = Env::new("key-same-text");
    let p = e.p.clone();
    e.verified(&p, "Production", "Blue-green.", &["topic:deploy"]);
    e.refused(&p, "remember", json!({ "title": "Production", "content": "Blue-green.", "kind": "fact", "key": "deploy", "data": { "a": 1 } }));
}

/// The cleanup closes a decision with what another client resolved under the same task name: its title would go
/// from one to the other.
#[test]
fn the_cleanup_does_not_cross_clients() {
    let mut e = Env::off("cleanup-spaces");
    let (a, a2, b) = (e.a.clone(), e.a2.clone(), e.b.clone());
    let open = e.save_kind(&a, Kind::Decision, "Which provider", "To decide.", &["open", "task:42"]);
    let theirs = e.save_kind(&b, Kind::Decision, "Globex leaves its provider", "Done.", &["resolved", "task:42"]);
    e.db.execute("UPDATE memory SET updated_at = '2099-01-01T00:00:00.000Z' WHERE id = ?1", [&theirs]).unwrap();
    omoikane::review::cleanup(&mut e.db).unwrap();
    assert!(!e.get(&open).content.contains("Globex") && e.get(&open).tags.contains(&"open".to_string()), "{}", e.get(&open).content);
    // Nor what a project of nobody's resolved into one that every client sees.
    let everyones = e.save_kind("", Kind::Decision, "Which bank", "To decide.", &["open", "task:43"]);
    let p = e.p.clone();
    let private = e.save_kind(&p, Kind::Decision, "My own account", "Done.", &["resolved", "task:43"]);
    e.db.execute("UPDATE memory SET updated_at = '2099-01-01T00:00:00.000Z' WHERE id = ?1", [&private]).unwrap();
    omoikane::review::cleanup(&mut e.db).unwrap();
    assert!(e.get(&everyones).tags.contains(&"open".to_string()) && !e.get(&everyones).content.contains("My own"));
    // Nor a trade one, where nobody has that trade.
    let local = e.save_kind(&a, Kind::Decision, "Which linker", "To decide.", &["open", "task:44"]);
    let trade = e.save_kind("", Kind::Decision, "The linker is lld", "Done.", &["resolved", "task:44", "trade:cobol"]);
    e.db.execute("UPDATE memory SET updated_at = '2099-01-01T00:00:00.000Z' WHERE id = ?1", [&trade]).unwrap();
    omoikane::review::cleanup(&mut e.db).unwrap();
    assert!(e.get(&local).tags.contains(&"open".to_string()) && !e.get(&local).content.contains("lld"));
    let project = e.get(&local).project_id;
    omoikane::trades::add(&e.db, project, &["cobol".to_string()]).unwrap();
    omoikane::review::cleanup(&mut e.db).unwrap();
    assert!(e.get(&local).tags.contains(&"resolved".to_string()), "where they have it, it does");
    // Within the same client, it does.
    let ours = e.save_kind(&a2, Kind::Decision, "The provider stays", "Done.", &["resolved", "task:42"]);
    e.db.execute("UPDATE memory SET updated_at = '2099-01-01T00:00:00.000Z' WHERE id = ?1", [&ours]).unwrap();
    omoikane::review::cleanup(&mut e.db).unwrap();
    assert!(e.get(&open).tags.contains(&"resolved".to_string()));
}
