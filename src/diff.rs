//! `omoi diff`: which memories came in, changed or left between two dates.
//!
//! Everything comes from what Omoikane already keeps; the schema doesn't change:
//! - a memory's `created_at` says when it came in;
//! - each row of `memory_version` is a snapshot with the moment it stopped being the live one
//!   (`changed_at`), so the text a memory had on any day is the first snapshot that stopped being
//!   live after that day, or the live text if none did;
//! - the trash (`forgotten`) keeps what was forgotten, with its history and the day it left;
//! - `absorb` hangs the absorbed memory's history on the one that stays with the reason
//!   «absorbed from <id>», which says where it went (and keeps its title even after the trash is
//!   emptied);
//! - `tombstone` remembers the id and the day of every forget, also after the trash is emptied.
//!
//! What can't be known without changing the schema: when a memory moved to another project or
//! space, or was pinned (no snapshot is kept for those); the title of a memory forgotten (not
//! absorbed) and purged from the trash; and when a change that arrived by sync was made on the
//! other computer (its snapshot is dated when it arrived here).

use crate::memory::{self, Memory, Scope, Version};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::HashMap;

/// The reason `absorb` gives to the history it moves to the memory that stays.
const ABSORBED_FROM: &str = "absorbed from ";

/// Lines of the content diff shown per memory, at most.
pub const DIFF_LINES: usize = 8;
/// Characters per line of the content diff.
const LINE_CHARS: usize = 160;

/// The two ends: `since` included, `until` excluded (`None`: up to now), as stored dates
/// (`2026-11-01` or `2026-11-01T10:00…`), compared as text like the dates in the database.
#[derive(Clone, Debug, Serialize)]
pub struct Window {
    pub since: String,
    pub until: Option<String>,
}

impl Window {
    /// From what the user typed: `2026-11-01`, a date with a time, or `7d` / `2w` (see
    /// `diary::parse_date`). A bare day in `until` counts whole: `--until 2026-12-01` goes up to
    /// the end of that day.
    pub fn parse(db: &Connection, since: &str, until: Option<&str>) -> Result<Window> {
        let since = crate::diary::parse_date(db, since)?;
        let until = match until {
            Some(u) => {
                let u = crate::diary::parse_date(db, u)?;
                Some(if u.len() == 10 { db.query_row("SELECT date(?1, '+1 day')", [&u], |f| f.get::<_, String>(0))? } else { u })
            }
            None => None,
        };
        if let Some(u) = &until {
            ensure!(
                *u > since,
                crate::tr!("--until ({u}) must come after --since ({since})", "--until ({u}) tiene que ser posterior a --since ({since})")
            );
        }
        Ok(Window { since, until })
    }

    fn before_end(&self, at: &str) -> bool {
        self.until.as_deref().is_none_or(|u| at < u)
    }

    fn contains(&self, at: &str) -> bool {
        at >= self.since.as_str() && self.before_end(at)
    }
}

/// A memory that came in between the two dates, as it was at the end.
#[derive(Clone, Debug, Serialize)]
pub struct Added {
    pub id: String,
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub project: String,
    pub created_at: String,
    /// If it has been forgotten since (after the end of the range): when.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forgotten_at: Option<String>,
}

/// A memory that existed before the range and changed inside it: how it was at the start and at
/// the end.
#[derive(Clone, Debug, Serialize)]
pub struct Changed {
    pub id: String,
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub project: String,
    pub title_before: String,
    pub title_after: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind_before: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags_added: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags_removed: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths_added: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths_removed: Vec<String>,
    /// The content's changed lines, `- old` and `+ new`, at most `DIFF_LINES`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub content_diff: Vec<String>,
    /// Content lines removed and added in total (also those beyond `content_diff`).
    pub lines_removed: usize,
    pub lines_added: usize,
    /// How many times it changed inside the range.
    pub changes: usize,
    pub last_changed_at: String,
    /// The reasons given for those changes, oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
}

/// A memory that left between the two dates: forgotten (to the trash) or absorbed into another.
#[derive(Clone, Debug, Serialize)]
pub struct Removed {
    pub id: String,
    /// Unknown (`None`) for a memory forgotten and already deleted from the trash.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub project: String,
    pub removed_at: String,
    /// `forgotten` or `absorbed`.
    pub how: &'static str,
    /// With `absorbed`: the memory it went into.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
    /// Still in the trash (`omoi restore` brings it back).
    pub in_trash: bool,
    /// It also came in inside the range.
    pub added_in_range: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Counts {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
}

/// The differences, newest first in each list. `counts` are the totals, also when the lists are
/// cut at `limit`.
#[derive(Clone, Debug, Serialize)]
pub struct Diff {
    pub since: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    pub counts: Counts,
    pub added: Vec<Added>,
    pub changed: Vec<Changed>,
    pub removed: Vec<Removed>,
}

/// One memory's timeline: when it came in, its own snapshots (oldest first) and how it is now (live)
/// or was when forgotten.
struct Timeline {
    m: Memory,
    versions: Vec<Version>,
    forgotten_at: Option<String>,
}

/// The state that matters for a diff.
#[derive(PartialEq)]
struct State<'a> {
    title: &'a str,
    content: &'a str,
    kind: &'a str,
    tags: &'a [String],
    paths: &'a [String],
}

impl Timeline {
    /// How it was at moment `at`: the first snapshot that stopped being live at or after `at`, or
    /// the last state known.
    fn at(&self, at: Option<&str>) -> State<'_> {
        match at.and_then(|at| self.versions.iter().find(|v| v.changed_at.as_str() >= at)) {
            Some(v) => State { title: &v.title, content: &v.content, kind: &v.kind, tags: &v.tags, paths: &v.paths },
            None => State { title: &self.m.title, content: &self.m.content, kind: self.m.kind_str(), tags: &self.m.tags, paths: &self.m.paths },
        }
    }
}

/// Its own snapshots, oldest first: without those `absorb` hung on it from other memories.
fn own_versions(mut v: Vec<Version>) -> Vec<Version> {
    v.retain(|x| !x.reason.as_deref().is_some_and(|r| r.starts_with(ABSORBED_FROM)));
    v.sort_by(|a, b| a.changed_at.cmp(&b.changed_at).then(a.version.cmp(&b.version)));
    v
}

/// Where each absorbed memory went: id → (the one that stays, its last snapshot before leaving).
fn absorbed_into(db: &Connection, trash: &[(Memory, Vec<Version>, String)]) -> Result<HashMap<String, (String, Version)>> {
    let mut out: HashMap<String, (String, Version)> = HashMap::new();
    let mut keep = |into: &str, v: Version| {
        let Some(id) = v.reason.as_deref().and_then(|r| r.strip_prefix(ABSORBED_FROM)).map(|s| s.trim().to_string()) else { return };
        // The last one hung (the highest number) is the memory as it was when absorbed.
        match out.get(&id) {
            Some((_, prev)) if prev.version >= v.version => {}
            _ => {
                out.insert(id, (into.to_string(), v));
            }
        }
    };
    let mut q = db.prepare(
        "SELECT memory_id, version, kind, title, content, paths, tags, changed_at, reason, '{}'
         FROM memory_version WHERE reason LIKE 'absorbed from %'",
    )?;
    let mut rows = q.query([])?;
    while let Some(f) = rows.next()? {
        let into: String = f.get(0)?;
        let list = |i: usize| -> rusqlite::Result<Vec<String>> { Ok(serde_json::from_str(&f.get::<_, String>(i)?).unwrap_or_default()) };
        let v = Version {
            version: f.get(1)?,
            kind: f.get(2)?,
            title: f.get(3)?,
            content: f.get(4)?,
            paths: list(5)?,
            tags: list(6)?,
            changed_at: f.get(7)?,
            reason: f.get(8)?,
            extra: Default::default(),
        };
        keep(&into, v);
    }
    for (m, versions, _) in trash {
        for v in versions {
            keep(&m.id, v.clone());
        }
    }
    Ok(out)
}

/// Whether a memory in the trash is seen from `scope`, by the keys of its project and space.
fn trash_in_scope(db: &Connection, scope: &Scope, m: &Memory) -> Result<bool> {
    if matches!(scope, Scope::All) {
        return Ok(true);
    }
    let project_id: i64 = if m.project_key.is_empty() {
        0
    } else {
        match db.query_row("SELECT id FROM project WHERE key = ?1", [&m.project_key], |f| f.get(0)).optional()? {
            Some(id) => id,
            // A project this computer doesn't know: only from a general folder.
            None => return Ok(false),
        }
    };
    let space_id: Option<i64> = if m.space.is_empty() {
        None
    } else {
        match db.query_row("SELECT id FROM space WHERE key = ?1", [&m.space], |f| f.get(0)).optional()? {
            Some(id) => Some(id),
            None => return Ok(false),
        }
    };
    scope.includes(db, project_id, if project_id == 0 { space_id } else { None })
}

/// What changed between the two ends of `w`, seen from `scope`. Each list is cut at `limit`
/// (newest first); `counts` has the totals.
pub fn between(db: &Connection, scope: &Scope, w: &Window, limit: usize) -> Result<Diff> {
    let until = w.until.as_deref();
    let wide = matches!(scope, Scope::All);
    // A promoted trade memory whose history was a client's text (`trades::history_local_only`) is
    // seen without its history from a project, as `history` does.
    let local_only = |id: &str| -> Result<bool> { Ok(!wide && crate::trades::history_local_only(db, id)?) };

    // Live candidates: came in before the end, and came in or changed (here or through sync) after the
    // start.
    let sql = format!(
        "SELECT {} FROM memory m WHERE {} AND m.created_at < COALESCE(?2, '~')
           AND (m.created_at >= ?1 OR m.updated_at >= ?1 OR m.id IN (SELECT memory_id FROM memory_version WHERE changed_at >= ?1))",
        memory::COLUMNS,
        scope.sql()
    );
    let live: Vec<Memory> = db.prepare(&sql)?.query_map(params![w.since, until], memory::from_row)?.collect::<rusqlite::Result<_>>()?;
    let mut timelines: Vec<Timeline> = Vec::with_capacity(live.len());
    for m in live {
        let versions = if local_only(&m.id)? { Vec::new() } else { own_versions(memory::history(db, &m.id)?) };
        timelines.push(Timeline { m, versions, forgotten_at: None });
    }

    // The trash: forgotten after the start (whatever it did before, it left in the range or later).
    let trash: Vec<(Memory, Vec<Version>, String)> = {
        let mut q = db.prepare("SELECT memory, versions, deleted_at FROM forgotten WHERE deleted_at >= ?1 AND id NOT IN (SELECT id FROM memory)")?;
        let rows: Vec<(String, String, String)> = q.query_map([&w.since], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .filter_map(|(m, v, at)| {
                let (m, _, _) = crate::sync::from_trash_json(&m)?;
                Some((m, serde_json::from_str::<Vec<Version>>(&v).unwrap_or_default(), at))
            })
            .collect()
    };
    let absorbed = absorbed_into(db, &trash)?;
    let in_trash: std::collections::HashSet<String> = trash.iter().map(|(m, _, _)| m.id.clone()).collect();
    for (m, versions, at) in trash {
        if trash_in_scope(db, scope, &m)? && m.created_at.as_str() < until.unwrap_or("~") {
            let versions = if local_only(&m.id)? { Vec::new() } else { own_versions(versions) };
            timelines.push(Timeline { m, versions, forgotten_at: Some(at) });
        }
    }

    let mut added = Vec::new();
    let mut changed = Vec::new();
    let mut removed = Vec::new();
    for t in &timelines {
        let came_in = w.contains(&t.m.created_at);
        let left = t.forgotten_at.as_deref().filter(|at| w.contains(at));
        if let Some(at) = left {
            let into = absorbed.get(&t.m.id).map(|(into, _)| into.clone());
            removed.push(Removed {
                id: t.m.id.clone(),
                kind: Some(t.m.kind_str().to_string()),
                title: Some(t.m.title.clone()),
                project: t.m.project.clone(),
                removed_at: at.to_string(),
                how: if into.is_some() { "absorbed" } else { "forgotten" },
                into,
                in_trash: true,
                added_in_range: came_in,
            });
            continue;
        }
        if came_in {
            let s = t.at(until);
            added.push(Added {
                id: t.m.id.clone(),
                kind: s.kind.to_string(),
                title: s.title.to_string(),
                project: t.m.project.clone(),
                created_at: t.m.created_at.clone(),
                forgotten_at: t.forgotten_at.clone(),
            });
            continue;
        }
        let inside: Vec<&Version> = t.versions.iter().filter(|v| w.contains(&v.changed_at)).collect();
        let Some(last) = inside.last() else { continue };
        let (a, b) = (t.at(Some(&w.since)), t.at(until));
        // Changed and changed back, or a copy of the same text that arrived by sync: nothing to show.
        if a == b {
            continue;
        }
        let (diff, lines_removed, lines_added) = line_diff(a.content, b.content, DIFF_LINES);
        let minus = |x: &[String], y: &[String]| x.iter().filter(|e| !y.contains(e)).cloned().collect::<Vec<_>>();
        changed.push(Changed {
            id: t.m.id.clone(),
            kind: b.kind.to_string(),
            project: t.m.project.clone(),
            title_before: a.title.to_string(),
            title_after: b.title.to_string(),
            kind_before: (a.kind != b.kind).then(|| a.kind.to_string()),
            tags_added: minus(b.tags, a.tags),
            tags_removed: minus(a.tags, b.tags),
            paths_added: minus(b.paths, a.paths),
            paths_removed: minus(a.paths, b.paths),
            content_diff: diff,
            lines_removed,
            lines_added,
            changes: inside.len(),
            last_changed_at: last.changed_at.clone(),
            reasons: inside.iter().filter_map(|v| v.reason.clone()).filter(|r| !r.trim().is_empty()).collect(),
        });
    }

    // Absorbed and already deleted from the trash: the memory that stays still says what it was.
    // Forgotten and deleted from the trash: only the id and the day are left, and with no project
    // they are shown only from a general folder.
    let mut q = db.prepare(
        "SELECT id, deleted_at FROM tombstone WHERE deleted_at >= ?1 AND deleted_at < COALESCE(?2, '~')
           AND id NOT IN (SELECT id FROM memory) AND id NOT IN (SELECT id FROM forgotten)",
    )?;
    let gone: Vec<(String, String)> = q.query_map(params![w.since, until], |f| Ok((f.get(0)?, f.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (id, at) in gone {
        if in_trash.contains(&id) {
            continue;
        }
        match absorbed.get(&id) {
            Some((into, v)) => {
                // Seen from here if the memory it went into is.
                let project = timelines.iter().find(|t| &t.m.id == into).map(|t| t.m.project.clone());
                let project = match project {
                    Some(p) => p,
                    None if scope.sees(db, into)? => memory::get(db, into)?.project,
                    None if wide => String::new(),
                    None => continue,
                };
                removed.push(Removed {
                    id,
                    kind: Some(v.kind.clone()),
                    title: Some(v.title.clone()),
                    project,
                    removed_at: at,
                    how: "absorbed",
                    into: Some(into.clone()),
                    in_trash: false,
                    added_in_range: false,
                });
            }
            None if wide => removed.push(Removed {
                id,
                kind: None,
                title: None,
                project: String::new(),
                removed_at: at,
                how: "forgotten",
                into: None,
                in_trash: false,
                added_in_range: false,
            }),
            None => {}
        }
    }

    added.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
    changed.sort_by(|a, b| b.last_changed_at.cmp(&a.last_changed_at).then_with(|| b.id.cmp(&a.id)));
    removed.sort_by(|a, b| b.removed_at.cmp(&a.removed_at).then_with(|| b.id.cmp(&a.id)));
    let counts = Counts { added: added.len(), changed: changed.len(), removed: removed.len() };
    added.truncate(limit);
    changed.truncate(limit);
    removed.truncate(limit);
    Ok(Diff { since: w.since.clone(), until: w.until.clone(), counts, added, changed, removed })
}

/// A short line diff of `a` → `b`: the changed lines (`- old`, `+ new`, in order, at most `max`)
/// and how many lines were removed and added in total. The common start and end are skipped; the
/// middle goes through a longest common subsequence when it is small, and is otherwise all removed
/// and added.
pub fn line_diff(a: &str, b: &str, max: usize) -> (Vec<String>, usize, usize) {
    let (ops, removed, added) = line_ops(a, b);
    let cut = |l: &str| {
        let l = l.trim_end();
        if l.chars().count() <= LINE_CHARS { l.to_string() } else { format!("{}…", l.chars().take(LINE_CHARS).collect::<String>()) }
    };
    let lines = ops.into_iter().filter(|(_, l)| !l.trim().is_empty()).take(max).map(|(c, l)| format!("{c} {}", cut(l))).collect();
    (lines, removed, added)
}

/// [`line_diff`] whole, with every line as long as it is: for whoever decides on the change.
pub fn whole_diff(a: &str, b: &str) -> String {
    line_ops(a, b).0.into_iter().map(|(c, l)| format!("{c} {l}")).collect::<Vec<_>>().join("\n")
}

/// The changed lines (`-`, `+`) and how many of each.
fn line_ops<'a>(a: &'a str, b: &'a str) -> (Vec<(char, &'a str)>, usize, usize) {
    let (x, y): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    let start = x.iter().zip(&y).take_while(|(p, q)| p == q).count();
    let end = x[start..].iter().rev().zip(y[start..].iter().rev()).take_while(|(p, q)| p == q).count();
    let (x, y) = (&x[start..x.len() - end], &y[start..y.len() - end]);
    let mut ops: Vec<(char, &str)> = Vec::new();
    if x.len() * y.len() <= 250_000 {
        // lcs[i][j]: the longest common subsequence of x[i..] and y[j..].
        let mut lcs = vec![vec![0u32; y.len() + 1]; x.len() + 1];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                lcs[i][j] = if x[i] == y[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if i < x.len() && j < y.len() && x[i] == y[j] {
                i += 1;
                j += 1;
            } else if j == y.len() || (i < x.len() && lcs[i + 1][j] >= lcs[i][j + 1]) {
                ops.push(('-', x[i]));
                i += 1;
            } else {
                ops.push(('+', y[j]));
                j += 1;
            }
        }
    } else {
        ops.extend(x.iter().map(|l| ('-', *l)));
        ops.extend(y.iter().map(|l| ('+', *l)));
    }
    let removed = ops.iter().filter(|(c, _)| *c == '-').count();
    let added = ops.len() - removed;
    (ops, removed, added)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_diff_keeps_order_and_counts() {
        let (d, r, a) = line_diff("a\nb\nc\nd", "a\nB\nc\nd\ne", 8);
        assert_eq!(d, vec!["- b", "+ B", "+ e"]);
        assert_eq!((r, a), (1, 2));
        let (d, r, a) = line_diff("same", "same", 8);
        assert!(d.is_empty());
        assert_eq!((r, a), (0, 0));
        let (d, _, a) = line_diff("", &(0..20).map(|i| i.to_string()).collect::<Vec<_>>().join("\n"), 3);
        assert_eq!(d.len(), 3);
        assert_eq!(a, 20);
    }

    #[test]
    fn long_lines_are_cut() {
        let long = "x".repeat(400);
        let (d, _, _) = line_diff("", &long, 8);
        assert_eq!(d[0].chars().count(), 2 + LINE_CHARS + 1);
    }
}
