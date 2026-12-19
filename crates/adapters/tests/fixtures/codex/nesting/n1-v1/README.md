# Codex nesting fixture: n1-v1

**Observed.** Hand-built synthetic stand-in for spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) run `n1-v1-1` on codex-cli 0.178.0 (Homebrew cask), macOS 27.2, host `exec`, multi-agent V1 (`gpt-5.6-luna`, low effort). The record order, key layout, JSON types, closed-set values and timing classes follow what S7 recorded; every id, path, timestamp and free-text value is synthetic.

N1 on V1: root spawns two sub-agents and waits with targets.

- Hook configuration: all 14 events, sync, `matcher = "*"` where the event takes one, each in INST-8 form, shown with a synthetic command: `demo:{ /home/dev/bin/s7capture <Event>; } >/dev/null 2>&1; exit 0`. `[features] hooks = true`, `[agents] max_depth = 4`, `daemon_auto_start = false`, `daemon_updates = false`, `notify` set.
- `hooks.jsonl`: one payload per hook in start order, rebuilt from S7's per-event allowlist projection: kept keys hold fake ids or the recorded closed values; `prompt`, `last_assistant_message`, `tool_response` and every `tool_input` string are `demo:` text; `transcript_path` and `agent_transcript_path` are `demo:` paths that end in the fake thread id they named; `model` is `demo-model`. V1 `tool_input.targets` values are `demo:<fake thread id>` (`targets` is not structural, HYG-2); the ids are in the `wait` facts.
- `rollouts/<thread>.jsonl` (U7): real-shape rollout lines (`timestamp`, `ordinal`, `type`, `payload`). Every non-structural string under `payload` is `demo:`-encoded (`source: "demo:exec"`, `multi_agent_version: "demo:v2"`); ids under `*_id` keys are fake ids as recorded; `agent_path`, `agent_nickname`, `task_name`, `author` and `recipient` are `demo:` labels that keep equality (`demo: agent-path-1`); message, reasoning and tool output content is dropped (a V1 `<subagent_notification>` keeps only its fake agent reference and status). Times are shifted to a synthetic base.
- `db/threads.jsonl`, `db/edges.jsonl`: the final `thread_spawn_edges` rows (privacy.md CXD-3) and, for this run's threads, the synthetic raw `threads` row shape (not the kept projection: privacy.md CXD-1 defines what a reader keeps).
- `timeline.jsonl`: every step in clock order, `seq` and `dt_ms` (ms since the first record, same monotonic clock): `hook` steps (`hook_line`, `dt_ms` start stamp before stdin, `dt_end_ms`, `pid`, `chain_roles` from the hook process up, `owner_pid`, `owner_start`, and the environment projection: `env_names`, the variable names from the S7 capture allowlist, never values; `env_other_count`, how many other names; `env_id_valued`, how many of `CODEX_THREAD_ID`, `CODEX_SESSION_ID` and `CODEX_TOOL_CALL_ID` were set), `rollout` lines (`thread`, `line`, `ordinal`, `dt_lo_ms`..`dt_ms` poll window, types, ids), `db` rows (`table`, `op`, poll window), `process` sightings and `notify` payloads. Polls run every 50 ms: a transition shorter than one poll can be missed, a same-value rewrite is invisible, and an order class is `overlap` when the windows overlap (S4 timing model).
- Leak tokens: `demo-leak-prompt`, `demo-leak-title`, `demo-leak-nickname`, `demo-leak-agent-path`, `demo-leak-task-name` and `demo-profile-noise` are in no record (`docs/privacy.md` NEVER-1, NEVER-2).
- Ids are fake, in the Codex series of `../../README.md`.

```facts
variant: v1
host: exec
tree: 00000000-0000-7000-a000-0000000000c5 00000000-0000-7000-8000-0000000000c9 1 1
tree: 00000000-0000-7000-a000-0000000000c6 00000000-0000-7000-8000-0000000000c9 1 1
signal: SubagentStart.session_id pass
signal: SubagentStart.transcript_path fail
signal: SubagentStop.transcript_path pass
signal: agent_path absent
signal: edges.parent_thread_id pass
signal: env.id_valued absent
signal: hook.session_id pass
signal: notify.thread-id fail
signal: session_meta.forked_from_id absent
signal: session_meta.parent_thread_id pass
signal: session_meta.source.thread_spawn.parent_thread_id pass
signal: threads.source.parent_thread_id pass
signal: turn_attribution.parent_turn_id(owner) pass
join: node 00000000-0000-7000-a000-0000000000c5 own
join: call 00000000-0000-7000-a000-0000000000c5 own
join: lifecycle 00000000-0000-7000-a000-0000000000c5 own
join: node 00000000-0000-7000-a000-0000000000c6 own
join: call 00000000-0000-7000-a000-0000000000c6 own
join: lifecycle 00000000-0000-7000-a000-0000000000c6 own
spawn: exec-00000000-0000-7000-b000-0000000000c3 supports
spawn: exec-00000000-0000-7000-b000-0000000000c4 supports
completion: 00000000-0000-7000-a000-0000000000c5 00000000-0000-7000-9000-0000000000ce task_complete
delivery: 00000000-0000-7000-a000-0000000000c5 00000000-0000-7000-8000-0000000000c9 subagent_notification
result: subagent_notification 00000000-0000-7000-a000-0000000000c5 00000000-0000-7000-8000-0000000000c9 -
completion: 00000000-0000-7000-a000-0000000000c6 00000000-0000-7000-9000-0000000000cf task_complete
delivery: 00000000-0000-7000-a000-0000000000c6 00000000-0000-7000-8000-0000000000c9 subagent_notification
result: subagent_notification 00000000-0000-7000-a000-0000000000c6 00000000-0000-7000-8000-0000000000c9 -
wait_return: exec-00000000-0000-7000-b000-0000000000c7 00000000-0000-7000-a000-0000000000c5 00000000-0000-7000-9000-0000000000ce
wait: exec-00000000-0000-7000-b000-0000000000c7 multi_agent_v1wait_agent completion blocking 00000000-0000-7000-a000-0000000000c5,00000000-0000-7000-a000-0000000000c6
wait_return: exec-00000000-0000-7000-b000-0000000000c8 00000000-0000-7000-a000-0000000000c5 00000000-0000-7000-9000-0000000000ce
wait_return: exec-00000000-0000-7000-b000-0000000000c8 00000000-0000-7000-a000-0000000000c6 00000000-0000-7000-9000-0000000000cf
wait: exec-00000000-0000-7000-b000-0000000000c8 multi_agent_v1wait_agent pending-at-start nonblocking 00000000-0000-7000-a000-0000000000c5,00000000-0000-7000-a000-0000000000c6
edge: 00000000-0000-7000-a000-0000000000c5 visible SubagentStart=before first_child_hook=before session_meta=overlap spawn_post=before spawn_pre=overlap threads_row=before
edge: 00000000-0000-7000-a000-0000000000c5 final open
edge: 00000000-0000-7000-a000-0000000000c6 visible SubagentStart=before first_child_hook=before session_meta=overlap spawn_post=before spawn_pre=overlap threads_row=overlap
edge: 00000000-0000-7000-a000-0000000000c6 final open
owner: exec Exact 1
shell: shell source:-c observed:python>shell>codex
probe: n1 stdout tokens:none hook_runs:none
probe: n1 stderr tokens:none hook_runs:none
```
