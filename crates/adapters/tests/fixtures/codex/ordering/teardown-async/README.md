# Codex ordering fixture: teardown-async

**Observed.** Hand-built synthetic stand-in for spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)) scenario X7a, X7b on codex-cli 0.177.4, macOS 27.2.1. The step order, key layout, JSON types, closed-set values and timing classes follow what S5 recorded; every value is synthetic.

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
command = "demo:{ /home/dev/bin/s5log PostToolUse async 2000 after_read; } >/dev/null 2>&1; exit 0"
async = true

[[hooks.SessionEnd]]
[[hooks.SessionEnd.hooks]]
type = "command"
command = "demo:{ /home/dev/bin/s5log SessionEnd sync 0 none; } >/dev/null 2>&1; exit 0"
```

- `codex exec` ends right after the last call. The final `PostToolUse` is `async = true` and sleeps 2000 ms: its process started but never appended (`hook_line: null`); Codex aborts running background hooks at shutdown. S5 X7b: cancelled in 1 of 3 runs, delivered in 2 of 3 (the turn's last model reply outlasted the sleep).
- Not in this file: an `async = true` `Stop` hook (X7a, 3 of 3) entered Codex's hook span but its process never wrote a start marker, so no `Stop` record arrives; `SessionEnd`, which Codex always runs synchronously, arrived. Queued background hooks beyond the eight concurrent slots (X3q: 12 parallel calls, every async hook sleeping 3 s) never started: 8 `PreToolUse` hooks started and were cancelled, the other 4 `PreToolUse` and all 12 `PostToolUse` hooks left no trace span and no record.
- Sync `SessionEnd` controls: 500 ms delivered (X7c); 3000 ms killed at the default 1 s timeout (X7d).
- `timeline.jsonl`: one line per observed hook step, in clock order: `seq`, `dt_ms` (since launch), `source` (`hook`), `op` (`start`: the hook process started and stamped its capture time, before reading stdin; `read`: stdin read; `append`: the log line was written; `end`: the process exited), `hook_line` (1-based line of `hooks.jsonl`, `null` for a record that never arrived), `mode` (`sync` or `async`), `slept_ms` (the instrument's deliberate sleep before that step) and `pid` (synthetic). A record's capture `ts` is its `start` step (`docs/states.md` D45); `hooks.jsonl` is in `append` order.
- Reconstruction rule (`demo:` encoding): `prompt`, `last_assistant_message`, `transcript_path`, `tool_input` strings and the string `tool_response` are `demo:` text; closed-set values (`hook_event_name`, `tool_name` `Bash`, `permission_mode`, `source`, SessionEnd `reason`) are written as recorded. `model` is `demo-model`.
- Leak token: the plain string `demo-leak-prompt` is not in any record; tests use it as a stand-in prompt and assert it never appears (`docs/privacy.md` NEVER-1, CAP-1).
- Ids are fake, in the Codex series stated in `../../README.md` (sessions from `00000000-0000-7000-8000-0000000000c1`, turns from `00000000-0000-7000-9000-0000000000c1`, tool ids from `call_demo0001`); pids are synthetic. Paths sit under `/home/dev/`.
- Mapping assumption, to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52): `UserPromptSubmit` opens `TurnStarted{turn_id}`, `PreToolUse` and `PostToolUse` map to `ToolStarted` and `ToolEnded` by `tool_use_id`, `Stop` maps to `TurnEnded{turn_id}`.
- ORD-1 result: the call opened by `PreToolUse` gets no ToolEnded; `Stop` (TurnEnded) ends the turn and DER-3 ends the call.
- Source: S5 X7b (X7a, X3q, X7c, X7d in the README)
