//! Shared readers for the fixture-consistency tests (HYG-3).

// Each test crate uses a different subset of these helpers.
#![allow(dead_code)]

use serde_json::Value;
use std::{fs, path::Path};

/// The rows of `tests/fixtures/<case>/<file>.jsonl`.
pub fn rows(case: &str, file: &str) -> Vec<Value> {
    fs::read_to_string(format!("tests/fixtures/{case}/{file}.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The scenario directories of `tests/fixtures/<family>`, sorted.
pub fn scenarios(family: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(format!("tests/fixtures/{family}"))
        .unwrap_or_else(|e| panic!("{family}: {e}"))
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_dir())
        .map(|e| format!("{family}/{}", e.file_name().to_string_lossy()))
        .collect();
    out.sort();
    out
}

/// The `key: value` lines of the scenario README's fenced `facts` block.
pub fn facts(case: &str) -> Vec<(String, String)> {
    let text = fs::read_to_string(format!("tests/fixtures/{case}/README.md")).unwrap();
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim() == "```facts" {
            inside = true;
        } else if inside && line.trim() == "```" {
            break;
        } else if inside && let Some((k, v)) = line.split_once(": ") {
            out.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    assert!(!out.is_empty(), "{case}: no facts block");
    out
}

/// The values of one fact key, in README order.
pub fn fact<'a>(facts: &'a [(String, String)], key: &str) -> Vec<&'a str> {
    facts
        .iter()
        .filter(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .collect()
}

/// Whether `tests/fixtures/<case>/<rel>` exists.
pub fn exists(case: &str, rel: &str) -> bool {
    Path::new(&format!("tests/fixtures/{case}/{rel}")).exists()
}

/// CLH-4's task-id form: 1 to 10 ASCII digits.
pub fn is_task_id(v: &str) -> bool {
    (1..=10).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit())
}

/// CLH-16's background shell id pattern, `^b[0-9a-z]{8}$`.
pub fn is_shell_id(v: &str) -> bool {
    v.len() == 9
        && v.starts_with('b')
        && v.bytes()
            .skip(1)
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// CLH-1's subagent id shape, `^a[0-9a-f]{16}$`.
pub fn is_subagent_id(v: &str) -> bool {
    v.len() == 17
        && v.starts_with('a')
        && v.bytes()
            .skip(1)
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A fake id of the Codex fixture series (`codex/README.md`):
/// `00000000-0000-7000-<g>000-<12 hex>`, with `g` one of `8` (sessions), `9`
/// (turns), `a` (sub-agent threads), `b` (code-mode item ids, after `exec-`)
/// or `d` (inter-agent message ids, after `amsg_`).
pub fn is_codex_uuid(v: &str) -> bool {
    let b = v.as_bytes();
    v.len() == 36
        && v.starts_with("00000000-0000-7000-")
        && matches!(b[19], b'8' | b'9' | b'a' | b'b' | b'd')
        && &v[20..24] == "000-"
        && v[24..]
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// The S4 order class of interval `a` against interval `b`: `before` when `a`
/// ends before `b` starts, `after` when it starts after `b` ends, else
/// `overlap` (indeterminate).
pub fn order_class(a: (f64, f64), b: (f64, f64)) -> &'static str {
    if a.1 < b.0 {
        "before"
    } else if a.0 > b.1 {
        "after"
    } else {
        "overlap"
    }
}

/// The lines of `tests/fixtures/<case>/rollouts/<thread>.jsonl`.
pub fn rollout_rows(case: &str, thread: &str) -> Vec<Value> {
    rows(case, &format!("rollouts/{thread}"))
}

/// The rollout lines at or after `ordinal`: a forked child's own history,
/// excluding the history it inherited (`subagent_history_start_ordinal`).
pub fn own_history(rows: &[Value], ordinal: u64) -> Vec<Value> {
    rows.iter()
        .filter(|r| r["ordinal"].as_u64().is_some_and(|o| o >= ordinal))
        .cloned()
        .collect()
}

/// One hook step's interval `[dt_ms, dt_end_ms]` for a 1-based `hooks.jsonl` line.
pub fn hook_span(steps: &[Value], line: usize) -> (f64, f64) {
    let s = steps
        .iter()
        .find(|s| s["source"] == "hook" && s["hook_line"] == line)
        .unwrap_or_else(|| panic!("no step for hook line {line}"));
    (
        s["dt_ms"].as_f64().unwrap(),
        s["dt_end_ms"].as_f64().unwrap(),
    )
}

/// Every S7 Codex fixture scenario (families `nesting`, `results`, `waits`,
/// `edges`, `hosts`), sorted within each family.
pub fn s7_cases() -> Vec<String> {
    ["nesting", "results", "waits", "edges", "hosts"]
        .iter()
        .flat_map(|f| scenarios(&format!("codex/{f}")))
        .collect()
}

/// Every S8 SQLite fixture scenario: each family directory found under
/// `tests/fixtures/sqlite/` (none listed by hand), sorted, then its
/// scenarios, sorted.
pub fn sqlite_cases() -> Vec<String> {
    scenarios("sqlite")
        .iter()
        .flat_map(|f| scenarios(f))
        .collect()
}

/// The instances of an S8 case, from its `steps.<instance>.jsonl` files,
/// sorted.
pub fn sqlite_instances(case: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(format!("tests/fixtures/{case}"))
        .unwrap_or_else(|e| panic!("{case}: {e}"))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|n| {
            n.strip_prefix("steps.")
                .and_then(|r| r.strip_suffix(".jsonl"))
                .map(str::to_owned)
        })
        .collect();
    out.sort();
    out
}

/// The thread ids of a case, from its `rollouts/<thread>.jsonl` files, sorted.
pub fn threads(case: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(format!("tests/fixtures/{case}/rollouts"))
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter_map(|n| n.strip_suffix(".jsonl").map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// A thread's own `session_meta` payload: the first line of its rollout.
pub fn meta(case: &str, thread: &str) -> Value {
    let rows = rollout_rows(case, thread);
    let first = &rows[0];
    assert_eq!(first["type"], "session_meta", "{case} {thread}");
    first["payload"].clone()
}

/// The ordinal where a thread's own history starts (0 when nothing was
/// inherited).
pub fn history_start(case: &str, thread: &str) -> u64 {
    meta(case, thread)["subagent_history_start_ordinal"]
        .as_u64()
        .unwrap_or(0)
}

/// The root threads of a case: those whose `session_meta.source` is a plain
/// (`demo:`-encoded) kind, not a sub-agent object.
pub fn roots(case: &str) -> Vec<String> {
    threads(case)
        .into_iter()
        .filter(|t| meta(case, t)["source"].is_string())
        .collect()
}

/// The event-message payloads of a thread's own history of one `type`.
pub fn own_events(case: &str, thread: &str, kind: &str) -> Vec<Value> {
    own_history(&rollout_rows(case, thread), history_start(case, thread))
        .into_iter()
        .filter(|r| r["type"] == "event_msg" && r["payload"]["type"] == kind)
        .map(|r| r["payload"].clone())
        .collect()
}

/// The turn ids a thread started in its own history.
pub fn own_turns(case: &str, thread: &str) -> Vec<String> {
    ["task_started", "turn_started"]
        .iter()
        .flat_map(|k| own_events(case, thread, k))
        .map(|p| p["turn_id"].as_str().unwrap().to_owned())
        .collect()
}

/// The value after `demo:` in a U7-encoded string.
pub fn undemo(v: &Value) -> &str {
    v.as_str()
        .and_then(|s| s.strip_prefix("demo:"))
        .unwrap_or_else(|| panic!("not a demo: value: {v}"))
}

/// The `timeline.jsonl` steps of one source.
pub fn steps_of<'a>(steps: &'a [Value], source: &str) -> Vec<&'a Value> {
    steps.iter().filter(|s| s["source"] == source).collect()
}

/// A polled step's window `[dt_lo_ms, dt_ms]`.
pub fn poll_span(s: &Value) -> (f64, f64) {
    (
        s["dt_lo_ms"].as_f64().unwrap(),
        s["dt_ms"].as_f64().unwrap(),
    )
}

/// The S7 capture's hook environment allowlist: the only variable names a
/// hook step's `env_names` may hold (values are never recorded; any other
/// name is only counted, `env_other_count`). Privacy.md ENV-2.
pub const ENV_ALLOWLIST: &[&str] = &[
    "HOME",
    "CODEX_HOME",
    "SHELL",
    "PATH",
    "TERM",
    "TMUX",
    "TMUX_PANE",
    "PWD",
    "OLDPWD",
    "SHLVL",
    "_",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TZ",
    "S7_RUN",
    "USER",
    "LOGNAME",
    "TMPDIR",
    "__CF_USER_TEXT_ENCODING",
    "COLORTERM",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "CODEX_TOOL_CALL_ID",
    "CODEX_LEGACY_NOTIFY_SNAPSHOT",
    "PLUGIN_ROOT",
    "CLAUDE_PLUGIN_ROOT",
    "PLUGIN_DATA",
    "CLAUDE_PLUGIN_DATA",
    "CODEX_MANAGED_BY_NPM",
    "CODEX_MANAGED_BY_BUN",
    "CODEX_CI",
    "NO_COLOR",
];

/// The allowlisted names whose value would be a thread, session or call id.
pub const ENV_ID_VALUED: &[&str] = &["CODEX_THREAD_ID", "CODEX_SESSION_ID", "CODEX_TOOL_CALL_ID"];

/// A hook step's id-valued environment count, recomputed from its
/// `env_names` and checked against the recorded `env_id_valued`.
pub fn env_id_valued(step: &Value) -> usize {
    let names: Vec<&str> = step["env_names"]
        .as_array()
        .unwrap_or_else(|| panic!("hook step without env_names: {step}"))
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    for n in &names {
        assert!(ENV_ALLOWLIST.contains(n), "{n}: not an allowlisted name");
    }
    let n = names.iter().filter(|n| ENV_ID_VALUED.contains(n)).count();
    assert_eq!(step["env_id_valued"].as_u64(), Some(n as u64), "{step}");
    n
}
