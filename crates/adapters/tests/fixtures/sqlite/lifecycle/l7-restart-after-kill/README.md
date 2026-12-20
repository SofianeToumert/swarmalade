# SQLite fixture: lifecycle/l7-restart-after-kill

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the writer is killed and reaped; a second writer process opens the same database, commits ids 7 to 9 and closes.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read; `fresh`: a fresh connection per poll (open, read, close).

Result: the second writer opens without error; reads are `current` throughout. With the kept connection open the second writer's close leaves the sidecars; with fresh polls it deletes them.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current current current current
footprint: kept created=- deleted=- left=-
reopen: kept not_needed
unavailable: kept none
read: fresh current current current
footprint: fresh created=shm,wal deleted=- left=shm,wal
reopen: fresh not_needed
unavailable: fresh none
```
