# SQLite fixture: replace/r1-rename-swap-quiescent

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: generation 1 is written and closed with no reader connected; the reader reads it (its own open leaves `-wal` `zero` and `-shm`); generation 2 is built in `stage/`, TRUNCATE-checkpointed and closed, so `stage/` holds no sidecars; `stage/db` is renamed over `db`.

Instances: `kept`: a kept connection: one read without the check, then the DR-REOPEN check; `fresh`: a fresh connection per poll (open, read, close).

Result: the kept connection's unchecked read is `stale` (generation 1 through its open descriptor); the check reports `replaced`; after the reopen the read is `current` (generation 2). The fresh poll reads generation 2 `current`. DR-REOPEN passes.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current stale current
footprint: kept created=shm,wal deleted=- left=shm,wal
reopen: kept required
unavailable: kept none
read: fresh current current
footprint: fresh created=shm,wal deleted=- left=shm,wal
reopen: fresh not_needed
unavailable: fresh none
```
