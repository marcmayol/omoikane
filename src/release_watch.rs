//! The repository's newest release against what the memory says (1.20). The session that publishes a
//! version can end without updating the memory that says which version the project is on, and the next
//! session then works believing the old one: on 2026-12-04 the memory said 1.18.0 with 1.19.0 already out.
//!
//! At session start, in a git repository with version tags (`v1.19.0` or `1.19.0`), the newest one is
//! compared with the version that the project's version and status memories give in their **title**
//! (by convention it goes there: "Omoikane va por la 1.18.0", "estado al 4-dic (1.19.0 publicada)").
//! Only the title: the content keeps the history of every release, and an old version there is history,
//! not a mistake. Only local tags (`git tag`, whatever the last fetch brought): no network.
//!
//! Which memories: the project's own with the `status` tag (only the latest one, the one the session
//! starts from) or the `version` tag, and the global ones with the `version` tag whose title names the
//! project (its folder or its repository: the version of a tool is often kept as a global memory).

use crate::memory::{self, Memory, Scope};
use anyhow::Result;
use rusqlite::Connection;
use std::path::Path;

/// The tag of the memories that say which version something is on.
pub const VERSION_TAG: &str = "version";

const GIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// A memory whose title gives an older version than the newest tag.
#[derive(Debug)]
pub struct Behind {
    pub memory: Memory,
    /// The version the title gives (the highest, if it gives several).
    pub says: Vec<u64>,
}

/// `X.Y.Z` from a tag: `v1.19.0` or `1.19.0`. Pre-releases (`1.20.0-rc1`) and anything else, no: a
/// release candidate is not "the version the project is on".
pub fn tag_version(tag: &str) -> Option<Vec<u64>> {
    let t = tag.trim();
    let t = t.strip_prefix('v').unwrap_or(t);
    let parts: Vec<&str> = t.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|p| !p.is_empty() && p.len() <= 6 && p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    Some(parts.iter().map(|p| p.parse().unwrap_or(0)).collect())
}

/// The newest version among the tags.
pub fn newest(tags: &str) -> Option<Vec<u64>> {
    tags.lines().filter_map(tag_version).max()
}

/// The version text: `1.19.0`.
pub fn text(v: &[u64]) -> String {
    v.iter().map(u64::to_string).collect::<Vec<_>>().join(".")
}

/// The highest version a title gives, if it gives one with the same major as the release: a title that
/// names a dependency ("rusqlite 0.41.0") or another numbering is not the project's version.
pub fn title_version(title: &str, release: &[u64]) -> Option<Vec<u64>> {
    crate::review::versions(&title.to_lowercase())
        .into_values()
        .flatten()
        .filter(|v| v.first() == release.first())
        .max()
}

/// The local version tags of the repository in `dir`; `None` if it is not one, git is not there or takes too long.
fn git_tags(dir: &Path) -> Option<String> {
    let mut c = std::process::Command::new("git");
    c.args(crate::drift::READ_ONLY_GIT)
        .arg("-C")
        .arg(dir)
        .args(["tag", "--list"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = crate::drift::with_timeout(c, GIT_TIMEOUT)?;
    Some(String::from_utf8_lossy(&out).into_owned())
}

/// The names a title may use for the project: its folder and the last part of its repository key
/// (`git:github.com/marcmayol/omoikane` → `omoikane`), lowercase and without accents.
fn names(db: &Connection, project: &str, id: i64) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(n) = Path::new(project).file_name().and_then(|n| n.to_str()) {
        v.push(n.to_string());
    }
    if let Ok(key) = db.query_row("SELECT key FROM project WHERE id = ?1", [id], |r| r.get::<_, String>(0))
        && let Some(n) = key.trim_end_matches(".git").rsplit(['/', ':']).next()
    {
        v.push(n.to_string());
    }
    let mut v: Vec<String> = v.into_iter().map(|n| crate::search::strip_accents(&n.to_lowercase())).filter(|n| n.len() >= 3).collect();
    v.sort();
    v.dedup();
    v
}

/// The memories whose title gives a version older than the repository's newest tag, with that tag.
/// Empty outside a git repository, without version tags, or with everything up to date.
pub fn behind(db: &Connection, scope: &Scope, project: &str) -> Result<Option<(Vec<u64>, Vec<Behind>)>> {
    let Some(id) = scope.project() else { return Ok(None) };
    if crate::project::is_general(project) {
        return Ok(None);
    }
    let Some(release) = git_tags(Path::new(project)).as_deref().and_then(newest) else { return Ok(None) };
    let names = names(db, project, id);
    let names_it = |m: &Memory| {
        let t = crate::search::strip_accents(&m.title.to_lowercase());
        names.iter().any(|n| t.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_').any(|w| w == n))
    };
    let mut candidates: Vec<Memory> = Vec::new();
    // The latest status of the project: the one the session starts from.
    if let Some(m) = memory::with_tag(db, scope, memory::STATUS)?.into_iter().find(|m| m.project_id == id) {
        candidates.push(m);
    }
    for m in memory::with_tag(db, scope, VERSION_TAG)? {
        if (m.project_id == id || (m.global() && names_it(&m))) && !candidates.iter().any(|c| c.id == m.id) {
            candidates.push(m);
        }
    }
    let late: Vec<Behind> = candidates
        .into_iter()
        .filter_map(|m| {
            let says = title_version(&m.title, &release)?;
            (says < release).then_some(Behind { memory: m, says })
        })
        .collect();
    Ok(if late.is_empty() { None } else { Some((release, late)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags() {
        assert_eq!(tag_version("v1.19.0"), Some(vec![1, 19, 0]));
        assert_eq!(tag_version("0.2.10"), Some(vec![0, 2, 10]));
        assert_eq!(tag_version("v1.20.0-rc1"), None);
        assert_eq!(tag_version("release-2024"), None);
        assert_eq!(tag_version("v1.2"), None);
        // By number, not by text: 1.10.0 is newer than 1.9.0.
        assert_eq!(newest("v1.9.0\nv1.10.0\nv1.2.3\nnightly\n"), Some(vec![1, 10, 0]));
        assert_eq!(newest("nightly\n"), None);
    }

    #[test]
    fn title() {
        let r = [1, 19, 0];
        assert_eq!(title_version("Omoikane (`omoi`) va por la 1.18.0 (Release del 3-dic-2026)", &r), Some(vec![1, 18, 0]));
        assert_eq!(title_version("Omoikane: estado al 4-dic-2026 (1.19.0 publicada; grafo 3D)", &r), Some(vec![1, 19, 0]));
        // A dependency with another major is not the project's version.
        assert_eq!(title_version("Subir rusqlite a 0.41.0", &r), None);
        assert_eq!(title_version("Estado de la tienda", &r), None);
        // Several: the highest ("de la 1.17.0 a la 1.18.0").
        assert_eq!(title_version("Pasar de la 1.17.0 a la v1.18.0", &r), Some(vec![1, 18, 0]));
    }

    /// 1.21 (C10): `git tag --list` runs with the same read-only configuration as the drift query; with a
    /// repository whose config names a signature program it lists the tags and runs nothing.
    #[test]
    fn tags_run_no_program_from_the_repository_config() {
        let t = crate::common::TempDir::new("release-watch-gpg");
        let (repo, marker) = crate::drift::tests::repo_that_runs_a_program(&t);
        let ok = std::process::Command::new("git").arg("-C").arg(&repo).args(["tag", "v1.2.3"]).status().unwrap();
        assert!(ok.success());
        assert_eq!(git_tags(&repo).as_deref().map(str::trim), Some("v1.2.3"));
        assert!(!marker.exists());
    }
}
