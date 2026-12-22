//! `search --explain` (CLI) and `explain` (MCP `search`): each result's score taken apart into its
//! lanes and adjustments, without changing which results come out or in what order.

mod common;

use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

struct Fixture {
    dir: common::TempDir,
    db: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let dir = common::TempDir::new(name);
        let project = dir.join("proy");
        std::fs::create_dir_all(project.join(".git")).unwrap();
        let db = dir.join("o.db");
        Fixture { dir, db, project }
    }

    fn ok(&self, name: &str, args: Value) -> Value {
        let (t, error) = omoikane::mcp::run_tool(self.db.clone(), Some(self.project.clone()), Some(name), &args.to_string(), "test", omoikane::protection::Actor::Agent).unwrap();
        assert!(!error, "{name}: {t}");
        serde_json::from_str(&t).unwrap()
    }

    fn omoi(&self, args: &[&str], lang: Option<&str>) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_omoi"));
        if let Some(l) = lang {
            c.env("OMOIKANE_LANG", l);
        } else {
            c.env_remove("OMOIKANE_LANG");
        }
        c.args(args)
            .current_dir(&self.project)
            .env("OMOIKANE_DB", &self.db)
            .env("OMOIKANE_MODELS", self.dir.join("models"))
            .env("OMOIKANE_AUTO_UPDATE", "0")
            .env("OMOIKANE_HOME", self.dir.join("home-omoikane"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn cli(&self, args: &[&str]) -> String {
        self.cli_in(args, None)
    }

    fn cli_in(&self, args: &[&str], lang: Option<&str>) -> String {
        let o = self.omoi(args, lang);
        assert!(o.status.success(), "omoi {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    }

    /// Three memories about the same thing: one plain, one pinned and one only inferred.
    fn with_memories(name: &str) -> Fixture {
        let f = Fixture::new(name);
        f.ok("remember", json!({ "kind": "gotcha", "title": "El puerto de la API de pagos es 8443", "content": "La API de pagos escucha en el puerto 8443, no en el 443." }));
        f.ok(
            "remember",
            json!({ "kind": "fact", "title": "Despliegue de la API de pagos", "content": "La API de pagos se despliega con el script deploy.sh.", "pinned": true, "force": true }),
        );
        f.ok(
            "remember",
            json!({
                "kind": "fact",
                "title": "La API de pagos usa Postgres",
                "content": "Parece que la API de pagos guarda los cobros en Postgres.",
                "evidence": [{ "kind": "inferred", "detail": "por el nombre de la variable DATABASE_URL" }],
                "force": true
            }),
        );
        f
    }
}

fn product(a: &Value) -> f64 {
    ["pinned", "inferred", "on_hold", "recency"].iter().map(|k| a[k].as_f64().unwrap()).product()
}

#[test]
fn mcp_explain_takes_each_score_apart_and_changes_nothing_else() {
    let f = Fixture::with_memories("explain-mcp");
    let plain = f.ok("search", json!({ "query": "API de pagos" }));
    let explained = f.ok("search", json!({ "query": "API de pagos", "explain": true }));
    let ids = |v: &Value| v.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(ids(&plain), ids(&explained), "the same results in the same order");
    assert_eq!(plain.as_array().unwrap().len(), 3);
    assert!(plain.as_array().unwrap().iter().all(|r| r.get("explain").is_none()), "without explain the output is as before: {plain}");

    for r in explained.as_array().unwrap() {
        let e = &r["explain"];
        assert_eq!(e["fusion"], "reserve", "{e}");
        // The small static model may or may not be there; when it is, it only records the
        // similarity of what words already found, without moving the order.
        if let Some(m) = e.get("meaning") {
            assert_eq!(m["model"], "static", "{e}");
            assert!(m["similarity"].as_f64().is_some(), "{e}");
            assert_eq!(m["contribution"].as_f64().unwrap(), 0.0, "{e}");
        }
        let w = &e["words"];
        assert!(w["rank"].as_u64().unwrap() >= 1);
        // With three memories that all have both words BM25 can't tell them apart (its IDF is
        // almost zero): the coverage carries the words lane.
        assert!(w["bm25"].as_f64().unwrap() >= 0.0, "{w}");
        let c = w["coverage"].as_f64().unwrap();
        assert!(c > 0.0 && c <= 1.0, "{w}");
        assert_eq!(w["matched_words"], 2, "«api» and «pagos»: {w}");
        // Only the words lane counted, so it is the whole base.
        assert!((w["contribution"].as_f64().unwrap() - e["base"].as_f64().unwrap()).abs() < 1e-12, "{e}");
        let a = &e["adjustments"];
        let title = r["title"].as_str().unwrap();
        let expected_pinned = if title.starts_with("Despliegue") { 1.5 } else { 1.0 };
        let expected_inferred = if title.contains("Postgres") { 0.85 } else { 1.0 };
        assert_eq!(a["pinned"].as_f64().unwrap(), expected_pinned, "{title}: {a}");
        assert_eq!(a["inferred"].as_f64().unwrap(), expected_inferred, "{title}: {a}");
        assert_eq!(a["on_hold"].as_f64().unwrap(), 1.0);
        // Just saved: as recent as it gets.
        assert!(a["age_days"].as_f64().unwrap() < 1.0, "{a}");
        assert!((a["recency"].as_f64().unwrap() - 1.3).abs() < 0.01, "{a}");
        assert!(product(a) > 0.0);
    }
    // The pinned one wins thanks to its adjustment, and the explanation shows it.
    assert!(explained[0]["title"].as_str().unwrap().starts_with("Despliegue"), "{explained}");
}

#[test]
fn explain_shows_a_memory_on_hold() {
    let f = Fixture::new("explain-on-hold");
    let old = f.ok("remember", json!({ "kind": "fact", "title": "El puerto de la API de pagos es 8080", "content": "La API de pagos escucha en el 8080." }));
    f.ok(
        "remember",
        json!({ "kind": "fact", "title": "El puerto de la API de pagos es 9090", "content": "La API de pagos escucha en el 9090.", "contradicts": [old["id"]], "force": true }),
    );
    let v = f.ok("search", json!({ "query": "puerto API pagos", "explain": true }));
    let on_hold = v.as_array().unwrap().iter().find(|r| r["id"] == old["id"]).expect("the contradicted one still comes up");
    assert_eq!(on_hold["explain"]["adjustments"]["on_hold"].as_f64().unwrap(), 0.6, "{on_hold}");
    assert_eq!(v[0]["explain"]["adjustments"]["on_hold"].as_f64().unwrap(), 1.0, "{v}");
}

#[test]
fn cli_explain_prints_the_lanes_and_its_json_adds_up() {
    let f = Fixture::with_memories("explain-cli");
    let plain = f.cli(&["search", "API", "de", "pagos"]);
    assert!(!plain.contains("words    "), "without --explain the text is as before:\n{plain}");

    let text = f.cli(&["search", "API", "de", "pagos", "--explain"]);
    assert!(text.contains("words    #1 · bm25 "), "{text}");
    assert!(text.contains("meaning  not used"), "{text}");
    assert!(text.contains("pinned ×1.5"), "{text}");
    assert!(text.contains("inferred ×0.85"), "{text}");
    assert!(text.contains("recency ×"), "{text}");
    // Everything `search` printed is still there, in the same order.
    let titles = |s: &str| s.lines().filter(|l| !l.starts_with(' ')).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(titles(&plain), titles(&text));

    let plain_json: Value = serde_json::from_str(&f.cli(&["search", "API", "de", "pagos", "--json"])).unwrap();
    assert!(plain_json[0].get("explain").is_none());
    let v: Value = serde_json::from_str(&f.cli(&["search", "API", "de", "pagos", "--json", "--explain"])).unwrap();
    for r in v.as_array().unwrap() {
        let e = &r["explain"];
        let expected = e["base"].as_f64().unwrap() * product(&e["adjustments"]);
        assert!((r["score"].as_f64().unwrap() - expected).abs() < 1e-9, "base × adjustments is the score: {r}");
    }

    let es = f.cli_in(&["search", "API", "de", "pagos", "--explain"], Some("es"));
    assert!(es.contains("palabras #1") && es.contains("fijada ×1.5") && es.contains("deducida ×0.85"), "{es}");
}
