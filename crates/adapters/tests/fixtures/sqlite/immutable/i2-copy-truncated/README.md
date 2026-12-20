# SQLite fixture: immutable/i2-copy-truncated

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: as i1 with a final TRUNCATE before the copy (WAL `zero`).

Instances: `copy-immutable`: the copy opened with `immutable=1`; `copy-ro`: the copy opened with `mode=ro`.

Result: both read ids 1 to 6: on a TRUNCATE-checkpointed copy `immutable=1` loses nothing.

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
