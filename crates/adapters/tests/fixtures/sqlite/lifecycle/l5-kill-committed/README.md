# SQLite fixture: lifecycle/l5-kill-committed

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the writer commits ids 4 to 6 (WAL `nonzero`) and is killed with SIGKILL.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read; `fresh`: a fresh connection per poll (open, read, close).

Result: the snapshots show no change when the writer is killed. The next read is `current` with ids 1 to 6 (the committed frames are recovered from the WAL), kept or fresh.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current current current
footprint: kept created=- deleted=- left=-
reopen: kept not_needed
unavailable: kept none
read: fresh current current
footprint: fresh created=- deleted=- left=-
reopen: fresh not_needed
unavailable: fresh none
```
