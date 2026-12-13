//! Public-repo hygiene guard.
//!
//! Scans the files that ship with the repo (READMEs, top-level docs, `docs/`,
//! `examples/`, `tests/fixtures/`, `scenarios/`, `.github/` and every
//! `snapshots/*.snap`) and fails on anything that looks personal or secret:
//! home paths, email addresses, account ids, token prefixes, and free-text
//! fields whose value is not synthetic `demo:` vocabulary.
//!
//! `SWARMALADE_HYGIENE_EXTRA` adds comma-separated extra patterns (matched
//! case-insensitively), for example a local account name.

use std::fs;
use std::path::{Path, PathBuf};

/// JSON keys that can carry free text. Their string values must start with `demo:`.
const FREE_TEXT_FIELDS: &[&str] = &[
    "title",
    "description",
    "summary",
    "message",
    "name",
    "preview",
    "first_user_message",
];

/// Directories scanned recursively, relative to the repo root.
const SCANNED_DIRS: &[&str] = &["docs", "examples", "tests/fixtures", "scenarios", ".github"];

/// Directories never entered while looking for snapshots.
const SKIPPED_DIRS: &[&str] = &["target", ".git", "node_modules"];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives one level below the repo root")
        .to_path_buf()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn find_snapshots(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if !SKIPPED_DIRS.contains(&name.as_ref()) {
                find_snapshots(&path, out);
            }
        } else if name.ends_with(".snap")
            && path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|p| p == "snapshots")
        {
            out.push(path);
        }
    }
}

fn scanned_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if path.is_file() && (name.starts_with("README") || name.ends_with(".md")) {
                files.push(path);
            }
        }
    }
    for dir in SCANNED_DIRS {
        walk(&root.join(dir), &mut files);
    }
    find_snapshots(root, &mut files);
    files.sort();
    files.dedup();
    files
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn has_email(text: &str) -> bool {
    let bytes = text.as_bytes();
    let local_ok = |b: u8| b.is_ascii_alphanumeric() || b"._%+-".contains(&b);
    let domain_ok = |b: u8| b.is_ascii_alphanumeric() || b".-".contains(&b);
    for (at, _) in text.match_indices('@') {
        let local = bytes[..at]
            .iter()
            .rev()
            .take_while(|&&b| local_ok(b))
            .count();
        let domain_len = bytes[at + 1..]
            .iter()
            .take_while(|&&b| domain_ok(b))
            .count();
        let domain = text[at + 1..at + 1 + domain_len].trim_end_matches('.');
        let tld_ok = domain.rsplit_once('.').is_some_and(|(host, tld)| {
            !host.is_empty() && tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic())
        });
        if local > 0 && tld_ok {
            return true;
        }
    }
    false
}

/// A token prefix at a word start, followed by at least one token character.
fn has_token(text: &str, prefix: &str, allowed_after: Option<&str>) -> bool {
    let bytes = text.as_bytes();
    text.match_indices(prefix).any(|(i, _)| {
        let starts_word = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        let rest = &text[i + prefix.len()..];
        let followed = rest.bytes().next().is_some_and(is_word_byte);
        let allowed = allowed_after.is_some_and(|a| rest.starts_with(a));
        starts_word && followed && !allowed
    })
}

/// Returns the free-text fields whose JSON string value does not start with `demo:`.
fn non_demo_free_text(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for field in FREE_TEXT_FIELDS {
        let key = format!("\"{field}\"");
        for (i, _) in text.match_indices(&key) {
            let rest = text[i + key.len()..].trim_start();
            let Some(rest) = rest.strip_prefix(':') else {
                continue;
            };
            let Some(value) = rest.trim_start().strip_prefix('"') else {
                continue; // null, numbers, objects: not free text
            };
            if !value.starts_with("demo:") && !value.starts_with('"') {
                found.push((*field).to_string());
            }
        }
    }
    found
}

fn violations(text: &str, extra: &[String]) -> Vec<String> {
    let mut v = Vec::new();
    if text.contains("/Users/") {
        v.push("home path `/Users/`".to_string());
    }
    if has_email(text) {
        v.push("email address".to_string());
    }
    if text.contains("creator_user_id") || text.contains("creator_account_id") {
        v.push("creator account field".to_string());
    }
    if has_token(text, "sk-", None) {
        v.push("token prefix `sk-`".to_string());
    }
    if has_token(text, "ghp_", None) {
        v.push("token prefix `ghp_`".to_string());
    }
    if has_token(text, "toolu_", Some("test")) {
        v.push("tool-use id `toolu_` (use `toolu_test...`)".to_string());
    }
    for field in non_demo_free_text(text) {
        v.push(format!("free-text field `{field}` without a `demo:` value"));
    }
    let lower = text.to_lowercase();
    for pattern in extra {
        if lower.contains(&pattern.to_lowercase()) {
            v.push("pattern from SWARMALADE_HYGIENE_EXTRA".to_string());
        }
    }
    v
}

fn extra_patterns() -> Vec<String> {
    std::env::var("SWARMALADE_HYGIENE_EXTRA")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

#[test]
fn shipped_files_contain_no_personal_or_secret_data() {
    let root = repo_root();
    let extra = extra_patterns();
    let files = scanned_files(&root);
    assert!(
        files.iter().any(|f| f.ends_with("README.md")),
        "the scan must include README.md"
    );
    let mut failures = Vec::new();
    for file in &files {
        // Binary files (images, GIFs) cannot be scanned as text.
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        let rel = file.strip_prefix(&root).unwrap_or(file).display();
        for v in violations(&text, &extra) {
            failures.push(format!("{rel}: {v}"));
        }
    }
    assert!(
        failures.is_empty(),
        "hygiene violations:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn flags_home_paths_and_account_fields() {
    assert!(!violations("see /Users/someone/project", &[]).is_empty());
    assert!(!violations(r#"{"creator_user_id": 1}"#, &[]).is_empty());
    assert!(violations("/home/dev/project", &[]).is_empty());
}

#[test]
fn flags_emails_but_not_mentions() {
    assert!(has_email("write to someone@example.org today"));
    assert!(!has_email("CLAUDE.md contains @AGENTS.md"));
    assert!(!has_email("pin actions/checkout@v7"));
}

#[test]
fn flags_token_prefixes_at_word_starts() {
    assert!(has_token("key: sk-abc123", "sk-", None));
    assert!(!has_token("a task-list item", "sk-", None));
    assert!(has_token("ghp_abcdef", "ghp_", None));
    assert!(has_token("toolu_01abc", "toolu_", Some("test")));
    assert!(!has_token("toolu_test01", "toolu_", Some("test")));
}

#[test]
fn free_text_fields_must_be_demo_vocabulary() {
    assert_eq!(
        non_demo_free_text(r#"{"title": "fix the login bug"}"#),
        ["title"]
    );
    assert!(non_demo_free_text(r#"{"title": "demo: build the widget"}"#).is_empty());
    assert!(non_demo_free_text(r#"{"name": null, "summary": ""}"#).is_empty());
    assert_eq!(
        non_demo_free_text(r#"{"first_user_message":"hello"}"#),
        ["first_user_message"]
    );
}

#[test]
fn extra_patterns_match_case_insensitively() {
    let extra = vec!["SomeAccount".to_string()];
    assert!(!violations("owned by someaccount", &extra).is_empty());
    assert!(violations("owned by nobody", &extra).is_empty());
}
