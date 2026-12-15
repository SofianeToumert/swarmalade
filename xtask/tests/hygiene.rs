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

use std::fs;
use std::path::{Path, PathBuf};
use unicode_segmentation::UnicodeSegmentation;

/// Keys that can carry free text, payload text or a private path, in
/// snake_case. A key matches after lower-casing and camelCase-to-snake_case
/// normalisation (`firstUserMessage`, `Title`). A non-empty string value must
/// start with `demo:`. An object or array value is a payload container
/// (`PAYLOAD_CONTAINERS`).
const FREE_TEXT_FIELDS: &[&str] = &[
    "title",
    "description",
    "task_description",
    "task_subject",
    "summary",
    "message",
    "name",
    "preview",
    "first_user_message",
    "prompt",
    "content",
    "text",
    "tool_input",
    "tool_response",
    "command",
    "error",
    "transcript_path",
    "last_assistant_message",
    "stdout",
    "stderr",
    "old_string",
    "new_string",
    "pattern",
    "query",
    "url",
    "output",
    "mcp_server",
];

/// Keys whose string value, outside a payload container, must be one of a
/// closed set of provider codes or, like a free-text value, empty or `demo:`
/// (HYG-2). Claude `reason`: the `Interrupt` set (privacy.md CLH-14) and the
/// `SessionEnd` values the fixtures hold; `PermissionDenied` `reason` is free
/// text (CLH-15). Inside a payload container the key is an ordinary leaf.
const CLOSED_SET_FIELDS: &[(&str, &[&str])] = &[(
    "reason",
    &[
        "stop",
        "permission_denied",
        "rewind",
        "other",
        "prompt_input_exit",
    ],
)];

fn closed_set_member(key: &str, value: &[u8]) -> bool {
    CLOSED_SET_FIELDS
        .iter()
        .any(|(k, set)| *k == key && set.iter().any(|v| v.as_bytes() == value))
}

/// Keys whose object or array value, like that of every `FREE_TEXT_FIELDS`
/// key, is a payload container: every string leaf at any depth must be empty
/// or `demo:` unless its own key is a `STRUCTURAL_LEAF_KEYS` key. A string
/// value of `payload`, `arguments` or `input` must be `demo:`, or escaped JSON
/// that fills the string and passes the same walk.
const PAYLOAD_CONTAINERS: &[&str] = &[
    "tool_input",
    "tool_response",
    "payload",
    "content",
    "arguments",
    "input",
    "output",
    "permission_suggestions",
];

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

fn repo_root() -> PathBuf {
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

fn scanned_files(root: &Path) -> Vec<PathBuf> {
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

/// Lower-cases a key and turns camelCase and kebab-case into snake_case:
/// `firstUserMessage` and `first-user-message` become `first_user_message`,
/// `TITLE` becomes `title`.
fn normalize_key(key: &str) -> String {
    let folded = key.to_ascii_lowercase().replace('-', "_");
    if FREE_TEXT_FIELDS.contains(&folded.as_str())
        || PAYLOAD_CONTAINERS.contains(&folded.as_str())
        || is_structural_leaf_key(&folded)
    {
        return folded;
    }
    let mut out = String::with_capacity(key.len() + 4);
    let mut prev_lower = false;
    for c in key.chars() {
        if c == '-' {
            out.push('_');
            prev_lower = false;
        } else if c.is_ascii_uppercase() {
            if prev_lower {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
            prev_lower = false;
        } else {
            out.push(c);
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
    }
    out
}

fn is_key_byte(b: u8) -> bool {
    is_word_byte(b) || b == b'-'
}

fn backslashes_before(b: &[u8], i: usize) -> usize {
    b[..i].iter().rev().take_while(|&&c| c == b'\\').count()
}

/// The nesting depth of the `"` at `i`: 0 for a plain JSON quote, 1 for a
/// quote escaped once inside a JSON string (`\"`), `None` for anything else.
fn quote_depth(b: &[u8], i: usize) -> Option<u8> {
    match backslashes_before(b, i) {
        k if k.is_multiple_of(2) => Some(0),
        k if k % 4 == 1 => Some(1),
        _ => None,
    }
}

/// How a file's keys and values are written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Syntax {
    /// Quoted JSON keys only.
    Json,
    /// Also unquoted `key = "..."` and `key: "..."` pairs, single-quoted and
    /// triple-quoted strings.
    Toml,
    /// Also unquoted `key: '...'` pairs and single-quoted strings (JS, TS).
    Script,
    /// Also unquoted `key: ...` pairs, plain and block YAML scalars, YAML
    /// block and flow containers, and Rust `Debug` wrappers (YAML fixtures).
    Yaml,
    /// `Yaml`, plus the ratatui `Buffer` exemption (`.snap`).
    Snap,
}

impl Syntax {
    fn bare_keys(self) -> bool {
        self != Syntax::Json
    }

    fn yaml(self) -> bool {
        matches!(self, Syntax::Yaml | Syntax::Snap)
    }
}

/// A string literal: its content (after TOML's trimming) is `b[start..end]`,
/// and `next` is the index just past its closing delimiter.
struct Str {
    start: usize,
    end: usize,
    next: usize,
    /// A plain double-quoted, single-line string at depth 0.
    plain_double: bool,
}

impl Str {
    /// Empty, or `demo:` vocabulary.
    fn synthetic(&self, b: &[u8]) -> bool {
        self.start >= self.end || b[self.start..self.end].starts_with(b"demo:")
    }
}

/// The string literal opening at `p`, at `depth`. At depth 1 a string opens
/// with `\"` and closes at the next quote escaped once; a plain quote there
/// ends the enclosing string. Outside JSON, single quotes open strings too,
/// in scripts backtick template literals do (closing at an unescaped backtick),
/// and TOML triple-quoted strings drop a newline right after the opening
/// delimiter and, in `"""`, a line-ending backslash with the whitespace after it.
fn read_string(b: &[u8], p: usize, depth: u8, syn: Syntax) -> Option<Str> {
    if depth == 1 {
        if b.get(p) != Some(&b'\\') || b.get(p + 1) != Some(&b'"') {
            return None;
        }
        let start = p + 2;
        for m in start..b.len() {
            if b[m] == b'"' {
                let k = backslashes_before(b, m);
                if k % 4 == 1 {
                    return Some(Str {
                        start,
                        end: m - 1,
                        next: m + 1,
                        plain_double: false,
                    });
                }
                if k.is_multiple_of(2) {
                    return Some(Str {
                        start,
                        end: m,
                        next: m,
                        plain_double: false,
                    });
                }
            }
        }
        return Some(Str {
            start,
            end: b.len(),
            next: b.len(),
            plain_double: false,
        });
    }
    let q = *b.get(p)?;
    let opens =
        q == b'"' || (syn.bare_keys() && q == b'\'') || (syn == Syntax::Script && q == b'`');
    if !opens {
        return None;
    }
    let closes = |m: usize| b[m] == q && (q == b'\'' || backslashes_before(b, m).is_multiple_of(2));
    if syn == Syntax::Toml && b[p..].starts_with(&[q; 3]) {
        let mut c = p + 3;
        if b[c..].starts_with(b"\r\n") {
            c += 2;
        } else if b.get(c) == Some(&b'\n') {
            c += 1;
        }
        let close = (c..b.len())
            .find(|&m| b[m..].starts_with(&[q; 3]) && closes(m))
            .unwrap_or(b.len());
        let mut start = c;
        while q == b'"'
            && b.get(start) == Some(&b'\\')
            && b.get(start + 1).is_some_and(|w| w.is_ascii_whitespace())
        {
            start = skip_ws(b, start + 1);
        }
        let next = (close + 3).min(b.len());
        return Some(Str {
            start: start.min(close),
            end: close,
            next,
            plain_double: false,
        });
    }
    let start = p + 1;
    let mut end = start;
    while end < b.len() {
        if closes(end) {
            if syn.yaml() && q == b'\'' && b.get(end + 1) == Some(&q) {
                end += 2;
                continue;
            }
            break;
        }
        end += 1;
    }
    let next = (end + 1).min(b.len());
    Some(Str {
        start,
        end,
        next,
        plain_double: q == b'"',
    })
}

fn whitespace_len(b: &[u8], p: usize) -> usize {
    match b.get(p) {
        Some(c) if c.is_ascii() => usize::from(c.is_ascii_whitespace() || *c == 11),
        Some(_) => (2..=3)
            .find(|&n| {
                b.get(p..p + n)
                    .and_then(|bytes| std::str::from_utf8(bytes).ok())
                    .is_some_and(|s| s.chars().all(char::is_whitespace))
            })
            .unwrap_or(0),
        None => 0,
    }
}

fn skip_ws(b: &[u8], mut p: usize) -> usize {
    loop {
        let n = whitespace_len(b, p);
        if n == 0 {
            return p;
        }
        p += n;
    }
}

fn skip_encoded_ws(b: &[u8], mut p: usize) -> usize {
    loop {
        p = skip_ws(b, p);
        if b.get(p) != Some(&b'\\') || !matches!(b.get(p + 1), Some(b'n' | b'r' | b't')) {
            return p;
        }
        p += 2;
    }
}

/// The index past a script comment opening at `p` (`//` to the end of its
/// line, `/*` to the next `*/` or the end of the text), if one opens there.
fn script_comment_end(b: &[u8], p: usize) -> Option<usize> {
    let rest = b.get(p..)?;
    if rest.starts_with(b"//") {
        return Some(line_end(b, p));
    }
    if !rest.starts_with(b"/*") {
        return None;
    }
    let close = b[p + 2..].windows(2).position(|w| w == b"*/");
    Some(close.map_or(b.len(), |n| p + 2 + n + 2))
}

/// `skip_ws`, also skipping script comments in `Syntax::Script`.
fn skip_gap(b: &[u8], mut p: usize, syn: Syntax) -> usize {
    loop {
        p = skip_ws(b, p);
        match script_comment_end(b, p).filter(|_| syn == Syntax::Script) {
            Some(end) => p = end,
            None => return p,
        }
    }
}

/// Whether a quote at `p` inside a YAML flow container opens a quoted scalar:
/// only at the start of a scalar (after `[`, `{`, `(`, `,`, `:`, a line start
/// or the start of the text, blanks skipped). Elsewhere (`it's`) it is part of
/// a plain scalar.
fn yaml_quote_opens(b: &[u8], p: usize) -> bool {
    let prefix = &b[..p];
    let mut i = p;
    while i > 0 {
        let c = prefix[i - 1];
        if c == b'\n' || b"[{(,:".contains(&c) {
            return true;
        }
        if c.is_ascii() {
            if !c.is_ascii_whitespace() {
                return false;
            }
            i -= 1;
        } else {
            let Some(start) = (i.saturating_sub(3)..i).find(|&j| j + whitespace_len(b, j) == i)
            else {
                return false;
            };
            i = start;
        }
    }
    true
}

fn skip_blanks(b: &[u8], mut p: usize) -> usize {
    while !matches!(b.get(p), None | Some(b'\r' | b'\n')) {
        let n = whitespace_len(b, p);
        if n == 0 {
            break;
        }
        p += n;
    }
    p
}

fn ident_end(b: &[u8], p: usize) -> usize {
    let mut j = p;
    while j < b.len() && is_key_byte(b[j]) {
        j += 1;
    }
    j
}

/// The backtick of a tagged template literal whose tag (an identifier or a
/// member chain such as `String.raw`) starts at `p`, if one starts there.
fn script_tag_end(b: &[u8], p: usize) -> Option<usize> {
    let ident = |p: usize| {
        let starts = b
            .get(p)
            .is_some_and(|&c| c.is_ascii_alphabetic() || c == b'_' || c == b'$');
        starts.then(|| {
            (p..b.len())
                .find(|&m| !(is_word_byte(b[m]) || b[m] == b'$'))
                .unwrap_or(b.len())
        })
    };
    let mut j = ident(p)?;
    while b.get(j) == Some(&b'.') {
        j = ident(j + 1)?;
    }
    let j = skip_ws(b, j);
    (b.get(j) == Some(&b'`')).then_some(j)
}

/// Skips Rust `Debug` wrappers before a value: `Some(`, any `Ident(`, and the
/// name of a struct (`Ident {`, stopping at the brace), with the whitespace
/// around them. In scripts, also skips the tag of a tagged template literal
/// (`dedent`, `String.raw`), stopping at the backtick.
fn skip_wrappers(b: &[u8], mut p: usize, syn: Syntax) -> usize {
    loop {
        p = skip_ws(b, p);
        if let Some(tick) = script_tag_end(b, p).filter(|_| syn == Syntax::Script) {
            return tick;
        }
        if syn == Syntax::Json || !b.get(p).is_some_and(u8::is_ascii_alphabetic) {
            return p;
        }
        let k = skip_ws(b, ident_end(b, p));
        match b.get(k) {
            Some(b'(') => p = k + 1,
            Some(b'{') => return k,
            _ => return p,
        }
    }
}

/// Whether the separator after a key (`:`, or `=` in TOML) follows `after`,
/// past whitespace and, in scripts, comments. Returns the index past it.
fn separator(b: &[u8], after: usize, syn: Syntax) -> Option<usize> {
    let p = skip_gap(b, after, syn);
    match b.get(p) {
        Some(b':') if b.get(p + 1) != Some(&b':') => Some(p + 1),
        Some(b'=') if syn == Syntax::Toml => Some(p + 1),
        _ => None,
    }
}

fn key_separator(b: &[u8], after: usize, depth: u8, syn: Syntax) -> Option<usize> {
    if depth == 1 {
        separator(b, skip_encoded_ws(b, after), Syntax::Json).map(|p| skip_encoded_ws(b, p))
    } else {
        separator(b, after, syn)
    }
}

/// Keys whose string leaves inside a payload container are structure, not
/// free text (HYG-2). Keys ending `_id` count too. `name` is not one: it can
/// hold free text.
const STRUCTURAL_LEAF_KEYS: &[&str] = &[
    "type",
    "kind",
    "role",
    "status",
    "id",
    "ts",
    "timestamp",
    "tool_name",
    "subagent_type",
    "agent_type",
    "hook_event_name",
    "cwd",
];

fn is_structural_leaf_key(key: &str) -> bool {
    STRUCTURAL_LEAF_KEYS.contains(&key) || key.ends_with("_id")
}

/// Whether a member key inside a payload container (its raw text) could hold
/// free text: it must be identifier-like (an ASCII letter or `_`, then letters,
/// digits, `_` or `-`) or `demo:` vocabulary. A container keyed by user text,
/// such as AskUserQuestion `answers` keyed by the question, fails (HYG-2).
fn member_key_leaks(raw: &[u8]) -> bool {
    let ident = raw
        .first()
        .is_some_and(|&c| c.is_ascii_alphabetic() || c == b'_')
        && raw.iter().all(|&c| is_key_byte(c));
    !(ident || raw.starts_with(b"demo:"))
}

/// Whether a JSON scalar token (outside a string) is a literal, a number or a
/// `...` placeholder, not hidden text.
fn is_json_scalar(token: &[u8]) -> bool {
    let t = String::from_utf8_lossy(token);
    matches!(&*t, "true" | "false" | "null")
        || t.parse::<f64>().is_ok()
        || t.chars().all(|c| c == '.' || c == '…')
}

/// Only a container-only member may encode a complete JSON object or array.
fn string_leaks(b: &[u8], s: &Str, key: &str) -> bool {
    if s.next == s.end {
        return true;
    }
    if s.synthetic(b) || is_structural_leaf_key(key) {
        return false;
    }
    if !s.plain_double || !matches!(key, "payload" | "arguments" | "input") {
        return true;
    }
    let body = &b[s.start..s.end];
    let start = skip_encoded_ws(body, 0);
    if !matches!(body.get(start), Some(b'{' | b'[')) {
        return true;
    }
    let (leaks, end) = container_leaks(body, start, 1, Syntax::Json, key);
    leaks || skip_encoded_ws(body, end) != body.len()
}

struct Frame {
    close: u8,
    key: Option<String>,
}

/// Walks the container (`{`, `[` or a `Debug` `(`) at `p` and returns whether
/// a string leaf at any depth is neither empty nor `demo:` vocabulary while
/// its key (the nearest enclosing member key, else `outer`) is not a
/// structural leaf key; and the index just past the container, or past the
/// first leak. In JSON, a bare token that is not a literal or
/// a number counts as a leak. In YAML a plain scalar is a string leaf too
/// (`yaml_flow_scalar_leaks`); a quote opens a YAML string only at the start
/// of a scalar, and a `,` ends a YAML flow entry, so the next entry inherits
/// no `key: value` key. Comments are skipped: in TOML from any `#` outside a
/// string, in YAML from a `#` after whitespace, to the end of the line, and in
/// scripts `//` to the end of the line and `/* ... */`. TOML keys are key paths (`a."b".c`), named by their last segment.
fn container_leaks(b: &[u8], p: usize, depth: u8, syn: Syntax, outer: &str) -> (bool, usize) {
    container_walk(b, p, depth, syn, outer, true)
}

/// `container_leaks`, going on to the container's end after a leak unless
/// `stop_at_leak`.
fn container_walk(
    b: &[u8],
    mut p: usize,
    depth: u8,
    syn: Syntax,
    outer: &str,
    stop_at_leak: bool,
) -> (bool, usize) {
    let mut frames: Vec<Frame> = Vec::new();
    let mut leaked = false;
    // Before this index, inside a one-line TOML key path with no separator
    // after it: its suffixes have none either.
    let mut no_key_before = 0;
    let leaf_key = |frames: &[Frame]| {
        frames
            .iter()
            .rev()
            .find_map(|f| f.key.clone())
            .unwrap_or_else(|| outer.to_string())
    };
    while p < b.len() {
        p = if depth == 1 {
            skip_encoded_ws(b, p)
        } else {
            skip_ws(b, p)
        };
        if p == b.len() {
            break;
        }
        let comment = (syn == Syntax::Toml && b[p] == b'#') || (syn.yaml() && yaml_comment(b, p));
        if comment {
            p = line_end(b, p);
            continue;
        }
        if let Some(end) = script_comment_end(b, p).filter(|_| syn == Syntax::Script) {
            p = end;
            continue;
        }
        match b[p] {
            b'(' if syn.yaml() && !debug_paren(b, p) => {}
            b'{' | b'[' | b'(' => {
                if b[p] == b'(' && syn == Syntax::Json {
                    return (true, p);
                }
                let close = match b[p] {
                    b'{' => b'}',
                    b'[' => b']',
                    _ => b')',
                };
                frames.push(Frame { close, key: None });
                p += 1;
                continue;
            }
            b'}' | b']' | b')'
                if b[p] != b')'
                    || !syn.yaml()
                    || frames.last().is_some_and(|f| f.close == b')') =>
            {
                if frames.pop().is_none_or(|f| f.close != b[p]) {
                    return (true, p + 1);
                }
                p += 1;
                if frames.is_empty() {
                    return (leaked, p);
                }
                continue;
            }
            b'"' if depth == 1 => return (true, p),
            b',' if syn.yaml() => {
                // A flow entry ends: the next one inherits no `key: value`
                // key, its leaves being checked under a non-structural key.
                if let Some(level @ Some(_)) = frames.last_mut().map(|f| &mut f.key) {
                    *level = Some(String::new());
                }
                p += 1;
                continue;
            }
            c if c.is_ascii_whitespace() || c == b',' || c == b':' || c == b'=' => {
                p += 1;
                continue;
            }
            b'\\' if depth == 1 && b.get(p + 1) != Some(&b'"') => return (true, p),
            _ => {}
        }
        if syn == Syntax::Toml && p >= no_key_before {
            let (segments, end) = toml_key_path(b, p);
            if let (Some(last), Some(after)) = (segments.last(), separator(b, end, syn)) {
                if segments.iter().any(|k| member_key_leaks(k.as_bytes())) {
                    if stop_at_leak {
                        return (true, after);
                    }
                    leaked = true;
                }
                if let Some(level) = frames.last_mut().map(|f| &mut f.key) {
                    *level = Some(normalize_key(last));
                }
                p = after;
                continue;
            }
            if !b[p..end].contains(&b'\n') {
                no_key_before = end;
            }
        }
        let quote_opens = !syn.yaml() || yaml_quote_opens(b, p);
        if let Some(s) = read_string(b, p, depth, syn).filter(|_| quote_opens) {
            if s.next == s.end {
                return (true, s.next); // the enclosing string ends
            }
            if let Some(after) = key_separator(b, s.next, depth, syn) {
                if member_key_leaks(&b[s.start..s.end]) {
                    if stop_at_leak {
                        return (true, s.next);
                    }
                    leaked = true;
                }
                let key = normalize_key(&String::from_utf8_lossy(&b[s.start..s.end]));
                if let Some(level) = frames.last_mut().map(|f| &mut f.key) {
                    *level = Some(key);
                }
                p = after;
            } else {
                let key = leaf_key(&frames);
                let direct = frames.last().is_some_and(|f| f.key.is_some());
                if string_leaks(
                    b,
                    &s,
                    if direct || is_structural_leaf_key(&key) {
                        &key
                    } else {
                        ""
                    },
                ) {
                    if stop_at_leak {
                        return (true, s.next);
                    }
                    leaked = true;
                }
                p = s.next;
            }
            continue;
        }
        // A bare token: a key in bare-key syntaxes, else a scalar.
        if syn.yaml() && b[p..].starts_with(b"demo:") {
            // A plain `demo:` scalar, up to the end of its flow entry.
            p = (p..b.len())
                .find(|&m| {
                    b",]}\n".contains(&b[m])
                        || yaml_comment(b, m)
                        || (b[m] == b')' && frames.last().is_some_and(|f| f.close == b')'))
                })
                .unwrap_or(b.len());
            continue;
        }
        // A token ends at a delimiter; in YAML a quote inside a plain scalar
        // does not end it, and in scripts a comment or a backtick does (a
        // template tag such as `dedent`, the template being read as a leaf).
        let ends_token = |m: usize| {
            let c = b[m];
            whitespace_len(b, m) > 0
                || (syn == Syntax::Toml && c == b'#')
                || b",:={}[]\\".contains(&c)
                || (c == b'(' && (!syn.yaml() || debug_paren(b, m)))
                || (c == b')' && (!syn.yaml() || frames.last().is_some_and(|f| f.close == b')')))
                || (b"\"'".contains(&c) && !syn.yaml())
                || (syn == Syntax::Script && c == b'`')
                || (syn == Syntax::Script && m > p && script_comment_end(b, m).is_some())
        };
        let mut j = p;
        while j < b.len() && !ends_token(j) {
            j += 1;
        }
        let j = j.max(p + 1);
        if syn.bare_keys()
            && is_key_byte(b[p])
            && let Some(after) = separator(b, j, syn)
        {
            if member_key_leaks(&b[p..j]) {
                if stop_at_leak {
                    return (true, j);
                }
                leaked = true;
            }
            if let Some(level) = frames.last_mut().map(|f| &mut f.key) {
                *level = Some(normalize_key(&String::from_utf8_lossy(&b[p..j])));
            }
            p = after;
            continue;
        }
        let leaks = match syn {
            Syntax::Json => !is_json_scalar(&b[p..j]),
            _ if syn.yaml() => {
                yaml_flow_scalar_leaks(b, p, j) && !is_structural_leaf_key(&leaf_key(&frames))
            }
            _ => false,
        };
        if leaks {
            if stop_at_leak {
                return (true, j);
            }
            leaked = true;
        }
        p = j;
    }
    (true, b.len())
}

/// A Debug tuple opens after an identifier. Parentheses in a YAML
/// plain scalar have no structural meaning.
fn debug_paren(b: &[u8], p: usize) -> bool {
    let mut end = p;
    while end > 0 && b[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    let mut start = end;
    while start > 0 && is_word_byte(b[start - 1]) {
        start -= 1;
    }
    if start == end || !b[start].is_ascii_alphabetic() || !yaml_quote_opens(b, start) {
        return false;
    }
    // A close from a later field (e.g. "a(b, body: Some(...)") is unrelated.
    let arg = skip_ws(b, p + 1);
    matches!(b.get(arg), Some(b'"' | b'\'' | b'{' | b'['))
        || b[arg..]
            .iter()
            .find(|c| b"(),]}".contains(c))
            .is_some_and(|c| matches!(c, b'(' | b')'))
        || b[start].is_ascii_uppercase()
}

fn yaml_comment(b: &[u8], p: usize) -> bool {
    b[p] == b'#' && (p == 0 || b[p - 1].is_ascii_whitespace())
}

/// Whether the bare token `b[p..j]` inside a YAML flow container is a plain
/// scalar that is free text. Literals, numbers and `...` pass, and so does what
/// Rust `Debug` prints bare: a name before `(` or `{`, and a whole entry that
/// is one identifier starting with an upper-case letter (`None`, `Reset`).
fn yaml_flow_scalar_leaks(b: &[u8], p: usize, j: usize) -> bool {
    let token = &b[p..j];
    let next = skip_ws(b, j);
    if b.get(next) == Some(&b'{') || (b.get(next) == Some(&b'(') && debug_paren(b, next)) {
        return false;
    }
    if is_json_scalar(token) || token == b"~" {
        return false;
    }
    let ends_entry = b
        .get(skip_blanks(b, j))
        .is_none_or(|c| b",]})\r\n".contains(c));
    let starts_entry = b[..p]
        .iter()
        .rev()
        .find(|&&c| c != b' ' && c != b'\t')
        .is_none_or(|c| b"[{(,:\n".contains(c));
    let identifier = token[0].is_ascii_uppercase() && token.iter().all(|&c| is_word_byte(c));
    !(identifier && starts_entry && ends_entry)
}

/// The end of the line holding `p` (its `\n`, or the end of the text).
fn line_end(b: &[u8], p: usize) -> usize {
    b[p.min(b.len())..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(b.len(), |n| p + n)
}

/// A YAML mapping key at `p` (bare or quoted) followed by `:` and a blank or
/// the end of the line: the normalised key, the index past the `:` and
/// whether the raw key could hold free text (`member_key_leaks`).
fn yaml_key_at(b: &[u8], p: usize, syn: Syntax) -> Option<(String, usize, bool)> {
    let (key, end) = match read_string(b, p, 0, syn) {
        Some(s) => (&b[s.start..s.end], s.next),
        None => {
            let j = ident_end(b, p);
            (&b[p..j], j)
        }
    };
    let end = skip_blanks(b, end);
    if key.is_empty() || b.get(end) != Some(&b':') {
        return None;
    }
    (end + 1 == b.len() || whitespace_len(b, end + 1) > 0).then(|| {
        (
            normalize_key(&String::from_utf8_lossy(key)),
            end + 1,
            member_key_leaks(key),
        )
    })
}

/// A YAML block-style container (a nested mapping or sequence) under the key
/// `outer` at column `key_col`, from `p`, the start of the next line. Its lines
/// are those indented deeper than the key, and `- ` items at the key's column.
/// Every leaf follows the payload-container rule, its key being the nearest
/// enclosing mapping key, else `outer`.
fn yaml_block_container_leaks(
    b: &[u8],
    mut p: usize,
    key_col: usize,
    syn: Syntax,
    outer: &str,
) -> bool {
    // The open mapping keys, with their columns.
    let mut scopes: Vec<(usize, String)> = vec![(key_col, outer.to_string())];
    while p < b.len() {
        let end = line_end(b, p);
        let next = (end + 1).min(b.len());
        let first = (p..end).find(|&m| b[m] != b' ').unwrap_or(end);
        let ind = first - p;
        if b[first..end].iter().all(u8::is_ascii_whitespace) || b[first] == b'#' {
            p = next;
            continue;
        }
        let is_item = |q: usize| b[q] == b'-' && b.get(q + 1).is_none_or(u8::is_ascii_whitespace);
        let item = is_item(first);
        while scopes
            .last()
            .is_some_and(|&(c, _)| !(ind > c || (ind == c && item)))
        {
            scopes.pop();
        }
        let Some((_, enclosing)) = scopes.last() else {
            return false;
        };
        let mut q = first;
        while q < end && is_item(q) {
            q = skip_blanks(b, q + 1);
        }
        if q >= end || b[q] == b'\r' || b[q] == b'#' || b[q..].starts_with(b"demo:") {
            p = next;
            continue;
        }
        let col = q - p;
        let (key, value) = match yaml_key_at(b, q, syn) {
            Some((_, _, true)) => return true,
            Some((k, after, false)) => (Some(k), skip_blanks(b, after)),
            None => (None, q),
        };
        let leaf = key.clone().unwrap_or_else(|| enclosing.clone());
        match b.get(value) {
            None | Some(b'\n' | b'\r' | b'#') => {
                if let Some(k) = key {
                    scopes.push((col, k));
                }
            }
            Some(b'|' | b'>') => {
                let (leaks, end) =
                    yaml_block_scalar(b, value, if key.is_some() { col } else { ind });
                if leaks && !is_structural_leaf_key(&leaf) {
                    return true;
                }
                p = end;
                continue;
            }
            Some(b'{' | b'[') => {
                let (leaks, end) = container_leaks(b, value, 0, syn, &leaf);
                if leaks {
                    return true;
                }
                p = (line_end(b, end) + 1).min(b.len());
                continue;
            }
            _ => {
                if let Some(s) = read_string(b, value, 0, syn) {
                    if string_leaks(
                        b,
                        &s,
                        if key.is_some() || is_structural_leaf_key(&leaf) {
                            &leaf
                        } else {
                            ""
                        },
                    ) {
                        return true;
                    }
                    p = (line_end(b, s.next) + 1).min(b.len());
                    continue;
                }
                if !is_structural_leaf_key(&leaf) && yaml_plain_leaks(b, value, false, false) {
                    return true;
                }
            }
        }
        p = next;
    }
    false
}

/// A YAML block scalar (`|` or `>`) at `p`: its first non-blank line must be
/// `demo:` vocabulary.
fn yaml_block_scalar(b: &[u8], p: usize, col: usize) -> (bool, usize) {
    let mut line = (line_end(b, p) + 1).min(b.len());
    let mut first = None;
    while line < b.len() {
        let end = line_end(b, line);
        let start = skip_blanks(b, line);
        if start < end && b[start] != b'\r' {
            if start - line <= col {
                break;
            }
            first.get_or_insert(!b[start..end].starts_with(b"demo:"));
        }
        line = (end + 1).min(b.len());
    }
    (first.unwrap_or(false), line)
}

/// A YAML scalar ends before a comment or the next flow or Debug field.
fn yaml_plain_leaks(b: &[u8], p: usize, flow: bool, wrapped: bool) -> bool {
    let v = yaml_plain_value(b, p, flow, wrapped);
    let literal = matches!(
        v.to_ascii_lowercase().as_str(),
        "" | "null" | "~" | "true" | "false" | "none"
    ) || v.parse::<f64>().is_ok();
    !(literal || v.starts_with("demo:"))
}

/// The YAML plain scalar at `p`, trimmed.
fn yaml_plain_value(b: &[u8], p: usize, flow: bool, wrapped: bool) -> String {
    let end = (p..b.len())
        .find(|&m| {
            b[m] == b'\n'
                || (flow && b",]}".contains(&b[m]))
                || (wrapped && b[m] == b')')
                || yaml_comment(b, m)
        })
        .unwrap_or(b.len());
    let text = String::from_utf8_lossy(&b[p..end]);
    text.trim().trim_end_matches(',').trim_end().to_string()
}

/// Whether the value after the key `key`, which starts at `start` and ends at
/// `after`, leaks free text. A string must be empty or `demo:`. An object or
/// array value (a payload container) is walked at every depth
/// (`container_leaks`, or `yaml_block_container_leaks` for a YAML block). A
/// string value of a container-only key (`payload`, `arguments`, `input`) may
/// instead be escaped JSON, walked the same way, that fills the whole string.
fn value_leaks(
    b: &[u8],
    start: usize,
    after: usize,
    depth: u8,
    syn: Syntax,
    key: &str,
    flow: bool,
) -> bool {
    let Some(mut p) = key_separator(b, after, depth, syn) else {
        return false;
    };
    if syn.yaml() && depth == 0 {
        p = skip_blanks(b, p);
        let line = b[..start]
            .iter()
            .rposition(|&c| c == b'\n')
            .map_or(0, |n| n + 1);
        match b.get(p) {
            None | Some(b'\n' | b'\r' | b'#') => {
                let next = (line_end(b, p) + 1).min(b.len());
                return yaml_block_container_leaks(b, next, start - line, syn, key);
            }
            Some(b'|' | b'>') => return yaml_block_scalar(b, p, start - line).0,
            _ => {}
        }
    }
    let raw = skip_gap(b, p, syn);
    let p = skip_wrappers(b, raw, if depth == 1 { Syntax::Json } else { syn });
    let inner = if depth == 1 { Syntax::Json } else { syn };
    if let Some(s) = read_string(b, p, depth, inner) {
        let closed = s.next != s.end && closed_set_member(key, &b[s.start..s.end]);
        return !closed && string_leaks(b, &s, key);
    }
    match b.get(p) {
        Some(b'{' | b'[' | b'(') => container_leaks(b, p, depth, inner, key).0,
        Some(_) if syn.yaml() && depth == 0 => {
            !closed_set_member(key, yaml_plain_value(b, p, flow, p != raw).as_bytes())
                && yaml_plain_leaks(b, p, flow, p != raw)
        }
        _ => false, // null, numbers, booleans
    }
}

/// The normalised key if it is a free-text key, a payload container or a
/// closed-set key.
fn checked_key(key: &str) -> Option<String> {
    let key = normalize_key(key);
    let listed = FREE_TEXT_FIELDS.contains(&key.as_str())
        || PAYLOAD_CONTAINERS.contains(&key.as_str())
        || CLOSED_SET_FIELDS.iter().any(|(k, _)| *k == key);
    listed.then_some(key)
}

/// Returns the checked keys (normalised) whose value leaks free text. Checks
/// quoted JSON keys and JSON keys escaped once inside a string
/// (`\"command\":\"...\"`). Outside JSON, also checks unquoted keys (`Syntax`).
fn free_text_leaks(text: &str, syn: Syntax) -> Vec<String> {
    // A byte order mark (U+FEFF) is invisible: it shifts no key's column.
    let text = text.replace('\u{feff}', "");
    let text = text.as_str();
    let b = text.as_bytes();
    let mut found = Vec::new();
    // Quoted JSON keys are checked even outside normal field positions.
    // Record their YAML flow context during the lexical pass.
    let mut flow_quotes = Vec::new();
    if syn.bare_keys() {
        bare_fields(b, syn, &mut found, &mut flow_quotes);
    }
    for (i, _) in text.match_indices('"') {
        let Some(depth) = quote_depth(b, i) else {
            continue;
        };
        let start = i + 1;
        let j = ident_end(b, start);
        if j == start {
            continue;
        }
        let mut q = j;
        while q < b.len() && b[q] == b'\\' {
            q += 1;
        }
        if b.get(q) != Some(&b'"') || q - j != usize::from(depth) {
            continue;
        }
        let Some(key) = checked_key(&text[start..j]) else {
            continue;
        };
        if value_leaks(
            b,
            i,
            q + 1,
            depth,
            syn,
            &key,
            flow_quotes.binary_search(&i).is_ok(),
        ) {
            found.push(key);
        }
    }
    if syn == Syntax::Toml {
        found.extend(toml_table_leaks(b));
    }
    found
}

/// The index past `lit` after whitespace at `p`.
fn lit(b: &[u8], p: usize, lit: &[u8]) -> Option<usize> {
    let p = skip_ws(b, p);
    b[p..].starts_with(lit).then_some(p + lit.len())
}

/// The `Rect` field `name: N` after whitespace at `p`: `N` and the index past it.
fn rect_field(b: &[u8], p: usize, name: &[u8]) -> Option<(usize, usize)> {
    let p = skip_ws(b, lit(b, p, name)?);
    let n = b[p..].iter().take_while(|c| c.is_ascii_digit()).count();
    let v = std::str::from_utf8(&b[p..p + n])
        .ok()?
        .parse::<u16>()
        .ok()?;
    Some((usize::from(v), p + n))
}

/// Whether the `content` key at `i` is the field of a ratatui `Buffer` as
/// `Buffer`'s `Debug` prints it, and nothing else: `Buffer {`, then
/// `area: Rect { x: N, y: N, width: W, height: H },`, then `content: [` holding
/// exactly `H` single-line quoted rows, each followed by `,`, then `],` and
/// `styles: [`. A row holds `W` characters, or fewer when ratatui's
/// `// hidden by multi-width symbols` comment follows it (wide glyphs). Its
/// rows are rendered cells, exempt in `.snap` files (HYG-2).
fn ratatui_buffer_content(b: &[u8], i: usize) -> bool {
    let Some(open) = b[..i].windows(8).rposition(|w| w == b"Buffer {") else {
        return false;
    };
    if open > 0 && is_word_byte(b[open - 1]) {
        return false;
    }
    let shape = || -> Option<()> {
        let p = lit(b, lit(b, open, b"Buffer {")?, b"area: Rect {")?;
        let (_, p) = rect_field(b, p, b"x:")?;
        let (_, p) = rect_field(b, lit(b, p, b",")?, b"y:")?;
        let (width, p) = rect_field(b, lit(b, p, b",")?, b"width:")?;
        let (height, p) = rect_field(b, lit(b, p, b",")?, b"height:")?;
        let p = lit(b, lit(b, p, b"}")?, b",")?;
        if skip_ws(b, p) != i || width == 0 || height == 0 {
            return None;
        }
        let mut p = lit(b, lit(b, i, b"content:")?, b"[")?;
        for _ in 0..height {
            let q = skip_ws(b, p);
            if b.get(q) != Some(&b'"') {
                return None;
            }
            let close = q + 1 + b[q + 1..].iter().position(|&c| c == b'"' || c == b'\n')?;
            if b[close] != b'"' {
                return None;
            }
            let row = std::str::from_utf8(&b[q + 1..close]).ok()?;
            let cells = row.chars().count();
            (row.graphemes(true).count() == cells).then_some(())?;
            p = lit(b, close + 1, b",")?;
            let c = skip_blanks(b, p);
            if b[c..].starts_with(b"// hidden by multi-width symbols: ") {
                p = line_end(b, c);
                (cells < width).then_some(())?;
            } else {
                (cells == width).then_some(())?;
            }
        }
        lit(b, lit(b, lit(b, p, b"],")?, b"styles:")?, b"[").map(|_| ())
    };
    shape().is_some()
}

/// A TOML key path at `p` (`a.b`, `"a"."b"`): its raw segments and the index
/// past it. An unclosed quoted segment ends the path before it.
fn toml_key_path(b: &[u8], mut p: usize) -> (Vec<String>, usize) {
    let mut segments = Vec::new();
    loop {
        p = skip_blanks(b, p);
        let (segment, end) = match read_string(b, p, 0, Syntax::Toml) {
            Some(s) if s.end == b.len() => break,
            Some(s) => (&b[s.start..s.end], s.next),
            None => {
                let j = ident_end(b, p);
                if j == p {
                    break;
                }
                (&b[p..j], j)
            }
        };
        segments.push(String::from_utf8_lossy(segment).into_owned());
        p = skip_blanks(b, end);
        if b.get(p) != Some(&b'.') {
            break;
        }
        p += 1;
    }
    (segments, p)
}

/// A TOML value at `v`, a leaf of a payload container under the key `leaf`:
/// whether it leaks, and the index past it (past a whole container, leak or
/// not, so that the table walk resumes after it).
fn toml_value_leaks(b: &[u8], v: usize, leaf: &str) -> (bool, usize) {
    match read_string(b, v, 0, Syntax::Toml) {
        Some(s) => (string_leaks(b, &s, leaf), s.next),
        None if matches!(b.get(v), Some(b'{' | b'[')) => {
            container_walk(b, v, 0, Syntax::Toml, leaf, false)
        }
        None => (false, v), // numbers, booleans, dates
    }
}

/// Whether a TOML key path names a payload-container member key that could
/// hold free text (`member_key_leaks`). Member keys are the segments after
/// the first checked one; with `scoped` false, the path is already inside a
/// container and every segment is a member key.
fn toml_member_keys_leak(segments: &[String], scoped: bool) -> bool {
    let first = if scoped {
        match segments.iter().position(|s| checked_key(s).is_some()) {
            Some(k) => k + 1,
            None => return false,
        }
    } else {
        0
    };
    segments[first..]
        .iter()
        .any(|s| member_key_leaks(s.as_bytes()))
}

/// TOML tables: a `[table]` or `[[table]]` header with a checked key in its
/// path opens a payload container that lasts until the next header. Each leaf
/// follows the payload-container rule under its last key segment. Returns the
/// container keys that leak.
fn toml_table_leaks(b: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    let mut table: Option<String> = None;
    let mut p = 0;
    loop {
        p = skip_ws(b, p);
        let Some(&c) = b.get(p) else {
            break;
        };
        if c == b'[' {
            let open = if b.get(p + 1) == Some(&b'[') { 2 } else { 1 };
            let (segments, _) = toml_key_path(b, p + open);
            table = segments.iter().find_map(|s| checked_key(s));
            if let Some(scope) = table
                .clone()
                .filter(|_| toml_member_keys_leak(&segments, true))
            {
                found.push(scope);
            }
            p = line_end(b, p);
            continue;
        }
        let (segments, end) = toml_key_path(b, p);
        let after = separator(b, end, Syntax::Toml).filter(|_| c != b'#');
        let (Some(after), Some(last)) = (after, segments.last()) else {
            p = line_end(b, p);
            continue;
        };
        let (leaks, next) = toml_value_leaks(b, skip_blanks(b, after), &normalize_key(last));
        let keys_leak = toml_member_keys_leak(&segments, false);
        if let Some(scope) = table.clone().filter(|_| leaks || keys_leak) {
            found.push(scope);
        }
        p = line_end(b, next);
    }
    found
}

/// Scan syntactic field positions independently of the all-file JSON pass.
/// Consume strings and comments as units so examples inside them are inert.
fn bare_fields(b: &[u8], syn: Syntax, found: &mut Vec<String>, flow_quotes: &mut Vec<usize>) {
    let mut i = 0;
    let mut line = 0;
    let mut at_key = true;
    let mut key_col = 0;
    let mut flow = Vec::new();
    let mut after_key = false;
    while i < b.len() {
        if b[i] == b'\n' {
            line = i + 1;
            after_key = false;
            at_key = true;
            i += 1;
            continue;
        }
        let n = whitespace_len(b, i);
        if n > 0 {
            i += n;
            continue;
        }
        if syn == Syntax::Script
            && let Some(end) = script_comment_end(b, i)
        {
            i = end;
            continue;
        }
        if (syn == Syntax::Toml && b[i] == b'#') || (syn.yaml() && yaml_comment(b, i)) {
            i = line_end(b, i);
            continue;
        }
        if syn.yaml() && b[i] == b':' && after_key {
            let value = skip_blanks(b, i + 1);
            after_key = false;
            at_key = false;
            if flow.is_empty() {
                if matches!(b.get(value), Some(b'|' | b'>')) {
                    let (_, next) = yaml_block_scalar(b, value, key_col);
                    i = next;
                    line = i;
                    at_key = true;
                    continue;
                }
                // Ordinary block text can contain quotes, commas and field-like
                // words. Only a flow value or Debug wrapper can open more fields.
                if !matches!(
                    b.get(value),
                    Some(b'\n' | b'\r' | b'"' | b'\'' | b'[' | b'{' | b'(')
                ) && skip_wrappers(b, value, syn) == value
                {
                    i = line_end(b, value);
                    continue;
                }
            }
            i = value;
            continue;
        }
        after_key = false;
        if at_key && syn == Syntax::Toml && (is_key_byte(b[i]) || b"\"'".contains(&b[i])) {
            let (segments, end) = toml_key_path(b, i);
            if let Some((last, parents)) = segments.split_last()
                && let Some(after) = separator(b, end, syn)
            {
                if let Some(scope) = parents.iter().find_map(|k| checked_key(k))
                    && (toml_value_leaks(b, skip_blanks(b, after), &normalize_key(last)).0
                        || toml_member_keys_leak(&segments, true))
                {
                    found.push(scope);
                }
                if let Some(key) = checked_key(last)
                    && value_leaks(b, i, end, 0, syn, &key, !flow.is_empty())
                {
                    found.push(key);
                }
                i = after;
                at_key = false;
                continue;
            }
        }
        let quoted = read_string(b, i, 0, syn).filter(|_| {
            !syn.yaml()
                || at_key
                || yaml_quote_opens(b, i)
                || (i > 0 && b[i - 1].is_ascii_whitespace())
        });
        if let Some(s) = quoted {
            if at_key && b[i] == b'"' && !flow.is_empty() {
                flow_quotes.push(i);
            }
            if at_key
                && b[i] == b'\''
                && let Some(key) = checked_key(&String::from_utf8_lossy(&b[s.start..s.end]))
                && value_leaks(b, i, s.next, 0, syn, &key, !flow.is_empty())
            {
                found.push(key);
            }
            if at_key {
                key_col = i - line;
                after_key = true;
            }
            i = s.next;
            at_key = false;
            continue;
        }
        if syn.yaml() && at_key && b[i] == b'-' && whitespace_len(b, i + 1) > 0 {
            i += 1;
            continue;
        }
        if is_key_byte(b[i]) {
            let j = ident_end(b, i);
            if at_key {
                key_col = i - line;
                after_key = true;
                if let Some(key) = checked_key(&String::from_utf8_lossy(&b[i..j]))
                    && !(syn == Syntax::Snap && key == "content" && ratatui_buffer_content(b, i))
                    && value_leaks(b, i, j, 0, syn, &key, !flow.is_empty())
                {
                    found.push(key);
                }
            }
            i = j;
            at_key = false;
            continue;
        }
        if syn.yaml() {
            match b[i] {
                b'{' => flow.push(b'}'),
                b'[' => flow.push(b']'),
                b'(' if debug_paren(b, i) => flow.push(b')'),
                c if flow.last() == Some(&c) => {
                    flow.pop();
                }

                _ => {}
            }
        }
        at_key = b"{[(,".contains(&b[i]);
        i += 1;
    }
}

#[cfg(test)]
fn non_demo_free_text(text: &str) -> Vec<String> {
    free_text_leaks(text, Syntax::Json)
}

/// A `/home/<user>` path whose user is not the synthetic `dev`. The user name
/// is the whole segment up to `/`, a quote, a backslash, whitespace or the
/// end, with trailing prose punctuation stripped (`/home/dev.` passes). The
/// placeholder `/home/<user>` passes; empty and `.` segments before the user
/// are skipped (`/home//alice`, `/home/./alice`), and a `..` segment anywhere
/// in the path is flagged (`/home/dev/../alice`).
fn has_real_linux_home(text: &str) -> bool {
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

fn violations(text: &str, extra: &[String]) -> Vec<String> {
    violations_in(text, extra, Syntax::Json)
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
fn scan_repo(root: &Path, extra: &[String]) -> Vec<String> {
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

#[test]
fn hyg_3_shipped_files_contain_no_personal_or_secret_data() {
    let root = repo_root();
    let files = scanned_files(&root);
    assert!(
        files.iter().any(|f| f.ends_with("README.md")),
        "the scan must include README.md"
    );
    let failures = scan_repo(&root, &extra_patterns());
    assert!(
        failures.is_empty(),
        "hygiene violations:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn hyg_2_flags_home_paths_and_account_fields() {
    assert!(!violations("see /Users/someone/project", &[]).is_empty());
    assert!(!violations(r#"{"creator_user_id": 1}"#, &[]).is_empty());
    assert!(violations("/home/dev/project", &[]).is_empty());
}

#[test]
fn hyg_2_flags_emails_but_not_mentions() {
    assert!(has_email("write to someone@example.org today"));
    assert!(!has_email("CLAUDE.md contains @AGENTS.md"));
    assert!(!has_email("pin actions/checkout@v7"));
}

#[test]
fn hyg_2_flags_token_prefixes_at_word_starts() {
    assert!(has_token("key: sk-abc123", "sk-", None));
    assert!(!has_token("a task-list item", "sk-", None));
    assert!(has_token("ghp_abcdef", "ghp_", None));
    assert!(has_token("toolu_01abc", "toolu_", Some("test")));
    assert!(!has_token("toolu_test01", "toolu_", Some("test")));
}

#[test]
fn hyg_2_free_text_fields_must_be_demo_vocabulary() {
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
fn hyg_5_extra_patterns_match_case_insensitively() {
    let extra = vec!["SomeAccount".to_string()];
    assert!(!violations("owned by someaccount", &extra).is_empty());
    assert!(violations("owned by nobody", &extra).is_empty());
}

/// Builds a scratch repo under Cargo's per-target temp dir (never the real home).
fn scratch_repo(name: &str, files: &[&str]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().expect("scratch file has a parent"))
            .expect("create scratch dir");
        fs::write(&path, "demo: synthetic").expect("write scratch file");
    }
    root
}

#[test]
fn hyg_1_scans_nested_fixtures_and_scenarios_at_any_depth() {
    let root = scratch_repo(
        "hygiene_nested_dirs",
        &[
            "README.md",
            "crates/store/tests/fixtures/log.jsonl",
            "crates/adapters/tests/fixtures/claude/pre_tool_use.json",
            "crates/viz/scenarios/fanout.toml",
            "crates/core/src/fixtures/not_scanned.json",
            "target/tests/fixtures/skipped.json",
        ],
    );
    let files: Vec<String> = scanned_files(&root)
        .iter()
        .map(|f| f.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    for expected in [
        "crates/store/tests/fixtures/log.jsonl",
        "crates/adapters/tests/fixtures/claude/pre_tool_use.json",
        "crates/viz/scenarios/fanout.toml",
    ] {
        assert!(
            files.iter().any(|f| f == expected),
            "{expected} not scanned: {files:?}"
        );
    }
    assert!(!files.iter().any(|f| f.contains("not_scanned")));
    assert!(!files.iter().any(|f| f.starts_with("target")));
}

#[test]
fn hyg_2_payload_and_transcript_keys_are_free_text() {
    for key in [
        "prompt",
        "content",
        "text",
        "tool_input",
        "tool_response",
        "command",
        "error",
        "transcript_path",
        "last_assistant_message",
        "task_description",
        "task_subject",
    ] {
        let leaked = format!(r#"{{"{key}": "real words"}}"#);
        assert_eq!(non_demo_free_text(&leaked), [key], "{key} not checked");
        let synthetic = format!(r#"{{"{key}": "demo: words"}}"#);
        assert!(
            non_demo_free_text(&synthetic).is_empty(),
            "{key}: demo rejected"
        );
        let empty = format!(r#"{{"{key}": ""}}"#);
        assert!(
            non_demo_free_text(&empty).is_empty(),
            "{key}: empty rejected"
        );
    }
    // Structured values are payload containers: their string leaves are checked
    // at every depth, and free-text keys inside them by their own keys too.
    assert!(non_demo_free_text(r#"{"tool_input": {"description": "demo: x"}}"#).is_empty());
    assert_eq!(
        non_demo_free_text(r#"{"tool_input": {"command": "rm -rf build"}}"#),
        ["tool_input", "command"]
    );
}

#[test]
fn hyg_2_flags_home_paths_of_any_user_but_dev() {
    assert!(!violations("cwd is /home/alice/project", &[]).is_empty());
    assert!(!violations(r#"{"cwd": "/home/dev2/x"}"#, &[]).is_empty());
    assert!(!violations("see /home/alice", &[]).is_empty());
    assert!(violations("cwd is /home/dev/project", &[]).is_empty());
    assert!(violations("paths look like `/home/dev/...`", &[]).is_empty());
    assert!(violations("written as `/home/<user>/`", &[]).is_empty());
}

/// Builds a scratch repo whose files hold the given bytes.
fn scratch_repo_with(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for (file, bytes) in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().expect("scratch file has a parent"))
            .expect("create scratch dir");
        fs::write(&path, bytes).expect("write scratch file");
    }
    root
}

fn relative_scanned(root: &Path) -> Vec<String> {
    scanned_files(root)
        .iter()
        .map(|f| f.strip_prefix(root).unwrap().display().to_string())
        .collect()
}

#[test]
fn hyg_1_skipped_dirs_are_never_entered_inside_scanned_dirs() {
    let root = scratch_repo(
        "hygiene_skipped_in_walk",
        &[
            "README.md",
            "docs/kept.md",
            "docs/target/skipped.md",
            "docs/node_modules/pkg/skipped.md",
            "examples/.git/skipped",
            "crates/viz/scenarios/node_modules/skipped.toml",
        ],
    );
    let files = relative_scanned(&root);
    assert!(files.iter().any(|f| f == "docs/kept.md"), "{files:?}");
    assert!(
        !files.iter().any(|f| f.contains("skipped")),
        "skipped dirs entered: {files:?}"
    );
}

#[cfg(unix)]
#[test]
fn hyg_1_symlinks_are_never_followed() {
    use std::os::unix::fs::symlink;
    let root = scratch_repo(
        "hygiene_symlinks",
        &["README.md", "docs/kept.md", "crates/core/src/lib.rs"],
    );
    let outside = scratch_repo(
        "hygiene_symlinks_outside",
        &["leak.md", "tests/fixtures/leak.json"],
    );
    symlink(&outside, root.join("docs/linked_dir")).expect("symlink dir");
    symlink(outside.join("leak.md"), root.join("docs/linked_file.md")).expect("symlink file");
    symlink(&outside, root.join("crates/core/linked")).expect("symlink nested");
    symlink(outside.join("leak.md"), root.join("LINKED.md")).expect("symlink root file");
    let files = relative_scanned(&root);
    assert!(files.iter().any(|f| f == "docs/kept.md"), "{files:?}");
    assert!(
        !files.iter().any(|f| f.contains("link")),
        "symlink followed: {files:?}"
    );
}

#[test]
fn hyg_1_non_utf8_text_is_scanned_and_only_binary_extensions_are_skipped() {
    let mut latin1 = b"caf\xe9 notes from /Users/someone/project".to_vec();
    latin1.push(b'\n');
    let root = scratch_repo_with(
        "hygiene_bytes",
        &[
            ("README.md", b"demo: synthetic"),
            ("docs/latin1.txt", &latin1),
            ("docs/logo.svg", b"<svg><!-- /Users/someone --></svg>"),
            ("docs/shot.png", b"\x89PNG /Users/someone"),
            ("docs/anim.GIF", b"GIF89a /Users/someone"),
        ],
    );
    let failures = scan_repo(&root, &[]);
    for flagged in ["docs/latin1.txt", "docs/logo.svg"] {
        assert!(
            failures.iter().any(|f| f.starts_with(flagged)),
            "{flagged} not scanned: {failures:?}"
        );
    }
    for skipped in ["docs/shot.png", "docs/anim.GIF"] {
        assert!(
            !failures.iter().any(|f| f.starts_with(skipped)),
            "{skipped} scanned: {failures:?}"
        );
    }
}

#[test]
fn hyg_2_free_text_keys_match_case_insensitively_and_in_camel_case() {
    assert_eq!(
        non_demo_free_text(r#"{"firstUserMessage": "hello"}"#),
        ["first_user_message"]
    );
    assert_eq!(non_demo_free_text(r#"{"Title": "fix it"}"#), ["title"]);
    assert_eq!(non_demo_free_text(r#"{"TITLE": "fix it"}"#), ["title"]);
    assert_eq!(
        non_demo_free_text(r#"{"lastAssistantMessage": "done"}"#),
        ["last_assistant_message"]
    );
    assert!(non_demo_free_text(r#"{"firstUserMessage": "demo: hi"}"#).is_empty());
    // A key that only contains a free-text key is not one.
    assert!(non_demo_free_text(r#"{"titleCase": true, "subtitle_x": "a"}"#).is_empty());
}

#[test]
fn hyg_2_tool_payload_leaf_keys_are_free_text() {
    for key in [
        "stdout",
        "stderr",
        "old_string",
        "new_string",
        "oldString",
        "pattern",
        "query",
        "url",
        "output",
    ] {
        let leaked = format!(r#"{{"{key}": "real words"}}"#);
        assert_eq!(non_demo_free_text(&leaked).len(), 1, "{key} not checked");
        let synthetic = format!(r#"{{"{key}": "demo: words"}}"#);
        assert!(
            non_demo_free_text(&synthetic).is_empty(),
            "{key}: demo rejected"
        );
    }
}

#[test]
fn hyg_2_bare_strings_in_arrays_under_free_text_keys_are_checked() {
    assert_eq!(
        non_demo_free_text(r#"{"content": ["hello there"]}"#),
        ["content"]
    );
    assert_eq!(
        non_demo_free_text(r#"{"content": [{"type": "x", "text": "demo: a"}, "leak"]}"#),
        ["content"]
    );
    assert!(non_demo_free_text(r#"{"content": ["demo: a", "", "demo: b"]}"#).is_empty());
    assert!(
        non_demo_free_text(r#"{"content": [{"type": "x", "text": "demo: a"}, 3, null]}"#)
            .is_empty()
    );
    // Structural leaf keys inside a container pass.
    assert!(non_demo_free_text(r#"{"content": [{"type": "text_block"}]}"#).is_empty());
}

#[test]
fn hyg_2_escaped_json_keys_inside_strings_are_checked() {
    assert_eq!(
        non_demo_free_text(r#"{"payload": "{\"command\":\"rm -rf build\"}"}"#),
        ["payload", "command"]
    );
    assert_eq!(
        non_demo_free_text(r#"{"payload": "{\"Prompt\": \"fix it\"}"}"#),
        ["payload", "prompt"]
    );
    assert!(
        non_demo_free_text(r#"{"payload": "{\"command\":\"demo: x\", \"text\": \"\"}"}"#)
            .is_empty()
    );
}

#[test]
fn hyg_2_toml_and_snapshot_bare_keys_are_checked() {
    let root = scratch_repo_with(
        "hygiene_bare_keys",
        &[
            ("README.md", b"title = \"prose in a readme is not toml\""),
            (
                "crates/viz/scenarios/leak.toml",
                b"[[agent]]\ntitle = \"fix the login bug\"\n",
            ),
            (
                "crates/viz/scenarios/ok.toml",
                b"[[agent]]\nname = \"demo: fanout\"\nid = \"a1\"\n",
            ),
            (
                "crates/viz/scenarios/array.toml",
                b"content = [\"demo: a\", \"real words\"]\n",
            ),
            (
                "crates/tui/tests/snapshots/leak.snap",
                b"---\nsource: crates/tui/tests/x.rs\n---\nNode { Message: \"real words\" }\n",
            ),
            (
                "crates/tui/tests/snapshots/yaml.snap",
                b"---\nsource: x\n---\n- summary: \"real words\"\n",
            ),
            (
                "crates/tui/tests/snapshots/ok.snap",
                b"---\nsource: x\n---\nNode { message: \"demo: x\", id: \"a1\" }\n",
            ),
        ],
    );
    let failures = scan_repo(&root, &[]);
    for flagged in [
        "crates/viz/scenarios/leak.toml",
        "crates/viz/scenarios/array.toml",
        "crates/tui/tests/snapshots/leak.snap",
        "crates/tui/tests/snapshots/yaml.snap",
    ] {
        assert!(
            failures.iter().any(|f| f.starts_with(flagged)),
            "{flagged} not flagged: {failures:?}"
        );
    }
    for clean in [
        "README.md",
        "crates/viz/scenarios/ok.toml",
        "crates/tui/tests/snapshots/ok.snap",
    ] {
        assert!(
            !failures.iter().any(|f| f.starts_with(clean)),
            "{clean} flagged: {failures:?}"
        );
    }
}

#[test]
fn hyg_2_home_user_is_the_whole_segment() {
    for leak in [
        "cwd is /home/émile/project",
        "see /home/dev/../alice/notes",
        "see /home/dev2",
        "see `/home/alice`",
        "/home/dev.alice/x",
    ] {
        assert!(has_real_linux_home(leak), "{leak} passed");
    }
    for ok in [
        "cwd is /home/dev.",
        "paths look like /home/dev...",
        "under `/home/dev`, always",
        "a placeholder `/home/<user>/`",
        r#"{"cwd": "/home/dev/project"}"#,
        "the bare prefix `/home/`",
    ] {
        assert!(!has_real_linux_home(ok), "{ok} flagged");
    }
}

#[test]
fn hyg_2_flags_windows_home_paths() {
    assert!(!violations(r"cwd C:\Users\someone\x", &[]).is_empty());
    assert!(!violations(r#"{"cwd": "C:\\Users\\someone"}"#, &[]).is_empty());
    assert!(!violations(r"c:\users\someone", &[]).is_empty());
}

#[test]
fn hyg_2_flags_github_token_prefixes() {
    for token in [
        "github_pat_11abc",
        "gho_abc123",
        "ghu_abc123",
        "ghs_abc123",
        "ghr_abc123",
        "ghp_abc123",
    ] {
        assert!(
            !violations(&format!("token {token}"), &[]).is_empty(),
            "{token} passed"
        );
    }
    assert!(violations("the ghost_writer flag", &[]).is_empty());
}

/// Asserts which scratch files `scan_repo` flags and which it leaves clean.
fn assert_scan(name: &str, files: &[(&str, &[u8])], flagged: &[&str], clean: &[&str]) {
    let root = scratch_repo_with(name, files);
    let failures = scan_repo(&root, &[]);
    for f in flagged {
        assert!(
            failures.iter().any(|v| v.starts_with(&format!("{f}:"))),
            "{f} not flagged: {failures:?}"
        );
    }
    for f in clean {
        assert!(
            !failures.iter().any(|v| v.starts_with(&format!("{f}:"))),
            "{f} flagged: {failures:?}"
        );
    }
}

#[test]
fn hyg_2_payload_container_leaves_are_checked_at_any_depth() {
    for leak in [
        r#"{"tool_response": {"originalFile": "fn main() {}"}}"#,
        r#"{"tool_response": {"structuredPatch": [{"oldStart": 1, "lines": ["-a", "+b"]}]}}"#,
        r#"{"payload": {"type": "exec_command_end", "aggregated_output": "build ok"}}"#,
        r#"{"payload": {"parsed_cmd": [{"type": "list_files", "cmd": "ls -la"}]}}"#,
        r#"{"payload": {"changes": {"unified_diff": "--- a/x"}}}"#,
        r#"{"tool_input": {"todos": [{"subject": "fix login"}]}}"#,
        r#"{"tool_input": {"todos": [{"activeForm": "fixing login"}]}}"#,
        r#"{"tool_input": {"questions": [{"question": "which db?"}]}}"#,
        r#"{"input": {"instructions": "be terse"}}"#,
        r#"{"arguments": "{\"cmd\":\"ls -la\"}"}"#,
        r#"{"input": "plain words"}"#,
        r#"{"input": "[fix the bug] now"}"#,
        r#"{"name": {"first": "real"}}"#,
    ] {
        assert!(!non_demo_free_text(leak).is_empty(), "{leak} passed");
    }
    for ok in [
        r#"{"tool_response": {"type": "text", "id": "x1", "tool_use_id": "toolu_test1", "originalFile": "demo: f", "structuredPatch": [{"oldStart": 3, "lines": ["demo: a", ""]}], "interrupted": false, "extra": null}}"#,
        r#"{"payload": {"type": "exec_command_end", "call_id": "c1", "aggregated_output": "demo: ok", "exit_code": 0}}"#,
        r#"{"arguments": "{\"cmd\":\"demo: ls\", \"timeout_ms\": 5}"}"#,
        r#"{"content": [{"type": "text_block"}]}"#,
        r#"{"tool_input": {"subagent_type": "Explore", "cwd": "/home/dev/x", "tool_name": "Bash", "agentId": "a1", "kind": "k", "role": "user", "status": "ok", "ts": "2026-01-01"}}"#,
        r#"{"input": ""}"#,
    ] {
        assert!(non_demo_free_text(ok).is_empty(), "{ok} flagged");
    }
}

#[test]
fn hyg_2_permission_suggestions_leaves_are_checked_at_any_depth() {
    for leak in [
        r#"{"permission_suggestions": [{"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": "touch secret"}]}]}"#,
        r#"{"permission_suggestions": [{"type": "addDirectories", "directories": ["../real-project"]}]}"#,
        r#"{"permission_suggestions": [{"type": "setMode", "mode": "acceptEdits", "destination": "session"}]}"#,
    ] {
        assert!(!non_demo_free_text(leak).is_empty(), "{leak} passed");
    }
    for ok in [
        r#"{"permission_suggestions": [{"type": "addRules", "rules": [{"toolName": "demo: Bash", "ruleContent": "demo: touch demo-a.txt"}]}]}"#,
        r#"{"permission_suggestions": [{"type": "addDirectories", "directories": ["demo:/home/dev/demo"], "destination": "demo: session"}]}"#,
        r#"{"permission_suggestions": []}"#,
    ] {
        assert!(non_demo_free_text(ok).is_empty(), "{ok} flagged");
    }
}

#[test]
fn hyg_2_reason_is_a_closed_set_or_demo_text() {
    check_fields(
        Syntax::Json,
        &[
            // Claude `PermissionDenied` `reason` is classifier free text (CLH-15).
            r#"{"hook_event_name": "PermissionDenied", "reason": "blocked: force push to main"}"#,
            r#"{"reason": "Stop"}"#,
            r#"{"reason": "stop "}"#,
            r#"{"reason": ["stop"]}"#,
            r#"{"reason": {"code": "stop"}}"#,
            r#"{"payload": "{\"reason\":\"user typed this\"}"}"#,
        ],
        &[
            r#"{"hook_event_name": "Interrupt", "reason": "permission_denied"}"#,
            r#"{"reason": "stop"}"#,
            r#"{"reason": "rewind"}"#,
            r#"{"reason": "other"}"#,
            r#"{"hook_event_name": "SessionEnd", "reason": "prompt_input_exit"}"#,
            r#"{"reason": "demo: [demo-policy] x"}"#,
            r#"{"reason": ""}"#,
            r#"{"reason": null}"#,
        ],
    );
    // The closed set holds only at the top-level key: inside a payload
    // container `reason` is an ordinary leaf and must stay `demo:`.
    check_fields(
        Syntax::Json,
        &[r#"{"tool_input": {"reason": "stop"}}"#],
        &[r#"{"tool_input": {"reason": "demo: stop"}}"#],
    );
    check_fields(
        Syntax::Yaml,
        &["reason: user typed this\n", "reason: 'Stop'\n"],
        &[
            "reason: stop\n",
            "reason: \"permission_denied\"\n",
            "reason: demo: x\n",
        ],
    );
    check_fields(
        Syntax::Toml,
        &["reason = \"user typed this\"\n"],
        &["reason = \"other\"\n"],
    );
}

#[test]
fn hyg_2_mcp_server_is_free_text() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"hook_event_name": "PermissionDenied", "mcp_server": "acme-internal"}"#,
            r#"{"mcpServer": "acme-internal"}"#,
        ],
        &[
            r#"{"mcp_server": "demo: server"}"#,
            r#"{"mcp_server": null}"#,
        ],
    );
}

#[test]
fn hyg_2_member_keys_inside_payload_containers_are_checked() {
    check_fields(
        Syntax::Json,
        &[
            // AskUserQuestion `answers` is keyed by the question text.
            r#"{"tool_input": {"answers": {"Which database should we use?": "demo: x"}}}"#,
            r#"{"tool_response": {"answers": {"real question": "demo: x"}}}"#,
            r#"{"tool_input": {"/home/dev/real-file.rs": 1}}"#,
            r#"{"tool_input": {"1st": true}}"#,
            r#"{"permission_suggestions": [{"rules": {"touch secret": null}}]}"#,
            r#"{"payload": "{\"real question\":\"demo: x\"}"}"#,
        ],
        &[
            r#"{"tool_input": {"answers": {"demo: which one?": "demo: x"}}}"#,
            r#"{"tool_input": {"answers": {"demo_key": "demo: x"}, "multiSelect": false}}"#,
            r#"{"tool_input": {"run_in_background": true, "subagent-type": "general-purpose"}}"#,
            r#"{"payload": "{\"demo: q\":\"demo: x\"}"}"#,
        ],
    );
    check_fields(
        Syntax::Yaml,
        &[
            "tool_input: {\"real question\": demo: x}\n",
            "tool_input:\n  \"real question\": demo: x\n",
        ],
        &[
            "tool_input: {\"demo: q\": demo: x}\n",
            "tool_input:\n  answers:\n    demo_key: demo: x\n",
        ],
    );
    check_fields(
        Syntax::Toml,
        &[
            "tool_input = { \"real question\" = \"demo: x\" }\n",
            "[tool_input]\n\"real question\" = \"demo: x\"\n",
            "tool_input.\"real question\" = \"demo: x\"\n",
        ],
        &[
            "tool_input = { answers = { \"demo: q\" = \"demo: x\" } }\n",
            "[tool_input]\nanswers.demo_key = \"demo: x\"\n",
        ],
    );
}

#[test]
fn hyg_2_rust_debug_wrappers_in_snapshots_are_checked() {
    let snap = |body: &str| format!("---\nsource: x\n---\n{body}\n").into_bytes();
    let some = snap(r#"Node { message: Some("real words") }"#);
    let pretty = snap("Node {\n    message: Some(\n        \"real words\",\n    ),\n}");
    let nested =
        snap("Node {\n    tool_input: ToolInput {\n        cmd: Some(\"rm -rf\"),\n    },\n}");
    let ok = snap(
        "Node {\n    message: Some(\n        \"demo: x\",\n    ),\n    summary: None,\n    tool_input: Input { id: Some(\"a1\") },\n}",
    );
    assert_scan(
        "hygiene_debug_wrappers",
        &[
            ("README.md", b"demo: synthetic"),
            ("crates/tui/tests/snapshots/some.snap", &some),
            ("crates/tui/tests/snapshots/pretty.snap", &pretty),
            ("crates/tui/tests/snapshots/nested.snap", &nested),
            ("crates/tui/tests/snapshots/ok.snap", &ok),
        ],
        &[
            "crates/tui/tests/snapshots/some.snap",
            "crates/tui/tests/snapshots/pretty.snap",
            "crates/tui/tests/snapshots/nested.snap",
        ],
        &["crates/tui/tests/snapshots/ok.snap"],
    );
}

#[test]
fn hyg_2_toml_multi_line_strings_are_checked() {
    assert_scan(
        "hygiene_toml_triple",
        &[
            ("README.md", b"demo: synthetic"),
            ("scenarios/a.toml", b"title = \"\"\"\nfix the login bug\"\"\"\n"),
            ("scenarios/b.toml", b"title = '''real words'''\n"),
            ("scenarios/c.toml", b"title = \"\"\"\\\n    real words\"\"\"\n"),
            ("scenarios/d.toml", b"title = '''\nreal words\n'''\n"),
            (
                "scenarios/ok.toml",
                b"a.title = \"\"\"\ndemo: x\"\"\"\nb.title = \"\"\"\\\n   demo: y\"\"\"\nc.title = \"\"\"\"\"\"\nd.title = '''\ndemo: z'''\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
        ],
        &["scenarios/ok.toml"],
    );
}

#[test]
fn hyg_2_home_user_skips_empty_and_dot_segments() {
    for leak in [
        "see /home//alice/x",
        "see /home/./alice",
        "/home/.//./alice",
    ] {
        assert!(has_real_linux_home(leak), "{leak} passed");
    }
    for ok in ["see /home//dev/x", "see /home/./dev/x"] {
        assert!(!has_real_linux_home(ok), "{ok} flagged");
    }
}

#[cfg(unix)]
#[test]
fn hyg_1_scanned_dirs_are_not_reached_through_symlinked_components() {
    use std::os::unix::fs::symlink;
    let root = scratch_repo("hygiene_symlinked_component", &["README.md"]);
    let outside = scratch_repo(
        "hygiene_symlinked_component_outside",
        &["fixtures/leak.json", "x/fixtures/leak.json"],
    );
    symlink(&outside, root.join("tests")).expect("symlink tests");
    let files = relative_scanned(&root);
    assert!(
        !files.iter().any(|f| f.contains("leak")),
        "symlinked component followed: {files:?}"
    );
}

#[test]
fn hyg_1_databases_and_archives_fail_the_scan() {
    assert_scan(
        "hygiene_magic",
        &[
            ("README.md", b"demo: synthetic"),
            ("docs/state.db", b"SQLite format 3\0rest"),
            ("docs/shot.png", b"SQLite format 3\0rest"),
            ("crates/a/tests/fixtures/log.jsonl.gz", b"\x1f\x8b\x08\0"),
            ("crates/a/scenarios/s.zst", b"\x28\xb5\x2f\xfdxx"),
            ("examples/bundle.zip", b"PK\x03\x04xx"),
            ("docs/plain.txt", b"demo: plain text"),
        ],
        &[
            "docs/state.db",
            "docs/shot.png",
            "crates/a/tests/fixtures/log.jsonl.gz",
            "crates/a/scenarios/s.zst",
            "examples/bundle.zip",
        ],
        &["docs/plain.txt"],
    );
}

#[test]
fn hyg_2_bare_keys_in_yaml_and_script_fixtures_are_checked() {
    assert_scan(
        "hygiene_yaml_script",
        &[
            ("README.md", b"demo: synthetic"),
            ("crates/a/tests/fixtures/plain.yaml", b"- summary: real words\n"),
            ("crates/a/tests/fixtures/block.yml", b"summary: |\n  real words\n"),
            ("crates/a/tests/fixtures/quoted.yml", b"title: 'real words'\n"),
            ("crates/a/tests/fixtures/plugin.js", b"export default { title: 'real words' };\n"),
            ("examples/plugin.ts", b"const x = { prompt: \"real words\" };\n"),
            ("crates/a/scenarios/s.mjs", b"export const message = 'x'; const y = { message: 'real' };\n"),
            ("crates/a/tests/fixtures/c.json5", b"{ description: 'real words' }\n"),
            (
                "crates/a/tests/fixtures/ok.yaml",
                b"summary: \"demo: x\"\ntitle: demo: y\nname:\n  - id: a1\ndescription: |\n  demo: z\nmessage: null\nnested:\n  summary: ''\n",
            ),
            (".github/workflows/ci.yml", b"name: CI\non: push\n"),
        ],
        &[
            "crates/a/tests/fixtures/plain.yaml",
            "crates/a/tests/fixtures/block.yml",
            "crates/a/tests/fixtures/quoted.yml",
            "crates/a/tests/fixtures/plugin.js",
            "examples/plugin.ts",
            "crates/a/scenarios/s.mjs",
            "crates/a/tests/fixtures/c.json5",
        ],
        &["crates/a/tests/fixtures/ok.yaml", ".github/workflows/ci.yml"],
    );
}

#[test]
fn hyg_2_yaml_block_and_flow_containers_are_checked() {
    let leaks: &[&str] = &[
        "tool_input:\n  cmd: rm -rf build\n",
        "content:\n  - hello there\n",
        "content:\n  - type: text\n    body: hello there\n",
        "content:\n- hello there\n",
        "content: [hello, there]\n",
        "tool_input: {cmd: rm -rf}\n",
        "- tool_input:\n    nested:\n      deeper: real words\n",
        "content:\n  - type: text\n    body: |\n      real words\n",
        "payload:\n  - [demo: a, real words]\n",
    ];
    let oks: &[&str] = &[
        "tool_input:\n  cmd: demo: ls\n  cwd: /home/dev/x\n  timeout: 5\nother: real words\n",
        "content:\n  - type: text\n    body: |\n      demo: a\n      more: lines\n  - ''\n  - demo: b\nnext: x\n",
        "content: [demo: a, \"demo: b\", 3, null, ~]\n",
        "tool_input: {cmd: demo: ls, type: text_block}\n",
        "name:\n  - id: a1\n# a comment\nsummary: demo: x\n",
    ];
    let mut files: Vec<(String, Vec<u8>)> = vec![("README.md".into(), b"demo: synthetic".to_vec())];
    let mut flagged = Vec::new();
    let mut clean = Vec::new();
    for (i, body) in leaks.iter().enumerate() {
        for path in [
            format!("crates/tui/tests/snapshots/leak{i}.snap"),
            format!("crates/a/tests/fixtures/leak{i}.yaml"),
        ] {
            let bytes = if path.ends_with(".snap") {
                format!("---\nsource: x\n---\n{body}")
            } else {
                body.to_string()
            };
            files.push((path.clone(), bytes.into_bytes()));
            flagged.push(path);
        }
    }
    for (i, body) in oks.iter().enumerate() {
        let path = format!("crates/a/tests/fixtures/ok{i}.yaml");
        files.push((path.clone(), body.as_bytes().to_vec()));
        clean.push(path);
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let flagged: Vec<&str> = flagged.iter().map(String::as_str).collect();
    let clean: Vec<&str> = clean.iter().map(String::as_str).collect();
    assert_scan("hygiene_yaml_containers", &files, &flagged, &clean);
}

#[test]
fn hyg_2_toml_tables_and_dotted_keys_are_checked() {
    assert_scan(
        "hygiene_toml_tables",
        &[
            ("README.md", b"demo: synthetic"),
            ("scenarios/a.toml", b"[tool_input]\ncmd = \"rm -rf build\"\n"),
            ("scenarios/b.toml", b"tool_input.cmd = \"rm -rf build\"\n"),
            ("scenarios/c.toml", b"[[content]]\ntext2 = \"real words\"\n"),
            ("scenarios/d.toml", b"[agent.tool_input]\nargs = [\"demo: a\", \"real\"]\n"),
            ("scenarios/e.toml", b"[agent]\n\"tool_input\".\"cmd\" = '''\nreal words'''\n"),
            (
                "scenarios/ok.toml",
                b"[[agent]]\nfree = \"not a checked key\"\nnote = \"\"\"\ndemo: x\n[tool_input]\n\"\"\"\nafter = \"a header in a string opens nothing\"\n[tool_input]\ncmd = \"demo: ls\"\ntype = \"text\"\ncall_id = \"c1\"\nn = 3\n[[agent]]\nfree = \"scope ended\"\ntool_input.timeout = 5\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
            "scenarios/e.toml",
        ],
        &["scenarios/ok.toml"],
    );
}

#[test]
fn hyg_2_ratatui_buffer_content_rows_are_exempt_in_snapshots() {
    let buffer = b"---\nsource: x\nexpression: terminal.backend().buffer()\n---\nBuffer {\n    area: Rect { x: 0, y: 0, width: 10, height: 2 },\n    content: [\n        \"\xe2\x94\x8c demo \xe2\x94\x80\xe2\x94\x80\xe2\x94\x90\",\n        \"\xe2\x94\x82 run    \xe2\x94\x82\",\n    ],\n    styles: [\n        x: 0, y: 0, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,\n    ]\n}\n";
    assert_scan(
        "hygiene_buffer",
        &[
            ("README.md", b"demo: synthetic"),
            ("crates/tui/tests/snapshots/buffer.snap", buffer),
            ("crates/tui/tests/snapshots/plain.snap", b"---\nsource: x\n---\ncontent: [\"real words\"]\n"),
            (
                "crates/tui/tests/snapshots/other.snap",
                b"---\nsource: x\n---\nNode {\n    area: Rect { x: 0 },\n    content: [\n        \"real words\",\n    ],\n}\n",
            ),
            (
                "crates/tui/tests/snapshots/nested.snap",
                b"---\nsource: x\n---\nBuffer {\n    inner: Node {\n        content: [\"real words\"],\n    },\n}\n",
            ),
            (
                "crates/tui/tests/snapshots/after.snap",
                b"---\nsource: x\n---\nBuffer {\n    title: \"demo: t\",\n    content: [\"real words\"],\n}\n",
            ),
            (
                "crates/a/tests/fixtures/buffer.yaml",
                b"Buffer {\n    area: Rect { x: 0 },\n    content: [\n        \"real words\",\n    ],\n}\n",
            ),
        ],
        &[
            "crates/tui/tests/snapshots/plain.snap",
            "crates/tui/tests/snapshots/other.snap",
            "crates/tui/tests/snapshots/nested.snap",
            "crates/tui/tests/snapshots/after.snap",
            "crates/a/tests/fixtures/buffer.yaml",
        ],
        &["crates/tui/tests/snapshots/buffer.snap"],
    );
}

/// Asserts that each body leaks (and each `ok` body passes) in `.snap` files,
/// behind an insta header, and in `.yaml` fixtures.
fn assert_yaml_bodies(name: &str, leaks: &[&str], oks: &[&str]) {
    let mut files: Vec<(String, Vec<u8>)> = vec![("README.md".into(), b"demo: synthetic".to_vec())];
    let (mut flagged, mut clean) = (Vec::new(), Vec::new());
    for (kind, bodies, out) in [("leak", leaks, &mut flagged), ("ok", oks, &mut clean)] {
        for (i, body) in bodies.iter().enumerate() {
            let snap = format!("crates/tui/tests/snapshots/{kind}{i}.snap");
            let yaml = format!("crates/a/tests/fixtures/{kind}{i}.yaml");
            files.push((
                snap.clone(),
                format!("---\nsource: x\n---\n{body}").into_bytes(),
            ));
            files.push((yaml.clone(), body.as_bytes().to_vec()));
            out.extend([snap, yaml]);
        }
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let flagged: Vec<&str> = flagged.iter().map(String::as_str).collect();
    let clean: Vec<&str> = clean.iter().map(String::as_str).collect();
    assert_scan(name, &files, &flagged, &clean);
}

#[test]
fn hyg_2_comments_in_containers_hide_nothing() {
    assert_scan(
        "hygiene_toml_comments",
        &[
            ("README.md", b"demo: synthetic"),
            (
                "scenarios/a.toml",
                b"[agent]\nargs = [\n  # don't\n  \"demo: a\",\n]\n[tool_input]\ncmd = \"rm -rf build\"\n",
            ),
            (
                "scenarios/b.toml",
                b"[tool_input]\ncall_id = [\n  # don't\n  \"c1\",\n]\ncmd = \"rm -rf build\"\n",
            ),
            (
                "scenarios/c.toml",
                b"content = [\n  # it's\n  \"demo: a\", # don't\n  \"real words\",\n]\n",
            ),
            // A leak early in a container must not end the walk mid-container.
            (
                "scenarios/d.toml",
                b"[agent]\nargs = [\"real\", \"\"\"\nk = '''\n\"\"\", \"y\"]\n[tool_input]\ncmd = \"rm -rf build\"\nx = '''z'''\n",
            ),
            (
                "scenarios/ok.toml",
                b"[tool_input]\nargs = [\n  # it's a \"quoted\" note\n  \"demo: a\",\n]\ncmd = \"demo: ls\" # don't\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
        ],
        &["scenarios/ok.toml"],
    );
    assert_yaml_bodies(
        "hygiene_yaml_flow_comments",
        &["content: [demo: a, # it's\n  real words]\n"],
        &["content: [demo: a, # it's \"quoted\"\n  demo: b]\n"],
    );
}

#[test]
fn hyg_2_toml_dotted_keys_inside_inline_tables_are_checked() {
    assert_scan(
        "hygiene_toml_inline_dotted",
        &[
            ("README.md", b"demo: synthetic"),
            ("scenarios/a.toml", b"agent = { tool_input.cmd = \"rm -rf build\" }\n"),
            ("scenarios/b.toml", b"x = [{ tool_input.cmd = \"rm -rf build\" }]\n"),
            ("scenarios/c.toml", b"x = { \"tool_input\".'cmd' = \"rm -rf build\" }\n"),
            ("scenarios/d.toml", b"[agent]\nx.tool_input.cmd = \"rm -rf build\"\n"),
            (
                "scenarios/ok.toml",
                b"agent = { tool_input.cmd = \"demo: ls\", tool_input.call_id = \"c1\", \"a\".\"b\" = \"free\" }\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
        ],
        &["scenarios/ok.toml"],
    );
}

#[test]
fn hyg_2_leading_bom_and_single_quoted_keys_hide_nothing() {
    assert_yaml_bodies(
        "hygiene_bom_quotes",
        &[
            "\u{feff}tool_input:\n  cmd: rm -rf build\n",
            "\u{feff}content:\n  - real words\n",
            "'title': real words\n",
            "'tool_input':\n  cmd: rm -rf\n",
        ],
        &[
            "\u{feff}tool_input:\n  cmd: demo: ls\n",
            "'title': demo: x\n",
        ],
    );
}

/// A ratatui `Buffer` `Debug` snapshot, as `Buffer::fmt` prints it.
fn ratatui_buffer(width: u16, rows: &[&str]) -> String {
    let mut s = format!(
        "---\nsource: x\n---\nBuffer {{\n    area: Rect {{ x: 0, y: 0, width: {width}, height: {} }},\n    content: [\n",
        rows.len()
    );
    for row in rows {
        s.push_str(&format!("        \"{row}\",\n"));
    }
    s.push_str("    ],\n    styles: [\n        x: 0, y: 0, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,\n    ]\n}\n");
    s
}

#[test]
fn hyg_2_ratatui_buffer_exemption_needs_the_exact_debug_shape() {
    let snap = |body: &str| format!("---\nsource: x\n---\n{body}\n").into_bytes();
    let real = ratatui_buffer(6, &["demo  ", "│ ok │"]);
    let wide = real
        .replace("width: 6, height: 2", "width: 6, height: 1")
        .replace(
            "        \"demo  \",\n        \"│ ok │\",\n",
            "        \"界ab  \", // hidden by multi-width symbols: [(1, \" \")]\n",
        );
    let fake = [
        snap("Buffer {\n    content: [\n        \"fix the login bug for a customer\",\n    ],\n}"),
        snap("Buffer {\n    content: \"real words here\",\n}"),
        snap("Buffer {\n    content:\n        - real words\n}"),
        snap("Buffer { content: [ Node { cmd: \"rm -rf build\" } ] }"),
        snap("Transcript { buffer: Buffer { content: [\"user asked to fix the login bug\"] } }"),
        snap("Buffer { x: [ ), content: [\"real words\"] }"),
        ratatui_buffer(6, &["demo  ", "│ ok │"])
            .replace("    ],\n    styles", "    ),\n    styles")
            .into_bytes(),
        ratatui_buffer(6, &["real words"]).into_bytes(),
        real.replace("height: 2", "height: 1").into_bytes(),
        real.replace("height: 2", "height: 3").into_bytes(),
        real.replace("    styles: [", "    other: [").into_bytes(),
    ];
    let names: Vec<String> = (0..fake.len())
        .map(|i| format!("crates/tui/tests/snapshots/fake{i}.snap"))
        .collect();
    let mut files: Vec<(&str, &[u8])> = vec![
        ("README.md", b"demo: synthetic"),
        ("crates/tui/tests/snapshots/real.snap", real.as_bytes()),
        ("crates/tui/tests/snapshots/wide.snap", wide.as_bytes()),
    ];
    files.extend(
        names
            .iter()
            .map(String::as_str)
            .zip(fake.iter().map(Vec::as_slice)),
    );
    let flagged: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_scan(
        "hygiene_buffer_shape",
        &files,
        &flagged,
        &[
            "crates/tui/tests/snapshots/real.snap",
            "crates/tui/tests/snapshots/wide.snap",
        ],
    );
}

/// Asserts that each body leaks (and each `ok` body passes) in `.js` and
/// `.json5` fixtures.
fn assert_script_bodies(name: &str, leaks: &[&str], oks: &[&str]) {
    let mut files: Vec<(String, Vec<u8>)> = vec![("README.md".into(), b"demo: synthetic".to_vec())];
    let (mut flagged, mut clean) = (Vec::new(), Vec::new());
    for (kind, bodies, out) in [("leak", leaks, &mut flagged), ("ok", oks, &mut clean)] {
        for (i, body) in bodies.iter().enumerate() {
            for ext in ["js", "json5"] {
                let path = format!("crates/a/tests/fixtures/{kind}{i}.{ext}");
                files.push((path.clone(), body.as_bytes().to_vec()));
                out.push(path);
            }
        }
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let flagged: Vec<&str> = flagged.iter().map(String::as_str).collect();
    let clean: Vec<&str> = clean.iter().map(String::as_str).collect();
    assert_scan(name, &files, &flagged, &clean);
}

#[test]
fn hyg_2_script_comments_hide_nothing() {
    assert_script_bodies(
        "hygiene_script_comments",
        &[
            "const x = {\n  tool_input: {\n    type: 'exec', // the agent's shell\n    cmd: 'rm -rf build',\n  },\n};\n",
            "{ payload: { type: 'x', // don't\n  body: 'real words' } }\n",
            "{ payload: { kind: 'a', /* don't */ file_path: 'notes for alice', body: 'real words' } }\n",
            "{ payload: { kind: \"a\", // say \"hi\n body: \"real words\" } }\n",
            "{ title: // don't\n  'real words' }\n",
            "{ title: /* it's */ 'real words' }\n",
        ],
        &[
            "{ payload: { kind: 'a', // don't\n  body: 'demo: x' } }\n",
            "{ payload: { kind: 'a', /* it's \"quoted\" */ body: 'demo: x' } }\n",
            "{ title: /* it's */ 'demo: x', url: 'demo: http://x' } // don't\n",
        ],
    );
}

#[test]
fn hyg_2_script_template_literals_are_strings() {
    assert_script_bodies(
        "hygiene_script_templates",
        &[
            "{ payload: { kind: 'a', body: `real words` } }\n",
            "export default { title: `real words` };\n",
            "{ payload: { kind: `it's`, body: `real \\` words` } }\n",
            "{ title: dedent`real words` }\n",
            "{ payload: { kind: 'a', body: dedent`real words` } }\n",
            "{ payload: { body: String.raw`real words` } }\n",
        ],
        &[
            "export default { title: `demo: x`, payload: { kind: `a`, body: `demo: y` } };\n",
            "{ title: dedent`demo: x` }\n",
        ],
    );
}

#[test]
fn hyg_2_yaml_flow_entries_do_not_inherit_a_key() {
    assert_yaml_bodies(
        "hygiene_yaml_flow_entries",
        &[
            "content: [type: x, real words]\n",
            "tool_input: {type: it's, cmd: rm -rf build}\n",
            "content: [type: x, \"real words\"]\n",
        ],
        &[
            "content: [type: x, demo: y, \"demo: z\"]\n",
            "tool_input: {type: it's, cmd: demo: ls}\n",
        ],
    );
}

fn check_fields(syn: Syntax, bad: &[&str], good: &[&str]) {
    for body in bad {
        assert!(!free_text_leaks(body, syn).is_empty(), "missed {body:?}");
    }
    for body in good {
        assert_eq!(
            free_text_leaks(body, syn),
            Vec::<String>::new(),
            "flagged {body:?}"
        );
    }
}

#[test]
fn hyg_2_escaped_json_gaps() {
    check_fields(
        Syntax::Json,
        &[r#"{"other":"{\n\"title\"\t:\r\"raw\"}"}"#],
        &[r#"{"payload":"\n{\n\"type\"\t:\r\"x\",\n\"title\": \"demo: x\"}\t"}"#],
    );
}

#[test]
fn hyg_2_incomplete_payloads() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"payload":"{\"id\":\"x\""}"#,
            r#"{"payload":"[\"demo: x"}"#,
            r#"{"payload":"["#,
            r#"{"payload":"[] tail"}"#,
        ],
        &[r#"{"payload":"[\"demo: x\"]"}"#],
    );
}

#[test]
fn hyg_2_matching_delimiters() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"arguments":"[{]}"}"#,
            r#"{"input":"[}"}"#,
            r#"{"payload":[{"id":"x"]}"#,
        ],
        &[r#"{"arguments":"[{}]"}"#],
    );
}

#[test]
fn hyg_2_nested_encoded_containers() {
    for key in ["payload", "arguments", "input"] {
        let wrap = |s: &str| format!(r#"{{"content":{{"{key}":"{s}"}}}}"#);
        check_fields(
            Syntax::Json,
            &[&wrap(r#"{\"body\":\"raw\"}"#), &wrap("[] tail")],
            &[&wrap(r#"{\"body\":\"demo: x\"}"#)],
        );
    }
}

#[test]
fn hyg_2_yaml_plain_parentheses() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &[
                "payload: {type: a), body: raw}",
                "payload: [demo: a), raw]",
                "payload: {body: Some('raw')}",
            ],
            &[
                "payload: {type: a), body: demo: x}",
                "payload: {type: a(b, body: Some('demo: x')}",
            ],
        );
    }
}

#[test]
fn hyg_2_toml_comment_after_token() {
    check_fields(
        Syntax::Toml,
        &["payload = [1# ]\n, 'raw']"],
        &["payload = [true# ]\n, 'demo: x']"],
    );
}

#[test]
fn hyg_2_mixed_case_canonical_keys() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"tItLe":"raw"}"#,
            r#"{"tOoL_InPuT":{"body":"raw"}}"#,
            r#"{"firstUserMessage":"raw"}"#,
        ],
        &[r#"{"tItLe":"demo: x","payload":{"tYpE":"x"}}"#],
    );
}

#[test]
fn hyg_2_unicode_boundaries() {
    check_fields(
        Syntax::Json,
        &["\"title\"\u{2003}:\u{a0}\"raw\""],
        &["\"payload\": {\u{2003}\"type\":\u{a0}\"x\"}"],
    );
    check_fields(
        Syntax::Yaml,
        &["title:\u{2003}'raw'"],
        &["title:\u{2003}'demo: x'"],
    );
}

#[test]
fn hyg_2_yaml_doubled_quotes() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["title: '''raw'", "payload: ['''raw']"],
            &["payload: ['demo: it''s fine']"],
        );
    }
}

#[test]
fn hyg_2_toml_path_prefixes() {
    check_fields(
        Syntax::Toml,
        &["1.payload.body = 'raw'", "x = { -a.input.body = 'raw' }"],
        &["1.payload.id = 'x'", "-a.input.body = 'demo: x'"],
    );
}

#[test]
fn hyg_2_key_positions() {
    check_fields(
        Syntax::Script,
        &[
            "{x: 'demo: x', /* x */ title: 'raw'}",
            r#"{x: 'demo: {\"title\":\"raw\"}'}"#,
        ],
        &[
            "{title: \"demo: title: 'raw'\"}",
            "// title: 'raw'",
            "/* 'title': 'raw' */",
        ],
    );
    check_fields(
        Syntax::Yaml,
        &["- title: raw"],
        &[
            "summary: demo: title: words",
            "# title: raw",
            "title: 'demo: message: words'",
        ],
    );
    check_fields(
        Syntax::Toml,
        &["x = { title = 'raw' }"],
        &["title = \"demo: name = 'words'\"", "# input.body = 'raw'"],
    );
}

#[test]
fn hyg_2_scalar_boundaries() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["title: 1#raw", "Node { title: None, message: raw }"],
            &[
                "title: 1 # note",
                "Node { title: None, summary: false }",
                "summary: null # note",
            ],
        );
    }
}

#[test]
fn hyg_2_empty_blocks() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["title: |\n  raw", "payload:\n  body: >\n    raw"],
            &["title: |\n\nid: x", "payload:\n  body: >\n  type: x"],
        );
    }
}

#[test]
fn hyg_2_multiline_flow_scope() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["payload:\n  type: [\n    'x',\n  ]\n  body: raw"],
            &["payload:\n  type: [\n    'x',\n  ]\n  body: demo: x"],
        );
    }
}

#[test]
fn hyg_2_grapheme_rows() {
    for row in ["e\u{301}", "👩‍💻", "🇨🇦"] {
        check_fields(
            Syntax::Snap,
            &[&ratatui_buffer(row.chars().count() as u16, &[row])],
            &[&ratatui_buffer(2, &["é│"])],
        );
    }
}

#[test]
fn hyg_2_yaml_context_keeps_adjacent_fields_visible() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &[
                "title: null, raw words",
                "summary: demo: x > y\n  title: raw",
                "summary: demo: x 'quote\nmessage: raw",
                "payload:\n  body: null, words",
            ],
            &[
                "title: demo: a, message: words",
                "title: |\n  demo: first\n  message: words",
                "title: Some(None)",
                "payload: {type:\u{2003}'x', body:\u{2003}'demo: x'}",
            ],
        );
    }
}

#[test]
fn hyg_2_encoded_json_only_for_direct_member_strings() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"payload":["{\"body\":\"demo: x\"}"]}"#,
            r#"{"payload":"{\"type\":\"x\"}"#,
        ],
        &[r#"{"payload":{"arguments":"{\"type\":\"x\"}"}}"#],
    );
}

#[test]
fn hyg_2_multiline_field_boundaries() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &[
                "Node {\n title: None, message: raw }",
                "payload: {type: x), body: raw}",
            ],
            &[
                "Node {\n title: None, message: false }",
                "{\n 'title': null, summary: 1 }",
                "{\n \"title\": null, summary: 1 }",
            ],
        );
    }
}
