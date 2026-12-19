# Codex result fixtures (S7)

Spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)). Child completion, completion notification, result delivery and wait return (DR-RESULT), the same thread's next turn (DR-LIVE), the late-result hazard (DR-LATE-RESULT) and V1 edge closure. Tests: `crates/adapters/tests/results.rs`.

- `r1-v2`, `r1-v1`: A completes, the root waits, sends A a follow-up (a new turn), then (V1) closes A.
- `r2-cli`: the root ends its turn without waiting; A completes later.
- `r3-v2`: a grandchild completes to its parent.
- `r4-v2`: B, not the root, sends A's follow-up: the notification goes to B, the delivery to the tree parent.
- `r5-cli`: the R5 attempt (a follow-up queued before A's completion record lands).
- `r5-synthetic`: **Synthetic**, built from `r1-v2`, the late notification no run produced.

## Timing model

All steps of a scenario share one monotonic clock (`dt_ms`, ms since the first record). A hook step is the interval from the capture's start stamp (before it reads stdin) to its end stamp (`dt_ms`..`dt_end_ms`). Rollout lines and db rows are seen by a 50 ms poll and carry the window between the last poll that did not see them and the first that did (`dt_lo_ms`..`dt_ms`). Two steps are ordered only when their intervals do not overlap; an overlap is `indeterminate` (the S4 timing model). A 50 ms poll can miss a transition shorter than one poll, cannot see a same-value rewrite, and cannot tell which of Codex's write paths produced a db row.

Each scenario directory holds `hooks.jsonl`, `timeline.jsonl`, `rollouts/<thread>.jsonl` (U7 form), `db/threads.jsonl` (the synthetic raw `threads` row shape, not the kept projection: privacy.md CXD-1 defines what a reader keeps) and `db/edges.jsonl`, and a README whose `facts` block records the verdicts the tests in `crates/adapters/tests/` recompute.
