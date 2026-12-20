# SQLite fixture: sidecars/s5-foreign-wal

**Adversarial.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: generation 1 is closed cleanly (no sidecars); generation 2's writer in `stage/` is killed and its `nonzero` WAL is copied next to generation 1's `db`.

Instances: `fresh`: a fresh connection per poll (open, read, close).

Result: recorded only: the read returns generation 2's rows (ids 1 to 5), `foreign`. SQLite does not tie a WAL to its database file; it replays any WAL whose frames check out.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: fresh foreign
footprint: fresh created=shm deleted=- left=shm
reopen: fresh not_needed
unavailable: fresh none
```
