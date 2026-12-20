# SQLite fixture: checkpoint/c1-passive

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: ids 1 to 6 committed; the reader state is set; the writer commits ids 7 to 9 and runs `wal_checkpoint(PASSIVE)`.

Instances: `txn`: a kept reader inside a read transaction opened before ids 7 to 9; `idle`: a kept reader connected but idle; `none`: no reader connection at the checkpoint.

Result: `busy` 0 in every state. With the transaction open the checkpoint copies 5 of 6 frames and the reads inside it stay `pinned` (ids 1 to 6); after `end_read` the next read is `current`.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: txn current pinned pinned current
footprint: txn created=- deleted=- left=-
reopen: txn not_needed
unavailable: txn none
read: idle current current
footprint: idle created=- deleted=- left=-
reopen: idle not_needed
unavailable: idle none
read: none current
footprint: none created=- deleted=- left=-
reopen: none not_needed
unavailable: none none
```
