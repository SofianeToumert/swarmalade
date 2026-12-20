# SQLite fixture: checkpoint/c5-read-txn-pins-wal

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: a read transaction established on ids 1 to 6 stays open across two commits; TRUNCATE runs while it is held and again after `end_read`.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read.

Result: the in-transaction reads are `pinned` (ids 1 to 6); TRUNCATE while held: `busy` 1, 5 of 7 frames copied, WAL `nonzero`; after `end_read`: `busy` 0, WAL `zero`; the next transaction is `current` (ids 1 to 12). A read transaction held across polls blocks the writer's TRUNCATE: RO-7 forbids it.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current pinned pinned current
footprint: kept created=- deleted=- left=-
reopen: kept not_needed
unavailable: kept none
```
