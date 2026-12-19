# Codex ordering fixture: subagents-parallel

**Observed.** Hand-built synthetic stand-in for spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)) scenario X5 on codex-cli 0.177.4, macOS 27.2.1. The step order, key layout, JSON types, closed-set values and timing classes follow what S5 recorded; every value is synthetic.

Hook configuration (S5 instrument, shown with a synthetic command):

```toml
[features]
hooks = true

[[hooks.SessionStart]]
[[hooks.SessionStart.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log SessionStart sync 0 none; } >/dev/null 2>&1; exit 0"

[[hooks.UserPromptSubmit]]
[[hooks.UserPromptSubmit.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log UserPromptSubmit sync 0 none; } >/dev/null 2>&1; exit 0"

[[hooks.Stop]]
[[hooks.Stop.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log Stop sync 0 none; } >/dev/null 2>&1; exit 0"

[[hooks.PreToolUse]]
matcher = "*"
[[hooks.PreToolUse.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log PreToolUse sync 1000 after_read; } >/dev/null 2>&1; exit 0"

[[hooks.PostToolUse]]
matcher = "*"
[[hooks.PostToolUse.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log PostToolUse sync 0 none; } >/dev/null 2>&1; exit 0"

[[hooks.SessionEnd]]
[[hooks.SessionEnd.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log SessionEnd sync 0 none; } >/dev/null 2>&1; exit 0"
```

- `multi_agent = true`; the root spawns two sub-agents (two delegation calls), then waits for them (one wait call); each sub-agent runs two shell calls. Observed on 0.177.4 (3 runs, 24 pairs, 0 inversions): the delegation call's `PostToolUse` fires when the sub-agent is spawned, not when it finishes; the wait call's hooks bracket the sub-agents' work; sub-agent tool hooks carry the root's `session_id`, their own `turn_id`, and `agent_id` and `agent_type` (the root's carry neither); no `SessionStart`, `UserPromptSubmit` or `Stop` hook fired for a sub-agent. Hooks of the two sub-agents and the root's wait overlap in time.
- The delegation and wait tools' `tool_name` values were outside the S5 capture's closed set and were not recorded: they are written `demo:spawn-tool` and `demo:wait-tool` (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), named them on 0.178.0: `collaborationspawn_agent` and `collaborationwait_agent` for multi-agent V2, `spawn_agent` and `multi_agent_v1wait_agent` for V1; the S5 data stays as recorded). Their `tool_input` key sets are as recorded (`message`, `task_name`; `timeout_ms`). The sub-agent `agent_id` values are fake ids in the Codex series (`00000000-0000-7000-a000-0000000000c1`, `...c2`); `agent_type` was outside the closed set and is written `demo: x`. A sub-agent's hook belongs to the sub-agent's own node, by `agent_id` (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), states.md D49), not to the root its `session_id` names.
- `timeline.jsonl`: one line per observed hook step, in clock order: `seq`, `dt_ms` (since launch), `source` (`hook`), `op` (`start`: the hook process started and stamped its capture time, before reading stdin; `read`: stdin read; `append`: the log line was written; `end`: the process exited), `hook_line` (1-based line of `hooks.jsonl`, `null` for a record that never arrived), `mode` (`sync` or `async`), `slept_ms` (the instrument's deliberate sleep before that step) and `pid` (synthetic). A record's capture `ts` is its `start` step (`docs/states.md` D45); `hooks.jsonl` is in `append` order.
- Reconstruction rule (`demo:` encoding): `prompt`, `last_assistant_message`, `transcript_path`, `tool_input` strings and the string `tool_response` are `demo:` text; closed-set values (`hook_event_name`, `tool_name` `Bash`, `permission_mode`, `source`, SessionEnd `reason`) are written as recorded. `model` is `demo-model`.
- Leak token: the plain string `demo-leak-prompt` is not in any record; tests use it as a stand-in prompt and assert it never appears (`docs/privacy.md` NEVER-1, CAP-1).
- Ids are fake, in the Codex series stated in `../../README.md` (sessions from `00000000-0000-7000-8000-0000000000c1`, turns from `00000000-0000-7000-9000-0000000000c1`, tool ids from `call_demo0001`); pids are synthetic. Paths sit under `/home/dev/`.
- Mapping assumption, to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52): `UserPromptSubmit` opens `TurnStarted{turn_id}`, `PreToolUse` and `PostToolUse` map to `ToolStarted` and `ToolEnded` by `tool_use_id`, `Stop` maps to `TurnEnded{turn_id}`.
- ORD-1 result: canonical replay, reversed delivery and live appends of these records give the same model (ORD-5, ORD-7).
- Source: S5 X5
