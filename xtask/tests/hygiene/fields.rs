//! Finds the checked keys in a file and whether their values leak (HYG-2).

use crate::container::{container_leaks, string_leaks};
use crate::lex::{
    Syntax, ident_end, is_key_byte, json_key_at, key_separator, line_end, read_string,
    script_comment_end, separator, skip_blanks, skip_gap, skip_wrappers, whitespace_len,
};
use crate::policy::{checked_key, closed_set_member, member_segments_leak, normalize_key};
use crate::snap::ratatui_buffer_content;
use crate::toml::{first_checked, toml_key_offsets, toml_table_leaks, toml_value_leaks};
use crate::yaml::{
    debug_paren, plain_value_leaks, yaml_block_container_leaks, yaml_block_scalar, yaml_comment,
    yaml_plain_value, yaml_quote_opens,
};

struct Scanner<'a> {
    b: &'a [u8],
    syn: Syntax,
    denial_reasons: std::collections::HashSet<usize>,
}

impl Scanner<'_> {
    /// Whether the value after the key `key`, which starts at `start` and ends at
    /// `after`, leaks free text. A string must be empty or `demo:`. An object or
    /// array value (a payload container) is walked at every depth
    /// (`container_leaks`, or `yaml_block_container_leaks` for a YAML block). A
    /// string value of a container-only key (`payload`, `arguments`, `input`) may
    /// instead be escaped JSON, walked the same way, that fills the whole string.
    fn value_leaks(&self, start: usize, after: usize, depth: u8, key: &str, flow: bool) -> bool {
        let (b, syn) = (self.b, self.syn);
        let allowed = |v: &[u8]| closed_set_member(key, v) && !self.denial_reasons.contains(&start);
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
            let closed = s.next != s.end && allowed(&b[s.start..s.end]);
            return !closed && string_leaks(b, &s, key);
        }
        match b.get(p) {
            Some(b'{' | b'[' | b'(') => container_leaks(b, p, depth, inner, key).0,
            Some(_) if syn.yaml() && depth == 0 => {
                let col = b[..start].iter().rev().take_while(|&&c| c != b'\n').count();
                let v = yaml_plain_value(b, p, flow, p != raw, col);
                !allowed(v.as_bytes()) && plain_value_leaks(&v)
            }
            _ => false, // null, numbers, booleans
        }
    }
}

/// Returns the checked keys (normalised) whose value leaks free text. Checks
/// quoted JSON keys and JSON keys escaped once inside a string
/// (`\"command\":\"...\"`). Outside JSON, also checks unquoted keys (`Syntax`).
pub(crate) fn free_text_leaks(text: &str, syn: Syntax) -> Vec<String> {
    // A byte order mark (U+FEFF) is invisible: it shifts no key's column.
    let text = text.replace('\u{feff}', "");
    let text = text.as_str();
    let b = text.as_bytes();
    let scanner = Scanner {
        b,
        syn,
        denial_reasons: crate::events::denial_reasons(text, syn),
    };
    let mut found = Vec::new();
    // Quoted JSON keys are checked even outside normal field positions.
    // Record their YAML flow context during the lexical pass.
    let mut flow_quotes = Vec::new();
    if syn.bare_keys() {
        scanner.bare_fields(&mut found, &mut flow_quotes);
    }
    for (i, _) in text.match_indices('"') {
        let Some((depth, j, after)) = json_key_at(b, i) else {
            continue;
        };
        let Some(key) = checked_key(&text[i + 1..j]) else {
            continue;
        };
        if scanner.value_leaks(i, after, depth, &key, flow_quotes.binary_search(&i).is_ok()) {
            found.push(key);
        }
    }
    if syn == Syntax::Toml {
        found.extend(toml_table_leaks(b));
    }
    found
}

impl Scanner<'_> {
    /// Scan syntactic field positions independently of the all-file JSON pass.
    /// Consume strings and comments as units so examples inside them are inert.
    fn bare_fields(&self, found: &mut Vec<String>, flow_quotes: &mut Vec<usize>) {
        let (b, syn) = (self.b, self.syn);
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
                let (segments, start, end) = toml_key_offsets(b, i);
                if let Some((last, parents)) = segments.split_last()
                    && let Some(after) = separator(b, end, syn)
                {
                    if let Some((k, scope)) = first_checked(parents)
                        && (toml_value_leaks(b, skip_blanks(b, after), &normalize_key(last)).0
                            || member_segments_leak(&segments[k + 1..]))
                    {
                        found.push(scope);
                    }
                    if let Some(key) = checked_key(last)
                        && self.value_leaks(start, end, 0, &key, !flow.is_empty())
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
                    && self.value_leaks(i, s.next, 0, &key, !flow.is_empty())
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
                        && !(syn == Syntax::Snap
                            && key == "content"
                            && ratatui_buffer_content(b, i))
                        && self.value_leaks(i, j, 0, &key, !flow.is_empty())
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
}

pub(crate) fn non_demo_free_text(text: &str) -> Vec<String> {
    free_text_leaks(text, Syntax::Json)
}
