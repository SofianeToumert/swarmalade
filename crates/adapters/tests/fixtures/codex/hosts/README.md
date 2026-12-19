# Codex host fixtures (S7)

Spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)). The hook process chain and its owner per host (DR-OWN) and the shell that runs hook commands, with the p1 to p5 probes (DR-SHELL). Process roles are labels (`python`, `shell`, `codex`, `tmux`); pids are fake, start times shifted. Tests: `crates/adapters/tests/hosts.rs`.

- `h1-exec`: one exec root, then `codex exec resume --last` in a new process.
- `h2-cli`: two roots in one CLI process (`/new`).
- `h3-vscode`: the app-server (VS Code emulation), two threads at once, one with a sub-agent.
- `h4-cli`: `codex resume` of a live root in a second CLI process.
- `p1-exec` to `p4-exec`: hook command probes (INST-8 form, no redirection, `exit 3`, noisy shell startup files).
- `p5-exec`: the p4 split, only `.zshenv` printing, then only `.zprofile` printing (exec, then CLI).

## Timing model

All steps of a scenario share one monotonic clock (`dt_ms`, ms since the first record). A hook step is the interval from the capture's start stamp (before it reads stdin) to its end stamp (`dt_ms`..`dt_end_ms`). Rollout lines and db rows are seen by a 50 ms poll and carry the window between the last poll that did not see them and the first that did (`dt_lo_ms`..`dt_ms`). Two steps are ordered only when their intervals do not overlap; an overlap is `indeterminate` (the S4 timing model). A 50 ms poll can miss a transition shorter than one poll, cannot see a same-value rewrite, and cannot tell which of Codex's write paths produced a db row.

Each scenario directory holds `hooks.jsonl`, `timeline.jsonl`, `rollouts/<thread>.jsonl` (U7 form), `db/threads.jsonl` (the synthetic raw `threads` row shape, not the kept projection: privacy.md CXD-1 defines what a reader keeps) and `db/edges.jsonl`, and a README whose `facts` block records the verdicts the tests in `crates/adapters/tests/` recompute.
