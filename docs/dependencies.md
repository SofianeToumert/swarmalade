# Dependencies

The external crates swarmalade plans to use, checked together for
[issue #5](https://github.com/SofianeToumert/swarmalade/issues/5) (M0).

## Rule

- Versions and features live only in the root `Cargo.toml`, under
  `[workspace.dependencies]`.
- A crate opts in with `name.workspace = true` when its milestone needs the
  dependency. Test-only crates go under `[dev-dependencies]`.
- `core` and `viz` take no IO crates. `viz` takes no external runtime
  dependencies.

The manifest holds caret version requirements and features. The versions
below are the exact versions resolved and verified on the date checked. When a
crate opts in, commit the resulting `Cargo.lock` update with it (CI builds with
`--locked`).

## Planned set

| Crate | Version | Features | Planned crate(s) | MSRV | Note |
|---|---|---|---|---|---|
| ratatui | 0.30.2 | defaults | tui | 1.88 | Crossterm 0.29 backend. Use `ratatui::crossterm`, no direct crossterm dependency. `TestBackend` errors are `Infallible`. |
| tui-tree-widget | 0.24.1 | none | tui | 1.86 | Shares ratatui-core 0.1 and ratatui-widgets 0.3 with ratatui. |
| rusqlite | 0.44.0 | `bundled` | adapters (dev-dependency since S8, `tests/sqlite_ro.rs`; normal dependency in [#53](https://github.com/SofianeToumert/swarmalade/issues/53)) | 1.89 | See [SQLite](#sqlite). |
| notify | 9.0.0 | defaults | tui (may move to store in M1) | 1.91 | FSEvents on macOS, inotify on Linux. No async features. |
| serde | 1.0.230 | `derive` | core, store, adapters, install, cli | 1.71 | |
| serde_json | 1.0.157 | defaults | core, store, adapters, install, xtask | 1.71 | |
| clap | 4.6.10 | `derive` | cli | 1.85 | |
| directories | 6.0.0 | none | cli | none declared | Resolves the real home in the binary only; tests inject `Home`. |
| anyhow | 1.0.105 | defaults | cli, xtask | 1.68 | Binaries only. |
| thiserror | 2.0.21 | defaults | core, store, adapters, install, tui | 1.77 | |
| jiff | 1.1.1 | defaults | core (types only, no wall clock), store, adapters, tui | 1.85 | Uses the system time zone database on macOS and Linux; bundled data only on Windows and wasm. Add `serde` only if an event stores a `Timestamp` directly. |
| sysinfo | 0.40.5 | no defaults, `system` | adapters (process scan) | 1.95 | `system` enables the system API used for the process scan (also CPU and memory); drops components, disks, GPU, network and users. `System::new()` returns `Result` in 0.40. |
| jsonc-parser | 0.34.2 | `cst` | install | none declared | The crate has no default features. |
| toml | 1.2.3 | no defaults, `std`, `parse`, `serde` | install (Codex `config.toml`), cli (own config) | 1.85 | Read-only: no `display` writer. |
| sha2 (dev) | 0.11.3 | no defaults | install (Codex hook trust vectors, INST-10) | 1.88 | SHA-256 only. Test-only until `doctor` computes the trust hash (INST-10); moving it to a normal dependency is a separate change. |
| insta (dev) | 1.49.0 | defaults | tui, install, viz | 1.66 | Add `json` or `redactions` when needed. |
| proptest (dev) | 1.12.0 | defaults | core, viz | 1.88 | Added beyond the [issue #5](https://github.com/SofianeToumert/swarmalade/issues/5) list, for property tests. |
| tempfile (dev) | 3.27.0 | defaults | store, install, adapters, cli | 1.63 | |
| assert_cmd (dev) | 2.2.2 | defaults | cli (hook shim tests) | 1.85 | |
| unicode-segmentation (dev) | 1.14.0 | defaults | xtask | 1.85 | Check grapheme boundaries in Ratatui snapshot rows (HYG-2). |

## Not used

- **crossterm** as a direct dependency: use the `ratatui::crossterm`
  re-export, so the backend and the app share one version.
- **tokio**: the design uses std threads and channels.
- **tachyonfx**: not in the MVP.

## Duplicates

`cargo tree -d -e normal,build,dev` on `aarch64-apple-darwin` and
`x86_64-unknown-linux-gnu` lists only `syn`:

- syn 2.0.119, through crossterm's `derive_more` and ratatui-core's `strum`.
- syn 3.0.10, through the clap, serde and thiserror derives and ratatui's
  `instability`.

Both are proc-macro build dependencies and cannot be unified until crossterm
and strum move to syn 3. Accepted, not pinned.

With `--target all`, the tree also lists `windows-sys` (0.61.2 and 0.101.0)
and `windows-link` (0.2.1 and 0.101.0). They build only for Windows, which CI
does not target. Accepted. `jiff-core` 1.1.1 appears twice at the same
version (once under the `jiff-static` proc-macro); it is not a real duplicate.

## MSRV

The highest declared direct-dependency MSRV is Rust 1.95 (sysinfo); without
sysinfo it is 1.91 (notify). directories and jsonc-parser declare none.
Verified with Rust 1.97.1 only. Workspace MSRV verification, and setting
`rust-version`, is deferred to M7
([#90](https://github.com/SofianeToumert/swarmalade/issues/90)).

## SQLite

rusqlite uses `bundled`, which compiles SQLite 3.55.0 into the binary, so
macOS and Linux run the same library, whatever the system ships. Spike S8
([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) confirmed the
version with `rusqlite::version()`, and
`ro_7_bundled_sqlite_version_matches_fixture` fails if it changes. Other
agents' databases are opened read-only (`mode=ro`): the S8 behaviour table is
in `crates/adapters/tests/fixtures/sqlite/README.md` (privacy.md RO-1, RO-2,
RO-7; states.md D55).

## Re-check

Run this before changing a version, and when a milestone opts crates in.
Never add the scratch member to the repository.

1. Mirror the workspace into a scratch directory. `--delete` drops crates
   removed since the last run (`members = ["crates/*"]` would still pick them
   up); the scratch member is excluded so it survives:

   ```sh
   rsync -a --delete --exclude target --exclude .git --exclude crates/depcheck \
     ./ /tmp/swarm-depcheck/
   ```

2. When changing a version or features, edit the entry in
   `/tmp/swarm-depcheck/Cargo.toml` under `[workspace.dependencies]` (or in
   the repository root before step 1), so the build checks the candidate
   requirement, not the current one.

3. Create `/tmp/swarm-depcheck/crates/depcheck/Cargo.toml` with:

   ```toml
   [package]
   name = "depcheck"
   version.workspace = true
   edition.workspace = true
   publish = false

   [dependencies]
   # every non-dev entry of [workspace.dependencies], e.g.
   ratatui.workspace = true

   [dev-dependencies]
   # the test crates, e.g.
   insta.workspace = true

   [lints]
   workspace = true
   ```

   List every external entry, not only the examples. Give it a `src/lib.rs`
   with an ignored `#[test]` that references each planned API, including
   `rusqlite::version()`.

4. In `/tmp/swarm-depcheck`, build, link and lint. Without `--locked`, the
   first command updates the scratch `Cargo.lock` for the new member and any
   changed requirement:

   ```sh
   cargo build -p depcheck --all-targets
   cargo test -p depcheck --locked --no-run
   cargo clippy -p depcheck --all-targets --locked -- -D warnings
   ```

5. Review duplicates for each CI target, then for all targets:

   ```sh
   cargo tree -d -e normal,build,dev -p depcheck --target aarch64-apple-darwin
   cargo tree -d -e normal,build,dev -p depcheck --target x86_64-unknown-linux-gnu
   cargo tree -d -e normal,build,dev -p depcheck --target all
   ```

6. Copy the verified requirement into the root `[workspace.dependencies]` (if
   it was only changed in the scratch copy) and update this page in the same
   change.

Last checked: 2026-12-19 (sha2 row, and the full procedure again for S8's adapters opt-in to rusqlite, serde and tempfile: no new duplicate; the others 2026-12-12), rustc 1.97.1, on `aarch64-apple-darwin`.
