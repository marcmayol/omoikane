//! What `omoi export` says when it ends about what it carries (1.24), with the real binary: what looks like
//! a secret and text nobody sees, in the fields each format writes and in no other.

mod common;

use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::process::{Command, Output, Stdio};

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
const FORMATS: [&str; 3] = ["jsonl", "okf", "obsidian"];

/// «rm» in tag characters.
fn hidden() -> String {
    "rm".chars().map(|c| char::from_u32(0xe0000 + c as u32).unwrap()).collect()
}

struct Fixture {
    dir: common::TempDir,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let dir = common::TempDir::new(&format!("sharing-{name}"));
        for p in ["repo", "client", "other"] {
            std::fs::create_dir_all(dir.join(p).join(".git")).unwrap();
        }
        Fixture { dir }
    }

    fn omoi(&self, folder: &str, args: &[&str]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_omoi"));
        for v in common::SESSION_VARS {
            c.env_remove(v);
        }
        c.args(args)
            .current_dir(self.dir.join(folder))
            .env("OMOIKANE_DB", self.dir.join("o.db"))
            .env("OMOIKANE_MODELS", self.dir.join("models"))
            .env("OMOIKANE_HOME", self.dir.join("home"))
            .env("OMOIKANE_AUTO_UPDATE", "0")
            .env("OMOIKANE_LANG", "en")
            .env("OMOIKANE_REDACT", "0")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn ok(&self, folder: &str, args: &[&str]) -> (String, String) {
        let o = self.omoi(folder, args);
        let (out, err) = (String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap());
        assert!(o.status.success(), "omoi {args:?}: {err}");
        (out, err)
    }

    fn save(&self, folder: &str, title: &str, content: &str, more: &[&str]) -> String {
        let mut a = vec!["--json", "remember", "-k", "fact", "-t", title];
        a.extend(more);
        a.push(content);
        serde_json::from_str::<Value>(&self.ok(folder, &a).0).unwrap()["id"].as_str().unwrap().to_string()
    }

    fn db(&self) -> Connection {
        omoikane::db::open(&self.dir.join("o.db")).unwrap()
    }

    /// What it says on stderr, and what it writes.
    fn export(&self, format: &str, more: &[&str]) -> (String, String) {
        let target = self.dir.join(format!("out-{format}"));
        let target = target.to_str().unwrap();
        let mut a = match format {
            "jsonl" => vec!["export", "--all"],
            "okf" => vec!["export", "--okf", target],
            _ => vec!["export", "--obsidian", target],
        };
        a.extend(more);
        let (out, err) = self.ok("repo", &a);
        (err, out)
    }

    /// The formats that warn about `id` and mention `place`.
    fn warned(&self, id: &str, place: &str) -> Vec<&'static str> {
        FORMATS
            .into_iter()
            .filter(|f| {
                let (err, _) = self.export(f, &[]);
                assert!(!err.contains(TOKEN), "{f} shows the secret: {err}");
                assert!(!err.contains(&hidden()), "{f} shows the hidden text");
                err.lines().any(|l| l.contains(id) && l.contains(place))
            })
            .collect()
    }
}

#[test]
fn a_secret_or_hidden_text_in_the_title_or_the_text_warns_in_every_format() {
    let f = Fixture::new("text");
    let clean = f.save("repo", "Nothing here", "The build needs Rust.", &[]);
    for format in FORMATS {
        assert!(!f.export(format, &[]).0.contains("before sharing"), "{format}: nothing to say yet");
    }
    let in_text = f.save("repo", "CI access", &format!("export GH_TOKEN={TOKEN}"), &[]);
    let in_title = f.save("repo", &format!("Use {TOKEN} for the deploy"), "See the wiki.", &[]);
    let unseen = f.save("repo", "Meeting notes", &format!("Ship it{} on Monday", hidden()), &[]);
    assert_eq!(f.warned(&in_text, "looks like a secret: 1 (github-token) [text]"), FORMATS);
    assert_eq!(f.warned(&in_title, "[redacted:github-token]"), FORMATS);
    assert_eq!(f.warned(&unseen, "characters nobody sees: 2 (tag) [text]"), FORMATS);
    assert!(f.warned(&clean, "").is_empty());
}

/// Each field a format may write, with a secret and with hidden text: the warning comes out in the formats
/// that write it and in no other. Put straight into the database: some can't be written from the CLI.
#[test]
fn each_format_warns_about_what_it_writes_and_nothing_else() {
    let f = Fixture::new("fields");
    for (i, bad) in [TOKEN.to_string(), format!("seen{}", hidden())].into_iter().enumerate() {
        let what = ["looks like a secret", "characters nobody sees"][i];
        let extra = |v: Value| ("UPDATE memory SET extra = ?2 WHERE id = ?1", v.to_string());
        let version = |title: &str, content: &str, tags: &str, reason: &str| {
            (
                "INSERT INTO memory_version(memory_id, version, title, content, kind, paths, tags, changed_at, reason)
                 SELECT ?1, 1, v ->> 0, v ->> 1, 'fact', '[]', v ->> 2, '2026-01-01T00:00:00.000Z', v ->> 3 FROM (SELECT ?2 AS v)",
                json!([title, content, tags, reason]).to_string(),
            )
        };
        let list = json!([bad]).to_string();
        let most = ["jsonl", "okf"];
        let cases: [(&str, (&str, String), &[&str]); 14] = [
            ("data", extra(json!({ "data": { "note": bad } })), &most),
            ("data", extra(json!({ "data": { &bad: 1 } })), &most),
            ("evidence", extra(json!({ "evidence": [{ "kind": "tested", "detail": bad }] })), &most),
            ("review reason", extra(json!({ "review_reason": bad })), &most),
            ("other data", extra(json!({ "later": { "x": [bad] } })), &["jsonl"]),
            ("other data", extra(json!({ &bad: 1 })), &["jsonl"]),
            ("other data", extra(json!({ &bad: bad })), &["jsonl"]),
            ("history", version("t", &bad, "[]", ""), &["jsonl"]),
            ("history", version(&bad, "c", "[]", ""), &["jsonl"]),
            ("history", version("t", "c", &list, ""), &["jsonl"]),
            ("history", version("t", "c", "[]", &bad), &["jsonl"]),
            ("paths", ("UPDATE memory SET paths = ?2 WHERE id = ?1", list.clone()), &FORMATS),
            ("author", ("UPDATE memory SET author = ?2 WHERE id = ?1", bad.clone()), &FORMATS),
            ("tags", ("UPDATE memory SET tags = ?2 WHERE id = ?1", list.clone()), &FORMATS),
        ];
        for (n, (place, (sql, value), formats)) in cases.into_iter().enumerate() {
            let id = f.save("repo", &format!("Case {i} {n}"), &format!("Text number {n} of round {i}."), &["--force"]);
            f.db().execute(sql, params![id, value]).unwrap();
            // Obsidian doesn't take symbols in a tag: the hidden characters stay behind.
            let formats = if place == "tags" && i == 1 { &most[..] } else { formats };
            assert_eq!(f.warned(&id, &format!("[{place}]")), formats, "{what} in {place}, case {n}");
            f.db().execute("DELETE FROM memory WHERE id = ?1", [&id]).unwrap();
        }
    }
}

/// The hidden character is what sets the key apart from the path: without it, nothing would redact it.
#[test]
fn a_hidden_character_before_the_secret_does_not_bring_it_out() {
    let f = Fixture::new("title");
    let id = f.save("repo", &format!("/x\u{200b}{TOKEN}"), "See the wiki.", &[]);
    assert_eq!(f.warned(&id, "looks like a secret"), FORMATS);
    for format in ["okf", "obsidian"] {
        assert!(!f.export(format, &["--json"]).1.contains(TOKEN), "{format}");
    }
}

/// A later version may add a field called `memory` to a live one: it isn't the trash.
#[test]
fn a_field_called_memory_does_not_hide_the_rest() {
    let f = Fixture::new("later-field");
    let id = f.save("repo", "CI access", TOKEN, &[]);
    f.db().execute("UPDATE memory SET extra = ?2 WHERE id = ?1", params![id, json!({ "memory": { "x": 1 } }).to_string()]).unwrap();
    assert_eq!(f.warned(&id, "[text]"), FORMATS);
}

/// More than one batch: none is left without looking at.
#[test]
fn every_batch_is_looked_at() {
    let f = Fixture::new("batches");
    let first = f.save("repo", "CI access", TOKEN, &[]);
    f.db()
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1100)
             INSERT INTO memory(id, project_id, kind, title, content, paths, tags, source, created_at, updated_at)
             SELECT printf('01ZZZZZZZZZZZZZZZZZZZZ%04d', i), m.project_id, 'fact', 'Access ' || i, m.content, '[]', '[]', '', m.created_at, m.updated_at FROM n, memory m;",
        )
        .unwrap();
    for format in FORMATS {
        let (err, _) = f.export(format, &[]);
        assert!(err.contains("1101 exported memories") && err.contains(&first), "{format}: {err}");
    }
}

#[test]
fn the_trash_and_the_verdicts_only_go_in_the_jsonl() {
    let f = Fixture::new("trash");
    let id = f.save("repo", "Old access", &format!("token {TOKEN}"), &[]);
    f.ok("repo", &["forget", &id, "--yes"]);
    assert_eq!(f.warned(&id, "[text]"), ["jsonl"]);
    let (a, b) = (f.save("repo", "Port of the API", "It listens on 8080.", &[]), f.save("repo", "New port", "Since May it is 9090.", &[]));
    omoikane::verdicts::set(&f.db(), &a, &b, omoikane::verdicts::SUPERSEDED, "", "user").unwrap();
    f.db().execute("UPDATE verdict SET reason = ?1", [format!("seen with {TOKEN}")]).unwrap();
    assert_eq!(f.warned(&a, "[verdict]"), ["jsonl"]);
}

#[test]
fn another_clients_memories_are_not_named() {
    let f = Fixture::new("scope");
    for (folder, space) in [("client", "acme"), ("other", "globex")] {
        f.ok(folder, &["space", "add", space]);
        f.ok(folder, &["space", "assign", space]);
    }
    let (ours, theirs) = (f.save("client", "Acme access", TOKEN, &[]), f.save("other", "Globex access", TOKEN, &[]));
    let (okf, vault) = (f.dir.join("okf-acme"), f.dir.join("vault-acme"));
    for args in [vec!["export"], vec!["export", "--okf", okf.to_str().unwrap(), "--space", "acme"], vec!["export", "--obsidian", vault.to_str().unwrap(), "--space", "acme"]] {
        let (_, err) = f.ok("client", &args);
        assert!(err.contains(&ours) && !err.contains(&theirs), "{args:?}: {err}");
    }
}

/// What a person said is fine in Review doesn't come back on each export, but only where Review looked.
#[test]
fn what_was_dismissed_in_review_stays_quiet_only_there() {
    let f = Fixture::new("dismissed");
    let id = f.save("repo", "An example key", &format!("The docs use {TOKEN}"), &[]);
    let unseen = f.save("repo", "Notes", &format!("Ship{} it", hidden()), &[]);
    f.ok("repo", &["update", &id, "-c", &format!("The docs show {TOKEN}")]);
    assert_eq!(f.warned(&id, "looks like a secret"), FORMATS);
    omoikane::review::dismiss(&f.db(), &id, "secret", "").unwrap();
    omoikane::review::dismiss(&f.db(), &unseen, "hidden_text", "").unwrap();
    assert!(f.warned(&unseen, "").is_empty());
    assert_eq!(f.warned(&id, "[history]"), ["jsonl"], "its history hasn't been looked at");
    // And Review shows it, so it can be dismissed too.
    let review = f.ok("repo", &["review", "--all", "--json"]).0;
    assert!(review.contains("history_secret"), "{review}");
    omoikane::review::dismiss(&f.db(), &id, "history_secret", "").unwrap();
    assert!(f.warned(&id, "").is_empty());
    // New data comes after what was said, in the export and in Review.
    f.ok("repo", &["update", &id, "--data", r#"{"password":"Fake#Pass99"}"#]);
    assert_eq!(f.warned(&id, "data"), ["jsonl", "okf"]);
    assert!(f.ok("repo", &["review", "--all", "--json"]).0.contains("history_secret"));
    omoikane::review::dismiss(&f.db(), &id, "history_secret", "").unwrap();
    assert!(f.warned(&id, "").is_empty());
    f.db().execute("UPDATE memory SET tags = ?2 WHERE id = ?1", params![id, json!([TOKEN]).to_string()]).unwrap();
    assert_eq!(f.warned(&id, "[tags]"), FORMATS);
}

#[test]
fn the_copy_is_the_same_and_the_warning_has_its_form() {
    let f = Fixture::new("form");
    let ids: Vec<String> = (0..12).map(|i| f.save("repo", &format!("Access number {i}"), &format!("key {i}: {TOKEN}"), &["--force"])).collect();
    let (err, out) = f.export("jsonl", &["--json"]);
    assert_eq!(ids.iter().filter(|id| err.contains(*id)).count(), 10, "{err}");
    assert!(err.contains("12 exported memories") && err.contains("and 2 more"), "{err}");
    assert!(out.contains(TOKEN) && !out.contains("before sharing") && !out.contains("\"warnings\""), "a faithful copy");
    for format in ["okf", "obsidian"] {
        let (err, out) = f.export(format, &["--json"]);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["warnings"].as_array().unwrap().len(), 12, "{v}");
        assert_eq!(v["warnings"][0]["places"], json!(["content"]));
        assert!(!out.contains(TOKEN) && !err.contains("before sharing"), "{out} {err}");
    }
}

/// With --watch, it speaks on the first pass and when there is something else, not on each one.
#[test]
fn watching_a_vault_says_it_once() {
    let f = Fixture::new("watch");
    let first = f.save("repo", "CI access", TOKEN, &[]);
    let log = f.dir.join("watch.log");
    let wait = |what: &str, n: usize| {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let t = std::fs::read_to_string(&log).unwrap_or_default();
            if t.matches(what).count() == n {
                return t;
            }
            assert!(std::time::Instant::now() < until, "waiting for {n} of «{what}»: {t}");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    };
    let mut child = Command::new(env!("CARGO_BIN_EXE_omoi"))
        .args(["export", "--obsidian", f.dir.join("vault").to_str().unwrap(), "--watch", "--interval", "5"])
        .current_dir(f.dir.join("repo"))
        .env("OMOIKANE_DB", f.dir.join("o.db"))
        .env("OMOIKANE_HOME", f.dir.join("home"))
        .env("OMOIKANE_LANG", "en")
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait("1 memories in", 1);
        f.save("repo", "Nothing here", "The build needs Rust.", &[]);
        let t = wait("2 memories in", 1);
        assert_eq!(t.matches("before sharing").count(), 1, "{t}");
        let other = f.save("repo", "Staging access", &format!("staging: {TOKEN}"), &["--force"]);
        wait("3 memories in", 1);
        let t = wait("before sharing", 2);
        assert!(t.contains(&first) && t.contains(&other), "{t}");
    }));
    child.kill().unwrap();
    child.wait().unwrap();
    r.unwrap();
}

/// Encrypted, only who has the key reads it.
#[test]
fn an_encrypted_copy_says_nothing() {
    let f = Fixture::new("encrypted");
    f.save("repo", "CI access", TOKEN, &["--global"]);
    let git = |args: &[&str]| assert!(Command::new("git").current_dir(&*f.dir).args(args).output().unwrap().status.success());
    git(&["init", "--quiet", "--bare", "shared.git"]);
    f.ok("repo", &["sync", "init", f.dir.join("shared.git").to_str().unwrap(), "--yes"]);
    assert!(f.export("jsonl", &[]).0.contains("before sharing"));
    assert!(!f.export("jsonl", &["--encrypt"]).0.contains("before sharing"));
}
