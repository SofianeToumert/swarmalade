//! HYG-3: internal consistency of the S6 Claude task fixtures (`claude/tasks`), and the task-id
//! form of privacy.md CLH-4 at DR-ID's paths in every S6 fixture.

mod common;

use common::{fact, facts, is_subagent_id, is_task_id, rows, scenarios};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const FAMILIES: [&str; 4] = [
    "claude/tasks",
    "claude/background",
    "claude/waits",
    "claude/jobs",
];
const TASK_TOOLS: [&str; 3] = ["TaskUpdate", "TaskGet", "TaskList"];

fn ev(h: &Value) -> &str {
    h["hook_event_name"].as_str().unwrap()
}

fn str_at<'a>(h: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(h, |v, k| v.get(*k))?.as_str()
}

/// The task list (`tasks/<list>/`) whose `<id>.json` the timeline touches, preferring the
/// session's own list when two lists hold the same id.
fn list_of(steps: &[Value], session: &str, id: &str) -> String {
    let lists: BTreeSet<String> = steps
        .iter()
        .filter_map(|s| s["path"].as_str())
        .filter_map(|p| {
            let rest = p.strip_prefix("tasks/")?;
            let (list, file) = rest.split_once('/')?;
            (file == format!("{id}.json")).then(|| list.to_owned())
        })
        .collect();
    if lists.contains(session) {
        return session.to_owned();
    }
    let others: Vec<_> = lists.iter().filter(|l| l.len() != session.len()).collect();
    assert_eq!(others.len(), 1, "task {id} of {session}: lists {lists:?}");
    others[0].clone()
}

#[test]
fn hyg_3_task_list_ids_have_the_clh_4_form() {
    let mut seen = 0;
    for family in FAMILIES {
        for case in scenarios(family) {
            for h in rows(&case, "hooks") {
                let tool = h["tool_name"].as_str().unwrap_or("");
                let mut ids = Vec::new();
                if matches!(ev(&h), "TaskCreated" | "TaskCompleted") {
                    ids.push(&h["task_id"]);
                }
                if TASK_TOOLS.contains(&tool) && !h["tool_input"]["taskId"].is_null() {
                    ids.push(&h["tool_input"]["taskId"]);
                }
                if tool == "TaskCreate" && ev(&h) == "PostToolUse" {
                    ids.push(&h["tool_response"]["task"]["id"]);
                }
                for id in ids {
                    let id = id.as_str().unwrap_or_else(|| panic!("{case}: {id}"));
                    assert!(is_task_id(id), "{case}: task id {id}");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 0);
}

#[test]
fn hyg_3_task_lifecycle_per_list() {
    for case in scenarios("claude/tasks") {
        let hooks = rows(&case, "hooks");
        let steps = rows(&case, "timeline");
        let mut created = BTreeMap::<String, Vec<String>>::new();
        for (i, h) in hooks.iter().enumerate() {
            let session = h["session_id"].as_str().unwrap();
            let Some(id) = str_at(h, &["task_id"]) else {
                continue;
            };
            let list = list_of(&steps, session, id);
            match ev(h) {
                "TaskCreated" => {
                    // The TaskCreate call this attempt belongs to succeeded with the same id.
                    let post = hooks[i..]
                        .iter()
                        .find(|p| {
                            ev(p) == "PostToolUse"
                                && p["tool_name"] == "TaskCreate"
                                && p["session_id"] == session
                        })
                        .unwrap_or_else(|| panic!("{case}: no TaskCreate Post for {id}"));
                    assert_eq!(post["tool_response"]["task"]["id"], id, "{case}");
                    let ids = created.entry(list).or_default();
                    assert!(!ids.contains(&id.to_owned()), "{case}: {id} created twice");
                    ids.push(id.to_owned());
                }
                "TaskCompleted" => {
                    assert!(
                        created
                            .get(&list)
                            .is_some_and(|ids| ids.iter().any(|c| c == id)),
                        "{case}: {id} completed in {list} before it was created"
                    );
                }
                _ => {}
            }
        }
        assert!(!created.is_empty(), "{case}");
    }
}

#[test]
fn hyg_3_task_events_per_session_scope() {
    for case in scenarios("claude/tasks") {
        let f = facts(&case);
        if fact(&f, "shared_list") == ["yes"] {
            continue;
        }
        let mut created = BTreeSet::new();
        for h in rows(&case, "hooks") {
            let (Some(session), Some(id)) = (h["session_id"].as_str(), str_at(&h, &["task_id"]))
            else {
                continue;
            };
            match ev(&h) {
                "TaskCreated" => {
                    created.insert((session.to_owned(), id.to_owned()));
                }
                "TaskCompleted" => assert!(
                    created.contains(&(session.to_owned(), id.to_owned())),
                    "{case}: {id} completed outside its session scope"
                ),
                _ => {}
            }
        }
    }
}

#[test]
fn hyg_3_join_3_fresh_and_resumed_list_numbering() {
    let case = "claude/tasks/two-sessions";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let mut fresh = BTreeSet::new();
    let mut expected = BTreeMap::new();
    let mut resumed = 0;
    for h in &hooks {
        let session = h["session_id"].as_str().unwrap();
        match ev(h) {
            "SessionStart" => {
                let id = match h["source"].as_str().unwrap() {
                    "startup" => {
                        assert!(fresh.insert(session));
                        "1"
                    }
                    "resume" => {
                        assert!(fresh.contains(session));
                        assert_eq!(h["session_id"], hooks[0]["session_id"]);
                        resumed += 1;
                        "2"
                    }
                    source => panic!("unexpected start {source}"),
                };
                assert!(expected.insert(session, id).is_none());
            }
            "TaskCreated" => {
                let id = expected.remove(session).unwrap();
                assert_eq!(h["task_id"], id);
                assert_eq!(list_of(&steps, session, id), session);
                assert_eq!(fs_status(case, session, id).as_deref(), Some("pending"));
            }
            "SessionEnd" => assert!(!expected.contains_key(session)),
            _ => {}
        }
    }
    assert!(expected.is_empty());
    assert_eq!((fresh.len(), resumed), (4, 1));
}

#[test]
fn hyg_3_join_3_shared_list_continues_numbering_across_sessions() {
    let case = "claude/tasks/shared-list";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let events: Vec<_> = hooks
        .iter()
        .filter(|h| matches!(ev(h), "TaskCreated" | "TaskCompleted"))
        .collect();
    let [first, second, done] = events.as_slice() else {
        panic!("expected two creates and one completion")
    };
    assert_ne!(first["session_id"], second["session_id"]);
    assert_eq!(second["session_id"], done["session_id"]);
    for (h, event, id) in [
        (first, "TaskCreated", "1"),
        (second, "TaskCreated", "2"),
        (done, "TaskCompleted", "1"),
    ] {
        assert_eq!(ev(h), event);
        assert_eq!(h["task_id"], id);
        assert_eq!(
            list_of(&steps, h["session_id"].as_str().unwrap(), id),
            "demo-s6-list"
        );
    }
    assert_eq!(
        fs_status(case, "demo-s6-list", "1").as_deref(),
        Some("completed")
    );
    assert_eq!(
        fs_status(case, "demo-s6-list", "2").as_deref(),
        Some("pending")
    );
}

#[test]
fn hyg_3_clh_8_single_foreground_subagent_task_uses_root_list() {
    let case = "claude/tasks/subagent-task";
    let hooks = rows(case, "hooks");
    let root = hooks[0]["session_id"].as_str().unwrap();
    let foreground = hooks
        .iter()
        .find(|h| {
            ev(h) == "PostToolUse"
                && h["tool_name"] == "Agent"
                && h["tool_input"]["run_in_background"] == false
        })
        .unwrap();
    let agent = foreground["tool_response"]["agentId"].as_str().unwrap();
    assert!(is_subagent_id(agent));
    assert_eq!(foreground["session_id"], root);
    let events: Vec<_> = hooks
        .iter()
        .filter(|h| matches!(ev(h), "TaskCreated" | "TaskCompleted"))
        .collect();
    assert_eq!(events.len(), 2);
    for (h, event) in events.iter().zip(["TaskCreated", "TaskCompleted"]) {
        assert_eq!(ev(h), event);
        assert_eq!(h["agent_id"], agent);
        assert!(h["agent_type"].as_str().is_some_and(|t| !t.is_empty()));
        assert_eq!(h["session_id"], root);
        assert_eq!(h["task_id"], "1");
    }
    assert_eq!(list_of(&rows(case, "timeline"), root, "1"), root);
    assert_eq!(fs_status(case, root, "1").as_deref(), Some("completed"));
}

/// Polls ending between consecutive task calls in the serial D47 scenario.
fn mutations(steps: &[Value], from: f64, to: f64) -> Vec<&Value> {
    steps
        .iter()
        .filter(|s| {
            s["source"] == "fs"
                && s["path"]
                    .as_str()
                    .is_some_and(|p| p.starts_with("tasks/") && p.ends_with(".json"))
                && (from..to).contains(&s["dt_ms"].as_f64().unwrap())
        })
        .collect()
}

#[test]
fn hyg_3_task_storage_follows_observed_transitions() {
    let cases = scenarios("claude/tasks");
    assert!(cases.iter().any(|c| c == CASE));
    for case in cases {
        if case == CASE || !fact(&facts(&case), "transition").is_empty() {
            check_transitions(&case, &rows(&case, "hooks"), &rows(&case, "timeline"));
        }
    }
}

const CASE: &str = "claude/tasks/create-complete";

fn check_transitions(case: &str, hooks: &[Value], steps: &[Value]) {
    let f = facts(case);
    let transitions: BTreeMap<&str, (&str, &str)> = fact(&f, "transition")
        .into_iter()
        .map(|v| {
            let mut w = v.split(' ');
            (w.next().unwrap(), (w.next().unwrap(), w.next().unwrap()))
        })
        .collect();
    let starts: Vec<(f64, usize)> = steps
        .iter()
        .filter(|s| s["source"] == "hook")
        .map(|s| {
            let line = s["hook_line"].as_u64().unwrap() as usize;
            (s["dt_ms"].as_f64().unwrap(), line)
        })
        .collect();
    let task_pres: Vec<(f64, usize)> = starts
        .iter()
        .copied()
        .filter(|(_, l)| {
            let h = &hooks[l - 1];
            ev(h) == "PreToolUse"
                && h["tool_name"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("Task") && t != "TaskOutput")
        })
        .collect();
    let session = hooks[0]["session_id"].as_str().unwrap();
    let mut status = BTreeMap::new();
    let mut expected_completions = Vec::new();
    let mut observed = BTreeSet::new();
    for (k, &(at, line)) in task_pres.iter().enumerate() {
        let pre = &hooks[line - 1];
        assert_eq!(pre["session_id"], session);
        let end = task_pres.get(k + 1).map_or(f64::INFINITY, |n| n.0);
        let post = hooks[line..]
            .iter()
            .position(|h| {
                ev(h) == "PostToolUse"
                    && h["session_id"] == session
                    && h["tool_use_id"] == pre["tool_use_id"]
            })
            .unwrap()
            + line;
        assert!(post < task_pres.get(k + 1).map_or(hooks.len(), |n| n.1 - 1));
        assert_eq!(hooks[post]["tool_name"], pre["tool_name"]);
        let call = &hooks[line..post];
        let tool = pre["tool_name"].as_str().unwrap();
        let (key, id) = match tool {
            "TaskCreate" => {
                let id = hooks[post]["tool_response"]["task"]["id"].as_str().unwrap();
                assert!(call.iter().any(|h| ev(h) == "TaskCreated"
                    && h["session_id"] == session
                    && h["task_id"] == id));
                assert!(status.insert(id, "pending").is_none());
                ("create".to_owned(), id)
            }
            "TaskUpdate" => {
                let id = pre["tool_input"]["taskId"].as_str().unwrap();
                let to = pre["tool_input"]["status"].as_str().unwrap();
                let previous = status.insert(id, to).unwrap();
                (
                    if previous == to {
                        format!("{to}_again")
                    } else {
                        to.to_owned()
                    },
                    id,
                )
            }
            _ => continue,
        };
        let (op, hook) = transitions
            .get(key.as_str())
            .unwrap_or_else(|| panic!("{case}: no transition fact for {key}"));
        let changes = mutations(steps, at, end);
        assert_eq!(
            changes.len(),
            usize::from(*op != "none"),
            "{case}: {key} of {id}"
        );
        for step in changes {
            assert_eq!(
                step["path"],
                format!("tasks/{session}/{id}.json"),
                "mutation path"
            );
            assert_eq!(step["op"], *op);
            if *op != "delete" {
                assert_eq!(step["doc"]["id"], id, "mutation id");
                assert_eq!(step["doc"]["status"], status[id], "mutation status");
            }
        }
        if *hook == "TaskCompleted" {
            let attempts: Vec<_> = call
                .iter()
                .enumerate()
                .filter(|(_, h)| ev(h) == "TaskCompleted")
                .collect();
            assert_eq!(attempts.len(), 1, "completion hooks for {key} of {id}");
            let (offset, h) = attempts[0];
            assert_eq!(h["task_id"], id, "completion hooks: task");
            assert_eq!(h["session_id"], session, "completion hooks: session");
            let completion = line + offset + 1;
            let time_of = |target| starts.iter().find(|(_, n)| *n == target).unwrap().0;
            assert!(
                (at..time_of(post + 1)).contains(&time_of(completion)),
                "completion hooks outside call"
            );
            expected_completions.push(completion);
        }
        observed.insert(key);
    }
    // Include hooks outside calls and in read-only or repeated updates.
    let actual: Vec<_> = hooks
        .iter()
        .enumerate()
        .filter(|(_, h)| ev(h) == "TaskCompleted")
        .map(|(i, _)| i + 1)
        .collect();
    assert_eq!(actual, expected_completions, "completion hooks");
    let timeline: Vec<_> = starts
        .iter()
        .filter(|(_, line)| ev(&hooks[line - 1]) == "TaskCompleted")
        .map(|(_, line)| *line)
        .collect();
    assert_eq!(
        timeline, expected_completions,
        "completion hooks in timeline"
    );
    assert_eq!(observed.len(), transitions.len());
    assert!(!status.is_empty());
    for (id, s) in status {
        assert_eq!(
            fs_status(case, session, id).as_deref(),
            (s != "deleted").then_some(s),
            "{case}: stored {id}"
        );
    }
}

fn fs_status(case: &str, list: &str, id: &str) -> Option<String> {
    let path = format!("tests/fixtures/{case}/storage/tasks/{list}/{id}.json");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => panic!("{path}: {e}"),
    };
    let doc: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["id"], id, "{path}");
    Some(doc["status"].as_str().unwrap().to_owned())
}

#[test]
fn hyg_3_teammate_task_events_never_have_the_subagent_shape() {
    let case = "claude/tasks/teammate-task";
    let ids: Vec<String> = rows(case, "hooks")
        .into_iter()
        .filter(|h| matches!(ev(h), "TaskCreated" | "TaskCompleted"))
        .filter_map(|h| h["agent_id"].as_str().map(str::to_owned))
        .collect();
    assert!(!ids.is_empty());
    for id in ids {
        assert!(!is_subagent_id(&id), "{case}: {id}");
    }
}

/// privacy.md CLH-8, states.md D47 and JOIN-4: the documented implicit completion. A teammate that
/// ends its turn with an `in_progress` task fires a flagged `TaskCompleted` for it once per turn
/// end, before its `TeammateIdle`, with no `TaskUpdate` to `completed`, and the task file stays
/// `in_progress`.
#[test]
fn hyg_3_teammate_implicit_completion_keeps_file_in_progress() {
    let case = "claude/tasks/teammate-task";
    let f = facts(case);
    let ids = fact(&f, "implicit_completion");
    assert!(!ids.is_empty(), "{case}: no implicit_completion fact");
    let hooks = rows(case, "hooks");
    for id in ids {
        let completions: Vec<usize> = hooks
            .iter()
            .enumerate()
            .filter(|(_, h)| ev(h) == "TaskCompleted" && h["task_id"] == id)
            .map(|(i, _)| i)
            .collect();
        assert!(completions.len() >= 2, "{case}: task {id}: {completions:?}");
        for &i in &completions {
            let agent = hooks[i]["agent_id"].as_str().unwrap_or("");
            assert!(
                !agent.is_empty() && !is_subagent_id(agent),
                "{case}: task {id} line {} is not a teammate's",
                i + 1
            );
            assert!(
                hooks[i + 1..]
                    .iter()
                    .take_while(|h| ev(h) != "TaskCompleted")
                    .any(|h| ev(h) == "TeammateIdle" && h["agent_id"] == agent),
                "{case}: task {id} line {}: no TeammateIdle after it",
                i + 1
            );
        }
        let explicit = hooks.iter().any(|h| {
            h["tool_name"] == "TaskUpdate"
                && h["tool_input"]["taskId"] == id
                && h["tool_input"]["status"] == "completed"
        });
        assert!(!explicit, "{case}: task {id} has a TaskUpdate to completed");
        assert_eq!(
            fs_status(
                case,
                &list_of(
                    &rows(case, "timeline"),
                    hooks[0]["session_id"].as_str().unwrap(),
                    id
                ),
                id
            )
            .as_deref(),
            Some("in_progress"),
            "{case}: stored {id}"
        );
    }
}

fn corrupt_transition(change: impl FnOnce(&mut [Value], &mut [Value])) {
    let mut hooks = rows(CASE, "hooks");
    let mut steps = rows(CASE, "timeline");
    change(&mut hooks, &mut steps);
    check_transitions(CASE, &hooks, &steps);
}

#[test]
#[should_panic(expected = "completion hooks")]
fn hyg_3_d47_rejects_swapped_completions() {
    corrupt_transition(|hooks, _| hooks.swap(14, 17));
}

#[test]
#[should_panic(expected = "completion hooks")]
fn hyg_3_d47_rejects_wrong_completion_session() {
    corrupt_transition(|hooks, _| {
        hooks[14]["session_id"] = "00000000-0000-4000-8000-00000000005e".into()
    });
}

#[test]
#[should_panic(expected = "completion hooks")]
fn hyg_3_d47_rejects_duplicate_completion() {
    corrupt_transition(|hooks, _| hooks[32] = hooks[14].clone());
}

#[test]
#[should_panic(expected = "completion hooks")]
fn hyg_3_d47_rejects_unexpected_completion_after_read() {
    corrupt_transition(|hooks, _| {
        hooks[32] = hooks[14].clone();
        hooks[32]["task_id"] = "3".into();
    });
}

#[test]
#[should_panic(expected = "completion hooks")]
fn hyg_3_d47_rejects_completion_after_post() {
    corrupt_transition(|hooks, _| hooks.swap(14, 15));
}

fn reopen(steps: &mut [Value]) -> &mut Value {
    steps
        .iter_mut()
        .find(|s| s["op"] == "replace" && s["doc"]["status"] == "pending")
        .unwrap()
}

#[test]
#[should_panic(expected = "mutation path")]
fn hyg_3_d47_rejects_wrong_list() {
    corrupt_transition(|_, steps| reopen(steps)["path"] = "tasks/demo-other/1.json".into());
}

#[test]
#[should_panic(expected = "mutation id")]
fn hyg_3_d47_rejects_wrong_document_id() {
    corrupt_transition(|_, steps| reopen(steps)["doc"]["id"] = "2".into());
}

#[test]
#[should_panic(expected = "mutation status")]
fn hyg_3_d47_rejects_stale_reopen_status() {
    corrupt_transition(|_, steps| reopen(steps)["doc"]["status"] = "completed".into());
}

#[test]
fn hyg_3_d47_final_storage_is_list_specific() {
    let case = "claude/tasks/two-sessions";
    let hooks = rows(case, "hooks");
    let other = hooks
        .iter()
        .find(|h| ev(h) == "SessionStart" && h["session_id"] != hooks[0]["session_id"])
        .unwrap();
    assert_eq!(
        fs_status(case, other["session_id"].as_str().unwrap(), "2"),
        None
    );
}
