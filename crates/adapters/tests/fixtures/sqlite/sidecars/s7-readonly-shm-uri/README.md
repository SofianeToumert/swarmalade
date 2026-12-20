# SQLite fixture: sidecars/s7-readonly-shm-uri

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the l4 and s1 sequences (sidecars `absent` before the read) with `mode=ro&readonly_shm=1`; their footprint is compared with the `fresh` instances of l4 and s1.

Instances: `l4`: the l4 sequence (writer process still alive, connection closed); `s1`: the s1 sequence (writer exited).

Result: both fail at `prepare` with `CANTOPEN` (14), `db_cantopen`. Footprint against `mode=ro`: `-shm` is not created, but `-wal` (`zero`) still is, and stays. `readonly_shm=1` therefore turns a readable database into an unavailable one when `-shm` is missing, and still leaves a file. RO-7 does not adopt it (PD44).

Hypothesis contradicted: `readonly_shm=1` was expected to read `current` with a smaller footprint (no created file).

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: l4 err
footprint: l4 created=wal deleted=- left=wal
reopen: l4 not_needed
unavailable: l4 db_cantopen
read: s1 err
footprint: s1 created=wal deleted=- left=wal
reopen: s1 not_needed
unavailable: s1 db_cantopen
```
