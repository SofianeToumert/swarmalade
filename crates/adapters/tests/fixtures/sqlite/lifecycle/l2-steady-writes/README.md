# SQLite fixture: lifecycle/l2-steady-writes

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: three ids, then one commit of about 1100 pages (ids 4 to 113, 40000-byte blobs), then two small commits, with `wal_autocheckpoint` off (`-off`) or at its default of 1000 pages (`-auto`).

Instances: `kept-off`: kept connection with the DR-REOPEN identity check before each read, autocheckpoint off; `kept-auto`: kept connection with the DR-REOPEN identity check before each read, default autocheckpoint; `fresh-off`: a fresh connection per poll (open, read, close), autocheckpoint off; `fresh-auto`: a fresh connection per poll (open, read, close), default autocheckpoint.

Result: precondition held: after the large commit `db` is `grew` in `-auto` (the autocheckpoint copied pages back) and `same`/`nonzero` in `-off`. Every read is `current`, kept or fresh, before and after the writer closes. In `-auto` the next small commits reuse the reset WAL (no length change).

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept-off current current current current current
footprint: kept-off created=- deleted=- left=-
reopen: kept-off not_needed
unavailable: kept-off none
read: kept-auto current current current current current
footprint: kept-auto created=- deleted=- left=-
reopen: kept-auto not_needed
unavailable: kept-auto none
read: fresh-off current current current current current
footprint: fresh-off created=shm,wal deleted=- left=shm,wal
reopen: fresh-off not_needed
unavailable: fresh-off none
read: fresh-auto current current current current current
footprint: fresh-auto created=shm,wal deleted=- left=shm,wal
reopen: fresh-auto not_needed
unavailable: fresh-auto none
```
