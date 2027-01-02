//! Faithful copies (0.18.0): `omoi export` writes everything needed to rebuild the database
//! (memories with their history, forget marks, verdicts and trash) and `omoi import` puts it back
//! with the same rules as sync (`sync::Applier`): the same ids, dates and stamps, the newest wins
//! and what was forgotten doesn't come back. So an import is idempotent and works both to restore a
//! database and to merge two.
//!
//! Format `omoi-export`, version 2: JSONL, one thing per line and streamed (one line in memory at a
//! time, when writing and when reading). The first line is the header and the last the end line, with
//! how many lines go in between and their SHA-256: a cut or tampered file isn't imported. The lines
//! are sync's (`sync::Line`) and grow just like them: a field this version doesn't know is kept and
//! exported again (`sync::Extra`), and a line of a type it doesn't know goes into the SHA, is counted
//! (`unknown`) and skipped, instead of stopping the import. The format version only goes up with a
//! change an old version can't read properly; adding doesn't bump it.
//! Everything goes: the memories, the forget marks, the trash (each memory with its project and its
//! space by key, like the live ones) and all the verdicts, also those of what is in the trash (after
//! it, so that on import they find their memory).
//! With `--encrypt`, each line is encrypted with sync's current key (AES-SIV) and with its id in
//! front (`k2:…`; with nothing, key 1), as in the repository, to keep the copy anywhere: the key of
//! the repository of the exported scope's space (a client's copy, with that client's key) or, without
//! a space, the general one's. With `--all` (1.9.0), each line with its own space's: acme's stuff with
//! acme's, beta's with beta's and what belongs to no space with the general one's; if some key is
//! missing, error before writing anything (before, everything went with the general one's). The format
//! doesn't change: on import, each line is opened with the first key of the computer that opens it,
//! also in earlier versions, which already did so. A computer missing any of those keys gets nothing
//! applied: the import reads the whole file before applying it and fails at the first line it can't
//! open.
//!
//! And the daily copy: once a day, when the first session starts, `VACUUM INTO` to
//! `<database folder>/backups/omoikane-YYYY-MM-DD.db`, keeping the last `OMOIKANE_BACKUPS`
//! (7; 0 = off), and along the way the trash is emptied of whatever has been there longer than
//! `OMOIKANE_TRASH_DAYS` (30; 0 = never).

use crate::embed::Model;
use crate::memory::{self, Scope, COLUMNS, NCOL, from_row};
use crate::sync::{self, Applier, Cipher, Line, SyncSummary};
use crate::tr;
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "omoi-export";
pub const VERSION: u32 = 2;

/// How many lines of each thing (for `--dry-run` and to count what was exported).
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Counts {
    pub memories: usize,
    pub tombstones: usize,
    pub verdicts: usize,
    pub forgotten: usize,
    /// `project` lines (sync's; an import doesn't apply them).
    #[serde(skip_serializing_if = "is_zero")]
    pub projects: usize,
    /// Lines of a type this version doesn't know (from a newer omoi): they are skipped.
    pub unknown: usize,
    /// When exporting without encryption: what to look at before sharing the copy.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<crate::sharing::Warning>,
    /// Memories with the verified-by-a-person stamp that come in without it (importing from an agent's
    /// shell). Doesn't count in `total`: they are memories of `memories` or `forgotten`.
    #[serde(skip_serializing_if = "is_zero")]
    pub unverified: usize,
    /// Memories with someone else's verified stamp (not signed by whoever imports) that come in without
    /// it, without `--trust-verified`. Doesn't count in `total` either.
    #[serde(skip_serializing_if = "is_zero")]
    pub untrusted_verified: usize,
    /// The end line carries this person's signature (their own copy, see `export_signature`).
    pub own: bool,
    /// Applied as this person's copy: their own, into a freshly created database, or with `--trust-file`.
    pub trusted: bool,
}

impl Counts {
    pub fn total(&self) -> usize {
        self.memories + self.tombstones + self.verdicts + self.forgotten + self.projects + self.unknown
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// What each line of a copy is encrypted with.
enum Encryption {
    /// Without `--encrypt`.
    None,
    /// Everything with the keys of one repository: the scope's space's, or the general one.
    Single(Cipher),
    /// `--all`: each line with the keys of its space's repository (`""`: the general one). The end
    /// line, which belongs to no space (and carries nothing of any), goes with the general one's or,
    /// without it, with the first space's. A verdict of a memory of which nothing is left here is left out.
    PerSpace(std::collections::BTreeMap<String, Cipher>),
}

impl Encryption {
    /// The keys for a line of the space `space` (its key; `None`: of no particular one).
    fn for_space(&self, space: Option<&str>) -> Option<&Cipher> {
        match self {
            Encryption::None => None,
            Encryption::Single(c) => Some(c),
            Encryption::PerSpace(v) => match space.and_then(|e| v.get(e)) {
                Some(c) => Some(c),
                None => v.get("").or_else(|| v.values().next()),
            },
        }
    }

    fn encrypt(&self, space: Option<&str>, text: &str) -> Result<String> {
        match self.for_space(space) {
            Some(c) => c.encrypt(text),
            None => Ok(text.to_string()),
        }
    }
}

/// The spaces (their key; `""`: none) of everything a copy of everything carries: live memories, those
/// in the trash and forget marks. Verdicts go with their memory.
fn spaces_of_everything(db: &Connection) -> Result<std::collections::BTreeSet<String>> {
    let mut v = std::collections::BTreeSet::new();
    for query in [
        "SELECT DISTINCT COALESCE((SELECT key FROM space WHERE id = COALESCE(m.space_id, (SELECT space_id FROM project WHERE id = m.project_id))), '') FROM memory m",
        "SELECT DISTINCT space_key FROM tombstone",
    ] {
        let mut q = db.prepare(query)?;
        for e in q.query_map([], |r| r.get::<_, String>(0))? {
            v.insert(e?);
        }
    }
    let mut q = db.prepare("SELECT memory FROM forgotten")?;
    for t in q.query_map([], |r| r.get::<_, String>(0))? {
        v.insert(sync::trash_space(db, &t?)?);
    }
    Ok(v)
}

/// `--all --encrypt`: the keys of each space the copy carries (and the general one's for what belongs
/// to none). Error, before writing anything, with the spaces whose repository isn't on this computer:
/// a client's stuff never goes with the personal key or with another client's.
fn keys_per_space(db: &Connection, db_path: &Path) -> Result<Encryption> {
    let mut v = std::collections::BTreeMap::new();
    let general = sync::paths(db_path);
    if general.key_file.exists() {
        v.insert(String::new(), sync::read_keys(&general)?);
    }
    let mut missing = Vec::new();
    for space in spaces_of_everything(db)? {
        if space.is_empty() {
            if !v.contains_key("") {
                missing.push(tr!("no space (the general repository)", "ninguno (el repositorio general)"));
            }
            continue;
        }
        match sync::space_repo(db_path, &space).filter(|r| r.key_file.exists()) {
            Some(r) => {
                v.insert(space, sync::read_keys(&r)?);
            }
            None => missing.push(space),
        }
    }
    ensure!(
        missing.is_empty(),
        tr!(
            "encrypting a copy of everything puts each space under the key of its own sync repository, and this computer has none for: {}. Set them up first (`omoi sync init <git url> --space <space>`, or `omoi sync init <git url>` for the general one) or export without --encrypt",
            "una copia cifrada de todo lleva cada espacio con la clave de su propio repositorio de sincronización, y este equipo no tiene la de: {}. Configúralos antes (`omoi sync init <url de git> --space <espacio>`, u `omoi sync init <url de git>` para el general) o exporta sin --encrypt",
            missing.join(", ")
        )
    );
    ensure!(
        !v.is_empty(),
        tr!(
            "encrypting needs the key of the general sync repository: set up `omoi sync init <git url>` (or `omoi sync join <code>`) first",
            "para cifrar hace falta la clave del repositorio general de la sincronización: configura antes `omoi sync init <url de git>` (o `omoi sync join <código>`)"
        )
    );
    Ok(Encryption::PerSpace(v))
}

/// The keys a copy of this scope is encrypted with: those of its space's repository (from an acme
/// project, acme's: a client's copy isn't opened with the personal key) or, from something without a
/// space, the general one's. With `--all`, each space's (`keys_per_space`).
fn keys_for(db: &Connection, db_path: &Path, scope: &Scope) -> Result<Cipher> {
    let space = crate::project::space_key(db, scope.space())?;
    if space.is_empty() {
        let r = sync::paths(db_path);
        ensure!(
            r.key_file.exists(),
            tr!(
                "encrypting needs the key of the general sync repository: set up `omoi sync init <git url>` (or `omoi sync join <code>`) first",
                "para cifrar hace falta la clave del repositorio general de la sincronización: configura antes `omoi sync init <url de git>` (o `omoi sync join <código>`)"
            )
        );
        return sync::read_keys(&r);
    }
    match sync::space_repo(db_path, &space).filter(|r| r.key_file.exists()) {
        Some(r) => sync::read_keys(&r),
        None => bail!(tr!(
            "encrypting a copy of the space {space} needs the key of its sync repository: set it up first with `omoi sync init <git url> --space {space}` (or `omoi sync join --space {space} <code>`)",
            "para cifrar una copia del espacio {space} hace falta la clave de su repositorio de sincronización: configúralo antes con `omoi sync init <url de git> --space {space}` (o `omoi sync join --space {space} <código>`)"
        )),
    }
}

/// All of this computer's keys (the general one's and each space's), to read a copy encrypted with
/// any of them.
fn all_keys(db_path: &Path) -> Result<Vec<Cipher>> {
    let v: Vec<Cipher> = sync::repos(db_path).iter().filter(|r| r.key_file.exists()).filter_map(|r| sync::read_keys(r).ok()).collect();
    ensure!(!v.is_empty(), tr!("the copy is encrypted and this computer has no sync key: set up `omoi sync` first", "la copia va cifrada y este equipo no tiene ninguna clave de sincronización: configura antes `omoi sync`"));
    Ok(v)
}

/// Writes the file. Returns how many lines go between the header and the end line.
pub fn export(db: &Connection, db_path: &Path, scope: &Scope, encrypt: bool, out: &mut impl Write) -> Result<Counts> {
    let everything = matches!(scope, Scope::All);
    let encryption = match (encrypt, everything) {
        (false, _) => Encryption::None,
        (true, true) => keys_per_space(db, db_path)?,
        (true, false) => Encryption::Single(keys_for(db, db_path, scope)?),
    };
    // The same keys sync exports: those of the `project` table (a path that came from another computer
    // carries the key it came with, not one computed here).
    let machine = crate::clock::machine_name(db)?;
    let header = Line::Header {
        format: FORMAT.into(),
        version: VERSION,
        schema: crate::db::SCHEMA_VERSION,
        exported_at: db.query_row(&format!("SELECT {}", memory::NOW), [], |r| r.get(0))?,
        machine: machine.clone(),
        encrypted: encrypt,
        person: crate::db::person_of(db),
    };
    serde_json::to_writer(&mut *out, &header)?;
    out.write_all(b"\n")?;
    let mut hash = Sha256::new();
    let mut count = Counts::default();
    // Encrypted, only who has the key reads it: nothing to look at before sharing.
    let mut checker = if encrypt { None } else { Some(crate::sharing::Checker::new(db)?) };
    // Each line, with the keys of the space `space` (see `Encryption::for_space`).
    let mut write = |l: &Line, space: Option<&str>, out: &mut dyn Write| -> Result<()> {
        let text = serde_json::to_string(l)?;
        hash.update(text.as_bytes());
        hash.update(b"\n");
        out.write_all(encryption.encrypt(space, &text)?.as_bytes())?;
        out.write_all(b"\n")?;
        if let Some(c) = &mut checker {
            c.line(serde_json::to_value(l)?, text.len());
        }
        Ok(())
    };
    // Without `--all` (a project or a space), of the trash, the forget marks and the verdicts only what
    // belongs to that scope goes: a client's copy carries nothing of another. This scope's trash
    // first: the forget marks and the verdicts depend on it.
    let mut in_trash: HashSet<String> = HashSet::new();
    let mut with_copy: HashSet<String> = HashSet::new();
    {
        let mut q = db.prepare("SELECT id, memory FROM forgotten")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let (id, text): (String, String) = (row.get(0)?, row.get(1)?);
            // One that can't be read stops the export, like its history below: leaving it out would lose it
            // without saying so.
            ensure!(sync::from_trash_json(&text).is_some(), tr!("{id} can't be read from the trash, so the copy would be incomplete", "{id} no se entiende en la papelera, así que la copia quedaría incompleta"));
            if everything || trash_in_scope(db, scope, &text)? {
                in_trash.insert(id.clone());
            }
            with_copy.insert(id);
        }
    }
    let scope_space = crate::project::space_key(db, scope.space())?;
    // First the forget marks (on import they are applied before the memories), then the memories
    // with their history, the trash and finally the verdicts, which need their memories (live or in
    // the trash).
    {
        let mut q = db.prepare(&format!("SELECT t.id, t.deleted_at, t.hlc, t.space_key, {} FROM tombstone t ORDER BY t.id", sync::TOMBSTONE_EXTRA))?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let (id, space, extra): (String, String, String) = (row.get(0)?, row.get(3)?, row.get(4)?);
            // Of this scope: what is in its trash or, without a copy in the trash, what is in its space.
            if !everything && !in_trash.contains(&id) && (with_copy.contains(&id) || space != scope_space) {
                continue;
            }
            let l = Line::tombstone(id, row.get(1)?, row.get(2)?, space.clone(), &machine, sync::extra_from(&extra));
            write(&l, Some(&space), out)?;
            count.tombstones += 1;
        }
    }
    // The memories that go (live or in the trash): their verdicts, with them.
    let mut going = in_trash.clone();
    // The history of those that a pre-1.8.0 version promoted from a client with its id was the
    // client's text: it only goes in the copy of everything (as in `memory::history_in`).
    let without_history = if everything { Default::default() } else { crate::trades::local_only_histories(db)? };
    {
        let mut q = db.prepare(&format!("SELECT {COLUMNS}, m.hlc, m.content_hlc, m.extra FROM memory m WHERE {} ORDER BY m.id", scope.sql()))?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let m = from_row(row)?;
            let (hlc, content_hlc, extra): (String, String, String) = (row.get(NCOL)?, row.get(NCOL + 1)?, row.get(NCOL + 2)?);
            let versions = if without_history.contains(&m.id) { Vec::new() } else { memory::history(db, &m.id)? };
            going.insert(m.id.clone());
            let space = m.space.clone();
            let l = sync::line_of(m, hlc, content_hlc, &machine, versions, sync::extra_from(&extra));
            write(&l, Some(&space), out)?;
            count.memories += 1;
        }
    }
    {
        let mut q = db.prepare("SELECT id, memory, versions, hlc, deleted_at, by FROM forgotten ORDER BY id")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            if !in_trash.contains(&id) {
                continue;
            }
            let (memory, versions_json): (String, String) = (row.get(1)?, row.get(2)?);
            // A history that can't be read stops the export: an empty one would lose it without saying so.
            let versions = if versions_json.trim().is_empty() { Ok(Vec::new()) } else { serde_json::from_str(&versions_json) }
                .with_context(|| tr!("the trash history of {id} can't be read", "no se puede leer el historial en la papelera de {id}"))?;
            let space = if everything { sync::trash_space(db, &memory)? } else { String::new() };
            let Some(l) = Line::forgotten(db, id, &memory, versions, row.get(3)?, row.get(4)?, row.get(5)?)? else { continue };
            write(&l, Some(&space), out)?;
            count.forgotten += 1;
        }
    }
    for v in crate::verdicts::all(db)? {
        // Both memories, of the scope: a verdict isn't taken to a copy that doesn't have the other one.
        if !everything && !(going.contains(&v.memory_id) && (v.other_id.is_empty() || going.contains(&v.other_id))) {
            continue;
        }
        // With the key of its memory's space: the one here, live or in the trash, or that of its forget
        // mark if it was fully deleted. If unknown, it doesn't go encrypted: better that than another
        // client's key or the personal one.
        let space = if everything { verdict_space(db, &v.memory_id)? } else { None };
        if everything && space.is_none() && !matches!(encryption, Encryption::None) {
            continue;
        }
        write(&Line::verdict(v, &machine), space.as_deref(), out)?;
        count.verdicts += 1;
    }
    // The end line goes like the other lines (encrypted if they are), but doesn't enter the SHA. Signed
    // by this person (see `export_signature`); if the key can't be had, unsigned (an import then treats
    // it as someone else's, as with files from before 1.21).
    let sha256 = hex(&hash.finalize());
    let sig = crate::verified::seal_keys(db, true)
        .or_else(|_| crate::verified::seal_keys(db, false))
        .ok()
        .and_then(|k| crate::verified::sign_text(&k, &export_signature(count.total(), &sha256)))
        .unwrap_or_default();
    let end = serde_json::to_string(&Line::End { count: count.total(), sha256, sig })?;
    out.write_all(encryption.encrypt(None, &end)?.as_bytes())?;
    out.write_all(b"\n")?;
    count.warnings = checker.map(crate::sharing::Checker::finish).unwrap_or_default();
    Ok(count)
}

/// The space (its key; empty: none) of the verdict of the memory `id`: the memory's, live or in the
/// trash, or that of its forget mark (`tombstone.space_key`) if it was fully deleted. `None` if
/// nothing of it is left here.
fn verdict_space(db: &Connection, id: &str) -> Result<Option<String>> {
    if let Some(e) = sync::local_space(db, id)? {
        return Ok(Some(e));
    }
    Ok(db.query_row("SELECT space_key FROM tombstone WHERE id = ?1", [id], |r| r.get(0)).optional()?)
}

/// Whether a memory in the trash (`text`, what `forgotten.memory` stores) belongs to this scope: its
/// project by key (or, in those from before schema 10, by path) or its space. One whose project or
/// space no longer exists here belongs to no scope.
fn trash_in_scope(db: &Connection, scope: &Scope, text: &str) -> Result<bool> {
    let Some((m, _, _)) = sync::from_trash_json(text) else { return Ok(false) };
    let project = if !m.project_key.is_empty() {
        db.query_row("SELECT id FROM project WHERE key = ?1", [&m.project_key], |r| r.get::<_, i64>(0)).optional()?
    } else if !m.project.is_empty() {
        crate::project::resolve(db, &m.project)?.map(|(id, _)| id)
    } else {
        Some(0)
    };
    let Some(project) = project else { return Ok(false) };
    let space = match (project, m.space.is_empty()) {
        (0, false) => match db.query_row("SELECT id FROM space WHERE key = ?1", [&m.space], |r| r.get::<_, i64>(0)).optional()? {
            Some(s) => Some(s),
            None => return Ok(false),
        },
        _ => None,
    };
    scope.includes(db, project, space)
}

/// Whether the file starts with this format's header (anything else is the old export or engram's,
/// which `import` reads).
pub fn is_own_format(path: &Path) -> Result<bool> {
    let f = std::fs::File::open(path).with_context(|| format!("{}", path.display()))?;
    let mut first = String::new();
    BufReader::new(f).read_line(&mut first)?;
    let first = first.trim_start_matches('\u{feff}');
    Ok(matches!(serde_json::from_str::<Line>(first), Ok(Line::Header { format, .. }) if format == FORMAT))
}

/// What the exporting person signs of a file (in its end line): its label, how many lines and their
/// SHA-256, which covers each of them. Only someone with this person's seal key (their database, or another of
/// their computers with their general sync repository) can write it.
fn export_signature(count: usize, sha256: &str) -> String {
    format!("omoi-export-end-1\n{count}\n{sha256}")
}

/// Reads the file line by line: the header, each line decrypted if needed, and checks the end line.
/// `f` gets each line in between already parsed. Also returns the end line's signature (empty: none),
/// already checked against what was read: the text it should sign and the signature.
fn read(db_path: &Path, path: &Path, mut f: impl FnMut(Line) -> Result<()>) -> Result<(Counts, String, String)> {
    let file = std::fs::File::open(path).with_context(|| format!("{}", path.display()))?;
    let mut lines = BufReader::new(file).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    let header: Line = serde_json::from_str(first.trim_start_matches('\u{feff}')).with_context(|| tr!("{} is not an omoi export", "{} no es una exportación de omoi", path.display()))?;
    let Line::Header { format, version, encrypted, .. } = header else {
        bail!(tr!("{} is not an omoi export", "{} no es una exportación de omoi", path.display()));
    };
    ensure!(format == FORMAT && version <= VERSION, tr!("{} comes from a newer omoi (export format {version}; this one reads up to {VERSION})", "{} viene de un omoi más nuevo (formato {version}, este entiende hasta el {VERSION})", path.display()));
    let keys = if encrypted { all_keys(db_path)? } else { Vec::new() };
    let mut hash = Sha256::new();
    let mut count = Counts::default();
    let mut end: Option<(usize, String, String)> = None;
    for (i, l) in lines.enumerate() {
        let l = l?;
        if l.trim().is_empty() {
            continue;
        }
        let plain = if encrypted {
            // With the first key that opens it; if none does, the first one's error.
            let mut failure = None;
            let plain = keys.iter().find_map(|c| c.decrypt(&l).map_err(|e| failure.get_or_insert(e)).ok());
            match plain {
                Some(t) => t,
                // (A copy of everything carries each space under the key of its repository: normally
                // this computer is missing one of them.)
                None => {
                    return Err(failure.unwrap_or_else(|| anyhow::anyhow!("?"))).with_context(|| {
                        tr!(
                            "line {} doesn't open with any sync key of this computer, so nothing was imported. A copy of everything carries each space under the key of its own sync repository: join the repositories of the spaces it has (`omoi sync join --space <space> <code>`) and import it again",
                            "la línea {} no se abre con ninguna clave de sincronización de este equipo, así que no se ha importado nada. Una copia de todo lleva cada espacio con la clave de su propio repositorio: únete a los repositorios de los espacios que lleva (`omoi sync join --space <espacio> <código>`) e impórtala otra vez",
                            i + 2
                        )
                    });
                }
            }
        } else {
            l
        };
        // A line of a type this version doesn't know (from a newer omoi) counts for the end line and
        // is skipped; any other that can't be parsed is damaged.
        if sync::is_newer_line_type(&plain) {
            hash.update(plain.as_bytes());
            hash.update(b"\n");
            count.unknown += 1;
            continue;
        }
        let x: Line = sync::from_stored(&plain).with_context(|| tr!("line {} can't be read", "la línea {} no se entiende", i + 2))?;
        if let Line::End { count, sha256, sig } = x {
            end = Some((count, sha256, sig));
            break;
        }
        ensure!(x.is_valid(), tr!("line {} has an invalid id", "la línea {} lleva un id no válido", i + 2));
        hash.update(plain.as_bytes());
        hash.update(b"\n");
        match &x {
            Line::Memory(_) => count.memories += 1,
            Line::Tombstone { .. } => count.tombstones += 1,
            Line::Verdict { .. } => count.verdicts += 1,
            Line::Forgotten { .. } => count.forgotten += 1,
            Line::Project { .. } => count.projects += 1,
            Line::Header { .. } | Line::End { .. } => {}
        }
        f(x)?;
    }
    let Some((end_count, sha256, sig)) = end else {
        bail!(tr!("{} is incomplete: it has no end line", "{} está incompleto: no tiene la línea de cierre", path.display()));
    };
    ensure!(end_count == count.total() && sha256 == hex(&hash.finalize()), tr!("{} is damaged: its contents don't match its end line", "{} está dañado: su contenido no cuadra con la línea de cierre", path.display()));
    Ok((count, export_signature(end_count, &sha256), sig))
}

/// What is done with a file's verified stamps (see [`import`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct StampPolicy {
    /// Whoever imports is in an agent's shell (`verified::agent_shell`): none is valid.
    pub agent: bool,
    /// `--trust-verified`: also those this person didn't set (they are signed as theirs).
    pub trust: bool,
    /// `--trust-file`: a file this person didn't sign (someone else's, or from before 1.21) is applied as
    /// their own copy (see [`import`]). Ignored in an agent's shell.
    pub trust_file: bool,
}

/// What happened to a line's stamp.
#[derive(PartialEq, Eq)]
enum StampOutcome {
    /// It had none, or it stays.
    Kept,
    /// Removed by an agent's shell.
    Agent,
    /// Removed for not being this person's (without `--trust-verified`).
    Foreign,
}

/// A line's verified stamp (`extra.verified`, the memory's or that of the one going to the trash):
/// it stays if this person set it (their signature is valid with their stamp key, see
/// `verified::SealKeys`: their backup, what was exported on another of their computers with their
/// general repository) or with `--trust-verified` (and then it's signed as theirs); otherwise, or in
/// an agent's shell, it is removed.
fn filter_stamp(l: &mut Line, keys: &crate::verified::SealKeys, s: StampPolicy) -> StampOutcome {
    let (id, extra) = match l {
        Line::Memory(c) => (c.id.clone(), &mut c.extra),
        Line::Forgotten { memory, .. } => (memory.id.clone(), &mut memory.extra),
        _ => return StampOutcome::Kept,
    };
    let Some(v) = extra.get_mut(crate::verified::VERIFIED_KEY) else { return StampOutcome::Kept };
    if s.agent {
        extra.remove(crate::verified::VERIFIED_KEY);
        return StampOutcome::Agent;
    }
    if crate::verified::is_own_seal(keys, &id, v) {
        return StampOutcome::Kept;
    }
    if s.trust {
        // (In a dry run the key to sign it with isn't created: it stays as is, and isn't written.)
        crate::verified::reseal(keys, &id, v);
        return StampOutcome::Kept;
    }
    extra.remove(crate::verified::VERIFIED_KEY);
    StampOutcome::Foreign
}

/// Imports a file of this format. First it reads it whole to check it (without applying anything),
/// and only then applies it line by line. With `dry_run`, it only counts.
///
/// Verified-by-a-person stamps, with the same rule as `import --okf`: anyone may have written the
/// file (and the stamp's fingerprint is computed from the text), so only those this person set
/// (signed with their stamp key) stay and, with `--trust-verified`, the rest. From an agent's shell
/// (`stamps.agent`), none: that would be an agent verifying itself. The removed ones are counted in
/// `Counts::unverified` (agent) and `Counts::untrusted_verified` (someone else's) to warn. (Sync does
/// bring the stamps of the person's other computers, through their encrypted repository: see
/// `sync::foreign_seal`.)
///
/// Where things land, the same way: only this person's own copy (its end line carries their signature,
/// see `export_signature`), an import into a freshly created database (a restore: nothing here to
/// move or forget) or `--trust-file` outside an agent's shell is applied as is. Any other file (someone
/// else's export, a hand-written one, one from before 1.21) may add memories and bring up to date
/// those it shares with this database, but never moves a local project or memory to another space,
/// forgets or brings back anything from here, nor creates global or pinned memories: what it can't apply
/// is counted in `SyncSummary::untrusted`.
pub fn import(db: &mut Connection, db_path: &Path, path: &Path, current: &str, model: Option<&Model>, dry_run: bool, stamps: StampPolicy) -> Result<(Counts, SyncSummary)> {
    let keys = crate::verified::seal_keys(db, stamps.trust && !stamps.agent && !dry_run)?;
    let (mut from_agent, mut foreign) = (0, 0);
    let (mut count, signed, sig) = read(db_path, path, |mut l| {
        match filter_stamp(&mut l, &keys, stamps) {
            StampOutcome::Agent => from_agent += 1,
            StampOutcome::Foreign => foreign += 1,
            StampOutcome::Kept => {}
        }
        Ok(())
    })?;
    count.unverified = from_agent;
    count.untrusted_verified = foreign;
    let mut r = SyncSummary::default();
    let own = !sig.is_empty() && crate::verified::is_own_text(&keys, &signed, &sig);
    let fresh = sync::repos(db_path).is_empty()
        && db.query_row("SELECT NOT EXISTS(SELECT 1 FROM memory) AND NOT EXISTS(SELECT 1 FROM forgotten) AND NOT EXISTS(SELECT 1 FROM tombstone)", [], |r| r.get::<_, bool>(0))?;
    count.own = own;
    count.trusted = own || fresh || (stamps.trust_file && !stamps.agent);
    if dry_run {
        return Ok((count, r));
    }
    // In a freshly created database (no memories, no trash and no sync), the copy's person: it's the
    // same person restoring their database, and their projects without a remote go back to their folders.
    if let Some(person) = copy_person(path)?
        && fresh
    {
        sync::adopt_person(db, db_path, &person)?;
    }
    let mut applier = Applier::new(db, None, Some(current))?;
    if !count.trusted {
        applier.untrusted();
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let checked = (signed, sig);
    let (_, signed_again, sig_again) = read(db_path, path, |mut l| {
        filter_stamp(&mut l, &keys, stamps);
        let origin = match l.machine() {
            "" => format!("import:{name}"),
            m => m.to_string(),
        };
        if applier.apply(db, &origin, l, model, &mut r).is_err() {
            r.unreadable += 1;
        }
        Ok(())
    })?;
    // (The file is read twice: if it changed in between, the second reading fails its own end line check
    // or gives another SHA; the trust decision was made on the first.)
    ensure!(checked == (signed_again, sig_again), tr!("{} changed while it was being imported", "{} ha cambiado mientras se importaba", path.display()));
    // The same key written on another computer without seeing this one: one wins (`memory::resolve_repeated_keys`).
    crate::memory::resolve_repeated_keys(db)?;
    crate::review::refresh(db)?;
    Ok((count, r))
}

/// The person stated in the header of an `omoi export` file (older ones don't carry it).
fn copy_person(path: &Path) -> Result<Option<String>> {
    let f = std::fs::File::open(path).with_context(|| format!("{}", path.display()))?;
    let mut first = String::new();
    BufReader::new(f).read_line(&mut first)?;
    Ok(match serde_json::from_str::<Line>(first.trim_start_matches('\u{feff}')) {
        Ok(Line::Header { person, .. }) if !person.is_empty() => Some(person),
        _ => None,
    })
}

// --- Daily copy ------------------------------------------------------------------------------------

/// How many copies are kept (`OMOIKANE_BACKUPS`; 0 = none are made).
pub fn backups_to_keep() -> usize {
    std::env::var("OMOIKANE_BACKUPS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(7)
}

pub fn backups_dir(db_path: &Path) -> PathBuf {
    db_path.parent().map(Path::to_path_buf).unwrap_or_default().join("backups")
}

/// Whether a file name is exactly one of the daily copies (`omoikane-YYYY-MM-DD.db`): anything else in
/// the folder (a copy the person made by hand, `omoikane-old.db`) is never pruned.
fn is_daily_copy_name(name: &str) -> bool {
    let Some(date) = name.strip_prefix("omoikane-").and_then(|r| r.strip_suffix(".db")) else { return false };
    let b = date.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

/// The copies there are, newest to oldest: (path, bytes). Only regular files with the daily name (a
/// link or a folder with that name is not one, and pruning never follows it).
pub fn backups(db_path: &Path) -> Vec<(PathBuf, u64)> {
    let mut v: Vec<(PathBuf, u64)> = std::fs::read_dir(backups_dir(db_path))
        .map(|d| {
            d.flatten()
                .filter(|e| is_daily_copy_name(&e.file_name().to_string_lossy()))
                .filter_map(|e| {
                    let m = std::fs::symlink_metadata(e.path()).ok()?;
                    m.file_type().is_file().then(|| (e.path(), m.len()))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v
}

/// Makes today's copy (replaces today's if there was one already) and deletes the extra ones. Returns its path.
pub fn make_backup(db: &Connection, db_path: &Path) -> Result<PathBuf> {
    let folder = backups_dir(db_path);
    std::fs::create_dir_all(&folder)?;
    let today: String = db.query_row("SELECT strftime('%Y-%m-%d', 'now')", [], |r| r.get(0))?;
    let dest = folder.join(format!("omoikane-{today}.db"));
    // `VACUUM INTO` doesn't overwrite: it's written aside, under a name of this run only (two sessions
    // can start at once), and then put in place with a single rename, which replaces the old copy also
    // on Windows. Until then the previous copy of the day stays whole.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let tmp = folder.join(format!(".omoikane-{today}.{}-{stamp}.db.tmp", std::process::id()));
    let made = db
        .execute("VACUUM INTO ?1", [tmp.to_string_lossy().as_ref()])
        .map_err(anyhow::Error::from)
        .and_then(|_| std::fs::rename(&tmp, &dest).map_err(anyhow::Error::from));
    if let Err(e) = made {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    for (path, _) in backups(db_path).into_iter().skip(backups_to_keep().max(1)) {
        let _ = std::fs::remove_file(path);
    }
    Ok(dest)
}

/// When the first session of the day starts: the copy and then the trash purge. Never fails nor
/// repeats on the same day once the copy is made (it records it in `meta`); if the copy fails, the day
/// is left unmarked and the trash untouched, so the next session tries again.
pub fn daily_backup(db: &Connection, db_path: &Path) -> Option<PathBuf> {
    let today: String = db.query_row("SELECT strftime('%Y-%m-%d', 'now')", [], |r| r.get(0)).ok()?;
    let last: Option<String> = db.query_row("SELECT v FROM meta WHERE k = 'copia_dia'", [], |r| r.get(0)).optional().ok()?;
    if last.as_deref() == Some(today.as_str()) {
        return None;
    }
    // The day is claimed first, so two sessions starting together don't both copy; a failed copy gives it back.
    let claimed = db
        .execute(
            "INSERT INTO meta(k, v) VALUES ('copia_dia', ?1) ON CONFLICT(k) DO UPDATE SET v = excluded.v WHERE v IS NOT excluded.v",
            [&today],
        )
        .ok()?;
    if claimed == 0 {
        return None;
    }
    if backups_to_keep() == 0 {
        let _ = memory::purge(db, memory::trash_days());
        return None;
    }
    match make_backup(db, db_path) {
        Ok(path) => {
            let _ = memory::purge(db, memory::trash_days());
            Some(path)
        }
        Err(e) => {
            eprintln!("omoikane: {}: {e:#}", tr!("today's backup failed; the next session tries again", "la copia de hoy ha fallado; la próxima sesión lo vuelve a intentar"));
            let _ = match &last {
                Some(v) => db.execute("UPDATE meta SET v = ?1 WHERE k = 'copia_dia'", [v]),
                None => db.execute("DELETE FROM meta WHERE k = 'copia_dia'", []),
            };
            None
        }
    }
}
