# SQLite fixture: sidecars/s6-wal-without-shm

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the writer is killed (WAL `nonzero`) and `-shm` is unlinked.

Instances: `writable`: a fresh connection per poll (open, read, close), writable directory; `readonly_dir`: a fresh connection per poll (open, read, close), `0555` directory.

Result: writable: the read is `current`; it creates `-shm` and leaves it. Read-only directory: the read fails at `prepare` with `CANTOPEN` (14), `db_cantopen`: the `-shm` can be neither created nor opened (`sqlite3.c` 46950).

Hypothesis contradicted: the read-only directory read was expected `current` with the WAL's committed rows.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: writable current
footprint: writable created=shm deleted=- left=shm
reopen: writable not_needed
unavailable: writable none
read: readonly_dir err
footprint: readonly_dir created=- deleted=- left=-
reopen: readonly_dir not_needed
unavailable: readonly_dir db_cantopen
```
