# SQLite fixture: sidecars/s2-missing-sidecars-readonly-dir

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: as s1, then the directory is made `0555` (root probe: skipped if a file can still be created).

Instances: `fresh`: a fresh connection per poll (open, read, close).

Result: the read fails at `prepare` with `READONLY` (extended 1544, `SQLITE_READONLY_DIRECTORY`), `db_readonly`: SQLite cannot create the `-wal` (`sqlite3.c` 48623). Nothing is created.

Hypothesis contradicted: the read was expected `current` (SQLite's documentation allows a read-only WAL open when the sidecars "can be created", which a `0555` directory refuses).

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: fresh err
footprint: fresh created=- deleted=- left=-
reopen: fresh not_needed
unavailable: fresh db_readonly
```
