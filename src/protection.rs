//! Verified memories, protected from agents (1.23): with `omoi verify --protect on`, an agent can't rewrite,
//! forget, supersede, put on hold, move or hide a memory a person verified. A new text, or forgetting it, is
//! kept as a proposal the person accepts or rejects (`proposals`); anything else is refused, whole, and says
//! so. Off by default: turning it on changes what `update` answers to an agent.
//!
//! Who is asking ([`Actor`]) comes from the way in, never from what the caller says: the MCP server,
//! `omoi tool` and `/tools/` are the agent's; the page's `/api/tool/` is the person's, and so are the CLI and
//! the TUI outside an agent's shell (`verified::agent_shell`). Like that check, it is a brake on the normal ways
//! in, not a barrier: an agent with a shell can edit the database.
//!
//! The person may verify a memory while the agent is changing it, so what decides is the check made inside the
//! transaction that writes (the functions here that take a `&Connection` in use by `memory`); looking earlier only
//! chooses the answer. What it refuses is a [`Denied`], so the caller undoes everything and can tell it from any
//! other error.
//!
//! What sync brings is not checked: it was decided on another machine. So a verdict given on a machine without
//! this turned on can still supersede a verified memory here.

use crate::memory::{Memory, Scope, TOPIC_TAG};
use crate::{tr, trades};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeSet;

/// Who is asking for a change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Actor {
    #[default]
    Person,
    Agent,
}

impl Actor {
    /// Whoever runs this process: an agent if it is its shell.
    pub fn of_shell() -> Actor {
        if crate::verified::agent_shell().is_some() { Actor::Agent } else { Actor::Person }
    }
}

/// Whether it is on, in `meta`: of this database, it doesn't travel.
const META: &str = "proteger_verificadas";

pub fn is_on(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT v FROM meta WHERE k = ?1", [META], |f| f.get::<_, String>(0)).optional()?.is_some_and(|v| v == "1"))
}

pub fn set(db: &Connection, on: bool) -> Result<()> {
    db.execute("INSERT OR REPLACE INTO meta(k, v) VALUES (?1, ?2)", params![META, if on { "1" } else { "0" }])?;
    Ok(())
}

/// Whether what this actor does has to be checked.
pub fn applies(db: &Connection, actor: Actor) -> Result<bool> {
    Ok(actor == Actor::Agent && is_on(db)?)
}

/// A change refused for touching a verified memory. Its text names no memory: `ids` are the ones in the way,
/// and [`explain`] names those the session sees.
#[derive(Debug)]
pub struct Denied {
    why: String,
    ids: Vec<String>,
}

impl std::fmt::Display for Denied {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

impl std::error::Error for Denied {}

pub(crate) fn deny(why: String, ids: Vec<String>) -> anyhow::Error {
    anyhow::Error::new(Denied { why, ids })
}

pub fn is_denied(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Denied>().is_some()
}

/// The error as told to a session that looks from `viewer`: with the verified memories in the way that it
/// sees. One it doesn't see is not mentioned, nor how many there are.
pub fn explain(db: &Connection, viewer: &Scope, e: anyhow::Error) -> anyhow::Error {
    let Some(d) = e.downcast_ref::<Denied>() else { return e };
    let seen: Vec<String> = d
        .ids
        .iter()
        .filter(|id| crate::memory::in_scope(db, viewer, id).is_ok())
        .filter_map(|id| crate::memory::get(db, id).ok())
        .filter_map(|m| {
            let v = m.verified?;
            let id: String = m.id.chars().take(12).collect();
            Some(tr!("{id} «{}», verified by {}", "{id} «{}», verificada por {}", m.title.chars().take(80).collect::<String>(), v.by))
        })
        .take(3)
        .collect();
    if seen.is_empty() { e } else { anyhow::anyhow!("{} ({})", d.why, seen.join("; ")) }
}

/// A person verified it and the seal still holds here.
fn is_verified(db: &Connection, id: &str) -> Result<bool> {
    Ok(crate::memory::read(db, id)?.verified.is_some())
}

/// Before superseding or putting on hold `id`.
pub(crate) fn check_judged(db: &Connection, actor: Actor, id: &str) -> Result<()> {
    if applies(db, actor)? && is_verified(db, id)? {
        return Err(deny(
            tr!(
                "a person verified that memory and it is protected: an agent can't mark it as superseded or contradicted, or decide against it. Nothing was saved. Repeat it without that, and tell the user they don't agree",
                "una persona verificó esa memoria y está protegida: un agente no puede darla por sustituida ni contradecirla, ni decidir contra ella. No se ha guardado nada. Repítelo sin eso y dile al usuario que no cuadran"
            ),
            vec![id.to_string()],
        ));
    }
    Ok(())
}

/// Before forgetting it for good, absorbing it, or absorbing others into it.
pub(crate) fn check_gone(db: &Connection, actor: Actor, m: &Memory) -> Result<()> {
    if m.verified.is_some() && applies(db, actor)? {
        return Err(deny(
            tr!(
                "a person verified that memory and it is protected: an agent can't merge it or delete it. Nothing was changed. `forget` leaves it as a proposal for the user",
                "una persona verificó esa memoria y está protegida: un agente no puede juntarla con otra ni borrarla. No se ha cambiado nada. `forget` lo deja como propuesta para el usuario"
            ),
            vec![m.id.clone()],
        ));
    }
    Ok(())
}

/// Before changing when it holds.
pub(crate) fn check_validity(db: &Connection, actor: Actor, id: &str) -> Result<()> {
    if applies(db, actor)? && is_verified(db, id)? {
        return Err(deny(
            tr!(
                "a person verified that memory and it is protected: an agent can't change when it holds. Nothing was changed. Tell the user",
                "una persona verificó esa memoria y está protegida: un agente no puede cambiar cuándo vale. No se ha cambiado nada. Díselo al usuario"
            ),
            vec![id.to_string()],
        ));
    }
    Ok(())
}

/// An agent's change that brings a new text and something else.
pub fn deny_mixed(id: &str) -> anyhow::Error {
    deny(
        tr!(
            "a person verified that memory and it is protected: a new text is left as a proposal for the user, and it has to come on its own. Nothing was changed. Repeat it with only the text (title, content, kind, replace or append) and a `reason`; send the rest in another `update`",
            "una persona verificó esa memoria y está protegida: un texto nuevo queda como propuesta para el usuario y tiene que venir solo. No se ha cambiado nada. Repítelo solo con el texto (title, content, kind, replace o append) y un `reason`; manda lo demás en otro `update`"
        ),
        vec![id.to_string()],
    )
}

/// The key tags, all of them: `memory::key_of` only gives the first.
fn keys(tags: &[String]) -> BTreeSet<&str> {
    tags.iter().filter(|t| t.starts_with(TOPIC_TAG)).map(String::as_str).collect()
}

/// The state of a decision, by its tags.
fn state(m: &Memory) -> BTreeSet<&str> {
    use crate::memory::{BLOCKING, OPEN, RESOLVED};
    if m.kind != crate::memory::Kind::Decision {
        return BTreeSet::new();
    }
    m.tags.iter().map(String::as_str).filter(|t| [OPEN, BLOCKING, RESOLVED].contains(t)).collect()
}

/// Its trades and who it is for, as they count.
pub(crate) fn audience(m: &Memory) -> (BTreeSet<String>, Option<String>) {
    let t: BTreeSet<String> = trades::of_memory(m).into_iter().collect();
    let who = if t.is_empty() { None } else { trades::for_whom_of(&m.tags) };
    (t, who)
}

/// A change to a memory, before writing it: `before` as it is and `after` as it would be. `text`: the title, the
/// content or the kind change; `moved`: it goes to another project or space.
pub(crate) fn check_change(db: &Connection, actor: Actor, before: &Memory, after: &Memory, text: bool, moved: bool) -> Result<()> {
    if before.verified.is_none() || !applies(db, actor)? {
        return Ok(());
    }
    let why = if text {
        tr!(
            "a person verified that memory and it is protected: an agent can't change its text directly. Nothing was changed. Propose it with `update`, sending only the text and a `reason`",
            "una persona verificó esa memoria y está protegida: un agente no puede cambiar su texto directamente. No se ha cambiado nada. Propónlo con `update`, mandando solo el texto y un `reason`"
        )
    } else if moved || audience(before) != audience(after) {
        tr!(
            "a person verified that memory and it is protected: an agent can't move it or change its trade or who it is for. Nothing was changed. Tell the user",
            "una persona verificó esa memoria y está protegida: un agente no puede moverla ni cambiar su oficio o para quién es. No se ha cambiado nada. Díselo al usuario"
        )
    } else if keys(&before.tags) != keys(&after.tags) {
        tr!(
            "a person verified that memory and it is protected: an agent can't change its key. Nothing was changed. Tell the user",
            "una persona verificó esa memoria y está protegida: un agente no puede cambiar su clave. No se ha cambiado nada. Díselo al usuario"
        )
    } else if state(before) != state(after) {
        tr!(
            "a person verified that decision and it is protected: an agent can't open or resolve it. Nothing was changed. Tell the user",
            "una persona verificó esa decisión y está protegida: un agente no puede abrirla ni resolverla. No se ha cambiado nada. Díselo al usuario"
        )
    } else {
        return Ok(());
    };
    Err(deny(why, vec![before.id.clone()]))
}

/// The verified memory that carries one of the keys of `id` in its same place (project, space and trades, the
/// scope of a key in `memory::save_by_key`), if there is another.
pub(crate) fn key_clash(db: &Connection, id: &str) -> Result<Option<String>> {
    let (project, space, tags): (i64, Option<i64>, String) =
        db.query_row("SELECT project_id, space_id, tags FROM memory WHERE id = ?1", [id], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)))?;
    let tags: Vec<String> = serde_json::from_str(&tags).unwrap_or_default();
    let place = crate::memory::trade_scope(&tags);
    for key in keys(&tags) {
        let mut q = db.prepare_cached(
            "SELECT id, tags FROM memory WHERE project_id = ?1 AND space_id IS ?2 AND id <> ?3 AND instr(extra, '\"verified\"') > 0
               AND EXISTS (SELECT 1 FROM json_each(memory.tags) WHERE value = ?4)",
        )?;
        let others: Vec<(String, String)> = q.query_map(params![project, space, id, key], |f| Ok((f.get(0)?, f.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        for (other, tags) in others {
            let tags: Vec<String> = serde_json::from_str(&tags).unwrap_or_default();
            if crate::memory::trade_scope(&tags) == place && is_verified(db, &other)? {
                return Ok(Some(other));
            }
        }
    }
    Ok(None)
}

/// After writing `id`, before confirming it: it can't be left with the key of a verified one.
pub(crate) fn check_written(db: &Connection, actor: Actor, id: &str) -> Result<()> {
    if !applies(db, actor)? {
        return Ok(());
    }
    match key_clash(db, id)? {
        Some(other) => Err(deny(same_key(), vec![other])),
        None => Ok(()),
    }
}

/// The verified memories seen from `scope`: all of them, whatever their rank.
fn seen_from(db: &Connection, scope: &Scope) -> Result<BTreeSet<String>> {
    let mut q = db.prepare(&format!("SELECT m.id FROM memory m WHERE instr(m.extra, '\"verified\"') > 0 AND {}", scope.sql()))?;
    let ids: Vec<String> = q.query_map([], |f| f.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut r = BTreeSet::new();
    for id in ids {
        if is_verified(db, &id)? {
            r.insert(id);
        }
    }
    Ok(r)
}

fn seen_from_project(db: &Connection, project: i64) -> Result<BTreeSet<String>> {
    seen_from(db, &Scope::Project { id: project, space: crate::project::space_of(db, project)? })
}

/// Runs `f`, which changes where some projects are or what they see, inside the caller's transaction: for each
/// `(before, after)` (the same project, or the one it is merged into) no verified memory may stop being seen.
/// With `own`, a project that has verified ones isn't touched at all. If it is refused, or fails, nothing is left written.
pub fn keeping_verified<T>(db: &Connection, actor: Actor, projects: &[(i64, i64)], own: bool, f: impl FnOnce() -> Result<T>) -> Result<T> {
    if !applies(db, actor)? {
        return f();
    }
    crate::project::in_a_transaction(db, || kept(db, projects, own, f))
}

fn kept<T>(db: &Connection, projects: &[(i64, i64)], own: bool, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let refuse = |ids: BTreeSet<String>| {
        deny(
            tr!(
                "a person verified memories of that project, or that it sees, and they are protected: an agent can't move them or hide them. Nothing was changed. The user can do it in their terminal",
                "una persona verificó memorias de ese proyecto, o que se ven desde él, y están protegidas: un agente no puede moverlas ni ocultarlas. No se ha cambiado nada. El usuario puede hacerlo en su terminal"
            ),
            ids.into_iter().collect(),
        )
    };
    let mut before = Vec::new();
    for (p, _) in projects {
        let seen = seen_from_project(db, *p)?;
        if own {
            let mine: BTreeSet<String> = seen.iter().filter(|id| crate::memory::read(db, id).is_ok_and(|m| m.project_id == *p)).cloned().collect();
            if !mine.is_empty() {
                return Err(refuse(mine));
            }
        }
        before.push(seen);
    }
    let r = f()?;
    for ((_, after), before) in projects.iter().zip(before) {
        let now = seen_from_project(db, *after)?;
        let lost: BTreeSet<String> = before.difference(&now).cloned().collect();
        if !lost.is_empty() {
            return Err(refuse(lost));
        }
    }
    Ok(r)
}

/// [`refuse_if_any`] for what is written from now on through `db`, checked by the database itself in each
/// transaction: an import writes in many, over a long while, and the person may verify a memory, or turn this
/// on, meanwhile. The triggers are temporary: they go with the connection and no other one has them.
pub fn guard(db: &Connection, actor: Actor) -> Result<()> {
    if actor == Actor::Person {
        return Ok(());
    }
    // In one transaction: the seal noted as not valid has to be the one that was checked.
    crate::project::in_a_transaction(db, || set_guard(db))
}

fn set_guard(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TEMP TABLE IF NOT EXISTS seal_not_valid(id TEXT PRIMARY KEY, extra TEXT, foreign_mark TEXT)")?;
    let sealed: Vec<String> = db.prepare("SELECT id FROM memory WHERE instr(extra, '\"verified\"') > 0")?.query_map([], |f| f.get(0))?.collect::<rusqlite::Result<_>>()?;
    // With the seal it had: once the person verifies that memory, it is another one and counts.
    for id in sealed {
        if !is_verified(db, &id)? {
            db.execute(
                "INSERT OR REPLACE INTO temp.seal_not_valid SELECT id, extra, COALESCE((SELECT v FROM main.meta WHERE k = ?2 || memory.id), '') FROM main.memory WHERE id = ?1",
                [id.as_str(), crate::verified::FOREIGN_SEAL_PREFIX],
            )?;
        }
    }
    let why = tr!(
        "there are memories verified by a person and they are protected: this can't go on from an agent's shell. The user can do it in their terminal",
        "hay memorias verificadas por una persona y están protegidas: esto no puede seguir desde la shell de un agente. El usuario puede hacerlo en su terminal"
    )
    .replace('\'', "''");
    for table in ["memory", "verdict", "project"] {
        for op in ["INSERT", "UPDATE", "DELETE"] {
            db.execute_batch(&format!(
                "CREATE TEMP TRIGGER IF NOT EXISTS guard_{table}_{op} BEFORE {op} ON main.{table}
                 WHEN (SELECT v FROM main.meta WHERE k = '{META}') = '1'
                   AND EXISTS (SELECT 1 FROM main.memory WHERE instr(extra, '\"verified\"') > 0 
                     AND NOT EXISTS (SELECT 1 FROM temp.seal_not_valid s WHERE s.id = main.memory.id AND s.extra = main.memory.extra
                       AND s.foreign_mark = COALESCE((SELECT v FROM main.meta WHERE k = '{}' || main.memory.id), '')))
                 BEGIN SELECT RAISE(ABORT, '{why}'); END",
                crate::verified::FOREIGN_SEAL_PREFIX
            ))?;
        }
    }
    Ok(())
}

/// Before writing: what the agent wants to supersede or contradict, all of it. An error on the first one can't
/// hide that another is protected. An id that can't be found gives its error when judging it.
pub(crate) fn check_targets(db: &Connection, actor: Actor, targets: &[&Option<Vec<String>>]) -> Result<()> {
    if !applies(db, actor)? {
        return Ok(());
    }
    for id in targets.iter().copied().flatten().flatten() {
        if let Ok(id) = crate::memory::resolve_id(db, id) {
            check_judged(db, actor, &id)?;
        }
    }
    Ok(())
}

/// Before `remember` with the key of `id`, which would replace it.
pub(crate) fn check_key(db: &Connection, actor: Actor, id: &str) -> Result<()> {
    if applies(db, actor)? && is_verified(db, id)? {
        return Err(deny(same_key(), vec![id.to_string()]));
    }
    Ok(())
}

fn same_key() -> String {
    tr!(
        "a memory with that key, in the same place, was verified by a person and is protected: nothing was saved. Propose the change to that memory with `update`, or tell the user",
        "una persona verificó una memoria con esa misma clave, en el mismo sitio, y está protegida: no se ha guardado nada. Propón el cambio de esa memoria con `update`, o díselo al usuario"
    )
}

/// Whether there is any verified memory: importing and the TUI, in an agent's shell, don't look at which.
pub fn refuse_if_any(db: &Connection, actor: Actor) -> Result<()> {
    if applies(db, actor)? && !seen_from(db, &Scope::All)?.is_empty() {
        return Err(deny(
            tr!(
                "there are memories verified by a person and they are protected: this can't be done from an agent's shell. The user can do it in their terminal",
                "hay memorias verificadas por una persona y están protegidas: esto no se puede hacer desde la shell de un agente. El usuario puede hacerlo en su terminal"
            ),
            Vec::new(),
        ));
    }
    Ok(())
}
