# swarmalade

Rust + Ratatui terminal dashboard for every AI coding agent on the machine.
Cargo workspace: `crates/core` (model, fold), `crates/store` (event log),
`crates/adapters` (one adapter per agent kind), `crates/install` (hook
installer), `crates/viz` (pure layout and animator), `crates/tui`,
`crates/cli` (the `swarmalade` binary) and `xtask` (repo tooling and the
hygiene test).

Before declaring work done:

```sh
cargo fmt --all --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --all
```

## Rules

- Every feature and bug fix ships with tests in the same change. A bug fix
  starts with a test that fails without the fix.
- Tests are deterministic: inject `Home` and `Clock`, no sleeps, never read the
  real home directory, `~/.claude`, `~/.codex` or OpenCode config.
- `core` and `viz` stay pure: no IO, no wall clock, no randomness.
- State and merge rules are a contract (`docs/states.md`): fold tests name the
  rule ID they assert, and a behaviour change updates the doc in the same
  change.
- Privacy is a contract (`docs/privacy.md`): store, shim, adapter,
  installer, output and TUI tests name the rule ID they assert, and a
  behaviour change updates the doc in the same change. Never persist
  prompts, tool inputs outside the capture allowlist, tool outputs, file
  contents, provider titles or names, or account fields. Error logs hold
  scrubbed codes only.
- Public-repo hygiene: fixtures, snapshots, docs and examples are synthetic
  (`demo:` free text, `/home/dev/...` paths, fake ids). The hygiene test in
  `xtask/tests/hygiene.rs` enforces it; never weaken it to pass.
- The hook shim always exits 0, never writes stdout or stderr, and never
  blocks. Aborts it cannot catch are silenced and given status 0 by the
  installed hook command (`docs/privacy.md` INST-8), so the agent always
  sees status 0 and no output.
- Hooks are installed only through explicit `swarmalade hooks install`.
  Never write Codex `trusted_hash`, never touch other tools' hook entries, and
  never install into real agent configs from tests or scripts: use
  `--dry-run` or a scratch home.
- Local SQLite databases of other agents are opened read-only (`mode=ro`).
- Do not commit, push or publish unless asked.
