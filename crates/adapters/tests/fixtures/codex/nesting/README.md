# Codex nesting fixtures (S7)

Spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)). Sub-agent trees on codex-cli 0.178.0: the parent signal (DR-PARENT), the hook join by event family (DR-JOIN) and the spawn call's return against the child's first turn end (DR-SPAWN). Tests: `crates/adapters/tests/nesting.rs`.

- `n1-v2`, `n1-v1`: root spawns two sub-agents (tree level 1) and waits.
- `n2-v2`, `n2-v1`: each child spawns a grandchild (tree level 2).
- `n3-cli`: the N2 shape in the interactive CLI (V2).

## Timing model

All steps of a scenario share one monotonic clock (`dt_ms`, ms since the first record). A hook step is the interval from the capture's start stamp (before it reads stdin) to its end stamp (`dt_ms`..`dt_end_ms`). Rollout lines and db rows are seen by a 50 ms poll and carry the window between the last poll that did not see them and the first that did (`dt_lo_ms`..`dt_ms`). Two steps are ordered only when their intervals do not overlap; an overlap is `indeterminate` (the S4 timing model). A 50 ms poll can miss a transition shorter than one poll, cannot see a same-value rewrite, and cannot tell which of Codex's write paths produced a db row.

Each scenario directory holds `hooks.jsonl`, `timeline.jsonl`, `rollouts/<thread>.jsonl` (U7 form), `db/threads.jsonl` (the synthetic raw `threads` row shape, not the kept projection: privacy.md CXD-1 defines what a reader keeps) and `db/edges.jsonl`, and a README whose `facts` block records the verdicts the tests in `crates/adapters/tests/` recompute.
