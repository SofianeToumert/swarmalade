//! Lexing shared by every syntax: strings, whitespace, comments, separators.

pub(crate) fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

pub(crate) fn is_key_byte(b: u8) -> bool {
    is_word_byte(b) || b == b'-'
}

fn backslashes_before(b: &[u8], i: usize) -> usize {
    b[..i].iter().rev().take_while(|&&c| c == b'\\').count()
}

/// The nesting depth of the `"` at `i`: 0 for a plain JSON quote, 1 for a
/// quote escaped once inside a JSON string (`\"`), `None` for anything else.
pub(crate) fn quote_depth(b: &[u8], i: usize) -> Option<u8> {
    match backslashes_before(b, i) {
        k if k.is_multiple_of(2) => Some(0),
        k if k % 4 == 1 => Some(1),
        _ => None,
    }
}

/// A JSON key whose opening `"` is at `i`, plain or escaped once: its
/// depth (`quote_depth`), the index past its name, and the index past its
/// closing quote. The name is an identifier (`ident_end`).
pub(crate) fn json_key_at(b: &[u8], i: usize) -> Option<(u8, usize, usize)> {
    let depth = quote_depth(b, i)?;
    let start = i + 1;
    let j = ident_end(b, start);
    if j == start {
        return None;
    }
    let mut q = j;
    while q < b.len() && b[q] == b'\\' {
        q += 1;
    }
    (b.get(q) == Some(&b'"') && q - j == usize::from(depth)).then_some((depth, j, q + 1))
}

/// How a file's keys and values are written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Syntax {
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
    pub(crate) fn bare_keys(self) -> bool {
        self != Syntax::Json
    }

    pub(crate) fn yaml(self) -> bool {
        matches!(self, Syntax::Yaml | Syntax::Snap)
    }
}

/// A string literal: its content (after TOML's trimming) is `b[start..end]`,
/// and `next` is the index just past its closing delimiter.
pub(crate) struct Str {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) next: usize,
    /// A plain double-quoted, single-line string at depth 0.
    pub(crate) plain_double: bool,
}

impl Str {
    /// Empty, or `demo:` vocabulary.
    pub(crate) fn synthetic(&self, b: &[u8]) -> bool {
        self.start >= self.end || b[self.start..self.end].starts_with(b"demo:")
    }
}

/// The string literal opening at `p`, at `depth`. At depth 1 a string opens
/// with `\"` and closes at the next quote escaped once; a plain quote there
/// ends the enclosing string. Outside JSON, single quotes open strings too,
/// in scripts backtick template literals do (closing at an unescaped backtick),
/// and TOML triple-quoted strings drop a newline right after the opening
/// delimiter and, in `"""`, a line-ending backslash with the whitespace after it.
pub(crate) fn read_string(b: &[u8], p: usize, depth: u8, syn: Syntax) -> Option<Str> {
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

pub(crate) fn whitespace_len(b: &[u8], p: usize) -> usize {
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

pub(crate) fn skip_ws(b: &[u8], mut p: usize) -> usize {
    loop {
        let n = whitespace_len(b, p);
        if n == 0 {
            return p;
        }
        p += n;
    }
}

pub(crate) fn skip_encoded_ws(b: &[u8], mut p: usize) -> usize {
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
pub(crate) fn script_comment_end(b: &[u8], p: usize) -> Option<usize> {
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
pub(crate) fn skip_gap(b: &[u8], mut p: usize, syn: Syntax) -> usize {
    loop {
        p = skip_ws(b, p);
        match script_comment_end(b, p).filter(|_| syn == Syntax::Script) {
            Some(end) => p = end,
            None => return p,
        }
    }
}

pub(crate) fn skip_blanks(b: &[u8], mut p: usize) -> usize {
    while !matches!(b.get(p), None | Some(b'\r' | b'\n')) {
        let n = whitespace_len(b, p);
        if n == 0 {
            break;
        }
        p += n;
    }
    p
}

pub(crate) fn ident_end(b: &[u8], p: usize) -> usize {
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
pub(crate) fn skip_wrappers(b: &[u8], mut p: usize, syn: Syntax) -> usize {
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
pub(crate) fn separator(b: &[u8], after: usize, syn: Syntax) -> Option<usize> {
    let p = skip_gap(b, after, syn);
    match b.get(p) {
        Some(b':') if b.get(p + 1) != Some(&b':') => Some(p + 1),
        Some(b'=') if syn == Syntax::Toml => Some(p + 1),
        _ => None,
    }
}

pub(crate) fn key_separator(b: &[u8], after: usize, depth: u8, syn: Syntax) -> Option<usize> {
    if depth == 1 {
        separator(b, skip_encoded_ws(b, after), Syntax::Json).map(|p| skip_encoded_ws(b, p))
    } else {
        separator(b, after, syn)
    }
}

/// Whether a JSON scalar token (outside a string) is a literal, a number or a
/// `...` placeholder, not hidden text.
pub(crate) fn is_json_scalar(token: &[u8]) -> bool {
    let t = String::from_utf8_lossy(token);
    matches!(&*t, "true" | "false" | "null")
        || t.parse::<f64>().is_ok()
        || t.chars().all(|c| c == '.' || c == '…')
}

/// The end of the line holding `p` (its `\n`, or the end of the text).
pub(crate) fn line_end(b: &[u8], p: usize) -> usize {
    b[p.min(b.len())..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(b.len(), |n| p + n)
}
