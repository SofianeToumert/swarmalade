//! Codex hook trust key and hash vectors (`docs/privacy.md` INST-10, spike S7,
//! [#14](https://github.com/SofianeToumert/swarmalade/issues/14)).
//!
//! Each `tests/fixtures/codex/trust/<tv>/` holds a synthetic `config.toml` and
//! the `expected.json` entry for swarmalade's own handler. The test recomputes
//! the trust key and the SHA-256 hash from the TOML alone, following the
//! algorithm in `tests/fixtures/codex/trust/README.md`, and compares them with
//! the recorded values. swarmalade never writes `trusted_hash` (INST-5): this
//! only computes it.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::fs;

/// The 14 Codex 0.178.0 hook events: config table name, snake label, and
/// whether the event takes a matcher.
const EVENTS: &[(&str, &str, bool)] = &[
    ("PreModelRequest", "pre_model_request", false),
    ("PostModelRequest", "post_model_request", false),
    ("PreToolUse", "pre_tool_use", true),
    ("PermissionRequest", "permission_request", true),
    ("PostToolUse", "post_tool_use", true),
    ("PreCompact", "pre_compact", true),
    ("PostCompact", "post_compact", true),
    ("SessionStart", "session_start", true),
    ("SessionEnd", "session_end", true),
    ("UserPromptSubmit", "user_prompt_submit", false),
    ("SubagentStart", "subagent_start", true),
    ("SubagentStop", "subagent_stop", true),
    ("Stop", "stop", false),
    ("Interrupt", "interrupt", false),
];

/// The synthetic key source of the committed vectors (the real key embeds the
/// config file's own path, which never ships).
const SOURCE: &str = "/home/dev/.codex/config.toml";

/// `additionalContextLimit`'s default: a handler that sets it to this value
/// hashes as if unset.
const DEFAULT_CONTEXT_LIMIT: i64 = 2500;

const VECTORS: &[&str] = &["tv1", "tv2", "tv3", "tv4", "tv5", "tv6"];

/// One handler's trust identity, as Codex computes it.
#[derive(Debug)]
struct Entry {
    event: String,
    group_index: usize,
    handler_index: usize,
    key: String,
    canonical_json: String,
    digest: String,
}

/// The normalized handler: `type`, `command`, `timeout` (default 600;
/// `SessionEnd` and `Interrupt` default 1 and clamp to 1..=3), `async`, and the
/// optional fields when set.
fn normalize(event: &str, h: &Value) -> Option<Value> {
    if h.get("type")?.as_str()? != "command" {
        return None;
    }
    let command = h.get("command")?.as_str()?;
    if command.trim().is_empty() {
        return None;
    }
    let given = h.get("timeout").and_then(Value::as_i64);
    let timeout = if matches!(event, "SessionEnd" | "Interrupt") {
        given.unwrap_or(1).clamp(1, 3)
    } else {
        given.unwrap_or(600).max(1)
    };
    let mut out = Map::new();
    out.insert("type".into(), json!("command"));
    out.insert("command".into(), json!(command));
    out.insert("timeout".into(), json!(timeout));
    out.insert(
        "async".into(),
        json!(h.get("async").and_then(Value::as_bool).unwrap_or(false)),
    );
    for k in ["statusMessage", "onFailure"] {
        if let Some(v) = h.get(k) {
            out.insert(k.into(), v.clone());
        }
    }
    if h.get("includeWorkspaceRoots").and_then(Value::as_bool) == Some(true) {
        out.insert("includeWorkspaceRoots".into(), json!(true));
    }
    if let Some(v) = h.get("additionalContextLimit")
        && v.as_i64() != Some(DEFAULT_CONTEXT_LIMIT)
    {
        out.insert("additionalContextLimit".into(), v.clone());
    }
    Some(Value::Object(out))
}

/// Every handler's key and hash in a config: TOML, then JSON with every
/// object's keys sorted (serde_json's default map), compact, then SHA-256 as
/// `sha256:` and lowercase hex.
fn entries(config: &str) -> Vec<Entry> {
    let table: toml::Table = toml::from_str(config).unwrap();
    let doc = serde_json::to_value(table).unwrap();
    let mut out = Vec::new();
    for (event, label, has_matcher) in EVENTS {
        let Some(groups) = doc["hooks"][*event].as_array() else {
            continue;
        };
        for (gi, group) in groups.iter().enumerate() {
            let matcher = has_matcher.then(|| group.get("matcher").cloned()).flatten();
            let handlers = group["hooks"].as_array().cloned().unwrap_or_default();
            for (hi, h) in handlers.iter().enumerate() {
                let Some(handler) = normalize(event, h) else {
                    continue;
                };
                let mut ident = Map::new();
                ident.insert("event_name".into(), json!(label));
                ident.insert("hooks".into(), json!([handler]));
                if let Some(m) = &matcher {
                    ident.insert("matcher".into(), m.clone());
                }
                let canonical_json = serde_json::to_string(&Value::Object(ident)).unwrap();
                let hash = Sha256::digest(canonical_json.as_bytes());
                let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
                out.push(Entry {
                    event: (*event).to_owned(),
                    group_index: gi,
                    handler_index: hi,
                    key: format!("{SOURCE}:{label}:{gi}:{hi}"),
                    canonical_json,
                    digest: format!("sha256:{hex}"),
                });
            }
        }
    }
    out
}

fn vector(tv: &str) -> (Vec<Entry>, Value) {
    let dir = format!("tests/fixtures/codex/trust/{tv}");
    let config = fs::read_to_string(format!("{dir}/config.toml")).unwrap();
    let expected: Value =
        serde_json::from_str(&fs::read_to_string(format!("{dir}/expected.json")).unwrap()).unwrap();
    (entries(&config), expected)
}

/// swarmalade's own entry of a vector: the one at the expected position.
fn ours(tv: &str) -> (Entry, Value) {
    let (all, expected) = vector(tv);
    let gi = expected["group_index"].as_u64().unwrap() as usize;
    let hi = expected["handler_index"].as_u64().unwrap() as usize;
    let event = expected["event"].as_str().unwrap();
    let entry = all
        .into_iter()
        .find(|e| e.event == event && e.group_index == gi && e.handler_index == hi)
        .unwrap_or_else(|| panic!("{tv}: no handler at {event} {gi} {hi}"));
    (entry, expected)
}

#[test]
fn inst_10_codex_trust_vectors_reproduce() {
    for tv in VECTORS {
        let (e, x) = ours(tv);
        assert_eq!(e.key, x["key"].as_str().unwrap(), "{tv}: key");
        assert_eq!(x["key_provenance"], "synthetic", "{tv}");
        assert_eq!(
            e.canonical_json,
            x["canonical_json"].as_str().unwrap(),
            "{tv}: canonical JSON"
        );
        assert_eq!(e.digest, x["digest"].as_str().unwrap(), "{tv}: digest");
    }
}

/// The `trust: <tv> <provenance> [review:<n>]` lines of the README's fenced
/// `facts` block: per vector, the digest provenance and, when recorded, how
/// many handlers Codex asked to review after switching from `tv1`.
fn trust_facts() -> Vec<(String, String, Option<usize>)> {
    let text = fs::read_to_string("tests/fixtures/codex/trust/README.md").unwrap();
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim() == "```facts" {
            inside = true;
        } else if inside && line.trim() == "```" {
            break;
        } else if inside && let Some(v) = line.trim().strip_prefix("trust: ") {
            let p: Vec<&str> = v.split(' ').collect();
            let review = p
                .get(2)
                .map(|r| r.strip_prefix("review:").unwrap().parse().unwrap());
            out.push((p[0].to_owned(), p[1].to_owned(), review));
        }
    }
    out
}

#[test]
fn inst_10_codex_trust_vector_facts_match_expected() {
    let facts = trust_facts();
    let named: Vec<&str> = facts.iter().map(|(tv, _, _)| tv.as_str()).collect();
    assert_eq!(named, VECTORS, "one trust fact per vector");
    let (base, _) = vector("tv1");
    let mut reviews = 0;
    for (tv, provenance, review) in &facts {
        // Observed means Codex 0.178.0 wrote this exact `trusted_hash` for
        // byte-identical canonical JSON in the S7 scratch config.
        let (_, x) = ours(tv);
        assert_eq!(x["digest_provenance"], provenance.as_str(), "{tv}");
        assert_eq!(provenance, "observed", "{tv}: every digest was observed");
        if let Some(n) = review {
            // Codex asks to review every handler whose key is new or whose
            // hash changed against the config it last trusted (`tv1`).
            let (all, _) = vector(tv);
            let changed = all
                .iter()
                .filter(|e| !base.iter().any(|b| b.key == e.key && b.digest == e.digest))
                .count();
            assert_eq!(changed, *n, "{tv}: handlers to review after tv1");
            reviews += 1;
        }
    }
    assert_eq!(reviews, 3, "tv4, tv5 and tv6 record a review count");
}

#[test]
fn inst_10_position_changes_key_preserves_hash() {
    let (base, _) = ours("tv1");
    for tv in ["tv4", "tv5"] {
        let (moved, _) = ours(tv);
        assert_ne!(
            moved.key, base.key,
            "{tv}: a foreign entry before ours moves the key"
        );
        assert_eq!(
            moved.digest, base.digest,
            "{tv}: the hash excludes the position"
        );
    }
    let (tv4, _) = ours("tv4");
    let (tv5, _) = ours("tv5");
    assert_eq!(
        (tv4.group_index, tv4.handler_index),
        (1, 0),
        "tv4: group shift"
    );
    assert_eq!(
        (tv5.group_index, tv5.handler_index),
        (0, 1),
        "tv5: handler shift"
    );
}

#[test]
fn inst_10_command_change_preserves_key_changes_hash() {
    let (base, _) = ours("tv1");
    let (edited, _) = ours("tv6");
    assert_eq!(edited.key, base.key, "tv6: same position, same key");
    assert_ne!(edited.digest, base.digest, "tv6: the command is hashed");
}

#[test]
fn inst_10_matcher_and_timeout_are_hashed() {
    let (base, _) = ours("tv1");
    let (timeout, _) = ours("tv3");
    assert_eq!(timeout.key, base.key);
    assert_ne!(
        timeout.digest, base.digest,
        "tv3: timeout 30 differs from the default 600"
    );
    let (matcher, _) = ours("tv2");
    assert!(matcher.canonical_json.contains("\"matcher\":"), "tv2");
    assert!(
        !base.canonical_json.contains("\"matcher\":"),
        "tv1 sets no matcher"
    );
}
