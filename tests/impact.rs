//! 1.23: what forgetting a memory, or changing its tags, would leave behind (`impact`), and how
//! `forget` and `update` tell it.

mod common;

use omoikane::impact::{self, Impact};
use omoikane::memory::{self, Changes, Kind, NewMemory};
use omoikane::verdicts::{self, COMPATIBLE, CONTRADICTS, SUPERSEDED};
use omoikane::{db, links, project, skill};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::process::{Command, Stdio};

struct Env {
    db: Connection,
    repo: String,
    /// The last one: the folder is deleted once the database is closed.
    dir: common::TempDir,
}

impl Env {
    fn new(name: &str) -> Env {
        let dir = common::TempDir::new(&format!("impact-{name}"));
        std::fs::create_dir_all(dir.join("repo").join(".git")).unwrap();
        let repo = project::of_dir(&dir.join("repo")).unwrap();
        let db = db::open(&dir.join("o.db")).unwrap();
        project::register(&db, &repo).unwrap();
        Env { db, repo, dir }
    }

    fn save(&mut self, title: &str, content: &str, tags: &[&str]) -> String {
        let project = self.repo.clone();
        self.save_in(&project, title, content, tags)
    }

    fn save_in(&mut self, project: &str, title: &str, content: &str, tags: &[&str]) -> String {
        let n = NewMemory { project: project.into(), kind: Some(Kind::Fact), title: title.into(), content: content.into(), tags: tags.iter().map(|t| t.to_string()).collect(), ..Default::default() };
        memory::save(&mut self.db, n, None).unwrap().id
    }

    fn judge(&self, a: &str, b: &str, relation: &str) {
        verdicts::set(&self.db, a, b, relation, "", "test").unwrap();
    }

    fn forgetting(&self, id: &str) -> Impact {
        impact::of_forgetting(&self.db, &self.repo, id).unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_omoi"));
        c.args(args)
            .current_dir(self.dir.join("repo"))
            .env("OMOIKANE_DB", self.dir.join("o.db"))
            .env("OMOIKANE_HOME", self.dir.join("home"))
            .env("OMOIKANE_MODELS", self.dir.join("models"))
            .env("OMOIKANE_AUTO_UPDATE", "0")
            .env("OMOIKANE_SYNC_AUTO", "0")
            .env("USERPROFILE", self.dir.join("user"))
            .env("HOME", self.dir.join("user"))
            .env_remove("OMOIKANE_LANG")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        common::without_session_vars(&mut c);
        c
    }

    fn run(&self, args: &[&str], input: &str) -> (bool, String, String) {
        let mut child = self.command(args).spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let o = child.wait_with_output().unwrap();
        (o.status.success(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    }

    fn tool(&self, name: &str, args: Value) -> Value {
        let (ok, out, err) = self.run(&["tool", name], &args.to_string());
        assert!(ok, "{name}: {out}{err}");
        serde_json::from_str(&out).unwrap()
    }

    /// Every row of every table, to see that nothing was written.
    fn dump(&self) -> BTreeMap<String, Vec<String>> {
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
}

fn links_of(i: &Impact) -> Vec<(String, String)> {
    i.broken_links.iter().map(|l| (l.id.clone(), l.link.clone())).collect()
}

fn ids(v: &[impact::Ref]) -> Vec<String> {
    v.iter().map(|x| x.id.clone()).collect()
}

#[test]
fn links_that_would_break() {
    let mut e = Env::new("links");
    let target = e.save("Destino", "Lo que se olvida.", &["horno", "compartida"]);
    let by_tag = e.save("Por etiqueta", "Ver [[Horno]] y otra vez [[Horno]].", &[]);
    let by_id = e.save("Por id", &format!("Ver [[{}]].", &target[..20]), &[]);
    // Another live one carries the tag: it still leads somewhere.
    e.save("Otra", "También.", &["compartida"]);
    e.save("Con dos destinos", "Ver [[compartida]].", &[]);
    // Its own links go with it, and a link to a tag of its own is its name.
    e.save("Se nombra", "Soy [[horno-propio]].", &["horno_propio"]);
    let mut expected = vec![(by_tag, "Horno".to_string()), (by_id, target[..20].to_string())];
    expected.sort();
    assert_eq!(links_of(&e.forgetting(&target)), expected);
}

#[test]
fn the_tag_comes_before_the_id() {
    let mut e = Env::new("tagid");
    let target = e.save("Destino", "Uno.", &[]);
    let start = target[..20].to_lowercase();
    let tagged = e.save("Lleva el id de otra como etiqueta", "Dos.", &[&start]);
    let from = e.save("Enlaza", &format!("Ver [[{start}]]."), &[]);
    // The link leads to the one with the tag: forgetting the one with that id breaks nothing, and without the
    // tag it falls back to the id.
    assert_eq!(links_of(&e.forgetting(&target)), []);
    assert_eq!(links_of(&e.forgetting(&tagged)), []);
    memory::forget(&mut e.db, &tagged).unwrap();
    assert_eq!(links_of(&e.forgetting(&target)), [(from, start)]);
}

#[test]
fn a_start_of_id_that_still_leads_to_another() {
    let mut e = Env::new("prefix");
    let a = e.save("Uno", "Uno.", &[]);
    // Same first characters: a memory put in with an id made from the other.
    let b = format!("{}{}", &a[..20], if a.ends_with("ZZZZZZ") { "YYYYYY" } else { "ZZZZZZ" });
    let other = e.save("Dos", "Dos.", &[]);
    e.db.execute("UPDATE memory SET id = ?2 WHERE id = ?1", [&other, &b]).unwrap();
    e.save("Enlaza", &format!("Ver [[{}]].", &a[..20]), &[]);
    let exact = e.save("Enlaza entero", &format!("Ver [[{a}]]."), &[]);
    assert_eq!(links_of(&e.forgetting(&a)), [(exact, a.clone())]);
}

#[test]
fn only_the_new_ones() {
    let mut e = Env::new("new");
    let target = e.save("Destino", "Uno.", &["bueno"]);
    let from = e.save("Enlaza", "Ver [[no-existe]] y [[bueno]].", &[]);
    let expected = [(from, "bueno".to_string())];
    // Same with the review up to date and without it.
    assert_eq!(links_of(&e.forgetting(&target)), expected);
    omoikane::review::refresh(&e.db).unwrap();
    assert_eq!(links_of(&e.forgetting(&target)), expected);
    e.db.execute("DELETE FROM review", []).unwrap();
    assert_eq!(links_of(&e.forgetting(&target)), expected);
}

#[test]
fn memories_that_hold_again() {
    let mut e = Env::new("force");
    let [a, b, c, d] = ["A", "B", "C", "D"].map(|t| e.save(t, &format!("Dice {t}."), &[]));
    // A ← B ← C.
    e.judge(&a, &b, SUPERSEDED);
    e.judge(&b, &c, SUPERSEDED);
    assert_eq!(ids(&e.forgetting(&b).back_in_force), std::slice::from_ref(&a));
    assert_eq!(ids(&e.forgetting(&c).back_in_force), std::slice::from_ref(&b));
    assert_eq!(ids(&e.forgetting(&a).back_in_force), [] as [String; 0]);
    // Another live one also supersedes A.
    e.judge(&a, &d, SUPERSEDED);
    assert_eq!(ids(&e.forgetting(&b).back_in_force), [] as [String; 0]);
    // A verdict that no longer holds doesn't count.
    e.judge(&a, &d, COMPATIBLE);
    assert_eq!(ids(&e.forgetting(&b).back_in_force), [a]);
}

#[test]
fn memories_that_come_off_hold() {
    let mut e = Env::new("hold");
    let [old, new, newer] = ["Vieja", "Nueva", "Más nueva"].map(|t| e.save(t, &format!("Dice {t}."), &[]));
    e.judge(&new, &old, CONTRADICTS);
    assert_eq!(ids(&e.forgetting(&new).off_hold), std::slice::from_ref(&old));
    // The one on hold goes: nothing comes off hold.
    assert_eq!(e.forgetting(&old), Impact::default());
    e.judge(&newer, &old, CONTRADICTS);
    assert_eq!(ids(&e.forgetting(&new).off_hold), [] as [String; 0]);
}

#[test]
fn skills_left_orphan() {
    let mut e = Env::new("skill");
    let id = e.save("Publicar una versión", "1. Etiquetar.\n2. Empujar.", &[]);
    let other = e.save("Otra", "Nada.", &[]);
    skill::write(&e.db, &e.repo, &id, skill::Target::Both, false, false).unwrap();
    assert_eq!(e.forgetting(&id).skills, [".agents/skills/publicar-una-version/SKILL.md", ".claude/skills/publicar-una-version/SKILL.md"]);
    assert_eq!(e.forgetting(&other), Impact::default());
}

#[test]
fn nothing_from_another_space() {
    let mut e = Env::new("scope");
    let folder = |name: &str| {
        std::fs::create_dir_all(e.dir.join(name).join(".git")).unwrap();
        let f = project::of_dir(&e.dir.join(name)).unwrap();
        let id = project::register(&e.db, &f).unwrap();
        (f, id)
    };
    let ((a1, a1_id), (a2, a2_id), (b1, b1_id)) = (folder("a1"), folder("a2"), folder("b1"));
    let (sa, sb) = (project::create_space(&e.db, "Acme").unwrap(), project::create_space(&e.db, "Globex").unwrap());
    project::assign_space(&e.db, a1_id, Some(sa)).unwrap();
    project::assign_space(&e.db, a2_id, Some(sa)).unwrap();
    project::assign_space(&e.db, b1_id, Some(sb)).unwrap();

    // A global one that everybody links to and that supersedes one of each.
    let global = e.save_in("", "Regla", "Vale para todos.", &["regla"]);
    let none = e.repo.clone();
    let of = [&a1, &a2, &b1, &none, &String::new()].map(|p| {
        let name = if p.is_empty() { "global" } else { p.rsplit(['/', '\\']).next().unwrap() }.to_string();
        let id = e.save_in(p, &format!("Secreto de {name}"), "Ver [[regla]].", &[]);
        e.judge(&id, &global, SUPERSEDED);
        (name, id)
    });
    let trade = {
        let n = NewMemory { kind: Some(Kind::Fact), title: "De oficio".into(), content: "Ver [[regla]].".into(), tags: vec!["trade:cobol".into()], ..Default::default() };
        memory::save(&mut e.db, n, None).unwrap().id
    };

    let sorted = |v: &[&str]| -> BTreeSet<String> { v.iter().map(|n| of.iter().find(|(x, _)| x == n).unwrap().1.clone()).collect() };
    let all: BTreeSet<String> = of.iter().map(|(_, id)| id.clone()).collect();
    // From each place, what `get` reaches: its space's projects and the global ones, never another space's.
    let general = std::env::home_dir().unwrap().to_string_lossy().to_string();
    for (from, expected) in [
        (&a1, sorted(&["a1", "a2", "global"])),
        (&a2, sorted(&["a1", "a2", "global"])),
        (&b1, sorted(&["b1", "global"])),
        (&none, sorted(&["repo", "global"])),
        (&general, all.clone()),
    ] {
        let i = impact::of_forgetting(&e.db, from, &global).unwrap();
        assert_eq!(i.back_in_force.iter().map(|x| x.id.clone()).collect::<BTreeSet<_>>(), expected, "{from}");
        let mut with_trade = expected.clone();
        // The trade nobody here has is seen only from the general folder.
        if *from == general {
            with_trade.insert(trade.clone());
        }
        assert_eq!(i.broken_links.iter().map(|x| x.id.clone()).collect::<BTreeSet<_>>(), with_trade, "{from}");
        let text = i.to_json().unwrap().to_string();
        for (name, id) in of.iter().filter(|(_, id)| !expected.contains(id)) {
            assert!(!text.contains(id.as_str()) && !text.contains(&format!("Secreto de {name}")), "{from}: {text}");
        }
        assert!(!text.contains("more"), "{text}");
    }
}

#[test]
fn many_are_cut_and_counted() {
    let mut e = Env::new("many");
    let target = e.save("Destino", "Uno.", &["bueno"]);
    for i in 0..13 {
        e.save(&format!("Enlaza {i}"), "Ver [[bueno]].", &[]);
    }
    let v = e.forgetting(&target).to_json().unwrap();
    assert_eq!((v["broken_links"].as_array().unwrap().len(), &v["more"]), (10, &json!({ "broken_links": 3 })));
    assert_eq!(e.forgetting(&target).broken_links.len(), 13);
}

#[test]
fn forget_says_it_and_dry_run_writes_nothing() {
    let mut e = Env::new("tool");
    let target = e.save("Destino", "Uno.", &["bueno"]);
    let from = e.save("Enlaza", "Ver [[bueno]].", &[]);
    let expected = json!({ "broken_links": [{ "id": from, "title": "Enlaza", "link": "bueno" }] });
    // What any reading tool prepares the first time is done before looking.
    e.tool("get", json!({ "id": target }));
    let before = e.dump();
    let v = e.tool("forget", json!({ "id": target, "dry_run": true }));
    assert_eq!(v, json!({ "would_forget": target, "title": "Destino", "consequences": expected }));
    let (ok, out, err) = e.run(&["forget", &target, "--dry-run"], "");
    assert!(ok && out.contains("[[bueno]]") && out.contains("Enlaza"), "{out}{err}");
    let (_, out, _) = e.run(&["forget", &target, "--dry-run", "--json"], "");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), v);
    assert_eq!(e.dump(), before);

    let v = e.tool("forget", json!({ "id": target }));
    assert_eq!(v, json!({ "forgotten": target, "title": "Destino", "consequences": expected }));
    // Nothing behind: nothing to say.
    let v = e.tool("forget", json!({ "id": from }));
    assert_eq!(v, json!({ "forgotten": from, "title": "Enlaza" }));

    // The CLI keeps its JSON and adds them.
    let target = e.save("Destino", "Uno.", &["bueno"]);
    e.save("Enlaza", "Ver [[bueno]].", &[]);
    let (ok, out, err) = e.run(&["forget", &target, "--yes", "--json"], "");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert!(ok && v["id"] == target.as_str() && v["content"] == "Uno." && v["consequences"]["broken_links"][0]["link"] == "bueno", "{out}{err}");
}

#[test]
fn dry_run_schedules_no_sync() {
    let mut e = Env::new("sync");
    let target = e.save("Destino", "Uno.", &[]);
    let mark = |e: &Env| -> Vec<std::path::PathBuf> {
        let mut v: Vec<_> = std::fs::read_dir(&*e.dir).unwrap().chain(std::fs::read_dir(e.dir.join("home")).into_iter().flatten()).flatten().map(|f| f.path()).filter(|p| !p.to_string_lossy().contains("o.db-")).collect();
        v.sort();
        v
    };
    e.tool("get", json!({ "id": target }));
    let before = mark(&e);
    e.tool("forget", json!({ "id": target, "dry_run": true }));
    e.run(&["forget", &target, "--dry-run"], "");
    assert_eq!(mark(&e), before);
}

// --- Against what really happens --------------------------------------------------------------------

/// A small generator, always the same.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// (broken links, superseded, on hold), read again from the database.
type State = (BTreeSet<(String, String)>, BTreeSet<String>, BTreeSet<String>);

fn state(db: &Connection) -> State {
    let broken = links::recompute(db).unwrap().into_iter().collect();
    let superseded = verdicts::pairs(db).unwrap().into_values().filter(|v| v.relation == SUPERSEDED).map(|v| v.memory_id).collect();
    (broken, superseded, verdicts::on_hold(db).unwrap().into_iter().collect())
}

fn new_ones<T: Ord + Clone>(after: &BTreeSet<T>, before: &BTreeSet<T>) -> BTreeSet<T> {
    after.difference(before).cloned().collect()
}

/// A database with memories that link to each other, supersede and contradict each other at random.
fn generated(e: &mut Env, seed: u64) -> Vec<String> {
    let mut d = Dice(seed);
    let mut all: Vec<String> = Vec::new();
    for i in 0..60 {
        let tags: Vec<String> = (0..d.roll(3)).map(|_| format!("nota-{}", d.roll(25))).collect();
        let mut text = format!("Memoria {i}.");
        for _ in 0..d.roll(4) {
            match d.roll(3) {
                0 if !all.is_empty() => {
                    let to = &all[d.roll(all.len())];
                    text += &format!(" [[{}]]", &to[..[10, 18, 26][d.roll(3)]]);
                }
                _ => text += &format!(" [[Nota {}|así]]", d.roll(28)),
            }
        }
        let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
        let id = e.save(&format!("Memoria {i}"), &text, &tags);
        // In threes with the same start, as when they are saved in the same millisecond.
        let same = format!("{}{}", &all.get(i / 3 * 3).unwrap_or(&id)[..10], &id[10..]);
        e.db.execute("UPDATE memory SET id = ?2 WHERE id = ?1", [&id, &same]).unwrap();
        all.push(same);
    }
    for _ in 0..50 {
        let (a, b) = (d.roll(60), d.roll(60));
        if a != b {
            e.judge(&all[a], &all[b], [SUPERSEDED, SUPERSEDED, CONTRADICTS, COMPATIBLE][d.roll(4)]);
        }
    }
    all
}

#[test]
fn what_it_says_is_what_happens() {
    for seed in [7, 1234] {
        let mut e = Env::new(&format!("sweep{seed}"));
        let all = generated(&mut e, seed);
        let before = state(&e.db);
        let mut found = (0, 0, 0);
        for id in &all {
            let said = e.forgetting(id);
            let copy = e.dir.join("copy.db");
            let _ = std::fs::remove_file(&copy);
            e.db.execute("VACUUM INTO ?1", [copy.to_string_lossy()]).unwrap();
            let mut other = db::open(&copy).unwrap();
            memory::forget(&mut other, id).unwrap();
            let after = state(&other);
            drop(other);
            let gone = |x: &String| x == id;
            assert_eq!(links_of(&said).into_iter().collect::<BTreeSet<_>>(), new_ones(&after.0, &before.0), "links of {id}");
            assert_eq!(ids(&said.back_in_force).into_iter().collect::<BTreeSet<_>>(), new_ones(&before.1, &after.1).into_iter().filter(|x| !gone(x)).collect(), "superseded by {id}");
            assert_eq!(ids(&said.off_hold).into_iter().collect::<BTreeSet<_>>(), new_ones(&before.2, &after.2).into_iter().filter(|x| !gone(x)).collect(), "on hold by {id}");
            found = (found.0 + said.broken_links.len(), found.1 + said.back_in_force.len(), found.2 + said.off_hold.len());
        }
        // It does look at something of each kind.
        assert!(found.0 > 5 && found.1 > 3 && found.2 > 1, "{found:?}");
    }
}

// --- update (tags and absorb) -----------------------------------------------------------------------

#[test]
fn a_tag_that_goes_says_which_links_it_breaks() {
    let mut e = Env::new("retag");
    let target = e.save("Destino", "Uno.", &["bueno", "malo"]);
    let from = e.save("Enlaza", "Ver [[bueno]] y [[no-existe]].", &[]);
    let v = e.tool("update", json!({ "id": target, "tags": ["bueno"] }));
    assert!(v.get("consequences").is_none(), "{v}");
    // The same name written another way still leads there.
    let v = e.tool("update", json!({ "id": target, "tags": ["Bueno", "otra"] }));
    assert!(v.get("consequences").is_none(), "{v}");
    let v = e.tool("update", json!({ "id": target, "tags": ["otra"] }));
    assert_eq!(v["consequences"], json!({ "broken_links": [{ "id": from, "title": "Enlaza", "link": "bueno" }] }));
    // Already broken: changing it again says nothing.
    let v = e.tool("update", json!({ "id": target, "tags": ["una mas"] }));
    assert!(v.get("consequences").is_none(), "{v}");

    // Another one keeps the tag.
    memory::update(&mut e.db, &target, Changes { tags: Some(vec!["bueno".into()]), ..Default::default() }, None).unwrap();
    let keeps = e.save("Otra", "Dos.", &["bueno"]);
    let v = e.tool("update", json!({ "id": target, "tags": [] }));
    assert!(v.get("consequences").is_none(), "{v}");

    // From the CLI, too.
    let (ok, out, err) = e.run(&["update", &keeps, "--no-tags"], "");
    assert!(ok && out.contains("[[bueno]]"), "{out}{err}");
    let (_, out, _) = e.run(&["update", &keeps, "--tag", "bueno", "--json"], "");
    assert!(serde_json::from_str::<Value>(&out).unwrap().get("consequences").is_none(), "{out}");
    let (_, out, _) = e.run(&["update", &keeps, "--no-tags", "--json"], "");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["consequences"]["broken_links"][0]["id"], from.as_str(), "{out}");
}

#[test]
fn its_own_links_as_they_end_up() {
    let mut e = Env::new("own");
    // A link to its own name isn't broken; without the tag, it is.
    let id = e.save("Se nombra", "Soy [[yo-misma]].", &["yo_misma"]);
    let v = e.tool("update", json!({ "id": id, "tags": [], "content": "Ya no me nombro." }));
    assert!(v.get("consequences").is_none(), "{v}");
    let v = e.tool("update", json!({ "id": id, "tags": ["yo-misma"], "content": "Soy [[yo-misma]]." }));
    assert!(v.get("consequences").is_none(), "{v}");
    let v = e.tool("update", json!({ "id": id, "tags": [] }));
    assert_eq!(v["consequences"]["broken_links"][0]["link"], "yo-misma", "{v}");
}

#[test]
fn absorbing_breaks_the_links_by_id_only() {
    let mut e = Env::new("absorb");
    let stays = e.save("Se queda", "Uno.", &[]);
    let a = e.save("Absorbida A", "Dos.", &["nota-a"]);
    let b = e.save("Absorbida B", &format!("Tres, ver [[{a}]]."), &["nota-b"]);
    let from = e.save("Enlaza", &format!("Ver [[nota-a]], [[nota-b]], [[{a}]] y [[{b}]]."), &[]);
    let v = e.tool("update", json!({ "id": stays, "content": "Todo junto.", "absorb": [a, b] }));
    // The tags move to the one that stays; the ids go. The link from B to A goes with B.
    assert_eq!(v["consequences"], json!({ "broken_links": [{ "id": from, "title": "Enlaza", "link": a }, { "id": from, "title": "Enlaza", "link": b }] }), "{v}");
    let broken: BTreeSet<(String, String)> = links::recompute(&e.db).unwrap().into_iter().collect();
    assert_eq!(broken, BTreeSet::from([(from.clone(), a), (from, b)]));
}

#[test]
fn what_update_says_is_what_happens() {
    let mut e = Env::new("retagsweep");
    let all = generated(&mut e, 99);
    let before = state(&e.db).0;
    let mut found = 0;
    for (i, id) in all.iter().enumerate() {
        let copy = e.dir.join("copy.db");
        let _ = std::fs::remove_file(&copy);
        e.db.execute("VACUUM INTO ?1", [copy.to_string_lossy()]).unwrap();
        let mut other = db::open(&copy).unwrap();
        // Even ones lose their tags; odd ones absorb the next two.
        let m = memory::get(&e.db, id).unwrap();
        let (tags, absorbed): (Option<Vec<String>>, Vec<String>) = if i % 2 == 0 { (Some(vec![]), vec![]) } else { (None, vec![all[(i + 1) % 60].clone(), all[(i + 2) % 60].clone()]) };
        let said = impact::of_updating(&e.db, &e.repo, id, tags.as_deref(), &absorbed, &m.content).unwrap();
        let c = Changes { tags, content: Some(m.content.clone()), ..Default::default() };
        if absorbed.is_empty() {
            memory::update(&mut other, id, c, None).unwrap();
        } else {
            memory::absorb(&mut other, id, &absorbed, c, None).unwrap();
        }
        let after = state(&other).0;
        assert_eq!(said.iter().map(|l| (l.id.clone(), l.link.clone())).collect::<BTreeSet<_>>(), new_ones(&after, &before), "{i}: {id}");
        found += said.len();
    }
    assert!(found > 10, "{found}");
}
