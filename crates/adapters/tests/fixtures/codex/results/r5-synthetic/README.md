# Codex results fixture: r5-synthetic

**Synthetic.** Built from `r1-v2` (spike S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14)) by moving the child's first completion notification (`subagent-completed-<first turn>`) in the root rollout into the child's second turn. The rollout timestamp and both item times move forward by two seconds. The new timestamp falls inside the observation window, so ORD-1 and poll order both place the notification after the second `task_started` and before its `task_complete`. No S7 run produced that order: R5 (exec) merged the queued follow-up into the same turn and the CLI attempt had no later notification.

R5 (Synthetic): a late completion notification of the child's earlier turn, recorded after its next turn started (DR-LATE-RESULT).

- Hook configuration: all 14 events, sync, `matcher = "*"` where the event takes one, each in INST-8 form, shown with a synthetic command: `demo:{ /home/dev/bin/s7capture <Event>; } >/dev/null 2>&1; exit 0`. `[features] hooks = true`, `[agents] max_depth = 4`, `daemon_auto_start = false`, `daemon_updates = false`, `notify` set.
- `hooks.jsonl`: one payload per hook in start order, rebuilt from S7's per-event allowlist projection: kept keys hold fake ids or the recorded closed values; `prompt`, `last_assistant_message`, `tool_response` and every `tool_input` string are `demo:` text; `transcript_path` and `agent_transcript_path` are `demo:` paths that end in the fake thread id they named; `model` is `demo-model`. V1 `tool_input.targets` values are `demo:<fake thread id>` (`targets` is not structural, HYG-2); the ids are in the `wait` facts.
- `rollouts/<thread>.jsonl` (U7): real-shape rollout lines (`timestamp`, `ordinal`, `type`, `payload`). Every non-structural string under `payload` is `demo:`-encoded (`source: "demo:exec"`, `multi_agent_version: "demo:v2"`); ids under `*_id` keys are fake ids as recorded; `agent_path`, `agent_nickname`, `task_name`, `author` and `recipient` are `demo:` labels that keep equality (`demo: agent-path-1`); message, reasoning and tool output content is dropped (a V1 `<subagent_notification>` keeps only its fake agent reference and status). Times are shifted to a synthetic base.
- `db/threads.jsonl`, `db/edges.jsonl`: the final `thread_spawn_edges` rows (privacy.md CXD-3) and, for this run's threads, the synthetic raw `threads` row shape (not the kept projection: privacy.md CXD-1 defines what a reader keeps).
- `timeline.jsonl`: every step in clock order, `seq` and `dt_ms` (ms since the first record, same monotonic clock): `hook` steps (`hook_line`, `dt_ms` start stamp before stdin, `dt_end_ms`, `pid`, `chain_roles` from the hook process up, `owner_pid`, `owner_start`, and the environment projection: `env_names`, the variable names from the S7 capture allowlist, never values; `env_other_count`, how many other names; `env_id_valued`, how many of `CODEX_THREAD_ID`, `CODEX_SESSION_ID` and `CODEX_TOOL_CALL_ID` were set), `rollout` lines (`thread`, `line`, `ordinal`, `dt_lo_ms`..`dt_ms` poll window, types, ids), `db` rows (`table`, `op`, poll window), `process` sightings and `notify` payloads. Polls run every 50 ms: a transition shorter than one poll can be missed, a same-value rewrite is invisible, and an order class is `overlap` when the windows overlap (S4 timing model).
- Leak tokens: `demo-leak-prompt`, `demo-leak-title`, `demo-leak-nickname`, `demo-leak-agent-path`, `demo-leak-task-name` and `demo-profile-noise` are in no record (`docs/privacy.md` NEVER-1, NEVER-2).
- Ids are fake, in the Codex series of `../../README.md`.

```facts
late: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-9000-0000000000df 00000000-0000-7000-9000-0000000000e0
variant: v2
host: exec
tree: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce 1 1
signal: SubagentStart.session_id pass
signal: SubagentStart.transcript_path fail
signal: SubagentStop.transcript_path pass
signal: agent_path fail
signal: edges.parent_thread_id pass
signal: env.id_valued absent
signal: hook.session_id pass
signal: notify.thread-id fail
signal: session_meta.forked_from_id absent
signal: session_meta.parent_thread_id pass
signal: session_meta.source.thread_spawn.parent_thread_id pass
signal: threads.source.parent_thread_id pass
signal: turn_attribution.parent_turn_id(owner) pass
join: node 00000000-0000-7000-a000-0000000000d1 own
join: call 00000000-0000-7000-a000-0000000000d1 own
join: lifecycle 00000000-0000-7000-a000-0000000000d1 own
spawn: call_demo0059 supports
completion: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-9000-0000000000df task_complete
notify: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce persisted
result: SubAgentActivity.completed 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce 00000000-0000-7000-9000-0000000000df
delivery: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce agent_message
result: agent_message 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce -
completion: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-9000-0000000000e0 task_complete
notify: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce persisted
result: SubAgentActivity.completed 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce 00000000-0000-7000-9000-0000000000e0
delivery: 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce agent_message
result: agent_message 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-8000-0000000000ce -
live: 00000000-0000-7000-a000-0000000000d1 new-turn 2
wait: call_demo0060 collaborationwait_agent indeterminate indeterminate none
wait_return: call_demo0062 00000000-0000-7000-a000-0000000000d1 00000000-0000-7000-9000-0000000000e0
wait: call_demo0062 collaborationwait_agent completion blocking none
edge: 00000000-0000-7000-a000-0000000000d1 visible SubagentStart=before first_child_hook=before session_meta=overlap spawn_post=before spawn_pre=overlap threads_row=overlap
edge: 00000000-0000-7000-a000-0000000000d1 final open
owner: exec Exact 1
shell: shell source:-c observed:python>shell>codex
probe: r1 stdout tokens:none hook_runs:none
probe: r1 stderr tokens:none hook_runs:none
```
