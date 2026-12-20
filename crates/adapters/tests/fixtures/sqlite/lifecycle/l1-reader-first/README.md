# SQLite fixture: lifecycle/l1-reader-first

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the reader polls before the database exists, then before table `t` exists, then through the writer's first commits, its close and its exit.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read; `fresh`: a fresh connection per poll (open, read, close).

Result: the open of the missing path fails at `open` with `CANTOPEN` (14), `db_missing`; the read before `t` exists fails at `prepare` with `ERROR` (1), `schema_mismatch`; every later read is `current`. With the kept connection open the writer's close neither checkpoints nor deletes the sidecars (it is not the last connection), and they stay after both close: `-wal` `nonzero` and `-shm`. With fresh polls the writer's close deletes both; the next fresh read creates `-wal` (`zero`) and `-shm` and leaves them.

The `kept` instance applies only the DR-REOPEN identity check, not states.md D55's discard-after-failure rule (#53's behaviour): it keeps its connection after the `schema_mismatch` at seq 6, and the same connection reads `current` at seq 10, so a kept connection recovers here after a `schema_mismatch`.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept err current current current
footprint: kept created=- deleted=- left=-
reopen: kept not_needed
unavailable: kept db_missing,schema_mismatch
read: fresh err current current current
footprint: fresh created=shm,wal deleted=- left=shm,wal
reopen: fresh not_needed
unavailable: fresh db_missing,schema_mismatch
```
