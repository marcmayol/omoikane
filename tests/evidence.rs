//! What a memory is based on (`evidence`, 1.13), through the tools the agent uses.

mod common;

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
        // An unknown kind doesn't even get past the arguments: that is an error too.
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
}

/// What the agent only inferred comes out marked and behind the same thing verified; `update` adds
/// evidence to it without a new version, and then it is no longer marked.
#[test]
fn inferred_weighs_less_until_verified() {
    let p = Fixture::new("evidencia-mcp");
    let inferred = p.ok(
        "remember",
        json!({ "kind": "fact", "title": "El índice de pagos se recalcula de noche", "content": "El índice de pagos se recalcula cada noche a las tres.", "evidence": [{ "kind": "inferred", "detail": "por el nombre del cron, recalcular_nocturno" }] }),
    );
    assert_eq!(inferred["based_on"], "inferred", "{inferred}");
    let tested = p.ok(
        "remember",
        json!({ "kind": "fact", "title": "El índice de pedidos se recalcula de noche", "content": "El índice de pedidos se recalcula cada noche a las tres.", "force": true,
                "evidence": [{ "kind": "tested", "detail": "omoi-cron --list: recalcular a las 03:00" }, { "kind": "user-said", "detail": "«eso corre de noche»" }] }),
    );
    assert_eq!(tested["based_on"], "tested, user-said", "{tested}");

    let r = p.ok("search", json!({ "query": "índice se recalcula cada noche" }));
    let ids: Vec<&str> = r.as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(ids.first().copied(), tested["id"].as_str(), "the checked one first: {r}");

    let g = p.ok("get", json!({ "id": inferred["id"] }));
    assert_eq!(g["evidence"][0]["kind"], "inferred", "{g}");

    // Verified later: it is added, without a new version.
    let u = p.ok("update", json!({ "id": inferred["id"], "evidence": [{ "kind": "tested", "detail": "lo vi en el log de las 03:00" }] }));
    assert_eq!(u["based_on"], "inferred, tested", "{u}");
    let h = p.ok("history", json!({ "id": inferred["id"] }));
    assert_eq!(h.as_array().map(Vec::len), Some(0), "no new version: {h}");

    // Without detail it is not evidence.
    let (e, error) = p.call("remember", json!({ "kind": "fact", "title": "Otra", "content": "Algo distinto.", "evidence": [{ "kind": "doc", "detail": " " }] }));
    assert!(error, "{e}");
    let (e, error) = p.call("remember", json!({ "kind": "fact", "title": "Otra", "content": "Algo distinto.", "evidence": [{ "kind": "guess", "detail": "x" }] }));
    assert!(error, "{e}");
}

/// A trade memory carries no evidence: its detail (a file, a quote) would belong to the project.
#[test]
fn trade_memories_without_evidence() {
    let p = Fixture::new("evidencia-oficio");
    let m = p.ok(
        "remember",
        json!({ "kind": "gotcha", "title": "No matar el emulador con taskkill", "content": "Se corrompe la imagen del AVD; usa adb emu kill.", "trade": "android",
                "evidence": [{ "kind": "tested", "detail": "en C:/clientes/acme/app pasó" }] }),
    );
    assert!(m.get("based_on").is_none(), "{m}");
}

/// 1.22.2: the shapes agents really sent and got a bare "missing field `kind`" (or "expected a sequence") for.
#[test]
fn evidence_in_the_shapes_agents_send() {
    let p = Fixture::new("evidencia-formas");
    let shapes = [
        json!([{ "type": "tested", "detail": "cargo test, 83 passed" }]),
        json!([{ "kind": "tested", "text": "cargo test, 83 passed" }]),
        json!({ "kind": "tested", "detail": "cargo test, 83 passed" }),
        json!("tested: cargo test, 83 passed"),
        json!(["tested: cargo test, 83 passed"]),
        json!("{\"type\":\"tested\",\"detail\":\"cargo test, 83 passed\"}"),
        json!([{ "kind": "tested", "detail": "cargo test, 83 passed" }]),
    ];
    for (i, shape) in shapes.iter().enumerate() {
        let r = p.ok("remember", json!({ "kind": "fact", "title": format!("Forma {i}"), "content": format!("Dato número {i}."), "force": true, "evidence": shape }));
        let g = p.ok("get", json!({ "id": r["id"] }));
        assert_eq!(
            g["evidence"],
            json!([{ "kind": "tested", "detail": "cargo test, 83 passed" }]),
            "{shape}"
        );
    }
    let r = p.ok("remember", json!({ "kind": "fact", "title": "Sin nada", "content": "Nada.", "force": true, "evidence": null }));
    let u = p.ok(
        "update",
        json!({ "id": r["id"], "evidence": [{ "type": "user_said", "detail": "«sí»" }] }),
    );
    assert_eq!(u["based_on"], "user-said", "{u}");

    // What can't be understood says which piece and which field, not the memory's own `kind`.
    for (bad, says) in [
        (
            json!([{ "kind": "tested", "detail": "a" }, { "detail": "b" }]),
            "evidence[1]: missing its own `kind`",
        ),
        (
            json!([{ "kind": "tested" }]),
            "evidence[0]: missing `detail`",
        ),
        (json!([{ "kind": "guess", "detail": "a" }]), "evidence[0]: "),
        (json!("lo vi en el log"), "evidence[0]: "),
    ] {
        let (e, error) = p.call("remember", json!({ "kind": "fact", "title": "Mala", "content": "Mala.", "force": true, "evidence": bad }));
        assert!(error && e.to_string().contains(says), "{bad}: {e}");
    }
}

/// 1.22.2: a status that grew into a log asks to be rewritten, when its text changes; the rest of memories don't.
#[test]
fn a_status_that_became_a_log_asks_to_be_rewritten() {
    let p = Fixture::new("estado-largo");
    let r = p.ok("remember", json!({ "kind": "fact", "title": "Estado", "content": "Fase 1 hecha.", "tags": ["status"] }));
    assert!(r.get("length_hint").is_none(), "{r}");
    let long = "2-nov: otra entrada larga de la bitácora. ".repeat(110);
    let u = p.ok("update", json!({ "id": r["id"], "append": long }));
    assert!(
        u["length_hint"]
            .as_str()
            .is_some_and(|h| h.contains("rewrite it")),
        "{u}"
    );
    let s = p.ok("search", json!({ "query": "Estado", "tags": ["status"] }));
    assert!(
        s[0]["snippet"]
            .as_str()
            .is_some_and(|x| x.starts_with("…2-nov:")),
        "{s}"
    );
    let u = p.ok("update", json!({ "id": r["id"], "pinned": true }));
    assert!(
        u.get("length_hint").is_none(),
        "its text didn't change: {u}"
    );
    let u = p.ok(
        "update",
        json!({ "id": r["id"], "content": "Fase 2 hecha. Sigue la 3." }),
    );
    assert!(u.get("length_hint").is_none(), "{u}");
    let n = p.ok(
        "remember",
        json!({ "kind": "fact", "title": "Nota", "content": "x ".repeat(2100) }),
    );
    assert!(n.get("length_hint").is_none(), "{n}");
}
