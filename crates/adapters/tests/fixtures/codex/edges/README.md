# Codex spawn-edge fixtures (S7)

Spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)). `thread_spawn_edges` rows against the spawn hooks, the child's `session_meta`, `SubagentStart`, its first hook and its `threads` row (DR-EDGE), through exit and resume. Tests: `crates/adapters/tests/edges.rs`.

- `e1-v2`: the root exits with a child running, then `codex exec resume --last --all`.

## Timing model

All steps of a scenario share one monotonic clock (`dt_ms`, ms since the first record). A hook step is the interval from the capture's start stamp (before it reads stdin) to its end stamp (`dt_ms`..`dt_end_ms`). Rollout lines and db rows are seen by a 50 ms poll and carry the window between the last poll that did not see them and the first that did (`dt_lo_ms`..`dt_ms`). Two steps are ordered only when their intervals do not overlap; an overlap is `indeterminate` (the S4 timing model). A 50 ms poll can miss a transition shorter than one poll, cannot see a same-value rewrite, and cannot tell which of Codex's write paths produced a db row.

Each scenario directory holds `hooks.jsonl`, `timeline.jsonl`, `rollouts/<thread>.jsonl` (U7 form), `db/threads.jsonl` (the synthetic raw `threads` row shape, not the kept projection: privacy.md CXD-1 defines what a reader keeps) and `db/edges.jsonl`, and a README whose `facts` block records the verdicts the tests in `crates/adapters/tests/` recompute.
