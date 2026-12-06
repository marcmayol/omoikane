//! When a memory holds: from a day, until a day, or both (`valid`, in `memory.extra`).
//!
//! `created_at` and `updated_at` say when something was written; this says when it was true in the
//! world: who ran a project, which version a server had, what was agreed until when. It is what lets an
//! agent ask "what held on day X" (`as_of` in `search`) and keeps automatic recall from offering as
//! current what stopped holding (or doesn't hold yet).
//!
//! It lives in `memory.extra` like `review_reason` or the evidence, so the schema doesn't change: an
//! earlier version keeps it as an unknown field and passes it on through sync untouched.
//!
//! Days are `YYYY-MM-DD`, both ends included, and a missing end is open: no `from` = it held from
//! always, no `until` = it still holds. A memory without `valid` holds always.

use anyhow::Result;
use rusqlite::Connection;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The key in `memory.extra`.
pub const KEY: &str = "valid";

/// How much lower a memory that doesn't hold today ranks in a search without `as_of`: it still comes
/// up (it may be what was asked), marked, behind what holds as well. Gently: scores are close together
/// (on a copy of a real database, 460 memories, the first 16 of a search went from 0.025 to 0.017), and
/// the 0.6 of a memory on hold sent an ended memory that was 3rd by everything else to past 15th, 0.8
/// to 15th; 0.9 leaves it 5th. An ended memory isn't in doubt: it is history.
pub const NOT_NOW_FACTOR: f64 = 0.9;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Validity {
    /// First day it holds (`YYYY-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Last day it holds (`YYYY-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}

/// Where a memory stands on a given day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It holds that day (or has no dates).
    Holds,
    /// It doesn't hold yet: `from` is later.
    NotYet,
    /// It stopped holding: `until` is earlier.
    Ended,
}

impl Validity {
    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.until.is_none()
    }

    /// Where it stands on `day` (`YYYY-MM-DD`). The dates are compared as text, which for
    /// `YYYY-MM-DD` is the same as by date.
    pub fn on(&self, day: &str) -> Standing {
        if self.from.as_deref().is_some_and(|f| f > day) {
            Standing::NotYet
        } else if self.until.as_deref().is_some_and(|u| u < day) {
            Standing::Ended
        } else {
            Standing::Holds
        }
    }

    /// "from 2026-01-01 until 2026-06-30", "until 2026-06-30", "from 2026-01-01".
    pub fn describe(&self) -> String {
        match (&self.from, &self.until) {
            (Some(f), Some(u)) => crate::tr!("valid from {f} until {u}", "vigente desde {f} hasta {u}"),
            (Some(f), None) => crate::tr!("valid from {f}", "vigente desde {f}"),
            (None, Some(u)) => crate::tr!("valid until {u}", "vigente hasta {u}"),
            (None, None) => String::new(),
        }
    }
}

/// Whether two memories held on different days, with no day in common ("Ana until June", "Luis from
/// July"): then they are not the same memory, however alike their text. Without dates on both, no.
pub fn disjoint(a: Option<&Validity>, b: Option<&Validity>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let before = |x: &Validity, y: &Validity| matches!((&x.until, &y.from), (Some(u), Some(f)) if u < f);
    before(a, b) || before(b, a)
}

/// Where a memory stands on `day`: one without `valid` always holds.
pub fn standing(v: Option<&Validity>, day: &str) -> Standing {
    v.map_or(Standing::Holds, |v| v.on(day))
}

/// Whether it holds on `day`.
pub fn holds_on(v: Option<&Validity>, day: &str) -> bool {
    standing(v, day) == Standing::Holds
}

/// The note that goes with a memory that doesn't hold on `day`, for search results and the like:
/// "(no longer valid: it held until 2026-06-30)". `None` if it holds.
pub fn note(v: Option<&Validity>, day: &str) -> Option<String> {
    let v = v?;
    match v.on(day) {
        Standing::Holds => None,
        Standing::Ended => Some(crate::tr!(
            "no longer valid: it held until {}",
            "ya no vale: valió hasta el {}",
            v.until.as_deref().unwrap_or_default()
        )),
        Standing::NotYet => Some(crate::tr!(
            "not valid yet: from {}",
            "aún no vale: desde el {}",
            v.from.as_deref().unwrap_or_default()
        )),
    }
}

/// From the column `json_extract(extra, '$.valid')` (or NULL). Something unreadable, or with no
/// dates, is no validity.
pub fn from_column(s: Option<&str>) -> Option<Validity> {
    let v: Validity = serde_json::from_str(s?).ok()?;
    let v = Validity { from: v.from.filter(|d| is_day(d)), until: v.until.filter(|d| is_day(d)) };
    (!v.is_empty()).then_some(v)
}

/// `YYYY-MM-DD` that is a real day (no 2026-02-30).
pub fn is_day(d: &str) -> bool {
    let b = d.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !digits(0..4) || !digits(5..7) || !digits(8..10) {
        return false;
    }
    let (year, month, day) = (d[..4].parse::<u32>().unwrap_or(0), d[5..7].parse::<u8>().unwrap_or(0), d[8..10].parse::<u8>().unwrap_or(0));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    (1..=days).contains(&day)
}

/// A day as given by a person or an agent: `YYYY-MM-DD`, or a timestamp that starts with one
/// (`2026-06-30T12:00:00Z`). Anything else is an error that says how it goes.
pub fn parse_day(what: &str, d: &str) -> Result<String> {
    let d = d.trim();
    let day = d.get(..10).filter(|x| is_day(x) && (d.len() == 10 || d.as_bytes()[10] == b'T' || d.as_bytes()[10] == b' '));
    match day {
        Some(x) => Ok(x.to_string()),
        None => anyhow::bail!(crate::tr!(
            "{what} «{d}»: a day goes as YYYY-MM-DD (e.g. 2026-06-30)",
            "{what} «{d}»: un día va como AAAA-MM-DD (p. ej. 2026-06-30)"
        )),
    }
}

/// The validity a change leaves: each end is kept, set or removed (`Some("")` removes it).
/// Errors if a date is malformed or `from` is after `until`.
pub fn changed(before: Option<&Validity>, from: Option<&str>, until: Option<&str>) -> Result<Option<Validity>> {
    let end = |old: Option<&String>, new: Option<&str>, what: &str| -> Result<Option<String>> {
        match new.map(str::trim) {
            None => Ok(old.cloned()),
            Some("") => Ok(None),
            Some(d) => parse_day(what, d).map(Some),
        }
    };
    let v = Validity {
        from: end(before.and_then(|v| v.from.as_ref()), from, "valid_from")?,
        until: end(before.and_then(|v| v.until.as_ref()), until, "valid_until")?,
    };
    if let (Some(f), Some(u)) = (&v.from, &v.until) {
        anyhow::ensure!(
            f <= u,
            crate::tr!("valid_from ({f}) is after valid_until ({u})", "valid_from ({f}) es posterior a valid_until ({u})")
        );
    }
    Ok((!v.is_empty()).then_some(v))
}

/// SQL condition on `m` (a `memory` row): true unless its dates say it doesn't hold today. The same
/// rule as `holds_on`, for queries that take only what holds (`memory::context`); a date that isn't a
/// real `YYYY-MM-DD` day counts as missing, as in `from_column` (`is_day`): `date(x) = x` only holds for
/// one, since SQLite gives NULL for `2026-99-99` and moves `2026-02-30` into March.
/// Every comparison goes through `IFNULL(…, 0)`: a missing end is NULL in SQL, and a NULL anywhere
/// would turn the whole `NOT (…)` into NULL and leave the row out.
pub const HOLDS_TODAY_SQL: &str = "NOT IFNULL(instr(m.extra, '\"valid\"') > 0 AND json_valid(m.extra) AND (\
     IFNULL(date(json_extract(m.extra, '$.valid.from')) = json_extract(m.extra, '$.valid.from') AND json_extract(m.extra, '$.valid.from') > date('now', 'localtime'), 0) OR \
     IFNULL(date(json_extract(m.extra, '$.valid.until')) = json_extract(m.extra, '$.valid.until') AND json_extract(m.extra, '$.valid.until') < date('now', 'localtime'), 0)), 0)";

/// The ids of the memories that don't hold on `day` (they ended, or don't hold yet). Few have dates:
/// the `instr` skips reading the JSON of the rest.
pub fn not_holding(db: &Connection, day: &str) -> Result<std::collections::HashSet<String>> {
    let mut st = db.prepare_cached("SELECT id, json_extract(extra, '$.valid') FROM memory WHERE instr(extra, '\"valid\"') > 0 AND json_valid(extra)")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
    let mut out = std::collections::HashSet::new();
    for row in rows {
        let (id, v) = row?;
        if !holds_on(from_column(v.as_deref()).as_ref(), day) {
            out.insert(id);
        }
    }
    Ok(out)
}

/// The reader's day, not the UTC one.
pub fn today(db: &Connection) -> Result<String> {
    Ok(db.query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(from: Option<&str>, until: Option<&str>) -> Validity {
        Validity { from: from.map(Into::into), until: until.map(Into::into) }
    }

    #[test]
    fn standing_includes_both_ends() {
        let x = v(Some("2026-01-01"), Some("2026-06-30"));
        assert_eq!(x.on("2025-12-31"), Standing::NotYet);
        assert_eq!(x.on("2026-01-01"), Standing::Holds);
        assert_eq!(x.on("2026-06-30"), Standing::Holds);
        assert_eq!(x.on("2026-07-01"), Standing::Ended);
        assert!(holds_on(None, "1999-01-01"));
        assert!(holds_on(Some(&v(None, Some("2026-06-30"))), "2000-01-01"));
        assert!(holds_on(Some(&v(Some("2026-01-01"), None)), "2099-01-01"));
    }

    #[test]
    fn disjoint_periods() {
        let ana = v(Some("2019-01-01"), Some("2020-06-30"));
        let luis = v(Some("2020-07-01"), None);
        assert!(disjoint(Some(&ana), Some(&luis)) && disjoint(Some(&luis), Some(&ana)));
        // Sharing a day, or one without dates: not disjoint.
        assert!(!disjoint(Some(&ana), Some(&v(Some("2020-06-30"), None))));
        assert!(!disjoint(Some(&ana), None) && !disjoint(None, None));
        assert!(!disjoint(Some(&v(None, Some("2020-06-30"))), Some(&v(None, Some("2021-01-01")))));
    }

    #[test]
    fn days_are_checked_and_timestamps_cut() {
        assert_eq!(parse_day("valid_from", "2026-06-30").unwrap(), "2026-06-30");
        assert_eq!(parse_day("valid_from", " 2026-06-30T10:00:00Z ").unwrap(), "2026-06-30");
        assert_eq!(parse_day("valid_until", "2028-02-29").unwrap(), "2028-02-29");
        for bad in ["30-06-2026", "2026-13-01", "2026-6-30", "tomorrow", "2026-06-30x", "2026-02-29", "2026-04-31", "2026-00-10"] {
            assert!(parse_day("valid_from", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_change_keeps_sets_or_removes_each_end() {
        let before = v(Some("2026-01-01"), None);
        assert_eq!(changed(Some(&before), None, Some("2026-06-30")).unwrap(), Some(v(Some("2026-01-01"), Some("2026-06-30"))));
        assert_eq!(changed(Some(&before), Some(""), None).unwrap(), None);
        assert!(changed(Some(&before), None, Some("2025-12-31")).is_err());
        assert_eq!(changed(None, None, None).unwrap(), None);
    }

    #[test]
    fn the_column_ignores_what_it_cannot_read() {
        assert_eq!(from_column(Some(r#"{"from":"2026-01-01"}"#)), Some(v(Some("2026-01-01"), None)));
        assert_eq!(from_column(Some(r#"{"from":"soon"}"#)), None);
        assert_eq!(from_column(Some("nonsense")), None);
        assert_eq!(from_column(None), None);
    }
}
