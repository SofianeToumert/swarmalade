# Claude background Bash fixtures (spike S6)

Synthetic stand-ins for spike S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) runs on Claude
Code 2.1.348, macOS 27.2.1. Each scenario directory has its own README (provenance, hook config, `demo:` rule, leak
tokens, the `bgid:` outcome and a `facts` block the tests in `crates/adapters/tests/background.rs` read: the DR-BG
verdict per call, and the D48 snapshot class, counts, shell ids and marks per root `Stop`).

- `bgid: kept` everywhere: DR-BGID's checks all passed (privacy.md CLH-16, PD39).
- Lifetime marker files (`mk/demo-<n>.start`, `.end`) and process liveness give each shell's lifetime
  independently of the hooks (S4 timing model).

Scenarios: `same-input` (B1s), `lifetime` (B1m), `print-wait` (B1), `after-stop` (B2a), `read-output` (B2b),
`task-stop` (B2c), `tasks-stop` (B2d), `exit-running` (B2e), `ctrl-b` (B3), `subagent-shell` (B4), `timeout-move`
(B5), and `stop-snapshots` (Synthetic: states.md D48 cases (c) to (h)).

Rules: states.md D46, D48, DER-3, WA-4 and the events table; privacy.md CLH-16, CLH-4, CLH-12 and PD39.
