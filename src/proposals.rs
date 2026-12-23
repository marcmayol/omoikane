//! What an agent proposes on a protected memory (`protection`): a new text, or forgetting it. It waits until
//! the person accepts or rejects it, in the web view or with `omoi proposals`.
//!
//! They live in `meta('propuesta:<memory id>')`, a JSON of this database: they don't travel (they are decided
//! where they were proposed), and an earlier version ignores them. Each one keeps the whole final text, so that
//! accepting it is a plain `update`, and what it was made on: the fingerprint of the text (`base`) and where the
//! memory was (`place`). If either changes, it is out of date and can only be rejected: a text written for one
//! client is never accepted in another.

use crate::memory::{Changes, Extras, Memory, Scope};
use crate::{tr, verified};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

const PREFIX: &str = "propuesta:";
/// The last number given in this database: never deleted, so that no number is used twice.
const LAST: &str = "propuesta_ultima";
/// How many may wait on one memory from one space, how many rejections are remembered and how long one can be.
pub const MAX_WAITING: usize = 20;
pub const MAX_REJECTED: usize = 20;
pub const MAX_BYTES: usize = 64 * 1024;

/// What the agent is told when there are some waiting.
pub const HINT: &str = "Changes to memories the user verified, proposed by agents and waiting for the user to accept or reject them (Review in `omoi serve`, or `omoi proposals`). Remind them at a natural moment; you can't accept them.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Text,
    Forget,
}

/// The session it was proposed from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub project_key: String,
    /// The key of its space (empty: none).
    pub space: String,
    /// From a folder that sees everything (the home folder): only seen again from there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub general: bool,
}

impl Origin {
    pub fn of(db: &Connection, scope: &Scope) -> Result<Origin> {
        let project_key = match scope.project() {
            Some(p) => crate::project::key_of(db, p)?,
            None => String::new(),
        };
        Ok(Origin { project_key, space: crate::project::space_key(db, scope.space())?, general: matches!(scope, Scope::All) })
    }
}

/// Where a memory is, and who sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub project_key: String,
    pub space: String,
    pub trades: Vec<String>,
    #[serde(rename = "for")]
    pub for_whom: Option<String>,
}

impl Place {
    fn of(m: &Memory) -> Place {
        let (trades, for_whom) = crate::protection::audience(m);
        Place { project_key: m.project_key.clone(), space: m.space.clone(), trades: trades.into_iter().collect(), for_whom }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub n: i64,
    pub op: Op,
    /// The whole text it would be left with (empty in [`Op::Forget`]).
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub reason: String,
    pub base: String,
    pub place: Place,
    pub origin: Origin,
    #[serde(default)]
    pub source: String,
    /// On a trade memory: it was proposed with `allow_leaks`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leaks_allowed: bool,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rejected {
    print: String,
    origin: Origin,
    #[serde(default)]
    pub reason: String,
    pub at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    waiting: Vec<Proposal>,
    #[serde(default)]
    rejected: Vec<Rejected>,
}

/// What [`add`] did.
#[derive(Clone, Debug, PartialEq)]
pub enum Added {
    /// It waits with this number (the one it had, if it was already proposed).
    Waiting(i64),
    /// The person already rejected this same one.
    Rejected(Rejected),
}

/// What an agent proposes: the final text as it would be stored, or forgetting it.
pub enum Wanted {
    Text { title: String, content: String, kind: String, leaks_allowed: bool },
    Forget,
}

fn base_of(m: &Memory) -> String {
    verified::fingerprint(m.kind_str(), &m.title, &m.content)
}

/// What makes two proposals the same.
fn print_of(p: &Proposal) -> Result<String> {
    let place = serde_json::to_string(&p.place)?;
    let origin = serde_json::to_string(&p.origin)?;
    let text = verified::fingerprint(&p.kind, &p.title, &p.content);
    Ok(verified::fingerprint(&format!("{:?}\0{}\0{text}", p.op, p.base), &place, &origin))
}

fn read(db: &Connection, id: &str) -> Result<Stored> {
    let v: Option<String> = db.query_row("SELECT v FROM meta WHERE k = ?1", [format!("{PREFIX}{id}")], |f| f.get(0)).optional()?;
    Ok(v.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
}

fn write(db: &Connection, id: &str, s: &Stored) -> Result<()> {
    if s.waiting.is_empty() && s.rejected.is_empty() {
        return forget_all(db, id);
    }
    db.execute("INSERT OR REPLACE INTO meta(k, v) VALUES (?1, ?2)", params![format!("{PREFIX}{id}"), serde_json::to_string(s)?])?;
    Ok(())
}

/// Drops everything proposed on a memory: it was forgotten, or redacted (a proposal may carry the secret).
pub(crate) fn forget_all(db: &Connection, id: &str) -> Result<()> {
    db.execute("DELETE FROM meta WHERE k = ?1", [format!("{PREFIX}{id}")])?;
    Ok(())
}

/// Records what the agent wants, inside the caller's immediate transaction. `m` is the memory as read there.
pub(crate) fn add_in(db: &Connection, viewer: &Scope, m: &Memory, wanted: Wanted, reason: &str, source: &str) -> Result<Added> {
    let (op, title, content, kind, leaks_allowed) = match wanted {
        Wanted::Text { title, content, kind, leaks_allowed } => (Op::Text, title, content, kind, leaks_allowed),
        Wanted::Forget => (Op::Forget, String::new(), String::new(), String::new(), false),
    };
    let at: String = db.query_row(&format!("SELECT {}", crate::memory::NOW), [], |f| f.get(0))?;
    let mut p = Proposal {
        n: 0,
        op,
        title,
        content,
        kind,
        reason: crate::memory::redacted_reason(reason.trim()),
        base: base_of(m),
        place: Place::of(m),
        origin: Origin::of(db, viewer)?,
        source: source.to_string(),
        leaks_allowed,
        at,
    };
    let mut s = read(db, &m.id)?;
    let print = print_of(&p)?;
    for w in &s.waiting {
        if print_of(w)? == print {
            return Ok(Added::Waiting(w.n));
        }
    }
    if let Some(r) = s.rejected.iter().find(|r| r.print == print) {
        return Ok(Added::Rejected(r.clone()));
    }
    // Of its own space: how many another client's sessions left isn't told, nor does it stop this one.
    ensure!(
        s.waiting.iter().filter(|w| w.origin.space == p.origin.space && w.origin.general == p.origin.general).count() < MAX_WAITING,
        tr!(
            "that memory already has {MAX_WAITING} proposals waiting: ask the user to look at them (`omoi proposals`, or Review in the web view) before adding more",
            "esa memoria ya tiene {MAX_WAITING} propuestas esperando: pide al usuario que las mire (`omoi proposals`, o Revisar en la vista web) antes de añadir más"
        )
    );
    let last: i64 = db.query_row("SELECT v FROM meta WHERE k = ?1", [LAST], |f| f.get::<_, String>(0)).optional()?.and_then(|v| v.parse().ok()).unwrap_or(0);
    p.n = last + 1;
    ensure!(
        serde_json::to_string(&p)?.len() <= MAX_BYTES,
        tr!("the proposal is over {MAX_BYTES} bytes: propose a shorter text", "la propuesta pasa de {MAX_BYTES} bytes: propón un texto más corto")
    );
    db.execute("INSERT OR REPLACE INTO meta(k, v) VALUES (?1, ?2)", params![LAST, p.n.to_string()])?;
    let n = p.n;
    s.waiting.push(p);
    write(db, &m.id, &s)?;
    Ok(Added::Waiting(n))
}

/// [`add_in`] in its own transaction. `read`: the memory as it was read to prepare it, which can't have changed.
pub fn add(db: &mut Connection, viewer: &Scope, read: &Memory, wanted: Wanted, reason: &str, source: &str) -> Result<Added> {
    let tx = crate::memory::write_tx(db)?;
    let m = crate::memory::get(&tx, &read.id)?;
    // What the person answers to a proposal is told to whoever repeats it: only about memories it sees.
    crate::memory::in_scope(&tx, viewer, &m.id)?;
    ensure!(
        base_of(&m) == base_of(read) && Place::of(&m) == Place::of(read) && m.verified.is_some(),
        tr!("that memory has just changed: read it again and propose it on what it says now", "esa memoria acaba de cambiar: léela otra vez y propónlo sobre lo que dice ahora")
    );
    let r = add_in(&tx, viewer, &m, wanted, reason, source)?;
    tx.commit()?;
    Ok(r)
}

/// The title, content and kind `m` would be left with, as they would be stored; `None` if they are the ones it has.
pub fn new_text(m: &Memory, c: &Changes) -> Result<Option<(String, String, String)>> {
    let (title, content) = crate::memory::text_after(m, c)?;
    let mut hidden = Vec::new();
    // What it already said stays as it is, like in `memory::update`.
    let title = if title == m.title { title } else { crate::memory::strip_secrets(&title, &mut hidden) };
    let uncovered = crate::secrets::title_uncovers(&m.title, &title, &content);
    let content = if content == m.content && !uncovered { content } else { crate::memory::strip_content_secrets(&title, &content, &mut hidden) };
    let kind = c.kind.map(|k| k.as_str()).unwrap_or(m.kind_str()).to_string();
    Ok(((&title, &content, kind.as_str()) != (&m.title, &m.content, m.kind_str())).then_some((title, content, kind)))
}

/// Whether a change brings anything besides the text. A field that says what there already is doesn't count.
pub fn changes_more(db: &Connection, m: &Memory, c: &Changes, x: &Extras) -> Result<bool> {
    let moves = match (c.space_id, &c.project) {
        (Some(s), _) => m.project_id != 0 || crate::project::space_key(db, Some(s))? != m.space,
        (None, Some(p)) if p.is_empty() => !m.global(),
        (None, Some(p)) => crate::project::resolve(db, p)?.is_none_or(|(id, _)| id != m.project_id),
        (None, None) => false,
    };
    let same_data = match &x.data {
        Some(d) => d.as_ref().filter(|d| !d.is_null()) == crate::memory::data_of(db, &[m.id.as_str()])?.get(&m.id),
        None => true,
    };
    Ok(moves
        || !same_data
        || !x.evidence.is_empty()
        || c.pinned.is_some_and(|p| p != m.pinned)
        || c.paths.as_ref().is_some_and(|p| crate::memory::norm_paths(p) != m.paths)
        || c.tags.as_ref().is_some_and(|t| crate::memory::norm_tags(t) != m.tags)
        || x.review_reason.as_ref().is_some_and(|r| Some(r) != m.review_reason.as_ref())
        || crate::validity::changed(m.valid.as_ref(), x.valid_from.as_deref(), x.valid_until.as_deref())? != m.valid)
}

/// What the agent is told when what it asked for is left for the person (`proposals`), or was already rejected.
pub fn answer(m: &Memory, op: &str, added: &Added) -> serde_json::Value {
    match added {
        Added::Waiting(n) => serde_json::json!({
            "proposed": true,
            "proposal": n,
            "op": op,
            "id": m.id,
            "title": m.title,
            "hint": "NOT done yet: a person verified this memory and it is protected, so this waits for the user to accept or reject it (Review in `omoi serve`, or `omoi proposals`). Tell them. Until then the memory says what it said: don't save another one with `remember` to get round it.",
        }),
        Added::Rejected(r) => serde_json::json!({
            "proposed": false,
            "rejected": { "at": r.at, "reason": r.reason },
            "op": op,
            "id": m.id,
            "title": m.title,
            "hint": "NOT done: the user already rejected this same proposal. Don't repeat it, and don't save it with `remember` to get round it.",
        }),
    }
}

/// Whether a proposal (or a rejection) on `memory` shows from `viewer`: the memory has to be seen from there, and
/// it was proposed from the same space. What one client's session wrote about a memory everybody sees isn't for
/// another's. From a folder that sees everything, all of them.
fn visible(db: &Connection, viewer: &Scope, viewer_space: &str, memory: &str, origin: &Origin) -> bool {
    matches!(viewer, Scope::All) || (!origin.general && origin.space == viewer_space && crate::memory::in_scope(db, viewer, memory).is_ok())
}

/// A proposal as shown: with its memory, and whether it can still be accepted.
#[derive(Clone, Debug, Serialize)]
pub struct Shown {
    pub id: String,
    pub memory_title: String,
    #[serde(flatten)]
    pub proposal: Proposal,
    /// The memory changed, or was moved, since: it can only be rejected.
    pub stale: bool,
    /// The text there is now against the proposed one (empty when forgetting).
    pub diff: String,
}

/// The ones waiting that show from `viewer`, oldest first (all, or those of one memory).
pub fn waiting(db: &Connection, viewer: &Scope, only: Option<&str>) -> Result<Vec<Shown>> {
    let mut q = db.prepare("SELECT substr(k, ?1) FROM meta WHERE k >= ?2 AND k < ?2 || '~' ORDER BY k")?;
    let ids: Vec<String> = q.query_map(params![PREFIX.len() as i64 + 1, PREFIX], |f| f.get(0))?.collect::<rusqlite::Result<_>>()?;
    let space = crate::project::space_key(db, viewer.space())?;
    let mut r = Vec::new();
    for id in ids.into_iter().filter(|id| only.is_none_or(|o| o == id)) {
        // An earlier version forgot it and left them behind.
        let Ok(m) = crate::memory::get(db, &id) else { continue };
        for p in read(db, &id)?.waiting {
            if visible(db, viewer, &space, &id, &p.origin) {
                r.push(shown(&m, p));
            }
        }
    }
    r.sort_by_key(|s| s.proposal.n);
    Ok(r)
}

fn is_stale(m: &Memory, p: &Proposal) -> bool {
    p.base != base_of(m) || p.place != Place::of(m)
}

fn shown(m: &Memory, p: Proposal) -> Shown {
    let diff = match p.op {
        Op::Text => crate::diff::whole_diff(&format!("{} [{}]\n\n{}", m.title, m.kind_str(), m.content), &format!("{} [{}]\n\n{}", p.title, p.kind, p.content)),
        Op::Forget => String::new(),
    };
    Shown { id: m.id.clone(), memory_title: m.title.clone(), stale: is_stale(m, &p), diff, proposal: p }
}

/// How many wait, seen from `viewer`.
pub fn count(db: &Connection, viewer: &Scope) -> Result<usize> {
    let any: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM meta WHERE k >= ?1 AND k < ?1 || '~')", [PREFIX], |f| f.get(0))?;
    if any { Ok(waiting(db, viewer, None)?.len()) } else { Ok(0) }
}

/// Removes those left behind by memories that are gone (an earlier version forgot them).
pub fn prune(db: &Connection) -> Result<usize> {
    Ok(db.execute("DELETE FROM meta WHERE k >= ?1 AND k < ?1 || '~' AND substr(k, ?2) NOT IN (SELECT id FROM memory)", params![PREFIX, PREFIX.len() as i64 + 1])?)
}

pub(crate) fn gone() -> anyhow::Error {
    anyhow::anyhow!(tr!("that proposal isn't there any more", "esa propuesta ya no existe"))
}

/// The proposal `n` of `m`, if it shows from `viewer`: one that doesn't answers like one that isn't there.
pub(crate) fn one(db: &Connection, viewer: &Scope, m: &Memory, n: i64) -> Result<Proposal> {
    let space = crate::project::space_key(db, viewer.space())?;
    read(db, &m.id)?.waiting.into_iter().find(|p| p.n == n && visible(db, viewer, &space, &m.id, &p.origin)).ok_or_else(gone)
}

/// [`one`], if it can still be accepted.
pub(crate) fn acceptable(db: &Connection, viewer: &Scope, m: &Memory, n: i64) -> Result<Proposal> {
    let p = one(db, viewer, m, n)?;
    ensure!(
        !is_stale(m, &p),
        tr!(
            "the memory changed, or was moved, after that proposal: it can't be accepted any more. Reject it, or change the memory yourself",
            "la memoria cambió, o se movió, después de esa propuesta: ya no se puede aceptar. Recházala, o cambia tú la memoria"
        )
    );
    Ok(p)
}

/// Takes `n` off the waiting ones (it was accepted).
pub(crate) fn take(db: &Connection, id: &str, n: i64) -> Result<()> {
    let mut s = read(db, id)?;
    s.waiting.retain(|p| p.n != n);
    write(db, id, &s)
}

/// Rejects it: it remembers which one and why, so that the agent proposing the same again is told.
pub fn reject(db: &mut Connection, viewer: &Scope, id: &str, n: i64, reason: &str) -> Result<()> {
    let tx = crate::memory::write_tx(db)?;
    let m = crate::memory::get(&tx, id).map_err(|_| gone())?;
    let p = one(&tx, viewer, &m, n)?;
    let at: String = tx.query_row(&format!("SELECT {}", crate::memory::NOW), [], |f| f.get(0))?;
    let mut s = read(&tx, &m.id)?;
    s.waiting.retain(|x| x.n != n);
    s.rejected.push(Rejected { print: print_of(&p)?, origin: p.origin, reason: crate::memory::redacted_reason(reason.trim()), at });
    let extra = s.rejected.len().saturating_sub(MAX_REJECTED);
    s.rejected.drain(..extra);
    write(&tx, &m.id, &s)?;
    tx.commit()?;
    Ok(())
}
