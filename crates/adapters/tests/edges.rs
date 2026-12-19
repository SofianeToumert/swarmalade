//! HYG-3: Codex spawn-edge visibility and transitions of spike S7
//! ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)): DR-EDGE,
//! states.md SRC-6, RET-5, PROC-7, privacy.md CXD-3. Every `edge: <child>
//! visible` fact's order classes are recomputed from the 50 ms poll windows
//! and the hook intervals of `timeline.jsonl`.

mod common;

use common::{fact, facts, hook_span, order_class, poll_span, rows, s7_cases, steps_of, threads};
use serde_json::Value;

fn hook_line(hooks: &[Value], pred: impl Fn(&Value) -> bool) -> Option<usize> {
    hooks.iter().position(pred).map(|i| i + 1)
}

#[test]
fn hyg_3_codex_edge_visibility_and_transitions_match_facts() {
    let mut visible = 0;
    let mut against_call = std::collections::BTreeMap::<String, usize>::new();
    for case in s7_cases() {
        let f = facts(&case);
        let hooks = rows(&case, "hooks");
        let steps = rows(&case, "timeline");
        for e in fact(&f, "edge") {
            let p: Vec<&str> = e.split(' ').collect();
            let child = p[0];
            assert!(threads(&case).iter().any(|t| t == child), "{case}");
            match p[1] {
                "visible" => {
                    let ins = steps_of(&steps, "db")
                        .into_iter()
                        .find(|s| {
                            s["table"] == "edges"
                                && s["op"] == "insert"
                                && s["child_thread_id"] == child
                        })
                        .map(poll_span)
                        .unwrap();
                    let spawn = steps_of(&steps, "rollout")
                        .into_iter()
                        .find(|r| {
                            r["item_kind"] == "started" && r["agent_thread_id"] == child
                                || r["collab_tool"] == "spawn_agent"
                                    && r["receiver_thread_ids"]
                                        .as_array()
                                        .is_some_and(|a| a.iter().any(|x| x == child))
                        })
                        .map(|r| r["item_id"].as_str().unwrap().to_owned());
                    let span_of = |line: Option<usize>| line.map(|l| hook_span(&steps, l));
                    let call_line = |ev: &str| {
                        spawn.as_ref().and_then(|c| {
                            hook_line(&hooks, |h| {
                                h["hook_event_name"] == ev && h["tool_use_id"] == c.as_str()
                            })
                        })
                    };
                    let meta = steps_of(&steps, "rollout")
                        .into_iter()
                        .find(|r| {
                            r["thread"] == child
                                && r["line_type"] == "session_meta"
                                && r["line"] == 0
                        })
                        .map(poll_span);
                    let row = steps_of(&steps, "db")
                        .into_iter()
                        .find(|s| {
                            s["table"] == "threads" && s["op"] == "insert" && s["thread"] == child
                        })
                        .map(poll_span);
                    let class = |b: Option<(f64, f64)>| b.map_or("absent", |b| order_class(ins, b));
                    for kv in &p[2..] {
                        let (k, v) = kv.split_once('=').unwrap();
                        let got = match k {
                            "spawn_pre" => class(span_of(call_line("PreToolUse"))),
                            "spawn_post" => class(span_of(call_line("PostToolUse"))),
                            "session_meta" => class(meta),
                            "SubagentStart" => class(span_of(hook_line(&hooks, |h| {
                                h["hook_event_name"] == "SubagentStart" && h["agent_id"] == child
                            }))),
                            "first_child_hook" => {
                                class(span_of(hook_line(&hooks, |h| h["agent_id"] == child)))
                            }
                            "threads_row" => class(row),
                            other => panic!("{other}"),
                        };
                        assert_eq!(got, v, "{case}: edge of {child} vs {k}");
                        if k.starts_with("spawn_") {
                            *against_call.entry(format!("{k}={got}")).or_default() += 1;
                        }
                    }
                    visible += 1;
                }
                "final" => {
                    let edge = rows(&case, "db/edges")
                        .into_iter()
                        .find(|r| r["child_thread_id"] == child)
                        .unwrap();
                    assert_eq!(edge["status"], p[2], "{case}");
                }
                "closed" => {}
                other => panic!("{other}"),
            }
        }
    }
    // SRC-6: the insert lands during or after the spawn call's `PreToolUse`
    // and before or during its `PostToolUse`, never outside the call. The
    // counts are the committed fixtures' subset of the S7 capture totals that
    // SRC-6 cites.
    assert_eq!(visible, 32);
    assert_eq!(
        against_call
            .iter()
            .map(|(k, n)| (k.as_str(), *n))
            .collect::<Vec<_>>(),
        [
            ("spawn_post=before", 28),
            ("spawn_post=overlap", 4),
            ("spawn_pre=after", 3),
            ("spawn_pre=overlap", 29)
        ],
    );
}
