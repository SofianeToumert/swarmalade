# SQLite fixture: lifecycle/l4-close-no-reader

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the writer commits and closes with no reader connected, so its close checkpoints and deletes the sidecars; the sidecars are measured, then one reader reads.

Instances: `fresh`: a fresh connection per poll (open, read, close), `mode=ro`; `ro_shm`: a fresh connection per poll (open, read, close), `mode=ro&readonly_shm=1`.

Result: after the close `-wal` and `-shm` are `absent`. `mode=ro` reads `current` and creates `-wal` (`zero`) and `-shm`, which stay after it closes. `readonly_shm=1` fails at `prepare` with `CANTOPEN` (14), `db_cantopen`, and still creates `-wal` (`zero`).

Hypothesis contradicted: the `ro_shm` read was expected `current`, like `mode=ro`; with `readonly_shm=1` SQLite opens a missing `-shm` without `O_CREAT` and fails (`sqlite3.c` 46950).

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: fresh current
footprint: fresh created=shm,wal deleted=- left=shm,wal
reopen: fresh not_needed
unavailable: fresh none
read: ro_shm err
footprint: ro_shm created=wal deleted=- left=wal
reopen: ro_shm not_needed
unavailable: ro_shm db_cantopen
```
