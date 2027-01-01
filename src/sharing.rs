//! What an export is about to hand over that someone should look at before sharing it (1.24): what looks
//! like a secret and text nobody sees. The export goes on and its file doesn't change: it is also how a
//! backup is made.
//!
//! It looks at what the export writes, field by field and whatever its name, not at a list of fields: a new
//! field is covered without touching this. Review looks at fewer places (not at tags, paths or the trash),
//! so what a person dismissed there is only left out here for the places Review does look at.

use crate::hidden::{self, Count};
use crate::memory::Memory;
use crate::review::{HIDDEN_TEXT, HISTORY_SECRET, SECRET};
use crate::{secrets, tr};
use anyhow::Result;
use rusqlite::Connection;
use rayon::prelude::*;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};

/// How many memories the message names; the rest are counted.
const SHOWN: usize = 10;

/// Fields of a memory Review doesn't look at. Any other one is either read by name there or a key this
/// version doesn't know, which Review reads too.
const NOT_IN_REVIEW: [&str; 19] = [
    "id", "project", "project_key", "project_path", "space", "space_key", "kind", "paths", "tags", "author", "machine", "source", "provenance", "verified",
    "valid", "created_at", "updated_at", "hlc", "content_hlc",
];

/// How a field is named in a warning: by its own name only if this version knows it. One that came from
/// another version, or written by hand, could be a secret itself.
fn place_of(field: &str) -> &str {
    if NOT_IN_REVIEW.contains(&field) || matches!(field, "versions" | "data" | "evidence" | "review_reason") { field } else { OTHER }
}

const OTHER: &str = "other";

/// Something to look at in an exported memory. It never carries the secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Warning {
    pub id: String,
    /// Redacted and without hidden characters. Empty if what was found is in a verdict about it and
    /// not in the memory.
    pub title: String,
    /// `secret` or `hidden_text`.
    pub kind: &'static str,
    /// The fields that hold it: `title`, `content`, `versions`, `data`, `tags`…
    pub places: Vec<String>,
    /// What it looks like: `password`, `12 (tag)`.
    pub detail: String,
}

#[derive(Default)]
struct Found {
    title: String,
    secret_places: Vec<String>,
    secrets: Vec<&'static str>,
    hidden_places: Vec<String>,
    hidden: Count,
}

impl Found {
    fn is_empty(&self) -> bool {
        self.secrets.is_empty() && self.hidden_places.is_empty()
    }

    fn add_secrets(&mut self, place: &str, kinds: Vec<&'static str>) {
        if !kinds.is_empty() {
            push_new(&mut self.secret_places, place);
            self.secrets.extend(kinds);
        }
    }

    fn add_hidden(&mut self, place: &str, n: Count) {
        if n.suspicious() {
            push_new(&mut self.hidden_places, place);
            self.hidden.add(n);
        }
    }

    /// Every text of `v`, its keys included.
    fn add_hidden_in(&mut self, place: &str, v: &Value) {
        match v {
            Value::String(s) => self.add_hidden(place, hidden::count(s)),
            Value::Array(a) => a.iter().for_each(|x| self.add_hidden_in(place, x)),
            Value::Object(o) => o.iter().for_each(|(k, x)| {
                self.add_hidden(place, hidden::count(k));
                self.add_hidden_in(place, x);
            }),
            _ => {}
        }
    }
}

fn push_new(v: &mut Vec<String>, place: &str) {
    if !v.iter().any(|p| p == place) {
        v.push(place.to_string());
    }
}

/// What looks like a secret in `key` and in the keys inside `v`: Review only reads the values.
fn secrets_in_keys(key: &str, v: &Value) -> Vec<&'static str> {
    let mut r = secrets::kinds(&secrets::findings(key));
    match v {
        Value::Array(a) => a.iter().for_each(|x| r.extend(secrets_in_keys("", x))),
        Value::Object(o) => o.iter().for_each(|(k, x)| r.extend(secrets_in_keys(k, x))),
        _ => {}
    }
    r
}

/// A title to be shown. Redacted before and after cleaning it: a hidden character can be what sets a secret
/// apart from the text before it, or what splits it.
fn shown_title(t: &str) -> String {
    secrets::redact(&hidden::clean(&secrets::redact(t).0)).0
}

fn text<'a>(o: &'a Map<String, Value>, k: &str) -> &'a str {
    o.get(k).and_then(Value::as_str).unwrap_or_default()
}

enum Waiting {
    /// A line of the JSONL.
    Line(Value),
    Memory(String, Value),
}

/// A batch is looked at when it gets to this many, or to these bytes.
const BATCH: usize = 512;
const BATCH_BYTES: usize = 8 << 20;

/// Collects while an export writes. It only keeps what it finds: the copy of a big database is written one
/// line at a time.
pub struct Checker {
    /// (memory, warning) a person said is fine in Review, while the memory hasn't changed.
    dismissed: HashSet<(String, String)>,
    /// Read and not looked at yet: looking is what costs, so it is done across the cores, in batches.
    waiting: Vec<Waiting>,
    waiting_bytes: usize,
    found: BTreeMap<String, Found>,
}

impl Checker {
    pub fn new(db: &Connection) -> Result<Checker> {
        Ok(Checker { dismissed: crate::verdicts::oks(db, true)?.into_keys().collect(), waiting: Vec::new(), waiting_bytes: 0, found: BTreeMap::new() })
    }

    /// A line of `omoi export`.
    pub(crate) fn line(&mut self, v: Value, bytes: usize) {
        self.wait(Waiting::Line(v), bytes);
    }

    fn wait(&mut self, w: Waiting, bytes: usize) {
        self.waiting_bytes += bytes;
        self.waiting.push(w);
        if self.waiting.len() >= BATCH || self.waiting_bytes >= BATCH_BYTES {
            self.look();
        }
    }

    fn look(&mut self) {
        let batch = std::mem::take(&mut self.waiting);
        self.waiting_bytes = 0;
        let this = &*self;
        let found: Vec<(String, Found)> = batch
            .par_iter()
            .flat_map_iter(|w| match w {
                Waiting::Line(v) => this.in_line(v),
                Waiting::Memory(id, v) => v.as_object().map(|o| vec![(id.clone(), this.in_memory(id, o, true))]).unwrap_or_default(),
            })
            .filter(|(_, f)| !f.is_empty())
            .collect();
        for (id, f) in found {
            self.keep(id, f);
        }
    }

    fn in_line(&self, v: &Value) -> Vec<(String, Found)> {
        let Some(o) = v.as_object() else { return Vec::new() };
        match text(o, "type") {
            "memory" => vec![(text(o, "id").to_string(), self.in_memory(text(o, "id"), o, true))],
            // From the trash: Review doesn't look at it, so nothing of it was dismissed.
            "forgotten" => {
                let id = text(o, "id");
                let mut f = o.get("memory").and_then(Value::as_object).map(|m| self.in_memory(id, m, false)).unwrap_or_default();
                o.iter().filter(|(k, _)| *k != "memory").for_each(|(k, v)| add_field(&mut f, k, v, false));
                if f.title.is_empty() {
                    f.title = shown_title(o.get("memory").and_then(|m| m.get("title")).and_then(Value::as_str).unwrap_or_default());
                }
                vec![(id.to_string(), f)]
            }
            kind => {
                let place = if kind == "verdict" { kind } else { OTHER };
                let mut f = Found::default();
                for (k, v) in o {
                    f.add_secrets(place, crate::memory::secrets_in_json(k, v));
                    f.add_secrets(place, secrets_in_keys(k, v));
                    f.add_hidden(place, hidden::count(k));
                    f.add_hidden_in(place, v);
                }
                vec![(text(o, if kind == "verdict" { "memory_id" } else { "id" }).to_string(), f)]
            }
        }
    }

    /// A memory of the OKF bundle, which carries all of it but its history and its project's folder.
    pub(crate) fn okf(&mut self, m: &Memory, data: Option<&Value>) -> Result<()> {
        let mut v = serde_json::to_value(m)?;
        if let Some(o) = v.as_object_mut() {
            o.insert("project".into(), json!(crate::project::name_of(&m.project, &m.project_key)));
            if let Some(d) = data {
                o.insert(crate::memory::DATA.into(), d.clone());
            }
        }
        self.wait(Waiting::Memory(m.id.clone(), v), m.title.len() + m.content.len());
        Ok(())
    }

    /// A note of the Obsidian vault, with its tags as they are written there.
    pub(crate) fn obsidian(&mut self, m: &Memory, project: &str, tags: &[String]) {
        let v = json!({ "title": m.title, "content": m.content, "tags": tags, "paths": m.paths, "author": m.author, "space": m.space, "project": project });
        self.wait(Waiting::Memory(m.id.clone(), v), m.title.len() + m.content.len());
    }

    fn in_memory(&self, id: &str, o: &Map<String, Value>, live: bool) -> Found {
        let (title, content) = (text(o, "title"), text(o, "content"));
        let fine = |k: &str| live && self.dismissed.contains(&(id.to_string(), k.to_string()));
        let (secret_fine, hidden_fine) = (fine(SECRET), fine(HIDDEN_TEXT));
        let history_fine = fine(HISTORY_SECRET);
        let mut f = Found::default();
        if !secret_fine {
            f.add_secrets("title", secrets::kinds(&secrets::findings(title)));
            f.add_secrets("content", secrets::kinds(&secrets::content_findings(title, content)));
        }
        let (in_title, in_content) = (hidden::count(title), hidden::count(content));
        let mut both = in_title;
        both.add(in_content);
        // Together, as Review counts them.
        if !hidden_fine && both.suspicious() {
            f.hidden.add(both);
            [("title", in_title), ("content", in_content)].iter().filter(|(_, n)| n.total() > 0).for_each(|(p, _)| push_new(&mut f.hidden_places, p));
        }
        o.iter().filter(|(k, _)| *k != "title" && *k != "content").for_each(|(k, v)| add_field(&mut f, k, v, history_fine));
        if !f.is_empty() {
            f.title = shown_title(title);
        }
        f
    }

    fn keep(&mut self, id: String, f: Found) {
        let Some(had) = self.found.get_mut(&id) else {
            self.found.insert(id, f);
            return;
        };
        f.secret_places.iter().for_each(|p| push_new(&mut had.secret_places, p));
        f.hidden_places.iter().for_each(|p| push_new(&mut had.hidden_places, p));
        had.secrets.extend(f.secrets);
        had.hidden.add(f.hidden);
        if had.title.is_empty() {
            had.title = f.title;
        }
    }

    pub fn finish(mut self) -> Vec<Warning> {
        self.look();
        let mut r = Vec::new();
        for (id, f) in self.found {
            if !f.secrets.is_empty() {
                r.push(Warning { id: id.clone(), title: f.title.clone(), kind: SECRET, places: f.secret_places, detail: secrets::summary(&f.secrets) });
            }
            if !f.hidden_places.is_empty() {
                r.push(Warning { id, title: f.title, kind: HIDDEN_TEXT, places: f.hidden_places, detail: f.hidden.summary() });
            }
        }
        r
    }
}

/// A field that is neither the title nor the content. `history_fine`: what Review reads of it (the values,
/// not the keys) was said to be fine.
fn add_field(f: &mut Found, k: &str, v: &Value, history_fine: bool) {
    let place = place_of(k);
    f.add_hidden(place, hidden::count(k));
    f.add_hidden_in(place, v);
    f.add_secrets(place, secrets_in_keys(k, v));
    if k != "versions" {
        if !history_fine || NOT_IN_REVIEW.contains(&k) {
            f.add_secrets(place, crate::memory::secrets_in_json(k, v));
        }
        return;
    }
    for version in v.as_array().into_iter().flatten().filter_map(Value::as_object) {
        for (field, x) in version {
            if history_fine && matches!(field.as_str(), "title" | "content" | "reason") {
                continue;
            }
            f.add_secrets(place, if field == "content" { secrets::kinds(&secrets::content_findings(text(version, "title"), text(version, "content"))) } else { crate::memory::secrets_in_json(field, x) });
        }
    }
}

fn place_name(p: &str) -> String {
    match p {
        "title" => tr!("title", "título"),
        "content" => tr!("text", "texto"),
        "versions" => tr!("history", "historial"),
        "data" => tr!("data", "datos"),
        "evidence" => tr!("evidence", "evidencia"),
        "review_reason" => tr!("review reason", "motivo de revisión"),
        "tags" => tr!("tags", "etiquetas"),
        "paths" => tr!("paths", "rutas"),
        "verdict" => tr!("verdict", "veredicto"),
        OTHER => tr!("other data", "otros datos"),
        other => other.to_string(),
    }
}

/// What to say when the export ends; `None` if there is nothing to look at.
pub fn message(ws: &[Warning]) -> Option<String> {
    if ws.is_empty() {
        return None;
    }
    let n = ws.iter().map(|w| &w.id).collect::<HashSet<_>>().len();
    let mut s = if n == 1 {
        tr!("omoikane: 1 exported memory holds something to look at before sharing this copy:", "omoikane: 1 memoria exportada lleva algo que conviene mirar antes de compartir esta copia:")
    } else {
        tr!("omoikane: {n} exported memories hold something to look at before sharing this copy:", "omoikane: {n} memorias exportadas llevan algo que conviene mirar antes de compartir esta copia:")
    };
    let mut shown: Vec<&str> = Vec::new();
    for w in ws {
        if !shown.contains(&w.id.as_str()) {
            if shown.len() == SHOWN {
                break;
            }
            shown.push(&w.id);
        }
        let what = if w.kind == SECRET { tr!("looks like a secret", "parece un secreto") } else { tr!("characters nobody sees", "caracteres que nadie ve") };
        let places = w.places.iter().map(|p| place_name(p)).collect::<Vec<_>>().join(", ");
        let title = if w.title.is_empty() { String::new() } else { format!("{}: ", w.title) };
        s += &format!("\n  {}  {title}{what}: {} [{places}]", w.id, w.detail);
    }
    if n > shown.len() {
        s += &tr!("\n  and {} more", "\n  y {} más", n - shown.len());
    }
    s += &tr!(
        "\nThe copy is complete and nothing was removed from it. Most of it can be fixed in the Review page of `omoi serve`; then export again.",
        "\nLa copia está completa: no se ha quitado nada. La mayoría se arregla en la página Revisar de `omoi serve`; después, exporta otra vez."
    );
    Some(s)
}
