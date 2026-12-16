//! Which keys are checked (free text, closed sets, payload containers) and how keys normalise.

use crate::lex::is_key_byte;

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
    // Claude registry `formerNames` (privacy.md CLR-2): earlier provider
    // names, an array, so walked as a payload container.
    "former_names",
    // Claude registry `tmux` (session, window and pane; the session name is
    // user text) and `waitingFor` (privacy.md CLR-3, dropped).
    "tmux",
    "waiting_for",
];

/// Keys whose string value, outside a payload container, must be one of a
/// closed set of provider codes or, like a free-text value, empty or `demo:`
/// (HYG-2). Each key has ONE set shared by every event: a value observed on
/// any event passes on all events, whatever the sibling `hook_event_name`
/// (`reason: resume` passes on `Interrupt`). The per-value comments only cite
/// where each value was observed. Claude `reason`: the `Interrupt` set
/// (privacy.md CLH-14) and the `SessionEnd` values the fixtures hold. The only
/// per-event rule is the `PermissionDenied` tie (CLH-15, `events.rs`): there
/// `reason` is free text and no closed value passes. Inside a payload
/// container the key is an ordinary leaf.
const CLOSED_SET_FIELDS: &[(&str, &[&str])] = &[(
    "reason",
    &[
        "stop",
        "permission_denied",
        "rewind",
        "other",
        "prompt_input_exit",
        // Claude `SessionEnd`: `/clear` (fixture `claude/registry/clear`) and
        // an in-session `/resume` (fixture `claude/registry/resume-in-session`).
        "clear",
        "resume",
    ],
)];

/// The closed set of values of `key`, if it is a closed-set key.
fn closed_set(key: &str) -> Option<&'static [&'static str]> {
    CLOSED_SET_FIELDS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, s)| *s)
}

pub(crate) fn closed_set_member(key: &str, value: &[u8]) -> bool {
    closed_set(key).is_some_and(|set| set.iter().any(|v| v.as_bytes() == value))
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

/// Lower-cases a key and turns camelCase and kebab-case into snake_case:
/// `firstUserMessage` and `first-user-message` become `first_user_message`,
/// `TITLE` becomes `title`.
pub(crate) fn normalize_key(key: &str) -> String {
    let folded = key.to_ascii_lowercase().replace('-', "_");
    if FREE_TEXT_FIELDS.contains(&folded.as_str())
        || PAYLOAD_CONTAINERS.contains(&folded.as_str())
        || closed_set(&folded).is_some()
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

pub(crate) fn is_structural_leaf_key(key: &str) -> bool {
    STRUCTURAL_LEAF_KEYS.contains(&key) || key.ends_with("_id")
}

/// Whether a member key inside a payload container (its raw text) could hold
/// free text: it must be identifier-like (an ASCII letter or `_`, then letters,
/// digits, `_` or `-`) or `demo:` vocabulary. A container keyed by user text,
/// such as AskUserQuestion `answers` keyed by the question, fails (HYG-2).
pub(crate) fn member_key_leaks(raw: &[u8]) -> bool {
    let ident = raw
        .first()
        .is_some_and(|&c| c.is_ascii_alphabetic() || c == b'_')
        && raw.iter().all(|&c| is_key_byte(c));
    !(ident || raw.starts_with(b"demo:"))
}

/// Whether any of these key-path segments, all member keys of a payload
/// container, could hold free text (`member_key_leaks`).
pub(crate) fn member_segments_leak(segments: &[String]) -> bool {
    segments.iter().any(|s| member_key_leaks(s.as_bytes()))
}

/// The normalised key if it is a free-text key, a payload container or a
/// closed-set key.
pub(crate) fn checked_key(key: &str) -> Option<String> {
    let key = normalize_key(key);
    let listed = FREE_TEXT_FIELDS.contains(&key.as_str())
        || PAYLOAD_CONTAINERS.contains(&key.as_str())
        || closed_set(&key).is_some();
    listed.then_some(key)
}
