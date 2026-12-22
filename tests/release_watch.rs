//! The repository's newest version tag against the version the memory gives (1.20): at session
//! start, the memories that still give an older one in their title are listed for the agent to update.

mod common;

use omoikane::recall::{self, HookInput};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn git(dir: &Path, args: &[&str]) {
    let mut c = std::process::Command::new("git");
    c.arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"]).args(args);
    let o = common::without_session_vars(&mut c).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

struct Fixture {
    _dir: common::TempDir,
    db: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new(name: &str, repo: bool) -> Fixture {
        let dir = common::TempDir::new(name);
        let project = dir.join("tienda");
        std::fs::create_dir_all(&project).unwrap();
        if repo {
            git(&project, &["init", "-q"]);
            git(&project, &["commit", "-q", "--allow-empty", "-m", "uno"]);
            for t in ["v1.9.0", "v1.18.0", "v1.19.0", "v1.20.0-rc1", "nightly"] {
                git(&project, &["tag", t]);
            }
        } else {
            std::fs::create_dir_all(project.join(".git")).unwrap();
        }
        let db = dir.join("o.db");
        Fixture { _dir: dir, db, project }
    }

    fn ok(&self, name: &str, args: Value) -> Value {
        let (t, error) = omoikane::mcp::run_tool(self.db.clone(), Some(self.project.clone()), Some(name), &args.to_string(), "test", omoikane::protection::Actor::Agent).unwrap();
        assert!(!error, "{name}: {t}");
        serde_json::from_str(&t).unwrap()
    }

    fn id(&self, args: Value) -> String {
        let r = self.ok("remember", args);
        assert_eq!(r["saved"], true, "{r}");
        r["id"].as_str().unwrap().to_string()
    }

    fn on_start(&self, session: &str) -> String {
        let mut db = omoikane::db::open(&self.db).unwrap();
        let project = omoikane::project::of_dir(&self.project).unwrap();
        recall::on_session_start(&mut db, &project, &HookInput { session_id: session.into(), ..Default::default() }).unwrap().unwrap()
    }
}

const SECTION: &str = "The repository is at";

#[test]
fn old_versions_in_titles_show_at_start_until_updated() {
    let p = Fixture::new("version-repo", true);
    let status = p.id(json!({ "kind": "fact", "title": "Tienda: estado al 3-dic (1.18.0 publicada)", "content": "La 1.18.0 salió con el carrito. Antes, la 1.9.0.", "tags": ["status"] }));
    let version = p.id(json!({ "kind": "fact", "title": "Tienda va por la 1.18.0", "content": "Versión actual: 1.18.0.", "tags": ["version"], "global": true }));
    // Not about this project: another tool's version, and a dependency's.
    p.id(json!({ "kind": "fact", "title": "Caja va por la 1.2.0", "content": "La caja registradora va por la 1.2.0.", "tags": ["version"], "global": true }));
    p.id(json!({ "kind": "fact", "title": "Tienda usa rusqlite 0.41.0", "content": "La base de datos va con rusqlite 0.41.0.", "tags": ["version"] }));
    // Up to date: no warning about it.
    let ok = p.id(json!({ "kind": "fact", "title": "Plugin de la tienda en 1.19.0", "content": "El plugin va con la 1.19.0.", "tags": ["version"] }));

    let t = p.on_start("s1");
    let (_, section) = t.split_once(SECTION).unwrap_or_else(|| panic!("no release section: {t}"));
    // The header line and the "- " lines right under it.
    let section: String = section.lines().take_while(|l| !l.starts_with(|c: char| c.is_ascii_uppercase())).collect::<Vec<_>>().join("\n");
    // The newest by number, not by text, and not the release candidate.
    assert!(t.contains("The repository is at 1.19.0"), "{t}");
    assert!(section.contains(&status[..12]) && section.contains(&version[..12]), "{section}");
    assert!(section.contains("says 1.18.0"), "{section}");
    assert!(!section.contains("Caja") && !section.contains("rusqlite") && !section.contains(&ok[..12]), "{section}");

    // Updated: it no longer shows.
    p.ok("update", json!({ "id": status, "title": "Tienda: estado al 4-dic (1.19.0 publicada)" }));
    p.ok("update", json!({ "id": version, "title": "Tienda va por la 1.19.0" }));
    let t = p.on_start("s2");
    assert!(!t.contains(SECTION), "{t}");
}

#[test]
fn nothing_outside_a_repository_with_tags() {
    let p = Fixture::new("version-sin-repo", false);
    p.id(json!({ "kind": "fact", "title": "Tienda va por la 1.18.0", "content": "Versión actual: 1.18.0.", "tags": ["version"] }));
    let t = p.on_start("s1");
    assert!(!t.contains(SECTION), "{t}");
}
