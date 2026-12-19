//! HYG-3: Codex host fixtures of spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)):
//! the hook process chain and its owner per host (DR-OWN, states.md PROC-9,
//! privacy.md ENV-2) and the shell that runs hook commands with the p1 to p5
//! probe outcomes (DR-SHELL, privacy.md INST-8).

mod common;

use common::{fact, facts, roots, rows, s7_cases, scenarios, steps_of};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Owner = (u64, u64);

type Claims = BTreeMap<Owner, BTreeMap<String, (f64, f64)>>;

/// Each (pid, start) claims a root from its first hook until its first gone sighting.
fn owners(case: &str, steps: &[Value]) -> Claims {
    let hooks = rows(case, "hooks");
    let mut exits = BTreeMap::new();
    for p in steps_of(steps, "process")
        .into_iter()
        .filter(|p| p["op"] == "gone")
    {
        let owner = (p["pid"].as_u64().unwrap(), p["start"].as_u64().unwrap());
        exits.entry(owner).or_insert(p["dt_ms"].as_f64().unwrap());
    }
    let mut claims = Claims::new();
    for s in steps_of(steps, "hook") {
        let owner = (
            s["owner_pid"].as_u64().unwrap(),
            s["owner_start"].as_u64().unwrap(),
        );
        let h = &hooks[s["hook_line"].as_u64().unwrap() as usize - 1];
        let root = h["session_id"].as_str().unwrap();
        let start = s["dt_ms"].as_f64().unwrap();
        let exit = exits.get(&owner).copied().unwrap_or(f64::INFINITY);
        assert!(start < exit, "{case}: hook after owner exit");
        let span = claims
            .entry(owner)
            .or_default()
            .entry(root.to_owned())
            .or_insert((start, exit));
        span.0 = span.0.min(start);
        // H1 combines two explicitly sequential exec captures without gone
        // sightings. SessionEnd bounds that capture only, never proves exit.
        if case == "codex/hosts/h1-exec"
            && !exits.contains_key(&owner)
            && h["hook_event_name"] == "SessionEnd"
        {
            span.1 = s["dt_end_ms"].as_f64().unwrap();
        }
    }
    claims
}

fn concurrent_claims(claims: &Claims) -> bool {
    let mut by_root: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for owner in claims.values() {
        for (root, &span) in owner {
            by_root.entry(root).or_default().push(span);
        }
    }
    by_root.values_mut().any(|spans| {
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        spans.windows(2).any(|w| w[1].0 < w[0].1)
    })
}

#[test]
fn hyg_3_codex_hook_chains_resolve_owner_per_host() {
    let mut seen = BTreeSet::new();
    for case in scenarios("codex/hosts") {
        let f = facts(&case);
        let steps = rows(&case, "timeline");
        let own = owners(&case, &steps);
        let procs: BTreeSet<Owner> = steps_of(&steps, "process")
            .iter()
            .filter(|p| p["role"] == "codex")
            .map(|p| (p["pid"].as_u64().unwrap(), p["start"].as_u64().unwrap()))
            .collect();
        for o in own.keys() {
            assert!(
                procs.contains(o),
                "{case}: owner {o:?} is a seen codex process"
            );
        }
        let line = fact(&f, "owner")
            .into_iter()
            .find(|l| !l.starts_with("resume"))
            .unwrap();
        let p: Vec<&str> = line.split(' ').collect();
        let (host, certainty, n) = (p[0], p[1], p[2].parse::<usize>().unwrap());
        assert_eq!(own.len(), n, "{case}: distinct owners");
        let concurrent = concurrent_claims(&own);
        let multi_root = own.values().any(|v| v.len() > 1);
        let want = if concurrent || multi_root {
            "Assumed"
        } else {
            "Exact"
        };
        assert_eq!(certainty, want, "{case}");
        if n > 1 && !concurrent {
            // These distinct processes also have distinct start times.
            let starts: BTreeSet<u64> = own.keys().map(|o| o.1).collect();
            assert_eq!(starts.len(), n, "{case}");
        }
        if fact(&f, "owner").contains(&"resume blocked-while-live") {
            assert!(
                own.values()
                    .all(|claims| claims.values().all(|(_, end)| end.is_finite())),
                "{case}: missing owner exit"
            );
            assert!(
                !concurrent,
                "{case}: the blocked resume claims nothing while the first lives"
            );
        }
        assert!(!roots(&case).is_empty(), "{case}");
        seen.insert(format!("{host} {certainty}"));
    }
    for want in ["exec Exact", "cli Assumed", "vscode Assumed"] {
        assert!(seen.contains(want), "{want}: {seen:?}");
    }
}

#[test]
fn inst_8_codex_hook_chain_runs_through_a_shell() {
    for case in s7_cases() {
        let f = facts(&case);
        for s in steps_of(&rows(&case, "timeline"), "hook") {
            let chain: Vec<&str> = s["chain_roles"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap())
                .collect();
            assert_eq!(
                &chain[..3],
                ["python", "shell", "codex"],
                "{case}: hook ← shell ← codex"
            );
        }
        for sh in fact(&f, "shell") {
            assert_eq!(sh, "shell source:-c observed:python>shell>codex", "{case}");
        }
    }
    let probes: BTreeMap<String, Vec<String>> = scenarios("codex/hosts")
        .into_iter()
        .filter(|c| c.rsplit('/').next().unwrap().starts_with('p'))
        .map(|c| {
            let f = facts(&c);
            let v = fact(&f, "probe").into_iter().map(str::to_owned).collect();
            (c.rsplit('/').next().unwrap().to_owned(), v)
        })
        .collect();
    assert_eq!(probes.len(), 5, "{probes:?}");
    // No probe's text reached a surface Codex shows (exec stdout, stderr, the
    // TUI screen): Codex reports hook outcomes, not hook output.
    for (p, lines) in &probes {
        for l in lines {
            assert!(l.contains("tokens:none"), "{p}: {l}");
        }
    }
    let tui_failed = |p: &str| -> Vec<String> {
        probes[p]
            .iter()
            .filter(|l| l.contains(" tui "))
            .map(|l| {
                l.split("failed=")
                    .nth(1)
                    .unwrap()
                    .split(',')
                    .next()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    };
    // p1, the INST-8 form: no hook fails.
    assert_eq!(tui_failed("p1-exec"), ["0"]);
    // p2, output without the redirection: Codex reads it, and one hook fails
    // (p5's exec split shows that plain stdout fails `Stop` only).
    assert_eq!(tui_failed("p2-exec"), ["1"]);
    // p3, `exit 3`: every hook (SessionStart, UserPromptSubmit, Stop) fails.
    assert_eq!(tui_failed("p3-exec"), ["3"]);
    // p4, the INST-8 form with every startup file printing: one failure, so
    // shell startup output escapes the redirection (PD43).
    assert_eq!(tui_failed("p4-exec"), ["1"]);
    // p5 splits p4: only `.zshenv` printing fails `Stop`; only `.zprofile`
    // printing changes nothing, so the shell is not a login shell (`-c`).
    assert_eq!(tui_failed("p5-exec"), ["1", "0"]);
    let exec: Vec<&String> = probes["p5-exec"]
        .iter()
        .filter(|l| l.contains(" stderr "))
        .collect();
    assert!(exec[0].contains("Stop|failed|=1"), "{exec:?}");
    assert!(exec[1].contains("Stop|completed|=1"), "{exec:?}");
}

#[test]
fn env_2_codex_hook_environment_carries_no_id() {
    // Every hook step records its allowlisted variable names, a count of
    // other names, and how many id-valued names it saw: none, on every host.
    let mut n = 0;
    for case in s7_cases() {
        for s in steps_of(&rows(&case, "timeline"), "hook") {
            assert_eq!(common::env_id_valued(s), 0, "{case}: seq {}", s["seq"]);
            assert_eq!(s["env_other_count"], 0, "{case}: seq {}", s["seq"]);
            n += 1;
        }
    }
    assert!(n > 0);
}

#[test]
fn env_2_proc_9_rejects_a_resume_between_last_hook_and_exit() {
    let case = "codex/hosts/h4-cli";
    let mut steps = rows(case, "timeline");
    let gone = steps.iter().position(|s| s["op"] == "gone").unwrap();
    let exit = steps[gone]["dt_ms"].as_f64().unwrap();
    let claim = gone
        + steps[gone..]
            .iter()
            .position(|s| s["source"] == "hook")
            .unwrap();
    steps[claim]["dt_ms"] = (exit - 1.0).into();
    assert!(concurrent_claims(&owners(case, &steps)));
    // H4 records the first owner's disappearance twice. Only the first counts.
    steps[claim]["dt_ms"] = (exit + 1.0).into();
    assert!(!concurrent_claims(&owners(case, &steps)));
}
