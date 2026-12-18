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
