//! 1.23: what the writing tools answer, frozen as 1.22.2 answered it (`contract.json`), over MCP and
//! over `omoi tool`. With the protection of verified memories off (the default), a later version may
//! only add the fields in [`ADDED`]: anything else that changes here breaks a client.
//!
//! `OMOI_CONTRACT_WRITE=1` writes the file again. Only for a new call, never to make a change pass.

mod common;

use rmcp::ServiceExt;
use rmcp::model::CallToolRequestParams;
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::{ConfigureCommandExt, TokioChildProcess};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

/// Fields later versions add to an answer, at its top level.
const ADDED: &[&str] = &["consequences"];

fn environment(c: &mut Command, dir: &std::path::Path) {
    c.current_dir(dir.join("repo"))
        .env("OMOIKANE_DB", dir.join("o.db"))
        .env("OMOIKANE_HOME", dir.join("home"))
        .env("OMOIKANE_MODELS", dir.join("models"))
        .env("OMOIKANE_AUTO_UPDATE", "0")
        .env("OMOIKANE_SYNC_AUTO", "0")
        .env("USERPROFILE", dir.join("user"))
        .env("HOME", dir.join("user"))
        .env("OMOIKANE_SOURCE", "mcp:rmcp")
        .env_remove("OMOIKANE_LANG");
    common::without_session_vars(c);
    for v in omoikane::verified::AGENT_ENV_VARS.iter().chain(&["OMOIKANE_SESSION"]) {
        c.env_remove(v);
    }
}

/// How the calls reach Omoikane.
enum Path {
    Mcp(tokio::runtime::Runtime, RunningService<RoleClient, ()>),
    Tool(std::path::PathBuf),
}

impl Path {
    fn call(&self, name: &'static str, args: Value) -> (bool, Value) {
        let (error, text) = match self {
            Path::Mcp(rt, c) => {
                let r = rt.block_on(c.call_tool(CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone()))).unwrap();
                (r.is_error.unwrap_or(false), r.content[0].as_text().unwrap().text.clone())
            }
            Path::Tool(dir) => {
                let mut c = Command::new(env!("CARGO_BIN_EXE_omoi"));
                environment(&mut c, dir);
                let mut child = c.args(["tool", name]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
                child.stdin.take().unwrap().write_all(args.to_string().as_bytes()).unwrap();
                let o = child.wait_with_output().unwrap();
                (!o.status.success(), String::from_utf8(o.stdout).unwrap().trim_end().to_string())
            }
        };
        (error, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }
}

/// The calls, by name, and what each one answered, with ids, dates and folders replaced by their name.
struct Script {
    path: Path,
    dir: std::path::PathBuf,
    ids: Vec<(String, String)>,
    answers: Vec<(String, Value)>,
}

impl Script {
    fn id(&self, name: &str) -> String {
        self.ids.iter().find(|(_, n)| n == name).unwrap_or_else(|| panic!("no memory {name}")).0.clone()
    }

    fn clean(&self, v: Value) -> Value {
        match v {
            Value::String(mut s) => {
                for (id, name) in &self.ids {
                    s = s.replace(id, &format!("<{name}>")).replace(&id[..12], &format!("<{name}:12>"));
                }
                // By its real name too: a CI's temporary folder has another (`/private/var`, not `RUNNER~1`).
                let real = self.dir.canonicalize().unwrap();
                for d in [real.join("repo"), real, self.dir.join("repo"), self.dir.clone()] {
                    let d = d.to_string_lossy().trim_start_matches(r"\\?\").to_string();
                    s = s.replace(&d, "<dir>").replace(&d.replace('\\', "/"), "<dir>");
                }
                // Without a name for the person, the key of a folder carries one at random.
                if let Some(rest) = s.strip_prefix("dir:u-") {
                    s = format!("dir:<person>{}", &rest[rest.find('/').unwrap()..]);
                }
                // Dates and times: `2026-…` of today. The fixed ones of the script are in 2030.
                let bytes = s.as_bytes();
                let day = |i: usize| i + 10 <= bytes.len() && (0..10).all(|k| if k == 4 || k == 7 { bytes[i + k] == b'-' } else { bytes[i + k].is_ascii_digit() });
                if let Some(i) = (0..bytes.len()).find(|i| day(*i) && !s[*i..].starts_with("2030-")) {
                    let end = s[i + 10..].find(|c: char| !(c.is_ascii_digit() || "T:.Z".contains(c))).map_or(s.len(), |e| i + 10 + e);
                    s.replace_range(i..end, "<now>");
                }
                Value::String(s)
            }
            Value::Array(l) => Value::Array(l.into_iter().map(|x| self.clean(x)).collect()),
            Value::Object(o) => Value::Object(o.into_iter().map(|(k, x)| (k, self.clean(x))).collect()),
            other => other,
        }
    }

    fn call(&mut self, step: &str, name: &'static str, args: Value) -> Value {
        // Times have milliseconds and break ties by id, which is random.
        std::thread::sleep(std::time::Duration::from_millis(5));
        let (error, v) = self.path.call(name, args);
        self.answers.push((step.to_string(), json!({ "error": error, "answer": self.clean(v.clone()) })));
        v
    }

    /// `remember`, giving the new memory a name for the answers that follow.
    fn save(&mut self, name: &str, args: Value) {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let (error, v) = self.path.call("remember", args);
        assert!(!error && v["saved"] == true, "{name}: {v}");
        self.ids.push((v["id"].as_str().unwrap().to_string(), name.to_string()));
        let v = self.clean(v);
        self.answers.push((format!("remember {name}"), json!({ "error": error, "answer": v })));
    }
}

fn run(path: Path, dir: &std::path::Path) -> BTreeMap<String, Value> {
    let mut s = Script { path, dir: dir.to_path_buf(), ids: Vec::new(), answers: Vec::new() };
    let m = |t: &str, c: &str| json!({ "title": t, "content": c, "kind": "fact" });

    // remember
    s.save("plain", m("Puerto del servidor", "El servidor escucha en el puerto 8080."));
    s.save("full", json!({ "title": "Token de pagos", "content": "Caduca en primavera.", "kind": "gotcha", "paths": ["src/pay.rs"], "tags": ["pagos", "review:2030-03-01"], "review_reason": "renovar el token", "pinned": true, "valid_from": "2030-01-01", "valid_until": "2030-12-31", "data": { "a": 1 }, "evidence": [{ "kind": "tested", "detail": "lo probé" }] }));
    s.save("key", json!({ "title": "Perfil", "content": "Perfil uno.", "kind": "fact", "key": "perfil-web" }));
    s.call("remember key again", "remember", json!({ "title": "Perfil", "content": "Perfil dos.", "kind": "fact", "key": "perfil-web" }));
    // The memory is saved and its verdict fails (against itself): it says what is missing.
    let key = s.id("key");
    s.call("remember with a verdict that fails", "remember", json!({ "title": "Perfil", "content": "Perfil tres y medio.", "kind": "fact", "key": "perfil-web", "supersedes": [key] }));
    s.call("get after it", "get", json!({ "id": key }));
    s.save("similar key", json!({ "title": "Otro perfil", "content": "Perfil tres.", "kind": "fact", "key": "perfil-wep" }));
    s.save("trade", json!({ "title": "Compilar con LTO", "content": "El enlazado con LTO tarda más.", "kind": "gotcha", "trade": "rust" }));
    s.save("preference", json!({ "title": "Commits cortos", "content": "Una línea.", "kind": "preference" }));
    let plain = s.id("plain");
    s.save("supersedes", json!({ "title": "Puerto nuevo", "content": "Ahora escucha en el 9090.", "kind": "fact", "supersedes": [plain] }));
    let full = s.id("full");
    s.save("contradicts", json!({ "title": "Token eterno", "content": "No caduca nunca.", "kind": "fact", "contradicts": [full] }));
    s.call("remember bad kind", "remember", m("x", "y").as_object().map(|o| { let mut o = o.clone(); o["kind"] = json!("bug"); Value::Object(o) }).unwrap());
    s.call("remember unknown supersedes", "remember", json!({ "title": "x", "content": "y", "kind": "fact", "supersedes": ["01ZZZZZZZZZZ"] }));
    s.call("remember review without reason", "remember", json!({ "title": "x", "content": "y", "kind": "fact", "tags": ["review:2030-05-05"] }));
    s.call("remember trade leak", "remember", json!({ "title": "x", "content": "Está en C:/clientes/uno/web.", "kind": "fact", "trade": "rust" }));

    // update
    s.save("u", json!({ "title": "Despliegue", "content": "Paso uno.\n\nPaso dos.", "kind": "procedure", "tags": ["deploy"] }));
    let u = s.id("u");
    s.call("update content", "update", json!({ "id": u, "content": "Paso uno.\n\nPaso dos, con cuidado.", "reason": "faltaba" }));
    s.call("update title and kind", "update", json!({ "id": u, "title": "Desplegar", "kind": "fact" }));
    s.call("update tags", "update", json!({ "id": u, "tags": ["deploy", "servidor"] }));
    s.call("update paths", "update", json!({ "id": u, "paths": ["deploy.sh"] }));
    s.call("update replace", "update", json!({ "id": u, "replace": [{ "find": "con cuidado", "with": "sin prisa" }] }));
    s.call("update append", "update", json!({ "id": u, "append": "Paso tres." }));
    s.call("update pinned", "update", json!({ "id": u, "pinned": true }));
    s.call("update data", "update", json!({ "id": u, "data": { "b": 2 } }));
    s.call("update data null", "update", json!({ "id": u, "data": null }));
    s.call("update evidence", "update", json!({ "id": u, "evidence": [{ "kind": "code-read", "detail": "deploy.sh" }] }));
    s.call("update validity", "update", json!({ "id": u, "valid_until": "2030-06-30" }));
    s.call("update nothing", "update", json!({ "id": u }));
    s.call("update global", "update", json!({ "id": u, "project": "" }));
    s.call("update trade", "update", json!({ "id": u, "trade": "rust", "for": "personal" }));
    s.call("update trade off", "update", json!({ "id": u, "trade": "" }));
    s.save("v", m("Copias", "Cada noche."));
    s.save("w", m("Copias semanales", "Cada domingo."));
    let (v, w) = (s.id("v"), s.id("w"));
    s.call("update contradicts", "update", json!({ "id": w, "contradicts": [v], "reason": "no cuadran" }));
    s.call("update compatible", "update", json!({ "id": w, "compatible": [v] }));
    s.call("update supersedes", "update", json!({ "id": w, "supersedes": [v], "reason": "cambió" }));
    s.call("update absorb", "update", json!({ "id": w, "absorb": [v], "content": "Cada noche y cada domingo." }));
    s.call("update absorb without content", "update", json!({ "id": w, "absorb": [u] }));
    s.call("update replace not found", "update", json!({ "id": w, "replace": [{ "find": "lunes", "with": "martes" }] }));
    s.call("update empty title", "update", json!({ "id": w, "title": " " }));
    s.call("update unknown id", "update", json!({ "id": "01ZZZZZZZZZZ", "title": "x" }));
    s.call("update itself supersedes", "update", json!({ "id": w, "title": "Copias de todo", "supersedes": [w] }));
    s.call("get after the failed verdict", "get", json!({ "id": w }));

    // decisions
    s.save("open", json!({ "title": "¿Azul o rojo?", "content": "Falta decidir.", "kind": "decision", "tags": ["open"] }));
    s.save("a", m("Límite A", "Son diez."));
    s.save("b", m("Límite B", "Son veinte."));
    let (open, a, b) = (s.id("open"), s.id("a"), s.id("b"));
    s.call("decisions list", "decisions", json!({}));
    s.call("decisions resolve", "decisions", json!({ "resolve": open, "answer": "rojo" }));
    s.call("decisions resolve twice", "decisions", json!({ "resolve": open, "answer": "azul" }));
    s.call("contradicts a b", "update", json!({ "id": a, "contradicts": [b] }));
    s.call("decisions keep", "decisions", json!({ "contradiction": [a, b], "keep": b, "answer": "veinte" }));
    s.call("contradicts again", "update", json!({ "id": a, "contradicts": [b] }));
    s.call("decisions keep both", "decisions", json!({ "contradiction": [a, b], "keep": "both", "answer": "las dos" }));
    s.call("decisions without answer", "decisions", json!({ "contradiction": [a, b], "keep": "both" }));

    // forget
    s.call("forget", "forget", json!({ "id": a }));
    s.call("forget again", "forget", json!({ "id": a }));
    s.call("restore", "update", json!({ "id": a, "restore": true }));
    s.answers.into_iter().collect()
}

fn check(name: &str, answers: BTreeMap<String, Value>) {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/contract.json");
    if std::env::var_os("OMOI_CONTRACT_WRITE").is_some() {
        std::fs::write(file, serde_json::to_string_pretty(&answers).unwrap() + "\n").unwrap();
    }
    let frozen: BTreeMap<String, Value> = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(answers.keys().collect::<Vec<_>>(), frozen.keys().collect::<Vec<_>>(), "{name}: other calls");
    let mut wrong = Vec::new();
    for (step, mut now) in answers {
        if let Some(o) = now["answer"].as_object_mut() {
            o.retain(|k, _| !ADDED.contains(&k.as_str()));
        }
        if now != frozen[&step] {
            wrong.push(format!("{step}\n  1.22.2: {}\n  now:    {now}", frozen[&step]));
        }
    }
    assert!(wrong.is_empty(), "{name}: answers that changed\n{}", wrong.join("\n"));
}

fn folder(name: &str) -> common::TempDir {
    let dir = common::TempDir::new(name);
    std::fs::create_dir_all(dir.join("repo").join(".git")).unwrap();
    std::fs::write(dir.join("repo").join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    dir
}

#[test]
fn over_mcp() {
    let dir = folder("contract-mcp");
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let client = rt.block_on(async {
        let cmd = tokio::process::Command::new(env!("CARGO_BIN_EXE_omoi")).configure(|c| {
            environment(c.as_std_mut(), &dir);
            c.arg("mcp");
        });
        ().serve(TokioChildProcess::new(cmd).unwrap()).await.unwrap()
    });
    check("mcp", run(Path::Mcp(rt, client), &dir));
}

#[test]
fn over_omoi_tool() {
    let dir = folder("contract-tool");
    check("omoi tool", run(Path::Tool(dir.to_path_buf()), &dir));
}
