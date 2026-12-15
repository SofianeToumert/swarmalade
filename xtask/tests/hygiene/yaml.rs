//! YAML plain, block and flow scalars, mapping keys and block containers.

use crate::container::{container_leaks, string_leaks};
use crate::lex::{
    Syntax, is_json_scalar, is_word_byte, line_end, read_string, skip_blanks, skip_ws,
    whitespace_len,
};
use crate::policy::{is_structural_leaf_key, member_key_leaks, normalize_key};

/// Whether a quote at `p` inside a YAML flow container opens a quoted scalar:
/// only at the start of a scalar (after `[`, `{`, `(`, `,`, `:`, a line start
/// or the start of the text, blanks skipped). Elsewhere (`it's`) it is part of
/// a plain scalar.
pub(crate) fn yaml_quote_opens(b: &[u8], p: usize) -> bool {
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

/// A Debug tuple opens after an identifier. Parentheses in a YAML
/// plain scalar have no structural meaning.
pub(crate) fn debug_paren(b: &[u8], p: usize) -> bool {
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

pub(crate) fn yaml_comment(b: &[u8], p: usize) -> bool {
    b[p] == b'#' && (p == 0 || b[p - 1].is_ascii_whitespace())
}

/// Whether the bare token `b[p..j]` inside a YAML flow container is a plain
/// scalar that is free text. Literals, numbers and `...` pass, and so does what
/// Rust `Debug` prints bare: a name before `(` or `{`, and a whole entry that
/// is one identifier starting with an upper-case letter (`None`, `Reset`).
pub(crate) fn yaml_flow_scalar_leaks(b: &[u8], p: usize, j: usize) -> bool {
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

/// A plain mapping key and the position of its separating colon. Spaces
/// belong to the key, and colons inside a timestamp are scalar content.
pub(crate) fn plain_key(b: &[u8], p: usize, flow: bool) -> Option<(&[u8], usize)> {
    for j in p..b.len() {
        let c = b[j];
        if matches!(c, b'\n' | b'\r') || yaml_comment(b, j) || (flow && b",[]{}".contains(&c)) {
            break;
        }
        if c == b':'
            && (j + 1 == b.len()
                || whitespace_len(b, j + 1) > 0
                || (flow && b",[]{}".contains(&b[j + 1])))
        {
            return Some((b[p..j].trim_ascii_end(), j));
        }
    }
    None
}

/// A YAML mapping key found by `yaml_key_at`.
struct YamlKey {
    /// The normalised key.
    key: String,
    /// The index past the `:`.
    after: usize,
    /// Whether the raw key could hold free text (`member_key_leaks`).
    leaks: bool,
}

/// A YAML mapping key at `p` (bare or quoted) followed by `:` and a blank or
/// the end of the line.
fn yaml_key_at(b: &[u8], p: usize, syn: Syntax) -> Option<YamlKey> {
    let (key, end) = match read_string(b, p, 0, syn) {
        Some(s) => (&b[s.start..s.end], s.next),
        None => plain_key(b, p, false)?,
    };
    let end = skip_blanks(b, end);
    if key.is_empty() || b.get(end) != Some(&b':') {
        return None;
    }
    (end + 1 == b.len() || whitespace_len(b, end + 1) > 0).then(|| YamlKey {
        key: normalize_key(&String::from_utf8_lossy(key)),
        after: end + 1,
        leaks: member_key_leaks(key),
    })
}

/// A YAML block-style container (a nested mapping or sequence) under the key
/// `outer` at column `key_col`, from `p`, the start of the next line. Its lines
/// are those indented deeper than the key, and `- ` items at the key's column.
/// Every leaf follows the payload-container rule, its key being the nearest
/// enclosing mapping key, else `outer`.
pub(crate) fn yaml_block_container_leaks(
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
            Some(k) if k.leaks => return true,
            Some(k) => (Some(k.key), skip_blanks(b, k.after)),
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
                if !is_structural_leaf_key(&leaf)
                    && plain_value_leaks(&yaml_plain_value(b, value, false, false, col))
                {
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
pub(crate) fn yaml_block_scalar(b: &[u8], p: usize, col: usize) -> (bool, usize) {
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

/// Whether a YAML plain scalar (`yaml_plain_value`) is free text: neither a
/// literal, a number nor `demo:` vocabulary.
pub(crate) fn plain_value_leaks(v: &str) -> bool {
    let literal = matches!(
        v.to_ascii_lowercase().as_str(),
        "" | "null" | "~" | "true" | "false" | "none"
    ) || v.parse::<f64>().is_ok();
    !(literal || v.starts_with("demo:"))
}

/// The YAML plain scalar at `p`, trimmed. A YAML scalar ends before a comment
/// or the next flow or Debug field.
pub(crate) fn yaml_plain_value(
    b: &[u8],
    p: usize,
    flow: bool,
    wrapped: bool,
    col: usize,
) -> String {
    // Fold non-empty continuation lines before matching a closed-set code.
    let mut text = String::new();
    let mut start = p;
    loop {
        let end = (start..b.len())
            .find(|&m| {
                b[m] == b'\n'
                    || (flow && b",]}".contains(&b[m]))
                    || (wrapped && b[m] == b')')
                    || yaml_comment(b, m)
            })
            .unwrap_or(b.len());
        let part = String::from_utf8_lossy(&b[start..end]);
        if !part.trim().is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(part.trim());
        }
        if b.get(end) != Some(&b'\n') {
            break;
        }
        let line = end + 1;
        start = skip_blanks(b, line);
        if matches!(b.get(start), None | Some(b'#'))
            || (!flow && start - line <= col && !matches!(b[start], b'\r' | b'\n'))
        {
            break;
        }
    }
    text
}
