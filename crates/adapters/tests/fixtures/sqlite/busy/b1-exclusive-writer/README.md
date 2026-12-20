# SQLite fixture: busy/b1-exclusive-writer

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the writer sets `locking_mode=EXCLUSIVE` (the pragma returns `exclusive`) and commits ids 4 to 6, so it holds its exclusive lock; a reader reads; the writer closes; a reader reads again.

Instances: `fresh`: a fresh connection per poll (open, read, close).

Result: the reader opens successfully under the exclusive writer lock. Its first read fails at `prepare` with `BUSY` (5), `db_busy`, at once (zero busy timeout); after the writer's close (which checkpoints and deletes the sidecars) the read is `current`.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: fresh err current
footprint: fresh created=shm,wal deleted=- left=shm,wal
reopen: fresh not_needed
unavailable: fresh db_busy
```
