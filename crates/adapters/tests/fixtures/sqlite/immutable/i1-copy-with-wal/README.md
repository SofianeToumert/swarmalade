# SQLite fixture: immutable/i1-copy-with-wal

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: DR-IMMUTABLE: ids 1 to 3 TRUNCATE-checkpointed, ids 4 to 6 committed with autocheckpoint off; with the writer idle and no reader connected, `db`, `-wal` and `-shm` are copied into a copy directory.

Instances: `copy-immutable`: the copy opened with `immutable=1`; `copy-ro`: the copy opened with `mode=ro`.

Result: `immutable=1` reads ids 1 to 3 only: it ignores the copy's WAL. `mode=ro` reads ids 1 to 6. Neither produces a visible change in the file snapshots. These snapshots can miss transient changes to the writable `-shm` under `mode=ro` (RO-2). DR-IMMUTABLE passes.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: copy-immutable current
footprint: copy-immutable created=- deleted=- left=-
reopen: copy-immutable not_needed
unavailable: copy-immutable none
read: copy-ro current
footprint: copy-ro created=- deleted=- left=-
reopen: copy-ro not_needed
unavailable: copy-ro none
```
