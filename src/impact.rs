//! What a change would leave behind (1.23): before forgetting a memory or changing its tags, the
//! `[[links]]` that would lead nowhere, the memories that would hold again or come off hold, and the
//! skills that would be left without a memory. The agent sees it in the answer of `forget` and `update`
//! (`consequences`) and can fix it in the same go; nothing is prevented.
//!
//! It is computed from the memories and the verdicts, not from the `review` table (which may be behind and
//! groups the links by memory), with the same rule for a link as `links::recompute`. Only what the
//! session sees comes out ([`memory::in_scope`]), and what it doesn't see is not even counted.

use crate::links::{as_id, link_name, links_in, resolve_name};
use crate::memory::{self, Scope};
use crate::verdicts::{self, CONTRADICTS, SUPERSEDED};
use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};

/// How many of each list are shown; the rest are counted in `more`.
pub const SHOWN: usize = 10;

/// A memory, as named in the answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Ref {
    pub id: String,
    pub title: String,
}

/// A link that would lead nowhere: the memory that has it and the name as written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LinkRef {
    pub id: String,
    pub title: String,
    pub link: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Impact {
    pub broken_links: Vec<LinkRef>,
    /// Superseded only by the one that goes: they would hold again.
    pub back_in_force: Vec<Ref>,
    /// On hold only for contradicting the one that goes.
    pub off_hold: Vec<Ref>,
    /// `SKILL.md` files of the session's repository that would be left orphan.
    pub skills: Vec<String>,
}

impl Impact {
    /// The `consequences` of an answer: only the lists with something, at most [`SHOWN`] of each, and how
    /// many are left in `more`. `None` if there are none.
    pub fn to_json(&self) -> Option<serde_json::Value> {
        let mut r = serde_json::Map::new();
        let mut more = serde_json::Map::new();
        let mut add = |name: &str, list: Vec<serde_json::Value>| {
            if list.len() > SHOWN {
                more.insert(name.into(), (list.len() - SHOWN).into());
            }
            if !list.is_empty() {
                r.insert(name.into(), list.into_iter().take(SHOWN).collect());
            }
        };
        add("broken_links", self.broken_links.iter().map(|x| serde_json::json!(x)).collect());
        add("back_in_force", self.back_in_force.iter().map(|x| serde_json::json!(x)).collect());
        add("off_hold", self.off_hold.iter().map(|x| serde_json::json!(x)).collect());
        add("skills", self.skills.iter().map(|x| serde_json::json!(x)).collect());
        if !more.is_empty() {
            r.insert("more".into(), more.into());
        }
        (!r.is_empty()).then(|| r.into())
    }
}

/// What forgetting `id` (a full id) would leave behind, seen from the session's folder (`project`).
pub fn of_forgetting(db: &Connection, project: &str, id: &str) -> Result<Impact> {
    let scope = Scope::from_project(db, project)?;
    let mut r = Impact { broken_links: broken_links(db, &scope, &BTreeSet::from([id.to_string()]), None)?, ..Default::default() };
    // A verdict holds while both memories live: without `id`, those it gave stop holding.
    let pairs = verdicts::pairs(db)?;
    let only_by_it = |relation: &str| -> BTreeSet<&str> {
        let judged = |mine: bool| pairs.values().filter(move |v| v.relation == relation && mine == (judge_of(v) == id)).map(judged_of).collect::<HashSet<&str>>();
        let others = judged(false);
        judged(true).into_iter().filter(|x| !others.contains(x)).collect()
    };
    for (relation, list) in [(SUPERSEDED, &mut r.back_in_force), (CONTRADICTS, &mut r.off_hold)] {
        for x in only_by_it(relation) {
            if memory::in_scope(db, &scope, x).is_ok() {
                list.push(Ref { id: x.to_string(), title: memory::get(db, x)?.title });
            }
        }
    }
    // Without a repository there are no skills to look at.
    if let Ok(skills) = crate::skill::list(db, project) {
        r.skills = skills.into_iter().filter(|s| s.state != crate::skill::State::Orphan && s.memory_id.trim().eq_ignore_ascii_case(id)).map(|s| s.path).collect();
    }
    Ok(r)
}

/// The one left superseded or on hold by a verdict, and the one that leaves it so.
fn judged_of(v: &verdicts::Verdict) -> &str {
    if v.relation == CONTRADICTS { &v.other_id } else { &v.memory_id }
}

fn judge_of(v: &verdicts::Verdict) -> &str {
    if v.relation == CONTRADICTS { &v.memory_id } else { &v.other_id }
}

/// The links that changing `id` (a full id) would leave leading nowhere: with `tags` instead of its own, and
/// with the memories in `absorbed` in the trash and their tags moved to it, as `memory::absorb` does. `text` is
/// its content afterwards: a link it no longer has doesn't count, nor those of the absorbed ones.
pub fn of_updating(db: &Connection, project: &str, id: &str, tags: Option<&[String]>, absorbed: &[String], text: &str) -> Result<Vec<LinkRef>> {
    if tags.is_none() && absorbed.is_empty() {
        return Ok(Vec::new());
    }
    let mut after = match tags {
        Some(t) => t.to_vec(),
        None => memory::get(db, id)?.tags,
    };
    let mut gone = BTreeSet::new();
    for other in absorbed {
        let m = memory::get(db, other)?;
        after.extend(m.tags);
        gone.insert(m.id);
    }
    let mut r = broken_links(db, &Scope::from_project(db, project)?, &gone, Some((id, &memory::norm_tags(&after))))?;
    let own = links_in(text);
    r.retain(|l| l.id != id || own.contains(&l.link));
    Ok(r)
}

fn broken_links(db: &Connection, scope: &Scope, gone: &BTreeSet<String>, retagged: Option<(&str, &[String])>) -> Result<Vec<LinkRef>> {
    // The names that may stop leading somewhere: the tags of the ones that change and the start of the ids
    // that go.
    let mut lost: HashSet<String> = HashSet::new();
    for id in gone.iter().map(String::as_str).chain(retagged.map(|(id, _)| id)) {
        lost.extend(memory::get(db, id)?.tags.iter().map(|t| link_name(t)));
    }
    let candidates: Vec<(String, String, String, Vec<String>)> = {
        let mut q = db.prepare("SELECT id, title, content, tags FROM memory WHERE instr(content, '[[') > 0 ORDER BY id")?;
        q.query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?, serde_json::from_str(&f.get::<_, String>(3)?).unwrap_or_default())))?.collect::<rusqlite::Result<_>>()?
    };
    let mut links: Vec<(LinkRef, Vec<String>)> = Vec::new();
    for (id, title, content, tags) in candidates {
        if gone.contains(&id) {
            continue;
        }
        let mut seen = HashSet::new();
        for link in links_in(&content) {
            let may_break = lost.contains(&link_name(&link)) || as_id(&link).is_some_and(|s| gone.iter().any(|g| g.starts_with(&s)));
            if may_break && seen.insert(link.clone()) {
                links.push((LinkRef { id: id.clone(), title: title.clone(), link }, tags.clone()));
            }
        }
    }
    if links.is_empty() {
        return Ok(Vec::new());
    }
    // Which memories carry each of those names as a tag, now and afterwards.
    let names: HashSet<String> = links.iter().map(|(l, _)| link_name(&l.link)).collect();
    let mut now: HashMap<String, Vec<String>> = HashMap::new();
    let mut after: HashMap<String, Vec<String>> = HashMap::new();
    let mut q = db.prepare("SELECT id, tags FROM memory")?;
    for row in q.query_map([], |f| Ok((f.get::<_, String>(0)?, f.get::<_, String>(1)?)))? {
        let (id, tags) = row?;
        let old: Vec<String> = serde_json::from_str(&tags).unwrap_or_default();
        let new = match retagged {
            Some((r, tags)) if r == id => tags,
            _ => &old,
        };
        let carry = |map: &mut HashMap<String, Vec<String>>, tags: &[String]| {
            for n in tags.iter().map(|t| link_name(t)).filter(|n| names.contains(n)).collect::<BTreeSet<_>>() {
                map.entry(n).or_default().push(id.clone());
            }
        };
        carry(&mut now, &old);
        if !gone.contains(&id) {
            carry(&mut after, new);
        }
    }
    let first_by_id = |link: &str, from: &str, without: &BTreeSet<String>| -> Result<Option<String>> {
        let Some(s) = as_id(link) else { return Ok(None) };
        let mut q = db.prepare_cached("SELECT id FROM memory WHERE id GLOB ?1 ORDER BY updated_at DESC, id DESC")?;
        let ids: Vec<String> = q.query_map([format!("{s}*")], |f| f.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(ids.into_iter().find(|i| i != from && !without.contains(i)))
    };
    let broken = |l: &LinkRef, own: &[String], tagged: &HashMap<String, Vec<String>>, without: &BTreeSet<String>| -> Result<bool> {
        let name = link_name(&l.link);
        let targets = resolve_name(&l.id, tagged.get(&name).cloned().unwrap_or_default(), || first_by_id(&l.link, &l.id, without))?;
        Ok(targets.is_empty() && !own.iter().any(|t| link_name(t) == name))
    };
    let mut r = Vec::new();
    for (l, own) in links {
        let own_after = match retagged {
            Some((id, tags)) if id == l.id => tags,
            _ => &own,
        };
        // In the order that leaves the expensive half for the ones that do break.
        if broken(&l, own_after, &after, gone)? && !broken(&l, &own, &now, &BTreeSet::new())? && memory::in_scope(db, scope, &l.id).is_ok() {
            r.push(l);
        }
    }
    Ok(r)
}
