# Codex ordering fixture: sync-sequential

**Observed.** Hand-built synthetic stand-in for spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)) scenario X1 on codex-cli 0.177.4 (3 runs) and codex-cli 0.178.0 (1 run, after an unplanned upgrade), macOS 27.2.1. The step order, key layout, JSON types, closed-set values and timing classes follow what S5 recorded; every value is synthetic.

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
command = "demo:{ /home/dev/bin/s5log PreToolUse sync 0 none; } >/dev/null 2>&1; exit 0"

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

- `codex exec` run: `SessionStart`, `UserPromptSubmit` (with `turn_id`), three sequential shell calls (`PreToolUse` and `PostToolUse` with `turn_id` and `tool_use_id`), `Stop`, `SessionEnd`. S5 ran 20 calls per run, 3 runs on 0.177.4 and one on 0.178.0: 80 pairs, no overlap, 0 capture-ts inversions. `--json` reports the command item only after the `PreToolUse` hooks and completes it before the `PostToolUse` hooks.
- `timeline.jsonl`: one line per observed hook step, in clock order: `seq`, `dt_ms` (since launch), `source` (`hook`), `op` (`start`: the hook process started and stamped its capture time, before reading stdin; `read`: stdin read; `append`: the log line was written; `end`: the process exited), `hook_line` (1-based line of `hooks.jsonl`, `null` for a record that never arrived), `mode` (`sync` or `async`), `slept_ms` (the instrument's deliberate sleep before that step) and `pid` (synthetic). A record's capture `ts` is its `start` step (`docs/states.md` D45); `hooks.jsonl` is in `append` order.
- Reconstruction rule (`demo:` encoding): `prompt`, `last_assistant_message`, `transcript_path`, `tool_input` strings and the string `tool_response` are `demo:` text; closed-set values (`hook_event_name`, `tool_name` `Bash`, `permission_mode`, `source`, SessionEnd `reason`) are written as recorded. `model` is `demo-model`.
- Leak token: the plain string `demo-leak-prompt` is not in any record; tests use it as a stand-in prompt and assert it never appears (`docs/privacy.md` NEVER-1, CAP-1).
- Ids are fake, in the Codex series stated in `../../README.md` (sessions from `00000000-0000-7000-8000-0000000000c1`, turns from `00000000-0000-7000-9000-0000000000c1`, tool ids from `call_demo0001`); pids are synthetic. Paths sit under `/home/dev/`.
- Mapping assumption, to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52): `UserPromptSubmit` opens `TurnStarted{turn_id}`, `PreToolUse` and `PostToolUse` map to `ToolStarted` and `ToolEnded` by `tool_use_id`, `Stop` maps to `TurnEnded{turn_id}`.
- ORD-1 result: canonical order equals append order; each call is active between its hooks; the turn `turn_id` is current from `UserPromptSubmit` to `Stop`; the node is `Idle` after `Stop`. `SessionEnd` is not in the assumed mapping, so it changes no state ([#52](https://github.com/SofianeToumert/swarmalade/issues/52)).
- Source: S5 X1
