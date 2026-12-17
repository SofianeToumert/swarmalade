# Codex ordering fixture: async-timestamp-inversion

**Synthetic.** Synthetic: not observed in spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)) scenario X3t on codex-cli 0.177.4, macOS 27.2.1. S5 saw no such record order; the case is built so the fold's LATE-1 path has a fixture.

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
command = "demo:{ /home/dev/bin/s5log PreToolUse async 2000 before_read; } >/dev/null 2>&1; exit 0"
async = true

[[hooks.PostToolUse]]
matcher = "*"
[[hooks.PostToolUse.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log PostToolUse async 0 none; } >/dev/null 2>&1; exit 0"
async = true
```

- Built case: the call's `PostToolUse` hook process stamps 30 ms before its `PreToolUse` hook process. The `PreToolUse` then sleeps 2000 ms before reading stdin, as configured, and appends about 2 s after the `PostToolUse`; its capture stamp stays at its `start` step, so the inversion holds. S5 X3t saw 0 such inversions in 58 Codex pairs. The nearest observed case is the async `PreToolUse` against the sync `PermissionRequest` in X4p (0.177.4): the request stamped 0.006 ms before the `PreToolUse` (`docs/states.md` D45, async hazard).
- `timeline.jsonl`: one line per observed hook step, in clock order: `seq`, `dt_ms` (since launch), `source` (`hook`), `op` (`start`: the hook process started and stamped its capture time, before reading stdin; `read`: stdin read; `append`: the log line was written; `end`: the process exited), `hook_line` (1-based line of `hooks.jsonl`, `null` for a record that never arrived), `mode` (`sync` or `async`), `slept_ms` (the instrument's deliberate sleep before that step) and `pid` (synthetic). A record's capture `ts` is its `start` step (`docs/states.md` D45); `hooks.jsonl` is in `append` order.
- Reconstruction rule (`demo:` encoding): `prompt`, `last_assistant_message`, `transcript_path`, `tool_input` strings and the string `tool_response` are `demo:` text; closed-set values (`hook_event_name`, `tool_name` `Bash`, `permission_mode`, `source`, SessionEnd `reason`) are written as recorded. `model` is `demo-model`.
- Leak token: the plain string `demo-leak-prompt` is not in any record; tests use it as a stand-in prompt and assert it never appears (`docs/privacy.md` NEVER-1, CAP-1).
- Ids are fake, in the Codex series stated in `../../README.md` (sessions from `00000000-0000-7000-8000-0000000000c1`, turns from `00000000-0000-7000-9000-0000000000c1`, tool ids from `call_demo0001`); pids are synthetic. Paths sit under `/home/dev/`.
- Mapping assumption, to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52): `UserPromptSubmit` opens `TurnStarted{turn_id}`, `PreToolUse` and `PostToolUse` map to `ToolStarted` and `ToolEnded` by `tool_use_id`, `Stop` maps to `TurnEnded{turn_id}`.
- ORD-1 result: the `PostToolUse` (ToolEnded) sorts first and leaves a tombstone at its `ts` (LATE-1); the later `PreToolUse` is ignored; the turn keeps the node `Working` until `Stop`.
- Source: synthetic, modelled on S5 X3t and X4p
