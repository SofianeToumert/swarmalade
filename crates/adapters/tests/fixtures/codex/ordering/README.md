# Codex ordering fixtures

Hand-built synthetic stand-ins for spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)) on codex-cli 0.177.4 (`codex exec --json`, hooks enabled, inline `[hooks]` in a scratch `CODEX_HOME`), macOS 27.2.1. Codex was upgraded to 0.178.0 during the spike, by an unplanned update; the runs on 0.178.0 were one sync sequence (`sync-sequential`), the sync permission runs and the second benchmark batch (`docs/states.md` D45). Each scenario directory has `hooks.jsonl` (payloads in append order), `timeline.jsonl` (hook steps in clock order) and a README with the scenario, the hook configuration, the `demo:` reconstruction rule, the leak token, the [#52](https://github.com/SofianeToumert/swarmalade/issues/52) mapping assumption, an `ORD-1 result` line and an **Observed** or **Synthetic** label. Ids follow `../README.md`.

| Scenario | S5 run | Label | What it shows |
|---|---|---|---|
| `sync-sequential` | X1 | Observed | sync hooks never overlap; `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `SessionEnd` |
| `sync-blocking` | X2 | Observed | the command waits for a sync `PreToolUse` |
| `async-append-inversion` | X3 | Observed | `PostToolUse` appended before `PreToolUse`, stamps in causal order (ORD-7) |
| `async-timestamp-inversion` | X3t | Synthetic | `PostToolUse` stamped before `PreToolUse`: a LATE-1 tombstone |
| `parallel-calls` | X4 | Observed | sync `PreToolUse` hooks of parallel calls run concurrently |
| `subagents-parallel` | X5 | Observed | two sub-agents (`multi_agent`) with overlapping hooks |
| `teardown-async` | X7a, X7b | Observed | async hooks aborted at shutdown; queued ones never start (X3q) |

S5 recorded 0 capture-ts inversions in 200 sync and 122 async Pre/Post pairs on Codex (LATE-1). The `PermissionRequest` payload carries no `tool_use_id`. With an async `PreToolUse`, the request was stamped 0.006 ms before the `PreToolUse` once (X4p, 0.177.4); with a sync `PreToolUse` the request hook started 39 to 40 ms after it ended (3 of 3, 0.178.0). That async hazard is recorded in D45, and no `permission-async-pre` fixture is committed: correlation rules stay as they are (WU-2, WU-4, WU-9, WU-11).
