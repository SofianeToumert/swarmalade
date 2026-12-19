//! HYG-3: Codex result fixtures of spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)):
//! completion, completion notification and result delivery
//! (DR-RESULT, states.md PROC-8, `ResultReturned`), liveness after a return
//! (DR-LIVE), the late-result hazard (DR-LATE-RESULT) and edge closure
//! (PROC-7). Each test recomputes the recorded verdict from the fixture data.

mod common;

use common::{
    fact, facts, history_start, hook_span, meta, own_history, own_turns, poll_span, rollout_rows,
    rows, s7_cases, steps_of, threads, undemo,
};
use serde_json::Value;

fn split(v: &str) -> Vec<&str> {
    v.split(' ').collect()
}

fn own(case: &str, thread: &str) -> Vec<Value> {
    own_history(&rollout_rows(case, thread), history_start(case, thread))
}

/// The own-history item records of a thread with this item type.
fn items(case: &str, thread: &str, ty: &str) -> Vec<Value> {
    own(case, thread)
        .into_iter()
        .filter(|r| {
            r["type"] == "event_msg"
                && r["payload"]["type"] == "item_completed"
                && r["payload"]["item"]["type"] == ty
        })
        .collect()
}

/// The thread that started `turn` in its own history.
fn turn_owner(case: &str, turn: &str) -> Option<String> {
    threads(case)
        .into_iter()
        .find(|t| own_turns(case, t).iter().any(|x| x == turn))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Notification {
    child: String,
    recipient: String,
    turn: String,
}

fn persisted(case: &str) -> Vec<Notification> {
    let mut notes = Vec::new();
    for recipient in threads(case) {
        for row in items(case, &recipient, "SubAgentActivity") {
            let payload = &row["payload"];
            let item = &payload["item"];
            if item["kind"] == "completed" {
                let turn = item["id"]
                    .as_str()
                    .unwrap()
                    .strip_prefix("subagent-completed-")
                    .unwrap();
                assert_eq!(payload["thread_id"], recipient, "{case}");
                assert_ne!(payload["turn_id"], turn, "{case}: not the recipient's turn");
                notes.push(Notification {
                    child: item["agent_thread_id"].as_str().unwrap().to_owned(),
                    recipient: recipient.clone(),
                    turn: turn.to_owned(),
                });
            }
        }
    }
    notes.sort();
    notes
}

fn notifications_match(case: &str, notes: &[Notification]) -> bool {
    let f = facts(case);
    let mut expected = Vec::new();
    for result in fact(&f, "result") {
        let p = split(result);
        if p[0] == "SubAgentActivity.completed" {
            expected.push(Notification {
                child: p[1].to_owned(),
                recipient: p[2].to_owned(),
                turn: p[3].to_owned(),
            });
        }
    }
    expected.sort();
    let mut notify = fact(&f, "notify");
    notify.sort();
    let mut pairs: Vec<_> = notes
        .iter()
        .map(|n| format!("{} {} persisted", n.child, n.recipient))
        .collect();
    pairs.sort();
    notes == expected && pairs == notify && !notes.windows(2).any(|w| w[0] == w[1])
}

#[test]
fn hyg_3_codex_rejects_swapped_root_and_sibling_notifications() {
    let case = "codex/results/r4-v2";
    let mut notes = persisted(case);
    assert!(notifications_match(case, &notes));
    let [first, second, ..] = notes.as_mut_slice() else {
        panic!("R4 needs two turns")
    };
    assert_eq!(first.child, second.child);
    assert_ne!(first.recipient, second.recipient);
    std::mem::swap(&mut first.turn, &mut second.turn);
    assert!(!notifications_match(case, &notes));
}

#[test]
fn hyg_3_codex_rejects_duplicate_or_missing_notification() {
    let case = "codex/results/r1-v2";
    let mut notes = persisted(case);
    assert!(notifications_match(case, &notes));
    let last = notes.pop().unwrap();
    assert!(!notifications_match(case, &notes));
    notes.push(notes[0].clone());
    assert!(!notifications_match(case, &notes));
    notes.push(last);
    assert!(!notifications_match(case, &notes));
}

#[test]
fn hyg_3_codex_completion_notification_delivery_are_distinct() {
    let mut seen = [0usize; 3];
    for case in s7_cases() {
        let f = facts(&case);
        for c in fact(&f, "completion") {
            let p = split(c);
            let ends: Vec<Value> = own(&case, p[0])
                .into_iter()
                .filter(|r| r["payload"]["type"] == p[2] && r["payload"]["turn_id"] == p[1])
                .collect();
            assert_eq!(ends.len(), 1, "{case}: child completion {c}");
            seen[0] += 1;
        }
        let notes = persisted(&case);
        assert!(notifications_match(&case, &notes), "{case}");
        seen[1] += notes.len();
        for d in fact(&f, "delivery") {
            let p = split(d);
            let path = meta(&case, p[0])["agent_path"].clone();
            let recs: Vec<Value> = own(&case, p[1])
                .into_iter()
                .filter(|r| match p[2] {
                    "agent_message" => {
                        r["payload"]["type"] == "agent_message" && r["payload"]["author"] == path
                    }
                    "subagent_notification" => {
                        r["payload"]["type"] == "message"
                            && r["payload"]["role"] == "user"
                            && r["payload"]["content"][0]["text"]
                                .as_str()
                                .is_some_and(|t| {
                                    t.contains("<subagent_notification>") && t.contains(p[0])
                                })
                    }
                    k => panic!("{k}"),
                })
                .collect();
            assert!(!recs.is_empty(), "{case}: delivery {d}");
            // The delivery is a separate record from the notification.
            for r in &recs {
                assert_ne!(r["payload"]["type"], "item_completed", "{case}");
            }
            seen[2] += 1;
        }
    }
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
}

#[test]
fn hyg_3_codex_result_names_recipient_and_turn() {
    let mut initiator_differs = 0;
    for case in s7_cases() {
        let f = facts(&case);
        for r in fact(&f, "result") {
            let p = split(r);
            let (record, child, to) = (p[0], p[1], p[2]);
            let parent = meta(&case, child)["parent_thread_id"]
                .as_str()
                .unwrap()
                .to_owned();
            match record {
                "SubAgentActivity.completed" => {
                    // Carries the completed turn id; goes to the initiator of
                    // that turn (the thread whose turn started it).
                    let turn = p[3];
                    let first = own(&case, child)
                        .into_iter()
                        .find(|x| {
                            x["payload"]["type"] == "task_started"
                                && x["payload"]["turn_id"] == turn
                        })
                        .unwrap();
                    let pt = first["payload"]["turn_attribution"]["parent_turn_id"]
                        .as_str()
                        .unwrap();
                    assert_eq!(turn_owner(&case, pt).as_deref(), Some(to), "{case}: {r}");
                    initiator_differs += usize::from(to != parent);
                }
                "agent_message" | "subagent_notification" => {
                    assert_eq!(p[3], "-", "{case}: the delivery carries no turn id");
                    assert_eq!(to, parent, "{case}: delivered to the tree parent");
                }
                k => panic!("{k}"),
            }
        }
    }
    assert!(
        initiator_differs > 0,
        "R4: a notification to an initiator other than the parent"
    );
}

#[test]
fn hyg_3_codex_child_takes_new_turn_on_same_thread_after_return() {
    let mut n = 0;
    for case in s7_cases() {
        let f = facts(&case);
        for l in fact(&f, "live") {
            let p = split(l);
            let child = p[0];
            let turns = own_turns(&case, child);
            assert_eq!(turns.len(), p[2].parse::<usize>().unwrap(), "{case}");
            assert!(turns.len() >= 2, "{case}");
            let metas = rollout_rows(&case, child)
                .iter()
                .filter(|r| r["type"] == "session_meta" && r["payload"]["id"] == child)
                .count();
            assert_eq!(metas, 1, "{case}: no new session_meta");
            let rows_db: Vec<Value> = rows(&case, "db/threads")
                .into_iter()
                .filter(|r| r["id"] == child)
                .collect();
            assert_eq!(rows_db.len(), 1, "{case}");
            assert_eq!(rows_db[0]["archived"], 0, "{case}");
            let inserts = steps_of(&rows(&case, "timeline"), "db")
                .into_iter()
                .filter(|s| s["table"] == "threads" && s["op"] == "insert" && s["thread"] == child)
                .count();
            assert_eq!(inserts, 1, "{case}: one threads row for both turns");
            n += 1;
        }
    }
    assert!(n > 0);
}

#[test]
fn hyg_3_codex_one_notification_per_completed_v2_child_turn() {
    for case in s7_cases() {
        let f = facts(&case);
        if fact(&f, "variant") != ["v2"] {
            continue;
        }
        let notes = persisted(&case);
        let roots = common::roots(&case);
        let mut completed = Vec::new();
        for child in threads(&case).into_iter().filter(|t| !roots.contains(t)) {
            for end in common::own_events(&case, &child, "task_complete") {
                completed.push((child.clone(), end["turn_id"].as_str().unwrap().to_owned()));
            }
        }
        completed.sort();
        let mut declared: Vec<_> = fact(&f, "completion")
            .into_iter()
            .map(split)
            .filter(|p| p[2] == "task_complete")
            .map(|p| (p[0].to_owned(), p[1].to_owned()))
            .collect();
        declared.sort();
        assert_eq!(declared, completed, "{case}: own completions");
        let mut named: Vec<_> = notes.into_iter().map(|n| (n.child, n.turn)).collect();
        named.sort();
        assert_eq!(named, completed, "{case}: PROC-8");
    }
}

#[test]
fn hyg_3_codex_late_result_names_an_earlier_turn() {
    // DR-LATE-RESULT (U17), Synthetic `results/r5-synthetic`: the record lands
    // after the child's next turn started and still names the earlier turn, so
    // under D52 it closes only that turn (LATE-4), never the current one.
    let mut n = 0;
    for case in s7_cases() {
        let f = facts(&case);
        for l in fact(&f, "late") {
            let p = split(l);
            let (child, done, current) = (p[0], p[1], p[2]);
            assert_ne!(done, current, "{case}");
            let turns = own_turns(&case, child);
            let i_done = turns.iter().position(|t| t == done).unwrap();
            let i_cur = turns.iter().position(|t| t == current).unwrap();
            assert!(i_done < i_cur, "{case}: the named turn is earlier");
            let steps = rows(&case, "timeline");
            let rollout = steps_of(&steps, "rollout");
            let boundary = |kind: &str| {
                *rollout
                    .iter()
                    .find(|r| {
                        r["thread"] == child && r["payload_type"] == kind && r["turn_id"] == current
                    })
                    .unwrap()
            };
            let start = boundary("task_started");
            let end = boundary("task_complete");
            let id = format!("subagent-completed-{done}");
            let note = *rollout
                .iter()
                .find(|r| r["item_id"] == id && r["agent_thread_id"] == child)
                .unwrap();
            assert!(
                poll_span(start).1 < poll_span(note).0 && poll_span(note).1 < poll_span(end).0,
                "{case}: observed inside the second turn"
            );
            let record = |step: &Value| {
                rollout_rows(&case, step["thread"].as_str().unwrap())
                    .into_iter()
                    .find(|r| r["ordinal"] == step["ordinal"])
                    .unwrap()
            };
            let (start, note, end) = (record(start), record(note), record(end));
            assert_eq!(start["payload"]["type"], "task_started");
            assert_eq!(start["payload"]["turn_id"], current);
            assert_eq!(end["payload"]["type"], "task_complete");
            assert_eq!(end["payload"]["turn_id"], current);
            let item = &note["payload"]["item"];
            assert_eq!(item["id"], id);
            assert_eq!(item["agent_thread_id"], child);
            assert_eq!(item["type"], "SubAgentActivity");
            assert_eq!(item["kind"], "completed");
            // All three rollout timestamps are fixed-width UTC milliseconds.
            fn ts(r: &Value) -> &str {
                r["timestamp"].as_str().unwrap()
            }
            assert!(
                ts(&start) < ts(&note) && ts(&note) < ts(&end),
                "{case}: ORD-1 places the earlier turn's result inside the second turn (LATE-4)"
            );
            n += 1;
        }
    }
    assert_eq!(n, 1, "only the Synthetic case is late");
}

#[test]
fn hyg_3_codex_closed_edge_leaves_child_unarchived() {
    let mut n = 0;
    for case in s7_cases() {
        let f = facts(&case);
        for e in fact(&f, "edge") {
            let p = split(e);
            if p[1] != "closed" {
                continue;
            }
            let child = p[0];
            let edge = rows(&case, "db/edges")
                .into_iter()
                .find(|r| r["child_thread_id"] == child)
                .unwrap();
            assert_eq!(edge["status"], "closed", "{case}");
            let row = rows(&case, "db/threads")
                .into_iter()
                .find(|r| r["id"] == child)
                .unwrap();
            assert_eq!(
                row["archived"], 0,
                "{case}: closing the edge does not archive the child"
            );
            let hooks = rows(&case, "hooks");
            let close = hooks
                .iter()
                .position(|h| {
                    h["hook_event_name"] == "PostToolUse"
                        && h["tool_name"].as_str().unwrap().ends_with("close_agent")
                })
                .unwrap()
                + 1;
            let steps = rows(&case, "timeline");
            let post = hook_span(&steps, close);
            let upd = steps_of(&steps, "db")
                .into_iter()
                .find(|s| s["table"] == "edges" && s["op"] == "update" && s["status"] == "closed")
                .map(poll_span)
                .unwrap();
            assert_eq!(
                common::order_class(upd, post),
                p[3],
                "{case}: closed vs close_agent's PostToolUse"
            );
            assert!(
                undemo(&meta(&case, child)["multi_agent_version"]) == "v1",
                "{case}: close_agent is V1"
            );
            n += 1;
        }
    }
    assert!(n > 0);
}
