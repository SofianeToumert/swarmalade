//! The payload-container walk: every string leaf at any depth must be `demo:`.

use crate::lex::{
    Str, Syntax, is_json_scalar, is_key_byte, key_separator, line_end, read_string,
    script_comment_end, separator, skip_encoded_ws, skip_ws, whitespace_len,
};
use crate::policy::{
    is_structural_leaf_key, member_key_leaks, member_segments_leak, normalize_key,
};
use crate::toml::toml_key_path;
use crate::yaml::{debug_paren, plain_key, yaml_comment, yaml_flow_scalar_leaks, yaml_quote_opens};
use std::ops::ControlFlow::{self, Break, Continue};

/// Only a container-only member may encode a complete JSON object or array.
pub(crate) fn string_leaks(b: &[u8], s: &Str, key: &str) -> bool {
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
    entry_start: bool,
    close: u8,
    key: Option<String>,
}

/// One move of a `Walk`: `Break` ends the walk with its result (whether it
/// leaks, and the index it stops at), `Continue` goes on at the given index.
type Step = ControlFlow<(bool, usize), usize>;

/// A walk over one container (`container_leaks`).
struct Walk<'a> {
    b: &'a [u8],
    depth: u8,
    syn: Syntax,
    /// The key of the leaves outside any member key.
    outer: &'a str,
    /// Return at the first leak, else go on to the container's end.
    stop_at_leak: bool,
    /// The open containers, innermost last.
    frames: Vec<Frame>,
    /// Whether a leak was seen (only kept when the walk goes on after one).
    leaked: bool,
    /// Before this index, inside a one-line TOML key path with no separator
    /// after it: its suffixes have none either.
    no_key_before: usize,
}

/// Walks the container (`{`, `[` or a `Debug` `(`) at `p` and returns whether
/// a string leaf at any depth is neither empty nor `demo:` vocabulary while
/// its key (the nearest enclosing member key, else `outer`) is not a
/// structural leaf key; and the index just past the container, or past the
/// first leak. In JSON, a bare token that is not a literal or a number counts
/// as a leak. In YAML a plain scalar is a string leaf too
/// (`yaml_flow_scalar_leaks`); a quote opens a YAML string only at the start
/// of a scalar, and a `,` ends a YAML flow entry, so the next entry inherits
/// no `key: value` key. Comments are skipped: in TOML from any `#` outside a
/// string, in YAML from a `#` after whitespace, to the end of the line, and in
/// scripts `//` to the end of the line and `/* ... */`. TOML keys are key
/// paths (`a."b".c`), named by their last segment.
pub(crate) fn container_leaks(
    b: &[u8],
    p: usize,
    depth: u8,
    syn: Syntax,
    outer: &str,
) -> (bool, usize) {
    Walk::new(b, depth, syn, outer, true).run(p)
}

/// `container_leaks` at depth 0, going on to the container's end after a
/// leak: whether any leaf leaks, and the index just past the container.
pub(crate) fn container_walk_to_end(b: &[u8], p: usize, syn: Syntax, outer: &str) -> (bool, usize) {
    Walk::new(b, 0, syn, outer, false).run(p)
}

impl<'a> Walk<'a> {
    fn new(b: &'a [u8], depth: u8, syn: Syntax, outer: &'a str, stop_at_leak: bool) -> Self {
        Walk {
            b,
            depth,
            syn,
            outer,
            stop_at_leak,
            frames: Vec::new(),
            leaked: false,
            no_key_before: 0,
        }
    }

    fn run(mut self, mut p: usize) -> (bool, usize) {
        while p < self.b.len() {
            p = self.skip_gap(p);
            if p == self.b.len() {
                break;
            }
            let entry_start = self
                .frames
                .last_mut()
                .is_some_and(|f| std::mem::replace(&mut f.entry_start, self.b[p] == b','));
            let step = self
                .delimiter(p)
                .or_else(|| self.toml_key(p))
                .or_else(|| self.quoted(p))
                .unwrap_or_else(|| self.bare_token(p, entry_start));
            match step {
                Continue(next) => p = next,
                Break(result) => return result,
            }
        }
        (true, self.b.len())
    }

    /// The key of a leaf here: the nearest enclosing member key, else `outer`.
    fn leaf_key(&self) -> String {
        self.frames
            .iter()
            .rev()
            .find_map(|f| f.key.clone())
            .unwrap_or_else(|| self.outer.to_string())
    }

    /// Names the innermost open container's current member.
    fn set_key(&mut self, key: String) {
        if let Some(frame) = self.frames.last_mut() {
            frame.key = Some(key);
        }
    }

    /// The only leak handler: a leak stops the walk at `at` when
    /// `stop_at_leak`, else it is recorded and the walk goes on at `next`.
    fn step(&mut self, leaks: bool, at: usize, next: usize) -> Step {
        if leaks && self.stop_at_leak {
            return Break((true, at));
        }
        self.leaked |= leaks;
        Continue(next)
    }

    /// Skips whitespace (encoded whitespace too at depth 1) and comments.
    fn skip_gap(&self, mut p: usize) -> usize {
        let (b, syn) = (self.b, self.syn);
        loop {
            p = if self.depth == 1 {
                skip_encoded_ws(b, p)
            } else {
                skip_ws(b, p)
            };
            if p == b.len() {
                return p;
            }
            let comment =
                (syn == Syntax::Toml && b[p] == b'#') || (syn.yaml() && yaml_comment(b, p));
            if comment {
                p = line_end(b, p);
                continue;
            }
            if let Some(end) = script_comment_end(b, p).filter(|_| syn == Syntax::Script) {
                p = end;
                continue;
            }
            return p;
        }
    }

    /// A container delimiter or a separator at `p`, if there is one.
    fn delimiter(&mut self, p: usize) -> Option<Step> {
        let (b, syn) = (self.b, self.syn);
        match b[p] {
            b'(' if syn.yaml() && !debug_paren(b, p) => None,
            b'{' | b'[' | b'(' => {
                if b[p] == b'(' && syn == Syntax::Json {
                    return Some(Break((true, p)));
                }
                let close = match b[p] {
                    b'{' => b'}',
                    b'[' => b']',
                    _ => b')',
                };
                self.frames.push(Frame {
                    close,
                    key: None,
                    entry_start: true,
                });
                Some(Continue(p + 1))
            }
            b'}' | b']' | b')'
                if b[p] != b')'
                    || !syn.yaml()
                    || self.frames.last().is_some_and(|f| f.close == b')') =>
            {
                if self.frames.pop().is_none_or(|f| f.close != b[p]) {
                    return Some(Break((true, p + 1)));
                }
                if self.frames.is_empty() {
                    return Some(Break((self.leaked, p + 1)));
                }
                Some(Continue(p + 1))
            }
            b'"' if self.depth == 1 => Some(Break((true, p))),
            b',' if syn.yaml() => {
                // A flow entry ends: the next one inherits no `key: value`
                // key, its leaves being checked under a non-structural key.
                if let Some(level @ Some(_)) = self.frames.last_mut().map(|f| &mut f.key) {
                    *level = Some(String::new());
                }
                Some(Continue(p + 1))
            }
            c if c.is_ascii_whitespace() || c == b',' || c == b':' || c == b'=' => {
                Some(Continue(p + 1))
            }
            b'\\' if self.depth == 1 && b.get(p + 1) != Some(&b'"') => Some(Break((true, p))),
            _ => None,
        }
    }

    /// A TOML key path followed by its separator at `p`, if there is one.
    fn toml_key(&mut self, p: usize) -> Option<Step> {
        if self.syn != Syntax::Toml || p < self.no_key_before {
            return None;
        }
        let b = self.b;
        let (segments, end) = toml_key_path(b, p);
        if let (Some(last), Some(after)) = (segments.last(), separator(b, end, self.syn)) {
            self.set_key(normalize_key(last));
            return Some(self.step(member_segments_leak(&segments), after, after));
        }
        if !b[p..end].contains(&b'\n') {
            self.no_key_before = end;
        }
        None
    }

    /// A quoted member key or string leaf at `p`, if a string opens there.
    fn quoted(&mut self, p: usize) -> Option<Step> {
        let (b, syn, depth) = (self.b, self.syn, self.depth);
        let quote_opens = !syn.yaml() || yaml_quote_opens(b, p);
        let s = read_string(b, p, depth, syn).filter(|_| quote_opens)?;
        if s.next == s.end {
            return Some(Break((true, s.next))); // the enclosing string ends
        }
        if let Some(after) = key_separator(b, s.next, depth, syn) {
            let raw = &b[s.start..s.end];
            self.set_key(normalize_key(&String::from_utf8_lossy(raw)));
            return Some(self.step(member_key_leaks(raw), s.next, after));
        }
        let key = self.leaf_key();
        let direct = self.frames.last().is_some_and(|f| f.key.is_some());
        let leaks = string_leaks(
            b,
            &s,
            if direct || is_structural_leaf_key(&key) {
                &key
            } else {
                ""
            },
        );
        Some(self.step(leaks, s.next, s.next))
    }

    /// A bare token at `p`: a key in bare-key syntaxes, else a scalar.
    fn bare_token(&mut self, p: usize, entry_start: bool) -> Step {
        let (b, syn) = (self.b, self.syn);
        if syn.yaml() && b[p..].starts_with(b"demo:") {
            // A plain `demo:` scalar, up to the end of its flow entry.
            return Continue(
                (p..b.len())
                    .find(|&m| {
                        b",]}\n".contains(&b[m])
                            || yaml_comment(b, m)
                            || (b[m] == b')' && self.frames.last().is_some_and(|f| f.close == b')'))
                    })
                    .unwrap_or(b.len()),
            );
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
                || (c == b')'
                    && (!syn.yaml() || self.frames.last().is_some_and(|f| f.close == b')')))
                || (b"\"'".contains(&c) && !syn.yaml())
                || (syn == Syntax::Script && c == b'`')
                || (syn == Syntax::Script && m > p && script_comment_end(b, m).is_some())
        };
        let mut j = p;
        while j < b.len() && !ends_token(j) {
            j += 1;
        }
        let j = j.max(p + 1);
        // In a YAML flow, a word before a `:` and a blank, a flow indicator or
        // the end is a key wherever it stands in its entry, as a plain scalar
        // cannot hold `: ` (`{type: x body: real}`). At the start of an entry
        // a word before any `:` is a key too (`{body:real}`), though YAML
        // would read one scalar. In TOML a word before a separator is a key
        // even with bytes a bare key cannot hold (`a+b = 'x'`), which
        // `toml_key` leaves alone.
        let yaml_word = syn.yaml() && is_key_byte(b[p]);
        let toml_word = syn == Syntax::Toml && is_key_byte(b[p]);
        if (syn == Syntax::Script || yaml_word || toml_word)
            && let Some(after) = separator(b, j, syn)
        {
            let key = normalize_key(&String::from_utf8_lossy(&b[p..j]));
            let value_starts = flow_value_starts(b, after);
            // Only a stricter reading: a structural word with no blank after
            // its `:` and another `:` later in its entry is read as YAML
            // reads it (`{id:real q: a}`, `{type:a:b}`).
            let scalar = is_structural_leaf_key(&key) && entry_has_colon(b, after);
            let is_key = !syn.yaml() || value_starts || (entry_start && !scalar);
            if is_key {
                self.set_key(key);
                return self.step(member_key_leaks(&b[p..j]), j, after);
            }
        }
        // Else a plain key at the start of a YAML flow entry may hold spaces
        // or colons (`real question: 1`).
        if syn.yaml()
            && entry_start
            && let Some((raw, colon)) = plain_key(b, p, true)
        {
            self.set_key(normalize_key(&String::from_utf8_lossy(raw)));
            return self.step(member_key_leaks(raw), colon, colon + 1);
        }
        let leaks = match syn {
            Syntax::Json => !is_json_scalar(&b[p..j]),
            _ if syn.yaml() => {
                yaml_flow_scalar_leaks(b, p, j) && !is_structural_leaf_key(&self.leaf_key())
            }
            _ => false,
        };
        self.step(leaks, j, j)
    }
}

/// Whether a YAML flow value starts right after the `:` before `after`: a
/// blank, a flow indicator or the end follows it.
fn flow_value_starts(b: &[u8], after: usize) -> bool {
    b.get(after)
        .is_none_or(|c| whitespace_len(b, after) > 0 || b",[]{}".contains(c))
}

/// Whether a `:` follows `p` in its YAML flow entry (before a flow
/// indicator, a line end or a comment).
fn entry_has_colon(b: &[u8], p: usize) -> bool {
    b[p..]
        .iter()
        .enumerate()
        .take_while(|&(n, c)| !b",[]{}\r\n".contains(c) && !yaml_comment(b, p + n))
        .any(|(_, &c)| c == b':')
}
