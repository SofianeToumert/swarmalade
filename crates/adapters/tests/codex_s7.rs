//! HYG-3 and privacy.md NEVER-2, NEVER-6: shape checks shared by every Codex
//! fixture of spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)).

mod common;

use common::{is_codex_uuid, rows, s7_cases};
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Every `.jsonl` file of a case, recursively, with its path.
fn files(case: &str) -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                let text = fs::read_to_string(&p).unwrap();
                out.push((p.display().to_string(), text));
            }
        }
    }
    let mut out = Vec::new();
    walk(Path::new(&format!("tests/fixtures/{case}")), &mut out);
    out
}

fn walk_values<'a>(v: &'a Value, key: &str, f: &mut impl FnMut(&str, &'a Value)) {
    f(key, v);
    match v {
        Value::Object(m) => m.iter().for_each(|(k, x)| walk_values(x, k, f)),
        Value::Array(a) => a.iter().for_each(|x| walk_values(x, key, f)),
        _ => {}
    }
}

#[test]
fn hyg_3_codex_s7_timelines_are_well_formed() {
    let cases = s7_cases();
    assert!(cases.len() >= 13, "{cases:?}");
    for case in cases {
        let hooks = rows(&case, "hooks");
        let steps = rows(&case, "timeline");
        let mut last = (0u64, f64::MIN);
        let mut hook_lines = Vec::new();
        for s in &steps {
            let seq = s["seq"].as_u64().unwrap();
            let dt = s["dt_ms"].as_f64().unwrap();
            assert!(seq > last.0, "{case}: seq increases");
            assert!(dt >= last.1, "{case}: steps in clock order at seq {seq}");
            last = (seq, dt);
            if let Some(lo) = s["dt_lo_ms"].as_f64() {
                assert!(lo <= dt, "{case}: poll window at seq {seq}");
            }
            if s["source"] == "hook" {
                let end = s["dt_end_ms"]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{case}: hook step {seq} has dt_end_ms"));
                assert!(end >= dt, "{case}: hook {seq} ends after it starts");
                hook_lines.push(s["hook_line"].as_u64().unwrap() as usize);
            }
        }
        hook_lines.sort_unstable();
        assert_eq!(
            hook_lines,
            (1..=hooks.len()).collect::<Vec<_>>(),
            "{case}: one step per hook"
        );
    }
}

#[test]
fn never_6_codex_fixtures_hold_no_account_fields() {
    for case in s7_cases() {
        for (path, text) in files(&case) {
            for bad in [
                "creator_user_id",
                "creator_account_id",
                "account_id",
                "\"email\"",
                "chatgpt_user_id",
            ] {
                assert!(!text.contains(bad), "{path}: {bad}");
            }
        }
    }
}

#[test]
fn never_2_codex_fixture_names_and_titles_stay_out_of_kept_fields() {
    const TOKENS: [&str; 6] = [
        "demo-leak-prompt",
        "demo-leak-title",
        "demo-leak-nickname",
        "demo-leak-agent-path",
        "demo-leak-task-name",
        "demo-profile-noise",
    ];
    for case in s7_cases() {
        for (path, text) in files(&case) {
            if path.ends_with("README.md") {
                continue;
            }
            for t in TOKENS {
                assert!(!text.contains(t), "{path}: {t}");
            }
        }
        // Names, titles and paths are equality-keeping `demo:` labels only.
        for (path, text) in files(&case) {
            if !path.ends_with(".jsonl") {
                continue;
            }
            for line in text.lines() {
                let v: Value = serde_json::from_str(line).unwrap();
                walk_values(&v, "", &mut |k, x| {
                    if matches!(
                        k,
                        "agent_path"
                            | "agent_nickname"
                            | "task_name"
                            | "title"
                            | "author"
                            | "recipient"
                    ) && let Some(s) = x.as_str()
                    {
                        assert!(s.starts_with("demo:"), "{path}: {k}");
                    }
                });
            }
        }
    }
}

#[test]
fn hyg_3_codex_s7_ids_follow_the_fake_series() {
    for case in s7_cases() {
        for (path, text) in files(&case) {
            if !path.ends_with(".jsonl") {
                continue;
            }
            for line in text.lines() {
                let v: Value = serde_json::from_str(line).unwrap();
                walk_values(&v, "", &mut |k, x| {
                    let Some(s) = x.as_str() else { return };
                    let id_key =
                        k == "id" || k.ends_with("_id") || k == "thread" || k == "agent_id";
                    if !id_key || s.starts_with("demo:") {
                        return;
                    }
                    let ok = is_codex_uuid(s)
                        || s.strip_prefix("exec-").is_some_and(is_codex_uuid)
                        || s.strip_prefix("amsg_").is_some_and(is_codex_uuid)
                        || s.strip_prefix("subagent-completed-")
                            .is_some_and(is_codex_uuid)
                        || s.strip_prefix("call_demo")
                            .is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit()))
                        || s.starts_with("item_demo")
                        || s.starts_with("req_demo");
                    assert!(ok, "{path}: {k} = {s}");
                });
            }
        }
    }
}

#[test]
fn hyg_3_codex_s7_inserted_threads_have_their_db_row() {
    // A thread with a rollout whose `threads` insert the timeline saw has its
    // final row in `db/threads.jsonl` (the synthetic raw row shape).
    let mut n = 0;
    for case in s7_cases() {
        let db: Vec<Value> = rows(&case, "db/threads");
        let steps = rows(&case, "timeline");
        for t in common::threads(&case) {
            let inserted = steps.iter().any(|s| {
                s["source"] == "db"
                    && s["table"] == "threads"
                    && s["op"] == "insert"
                    && s["thread"] == t.as_str()
            });
            if !inserted {
                continue;
            }
            let found = db.iter().filter(|r| r["id"] == t.as_str()).count();
            assert_eq!(found, 1, "{case}: {t} has one db/threads row");
            n += 1;
        }
    }
    assert!(n > 0);
}
