//! HYG-3 and the rule evidence of the S6 background fixtures (`claude/background`, `claude/waits`,
//! `claude/jobs`, and the task scenarios' timelines): DR-BG verdicts recomputed from the timeline
//! intervals, privacy.md CLH-16's background-id evidence and leak markers, and states.md D48's
//! snapshot classes and marks.

mod common;

use common::{fact, facts, hook_span, is_shell_id, is_subagent_id, rows, scenarios};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const FAMILIES: [&str; 4] = [
    "claude/tasks",
    "claude/background",
    "claude/waits",
    "claude/jobs",
];
/// CLH-16's closed `background_tasks` type set (FLD-8).
const TYPES: [&str; 7] = [
    "shell",
    "subagent",
    "monitor",
    "workflow",
    "teammate",
    "cloud_session",
    "mcp_task",
];
/// The `background_tasks` statuses S6 observed (FLD-8), and the running members.
const STATUSES: [&str; 1] = ["running"];
const RUNNING: [&str; 1] = ["running"];
const SHELL_CAP: usize = 32;
const LEAK: [&str; 5] = [
    "demo-leak-subject",
    "demo-leak-command",
    "demo-leak-desc",
    "demo-leak-bgtask",
    "demo-worker",
];

fn ev(h: &Value) -> &str {
    h["hook_event_name"].as_str().unwrap()
}

fn line_of(hooks: &[Value], pred: impl Fn(&Value) -> bool) -> Option<usize> {
    hooks.iter().position(pred).map(|i| i + 1)
}

/// The marker number and duration of a marked command (`touch .../demo-<n>.start; sleep <N>; ...`).
fn marked(cmd: &str) -> Option<(String, u64)> {
    let n = cmd
        .split("demo-")
        .nth(1)?
        .split(".start")
        .next()?
        .to_owned();
    let secs = cmd
        .split("sleep ")
        .nth(1)?
        .split(';')
        .next()?
        .trim()
        .parse()
        .ok()?;
    Some((n, secs))
}

fn marker<'a>(steps: &'a [Value], n: &str, kind: &str) -> Option<&'a Value> {
    let path = format!("mk/demo-{n}.{kind}");
    steps
        .iter()
        .find(|s| s["source"] == "marker" && s["path"] == path.as_str())
}

fn ms(s: &Value, key: &str) -> f64 {
    s[key].as_f64().unwrap()
}

/// DR-BG for one call, from the timeline's intervals.
fn drbg(steps: &[Value], pre: (f64, f64), post: (f64, f64), n: &str, secs: u64) -> &'static str {
    let label = format!("mk:{n}");
    // A reused process label cannot identify this call until its prior owner is gone.
    let mut prior_alive = false;
    for step in steps
        .iter()
        .filter(|s| s["source"] == "process" && ms(s, "dt_lo_ms") <= pre.1)
    {
        if step["label"] == label && step["op"] == "gone" && ms(step, "dt_ms") < pre.0 {
            prior_alive = false;
        } else if (step["label"] == label && step["op"] == "alive")
            || (step["op"] == "sample"
                && step["alive"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a == &label))
        {
            prior_alive = true;
        }
    }
    if prior_alive {
        return "indeterminate";
    }
    let end = marker(steps, n, "end");
    let alive_after = steps.iter().any(|s| {
        s["source"] == "process"
            && s["op"] == "sample"
            && ms(s, "dt_lo_ms") > post.1
            && s["alive"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == label.as_str())
            && end.is_none_or(|e| ms(e, "dt_lo_ms") > ms(s, "dt_ms"))
    });
    if alive_after {
        return "supporting";
    }
    let start = marker(steps, n, "start");
    if let (Some(e), Some(st)) = (end, start)
        && ms(e, "dt_ms") < post.0
        && post.0 - ms(st, "dt_lo_ms") >= ((secs - 1) * 1000) as f64
    {
        return "contradictory";
    }
    "indeterminate"
}

fn check_drbg(key: &str) -> usize {
    let mut checked = 0;
    for family in FAMILIES {
        for case in scenarios(family) {
            let f = facts(&case);
            let hooks = rows(&case, "hooks");
            let steps = rows(&case, "timeline");
            for v in fact(&f, key) {
                let (call, want) = v.split_once(' ').unwrap();
                let pre = line_of(&hooks, |h| {
                    ev(h) == "PreToolUse" && h["tool_use_id"] == call
                })
                .unwrap_or_else(|| panic!("{case}: no Pre for {call}"));
                let post = line_of(&hooks, |h| {
                    matches!(ev(h), "PostToolUse" | "PostToolUseFailure")
                        && h["tool_use_id"] == call
                })
                .unwrap_or_else(|| panic!("{case}: no Post for {call}"));
                let cmd = hooks[pre - 1]["tool_input"]["command"].as_str().unwrap();
                let (n, secs) = marked(cmd).unwrap();
                let got = drbg(
                    &steps,
                    hook_span(&steps, pre),
                    hook_span(&steps, post),
                    &n,
                    secs,
                );
                assert_eq!(got, want, "{case}: {call}");
                assert_ne!(got, "contradictory", "{case}: {call}");
                checked += 1;
            }
        }
    }
    checked
}

#[test]
fn hyg_3_background_bash_ends_at_launch() {
    assert!(check_drbg("drbg") > 0);
}

#[test]
fn hyg_3_moved_calls_end_at_the_move() {
    assert!(check_drbg("drbg_moved") > 0);
}

#[test]
fn hyg_3_s6_timelines_are_well_formed() {
    for family in FAMILIES {
        for case in scenarios(family) {
            let hooks = rows(&case, "hooks");
            let mut used = BTreeSet::new();
            let mut clock = 0.0;
            for (i, s) in rows(&case, "timeline").iter().enumerate() {
                assert_eq!(s["seq"], i + 1, "{case}");
                let now = ms(s, "dt_ms");
                assert!(now >= clock, "{case} step {}", i + 1);
                clock = now;
                if let Some(lo) = s["dt_lo_ms"].as_f64() {
                    assert!(lo <= now, "{case} step {}", i + 1);
                }
                if let Some(end) = s["dt_end_ms"].as_f64() {
                    assert!(now <= end, "{case} step {}", i + 1);
                }
                if let Some(line) = s["hook_line"].as_u64() {
                    let line = line as usize;
                    assert!((1..=hooks.len()).contains(&line), "{case} step {}", i + 1);
                    assert!(used.insert(line), "{case}: hook line {line} used twice");
                }
            }
            assert_eq!(used.len(), hooks.len(), "{case}: hook lines without a step");
        }
    }
}

fn label(case: &str) -> String {
    fact(&facts(case), "label")[0].to_owned()
}

fn bgid(case: &str) -> Option<String> {
    fact(&facts(case), "bgid").first().map(|s| (*s).to_owned())
}

/// Every background id of a scenario: Bash `backgroundTaskId`s and `shell` entry ids of `Stop`s.
fn background_ids(hooks: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for h in hooks {
        if let Some(id) = h["tool_response"]["backgroundTaskId"].as_str() {
            out.push(id.to_owned());
        }
        if ev(h) == "Stop" {
            for e in h["background_tasks"].as_array().into_iter().flatten() {
                if e["type"] == "shell"
                    && let Some(id) = e["id"].as_str()
                {
                    out.push(id.to_owned());
                }
            }
        }
    }
    out
}

fn background_cases() -> Vec<String> {
    FAMILIES
        .iter()
        .flat_map(|f| scenarios(f))
        .filter(|c| bgid(c).is_some())
        .collect()
}

#[test]
fn clh_16_fixture_background_ids_match_the_kept_shape() {
    let mut checked = 0;
    for case in background_cases() {
        let hooks = rows(&case, "hooks");
        match bgid(&case).as_deref() {
            Some("kept") if label(&case) == "Observed" => {
                for id in background_ids(&hooks) {
                    assert!(is_shell_id(&id), "{case}: {id}");
                    checked += 1;
                }
            }
            Some("kept") => {}
            Some("counts-only") => {
                let f = facts(&case);
                let bad = fact(&f, "counterexample");
                assert!(
                    !bad.is_empty(),
                    "{case}: counts-only without a counterexample"
                );
                for id in bad {
                    assert!(
                        background_ids(&hooks).iter().any(|i| i == id),
                        "{case}: {id}"
                    );
                }
            }
            other => panic!("{case}: bgid {other:?}"),
        }
    }
    let same = rows("claude/background/same-input", "hooks");
    let launched: Vec<_> = same
        .iter()
        .filter_map(|h| h["tool_response"]["backgroundTaskId"].as_str())
        .collect();
    assert_eq!(launched.len(), 3);
    assert_eq!(launched.iter().collect::<BTreeSet<_>>().len(), 3);
    assert!(checked > 0);
}

#[test]
fn clh_16_fixture_background_ids_hold_no_input_text() {
    for case in background_cases() {
        let f = facts(&case);
        let skip = fact(&f, "counterexample");
        let hooks = rows(&case, "hooks");
        let mut inputs = BTreeSet::new();
        for h in &hooks {
            for k in ["command", "description"] {
                if let Some(v) = h["tool_input"][k].as_str() {
                    inputs.insert(v.to_owned());
                }
            }
            for k in ["cwd", "session_id"] {
                if let Some(v) = h[k].as_str() {
                    inputs.insert(v.to_owned());
                }
            }
        }
        for id in background_ids(&hooks) {
            if skip.contains(&id.as_str()) {
                continue;
            }
            assert!(
                !id.contains(['/', '.', '-']) && !id.contains(char::is_whitespace),
                "{case}: {id}"
            );
            assert!(!LEAK.iter().any(|t| id.contains(t)), "{case}: {id}");
            for text in &inputs {
                assert!(
                    !text.contains(&id) && !id.contains(text.as_str()),
                    "{case}: {id}"
                );
            }
        }
    }
}

#[test]
fn clh_16_fixture_stop_entries_carry_leak_markers() {
    let mut entries = 0;
    for case in background_cases() {
        let synthetic = label(&case) == "Synthetic";
        for h in rows(&case, "hooks") {
            for e in h["background_tasks"].as_array().into_iter().flatten() {
                for k in ["description", "command", "name"] {
                    if let Some(v) = e[k].as_str() {
                        assert!(
                            v.starts_with("demo:") && v.contains("demo-leak-bgtask"),
                            "{case}: {k}"
                        );
                    }
                }
                let ty = e["type"].as_str().unwrap_or("");
                let status = e["status"].as_str().unwrap_or("");
                assert!(synthetic || TYPES.contains(&ty), "{case}: type {ty}");
                assert!(
                    synthetic || STATUSES.contains(&status),
                    "{case}: status {status}"
                );
                entries += 1;
            }
        }
    }
    assert!(entries > 0);
}

/// D48's snapshot of one `Stop`: class, running counts per type, running shell ids (None when
/// omitted).
fn snapshot(
    h: &Value,
) -> (
    &'static str,
    BTreeMap<String, u64>,
    Option<BTreeSet<String>>,
) {
    if ev(h) != "Stop" || flagged(h) {
        return ("none", BTreeMap::new(), None);
    }
    let Some(list) = h.get("background_tasks").and_then(Value::as_array) else {
        return ("none", BTreeMap::new(), None);
    };
    let mut complete = true;
    let mut counts = BTreeMap::new();
    let mut shells = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for e in list {
        let (Some(ty), Some(status)) = (e["type"].as_str(), e["status"].as_str()) else {
            complete = false;
            continue;
        };
        if !TYPES.contains(&ty) {
            complete = false;
        }
        if !STATUSES.contains(&status) {
            complete = false;
            continue;
        }
        if let Some(id) = e["id"].as_str()
            && !ids.insert(id.to_owned())
        {
            complete = false;
        }
        if !RUNNING.contains(&status) {
            continue;
        }
        let key = if TYPES.contains(&ty) { ty } else { "other" };
        let count = counts.entry(key.to_owned()).or_insert(0);
        *count += 1;
        complete &= *count <= 10_000;
        if ty == "shell" {
            match e["id"].as_str().filter(|id| is_shell_id(id)) {
                Some(id) => {
                    shells.insert(id.to_owned());
                }
                None => complete = false,
            }
        }
    }
    counts.retain(|_, n| *n <= 10_000);
    let shells = if shells.len() > SHELL_CAP {
        complete = false;
        None
    } else {
        Some(shells)
    };
    let class = if complete { "complete" } else { "partial" };
    (class, counts, shells)
}

/// CLH-1 allows a shaped agent id only on the five subagent-aware events.
fn flagged(h: &Value) -> bool {
    match h.get("agent_id") {
        None => matches!(ev(h), "SubagentStart" | "SubagentStop"),
        Some(id) => {
            !matches!(
                ev(h),
                "SubagentStart"
                    | "SubagentStop"
                    | "PreToolUse"
                    | "PostToolUse"
                    | "PermissionRequest"
            ) || !id.as_str().is_some_and(is_subagent_id)
        }
    }
}

#[test]
fn d48_fixture_snapshots_match_readme() {
    let mut checked = 0;
    for case in background_cases() {
        let hooks = rows(&case, "hooks");
        for v in fact(&facts(&case), "snapshot") {
            let w: Vec<&str> = v.split(' ').collect();
            let line: usize = w[0].parse().unwrap();
            let h = &hooks[line - 1];
            assert_eq!(ev(h), "Stop", "{case}: line {line}");
            let (class, counts, shells) = snapshot(h);
            let counts = counts
                .iter()
                .map(|(k, n)| format!("{k}={n}"))
                .collect::<Vec<_>>()
                .join(",");
            let shells = shells.map_or("omitted".to_owned(), |s| {
                if s.is_empty() {
                    "-".to_owned()
                } else {
                    s.into_iter().collect::<Vec<_>>().join(",")
                }
            });
            let counts = if counts.is_empty() {
                "-".to_owned()
            } else {
                counts
            };
            assert_eq!(
                [class, counts.as_str(), shells.as_str()],
                [w[1], w[2], w[3]],
                "{case}: line {line}"
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn d48_fixture_marks_follow_complete_snapshots() {
    let mut checked = 0;
    for case in background_cases() {
        let f = facts(&case);
        let want = fact(&f, "mark");
        if bgid(&case).as_deref() == Some("counts-only") {
            assert!(want.is_empty(), "{case}: counts-only states no mark");
            continue;
        }
        let hooks = rows(&case, "hooks");
        let steps = rows(&case, "timeline");
        let times: Vec<_> = (1..=hooks.len())
            .map(|line| hook_span(&steps, line).0)
            .collect();
        check_marks(&hooks, &times, &want).unwrap_or_else(|err| panic!("{case}: {err}"));
        checked += want.len();
    }
    assert!(checked > 0);
}

fn check_marks(hooks: &[Value], times: &[f64], want: &[&str]) -> Result<(), String> {
    let after = replay(hooks, times);
    let mut stated = BTreeSet::new();
    for v in want {
        let w: Vec<_> = v.split(' ').collect();
        let line: usize = w[0].parse().unwrap();
        let launches = &after[line - 1];
        let session = hooks[line - 1]["session_id"].as_str().unwrap();
        let current = &launches[session];
        // Only fall back to history if the current session has no such ID.
        let local = current.iter().any(|l| l.id == w[1]);
        let mut matches = launches
            .iter()
            .filter(|(key, _)| !local || **key == session)
            .flat_map(|(_, items)| items)
            .filter(|l| l.id == w[1]);
        if matches.next().and_then(|l| l.mark) != Some(w[2]) || matches.next().is_some() {
            return Err(format!("wrong or ambiguous mark: {v}"));
        }
        if local {
            stated.insert((line, w[1]));
        }
    }
    for (i, h) in hooks.iter().enumerate() {
        if ev(h) == "Stop" {
            for launch in &after[i][h["session_id"].as_str().unwrap()] {
                if launch.mark.is_some() && !stated.contains(&(i + 1, launch.id.as_str())) {
                    return Err(format!("line {} states no mark for {}", i + 1, launch.id));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn d48_current_session_owns_reused_id() {
    let hooks = [
        bash_post("demo-a", "toolu_test1", "b00000001"),
        bash_post("demo-b", "toolu_test1", "b00000001"),
        json!({"session_id":"demo-b","hook_event_name":"Stop","background_tasks":[]}),
        json!({"session_id":"demo-c","hook_event_name":"SessionStart"}),
    ];
    let times = [0., 1., 2., 3.];
    let valid = "3 b00000001 finished";
    assert!(check_marks(&hooks, &times, &[valid]).is_ok());
    assert!(check_marks(&hooks, &times, &["3 b00000001 launched"]).is_err());
    assert!(check_marks(&hooks, &times, &[valid, "4 b00000001 launched"]).is_err());
}

#[test]
fn d48_ambiguous_incarnation_cannot_back_a_mark() {
    let post = bash_post("demo-a", "toolu_test1", "b00000001");
    let pre = json!({"session_id":"demo-a","hook_event_name":"PreToolUse","tool_name":"Bash","tool_use_id":"toolu_test1"});
    assert!(
        check_marks(
            &[post.clone(), pre, post],
            &[0., 600_001., 600_002.],
            &["3 b00000001 launched"]
        )
        .is_err()
    );
}

#[test]
fn d48_historical_facts_do_not_cover_current_stop() {
    let case = "claude/background/same-input";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let times: Vec<_> = (1..=hooks.len())
        .map(|line| hook_span(&steps, line).0)
        .collect();
    let f = facts(case);
    let mut want = fact(&f, "mark");
    check_marks(&hooks, &times, &want).unwrap();
    want.retain(|v| *v != "17 b0000000c running");
    assert!(check_marks(&hooks, &times, &want).is_err());
}

#[derive(Clone, Debug)]
struct Launch {
    id: String,
    mark: Option<&'static str>,
}

#[derive(Default)]
struct Call {
    active: bool,
    tombstone: Option<f64>,
    launches: BTreeMap<usize, Launch>,
    incarnation: usize,
}

#[derive(Default)]
struct Scope<'a> {
    calls: BTreeMap<&'a str, Call>,
}

impl<'a> Scope<'a> {
    fn apply(&mut self, h: &'a Value, time: f64) {
        if flagged(h) {
            return;
        }
        match ev(h) {
            "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "PermissionDenied" => {
                let Some(id) = h["tool_use_id"].as_str() else {
                    return;
                };
                let call = self.calls.entry(id).or_default();
                if ev(h) == "PreToolUse" {
                    if let Some(end) = call.tombstone {
                        if time - end <= 600_000. {
                            return;
                        }
                        call.incarnation += 1;
                        call.tombstone = None;
                    }
                    call.active = true;
                    return;
                }
                // LATE-1 only tombstones ends for inactive calls.
                if !call.active {
                    call.tombstone = Some(time);
                }
                call.active = false;
                if ev(h) == "PostToolUse"
                    && h["tool_name"] == "Bash"
                    && let Some(shell) = h["tool_response"]["backgroundTaskId"]
                        .as_str()
                        .filter(|s| is_shell_id(s))
                {
                    let launch = call
                        .launches
                        .entry(call.incarnation)
                        .or_insert_with(|| Launch {
                            id: shell.to_owned(),
                            mark: Some("launched"),
                        });
                    if launch.id != shell {
                        launch.mark = None;
                    }
                }
            }
            "Stop" | "SessionEnd" => {
                let (class, _, shells) = snapshot(h);
                for launch in self
                    .calls
                    .values_mut()
                    .flat_map(|c| c.launches.values_mut())
                {
                    // A conflict permanently suppresses the displayed mark.
                    if launch.mark.is_none() {
                        continue;
                    }
                    if shells.as_ref().is_some_and(|ids| ids.contains(&launch.id)) {
                        launch.mark = Some("running");
                    } else if class == "complete" || ev(h) == "SessionEnd" {
                        launch.mark = Some("finished");
                    }
                }
            }
            _ => {}
        }
    }
}

/// README facts may still name a previous session's shells (same-input).
fn replay<'a>(hooks: &'a [Value], times: &[f64]) -> Vec<BTreeMap<&'a str, Vec<Launch>>> {
    assert_eq!(hooks.len(), times.len());
    let mut scopes = BTreeMap::<&str, Scope>::new();
    hooks
        .iter()
        .zip(times)
        .map(|(h, &time)| {
            let scope = scopes.entry(h["session_id"].as_str().unwrap()).or_default();
            scope.apply(h, time);
            scopes
                .iter()
                .map(|(&session, scope)| {
                    let launches = scope
                        .calls
                        .values()
                        .flat_map(|c| c.launches.values().cloned())
                        .collect();
                    (session, launches)
                })
                .collect()
        })
        .collect()
}

#[test]
fn d46_sample_strictly_between_post_and_end() {
    let sample = json!({"source":"process","op":"sample","alive":["mk:7"],"dt_lo_ms":4,"dt_ms":6});
    for (lo, want) in [
        (5, "indeterminate"),
        (6, "indeterminate"),
        (7, "supporting"),
    ] {
        let end = json!({"source":"marker","path":"mk/demo-7.end","dt_lo_ms":lo,"dt_ms":8});
        assert_eq!(
            drbg(&[sample.clone(), end], (1., 1.5), (2., 3.), "7", 10),
            want
        );
    }
    assert_eq!(
        drbg(&[sample], (1., 1.5), (2., 4.), "7", 10),
        "indeterminate"
    );
}

#[test]
fn d46_prior_sighting_needs_resolution_before_pre() {
    let sample = json!({"source":"process","op":"sample","alive":["mk:7"],"dt_lo_ms":8,"dt_ms":9});
    let gone = json!({"source":"process","op":"gone","label":"mk:7","dt_lo_ms":2,"dt_ms":3});
    for prior in [
        json!({"source":"process","op":"alive","label":"mk:7","dt_lo_ms":0,"dt_ms":1}),
        json!({"source":"process","op":"sample","alive":["mk:7"],"dt_lo_ms":0,"dt_ms":1}),
    ] {
        assert_eq!(
            drbg(
                &[prior.clone(), sample.clone()],
                (4., 4.5),
                (5., 6.),
                "7",
                10
            ),
            "indeterminate"
        );
        for hi in [4, 5] {
            let mut unresolved = gone.clone();
            unresolved["dt_ms"] = json!(hi);
            assert_eq!(
                drbg(
                    &[prior.clone(), unresolved, sample.clone()],
                    (4., 4.5),
                    (5., 6.),
                    "7",
                    10
                ),
                "indeterminate"
            );
        }
        assert_eq!(
            drbg(
                &[prior, gone.clone(), sample.clone()],
                (4., 4.5),
                (5., 6.),
                "7",
                10
            ),
            "supporting"
        );
    }
}

#[test]
fn clh_16_per_type_count_limit() {
    let mut tasks = vec![json!({"type":"monitor","status":"running"}); 10000];
    tasks.push(json!({"type":"workflow","status":"running"}));
    for n in 10000..=10002 {
        let (class, counts, _) =
            snapshot(&json!({"hook_event_name":"Stop","background_tasks":tasks}));
        assert_eq!(class, if n == 10000 { "complete" } else { "partial" });
        assert_eq!(counts.get("monitor").copied(), (n == 10000).then_some(n));
        assert_eq!(counts["workflow"], 1);
        tasks.push(tasks[0].clone());
    }
}

#[test]
fn clh_1_stop_with_any_agent_id_has_no_snapshot() {
    for id in [json!("a0000000000000001"), json!(null), json!(""), json!(1)] {
        let stop = json!({"hook_event_name":"Stop","agent_id":id,"background_tasks":[]});
        assert!(flagged(&stop));
        assert_eq!(snapshot(&stop), ("none", BTreeMap::new(), None));
    }
}

fn bash_post(session: &str, call: &str, id: &str) -> Value {
    json!({"session_id":session,"hook_event_name":"PostToolUse","tool_name":"Bash","tool_use_id":call,"tool_response":{"backgroundTaskId":id}})
}

#[test]
fn late_1_d48_active_completion_does_not_create_a_tombstone() {
    let pre = json!({"session_id":"demo-a","hook_event_name":"PreToolUse","tool_name":"Bash","tool_use_id":"toolu_test1"});
    let hooks = [
        pre.clone(),
        bash_post("demo-a", "toolu_test1", "b00000001"),
        pre,
        bash_post("demo-a", "toolu_test1", "b00000002"),
    ];
    let after = replay(&hooks, &[0., 1., 660_001., 660_002.]);
    assert_eq!(after[3]["demo-a"].len(), 1);
    assert_eq!(after[3]["demo-a"][0].mark, None);
}

#[test]
fn d48_missing_pre_duplicate_conflict_and_late_2_boundary() {
    let post = bash_post("demo-a", "toolu_test1", "b00000001");
    let other = bash_post("demo-a", "toolu_test1", "b00000002");
    let pre = json!({"session_id":"demo-a","hook_event_name":"PreToolUse","tool_name":"Bash","tool_use_id":"toolu_test1"});
    let stop = json!({"session_id":"demo-a","hook_event_name":"Stop","background_tasks":[]});
    let hooks = [
        post.clone(),
        stop,
        post,
        pre.clone(),
        other.clone(),
        pre,
        other,
    ];
    let after = replay(
        &hooks,
        &[0., 1., 2., 600_002., 600_003., 1_200_004., 1_200_005.],
    );
    assert_eq!(after[0]["demo-a"][0].mark, Some("launched"));
    assert_eq!(after[2]["demo-a"].len(), 1);
    assert_eq!(after[2]["demo-a"][0].mark, Some("finished"));
    assert_eq!(after[4]["demo-a"].len(), 1);
    assert_eq!(after[4]["demo-a"][0].id, "b00000001");
    assert_eq!(after[4]["demo-a"][0].mark, None);
    assert_eq!(after[5]["demo-a"].len(), 1);
    assert_eq!(after[6]["demo-a"].len(), 2);
    assert_eq!(after[6]["demo-a"][1].mark, Some("launched"));
}

#[test]
fn d48_scopes_stop_and_session_end_and_keeps_subagent_launch() {
    let mut child = bash_post("demo-a", "toolu_test1", "b00000001");
    child["agent_id"] = json!("a0000000000000001");
    let hooks = [
        child,
        bash_post("demo-a", "toolu_test2", "b00000001"),
        bash_post("demo-b", "toolu_test1", "b00000001"),
        json!({"session_id":"demo-b","hook_event_name":"Stop","background_tasks":[{"type":"shell","status":"running","id":"b00000001"}]}),
        json!({"session_id":"demo-a","hook_event_name":"SubagentStop","agent_id":"a0000000000000001","background_tasks":[]}),
        json!({"session_id":"demo-a","hook_event_name":"Stop","agent_id":"a0000000000000001","background_tasks":[]}),
        json!({"session_id":"demo-b","hook_event_name":"SessionEnd"}),
        json!({"session_id":"demo-a","hook_event_name":"Stop"}),
    ];
    let after = replay(&hooks, &[0., 1., 2., 3., 4., 5., 6., 7.]);
    assert_eq!(after[1]["demo-a"].len(), 2);
    assert_eq!(after[3]["demo-b"].len(), 1);
    assert_eq!(after[3]["demo-b"][0].mark, Some("running"));
    assert_eq!(after[6]["demo-b"][0].mark, Some("finished"));
    for i in [4, 5, 7] {
        assert_eq!(after[i]["demo-a"].len(), 2);
        assert!(
            after[i]["demo-a"]
                .iter()
                .all(|l| l.mark == Some("launched"))
        );
    }
}

#[test]
fn d46_taskstop_target_gone_before_post() {
    let case = "claude/waits/probe-taskstop";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    assert!(taskstop_gone(&hooks, &steps));
}

fn taskstop_gone(hooks: &[Value], steps: &[Value]) -> bool {
    let line = line_of(hooks, |h| {
        ev(h) == "PostToolUse" && h["tool_name"] == "TaskStop"
    })
    .unwrap();
    let post = &hooks[line - 1];
    let target = &post["tool_input"]["task_id"];
    assert!(
        target.is_string() && post["session_id"].is_string() && post["tool_use_id"].is_string()
    );
    let Some(pre) = line_of(&hooks[..line - 1], |h| {
        ev(h) == "PreToolUse"
            && h["tool_name"] == "TaskStop"
            && h["session_id"] == post["session_id"]
            && h["tool_use_id"] == post["tool_use_id"]
            && h["tool_input"]["task_id"] == *target
    }) else {
        return false;
    };
    let Some(bash) = hooks[..pre - 1].iter().find(|h| {
        ev(h) == "PostToolUse"
            && h["tool_name"] == "Bash"
            && h["session_id"] == post["session_id"]
            && h["tool_response"]["backgroundTaskId"] == *target
    }) else {
        return false;
    };
    let (n, _) = marked(bash["tool_input"]["command"].as_str().unwrap()).unwrap();
    let gone = steps
        .iter()
        .find(|s| s["source"] == "process" && s["op"] == "gone" && s["label"] == format!("mk:{n}"))
        .unwrap();
    // The interval may straddle Pre's end. It establishes absence before Post,
    // without establishing that TaskStop caused the exit.
    let (start, end) = hook_span(steps, pre);
    start < ms(gone, "dt_lo_ms")
        && end < ms(gone, "dt_ms")
        && ms(gone, "dt_ms") < hook_span(steps, line).0
        && marker(steps, &n, "end").is_none()
}

#[test]
fn d46_taskstop_gone_must_be_inside_matching_call() {
    let case = "claude/waits/probe-taskstop";
    let hooks = rows(case, "hooks");
    let mut steps = rows(case, "timeline");
    let pre = line_of(&hooks, |h| {
        ev(h) == "PreToolUse" && h["tool_name"] == "TaskStop"
    })
    .unwrap();
    let post = line_of(&hooks, |h| {
        ev(h) == "PostToolUse" && h["tool_name"] == "TaskStop"
    })
    .unwrap();
    let gone = steps.iter().position(|s| s["op"] == "gone").unwrap();
    for offset in [-1., 0.] {
        steps[gone]["dt_ms"] = json!(hook_span(&steps, pre).1 + offset);
        assert!(!taskstop_gone(&hooks, &steps));
    }
    steps[gone]["dt_ms"] = json!(hook_span(&steps, post).0);
    assert!(!taskstop_gone(&hooks, &steps));
    steps[gone]["dt_ms"] = json!(hook_span(&steps, post).0 - 1.);
    for offset in [0., -1.] {
        steps[gone]["dt_lo_ms"] = json!(hook_span(&steps, pre).0 + offset);
        assert!(!taskstop_gone(&hooks, &steps));
    }
}

#[test]
fn d46_taskstop_rejects_unrelated_pre_or_bash() {
    let case = "claude/waits/probe-taskstop";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let pre = line_of(&hooks, |h| {
        ev(h) == "PreToolUse" && h["tool_name"] == "TaskStop"
    })
    .unwrap();
    let bash = line_of(&hooks, |h| {
        ev(h) == "PostToolUse" && h["tool_name"] == "Bash"
    })
    .unwrap();
    for (line, key, value) in [
        (pre, "session_id", "demo-other"),
        (pre, "tool_use_id", "toolu_test999"),
        (bash, "session_id", "demo-other"),
    ] {
        let mut altered = hooks.clone();
        altered[line - 1][key] = json!(value);
        assert!(!taskstop_gone(&altered, &steps));
    }
}

#[test]
fn d46_prior_alive_touching_or_overlapping_pre_blocks_support() {
    let sample = json!({"source":"process","op":"sample","alive":["mk:7"],"dt_lo_ms":8,"dt_ms":9});
    for (lo, hi) in [(3., 4.), (3., 5.), (4., 5.), (5., 5.5), (6., 6.5)] {
        for prior in [
            json!({"source":"process","op":"alive","label":"mk:7","dt_lo_ms":lo,"dt_ms":hi}),
            json!({"source":"process","op":"sample","alive":["mk:7"],"dt_lo_ms":lo,"dt_ms":hi}),
        ] {
            assert_eq!(
                drbg(&[prior, sample.clone()], (4., 6.), (7., 7.5), "7", 10),
                "indeterminate"
            );
        }
    }
}

#[test]
fn d46_listagents_polls_straddle_subagent_stop() {
    let case = "claude/waits/probe-listagents";
    let hooks = rows(case, "hooks");
    let steps = rows(case, "timeline");
    let stop = hook_span(
        &steps,
        line_of(&hooks, |h| ev(h) == "SubagentStop").unwrap(),
    );
    let mut polls = 0;
    for (i, h) in hooks
        .iter()
        .enumerate()
        .filter(|(_, h)| ev(h) == "PreToolUse" && h["tool_name"] == "ListAgents")
    {
        let post = line_of(&hooks, |p| {
            ev(p) == "PostToolUse"
                && p["tool_name"] == "ListAgents"
                && p["tool_use_id"] == h["tool_use_id"]
        })
        .unwrap();
        let start = hook_span(&steps, i + 1);
        let end = hook_span(&steps, post);
        assert!(start.1 < end.0);
        if polls < 12 {
            assert!(end.1 < stop.0);
        } else {
            assert!(start.0 > stop.1);
        }
        polls += 1;
    }
    assert_eq!(polls, 13);
}
