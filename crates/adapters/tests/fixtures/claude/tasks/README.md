# Claude task fixtures (spike S6)

Synthetic stand-ins for spike S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) runs on Claude
Code 2.1.348, macOS 27.2.1. Each scenario directory has its own README (provenance, hook config, `demo:` rule, leak
tokens, and a `facts` block the tests in `crates/adapters/tests/tasks.rs` read).

- `create-complete` (T1): the task lifecycle per step, in three layers (hook attempt, tool outcome, storage).
- `two-sessions` (T2): two sessions both use task `1`; resume continues the list.
- `shared-list` (T2s): a list shared through `CLAUDE_CODE_TASK_LIST_ID`.
- `subagent-task` (T3): subagent task events carry `agent_id` and use the root's list.
- `teammate-task` (T4): a teammate's flagged task events (see its README).

Rules: states.md JOIN-3, JOIN-4, D38, D47 and the events table; privacy.md CLH-4, CLH-8 and CLX-1.
