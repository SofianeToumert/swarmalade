# SQLite fixture: sidecars/s4-stale-shm-writable-dir

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the writer is killed: `-wal` (`nonzero`) and the killed writer's `-shm` remain; the directory is writable.

Instances: `fresh`: a fresh connection per poll (open, read, close).

Result: the read is `current` (ids 1 to 6); no file is created or deleted. Source inspection shows that the Unix VFS truncates the unlocked writable `-shm` to 3 bytes and grows it again. The snapshots miss this and in-place WAL-index writes.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: fresh current
footprint: fresh created=- deleted=- left=-
reopen: fresh not_needed
unavailable: fresh none
```
