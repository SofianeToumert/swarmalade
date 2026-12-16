//! Public-repo hygiene guard (`docs/privacy.md`, HYG rules).
//!
//! Scans the files that ship with the repo (READMEs, top-level docs, `docs/`,
//! `examples/`, `.github/`, every `tests/fixtures/` and `scenarios/` directory
//! at any depth, and every `snapshots/*.snap`) and fails on anything that
//! looks personal or secret: home paths other than `/home/dev/`, email
//! addresses, account ids, token prefixes, databases and archives, free-text
//! fields whose value is not synthetic `demo:` vocabulary, and payload
//! containers holding a non-`demo:` string leaf at any depth. Each test names
//! the HYG rule it asserts.
//!
//! `SWARMALADE_HYGIENE_EXTRA` adds comma-separated extra patterns (matched
//! case-insensitively), for example a local account name.

mod container;
mod events;
mod field_tests;
mod fields;
mod lex;
mod policy;
mod reason_tests;
mod scan_tests;
mod snap;
mod support;
mod toml;
mod toml_script_tests;
mod yaml;
mod yaml_tests;

use crate::fields::free_text_leaks;
use crate::lex::{Syntax, is_word_byte};
use std::fs;
use std::path::{Path, PathBuf};

/// Directories scanned recursively, relative to the repo root.
const SCANNED_DIRS: &[&str] = &["docs", "examples", "tests/fixtures", "scenarios", ".github"];

/// Directories never entered, inside scanned directories or while looking for
/// nested ones.
const SKIPPED_DIRS: &[&str] = &["target", ".git", "node_modules"];

/// The only files not scanned: binary image formats, matched by extension
/// case-insensitively. Every other file is scanned as text, invalid UTF-8
/// replaced. SVG is text and is scanned.
const BINARY_EXTENSIONS: &[&str] = &["png", "gif", "jpg", "jpeg", "webp", "ico", "avif", "bmp"];

/// `.toml` (TOML) and `.snap` (YAML and Rust `Debug`) files have their
/// unquoted keys checked wherever they are scanned (`syntax_of`). These
/// extensions have them checked only inside a fixtures, scenarios,
/// snapshots or examples directory, never under `.github/`.
const NESTED_BARE_KEY_EXTENSIONS: &[&str] = &["yaml", "yml", "js", "ts", "mjs", "json5"];
const BARE_KEY_DIRS: &[&str] = &["fixtures", "scenarios", "snapshots", "examples"];

/// Leading bytes of databases and archives, which fail the scan in every
/// scanned file, whatever its extension.
const FORBIDDEN_MAGIC: &[(&[u8], &str)] = &[
    (b"SQLite format 3\0", "SQLite database"),
    (b"\x1f\x8b", "gzip archive"),
    (b"\x28\xb5\x2f\xfd", "zstd archive"),
    (b"PK\x03\x04", "zip archive"),
    (b"PK\x05\x06", "zip archive"),
    (b"PK\x07\x08", "zip archive"),
];

/// Token prefixes flagged at a word start when followed by a word character.
const TOKEN_PREFIXES: &[&str] = &["sk-", "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"];

/// The only user name allowed after `/home/`, and the one placeholder.
const SYNTHETIC_HOME_USER: &str = "dev";
const HOME_PLACEHOLDER: &str = "<user>";

pub(crate) fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives one level below the repo root")
        .to_path_buf()
}

/// The file type of `path` itself, never of a symlink's target.
fn own_type(path: &Path) -> Option<fs::FileType> {
    fs::symlink_metadata(path).ok().map(|m| m.file_type())
}

fn is_skipped_dir(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| SKIPPED_DIRS.iter().any(|s| n == *s))
}

/// Collects every regular file below `dir`. Symlinks are neither followed nor
/// collected, and `SKIPPED_DIRS` are never entered.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    if !own_type(dir).is_some_and(|t| t.is_dir()) || is_skipped_dir(dir) {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match own_type(&path) {
            Some(t) if t.is_dir() => walk(&path, out),
            Some(t) if t.is_file() => out.push(path),
            _ => {}
        }
    }
}

/// Collects, at any depth below `dir`, every `snapshots/*.snap` file and every
/// file inside a `tests/fixtures/` or `scenarios/` directory. Symlinks are
/// never followed.
fn find_nested(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let in_tests = dir.file_name().is_some_and(|d| d == "tests");
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        match own_type(&path) {
            Some(t) if t.is_dir() => {
                if is_skipped_dir(&path) {
                    continue;
                }
                if name == "scenarios" || (in_tests && name == "fixtures") {
                    walk(&path, out);
                } else {
                    find_nested(&path, out);
                }
            }
            Some(t)
                if t.is_file()
                    && name.ends_with(".snap")
                    && dir.file_name().is_some_and(|p| p == "snapshots") =>
            {
                out.push(path);
            }
            _ => {}
        }
    }
}

pub(crate) fn scanned_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let is_file = own_type(&path).is_some_and(|t| t.is_file());
            if is_file && (name.starts_with("README") || name.ends_with(".md")) {
                files.push(path);
            }
        }
    }
    for dir in SCANNED_DIRS {
        // Every component must be a real directory, not a symlink to one.
        let mut path = root.to_path_buf();
        let real = dir.split('/').all(|c| {
            path.push(c);
            own_type(&path).is_some_and(|t| t.is_dir())
        });
        if real {
            walk(&path, &mut files);
        }
    }
    find_nested(root, &mut files);
    files.sort();
    files.dedup();
    files
}

fn has_extension_in(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.iter().any(|l| e.eq_ignore_ascii_case(l)))
}

pub(crate) fn has_email(text: &str) -> bool {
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
pub(crate) fn has_token(text: &str, prefix: &str, allowed_after: Option<&str>) -> bool {
    let bytes = text.as_bytes();
    text.match_indices(prefix).any(|(i, _)| {
        let starts_word = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        let rest = &text[i + prefix.len()..];
        let followed = rest.bytes().next().is_some_and(is_word_byte);
        let allowed = allowed_after.is_some_and(|a| rest.starts_with(a));
        starts_word && followed && !allowed
    })
}

/// A `/home/<user>` path whose user is not the synthetic `dev`. The user name
/// is the whole segment up to `/`, a quote, a backslash, whitespace or the
/// end, with trailing prose punctuation stripped (`/home/dev.` passes). The
/// placeholder `/home/<user>` passes; empty and `.` segments before the user
/// are skipped (`/home//alice`, `/home/./alice`), and a `..` segment anywhere
/// in the path is flagged (`/home/dev/../alice`).
pub(crate) fn has_real_linux_home(text: &str) -> bool {
    text.match_indices("/home/").any(|(i, m)| {
        let rest = &text[i + m.len()..];
        let end = rest
            .find(|c: char| c.is_whitespace() || "\"'`\\".contains(c))
            .unwrap_or(rest.len());
        let path = &rest[..end];
        let user = path
            .split('/')
            .find(|s| !s.is_empty() && *s != ".")
            .unwrap_or("")
            .trim_end_matches(|c: char| ".,;:!?)]}*".contains(c));
        let real_user = !user.is_empty() && user != SYNTHETIC_HOME_USER && user != HOME_PLACEHOLDER;
        real_user || path.split('/').any(|s| s == "..")
    })
}

fn violations_in(text: &str, extra: &[String], syn: Syntax) -> Vec<String> {
    let mut v = Vec::new();
    if text.contains("/Users/") {
        v.push("home path `/Users/`".to_string());
    }
    let lower = text.to_lowercase();
    if lower.contains("\\users\\") {
        v.push(r"Windows home path `\Users\`".to_string());
    }
    if has_real_linux_home(text) {
        v.push("home path `/home/<user>/` other than `/home/dev/`".to_string());
    }
    if has_email(text) {
        v.push("email address".to_string());
    }
    if text.contains("creator_user_id") || text.contains("creator_account_id") {
        v.push("creator account field".to_string());
    }
    for prefix in TOKEN_PREFIXES {
        if has_token(text, prefix, None) {
            v.push(format!("token prefix `{prefix}`"));
        }
    }
    if has_token(text, "toolu_", Some("test")) {
        v.push("tool-use id `toolu_` (use `toolu_test...`)".to_string());
    }
    for field in free_text_leaks(text, syn) {
        v.push(format!("free-text field `{field}` without a `demo:` value"));
    }
    for pattern in extra {
        if lower.contains(&pattern.to_lowercase()) {
            v.push("pattern from SWARMALADE_HYGIENE_EXTRA".to_string());
        }
    }
    v
}

pub(crate) fn violations(text: &str, extra: &[String]) -> Vec<String> {
    violations_in(text, extra, Syntax::Json)
}

pub(crate) fn extra_patterns() -> Vec<String> {
    std::env::var("SWARMALADE_HYGIENE_EXTRA")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

/// The syntax a scanned file is read with, from its path relative to the root.
fn syntax_of(rel: &Path) -> Syntax {
    let ext = rel.extension().and_then(|e| e.to_str()).unwrap_or("");
    let ext = ext.to_ascii_lowercase();
    let in_bare_dir = !rel.starts_with(".github")
        && rel
            .components()
            .any(|c| BARE_KEY_DIRS.iter().any(|d| c.as_os_str() == *d));
    let nested = in_bare_dir && NESTED_BARE_KEY_EXTENSIONS.contains(&ext.as_str());
    match ext.as_str() {
        "toml" => Syntax::Toml,
        "snap" => Syntax::Snap,
        "yaml" | "yml" if nested => Syntax::Yaml,
        _ if nested => Syntax::Script,
        _ => Syntax::Json,
    }
}

/// Scans every file of HYG-1 under `root` with the checks of HYG-2.
pub(crate) fn scan_repo(root: &Path, extra: &[String]) -> Vec<String> {
    let mut failures = Vec::new();
    for file in &scanned_files(root) {
        let rel = file.strip_prefix(root).unwrap_or(file).display();
        let Ok(bytes) = fs::read(file) else {
            failures.push(format!("{rel}: unreadable"));
            continue;
        };
        for (magic, what) in FORBIDDEN_MAGIC {
            if bytes.starts_with(magic) {
                failures.push(format!("{rel}: {what}"));
            }
        }
        if has_extension_in(file, BINARY_EXTENSIONS) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        let rel_path = file.strip_prefix(root).unwrap_or(file);
        for v in violations_in(&text, extra, syntax_of(rel_path)) {
            failures.push(format!("{rel}: {v}"));
        }
    }
    failures
}
