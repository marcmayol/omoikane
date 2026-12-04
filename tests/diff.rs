//! `omoi diff`: what came in, changed or left between two dates, from the history Omoikane already
//! keeps (`created_at`, `memory_version`, the trash and the tombstones). The dates are set by hand
//! in the database, as if each thing had happened on that day.

mod common;

use omoikane::db;
use omoikane::diff::{self, Window};
use omoikane::memory::{self, Changes, Kind, NewMemory, Scope};
use rusqlite::{Connection, params};

fn save(db: &mut Connection, project: &str, title: &str, created: &str) -> String {
    let n = NewMemory { project: project.into(), kind: Some(Kind::Fact), title: title.into(), content: format!("{title}.\nSecond line."), ..Default::default() };
    let id = memory::save(db, n, None).unwrap().id;
    db.execute("UPDATE memory SET created_at = ?2, updated_at = ?2 WHERE id = ?1", params![id, created]).unwrap();
    id
}

fn change(db: &mut Connection, id: &str, title: Option<&str>, content: Option<&str>, reason: &str, at: &str) {
    let c = Changes { title: title.map(Into::into), content: content.map(Into::into), reason: Some(reason.into()), ..Default::default() };
    memory::update(db, id, c, None).unwrap();
    // The snapshot just saved stopped being live on that day.
    db.execute(
        "UPDATE memory_version SET changed_at = ?2 WHERE memory_id = ?1 AND version = (SELECT max(version) FROM memory_version WHERE memory_id = ?1)",
        params![id, at],
    )
    .unwrap();
    db.execute("UPDATE memory SET updated_at = ?2 WHERE id = ?1", params![id, at]).unwrap();
}

fn forgotten_on(db: &Connection, id: &str, at: &str) {
    db.execute("UPDATE forgotten SET deleted_at = ?2 WHERE id = ?1", params![id, at]).unwrap();
    db.execute("UPDATE tombstone SET deleted_at = ?2 WHERE id = ?1", params![id, at]).unwrap();
}

/// `_dir` goes last: struct fields are dropped in order, and on Windows the folder can't be deleted
/// while the database is open.
struct Base {
    db: Connection,
    repo: String,
    ids: std::collections::HashMap<&'static str, String>,
    _dir: common::TempDir,
}

/// November 2026 in a project, plus a memory of another project.
fn november(name: &str) -> Base {
    let dir = common::TempDir::new(&format!("diff-{name}"));
    for p in ["repo", "other"] {
        std::fs::create_dir_all(dir.join(p).join(".git")).unwrap();
    }
    let repo = omoikane::project::of_dir(&dir.join("repo")).unwrap();
    let other = omoikane::project::of_dir(&dir.join("other")).unwrap();
    let mut db = db::open(&dir.join("o.db")).unwrap();
    omoikane::project::register(&db, &repo).unwrap();
    omoikane::project::register(&db, &other).unwrap();
    let mut ids = std::collections::HashMap::new();

    let quiet = save(&mut db, &repo, "Untouched", "2026-10-01T10:00:00.000Z");
    let edited = save(&mut db, &repo, "Port is 8010", "2026-10-01T10:00:00.000Z");
    change(&mut db, &edited, Some("Port is 8020"), Some("Port is 8020.\nSecond line."), "moved port", "2026-11-10T09:00:00.000Z");
    // After the range: it doesn't count, and the end shows the November text.
    change(&mut db, &edited, Some("Port is 9000"), None, "again", "2026-12-10T09:00:00.000Z");
    let reverted = save(&mut db, &repo, "Back and forth", "2026-10-01T10:00:00.000Z");
    change(&mut db, &reverted, Some("Something else"), None, "oops", "2026-11-05T09:00:00.000Z");
    change(&mut db, &reverted, Some("Back and forth"), None, "undo", "2026-11-06T09:00:00.000Z");
    let new = save(&mut db, &repo, "Cache lives on D:", "2026-11-15T10:00:00.000Z");
    let late = save(&mut db, &repo, "December news", "2026-12-05T10:00:00.000Z");
    let gone = save(&mut db, &repo, "Old server", "2026-10-01T10:00:00.000Z");
    memory::forget(&mut db, &gone).unwrap();
    forgotten_on(&db, &gone, "2026-11-20T10:00:00.000Z");
    let brief = save(&mut db, &repo, "Came and went", "2026-11-02T10:00:00.000Z");
    memory::forget(&mut db, &brief).unwrap();
    forgotten_on(&db, &brief, "2026-11-03T10:00:00.000Z");
    let keeper = save(&mut db, &repo, "Deploy steps", "2026-10-01T10:00:00.000Z");
    let merged = save(&mut db, &repo, "Deploy needs the key", "2026-10-01T10:00:00.000Z");
    let purged = save(&mut db, &repo, "Deploy on Fridays", "2026-10-01T10:00:00.000Z");
    let c = Changes { content: Some("Deploy steps, with the key, never on Fridays.".into()), ..Default::default() };
    memory::absorb(&mut db, &keeper, &[merged.clone(), purged.clone()], c, None).unwrap();
    db.execute("UPDATE memory_version SET changed_at = '2026-11-21T10:00:00.000Z' WHERE memory_id = ?1", [&keeper]).unwrap();
    forgotten_on(&db, &merged, "2026-11-21T10:00:00.000Z");
    forgotten_on(&db, &purged, "2026-11-21T10:00:00.000Z");
    // Emptied from the trash: the keeper's history still says what it was.
    db.execute("DELETE FROM forgotten WHERE id = ?1", [&purged]).unwrap();
    let elsewhere = save(&mut db, &other, "Other project's news", "2026-11-12T10:00:00.000Z");
    for (k, v) in [("quiet", quiet), ("edited", edited), ("reverted", reverted), ("new", new), ("late", late), ("gone", gone), ("brief", brief), ("keeper", keeper), ("merged", merged), ("purged", purged), ("elsewhere", elsewhere)] {
        ids.insert(k, v);
    }
    Base { db, repo, ids, _dir: dir }
}

#[test]
fn added_changed_and_removed_in_november() {
    let b = november("nov");
    let w = Window::parse(&b.db, "2026-11-01", Some("2026-11-30")).unwrap();
    assert_eq!(w.until.as_deref(), Some("2026-12-01"), "a bare day counts whole");
    let r = diff::between(&b.db, &Scope::from_project(&b.db, &b.repo).unwrap(), &w, 50).unwrap();
    let id = |k: &str| b.ids[k].clone();

    let added: Vec<&str> = r.added.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(added, vec![id("new").as_str()], "{r:#?}");
    assert_eq!(r.added[0].title, "Cache lives on D:");

    let changed: Vec<&str> = r.changed.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(changed, vec![id("keeper").as_str(), id("edited").as_str()], "{r:#?}");
    let e = &r.changed[1];
    assert_eq!((e.title_before.as_str(), e.title_after.as_str()), ("Port is 8010", "Port is 8020"));
    assert_eq!(e.content_diff, vec!["- Port is 8010.", "+ Port is 8020."]);
    assert_eq!((e.lines_removed, e.lines_added, e.changes), (1, 1, 1));
    assert_eq!(e.reasons, vec!["moved port".to_string()]);
    // The keeper got the tags and paths of the absorbed ones (none here) and its new text.
    assert!(r.changed[0].content_diff.iter().any(|l| l.contains("never on Fridays")));

    let removed: Vec<(&str, &str, bool, bool)> = r.removed.iter().map(|x| (x.id.as_str(), x.how, x.in_trash, x.added_in_range)).collect();
    let mut want = [
        (id("merged"), "absorbed", true, false),
        (id("purged"), "absorbed", false, false),
        (id("gone"), "forgotten", true, false),
        (id("brief"), "forgotten", true, true),
    ];
    // The two absorbed ones leave at the same moment: newest id first.
    want[..2].sort_by(|a, b| b.0.cmp(&a.0));
    assert_eq!(removed, want.iter().map(|(a, b, c, d)| (a.as_str(), *b, *c, *d)).collect::<Vec<_>>(), "{r:#?}");
    let purged = r.removed.iter().find(|x| x.id == id("purged")).unwrap();
    assert_eq!(purged.title.as_deref(), Some("Deploy on Fridays"));
    assert_eq!(purged.into.as_deref(), Some(id("keeper").as_str()));
    assert_eq!((r.counts.added, r.counts.changed, r.counts.removed), (1, 2, 4));
}

#[test]
fn scope_end_and_limit() {
    let b = november("ends");
    let id = |k: &str| b.ids[k].clone();
    // From everywhere, the other project's memory came in too.
    let w = Window::parse(&b.db, "2026-11-01", Some("2026-11-30")).unwrap();
    let all = diff::between(&b.db, &Scope::All, &w, 50).unwrap();
    assert!(all.added.iter().any(|a| a.id == id("elsewhere")));
    assert_eq!(all.counts.added, 2);
    // Without an end, up to now: December's news and the second change count.
    let w = Window::parse(&b.db, "2026-11-01", None).unwrap();
    let r = diff::between(&b.db, &Scope::from_project(&b.db, &b.repo).unwrap(), &w, 50).unwrap();
    assert!(r.added.iter().any(|a| a.id == id("late")));
    let e = r.changed.iter().find(|c| c.id == id("edited")).unwrap();
    assert_eq!((e.title_after.as_str(), e.changes), ("Port is 9000", 2));
    // Only December: the November changes are the start, not a change.
    let w = Window::parse(&b.db, "2026-12-01", None).unwrap();
    let r = diff::between(&b.db, &Scope::from_project(&b.db, &b.repo).unwrap(), &w, 1).unwrap();
    assert_eq!(r.changed.len(), 1);
    assert_eq!(r.changed[0].title_before, "Port is 8020");
    assert_eq!(r.counts.removed, 0);
    // The limit cuts the lists, not the counts.
    let w = Window::parse(&b.db, "2026-11-01", Some("2026-11-30")).unwrap();
    let r = diff::between(&b.db, &Scope::from_project(&b.db, &b.repo).unwrap(), &w, 1).unwrap();
    assert_eq!((r.removed.len(), r.counts.removed), (1, 4));
    // The end before the start is an error; so is a date that isn't one.
    assert!(Window::parse(&b.db, "2026-11-10", Some("2026-11-01")).is_err());
    assert!(Window::parse(&b.db, "tuesday", None).is_err());
}
