//! Locate reasons whose sibling hook_event_name makes them free text (CLH-15).
use crate::lex::{
    Syntax, ident_end, is_key_byte, json_key_at, key_separator, line_end, read_string, skip_blanks,
    skip_encoded_ws, skip_gap, skip_wrappers, skip_ws, whitespace_len,
};
use crate::policy::normalize_key;
use crate::toml::{toml_event_key, toml_key_with_strings};
use crate::yaml::{
    debug_paren, yaml_block_scalar, yaml_comment, yaml_plain_value, yaml_quote_opens,
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Mapping {
    direct: Event,
    dotted: HashMap<Vec<String>, Event>,
}

#[derive(Default)]
struct Event {
    denied: bool,
    reasons: Vec<usize>,
}

impl Mapping {
    fn finish(self, out: &mut HashSet<usize>) {
        for event in std::iter::once(self.direct).chain(self.dotted.into_values()) {
            if event.denied {
                out.extend(event.reasons);
            }
        }
    }
}

/// Defer the decision until the mapping closes so field order is irrelevant.
/// Offsets refer to the opening quote (also for once-escaped JSON) or bare key.
pub(crate) fn denial_reasons(text: &str, syn: Syntax) -> HashSet<usize> {
    let mut out = HashSet::new();
    if !text.contains("PermissionDenied") {
        return out;
    }
    if syn == Syntax::Json {
        json_denials(text.as_bytes(), 0, &mut out);
    } else {
        collect(text.as_bytes(), syn, &mut out);
    }
    out
}

/// JSON, plain or escaped once. Each key is taken where it is anchored
/// (`json_key_at`), as the field pass finds it, and its object is named by the
/// closer a walk from the key ends at (`object_end`), so an odd quote in prose
/// before the object shifts nothing.
fn json_denials(b: &[u8], base: usize, out: &mut HashSet<usize>) {
    let mut reasons = Vec::new();
    let mut denied = HashSet::new();
    for (i, _) in b.iter().enumerate().filter(|&(_, &c)| c == b'"') {
        let Some((depth, j, after)) = json_key_at(b, i) else {
            continue;
        };
        let Some(value) = key_separator(b, after, depth, Syntax::Json) else {
            continue;
        };
        let value = if depth == 1 {
            skip_encoded_ws(b, value)
        } else {
            skip_ws(b, value)
        };
        match normalize_key(&String::from_utf8_lossy(&b[i + 1..j])).as_str() {
            "reason" => reasons.push((object_end(b, value, depth), base + i)),
            "hook_event_name"
                if read_string(b, value, depth, Syntax::Json)
                    .is_some_and(|s| &b[s.start..s.end] == b"PermissionDenied") =>
            {
                denied.insert(object_end(b, value, depth));
            }
            _ => {}
        }
    }
    out.extend(
        reasons
            .into_iter()
            .filter(|(close, _)| denied.contains(close))
            .map(|(_, offset)| offset),
    );
}

/// The index of the `}` or `]` closing the JSON object or array that holds
/// `p`, skipping strings and nested containers; at depth 1 the plain quote
/// ending the enclosing string closes it too. Else the end of the text.
fn object_end(b: &[u8], mut p: usize, depth: u8) -> usize {
    let mut nested = 0usize;
    while p < b.len() {
        if let Some(s) = read_string(b, p, depth, Syntax::Json) {
            if s.next == s.end && depth == 1 {
                return s.next;
            }
            p = s.next;
            continue;
        }
        match b[p] {
            b'"' if depth == 1 => return p,
            b'{' | b'[' => nested += 1,
            b'}' | b']' if nested == 0 => return p,
            b'}' | b']' => nested -= 1,
            _ => {}
        }
        p += 1;
    }
    b.len()
}

/// Every syntax but JSON. Flow containers close only on their own closer; in
/// YAML a `(` opens one only as a `Debug` tuple (`debug_paren`).
fn collect(b: &[u8], syn: Syntax, out: &mut HashSet<usize>) {
    let mut flow = Vec::<(u8, Mapping)>::new();
    let mut blocks = vec![(0, Mapping::default())];
    let mut i = 0;
    let mut line = 0;
    while i < b.len() {
        let first = i == 0;
        i = skip_gap(b, i, syn);
        if i == b.len() {
            break;
        }
        if (syn.yaml() && yaml_comment(b, i)) || (syn == Syntax::Toml && b[i] == b'#') {
            i = line_end(b, i);
            continue;
        }
        if flow.is_empty()
            && (syn.yaml() || syn == Syntax::Toml)
            && (first || b[line..i].contains(&b'\n'))
        {
            line += b[line..i]
                .iter()
                .rposition(|&c| c == b'\n')
                .map_or(0, |n| n + 1);
            if syn.yaml() {
                let item = b[i] == b'-' && whitespace_len(b, i + 1) > 0;
                if item {
                    i = skip_blanks(b, i + 1);
                }
                let col = i - line;
                while blocks.last().is_some_and(|(c, _)| {
                    *c > col || (*c == col && (item || b[i..].starts_with(b"---")))
                }) {
                    if let Some((_, m)) = blocks.pop() {
                        m.finish(out);
                    }
                }
                if blocks.last().is_none_or(|(c, _)| *c < col) {
                    blocks.push((col, Mapping::default()));
                }
                if i == b.len() {
                    break;
                }
            } else if syn == Syntax::Toml && b[i] == b'[' {
                std::mem::take(&mut blocks[0].1).finish(out);
                i = line_end(b, i);
                continue;
            }
        }
        let start = i;
        let raw = if let Some(s) = read_string(b, i, 0, syn)
            .filter(|_| flow.is_empty() || !syn.yaml() || yaml_quote_opens(b, i))
        {
            let body = &b[s.start..s.end];
            if body.contains(&b'\\') {
                json_denials(body, s.start, out);
            }
            i = s.next;
            body
        } else if syn.bare_keys() && is_key_byte(b[i]) {
            i = ident_end(b, i);
            &b[start..i]
        } else {
            match b[i] {
                b'{' => flow.push((b'}', Mapping::default())),
                b'[' => flow.push((b']', Mapping::default())),
                b'(' if !syn.yaml() || debug_paren(b, i) => flow.push((b')', Mapping::default())),
                c if flow.last().is_some_and(|&(close, _)| close == c) => {
                    if let Some((_, m)) = flow.pop() {
                        m.finish(out);
                    }
                }
                _ => {}
            }
            i += 1;
            continue;
        };
        // Dotted keys share an event only within the same table or flow
        // mapping and with identical parent segments. Quoted dots are literal.
        let mut parents = Vec::new();
        let (key, start) = if syn == Syntax::Toml && b.get(skip_blanks(b, i)) == Some(&b'.') {
            let (mut segments, last, end) =
                toml_key_with_strings(b, start, |quote, body, offset| {
                    // The first segment was already scanned above.
                    if offset >= i && body.contains(&b'\\') {
                        json_denials(body, offset, out);
                    }
                    toml_event_key(quote, body)
                });
            let Some(leaf) = segments.pop() else { continue };
            parents = segments;
            i = end;
            (normalize_key(&leaf), last)
        } else {
            (normalize_key(&String::from_utf8_lossy(raw)), start)
        };
        let Some(after) = key_separator(b, i, 0, syn) else {
            continue;
        };
        let in_flow = !flow.is_empty();
        let Some(mapping) = flow
            .last_mut()
            .map(|(_, m)| m)
            .or_else(|| blocks.last_mut().map(|(_, m)| m))
        else {
            continue;
        };
        let mapping = if parents.is_empty() {
            &mut mapping.direct
        } else {
            mapping.dotted.entry(parents).or_default()
        };
        match key.as_str() {
            "reason" => mapping.reasons.push(start),
            "hook_event_name" => {
                let raw = skip_gap(b, after, syn);
                let p = skip_wrappers(b, raw, syn);
                mapping.denied |= match read_string(b, p, 0, syn) {
                    Some(s) => &b[s.start..s.end] == b"PermissionDenied",
                    None => {
                        syn.yaml()
                            && yaml_plain_value(b, p, in_flow, p != raw, start - line)
                                == "PermissionDenied"
                    }
                };
            }
            _ => {}
        }
        // Block scalars may contain quotes, delimiters or event-like text.
        i = if syn.yaml() && !in_flow {
            let value = skip_blanks(b, after);
            match b.get(value) {
                Some(b'|' | b'>') => yaml_block_scalar(b, value, start - line).1,
                Some(b'{' | b'[' | b'"' | b'\'' | b'(') => value,
                _ => line_end(b, value),
            }
        } else {
            after
        };
    }
    let flow = flow.into_iter().map(|(_, m)| m);
    for m in flow.chain(blocks.into_iter().map(|(_, m)| m)) {
        m.finish(out);
    }
}
