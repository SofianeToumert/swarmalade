# SQLite fixture: replace/r4-delete-only

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: generation 1 is read; `db` and its sidecars are unlinked and never recreated.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read; `fresh`: a fresh connection per poll (open, read, close).

Result: kept: `missing`, `db_missing`; fresh: `CANTOPEN` (14) at `open`, `db_missing`. Nothing is created at the path.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current
footprint: kept created=shm,wal deleted=- left=-
reopen: kept required
unavailable: kept db_missing
read: fresh current
footprint: fresh created=shm,wal deleted=- left=-
reopen: fresh not_needed
unavailable: fresh db_missing
```
