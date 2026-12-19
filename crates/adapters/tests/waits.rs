//! HYG-3, CXH-4, WA-1, WA-6: check S7 wait associations independently
//! of the poll evidence for each wake condition (DR-CXWAIT).

mod common;

use common::{
    fact, facts, history_start, hook_span, own_history, poll_span, rollout_rows, rows, s7_cases,
    undemo,
};
use serde_json::Value;
use std::collections::BTreeSet;

const V1: &str = "multi_agent_v1wait_agent";
const V2: &str = "collaborationwait_agent";
type Span = (f64, f64);

struct End {
    child: String,
    turn: String,
    completed: bool,
    poll: Span,
}

fn ends(case: &str, steps: &[Value]) -> Vec<End> {
    let mut ends = vec![];
    let roots = common::roots(case);
    for child in common::threads(case)
        .into_iter()
        .filter(|id| !roots.contains(id))
    {
        let history = own_history(&rollout_rows(case, &child), history_start(case, &child));
        for row in history {
            let p = &row["payload"];
            if row["type"] != "event_msg"
                || !matches!(p["type"].as_str(), Some("task_complete" | "turn_aborted"))
            {
                continue;
            }
            let step = steps
                .iter()
                .find(|s| {
                    s["source"] == "rollout"
                        && s["thread"] == child
                        && s["ordinal"] == row["ordinal"]
                })
                .unwrap();
            assert_eq!(step["payload_type"], p["type"]);
            assert_eq!(step["turn_id"], p["turn_id"]);
            ends.push(End {
                child: child.clone(),
                turn: p["turn_id"].as_str().unwrap().to_owned(),
                completed: p["type"] == "task_complete",
                poll: poll_span(step),
            });
        }
    }
    ends
}

fn hook_line(hooks: &[Value], call: &str, event: &str) -> usize {
    let mut matches = hooks
        .iter()
        .enumerate()
        .filter(|(_, h)| h["hook_event_name"] == event && h["tool_use_id"] == call);
    let line = matches.next().unwrap().0 + 1;
    assert!(matches.next().is_none(), "{call}: duplicate {event}");
    line
}

// V1 reports completed receivers but no child turn. Use the latest own
// completion possible by PostToolUse, including repeated pending results.
fn receivers<'a>(item: &Value, targets: &[&str], ends: &[&'a End], post: Span) -> Vec<&'a End> {
    let mut ids: Vec<_> = item["receiver_thread_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(undemo)
        .collect();
    let mut agents: Vec<_> = item["receiver_agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["thread_id"].as_str().unwrap())
        .collect();
    ids.sort();
    agents.sort();
    assert_eq!(ids, agents);
    let states = item["agents_states"].as_object().unwrap();
    assert_eq!(ids.len(), states.len());
    assert_eq!(ids.len(), ids.iter().collect::<BTreeSet<_>>().len());
    ids.into_iter()
        .map(|id| {
            assert!(targets.contains(&id));
            assert_eq!(states[&format!("demo:{id}")], "demo:completed");
            ends.iter()
                .copied()
                .rev()
                .find(|e| e.completed && e.child == id && e.poll.0 <= post.1)
                .unwrap()
        })
        .collect()
}

// A targetless V2 wait can only be associated with a unique completed
// activity on this waiter in the call, or immediately before a pending call.
fn activity<'a>(
    history: &[Value],
    start: usize,
    finish: usize,
    pending: bool,
    ends: &[&'a End],
) -> Vec<&'a End> {
    let mut events = history[start + 1..finish].iter().filter(|r| {
        r["payload"]["item"]["type"] == "SubAgentActivity"
            && r["payload"]["item"]["kind"] == "completed"
    });
    let Some(row) = events
        .next()
        .or_else(|| history[..start].last().filter(|_| pending))
    else {
        return vec![];
    };
    let p = &row["payload"];
    let item = &p["item"];
    if events.next().is_some() || item["type"] != "SubAgentActivity" || item["kind"] != "completed"
    {
        return vec![];
    }
    assert_eq!(row["type"], "event_msg");
    assert_eq!(p["type"], "item_completed");
    assert_eq!(p["turn_id"], history[finish]["payload"]["turn_id"]);
    assert_eq!(p["thread_id"], history[finish]["payload"]["thread_id"]);
    let turn = item["id"]
        .as_str()
        .unwrap()
        .strip_prefix("subagent-completed-")
        .unwrap();
    vec![
        ends.iter()
            .copied()
            .find(|e| e.completed && item["agent_thread_id"] == e.child && turn == e.turn)
            .unwrap(),
    ]
}

fn wait_targets<'a>(
    tool: &str,
    tg: &'a str,
    h: &Value,
    waiter: &str,
    history: &[Value],
    all: &[End],
) -> (Vec<&'a str>, Option<usize>) {
    let call = h["tool_use_id"].as_str().unwrap();
    let input = &h["tool_input"];
    match tool {
        V1 => {
            let ids: Vec<_> = tg.split(',').collect();
            assert_eq!(
                ids,
                input["targets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(undemo)
                    .collect::<Vec<_>>()
            );
            assert!(!ids.contains(&waiter));
            assert_eq!(ids.len(), ids.iter().collect::<BTreeSet<_>>().len());
            assert!(ids.iter().all(|id| all.iter().any(|e| e.child == *id)));
            (ids, None)
        }
        V2 => {
            assert_eq!(tg, "none");
            assert!(input.get("targets").is_none());
            let i = history
                .iter()
                .position(|r| {
                    r["payload"]["call_id"] == call && r["payload"]["type"] == "function_call"
                })
                .unwrap();
            assert_eq!(history[i]["type"], "response_item");
            assert_eq!(history[i]["payload"]["namespace"], "demo:collaboration");
            assert_eq!(history[i]["payload"]["name"], "demo:wait_agent");
            let turn = history[..i]
                .iter()
                .rev()
                .find(|r| {
                    matches!(
                        r["payload"]["type"].as_str(),
                        Some("task_started" | "turn_started")
                    )
                })
                .unwrap();
            assert_eq!(turn["payload"]["turn_id"], h["turn_id"]);
            (vec![], Some(i))
        }
        _ => panic!("{call}: {tool}"),
    }
}

fn validate(
    case: &str,
    f: &[(String, String)],
    hooks: &[Value],
    steps: &[Value],
) -> BTreeSet<String> {
    let mut wakes = BTreeSet::new();
    let mut returns = vec![];
    let mut calls = BTreeSet::new();
    let all = ends(case, steps);
    for w in fact(f, "wait") {
        let [call, tool, wake, mode, tg] = w
            .split_whitespace()
            .collect::<Vec<_>>()
            .try_into()
            .unwrap_or_else(|_| panic!("{case}: {w}"));
        assert!(calls.insert(call));
        let line = hook_line(hooks, call, "PreToolUse");
        let h = &hooks[line - 1];
        assert_eq!(h["tool_name"], tool);
        let waiter = h["agent_id"]
            .as_str()
            .unwrap_or_else(|| h["session_id"].as_str().unwrap());
        let history = own_history(&rollout_rows(case, waiter), history_start(case, waiter));
        assert!(history.iter().any(|r| r["type"] == "event_msg"
            && matches!(
                r["payload"]["type"].as_str(),
                Some("task_started" | "turn_started")
            )
            && r["payload"]["turn_id"] == h["turn_id"]));
        let input = &h["tool_input"];
        let (targets, start) = wait_targets(tool, tg, h, waiter, &history, &all);
        let mut items = history
            .iter()
            .enumerate()
            .filter(|(_, r)| r["payload"]["item"]["id"] == call);
        if wake == "no-return" {
            assert_eq!(mode, "not-elicited");
            assert!(start.is_some() && items.next().is_none());
            assert!(
                !hooks
                    .iter()
                    .any(|p| p["tool_use_id"] == call && p["hook_event_name"] == "PostToolUse")
            );
            continue;
        }
        let post_line = hook_line(hooks, call, "PostToolUse");
        let pre = hook_span(steps, line);
        let post = hook_span(steps, post_line);
        assert!(pre.1 < post.0);
        for key in [
            "session_id",
            "agent_id",
            "turn_id",
            "tool_name",
            "tool_input",
        ] {
            assert_eq!(hooks[post_line - 1][key], h[key], "{case}: {call} {key}");
        }
        let (finish, row) = items.next().unwrap();
        assert!(items.next().is_none());
        let p = &row["payload"];
        let item = &p["item"];
        assert_eq!(row["type"], "event_msg");
        assert_eq!(p["type"], "item_completed");
        assert_eq!(p["thread_id"], waiter);
        assert_eq!(p["turn_id"], h["turn_id"]);
        assert_eq!(item["sender_thread_id"], waiter);
        assert_eq!(item["type"], "CollabAgentToolCall");
        assert_eq!(item["tool"], "demo:wait");
        assert_eq!(item["status"], "completed");
        let ends: Vec<_> = all
            .iter()
            .filter(|e| e.child != waiter && (tool == V2 || targets.contains(&e.child.as_str())))
            .collect();
        let mut returned = receivers(item, &targets, &ends, post);
        if let Some(i) = start {
            returned = activity(&history, i, finish, wake == "pending-at-start", &ends);
        }
        for e in &returned {
            assert!(e.poll.0 <= post.1);
            returns.push(format!("{call} {} {}", e.child, e.turn));
        }
        let inside = |e: &End| pre.1 < e.poll.0 && e.poll.1 < post.0;
        let overlaps = |e: &End| e.poll.1 >= pre.0 && e.poll.0 <= post.1;
        let ms = post.0 - pre.1;
        match wake {
            "completion" => {
                assert_eq!(mode, "blocking");
                assert_eq!(returned.len(), 1);
                let first = returned[0];
                assert!(inside(first), "{case}: {call}");
                if targets.len() > 1 {
                    assert!(
                        ends.iter()
                            .any(|e| e.child != first.child && e.poll.0 > post.1)
                    );
                    assert!(
                        ends.iter()
                            .all(|e| e.child == first.child || e.poll.0 > post.1)
                    );
                    wakes.insert("first-target".into());
                }
            }
            "indeterminate" => {
                assert_eq!(mode, "indeterminate");
                let possible = if returned.is_empty() {
                    assert_eq!(tool, V2);
                    &ends
                } else {
                    &returned
                };
                assert!(
                    possible.iter().any(|e| overlaps(e) && !inside(e)),
                    "{case}: {call}"
                );
            }
            "pending-at-start" => {
                assert_eq!(mode, "nonblocking");
                assert!(returned.iter().any(|e| e.poll.1 < pre.0));
                assert!(ms < 1000.0);
            }
            "timeout" | "user-input" => {
                assert_eq!(mode, "blocking");
                assert!(returned.is_empty() && !ends.iter().any(|e| overlaps(e)));
                let timeout = input["timeout_ms"].as_f64().unwrap();
                if wake == "timeout" {
                    assert!((timeout - 100.0..=timeout + 1500.0).contains(&ms));
                } else {
                    assert!(ms < timeout / 4.0);
                    let offset = hooks[post_line..]
                        .iter()
                        .position(|u| {
                            u["hook_event_name"] == "UserPromptSubmit"
                                && u["agent_id"].is_null()
                                && u["session_id"] == waiter
                        })
                        .unwrap();
                    let next = post_line + offset;
                    assert!(hook_span(steps, next + 1).0 > post.1);
                    assert_eq!(hooks[next]["turn_id"], h["turn_id"]);
                }
            }
            _ => panic!("{case}: {wake}"),
        }
        wakes.insert(format!("{tool} {wake}"));
    }
    for h in hooks
        .iter()
        .filter(|h| matches!(h["tool_name"].as_str(), Some(V1 | V2)))
    {
        assert!(calls.contains(h["tool_use_id"].as_str().unwrap()));
    }
    let mut expected = fact(f, "wait_return");
    expected.sort();
    returns.sort();
    assert_eq!(returns, expected, "{case}");
    wakes
}

#[test]
fn hyg_3_codex_wait_calls_span_their_wake_condition() {
    let mut wakes = BTreeSet::new();
    for case in s7_cases() {
        wakes.extend(validate(
            &case,
            &facts(&case),
            &rows(&case, "hooks"),
            &rows(&case, "timeline"),
        ));
    }
    for tool in [V1, V2] {
        for wake in ["completion", "timeout", "pending-at-start", "indeterminate"] {
            assert!(wakes.contains(&format!("{tool} {wake}")));
        }
    }
    assert!(wakes.contains("first-target"));
    assert!(wakes.contains("collaborationwait_agent user-input"));
}

#[test]
fn hyg_3_wait_rejects_timeout_as_return_and_wrong_post_identity() {
    let case = "codex/waits/w-v1";
    let mut f = facts(case);
    let mut hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let timeout = fact(&f, "wait")[1]
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    let bad = f.iter_mut().find(|(k, _)| k == "wait_return").unwrap();
    bad.1 = format!("{timeout} {}", bad.1.split_once(' ').unwrap().1);
    assert!(std::panic::catch_unwind(|| validate(case, &f, &hooks, &steps)).is_err());
    let h = hooks
        .iter_mut()
        .find(|h| h["hook_event_name"] == "PostToolUse" && h["tool_use_id"] == timeout)
        .unwrap();
    h["turn_id"] = Value::Null;
    assert!(std::panic::catch_unwind(|| validate(case, &facts(case), &hooks, &steps)).is_err());
}

#[test]
fn hyg_3_wait_rejects_completion_touching_the_post_boundary() {
    let case = "codex/waits/w1-v2";
    let f = facts(case);
    let hooks = rows(case, "hooks");
    let mut steps = rows(case, "timeline");
    let call = fact(&f, "wait")[1].split_whitespace().next().unwrap();
    let post = hook_span(&steps, hook_line(&hooks, call, "PostToolUse")).0;
    let end = steps
        .iter_mut()
        .filter(|s| s["payload_type"] == "task_complete")
        .nth(1)
        .unwrap();
    end["dt_ms"] = Value::from(post);
    assert!(std::panic::catch_unwind(|| validate(case, &f, &hooks, &steps)).is_err());
}

#[test]
fn hyg_3_wait_rejects_a_different_turn_of_the_same_child() {
    let case = "codex/waits/w1-v2";
    let mut f = facts(case);
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let mut returns = f.iter_mut().filter(|(key, _)| key == "wait_return");
    let earlier = returns.next().unwrap().1.split_once(' ').unwrap().1;
    let later = &mut returns.next().unwrap().1;
    *later = format!("{} {earlier}", later.split_once(' ').unwrap().0);
    assert!(std::panic::catch_unwind(|| validate(case, &f, &hooks, &steps)).is_err());
}

#[test]
fn hyg_3_completed_receiver_rejects_an_aborted_child_turn() {
    let case = "codex/waits/w-v1";
    let steps = rows(case, "timeline");
    let all = ends(case, &steps);
    let abort = steps
        .iter()
        .find(|s| s["payload_type"] == "turn_aborted")
        .unwrap();
    let end = all.iter().find(|e| e.turn == abort["turn_id"]).unwrap();
    let id = &end.child;
    let item = serde_json::json!({
        "receiver_thread_ids": [format!("demo:{id}")],
        "receiver_agents": [{"thread_id": id}],
        "agents_states": {format!("demo:{id}"): "demo:completed"}
    });
    assert!(std::panic::catch_unwind(|| receivers(&item, &[id], &[end], end.poll)).is_err());
}
