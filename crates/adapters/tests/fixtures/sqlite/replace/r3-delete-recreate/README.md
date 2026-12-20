# SQLite fixture: replace/r3-delete-recreate

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: generation 1 is read; `db`, `-wal` and `-shm` are unlinked (path `absent`); a second writer creates generation 2 at the same path and closes.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read; after `missing` the next poll opens the path anew; `fresh`: a fresh connection per poll (open, read, close).

Result: the kept check reports `missing`, `Unavailable(db_missing)`, and drops the connection; the fresh open fails at `open` with `CANTOPEN` (14), `db_missing` (`path_exists` false); after the recreate both read generation 2 `current`.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current current
footprint: kept created=shm,wal deleted=- left=shm,wal
reopen: kept required
unavailable: kept db_missing
read: fresh current current
footprint: fresh created=shm,wal deleted=- left=shm,wal
reopen: fresh not_needed
unavailable: fresh db_missing
```
