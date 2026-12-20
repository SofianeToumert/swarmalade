# SQLite fixture: replace/r2-rename-swap-stale-sidecars

**Adversarial.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: generation 1's writer is killed with committed frames in its WAL (`nonzero`); generation 2, checkpointed and without sidecars, is renamed over `db`, so the old WAL and `-shm` sit next to the new file.

Instances: `kept`: a kept connection: one read without the check, then the check and the reopen; `fresh`: a fresh connection per poll (open, read, close).

Result: recorded only. Every read after the swap returns generation 1 (ids 1 to 6), `stale`, even after the check and the reopen and in a fresh connection: SQLite replays the leftover WAL over the new file. Swapping a database under a stale WAL is outside what a reader can correct; it is not a DR-REOPEN reference.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current stale stale
footprint: kept created=- deleted=- left=-
reopen: kept required
unavailable: kept none
read: fresh current stale
footprint: fresh created=- deleted=- left=-
reopen: fresh not_needed
unavailable: fresh none
```
