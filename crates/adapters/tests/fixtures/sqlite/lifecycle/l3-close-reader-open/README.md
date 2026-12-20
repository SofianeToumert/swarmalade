# SQLite fixture: lifecycle/l3-close-reader-open

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the kept reader has read (both cached statements run) when the writer closes; it polls again, closes, then the writer process exits.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read.

Result: the snapshots show no change at writer close while the reader holds the database SHARED lock; the reader's next read is `current`; after the reader closes, `-wal` (`nonzero`) and `-shm` remain, because a read-only connection cannot take the EXCLUSIVE lock the last-connection cleanup needs (source-inspected, `sqlite3WalClose`).

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current current current
footprint: kept created=- deleted=- left=-
reopen: kept not_needed
unavailable: kept none
```
