# Claude ordering fixtures

Hand-built synthetic stand-ins for spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)) on Claude Code 2.1.348 (auto-update disabled), macOS 27.2.1: the order in which hook records are stamped and appended, with sync and async hooks. They hold no captured value. Each scenario directory has `hooks.jsonl` (payloads in append order), `timeline.jsonl` (the hook steps `start`, `read`, `append` and `end` in clock order) and a README with the scenario, the hook configuration, the `demo:` reconstruction rule, the leak token, an `ORD-1 result` line and an **Observed** or **Synthetic** label.

| Scenario | S5 run | Label | What it shows |
|---|---|---|---|
| `sync-sequential` | C1 | Observed | sync hooks never overlap; `PreToolUse`, then `PostToolUse`, then `Stop` |
| `sync-blocking` | C2 | Observed | the call waits for a sync `PreToolUse` |
| `async-append-inversion` | C3 | Observed | `PostToolUse` appended before `PreToolUse`, stamps in causal order (ORD-7) |
| `async-timestamp-inversion` | C3t | Synthetic | `PostToolUse` stamped before `PreToolUse`: a LATE-1 tombstone |
| `parallel-calls` | C4 | Observed | sync `PreToolUse` hooks of parallel calls run concurrently |
| `subagents-parallel` | C5 | Observed | two foreground subagents with overlapping hooks |
| `teardown-async` | C7a, C7b | Observed | async hooks cancelled at `-p` teardown |

A record's capture `ts` is the hook process's start (`docs/states.md` D45): the `start` step. S5 recorded 0 capture-ts inversions (an end stamped before its own call's start) in 177 sync and 144 async Pre/Post pairs on Claude (LATE-1). Numbers are reproducible from the S5 records with the spike's `analyze5.py` (`pairs`, `scen`, `bench`). No `permission-async-pre` fixture is committed: Claude showed no inversion between an async `PreToolUse` and its `PermissionRequest`, and the hazard is recorded in D45.

Ids are fake and continue the S1 to S4 sequences; free text uses `demo:` values and paths sit under `/home/dev/`.
