# SQLite fixture: schema/k2-drop-selected-column

**Observed.** Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) on SQLite 3.55.0 (rusqlite 0.44.0 `bundled`), macOS 27.2.1 arm64. Every database byte is generated at test time in a tempdir per instance by the lockstep child writer; the steps name file roles, never paths, and record result codes, never SQLite messages.

Scenario: the kept reader's cached statement selects `v`; the writer drops `v` (2 to 1 columns). After two failing polls the reader reopens its connection and reads once more.

Instances: `kept`: kept connection with the DR-REOPEN identity check before each read, then one reopen.

Result: each kept read fails at `step` with `ERROR` (1): the cached statement's automatic re-prepare fails inside `sqlite3_step`, so DR-MAP row 9 gives `db_other`. After the reopen the statement is prepared afresh and fails at `prepare`, `schema_mismatch`. DR-MAP row 9 occurred in one scenario across the matrix, with two `db_other` failures at seq 8 and 10.

db_other: a statement prepared and cached before the column drop re-prepares inside `sqlite3_step`, so the schema error surfaces at `step` as `ERROR`, which DR-MAP row 9 maps to `db_other`; a per-poll connection (D55) never holds such a statement, and the kept connection keeps failing this way until it is discarded.

The `kept` instance applies only the DR-REOPEN identity check, not states.md D55's discard-after-failure rule (#53's behaviour): it keeps its connection through the failures at seq 8 and 10, and discards it only at the reopen at seq 11. D55 would discard it after seq 8.

Hypothesis contradicted: the kept read was expected to map to `schema_mismatch`; it lands in `db_other` because the error surfaces at `step`.

Reconstruction: `cargo test -p swarmalade-adapters --test sqlite_ro` replays each `steps.<instance>.jsonl` in a new tempdir, asserts every `pre`, and compares every step's `obs`; the facts below are recomputed from the steps (`hyg_3_sqlite_fixtures_consistent`).

```facts
read: kept current err err err
footprint: kept created=- deleted=- left=-
reopen: kept not_needed
unavailable: kept db_other,schema_mismatch
```
