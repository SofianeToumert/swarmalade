//! TOML key paths, values and `[table]` scopes.

use crate::container::{container_walk_to_end, string_leaks};
use crate::lex::{Syntax, ident_end, line_end, read_string, separator, skip_blanks, skip_ws};
use crate::policy::{checked_key, member_segments_leak, normalize_key};

/// A TOML key path at `p` (`a.b`, `"a"."b"`): its raw segments and the index
/// past it. An unclosed quoted segment ends the path before it.
pub(crate) fn toml_key_path(b: &[u8], p: usize) -> (Vec<String>, usize) {
    let (segments, _, end) = toml_key_offsets(b, p);
    (segments, end)
}

/// Also return the byte offset of the final segment for HYG-2 event matching.
pub(crate) fn toml_key_offsets(b: &[u8], p: usize) -> (Vec<String>, usize, usize) {
    toml_key_with_strings(b, p, |_, body, _| {
        String::from_utf8_lossy(body).into_owned()
    })
}

/// Keep the original body offsets available to scanners of quoted segments.
pub(crate) fn toml_key_with_strings(
    b: &[u8],
    mut p: usize,
    mut quoted: impl FnMut(u8, &[u8], usize) -> String,
) -> (Vec<String>, usize, usize) {
    let mut last = p;
    let mut segments = Vec::new();
    loop {
        p = skip_blanks(b, p);
        let (segment, end) = match read_string(b, p, 0, Syntax::Toml) {
            Some(s) if s.end == b.len() => break,
            Some(s) => (quoted(b[p], &b[s.start..s.end], s.start), s.next),
            None => {
                let j = ident_end(b, p);
                if j == p {
                    break;
                }
                (String::from_utf8_lossy(&b[p..j]).into_owned(), j)
            }
        };
        last = p;
        segments.push(segment);
        p = skip_blanks(b, end);
        if b.get(p) != Some(&b'.') {
            break;
        }
        p += 1;
    }
    (segments, last, p)
}

/// Only basic strings interpret escapes. Keep malformed segments verbatim.
pub(crate) fn toml_event_key(quote: u8, body: &[u8]) -> String {
    let raw = String::from_utf8_lossy(body);
    if quote == b'"'
        && raw.contains('\\')
        && let Some(key) = decode_basic_key(&raw)
    {
        return key;
    }
    raw.into_owned()
}

fn decode_basic_key(raw: &str) -> Option<String> {
    let mut key = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            key.push(c);
            continue;
        }
        key.push(match chars.next()? {
            c @ ('"' | '\\') => c,
            'b' => '\x08',
            't' => '\t',
            'n' => '\n',
            'f' => '\x0c',
            'r' => '\r',
            'e' => '\x1b',
            kind @ ('x' | 'u' | 'U') => {
                let digits = match kind {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                let mut code = 0;
                for _ in 0..digits {
                    code = code * 16 + chars.next()?.to_digit(16)?;
                }
                char::from_u32(code)?
            }
            _ => return None,
        });
    }
    Some(key)
}

/// A TOML value at `v`, a leaf of a payload container under the key `leaf`:
/// whether it leaks, and the index past it (past a whole container, leak or
/// not, so that the table walk resumes after it).
pub(crate) fn toml_value_leaks(b: &[u8], v: usize, leaf: &str) -> (bool, usize) {
    match read_string(b, v, 0, Syntax::Toml) {
        Some(s) => (string_leaks(b, &s, leaf), s.next),
        None if matches!(b.get(v), Some(b'{' | b'[')) => {
            container_walk_to_end(b, v, Syntax::Toml, leaf)
        }
        None => (false, v), // numbers, booleans, dates
    }
}

/// The first checked segment of a TOML key path: its index and its normalised
/// key. The segments after it are member keys of the payload container it opens.
pub(crate) fn first_checked(segments: &[String]) -> Option<(usize, String)> {
    segments
        .iter()
        .enumerate()
        .find_map(|(i, s)| checked_key(s).map(|k| (i, k)))
}

/// TOML tables: a `[table]` or `[[table]]` header with a checked key in its
/// path opens a payload container that lasts until the next header. Each leaf
/// follows the payload-container rule under its last key segment. Returns the
/// container keys that leak.
pub(crate) fn toml_table_leaks(b: &[u8]) -> Vec<String> {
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
            let first = first_checked(&segments);
            if let Some((k, scope)) = &first
                && member_segments_leak(&segments[k + 1..])
            {
                found.push(scope.clone());
            }
            table = first.map(|(_, s)| s);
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
        if let Some(scope) = &table
            && (leaks || member_segments_leak(&segments))
        {
            found.push(scope.clone());
        }
        p = line_end(b, next);
    }
    found
}
