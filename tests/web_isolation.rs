//! 1.7.0: the web view (`omoi serve`) respects space isolation like the CLI and the MCP. What it
//! shows is decided by the folder it started in: from a client's project, only that client (and the
//! global ones); from a project without a space, only what has no space; from the user's folder,
//! everything. Nor can it write outside, and `?dir=` only narrows.

mod common;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Fixture {
    dir: common::TempDir,
}

impl Fixture {
    fn home(&self) -> PathBuf {
        self.dir.join("casa")
    }

    fn project(&self, name: &str) -> PathBuf {
        self.home().join(name)
    }

    fn command(&self, folder: &Path) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_omoi"));
        let home = self.home();
        c.current_dir(folder)
            .env("OMOIKANE_DB", self.dir.join("o.db"))
            .env("OMOIKANE_MODELS", self.dir.join("models"))
            .env("OMOIKANE_HOME", self.dir.join("home-omoikane"))
            .env("OMOIKANE_AUTO_UPDATE", "0")
            .env("OMOIKANE_SYNC_AUTO", "0")
            .env("USERPROFILE", &home)
            .env("HOME", &home)
            .env_remove("OMOIKANE_LANG");
        c
    }

    fn ok(&self, folder: &Path, args: &[&str]) {
        let o = self.command(folder).args(args).stdin(Stdio::null()).output().unwrap();
        assert!(o.status.success(), "omoi {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }

    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.dir.join("o.db")).unwrap()
    }

    fn id(&self, title: &str) -> String {
        self.db().query_row("SELECT id FROM memory WHERE title = ?1", [title], |f| f.get(0)).unwrap()
    }

    fn count(&self, query: &str, p: &str) -> i64 {
        self.db().query_row(query, [p], |f| f.get(0)).unwrap()
    }
}

/// The server is shut down even if the test fails: an orphaned one keeps the binary locked on Windows. What
/// it writes to stderr goes to a file, to say why it didn't answer.
struct Server(std::process::Child, u16, PathBuf);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Server {
    /// (status, body) of a request with the token.
    fn request(&self, method: &str, path: &str, body: &str) -> (u16, String) {
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer secreto\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.1,
            body.len()
        );
        for _ in 0..100 {
            if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", self.1)) {
                s.write_all(req.as_bytes()).unwrap();
                let mut v = Vec::new();
                s.read_to_end(&mut v).unwrap();
                let r = String::from_utf8_lossy(&v).into_owned();
                let status = r.get(9..12).and_then(|e| e.parse().ok()).unwrap_or(0);
                let body = r.find("\r\n\r\n").map(|i| r[i + 4..].to_string()).unwrap_or_default();
                return (status, body);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("the server didn't start");
    }

    /// The whole response (status line, headers and body) to a request written by hand.
    fn raw(&self, request: &str) -> String {
        for _ in 0..100 {
            if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", self.1)) {
                s.write_all(request.as_bytes()).unwrap();
                let mut v = Vec::new();
                s.read_to_end(&mut v).unwrap();
                return String::from_utf8_lossy(&v).into_owned();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("the server didn't start");
    }

    /// The view token the page carries (`<meta name="omoikane-view">`).
    fn view_token(&self) -> String {
        let page = self.get("/");
        let i = page.find("name=\"omoikane-view\" content=\"").expect("view meta") + "name=\"omoikane-view\" content=\"".len();
        page[i..i + page[i..].find('"').unwrap()].to_string()
    }

    /// The view's «Run» button: the command, with the page's Origin and view token.
    fn run(&self, command: &str) -> (u16, String) {
        self.page("/api/run", serde_json::json!({ "command": command }))
    }

    /// A POST from the page: with its Origin and its view token.
    fn page(&self, path: &str, body: serde_json::Value) -> (u16, String) {
        self.sent(path, &body, true, Some(&self.view_token()))
    }

    fn sent(&self, path: &str, body: &serde_json::Value, origin: bool, view: Option<&str>) -> (u16, String) {
        let body = body.to_string();
        let origin = if origin { format!("Origin: http://127.0.0.1:{}\r\n", self.1) } else { String::new() };
        let view = view.map(|t| format!("X-Omoikane-View: {t}\r\n")).unwrap_or_default();
        let r = self.raw(&format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{p}\r\n{origin}{view}Authorization: Bearer secreto\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len(),
            p = self.1
        ));
        let status = r.get(9..12).and_then(|e| e.parse().ok()).unwrap_or(0);
        (status, r.find("\r\n\r\n").map(|i| r[i + 4..].to_string()).unwrap_or_default())
    }

    fn get(&self, path: &str) -> String {
        let (e, c) = self.request("GET", path, "");
        assert_eq!(e, 200, "GET {path}: {c}
server stderr: {}", std::fs::read_to_string(&self.2).unwrap_or_default());
        c
    }

    fn post(&self, path: &str, body: serde_json::Value) -> (u16, String) {
        self.request("POST", path, &body.to_string())
    }
}

fn serve(p: &Fixture, folder: &Path) -> Server {
    serve_with(p, folder, &[])
}

fn serve_with(p: &Fixture, folder: &Path, env: &[(&str, &str)]) -> Server {
    let port = common::free_port();
    let log = p.dir.join(format!("serve-{port}.log"));
    let child = p
        .command(folder)
        .args(["serve", "--port", &port.to_string()])
        .env("OMOIKANE_HTTP_TOKEN", "secreto")
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    Server(child, port, log)
}

/// `?dir=` with the folder escaped for the URL.
fn with_dir(path: &str, folder: &Path) -> String {
    let d: String = folder
        .to_string_lossy()
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    format!("{path}{}dir={d}", if path.contains('?') { '&' } else { '?' })
}

/// What must not show from acme: nothing from globex nor the personal stuff without a space.
fn no_others(what: &str, text: &str) {
    for x in ["Globex", "globex", "Idea de blog", "notas"] {
        assert!(!text.contains(x), "{what} shows «{x}» from acme: {text}");
    }
}

#[test]
fn web_only_shows_the_space_it_started_in() {
    let p = Fixture { dir: common::TempDir::new("aislweb") };
    for n in ["acme-api", "acme-web", "globex", "notas"] {
        std::fs::create_dir_all(p.project(n).join(".git")).unwrap();
    }
    let home = p.home();
    let save = |project: &str, args: &[&str]| {
        let mut a = vec!["remember", "-f"];
        a.extend_from_slice(args);
        p.ok(&p.project(project), &a);
    };
    p.ok(&home, &["remember", "-k", "preference", "-t", "Respuestas cortas", "--global", "Prefiero respuestas cortas."]);
    p.ok(&home, &["space", "add", "Acme"]);
    p.ok(&home, &["space", "add", "globex"]);
    save("acme-api", &["-k", "fact", "-t", "Acme usa Postgres", "Postgres 16 en RDS."]);
    save("acme-api", &["-k", "fact", "-t", "Acme API: despliegue", "La v0.2.0 publicada el 28-oct-2026 en staging.\nFalta publicar en producción."]);
    save("acme-api", &["-k", "fact", "-t", "Acme API: estado", "--tag", "status", "La 0.9.2 está publicada en producción."]);
    save("acme-web", &["-k", "fact", "-t", "Acme web en Astro", "Astro 5."]);
    save("acme-web", &["-k", "fact", "-t", "Acme web: tirar", "Se olvida."]);
    save("globex", &["-k", "fact", "-t", "Globex es Flutter", "App en Flutter 3.24 con token sk-test."]);
    // Texts different from acme's: if repeated, their words would stop being rare and Review would see nothing.
    save("globex", &["-k", "fact", "-t", "Globex: tienda", "Pendiente de la revisión de Apple."]);
    save("globex", &["-k", "fact", "-t", "Globex: estado", "--tag", "status", "Esperando a Google Play."]);
    save("globex", &["-k", "fact", "-t", "Globex: tirar", "Se olvida."]);
    save("notas", &["-k", "fact", "-t", "Idea de blog", "Escribir sobre memoria."]);
    for (e, n) in [("acme", "acme-api"), ("acme", "acme-web"), ("globex", "globex")] {
        let path = p.project(n);
        p.ok(&home, &["space", "assign", e, path.to_str().unwrap()]);
    }
    let forgotten_acme = p.id("Acme web: tirar");
    let forgotten_globex = p.id("Globex: tirar");
    p.ok(&home, &["forget", &forgotten_acme, "--yes"]);
    p.ok(&home, &["forget", &forgotten_globex, "--yes"]);
    // What was set aside from two sessions, one in each client (the project folder, as the hook stores it).
    {
        let db = p.db();
        for (n, text) in [("acme-api", "prefiero tabs en acme"), ("globex", "prefiero spaces en globex")] {
            let path: String = db.query_row("SELECT path FROM project WHERE name = ?1", [n], |f| f.get(0)).unwrap();
            db.execute(
                "INSERT INTO candidate(project, session, kind, text, created_at) VALUES (?1, 's', 'preference', ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                [&path, &text.to_string()],
            )
            .unwrap();
        }
    }
    let globex = p.id("Globex es Flutter");
    let globex_old = p.id("Globex: tienda");
    let globex_new = p.id("Globex: estado");
    let cand_globex: i64 = p.db().query_row("SELECT id FROM candidate WHERE text LIKE '%globex%'", [], |f| f.get(0)).unwrap();

    // From an acme project: only acme (both projects) and the global ones, in every view.
    let s = serve(&p, &p.project("acme-api"));
    let memories = s.get("/api/memories");
    assert!(memories.contains("Acme usa Postgres") && memories.contains("Acme web en Astro"), "the whole space: {memories}");
    assert!(memories.contains("Respuestas cortas"), "and the global ones: {memories}");
    no_others("/api/memories", &memories);
    let projects: serde_json::Value = serde_json::from_str(&s.get("/api/projects")).unwrap();
    assert_eq!(projects["scope"]["scope"], "space", "{projects}");
    assert_eq!(projects["scope"]["space"], "acme", "{projects}");
    assert_eq!(projects["scope"]["name"], "Acme", "{projects}");
    let names: Vec<&str> = projects["projects"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), 2, "{projects}");
    assert!(names.iter().all(|n| n.starts_with("acme")), "{projects}");
    no_others("/api/projects", &projects.to_string());
    let review = s.get("/api/review");
    assert!(review.contains("Acme API: despliegue"), "acme's ones yes: {review}");
    no_others("/api/review", &review);
    let trash = s.get("/api/trash");
    assert!(trash.contains(&forgotten_acme), "{trash}");
    assert!(!trash.contains(&forgotten_globex), "{trash}");
    no_others("/api/trash", &trash);
    let candidates = s.get("/api/candidates");
    assert!(candidates.contains("tabs en acme"), "{candidates}");
    no_others("/api/candidates", &candidates);
    no_others("/api/overview", &s.get("/api/overview"));
    no_others("/search", &s.get("/search?q=Flutter"));
    let (e, c) = s.post("/tools/search", serde_json::json!({ "query": "Flutter", "all_projects": true }));
    assert!(e == 200 || e == 400, "{c}");
    no_others("/tools/search", &c);
    let (e, c) = s.post("/tools/recent", serde_json::json!({ "all_projects": true, "limit": 50 }));
    assert_eq!(e, 200, "{c}");
    no_others("/tools/recent", &c);
    let (e, c) = s.post("/tools/get", serde_json::json!({ "id": globex }));
    assert_eq!(e, 400, "get from another client: {c}");
    no_others("/tools/get", &c);

    // Writing outside: nothing changes.
    for (path, body) in [
        ("/tools/forget", serde_json::json!({ "id": globex })),
        ("/tools/update", serde_json::json!({ "id": globex, "pinned": true, "reason": "x" })),
        ("/tools/update", serde_json::json!({ "id": globex, "content": "cambiado", "reason": "x" })),
    ] {
        let (e, c) = s.post(path, body);
        assert_eq!(e, 400, "{path}: {c}");
    }
    for (path, body) in [
        ("/api/redact", serde_json::json!({ "id": globex })),
        ("/api/restore", serde_json::json!({ "id": forgotten_globex })),
        ("/api/review/dismiss", serde_json::json!({ "memory_id": globex_old, "kind": "outdated", "other_id": globex_new })),
        ("/api/candidates/dismiss", serde_json::json!({ "id": cand_globex })),
        // The id in lowercase, or just its prefix, is the same id: not allowed either (before, `Scope::sees` didn't
        // find it as is, treated it as visible, and `review::dismiss` did find it).
        ("/api/review/dismiss", serde_json::json!({ "memory_id": globex_old.to_lowercase(), "kind": "outdated", "other_id": globex_new.to_lowercase() })),
        ("/api/review/dismiss", serde_json::json!({ "memory_id": &globex_old[..20], "kind": "outdated", "other_id": &globex_new[..20] })),
        ("/api/review/dismiss", serde_json::json!({ "memory_id": globex.to_lowercase(), "kind": "secret" })),
    ] {
        let (e, c) = s.post(path, body);
        assert_eq!(e, 403, "{path}: {c}");
    }
    // `?dir=` with a network path: not looked at (any website can request it with an `<img>`; looking at it
    // opened an SMB connection, took ~21 s and blocked the server).
    for d in [r"\\10.255.255.1\x", "//10.255.255.1/x", r"\??\UNC\10.255.255.1\x", r"\\?\UNC\10.255.255.1\x"] {
        let t = std::time::Instant::now();
        let (e, c) = s.request("GET", &with_dir("/api/memories", Path::new(d)), "");
        assert_eq!(e, 400, "{d}: {c}");
        assert!(t.elapsed() < std::time::Duration::from_secs(3), "{d}: {:?}", t.elapsed());
    }
    assert_eq!(p.count("SELECT count(*) FROM memory WHERE id = ?1 AND pinned = 0 AND content LIKE '%sk-test%'", &globex), 1, "globex stays the same");
    assert_eq!(p.count("SELECT count(*) FROM forgotten WHERE id = ?1", &forgotten_globex), 1, "still in the trash");
    assert_eq!(p.count("SELECT count(*) FROM verdict WHERE memory_id = ?1 OR other_id = ?1", &globex_old), 0, "no verdict");
    assert_eq!(p.count("SELECT count(*) FROM candidate WHERE text LIKE ?1", "%globex%"), 1, "the candidate stays");
    // Inside, yes.
    let (e, c) = s.post("/api/restore", serde_json::json!({ "id": forgotten_acme }));
    assert_eq!(e, 200, "{c}");
    let (e, c) = s.post("/tools/update", serde_json::json!({ "id": p.id("Acme usa Postgres"), "pinned": true, "reason": "x" }));
    assert_eq!(e, 200, "{c}");

    // `?dir=` doesn't widen: not to the user's folder, nor to another client, nor to what has no space.
    for d in [home.clone(), p.project("globex"), p.project("notas")] {
        for path in ["/api/memories", "/api/projects", "/api/overview", "/search?q=Flutter", "/tools"] {
            let (e, c) = s.request("GET", &with_dir(path, &d), "");
            assert_eq!(e, 403, "{path} with dir={}: {c}", d.display());
        }
        let (e, c) = s.request("POST", &with_dir("/tools/forget", &d), &serde_json::json!({ "id": globex }).to_string());
        assert_eq!(e, 403, "{c}");
    }
    // But it does pick another project in the same space.
    let other = s.get(&with_dir("/api/memories", &p.project("acme-web")));
    assert!(other.contains("Acme usa Postgres"), "{other}");
    no_others("?dir=acme-web", &other);
    drop(s);

    // From a project without a space: what has no space and the global ones, nothing from the clients.
    let s = serve(&p, &p.project("notas"));
    let memories = s.get("/api/memories");
    assert!(memories.contains("Idea de blog") && memories.contains("Respuestas cortas"), "{memories}");
    assert!(!memories.contains("Acme") && !memories.contains("Globex"), "{memories}");
    let projects: serde_json::Value = serde_json::from_str(&s.get("/api/projects")).unwrap();
    assert_eq!(projects["scope"]["scope"], "space", "{projects}");
    assert_eq!(projects["scope"]["space"], "", "{projects}");
    assert_eq!(projects["spaces"].as_array().unwrap().len(), 0, "{projects}");
    let text = projects.to_string();
    assert!(!text.contains("acme") && !text.contains("globex"), "{text}");
    for path in ["/api/review", "/api/trash", "/api/candidates", "/api/overview", "/search?q=Flutter"] {
        let c = s.get(path);
        assert!(!c.contains("Acme") && !c.contains("Globex") && !c.contains("acme") && !c.contains("globex"), "{path}: {c}");
    }
    let (e, c) = s.post("/api/redact", serde_json::json!({ "id": globex }));
    assert_eq!(e, 403, "{c}");
    let (e, c) = s.request("GET", &with_dir("/api/memories", &home), "");
    assert_eq!(e, 403, "{c}");
    let (e, c) = s.request("GET", &with_dir("/api/memories", &p.project("acme-api")), "");
    assert_eq!(e, 403, "{c}");
    drop(s);

    // From the user's folder: everything, and `?dir=` narrows to one client.
    let s = serve(&p, &home);
    let memories = s.get("/api/memories");
    for t in ["Acme usa Postgres", "Globex es Flutter", "Idea de blog", "Respuestas cortas"] {
        assert!(memories.contains(t), "{t}: {memories}");
    }
    let projects: serde_json::Value = serde_json::from_str(&s.get("/api/projects")).unwrap();
    assert_eq!(projects["scope"]["scope"], "all", "{projects}");
    assert_eq!(projects["projects"].as_array().unwrap().len(), 4, "{projects}");
    assert!(s.get("/api/trash").contains(&forgotten_globex));
    assert!(s.get("/api/candidates").contains("globex"));
    let only_acme = s.get(&with_dir("/api/memories", &p.project("acme-api")));
    assert!(only_acme.contains("Acme usa Postgres"), "{only_acme}");
    no_others("?dir=acme-api desde casa", &only_acme);
    let (e, c) = s.post("/api/redact", serde_json::json!({ "id": globex }));
    assert_eq!(e, 200, "from home yes: {c}");
}

/// 1.7.1: `/api/sync` from a client only shows that space's repository, never the URL or the
/// author of the general one (the personal one) nor those of another client.
#[test]
fn web_sync_only_shows_the_space_repository() {
    let p = Fixture { dir: common::TempDir::new("aislweb-sync") };
    for n in ["acme-api", "globex", "notas"] {
        std::fs::create_dir_all(p.project(n).join(".git")).unwrap();
    }
    let home = p.home();
    p.ok(&home, &["space", "add", "Acme"]);
    p.ok(&home, &["space", "add", "globex"]);
    for n in ["acme-api", "globex", "notas"] {
        p.ok(&p.project(n), &["remember", "-f", "-k", "fact", "-t", &format!("Nota de {n}"), "Algo."]);
    }
    for (e, n) in [("acme", "acme-api"), ("globex", "globex")] {
        let path = p.project(n);
        p.ok(&home, &["space", "assign", e, path.to_str().unwrap()]);
    }
    // The configurations as `sync init` leaves them: the general one next to the database (`o.sync.json`) and
    // one per space in `o.sync-spaces/<space>/`.
    let config = |path: PathBuf, url: &str, author: &str, space: Option<&str>| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut c = serde_json::json!({ "url": url, "kinds": ["fact"], "global": true, "author": author, "person": "p" });
        if let Some(e) = space {
            c["space"] = e.into();
        }
        std::fs::write(path, c.to_string()).unwrap();
    };
    config(p.dir.join("o.sync.json"), "https://git.example/marc/personal.git", "Marc Personal", None);
    let spaces = p.dir.join("o.sync-spaces");
    config(spaces.join("acme").join("sync.json"), "https://git.example/acme/memoria.git", "Marc en Acme", Some("acme"));
    config(spaces.join("globex").join("sync.json"), "https://git.example/globex/memoria.git", "Marc en Globex", Some("globex"));
    let sync = |s: &Server| -> serde_json::Value { serde_json::from_str(&s.get("/api/sync")).unwrap() };

    // From acme: its repository and its author, nothing from the general one or globex.
    let s = serve(&p, &p.project("acme-api"));
    let v = sync(&s);
    assert_eq!(v["configured"], true, "{v}");
    assert_eq!(v["url"], "https://git.example/acme/memoria.git", "{v}");
    assert_eq!(v["author"], "Marc en Acme", "{v}");
    let text = v.to_string();
    for x in ["personal", "Personal", "globex", "Globex"] {
        assert!(!text.contains(x), "from acme it shows «{x}»: {text}");
    }
    drop(s);

    // From a project without a space, and from the user's folder: the general one.
    for folder in [p.project("notas"), home.clone()].iter() {
        let s = serve(&p, folder);
        let v = sync(&s);
        assert_eq!(v["url"], "https://git.example/marc/personal.git", "{v}");
        assert_eq!(v["author"], "Marc Personal", "{v}");
        let text = v.to_string();
        assert!(!text.contains("acme") && !text.contains("globex"), "{text}");
    }

    // A client without its own repository doesn't fall back to the general one: there's nothing to show.
    std::fs::remove_dir_all(spaces.join("acme")).unwrap();
    let s = serve(&p, &p.project("acme-api"));
    let v = sync(&s);
    assert_eq!(v["configured"], false, "{v}");
    assert!(v["url"].is_null() && v["author"].is_null(), "{v}");
}

/// 1.20.6: the panel asks whether an edit's draft looks like it holds a secret before keeping it in
/// the browser; the answer uses the same check as saving.
#[test]
fn the_panel_asks_whether_a_draft_holds_a_secret() {
    let p = Fixture { dir: common::TempDir::new("borrador-secreto") };
    let home = p.home();
    std::fs::create_dir_all(&home).unwrap();
    p.ok(&home, &["remember", "-k", "fact", "-t", "Algo", "--global", "Para que haya base."]);
    let s = serve(&p, &home);
    let ask = |content: &str| {
        let (code, body) = s.post("/api/looks-secret", serde_json::json!({ "title": "Nota", "content": content }));
        assert_eq!(code, 200, "{body}");
        serde_json::from_str::<serde_json::Value>(&body).unwrap()["secret"].as_bool().unwrap()
    };
    assert!(!ask("Texto normal sin nada raro."));
    assert!(ask("export GH_TOKEN=ghp_4f9KzR2mXq8LwT6vN1bJ7cY3sH5dA0pE9uQ2"));
}

/// The space of a project, by its name (empty: none).
fn space_of(p: &Fixture, name: &str) -> String {
    p.db()
        .query_row("SELECT coalesce((SELECT key FROM space WHERE id = project.space_id), '') FROM project WHERE name = ?1", [name], |f| f.get(0))
        .unwrap()
}

/// 1.21: the «Run» button stays inside the panel's space, like every other route. From acme, a
/// command naming globex's project, putting a project into another space or carrying `--force` is
/// refused before anything runs; one about acme's own projects still runs. The child gets the
/// checked project, not the text (it looks over every space). Before, `projects move globex --space
/// acme --force` moved globex into acme.
#[test]
fn run_button_stays_in_the_panels_space() {
    let p = Fixture { dir: common::TempDir::new("run-espacio") };
    for n in ["acme-api", "acme-web", "globex", "notas"] {
        std::fs::create_dir_all(p.project(n).join(".git")).unwrap();
    }
    let home = p.home();
    p.ok(&home, &["space", "add", "Acme"]);
    p.ok(&home, &["space", "add", "globex"]);
    for n in ["acme-api", "acme-web", "globex", "notas"] {
        p.ok(&p.project(n), &["remember", "-f", "-k", "fact", "-t", &format!("Nota de {n}"), "Algo."]);
    }
    for (e, n) in [("acme", "acme-api"), ("acme", "acme-web"), ("globex", "globex")] {
        p.ok(&home, &["space", "assign", e, p.project(n).to_str().unwrap()]);
    }
    let s = serve(&p, &p.project("acme-api"));
    for command in [
        "omoi projects move globex --space acme --force",
        "omoi projects move globex --space acme",
        "omoi projects move acme-web --space globex",
        "omoi projects move notas --space acme",
        "omoi projects merge globex acme-api",
        "omoi projects merge acme-web acme-api --force",
        "omoi space unassign globex --force",
        "omoi space unassign acme-web --force",
        "omoi projects distinct globex",
        "omoi projects keep globex",
    ] {
        let (code, body) = s.run(command);
        assert_eq!(code, 403, "{command}: {body}");
        assert!(!body.contains("notas") || command.contains("notas"), "{command} names notas: {body}");
    }
    // The folder of globex, as text, doesn't get through either.
    let globex_dir = p.project("globex");
    let (code, body) = s.run(&format!("omoi projects keep \"{}\"", globex_dir.display()));
    assert_eq!(code, 403, "{body}");
    assert_eq!(space_of(&p, "globex"), "globex");
    assert_eq!(space_of(&p, "acme-web"), "acme");
    assert_eq!(space_of(&p, "notas"), "");
    // Inside its space, yes.
    let (code, body) = s.run("omoi projects distinct acme-api acme-web");
    assert_eq!(code, 200, "{body}");
    let (code, body) = s.run("omoi projects keep acme-web");
    assert_eq!(code, 200, "{body}");
    drop(s);

    // From the user's folder everything is visible: the same command moves it.
    let s = serve(&p, &home);
    let (code, body) = s.run("omoi projects move notas --space acme");
    assert_eq!(code, 200, "{body}");
    assert_eq!(space_of(&p, "notas"), "acme");
}

/// 1.21: no response of the panel can be framed by another site (a transparent iframe over «Verify» or
/// «Forget»), types aren't guessed and no Referer leaves. The page only runs its own script: the
/// nonce in its policy is the one on its `<script>`, new on every load.
#[test]
fn every_response_forbids_framing() {
    let p = Fixture { dir: common::TempDir::new("marcos") };
    let home = p.home();
    std::fs::create_dir_all(&home).unwrap();
    p.ok(&home, &["remember", "-k", "fact", "-t", "Algo", "--global", "Para que haya base."]);
    let s = serve(&p, &home);
    let get = |path: &str, auth: bool| {
        s.raw(&format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{}Connection: close\r\n\r\n",
            s.1,
            if auth { "Authorization: Bearer secreto\r\n" } else { "" }
        ))
    };
    let header = |r: &str, k: &str| -> Option<String> {
        let head = &r[..r.find("\r\n\r\n").unwrap_or(r.len())];
        head.lines().find_map(|l| l.split_once(':').filter(|(n, _)| n.trim().eq_ignore_ascii_case(k)).map(|(_, v)| v.trim().to_string()))
    };
    for (path, auth) in [("/", false), ("/icono.png", false), ("/health", false), ("/api/memories", true), ("/api/memories", false), ("/nada", true)] {
        let r = get(path, auth);
        assert_eq!(header(&r, "X-Frame-Options").as_deref(), Some("DENY"), "{path}: {r}");
        assert!(header(&r, "Content-Security-Policy").is_some_and(|c| c.contains("frame-ancestors 'none'")), "{path}: {r}");
        assert_eq!(header(&r, "X-Content-Type-Options").as_deref(), Some("nosniff"), "{path}");
        assert_eq!(header(&r, "Referrer-Policy").as_deref(), Some("no-referrer"), "{path}");
    }
    let nonce = |r: &str| {
        let csp = header(r, "Content-Security-Policy").unwrap();
        let i = csp.find("'nonce-").expect("script nonce") + "'nonce-".len();
        csp[i..i + csp[i..].find('\'').unwrap()].to_string()
    };
    let (a, b) = (get("/", false), get("/", false));
    let n = nonce(&a);
    assert!(n.len() >= 32, "{n}");
    assert!(a.contains(&format!("<script nonce=\"{n}\">")), "the page's script carries the nonce");
    assert!(!a.contains("__OMOIKANE_NONCE__"));
    assert_ne!(n, nonce(&b), "a new nonce on every load");
}

/// 1.21: what a browser marks as coming from another site never reaches the data or the actions, a
/// request without `Host` is refused, and the cleanup the page asks for is a POST.
#[test]
fn cross_site_and_hostless_requests_are_refused() {
    let p = Fixture { dir: common::TempDir::new("otros-sitios") };
    let home = p.home();
    std::fs::create_dir_all(&home).unwrap();
    p.ok(&home, &["remember", "-k", "fact", "-t", "Algo", "--global", "Para que haya base."]);
    let s = serve(&p, &home);
    let status = |r: String| r.get(9..12).and_then(|e| e.parse::<u16>().ok()).unwrap_or(0);
    for path in ["/api/memories", "/api/trash", "/tools", "/search?q=algo"] {
        let r = s.raw(&format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nSec-Fetch-Site: cross-site\r\nAuthorization: Bearer secreto\r\nConnection: close\r\n\r\n",
            s.1
        ));
        assert_eq!(status(r), 403, "{path}");
        let r = s.raw(&format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nSec-Fetch-Site: same-origin\r\nAuthorization: Bearer secreto\r\nConnection: close\r\n\r\n",
            s.1
        ));
        assert_eq!(status(r), 200, "{path} from the page itself");
    }
    let r = s.raw("GET /api/memories HTTP/1.0\r\nAuthorization: Bearer secreto\r\n\r\n");
    assert_eq!(status(r), 403, "no Host");
    let (code, body) = s.post("/api/cleanup", serde_json::json!({}));
    assert_eq!(code, 200, "{body}");
}

/// 1.21: `/health` answers without the bearer token, and with a challenge it proves the server holds
/// `OMOIKANE_HTTP_TOKEN` (an HMAC of the challenge) without ever sending it: what `serve --open` checks
/// before opening a URL with the token for a server already on its port. Something else on the port
/// that just says «ok» doesn't get the browser (nor the token).
#[test]
fn health_proves_the_token_without_sending_it() {
    let p = Fixture { dir: common::TempDir::new("salud") };
    let home = p.home();
    std::fs::create_dir_all(&home).unwrap();
    let s = serve(&p, &home);
    let r = s.raw(&format!("GET /health?challenge=abc123 HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", s.1));
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    let body: serde_json::Value = serde_json::from_str(&r[r.find("\r\n\r\n").unwrap() + 4..]).unwrap();
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, b"secreto");
    let expected: String = ring::hmac::sign(&key, b"omoikane-health:abc123").as_ref().iter().map(|x| format!("{x:02x}")).collect();
    assert_eq!(body["proof"], expected, "{body}");
    assert!(!r.contains("secreto"), "{r}");

    let squatter = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = squatter.local_addr().unwrap().port();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    {
        let seen = seen.clone();
        std::thread::spawn(move || {
            for mut c in squatter.incoming().flatten() {
                let mut b = [0u8; 4096];
                let n = c.read(&mut b).unwrap_or(0);
                seen.lock().unwrap().push_str(&String::from_utf8_lossy(&b[..n]));
                let _ = c.write_all(b"HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"ok\":true}");
            }
        });
    }
    let o = p
        .command(&home)
        .args(["serve", "--open", "--port", &port.to_string()])
        .env("OMOIKANE_HTTP_TOKEN", "secreto")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success(), "it must not take the squatter for itself: {err}");
    assert!(err.contains("OMOIKANE_HTTP_TOKEN"), "{err}");
    assert!(!seen.lock().unwrap().contains("secreto"), "the token went to the squatter");
}

/// 1.23, verified memories protected. Two clients and a project of nobody, with a verified memory each and a
/// verified global one that both clients see.
fn protected(name: &str) -> Fixture {
    let p = Fixture { dir: common::TempDir::new(name) };
    for n in ["acme", "globex", "one", "two"] {
        std::fs::create_dir_all(p.project(n).join(".git")).unwrap();
    }
    let home = p.home();
    for (n, t) in [("acme", "Acme port"), ("globex", "Globex port"), ("one", "One port"), ("two", "Two port")] {
        p.ok(&p.project(n), &["remember", "-f", "-k", "fact", "-t", t, &format!("The {n} server listens on 80.")]);
    }
    p.ok(&home, &["remember", "-k", "preference", "-t", "Short answers", "--global", "Short answers, please."]);
    for n in ["acme", "globex"] {
        p.ok(&home, &["space", "add", n]);
        p.ok(&home, &["space", "assign", n, p.project(n).to_str().unwrap()]);
    }
    for t in ["Acme port", "Globex port", "One port", "Two port", "Short answers"] {
        verify(&p, t);
    }
    omoikane::protection::set(&p.db(), true).unwrap();
    p
}

/// By the library: `omoi verify` refuses in the shell of the agent that may be running these tests.
fn verify(p: &Fixture, title: &str) {
    omoikane::verified::verify(&mut p.db(), &p.id(title), "Ana").unwrap();
}

fn text_of(p: &Fixture, id: &str) -> String {
    p.db().query_row("SELECT content FROM memory WHERE id = ?1", [id], |f| f.get(0)).unwrap()
}

fn sealed(p: &Fixture, id: &str) -> bool {
    omoikane::memory::get(&p.db(), id).unwrap().verified.is_some()
}

/// `/tools/` is the agent, whatever it sends; `/api/tool/` the person, and only from the page.
#[test]
fn only_the_page_changes_a_protected_memory() {
    let p = protected("web-persona");
    let s = serve(&p, &p.home());
    let (id, view) = (p.id("One port"), s.view_token());
    let change = serde_json::json!({ "id": id, "content": "It listens on 81.", "reason": "moved" });
    for (origin, v) in [(false, None), (true, Some(view.as_str()))] {
        let (status, r) = s.sent("/tools/update", &change, origin, v);
        assert!(status == 200 && r.contains("\"proposed\": true"), "{status} {r}");
    }
    let (_, r) = s.sent("/tools/forget", &serde_json::json!({ "id": id }), true, Some(&view));
    assert!(r.contains("\"proposed\": true"), "{r}");
    for path in ["/api/tool/update", "/api/tool/forget", "/api/tool/remember", "/api/proposal"] {
        for (origin, v) in [(false, None), (true, None), (false, Some(view.as_str())), (true, Some("0000"))] {
            let (status, r) = s.sent(path, &change, origin, v);
            assert_eq!(status, 403, "{path} {origin} {v:?}: {r}");
        }
    }
    assert_eq!(text_of(&p, &id), "The one server listens on 80.");
    assert!(sealed(&p, &id));

    let (status, r) = s.page("/api/tool/search", serde_json::json!({ "query": "port" }));
    assert_eq!(status, 404, "{r}");
    let (status, r) = s.page("/api/tool/update", change);
    assert!(status == 200 && !r.contains("proposed"), "{status} {r}");
    assert_eq!(text_of(&p, &id), "It listens on 81.");
    let (status, r) = s.page("/api/tool/remember", serde_json::json!({ "title": "From the page", "content": "Text.", "kind": "fact", "force": true }));
    assert_eq!(status, 200, "{r}");
    let two = p.id("Two port");
    let (status, r) = s.page("/api/tool/forget", serde_json::json!({ "id": two }));
    assert_eq!(status, 200, "{r}");
    assert_eq!(p.count("SELECT count(*) FROM memory WHERE id = ?1", &two), 0);
    // Not even from the page outside what it sees.
    let acme = serve(&p, &p.project("acme"));
    let globex = p.id("Globex port");
    let (status, r) = acme.page("/api/tool/update", serde_json::json!({ "id": globex, "content": "Mine." }));
    assert_ne!(status, 200, "{r}");
    assert_eq!(text_of(&p, &globex), "The globex server listens on 80.");
}

/// Accept, accept and verify, and reject, from the page.
#[test]
fn the_page_decides_the_proposals() {
    let p = protected("web-propuestas");
    let s = serve(&p, &p.home());
    let propose = |title: &str, content: &str| -> i64 {
        let (_, r) = s.post("/tools/update", serde_json::json!({ "id": p.id(title), "content": content, "reason": "moved" }));
        serde_json::from_str::<serde_json::Value>(&r).unwrap()["proposal"].as_i64().unwrap_or_else(|| panic!("{r}"))
    };
    let list = || -> serde_json::Value { serde_json::from_str(&s.get("/api/proposals")).unwrap() };
    let decide = |title: &str, n: i64, action: &str| s.page("/api/proposal", serde_json::json!({ "id": p.id(title), "n": n, "action": action, "reason": "no, 80" }));

    let one = propose("One port", "81.");
    let late = propose("One port", "82.");
    let l = list();
    assert_eq!((l[0]["n"].as_i64(), l[0]["stale"].as_bool(), l[0]["content"].as_str()), (Some(one), Some(false), Some("81.")), "{l}");
    assert!(l[0]["diff"].as_str().unwrap().contains("81."), "{l}");
    assert_eq!(decide("One port", one, "whatever").0, 400);
    let (status, r) = decide("One port", one, "accept");
    assert_eq!(status, 200, "{r}");
    assert_eq!(text_of(&p, &p.id("One port")), "81.");
    assert!(!sealed(&p, &p.id("One port")), "accepted without verifying");
    assert_eq!(decide("One port", one, "accept").0, 400, "twice");
    assert_eq!(list()[0]["stale"], true, "made on the text there was before");
    assert_eq!(decide("One port", late, "accept").0, 400);
    assert_eq!(decide("One port", late, "reject").0, 200);

    let n = propose("Two port", "83.");
    assert_eq!(decide("Two port", n, "verify").0, 200);
    assert_eq!(text_of(&p, &p.id("Two port")), "83.");
    assert!(sealed(&p, &p.id("Two port")));

    let n = propose("Two port", "84.");
    assert_eq!(decide("Two port", n, "reject").0, 200);
    let (_, r) = s.post("/tools/update", serde_json::json!({ "id": p.id("Two port"), "content": "84.", "reason": "moved" }));
    assert!(r.contains("\"proposed\": false") && r.contains("no, 80"), "{r}");
    assert_eq!(list(), serde_json::json!([]));
}

/// What one client's agent proposed on a memory both see isn't there for the other.
#[test]
fn proposals_do_not_cross_spaces_on_the_web() {
    let p = protected("web-propuestas-espacio");
    let (acme, globex) = (serve(&p, &p.project("acme")), serve(&p, &p.project("globex")));
    let id = p.id("Short answers");
    let (_, r) = acme.post("/tools/update", serde_json::json!({ "id": id, "content": "Long.", "reason": "Acme asked for it" }));
    let n = serde_json::from_str::<serde_json::Value>(&r).unwrap()["proposal"].as_i64().unwrap_or_else(|| panic!("{r}"));
    assert!(acme.get("/api/proposals").contains("Acme asked for it"));
    assert_eq!(globex.get("/api/proposals"), "[]");
    for action in ["accept", "verify", "reject"] {
        let (status, r) = globex.page("/api/proposal", serde_json::json!({ "id": id, "n": n, "action": action }));
        assert!(status == 400 && !r.contains("Acme"), "{status} {r}");
    }
    assert_eq!(text_of(&p, &id), "Short answers, please.");
    let home = serve(&p, &p.home());
    assert!(home.get("/api/proposals").contains("Acme asked for it"), "from the home folder, all of them");
    let (status, r) = home.page("/api/proposal", serde_json::json!({ "id": id, "n": n, "action": "reject" }));
    assert_eq!(status, 200, "{r}");
}

/// The four routes that never asked for the page's token do so only with the protection on.
#[test]
fn the_old_routes_ask_for_the_token_only_when_protected() {
    let p = protected("web-rutas");
    let s = serve(&p, &p.home());
    let one = p.id("One port");
    let calls = || {
        [
            ("/api/redact", serde_json::json!({ "id": one })),
            ("/api/split", serde_json::json!({ "id": one, "parts": [{ "title": "One port", "content": "80." }, { "title": "Rest", "content": "More." }] })),
            ("/api/restore", serde_json::json!({ "id": "ZZZZ" })),
            ("/api/contradiction", serde_json::json!({ "a": one, "b": one, "keep": "both" })),
        ]
    };
    let before = text_of(&p, &one);
    for (path, body) in calls() {
        assert_eq!(s.post(path, body).0, 403, "{path}");
    }
    assert_eq!(text_of(&p, &one), before);
    for (path, body) in calls() {
        let (status, r) = s.page(path, body);
        assert_ne!(status, 403, "{path}: {r}");
    }
    assert_eq!(text_of(&p, &one), "80.", "the split went through from the page");
    omoikane::protection::set(&p.db(), false).unwrap();
    for (path, body) in calls() {
        let (status, r) = s.post(path, body);
        assert_ne!(status, 403, "{path}: {r}");
    }
}

/// «Run» is the person even if the server was started from an agent's shell.
#[test]
fn run_is_the_person_from_an_agents_shell() {
    let p = protected("web-run");
    // The same command in that shell is refused: it would move the verified one.
    let o = p.command(&p.home()).args(["projects", "merge", "one", "two", "--force"]).env("CLAUDECODE", "1").stdin(Stdio::null()).output().unwrap();
    assert!(!o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
    let s = serve_with(&p, &p.home(), &[("CLAUDECODE", "1")]);
    let (status, r) = s.run("omoi projects merge one two --force");
    assert_eq!(status, 200, "{r}");
    assert_eq!(p.count("SELECT count(*) FROM memory m JOIN project p ON p.id = m.project_id WHERE p.name = ?1", "two"), 2);
}
