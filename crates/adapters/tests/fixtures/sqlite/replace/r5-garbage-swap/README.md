# SQLite fixture: replace/r5-garbage-swap

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: generation 1 is read; a file of fixed non-SQLite bytes (two pages of a `demo:` line) is renamed over `db`. `gen` 0 with no ids is the design's way of saying the path holds no generation.

Instances: `fresh`: a fresh connection per poll (open, read, close).

Result: the open succeeds (SQLite opens lazily); the read fails at `prepare` with `NOTADB` (26), `db_notadb`.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: fresh current err
footprint: fresh created=shm,wal deleted=- left=shm,wal
reopen: fresh not_needed
unavailable: fresh db_notadb
```
