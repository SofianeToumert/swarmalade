//! HYG-3: Codex nesting fixtures of spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)):
//! parent signal (DR-PARENT, states.md REL-2, REL-4), hook join by event
//! family (DR-JOIN, D49) and spawn mode (DR-SPAWN, REL-6, D51). Each test
//! recomputes the recorded verdict from the fixture data; the parent
//! signals are recomputed for every S7 case that records a tree.

mod common;

use common::{
    fact, facts, history_start, hook_span, meta, order_class, own_history, own_turns, poll_span,
    rollout_rows, roots, rows, s7_cases, scenarios, steps_of, threads, undemo,
};
use serde_json::Value;

fn tree(case: &str) -> Vec<(String, String, u64, u64)> {
    let f = facts(case);
    fact(&f, "tree")
        .iter()
        .map(|v| {
            let p: Vec<&str> = v.split(' ').collect();
            (
                p[0].to_owned(),
                p[1].to_owned(),
                p[2].parse().unwrap(),
                p[3].parse().unwrap(),
            )
        })
        .collect()
}

fn hooks_of<'a>(hooks: &'a [Value], ev: &str) -> Vec<&'a Value> {
    hooks
        .iter()
        .filter(|h| h["hook_event_name"] == ev)
        .collect()
}

/// The id a parent-signal candidate names for `child`, if the fixture has it.
fn candidate(case: &str, name: &str, child: &str) -> Option<String> {
    let m = meta(case, child);
    let hooks = rows(case, "hooks");
    let of_child = |ev: &str| -> Option<Value> {
        hooks
            .iter()
            .find(|h| h["hook_event_name"] == ev && h["agent_id"] == child)
            .cloned()
    };
    // The thread id a rollout path ends with (a fake id is 36 bytes).
    let path_id = |v: &Value| -> Option<String> {
        let stem = v.as_str()?.strip_suffix(".jsonl")?;
        stem.get(stem.len().checked_sub(36)?..).map(str::to_owned)
    };
    let s = |v: &Value| v.as_str().map(str::to_owned);
    match name {
        "session_meta.source.thread_spawn.parent_thread_id" => {
            s(&m["source"]["subagent"]["thread_spawn"]["parent_thread_id"])
        }
        "session_meta.parent_thread_id" => s(&m["parent_thread_id"]),
        "session_meta.forked_from_id" => s(&m["forked_from_id"]),
        "threads.source.parent_thread_id" => rows(case, "db/threads")
            .into_iter()
            .find(|r| r["id"] == child)
            .and_then(|r| s(&r["source"]["subagent"]["thread_spawn"]["parent_thread_id"])),
        "edges.parent_thread_id" => rows(case, "db/edges")
            .into_iter()
            .find(|r| r["child_thread_id"] == child)
            .and_then(|r| s(&r["parent_thread_id"])),
        "SubagentStart.session_id" => of_child("SubagentStart").and_then(|h| s(&h["session_id"])),
        "SubagentStart.transcript_path" => {
            of_child("SubagentStart").and_then(|h| path_id(&h["transcript_path"]))
        }
        "SubagentStop.transcript_path" => {
            of_child("SubagentStop").and_then(|h| path_id(&h["transcript_path"]))
        }
        "hook.session_id" => hooks
            .iter()
            .find(|h| h["agent_id"] == child)
            .and_then(|h| s(&h["session_id"])),
        "turn_attribution.parent_turn_id(owner)" => {
            let first = own_history(&rollout_rows(case, child), history_start(case, child))
                .into_iter()
                .find(|r| r["payload"]["type"] == "task_started")?;
            let pt = first["payload"]["turn_attribution"]["parent_turn_id"]
                .as_str()?
                .to_owned();
            threads(case)
                .into_iter()
                .find(|t| own_turns(case, t).contains(&pt))
        }
        // Not an id: a `demo:` label that keeps equality only.
        "agent_path" => m["agent_path"].as_str().map(str::to_owned),
        // notify names the completed thread itself.
        "notify.thread-id" => steps_of(&rows(case, "timeline"), "notify")
            .iter()
            .find(|n| n["thread"] == child)
            .and_then(|n| s(&n["thread"])),
        // The hook steps record allowlisted variable names and counts, never
        // values: a child whose hooks saw an id-valued name could not be
        // judged, so only "none seen" (absent) is computable.
        "env.id_valued" => {
            let steps = rows(case, "timeline");
            let seen: usize = steps_of(&steps, "hook")
                .into_iter()
                .filter(|st| {
                    hooks[st["hook_line"].as_u64().unwrap() as usize - 1]["agent_id"] == child
                })
                .map(common::env_id_valued)
                .sum();
            assert_eq!(seen, 0, "{case}: {child} id-valued env, value not recorded");
            None
        }
        other => panic!("{case}: unknown candidate {other}"),
    }
}

fn nesting_cases() -> Vec<String> {
    scenarios("codex/nesting")
}

/// Every parent-signal candidate DR-PARENT judged; each S7 case with a tree
/// records a verdict for each one, `env.id_valued` included.
const SIGNALS: &[&str] = &[
    "SubagentStart.session_id",
    "SubagentStart.transcript_path",
    "SubagentStop.transcript_path",
    "agent_path",
    "edges.parent_thread_id",
    "env.id_valued",
    "hook.session_id",
    "notify.thread-id",
    "session_meta.forked_from_id",
    "session_meta.parent_thread_id",
    "session_meta.source.thread_spawn.parent_thread_id",
    "threads.source.parent_thread_id",
    "turn_attribution.parent_turn_id(owner)",
];

/// DR-PARENT's verdict for one candidate over a case's children: `pass` when
/// it names every child's spawner, `absent` when no child has it, `mixed`
/// when some children have it and it names their spawner while the others
/// lack it, `fail` when it names a wrong parent for any child.
fn verdict(spawners: &[&str], got: &[Option<String>]) -> &'static str {
    let wrong = spawners
        .iter()
        .zip(got)
        .any(|(sp, g)| g.as_deref().is_some_and(|g| g != *sp));
    let present = got.iter().filter(|g| g.is_some()).count();
    if wrong {
        "fail"
    } else if present == got.len() {
        "pass"
    } else if present == 0 {
        "absent"
    } else {
        "mixed"
    }
}

#[test]
fn hyg_3_codex_parent_verdicts_cover_mixed_and_wrong() {
    let some = |v: &str| Some(v.to_owned());
    assert_eq!(verdict(&["p", "q"], &[some("p"), some("q")]), "pass");
    assert_eq!(verdict(&["p", "q"], &[None, None]), "absent");
    assert_eq!(verdict(&["p", "q"], &[some("p"), None]), "mixed");
    assert_eq!(verdict(&["p", "q"], &[some("r"), None]), "fail");
    assert_eq!(verdict(&["p", "q"], &[some("p"), some("r")]), "fail");
}

#[test]
fn hyg_3_codex_children_name_their_spawner() {
    let (mut judged, mut v1, mut v2, mut level2) = (0, 0, 0, 0);
    for case in s7_cases() {
        let tr = tree(&case);
        let f = facts(&case);
        if tr.is_empty() {
            assert!(!case.starts_with("codex/nesting/"), "{case}: no tree");
            assert!(fact(&f, "signal").is_empty(), "{case}: signal without tree");
            assert_eq!(
                threads(&case).len(),
                roots(&case).len(),
                "{case}: a case without a tree has no children"
            );
            continue;
        }
        let root = roots(&case);
        // A nesting run has one root; a host run (h3) may hold two at once.
        assert!(!root.is_empty(), "{case}");
        if case.starts_with("codex/nesting/") {
            assert_eq!(root.len(), 1, "{case}");
        }
        for (child, spawner, level, _) in &tr {
            assert_eq!(
                *level == 1,
                root.contains(spawner),
                "{case}: level {level}: only level 1 names a root"
            );
            assert!(threads(&case).contains(child), "{case}: {child}");
        }
        let mut named: Vec<&str> = tr.iter().map(|(c, _, _, _)| c.as_str()).collect();
        named.sort_unstable();
        let all = threads(&case);
        let children: Vec<&str> = all
            .iter()
            .filter(|t| !root.contains(t))
            .map(String::as_str)
            .collect();
        assert_eq!(named, children, "{case}: the tree names each child once");
        let spawners: Vec<&str> = tr.iter().map(|(_, sp, _, _)| sp.as_str()).collect();
        let mut names = Vec::new();
        for sig in fact(&f, "signal") {
            let (name, recorded) = sig.rsplit_once(' ').unwrap();
            let got: Vec<Option<String>> = tr
                .iter()
                .map(|(c, _, _, _)| candidate(&case, name, c))
                .collect();
            assert_eq!(verdict(&spawners, &got), recorded, "{case}: signal {name}");
            names.push(name);
        }
        names.sort_unstable();
        assert_eq!(names, SIGNALS, "{case}: one verdict per candidate");
        // D50: the non-hook signals name the spawner in every case with a
        // tree; the dropped hook path only in the nesting runs.
        let mut must = vec![
            "session_meta.source.thread_spawn.parent_thread_id",
            "session_meta.parent_thread_id",
            "edges.parent_thread_id",
        ];
        if case.starts_with("codex/nesting/") {
            must.push("SubagentStop.transcript_path");
        }
        for m in must {
            assert!(
                fact(&f, "signal").contains(&format!("{m} pass").as_str()),
                "{case}: {m}"
            );
        }
        let variant = fact(&f, "variant");
        assert_eq!(variant.len(), 1, "{case}: one variant");
        match variant[0] {
            "v1" => v1 += tr.len(),
            "v2" => v2 += tr.len(),
            v => panic!("{case}: variant {v}"),
        }
        level2 += tr.iter().filter(|(_, _, l, _)| *l == 2).count();
        judged += 1;
    }
    assert!(judged > nesting_cases().len(), "{judged}");
    // D50 and the S7 note: the committed fixtures' children by variant and
    // at tree level 2.
    assert_eq!((v1, v2, level2), (9, 23, 5));
}

fn check_depth(case: &str, child: &str, level: u64, depth: u64, db: &[Value]) {
    let m = meta(case, child);
    assert_eq!(
        m["source"]["subagent"]["thread_spawn"]["depth"], depth,
        "{case}"
    );
    let row = db.iter().find(|r| r["id"] == child).unwrap();
    assert_eq!(
        row["source"]["subagent"]["thread_spawn"]["depth"], depth,
        "{case}: {child} threads.source depth"
    );
    assert_eq!(level, depth, "{case}: {child}");
}

#[test]
#[should_panic(expected = "threads.source depth")]
fn cxd_1_rejects_db_depth_drift() {
    let case = "codex/nesting/n1-v2";
    let (child, _, level, depth) = tree(case).pop().unwrap();
    let mut db = rows(case, "db/threads");
    let row = db.iter_mut().find(|r| r["id"] == child).unwrap();
    row["source"]["subagent"]["thread_spawn"]["depth"] = (depth + 1).into();
    check_depth(case, &child, level, depth, &db);
}

#[test]
fn hyg_3_codex_provider_depth_counts_tree_levels_from_the_root() {
    // REL-4: depth is recorded, never used to pick a parent. On 0.178.0 the
    // provider depth equals the tree level (root 0) in every child observed.
    let mut levels = Vec::new();
    for case in s7_cases() {
        let db = rows(&case, "db/threads");
        for (child, _, level, depth) in tree(&case) {
            check_depth(&case, &child, level, depth, &db);
            levels.push(level);
        }
    }
    assert_eq!(levels.len(), 32, "every S7 child is checked");
    assert!(levels.contains(&2), "a level 2 child is recorded");
}

#[test]
fn hyg_3_codex_hooks_join_by_event_family() {
    for case in s7_cases() {
        let hooks = rows(&case, "hooks");
        let all = threads(&case);
        let root = roots(&case);
        check_hook_roots(&case, &hooks, &root);
        let root_turns: Vec<String> = root.iter().flat_map(|r| own_turns(&case, r)).collect();
        for h in &hooks {
            let ev = h["hook_event_name"].as_str().unwrap();
            let Some(agent) = h["agent_id"].as_str() else {
                continue;
            };
            // Node identity: the sub-agent's own thread id.
            assert!(all.iter().any(|t| t == agent), "{case}: {ev} agent_id");
            if let Some(t) = h["thread_id"].as_str() {
                assert_eq!(t, agent, "{case}: {ev} thread_id");
            }
            let own_path = h["transcript_path"]
                .as_str()
                .unwrap()
                .ends_with(&format!("{agent}.jsonl"));
            assert_eq!(
                own_path,
                ev != "SubagentStop",
                "{case}: {ev} transcript_path"
            );
            if ev == "SubagentStop" {
                assert!(
                    h["agent_transcript_path"]
                        .as_str()
                        .unwrap()
                        .ends_with(&format!("{agent}.jsonl"))
                );
            }
            let turns = own_turns(&case, agent);
            if let Some(turn) = h["turn_id"].as_str() {
                assert!(
                    turns.iter().any(|t| t == turn),
                    "{case}: {ev} turn is the child's own"
                );
                assert!(
                    !root_turns.iter().any(|t| t == turn),
                    "{case}: {ev} turn is not the root's"
                );
            }
            if ev == "SubagentStart" {
                assert_eq!(
                    h["turn_id"].as_str(),
                    turns.first().map(String::as_str),
                    "{case}: first own turn"
                );
            }
            if matches!(ev, "PreToolUse" | "PostToolUse" | "PostToolUseFailure") {
                // Call identity: an id of the child's own history only (U18).
                let id = h["tool_use_id"].as_str().unwrap();
                let names = |t: &str| {
                    own_history(&rollout_rows(&case, t), history_start(&case, t))
                        .iter()
                        .any(|r| r["payload"]["item"]["id"] == id || r["payload"]["call_id"] == id)
                };
                assert!(names(agent), "{case}: {ev} {id} in own history");
                for other in all.iter().filter(|t| *t != agent) {
                    assert!(!names(other), "{case}: {ev} {id} also in {other}");
                }
            }
        }
        let f = facts(&case);
        for j in fact(&f, "join") {
            assert!(j.ends_with(" own"), "{case}: {j}");
        }
    }
}

#[test]
#[should_panic(expected = "session_id is the root")]
fn cxh_1_rejects_a_later_hook_under_the_other_vscode_root() {
    let case = "codex/hosts/h3-vscode";
    let mut hooks = rows(case, "hooks");
    let hook = hooks
        .iter_mut()
        .find(|h| h["hook_event_name"] == "SubagentStop")
        .unwrap();
    hook["session_id"] = roots(case)
        .into_iter()
        .find(|r| hook["session_id"] != *r)
        .unwrap()
        .into();
    check_hook_roots(case, &hooks, &roots(case));
}

fn check_hook_roots(case: &str, hooks: &[Value], root: &[String]) {
    let tr = tree(case);
    let parents: std::collections::BTreeMap<_, _> = tr
        .iter()
        .map(|(c, p, _, _)| (c.as_str(), p.as_str()))
        .collect();
    for h in hooks {
        let Some(agent) = h["agent_id"].as_str() else {
            continue;
        };
        let mut ancestor = parents[agent];
        for _ in 1..parents.len() {
            let Some(parent) = parents.get(ancestor) else {
                break;
            };
            ancestor = parent;
        }
        assert!(
            root.iter().any(|r| r == ancestor),
            "{case}: broken parent chain for {agent}"
        );
        assert_eq!(h["session_id"], ancestor, "{case}: session_id is the root");
    }
}

#[test]
fn hyg_3_codex_spawn_record_links_call_to_child() {
    for case in nesting_cases() {
        let f = facts(&case);
        let variant = fact(&f, "variant")[0];
        let hooks = rows(&case, "hooks");
        let root = roots(&case)[0].clone();
        let tr = tree(&case);
        let mut linked = 0;
        for post in hooks_of(&hooks, "PostToolUse") {
            if !post["tool_name"].as_str().unwrap().ends_with("spawn_agent") {
                continue;
            }
            let call = post["tool_use_id"].as_str().unwrap();
            let spawner = post["agent_id"].as_str().unwrap_or(&root).to_owned();
            let own = own_history(
                &rollout_rows(&case, &spawner),
                history_start(&case, &spawner),
            );
            let rec = own
                .iter()
                .find(|r| {
                    r["payload"]["type"] == "item_completed" && r["payload"]["item"]["id"] == call
                })
                .unwrap_or_else(|| panic!("{case}: no spawn record for {call}"));
            let item = &rec["payload"]["item"];
            let child = match variant {
                "v2" => {
                    assert_eq!(item["type"], "SubAgentActivity", "{case}");
                    assert_eq!(item["kind"], "started", "{case}");
                    item["agent_thread_id"].as_str().unwrap().to_owned()
                }
                "v1" => {
                    assert_eq!(item["type"], "CollabAgentToolCall", "{case}");
                    assert_eq!(undemo(&item["tool"]), "spawn_agent", "{case}");
                    assert!(
                        call.starts_with("exec-"),
                        "{case}: V1 runs through code mode"
                    );
                    undemo(&item["receiver_thread_ids"][0]).to_owned()
                }
                v => panic!("{v}"),
            };
            assert!(
                tr.iter().any(|(c, s, _, _)| *c == child && *s == spawner),
                "{case}: {call} links {child} to its spawner"
            );
            linked += 1;
        }
        assert_eq!(linked, tr.len(), "{case}: every child has its spawn call");
    }
}

#[test]
fn hyg_3_codex_spawn_returns_before_first_child_turn_end() {
    let mut supports = 0;
    for case in nesting_cases() {
        let f = facts(&case);
        let hooks = rows(&case, "hooks");
        let steps = rows(&case, "timeline");
        for s in fact(&f, "spawn") {
            let (call, verdict) = s.split_once(' ').unwrap();
            let line = hooks
                .iter()
                .position(|h| h["hook_event_name"] == "PostToolUse" && h["tool_use_id"] == call)
                .unwrap()
                + 1;
            let post = hook_span(&steps, line);
            let child = steps_of(&steps, "rollout")
                .into_iter()
                .find(|r| r["item_id"] == call && r["item_type"].is_string())
                .and_then(|r| {
                    r["agent_thread_id"]
                        .as_str()
                        .map(str::to_owned)
                        .or_else(|| r["receiver_thread_ids"][0].as_str().map(str::to_owned))
                })
                .unwrap();
            let start = history_start(&case, &child);
            let end = steps_of(&steps, "rollout")
                .into_iter()
                .find(|r| {
                    r["thread"] == child.as_str()
                        && r["payload_type"] == "task_complete"
                        && r["ordinal"].as_u64().unwrap() >= start
                })
                .map(poll_span)
                .unwrap();
            let class = match order_class(post, end) {
                "before" => "supports",
                "after" => "contradicts",
                _ => "indeterminate",
            };
            assert_eq!(class, verdict, "{case}: {call}");
            supports += usize::from(class == "supports");
        }
    }
    assert!(supports > 0);
}

#[test]
fn hyg_3_codex_subagent_stop_path_names_the_spawner_late_and_not_always() {
    // REL-2, D50, privacy.md CXH-3: `SubagentStop.transcript_path` ends in the
    // spawner's thread id, but it is a path (dropped under CXH-1), it is the
    // last hook of that turn, and some children never fire it.
    let (mut named, mut missing) = (0, 0);
    for case in s7_cases() {
        let hooks = rows(&case, "hooks");
        let root = roots(&case);
        for child in threads(&case).into_iter().filter(|t| !root.contains(t)) {
            if !check_stops(&case, &child, &hooks) {
                missing += 1;
                continue;
            }
            named += 1;
        }
    }
    // D50: the committed fixtures' subset of the S7 capture totals.
    assert_eq!((named, missing), (27, 5));
}

fn check_stops(case: &str, child: &str, hooks: &[Value]) -> bool {
    let spawner = meta(case, child)["source"]["subagent"]["thread_spawn"]["parent_thread_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let own: Vec<&Value> = hooks.iter().filter(|h| h["agent_id"] == child).collect();
    let completed = common::own_events(case, child, "task_complete");
    let mut found = false;
    for (i, stop) in own
        .iter()
        .enumerate()
        .filter(|(_, h)| h["hook_event_name"] == "SubagentStop")
    {
        found = true;
        let turn = stop["turn_id"].as_str().unwrap();
        assert!(
            completed.iter().any(|p| p["turn_id"] == turn),
            "{case}: {child} SubagentStop must name the child's own completed turn"
        );
        assert!(
            stop["transcript_path"]
                .as_str()
                .unwrap()
                .ends_with(&format!("{spawner}.jsonl")),
            "{case}: {child} SubagentStop names the spawner's rollout"
        );
        assert!(
            !own[i + 1..].iter().any(|h| h["turn_id"] == turn),
            "{case}: {child} SubagentStop is the last hook of its turn"
        );
    }
    found
}

#[test]
fn cxh_3_stop_allows_another_turn_of_the_same_child() {
    let case = "codex/results/r1-v2";
    let hooks = rows(case, "hooks");
    let stops = hooks_of(&hooks, "SubagentStop");
    assert_eq!(stops.len(), 2);
    let child = stops[0]["agent_id"].as_str().unwrap();
    assert_eq!(stops[1]["agent_id"], child);
    let turns = own_turns(case, child);
    assert_eq!(turns.len(), 2);
    assert_eq!(stops[0]["turn_id"], turns[0]);
    assert_eq!(stops[1]["turn_id"], turns[1]);
    let first_stop = hooks
        .iter()
        .position(|h| h["hook_event_name"] == "SubagentStop")
        .unwrap();
    assert!(
        hooks[first_stop + 1..]
            .iter()
            .any(|h| h["agent_id"] == child
                && h["turn_id"] == turns[1]
                && h["hook_event_name"] == "PreModelRequest")
    );
}

#[test]
#[should_panic(expected = "SubagentStop names the spawner")]
fn cxh_3_rejects_a_wrong_second_stop_path() {
    let case = "codex/results/r1-v2";
    let mut hooks = rows(case, "hooks");
    let stop = hooks
        .iter_mut()
        .filter(|h| h["hook_event_name"] == "SubagentStop")
        .nth(1)
        .unwrap();
    let child = stop["agent_id"].as_str().unwrap().to_owned();
    stop["transcript_path"] = stop["agent_transcript_path"].clone();
    check_stops(case, &child, &hooks);
}

#[test]
#[should_panic(expected = "last hook of its turn")]
fn cxh_3_rejects_a_hook_after_stop_in_the_same_turn() {
    let case = "codex/results/r1-v2";
    let mut hooks = rows(case, "hooks");
    let first = hooks
        .iter()
        .position(|h| h["hook_event_name"] == "SubagentStop")
        .unwrap();
    let child = hooks[first]["agent_id"].as_str().unwrap().to_owned();
    let mut extra = hooks[first].clone();
    extra["hook_event_name"] = "PreModelRequest".into();
    hooks.insert(first + 1, extra);
    check_stops(case, &child, &hooks);
}

#[test]
#[should_panic(expected = "own completed turn")]
fn cxh_3_rejects_a_stop_without_own_completion() {
    let case = "codex/results/r1-v2";
    let mut hooks = rows(case, "hooks");
    let stop = hooks
        .iter_mut()
        .find(|h| h["hook_event_name"] == "SubagentStop")
        .unwrap();
    let child = stop["agent_id"].as_str().unwrap().to_owned();
    stop["turn_id"] = own_turns(case, &roots(case)[0])[0].clone().into();
    check_stops(case, &child, &hooks);
}
