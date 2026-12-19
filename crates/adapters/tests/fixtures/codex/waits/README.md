# Codex wait fixtures (S7)

Spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)). Each wait call against its wake condition (DR-CXWAIT): V2 `wait_agent` (hooks name it `collaborationwait_agent`, no target) and V1 `multi_agent_v1wait_agent` (`targets`, `demo:`-encoded in `tool_input`; the ids are in the `wait` facts). Tests: `crates/adapters/tests/waits.rs`.

- `w1-v2`: wakes on a child completion.
- `w2-cli`: user input typed during the wait (interactive CLI).
- `w3-v2`: returns at its timeout.
- `w-v1`: two targets (one completed receiver, indeterminate timing), then one target with a timeout. The first-target timing check uses `nesting/n1-v1`.

## Wait evidence across S7

Each `wait_return` lists the wait call, child and completed child turn. A V1
`CollabAgentToolCall` identifies completed receivers. Each maps to the latest
own completion possible by the post-hook, including results reported again
by a pending wait. In `w-v1`, the call ending in `eb` reports `d9`. The
timeout ending in `ed` has no receivers.

For targetless V2 the association is inferred from a unique
`SubAgentActivity.completed` in the waiter's own rollout between the call
and its completed item, or immediately before a pending call. There is no
association for `results/r4-v2` call `call_demo0078` (the sibling receives
the notification) or `results/r5-synthetic` call `call_demo0060` (the
notification was moved later).

A blocking `completion` requires the whole associated child poll strictly
after the pre-hook ends and before the post-hook starts. A poll touching
either hook leaves the timing `indeterminate`, even with an independently
identified receiver. A short pending wait requires at least one associated
completion strictly before the pre-hook starts.

## Timing model

All steps of a scenario share one monotonic clock (`dt_ms`, ms since the first record). A hook step is the interval from the capture's start stamp (before it reads stdin) to its end stamp (`dt_ms`..`dt_end_ms`). Rollout lines and db rows are seen by a 50 ms poll and carry the window between the last poll that did not see them and the first that did (`dt_lo_ms`..`dt_ms`). Two steps are ordered only when their intervals do not overlap; an overlap is `indeterminate` (the S4 timing model). A 50 ms poll can miss a transition shorter than one poll, cannot see a same-value rewrite, and cannot tell which of Codex's write paths produced a db row.

Each scenario directory holds `hooks.jsonl`, `timeline.jsonl`, `rollouts/<thread>.jsonl` (U7 form), `db/threads.jsonl` (the synthetic raw `threads` row shape, not the kept projection: privacy.md CXD-1 defines what a reader keeps) and `db/edges.jsonl`, and a README whose `facts` block records the verdicts the tests in `crates/adapters/tests/` recompute.
