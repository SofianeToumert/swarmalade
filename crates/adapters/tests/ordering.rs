//! HYG-3: internal consistency of the synthetic S5 ordering traces.

use serde_json::Value;
use std::{collections::BTreeMap, fs, ops::Range};

fn rows(case: &str, file: &str) -> Vec<Value> {
    fs::read_to_string(format!("tests/fixtures/{case}/{file}.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn sync_hook(steps: &[Value], line: usize) -> Range<u64> {
    let time = |op: &str| {
        let step = steps
            .iter()
            .find(|s| s["hook_line"] == line && s["op"] == op)
            .unwrap();
        assert_eq!(step["mode"], "sync");
        step["dt_ms"].as_u64().unwrap()
    };
    time("start")..time("end")
}

#[test]
fn hyg_3_codex_children_run_both_rounds_in_parallel_during_wait() {
    let case = "codex/ordering/subagents-parallel";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let mut children = BTreeMap::<_, Vec<_>>::new();
    let mut wait = None;
    for (i, pre) in hooks.iter().enumerate() {
        if pre["hook_event_name"] != "PreToolUse" {
            continue;
        }
        let id = pre["tool_use_id"].as_str().unwrap();
        let (j, post) = hooks
            .iter()
            .enumerate()
            .find(|(_, h)| h["hook_event_name"] == "PostToolUse" && h["tool_use_id"] == id)
            .unwrap();
        assert_eq!(pre["agent_id"], post["agent_id"]);
        assert_eq!(pre["tool_name"], post["tool_name"]);
        let pair = (sync_hook(&steps, i + 1), sync_hook(&steps, j + 1));
        if pre["tool_name"] == "demo:wait-tool" {
            assert!(pre["agent_id"].is_null());
            assert!(wait.replace(pair).is_none());
        } else if pre["tool_name"] == "Bash" {
            children
                .entry(pre["agent_id"].as_str().unwrap())
                .or_default()
                .push(pair);
        }
    }
    let (wait_pre, wait_post) = wait.unwrap();
    assert_eq!(children.len(), 2);
    for calls in children.values() {
        assert_eq!(calls.len(), 2);
        let (first_pre, first_post) = &calls[0];
        let (second_pre, _) = &calls[1];
        assert!(first_post.end <= second_pre.start);
        assert!(first_pre.start < wait_pre.end && wait_pre.start < first_pre.end);
        for (pre, post) in calls {
            assert!(wait_pre.end <= pre.end && post.start <= wait_post.start);
        }
    }
    // A command can execute only between its sync pre-hook exit and post-hook start.
    for round in 0..2 {
        let start = children.values().map(|c| c[round].0.end).max().unwrap();
        let end = children.values().map(|c| c[round].1.start).min().unwrap();
        assert!(start < end, "no command overlap in round {}", round + 1);
    }
}

#[test]
fn hyg_3_codex_teardown_cancels_async_hook_during_sleep() {
    let case = "codex/ordering/teardown-async";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    assert!(!hooks.iter().any(|h| h["hook_event_name"] == "PostToolUse"));
    let cancelled: Vec<_> = steps.iter().filter(|s| s["mode"] == "async").collect();
    assert_eq!(cancelled.len(), 2);
    let pid = cancelled[0]["pid"].as_u64().unwrap();
    assert_eq!(cancelled[1]["pid"], pid);
    assert_eq!(steps.iter().filter(|s| s["pid"] == pid).count(), 2);
    assert_eq!(cancelled[0]["op"], "start");
    assert_eq!(cancelled[1]["op"], "read");
    assert!(
        cancelled
            .iter()
            .all(|s| s.get("hook_line") == Some(&Value::Null))
    );
    let read = cancelled[1]["dt_ms"].as_u64().unwrap();
    for event in ["Stop", "SessionEnd"] {
        let i = hooks
            .iter()
            .position(|h| h["hook_event_name"] == event)
            .unwrap();
        let hook = sync_hook(&steps, i + 1);
        assert!(
            read < hook.start && hook.end < read + 2000,
            "{event} outside sleep"
        );
    }
}

#[test]
fn hyg_3_ordering_steps_follow_clock_append_order_and_per_process_sleeps() {
    for provider in ["claude", "codex"] {
        for scenario in [
            "async-append-inversion",
            "async-timestamp-inversion",
            "parallel-calls",
            "subagents-parallel",
            "sync-blocking",
            "sync-sequential",
            "teardown-async",
        ] {
            let case = format!("{provider}/ordering/{scenario}");
            let mut previous = BTreeMap::new();
            let mut clock = 0;
            let mut appended = 0;
            for (i, s) in rows(&case, "timeline").iter().enumerate() {
                assert_eq!(s["seq"], i + 1, "{case}");
                let now = s["dt_ms"].as_u64().unwrap();
                assert!(now >= clock, "{case} step {}", i + 1);
                clock = now;
                let pid = s["pid"].as_u64().unwrap();
                let elapsed = now - previous.insert(pid, now).unwrap_or(now);
                let sleep = s["slept_ms"].as_u64().unwrap();
                if s["op"] == "end" {
                    assert_eq!(sleep, 0, "{case} end step {}", i + 1);
                }
                assert!(sleep <= elapsed, "{case} step {}", i + 1);
                if s["op"] == "append" {
                    appended += 1;
                    assert_eq!(s["hook_line"], appended, "{case}");
                }
            }
            assert_eq!(appended, rows(&case, "hooks").len(), "{case}");
        }
    }
}
