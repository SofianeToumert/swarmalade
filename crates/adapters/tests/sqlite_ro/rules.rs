//! DR-MAP and the per-instance facts, computed from steps alone (no IO), so
//! the offline tests recompute exactly what the live run recorded.

use super::schema::*;
use std::collections::{BTreeMap, BTreeSet};

/// The name of a primary SQLite result code.
pub fn rc_name(primary: i32) -> &'static str {
    match primary {
        1 => "ERROR",
        2 => "INTERNAL",
        3 => "PERM",
        4 => "ABORT",
        5 => "BUSY",
        6 => "LOCKED",
        7 => "NOMEM",
        8 => "READONLY",
        9 => "INTERRUPT",
        10 => "IOERR",
        11 => "CORRUPT",
        12 => "NOTFOUND",
        13 => "FULL",
        14 => "CANTOPEN",
        15 => "PROTOCOL",
        16 => "EMPTY",
        17 => "SCHEMA",
        18 => "TOOBIG",
        19 => "CONSTRAINT",
        20 => "MISMATCH",
        21 => "MISUSE",
        22 => "NOLFS",
        23 => "AUTH",
        24 => "FORMAT",
        25 => "RANGE",
        26 => "NOTADB",
        27 => "NOTICE",
        28 => "WARNING",
        _ => "UNKNOWN",
    }
}

/// The closed `Unavailable` reason set (states.md D55).
pub const REASONS: &[&str] = &[
    "db_missing",
    "db_cantopen",
    "db_busy",
    "db_readonly",
    "db_corrupt",
    "db_notadb",
    "schema_mismatch",
    "db_io",
    "db_other",
];

/// DR-MAP: the first matching row wins. `rc` is the primary code name
/// (`NON_SQLITE` for a rusqlite error that is not a SQLite failure).
pub fn unavailable(rc: &str, phase: Phase, path_exists: bool) -> &'static str {
    match rc {
        "CANTOPEN" if !path_exists => "db_missing",
        "CANTOPEN" => "db_cantopen",
        "BUSY" | "LOCKED" => "db_busy",
        "READONLY" => "db_readonly",
        "CORRUPT" => "db_corrupt",
        "NOTADB" => "db_notadb",
        "SCHEMA" => "schema_mismatch",
        "ERROR" if phase == Phase::Prepare => "schema_mismatch",
        "IOERR" | "PROTOCOL" | "NOMEM" => "db_io",
        _ => "db_other",
    }
}

fn join(set: &BTreeSet<String>) -> String {
    if set.is_empty() {
        "-".to_owned()
    } else {
        set.iter().cloned().collect::<Vec<_>>().join(",")
    }
}

/// The four facts of one instance, in README order: `read`, `footprint`,
/// `reopen`, `unavailable` (values without the instance prefix for the last
/// two).
pub fn facts(inst: &str, steps: &[Step]) -> Vec<(String, String)> {
    let mut verdicts = Vec::new();
    let mut created = BTreeSet::new();
    let mut deleted = BTreeSet::new();
    let mut exists: BTreeMap<String, bool> = BTreeMap::new();
    let mut reopen = false;
    let mut reasons = BTreeSet::new();
    for s in steps {
        let Some(o) = &s.obs else { continue };
        let reader = matches!(s.op, Op::Reader(_));
        if matches!(s.op, Op::Reader(ReaderOp::Read))
            && let Some(v) = o.verdict
        {
            verdicts.push(v.as_str());
        }
        if matches!(o.identity, Some(Identity::Replaced | Identity::Missing)) {
            reopen = true;
        }
        if let Some(u) = &o.unavailable {
            reasons.insert(u.clone());
        }
        if matches!(s.op, Op::Fs(FsOp::Stat { .. })) {
            continue;
        }
        for (r, f) in o.files.iter().flatten() {
            let r = r.as_str().to_owned();
            match f.id {
                IdClass::Created | IdClass::Replaced | IdClass::Same => {
                    exists.insert(r.clone(), true);
                }
                IdClass::Deleted | IdClass::Absent => {
                    exists.insert(r.clone(), false);
                }
            }
            if reader && f.id == IdClass::Created {
                created.insert(r.clone());
            }
            if reader && f.id == IdClass::Deleted {
                deleted.insert(r);
            }
        }
    }
    let left: BTreeSet<String> = created
        .iter()
        .filter(|r| exists.get(*r).copied().unwrap_or(false))
        .cloned()
        .collect();
    let reads = if verdicts.is_empty() {
        "-".to_owned()
    } else {
        verdicts.join(" ")
    };
    vec![
        ("read".to_owned(), format!("{inst} {reads}")),
        (
            "footprint".to_owned(),
            format!(
                "{inst} created={} deleted={} left={}",
                join(&created),
                join(&deleted),
                join(&left)
            ),
        ),
        (
            "reopen".to_owned(),
            format!("{inst} {}", if reopen { "required" } else { "not_needed" }),
        ),
        (
            "unavailable".to_owned(),
            format!(
                "{inst} {}",
                if reasons.is_empty() {
                    "none".to_owned()
                } else {
                    reasons.into_iter().collect::<Vec<_>>().join(",")
                }
            ),
        ),
    ]
}
