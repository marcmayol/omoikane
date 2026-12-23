//! What `tests/protection.rs` and `tests/proposals.rs` share: a database with two spaces, the agent's way in and
//! the person's, and the whole database to compare.
#![allow(dead_code)]

use crate::common::TempDir;
use omoikane::memory::{self, Kind, NewMemory, Scope};
use omoikane::protection::{self, Actor};
use omoikane::{db, mcp, project, verified};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::{Command, Stdio};

pub type Dump = BTreeMap<String, Vec<String>>;

pub struct Env {
    pub db: Connection,
    /// Two projects of the space acme, one of beta and one without a space.
    pub a: String,
    pub a2: String,
    pub b: String,
    pub p: String,
    /// The last one: the folder is deleted once the database is closed.
    pub dir: TempDir,
}

const NAMES: [&str; 4] = ["aweb", "aapi", "bweb", "plain"];

impl Env {
    pub fn off(name: &str) -> Env {
        // Without the model installed on this machine, if any: here the tools run inside the test.
        static NO_MODEL: std::sync::Once = std::sync::Once::new();
        NO_MODEL.call_once(|| unsafe {
            std::env::set_var("OMOIKANE_MODELS", std::env::temp_dir().join("omoi-no-models"));
            // And as an agent's shell: what runs inside the test and looks at it (the TUI).
            std::env::set_var("CLAUDECODE", "1");
        });
        let dir = TempDir::new(&format!("protection-{name}"));
        let paths: Vec<String> = NAMES
            .iter()
            .map(|n| {
                std::fs::create_dir_all(dir.join(n).join(".git")).unwrap();
                project::of_dir(&dir.join(n)).unwrap()
            })
            .collect();
        let db = db::open(&dir.join("o.db")).unwrap();
        let (acme, beta) = (project::create_space(&db, "acme").unwrap(), project::create_space(&db, "beta").unwrap());
        for (p, s) in paths.iter().zip([Some(acme), Some(acme), Some(beta), None]) {
            let id = project::register(&db, p).unwrap();
            if s.is_some() {
                project::assign_space(&db, id, s).unwrap();
            }
        }
        let [a, a2, b, p] = <[String; 4]>::try_from(paths).unwrap();
        Env { db, a, a2, b, p, dir }
    }

    pub fn new(name: &str) -> Env {
        let e = Env::off(name);
        protection::set(&e.db, true).unwrap();
        e
    }

    pub fn save(&mut self, project: &str, title: &str, content: &str, tags: &[&str]) -> String {
        self.save_kind(project, Kind::Fact, title, content, tags)
    }

    pub fn save_kind(&mut self, project: &str, kind: Kind, title: &str, content: &str, tags: &[&str]) -> String {
        let n = NewMemory { project: project.into(), kind: Some(kind), title: title.into(), content: content.into(), tags: tags.iter().map(|t| t.to_string()).collect(), ..Default::default() };
        memory::save(&mut self.db, n, None).unwrap().id
    }

    pub fn verified(&mut self, project: &str, title: &str, content: &str, tags: &[&str]) -> String {
        let id = self.save(project, title, content, tags);
        self.verify(&id);
        id
    }

    pub fn verify(&mut self, id: &str) {
        verified::verify(&mut self.db, id, "Ana").unwrap();
    }

    pub fn get(&self, id: &str) -> memory::Memory {
        memory::get(&self.db, id).unwrap()
    }

    pub fn call(&self, from: &str, name: &str, args: Value, actor: Actor) -> (Value, bool) {
        let dir = Some(std::path::PathBuf::from(from));
        let (t, error) = match mcp::run_tool(self.dir.join("o.db"), dir, Some(name), &args.to_string(), "test", actor) {
            Ok(r) => r,
            Err(e) => (format!("{e:#}"), true),
        };
        (serde_json::from_str(&t).unwrap_or(Value::String(t)), error)
    }

    pub fn agent(&self, from: &str, name: &str, args: Value) -> Value {
        let (v, error) = self.call(from, name, args.clone(), Actor::Agent);
        assert!(!error, "{name} {args}: {v}");
        v
    }

    pub fn person(&self, from: &str, name: &str, args: Value) -> Value {
        let (v, error) = self.call(from, name, args.clone(), Actor::Person);
        assert!(!error, "{name} {args}: {v}");
        v
    }

    /// Refused, with nothing written.
    pub fn refused(&self, from: &str, name: &str, args: Value) -> String {
        // What any call keeps up to date by itself (trades looked at, vectors) is done before.
        self.agent(from, "context", json!({}));
        let before = self.dump();
        let (v, error) = self.call(from, name, args.clone(), Actor::Agent);
        assert!(error, "{name} {args}: {v}");
        assert_eq!(changed(&before, &self.dump()), Vec::<String>::new(), "{name} {args}: {v}");
        let t = v.as_str().unwrap().to_string();
        assert!(t.contains("protected"), "{t}");
        t
    }

    /// Every row of every table, to see that nothing was written.
    pub fn dump(&self) -> Dump {
        let tables: Vec<String> = self
            .db
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND sql NOT LIKE 'CREATE VIRTUAL%' ORDER BY name")
            .unwrap()
            .query_map([], |f| f.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        tables
            .into_iter()
            .map(|t| {
                let mut q = self.db.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
                let n = q.column_count();
                let mut rows: Vec<String> = q
                    .query_map([], |f| (0..n).map(|i| f.get::<_, rusqlite::types::Value>(i)).collect::<rusqlite::Result<Vec<_>>>())
                    .unwrap()
                    .map(|r| format!("{:?}", r.unwrap()))
                    .collect();
                rows.sort();
                (t, rows)
            })
            .collect()
    }

    pub fn meta(&self, k: &str) -> Option<String> {
        rusqlite::OptionalExtension::optional(self.db.query_row("SELECT v FROM meta WHERE k = ?1", [k], |f| f.get(0))).unwrap()
    }

    pub fn scope(&self, from: &str) -> Scope {
        Scope::from_project(&self.db, from).unwrap()
    }

    pub fn command(&self, from: &str, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_omoi"));
        c.args(args)
            .current_dir(from)
            .env("OMOIKANE_DB", self.dir.join("o.db"))
            .env("OMOIKANE_HOME", self.dir.join("home"))
            .env("OMOIKANE_MODELS", self.dir.join("models"))
            .env("OMOIKANE_AUTO_UPDATE", "0")
            .env("OMOIKANE_SYNC_AUTO", "0")
            .env("USERPROFILE", self.dir.join("user"))
            .env("HOME", self.dir.join("user"))
            .env_remove("OMOIKANE_LANG")
            .stdin(Stdio::null());
        for v in verified::AGENT_ENV_VARS {
            c.env_remove(v);
        }
        crate::common::without_session_vars(&mut c);
        c
    }

    /// `omoi` in an agent's shell: (code, stdout, stderr).
    pub fn shell(&self, from: &str, args: &[&str]) -> (i32, String, String) {
        let o = self.command(from, args).env("CLAUDECODE", "1").output().unwrap();
        (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    }

    pub fn shell_refused(&self, from: &str, args: &[&str]) {
        self.command(from, &["context"]).output().unwrap();
        self.command(from, &["trades", "list"]).output().unwrap();
        let before = self.dump();
        let (code, out, err) = self.shell(from, args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(err.contains("protected"), "{args:?}: {err}");
        assert_eq!(changed(&before, &self.dump()), Vec::<String>::new(), "{args:?}");
    }

    /// `omoi` as the person.
    pub fn cli(&self, from: &str, args: &[&str]) -> String {
        let o = self.command(from, args).output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    }
}

/// The tables (and the `meta` keys) that aren't the same. Not the trade duplicates: a separate process that
/// the calls before launched writes them when it gets to it.
pub fn changed(a: &Dump, b: &Dump) -> Vec<String> {
    let mut r = Vec::new();
    for (t, rows) in a {
        let other = &b[t];
        for x in rows.iter().filter(|x| !other.contains(x)).chain(other.iter().filter(|x| !rows.contains(x))) {
            let k = format!("{t}: {}", if t == "meta" { x.split('"').nth(1).unwrap_or_default() } else { x });
            if !r.contains(&k) && k != "meta: revision_duplicadas_oficio" {
                r.push(k);
            }
        }
    }
    r
}
