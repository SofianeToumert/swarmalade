# SQLite fixtures (S8)

Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)): a read-only reader (`mode=ro`) on a WAL database across the writer lifecycle, replacement, missing and stale sidecars, checkpoints and schema changes. Tests: `crates/adapters/tests/sqlite_ro.rs` (unix only). Rules: privacy.md RO-1, RO-2, RO-7, PD44; states.md SRC-5, D55.

Provenance: SQLite 3.55.0, compiled by rusqlite 0.44.0 with `bundled` (`rusqlite::version()`, pinned by `ro_7_bundled_sqlite_version_matches_fixture`), on macOS 27.2.1 arm64 with rustc 1.97.1. Linux (ubuntu-latest, x86_64) is confirmed: the CI job ran the same test on `f3058e5` and every case matched these fixtures ([CI run 50627472917](https://github.com/SofianeToumert/swarmalade/actions/runs/50627472917)). No real agent database was opened at any point; no database file is committed (HYG-1). Every database byte is generated at test time, in a new `tempfile` tempdir per instance, by the test's own child writer.

## Lockstep model

- **Writer.** A child process: the test binary re-executed on the ignored `s8_writer_child` test with `SWARMALADE_S8_WRITER=1`. It prints a newline and `s8> ready`, then runs one command per stdin line and replies `s8> ok [fields]`, `s8> rc <primary> <extended>` or `s8> refused`. It sets the database file it opens to `0644`, and its connection sets `page_size=4096` before `journal_mode=WAL`, a zero busy timeout, and `wal_autocheckpoint=0` unless the step says `default`. A guard kills and reaps it on any failure; `kill` is SIGKILL through `Child::kill`. Between commands it blocks on stdin, so every file is quiescent when the parent looks.
- **Reader.** In the test process: `open_with_flags(SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_URI)` on `file:<percent-encoded path>?mode=ro` (or `mode=ro&readonly_shm=1`, or `immutable=1`), then `busy_timeout(Duration::ZERO)`. A read is one transaction: `SELECT gen FROM meta`, then `SELECT id, v FROM t ORDER BY id` (`prepare_cached`); `gen` and the ids are recorded, `v` is read and dropped. A failure records its phase (`open`, `prepare`, `step`), primary code name and extended code, never a message.
- **Filesystem steps** (rename, unlink, chmod, copy, truncate, garbage, stat) act on fixed roles inside the instance tempdir: `db`, `wal`, `shm`, `journal`, `dir` (the `live/` directory) and the same roles under `stage/`, `copy_immutable/` and `copy_ro/`. A path guard checks every resolved path, and the decoded URI path, against the tempdir and rejects any `..` component. The child writer refuses (`s8> refused`) to open a path with a `.` or `..` component (a raw `/./` segment or a trailing `/.` included, which `Path::components` would drop), a symlink, or a parent directory that does not resolve under both the instance root, which the parent passes in `SWARMALADE_S8_ROOT`, and the canonical `std::env::temp_dir()`. Each instance root is created `0700`, so no umask leaves it group-writable.
- **Isolation.** Each instance has its own tempdir, so no two connections share a shm node (the unix VFS keys it by database inode). The population at every writer close, kill and checkpoint (`W`, `W2`: the first and second writer process, connected; `K`: a reader connection) is asserted from the guard's bookkeeping.
- **Determinism.** No sleeps and no clock in the gated tests; lengths are classes, not byte counts. File modes are pinned, so the recorded modes hold under any umask (`ro_2_recorded_modes_independent_of_umask` re-runs the footprint under umask 077 and 002): the test sets each instance directory to `0755` after creating it, and the writer sets the database file to `0644` right after opening it, before any sidecar exists. SQLite creates a main database with `0644` masked by the umask (`findCreateFileMode` gives it no mode of its own), and gives each sidecar it creates the database file's mode, applied with `fchmod` past the umask (`robust_open`). Read-only directory cases first try to create a file in the `0555` directory: as root that succeeds, and the instance prints a skip line and asserts nothing.

## Generations and the design principle

A scenario's expected generation, committed ids and preconditions come from its design, never from SQLite's output; the recorded output is compared against them. Every database holds `meta(gen)` (one row, a synthetic generation: 1, 2) and `t(id INTEGER PRIMARY KEY, v BLOB)`. The test tracks, per database role, every (generation, ids) state the design committed there (a rename or copy carries the source's states along). `gen` 0 with no ids means the path holds no generation (r5, r6).

## Step schema

Each line of `steps.<instance>.jsonl` deserializes into typed steps (`sqlite_ro/schema.rs`, `deny_unknown_fields`): `seq` (strictly increasing), `actor` (`writer`, `reader`, `fs`), `op` (a unit op as a string, or `{op: {args}}`), then three separate parts.

| Actor | Ops |
|---|---|
| writer | `open {autockpt: off\|default, role}` (`role` omitted for `db`; `stage/db` for a staged generation), `schema {gen, table}`, `insert {from, to, blob}`, `begin`, `spill {from, to, blob}` (`cache_size=1`), `commit`, `rollback`, `checkpoint {mode}`, `alter {variant: add_column\|drop_v}`, `locking {mode: exclusive}`, `close`, `kill`, `exit` |
| reader | `open {conn: kept\|fresh, uri: ro\|ro_readonly_shm\|immutable, role}`, `begin_read`, `read`, `end_read`, `close`, `identity_check`, `reopen` |
| fs | `rename {src, dst}`, `unlink {role}`, `chmod {role, mode}`, `copy {src: [roles], dst_dir: live\|stage\|copy_immutable\|copy_ro}`, `truncate {role, pages}` (half the file's pages, checked), `garbage {role}`, `stat {roles}` |

- `pre` (asserted, a failure fails the test): `txn` (`open`: inside a read transaction whose reads matched their snapshot), `path_exists` (the reader's role, from a stat just before the step), `population`, `files` (on `stat` steps: per role `id`, `len`, with `empty` for absent or zero, and `mode`), `cached` (both statements prepared and run on the reader connection).
- `expect` (design): `gen`, `ids`, `snapshot: current|pinned` and `unchecked_stale` on reads; `ckpt_busy`, `cols`, `locking` on writer steps, each compared with the writer's reply. `unchecked_stale: true` flags the one read the design expects `stale`: r1's kept read without the identity check. Outside the adversarial cases (r2, s5) every other read must be `current`, `pinned` or `err`. Every writer step is designed to succeed: a writer failure fails the step.
- `obs` (recorded): `phase`, `rc`, `xrc`, `gen`, `ids`, `ckpt` (busy, log, checkpointed), `cols`, `locking`, `identity: same|replaced|missing`, `files`, `verdict` (DR-READ), `unavailable` (DR-MAP). On a `stat` step `files` lists the named roles against the previous `stat` of the same role (a role first named there is `created` if present); on any other step it lists the roles that changed during that step, so a reader step's `files` is the reader's own footprint.

Facts per instance, in each case README: `read: <instance> <verdicts>`, `footprint: <instance> created=<roles> deleted=<roles> left=<roles>` (created or deleted by reader steps; `left`: created and still present at the end), `reopen: <instance> required|not_needed`, `unavailable: <instance> <reasons>|none`.

## Decision rules (fixed before the runs)

- **DR-READ.** Each read against its step's expectation: `current` (matches), `pinned` (matches the snapshot expected at transaction start, inside a read transaction opened before later commits), `stale` (an older state committed at that path), `foreign` (anything else; adversarial cases only), `err` (a failure).
- **DR-FOOTPRINT.** Measured effects only: creation, deletion, replacement, length class and mode of `db`, `-wal`, `-shm`, `-journal` and the directory, around every step. Transient size changes, in-place writes to `-shm` and lock ownership are not measurable this way; they come from the bundled `sqlite3.c` and are labelled source-inspected.
- **DR-REOPEN.** A kept connection checks the path's (dev, inode) before each read: changed, discard and open anew; missing, discard and report `Unavailable(db_missing)`; recreated after a missing poll, open the new database; same, keep while healthy, healthy meaning the last poll succeeded: a kept connection is discarded after any failed poll (states.md D55). The `kept` instances apply only the identity check, not D55's discard-after-failure rule, which is #53's behaviour: l1 `kept` keeps its connection after the `schema_mismatch` at seq 6 and reads `current` on it at seq 10 (a kept connection recovering after a `schema_mismatch`), and k2 `kept` keeps it through the failures at seq 8 and 10 until the reopen at seq 11. Passes when, in every quiescent replacement case, a kept connection without the check reads `stale` while the policy reads `current`, and the check reports `same` in every non-replacement case. r2 and s5 are adversarial and not a reference.
- **DR-CKPT.** Per checkpoint mode, the triple, the WAL length class after it and the next read, for a reader in a read transaction, an idle reader and no reader.
- **DR-MAP.** Each reader failure maps to one reason (table below). Fails if an observed failure lands in `db_other` without its case README explaining why, in a dedicated `db_other: <why>` line outside the `facts` block.
- **DR-IMMUTABLE.** On a copy whose WAL holds ids 4 to 6 over checkpointed ids 1 to 3, `immutable=1` reads exactly 1 to 3 and `mode=ro` 1 to 6; on a TRUNCATE-checkpointed copy both read 1 to 6.
- **DR-LIFETIME.** Per-poll connections unless a fresh poll's median elapsed time exceeds 5 ms (0.5% of a 1 s cadence) or 20 times a kept poll's; the kept strategy is eligible only if DR-REOPEN passes.

## Behaviour table

| Case | Instance | DR-READ verdicts | Reader footprint | Reopen | `Unavailable` |
|---|---|---|---|---|---|
| `lifecycle/l1-reader-first` | `kept` | `err current current current` | `created=- deleted=- left=-` | `not_needed` | `db_missing,schema_mismatch` |
| `lifecycle/l1-reader-first` | `fresh` | `err current current current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `db_missing,schema_mismatch` |
| `lifecycle/l2-steady-writes` | `kept-off` | `current current current current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l2-steady-writes` | `kept-auto` | `current current current current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l2-steady-writes` | `fresh-off` | `current current current current current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `none` |
| `lifecycle/l2-steady-writes` | `fresh-auto` | `current current current current current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `none` |
| `lifecycle/l3-close-reader-open` | `kept` | `current current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l4-close-no-reader` | `fresh` | `current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `none` |
| `lifecycle/l4-close-no-reader` | `ro_shm` | `err` | `created=wal deleted=- left=wal` | `not_needed` | `db_cantopen` |
| `lifecycle/l5-kill-committed` | `kept` | `current current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l5-kill-committed` | `fresh` | `current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l6-kill-uncommitted` | `kept` | `current current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l6-kill-uncommitted` | `fresh` | `current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l7-restart-after-kill` | `kept` | `current current current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `lifecycle/l7-restart-after-kill` | `fresh` | `current current current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `none` |
| `checkpoint/c1-passive` | `txn` | `current pinned pinned current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c1-passive` | `idle` | `current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c1-passive` | `none` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c2-full` | `txn` | `current pinned pinned current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c2-full` | `idle` | `current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c2-full` | `none` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c3-restart` | `txn` | `current pinned pinned current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c3-restart` | `idle` | `current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c3-restart` | `none` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c4-truncate` | `txn` | `current pinned pinned current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c4-truncate` | `idle` | `current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c4-truncate` | `none` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `checkpoint/c5-read-txn-pins-wal` | `kept` | `current pinned pinned current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `replace/r1-rename-swap-quiescent` | `kept` | `current stale current` | `created=shm,wal deleted=- left=shm,wal` | `required` | `none` |
| `replace/r1-rename-swap-quiescent` | `fresh` | `current current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `none` |
| `replace/r2-rename-swap-stale-sidecars` | `kept` | `current stale stale` | `created=- deleted=- left=-` | `required` | `none` |
| `replace/r2-rename-swap-stale-sidecars` | `fresh` | `current stale` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `replace/r3-delete-recreate` | `kept` | `current current` | `created=shm,wal deleted=- left=shm,wal` | `required` | `db_missing` |
| `replace/r3-delete-recreate` | `fresh` | `current current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `db_missing` |
| `replace/r4-delete-only` | `kept` | `current` | `created=shm,wal deleted=- left=-` | `required` | `db_missing` |
| `replace/r4-delete-only` | `fresh` | `current` | `created=shm,wal deleted=- left=-` | `not_needed` | `db_missing` |
| `replace/r5-garbage-swap` | `fresh` | `current err` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `db_notadb` |
| `replace/r6-truncated-swap` | `fresh` | `current err` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `db_corrupt` |
| `sidecars/s1-missing-sidecars-writable-dir` | `fresh` | `current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `none` |
| `sidecars/s2-missing-sidecars-readonly-dir` | `fresh` | `err` | `created=- deleted=- left=-` | `not_needed` | `db_readonly` |
| `sidecars/s3-readonly-shm-readonly-dir` | `fresh` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `sidecars/s4-stale-shm-writable-dir` | `fresh` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `sidecars/s4b-stale-shm-readonly-dir` | `fresh` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `sidecars/s5-foreign-wal` | `fresh` | `foreign` | `created=shm deleted=- left=shm` | `not_needed` | `none` |
| `sidecars/s6-wal-without-shm` | `writable` | `current` | `created=shm deleted=- left=shm` | `not_needed` | `none` |
| `sidecars/s6-wal-without-shm` | `readonly_dir` | `err` | `created=- deleted=- left=-` | `not_needed` | `db_cantopen` |
| `sidecars/s7-readonly-shm-uri` | `l4` | `err` | `created=wal deleted=- left=wal` | `not_needed` | `db_cantopen` |
| `sidecars/s7-readonly-shm-uri` | `s1` | `err` | `created=wal deleted=- left=wal` | `not_needed` | `db_cantopen` |
| `schema/k1-add-column` | `kept` | `current current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `schema/k2-drop-selected-column` | `kept` | `current err err err` | `created=- deleted=- left=-` | `not_needed` | `db_other,schema_mismatch` |
| `schema/k3-table-missing` | `fresh` | `err` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `schema_mismatch` |
| `busy/b1-exclusive-writer` | `fresh` | `err current` | `created=shm,wal deleted=- left=shm,wal` | `not_needed` | `db_busy` |
| `immutable/i1-copy-with-wal` | `copy-immutable` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `immutable/i1-copy-with-wal` | `copy-ro` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `immutable/i2-copy-truncated` | `copy-immutable` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |
| `immutable/i2-copy-truncated` | `copy-ro` | `current` | `created=- deleted=- left=-` | `not_needed` | `none` |

Verdicts are the instance's reads in order; the footprint and `Unavailable` columns are the facts above (`-`: none). Every row is checked against its case README by `hyg_3_sqlite_fixtures_consistent`.

## Footprint (RO-2)

**Measured** (DR-FOOTPRINT):

- A `mode=ro` reader in a writable directory whose `-wal` and `-shm` are absent creates both on its first read: `-wal` empty, `-shm` non-empty, with the database file's mode. It never deletes them: they stay after it closes and after the writer exits (l1 `fresh`, l2 `fresh-*`, l4 `fresh`, l7 `fresh`, s1, k3, b1, r1, r3, r5, r6, and r4 until the test unlinks them; r2 creates none). It creates nothing when they exist (l2 `kept-*`, l3, l5, l6, c1 to c5, s3, s4, s4b).
- When a reader has initialized WAL and remains open, the snapshots show no change on writer close. The non-empty `-wal` outlives both connections (l1 `kept`, l3, l7 `kept`).
- With `-wal` present and `-shm` absent in a writable directory, it creates `-shm` only (s5, s6 `writable`).
- Missing sidecars in a read-only directory: nothing is created and the read fails (s2, `db_readonly`; s6 `readonly_dir`, `db_cantopen`).
- `readonly_shm=1` (s7, l4 `ro_shm`): with `-shm` absent it creates no `-shm`, still creates an empty `-wal`, and fails with `CANTOPEN`, where `mode=ro` reads `current`. `ro_2_readonly_shm_footprint_against_mode_ro` checks each s7 instance against the `fresh` instance of l4 and s1: the same steps but the URI, and a reader footprint of `wal` (`zero`) against `shm` and `wal`.
- For copies with both sidecars (i1, i2), the snapshots show no change under either `immutable=1` or `mode=ro`.
- Before/after snapshots show no reader-caused replacement, net shrinkage or mode change. They cannot detect truncation followed by regrowth within a step.

**Source-inspected** (bundled `sqlite3.c`, SQLite 3.55.0):

- The reader requests the database SHARED lock on first access (`sqlite3PagerSharedLock`). In b1 the reader opens successfully under an exclusive writer lock and gets `BUSY` at prepare. After successful WAL initialization the reader retains SHARED between transactions until close (`pager_unlock` ends only the WAL read transaction).
- On first attachment to a writable `-shm` with no dead-man switch lock, `unixLockSharedMemory` takes that lock exclusively and truncates the file to 3 bytes. `unixShmMap` grows it again as needed. This applies to s4 and s4b, where the file stays writable even when its directory is read-only.
- The last-connection cleanup needs an EXCLUSIVE lock on the database file (`sqlite3WalClose`), which a read-only descriptor cannot take: this is why a reader never deletes the sidecars.
- A reader with a writable `-shm` writes to it in place: WAL-index recovery (`walIndexRecover`) and read marks (`walTryBeginRead`). A read-only `-shm` makes it build the index in heap memory instead (`walBeginShmUnreliable`, s3).
- `readonly_shm=1` opens `-shm` without `O_CREAT` (the shm open near line 46950); a missing `-wal` in a read-only directory gives `SQLITE_READONLY_DIRECTORY` (`unixOpen`, near line 48623).

## DR-MAP (SRC-5, states.md D55)

Inputs: the primary code, the extended code, the phase and `path_exists`. Both rusqlite failure shapes (`SqliteFailure`, and `SqlInputError` from prepare) are read for their codes only; their strings are never bound. Any other rusqlite error is `NON_SQLITE`. The first matching row wins.

| Order | Condition | Reason | Observed (code, extended, phase: cases) |
|---|---|---|---|
| 1 | `CANTOPEN` and `path_exists = false` | `db_missing` | `CANTOPEN` 14 `open`: l1, r3 `fresh`, r4 `fresh` (kept: the identity check, r3, r4) |
| 2 | `CANTOPEN` | `db_cantopen` | `CANTOPEN` 14 `prepare`: l4 `ro_shm`, s6 `readonly_dir`, s7 |
| 3 | `BUSY` or `LOCKED`, any extended code | `db_busy` | `BUSY` 5 `prepare`: b1 |
| 4 | `READONLY`, any extended code | `db_readonly` | `READONLY` 1544 (`READONLY_DIRECTORY`) `prepare`: s2 |
| 5 | `CORRUPT` | `db_corrupt` | `CORRUPT` 11 `prepare`: r6 |
| 6 | `NOTADB` | `db_notadb` | `NOTADB` 26 `prepare`: r5 |
| 7 | `SCHEMA` at any phase, or `ERROR` at `prepare` | `schema_mismatch` | `ERROR` 1 `prepare`: l1, k2 (after the reopen), k3 |
| 8 | `IOERR` (any extended code), `PROTOCOL` or `NOMEM` | `db_io` | not elicited |
| 9 | anything else, `ERROR` at `step` and `NON_SQLITE` included | `db_other` | `ERROR` 1 `step`: k2 (kept), explained by its README's `db_other:` line |

Rows 3, 4 and 8 match the primary-code family, so `BUSY`, `LOCKED` and `CANTOPEN` extensions that were not elicited still map as #53 requires. `src_5_sqlite_reader_failures_map_to_one_reason` recomputes every recorded reader failure; `src_5_d55_dr_map_rows_match_plan_table` pins every row offline, unelicited codes included (`LOCKED`, `BUSY_SNAPSHOT`, the `READONLY_*`, `IOERR_*`, `PROTOCOL` and `NOMEM` codes, `SCHEMA` at every phase, `ERROR` at prepare and at step, `CANTOPEN` with the path present and absent, `NOTADB`, `CORRUPT`, and a non-SQLite error).

## Backoff

After an `Unavailable` poll the source retries at 1, 2, 4 and 8 s, then every 10 s; the first successful poll resets it. Delays come from the injected `Clock`. S8 writes no backoff code: the pure function is #53's (states.md D55).

## DR-LIFETIME (U5)

The ignored `s8_poll_cost` test runs only with `SWARMALADE_S8_RECORD`. On the same machine, the unoptimized test build (including SQLite) ran 1000 polls per strategy on a 500-row database. The kept reader closes before fresh polls start, so each strategy runs as the only reader with the same idle writer.

| Poll | Median | p95 |
|---|---|---|
| kept (identity check, one read transaction) | 196.5 µs | 307.3 µs |
| fresh (open, zero busy timeout, the same read, close) | 356.3 µs | 458.1 µs |

The fresh median of 356.3 µs is below 5 ms and the median ratio of 1.81× is below 20×. D55 retains **per-poll connections**. The kept strategy is eligible (DR-REOPEN passes) but not needed. `Instant` measures elapsed time.

## Hypotheses the runs contradicted

- `readonly_shm=1` was expected to read like `mode=ro` with a smaller footprint. With `-shm` absent it fails with `CANTOPEN` and still creates `-wal` (l4 `ro_shm`, s7).
- Missing sidecars in a read-only directory were expected to read `current`. They fail with `READONLY_DIRECTORY` (s2), and a WAL without `-shm` fails with `CANTOPEN` (s6 `readonly_dir`).
- A dropped column under a kept connection's cached statement was expected to give `schema_mismatch`. The error surfaces at `step` as `ERROR`, which is `db_other` (k2). A per-poll connection prepares afresh and gets `schema_mismatch`.
- In r2 the design expected the reopened and fresh readers to read generation 2. Both read generation 1 from the leftover WAL (adversarial, recorded only).

## Exclusions

- A kill during a checkpoint: it cannot be timed without fault injection. To confirm in [#53](https://github.com/SofianeToumert/swarmalade/issues/53).
- `SQLITE_BUSY_RECOVERY` races: they depend on timing.
- Rollback-journal databases: the OpenCode database's journal mode is to confirm in [#57](https://github.com/SofianeToumert/swarmalade/issues/57).
- Network filesystems, Windows, and several concurrent writers.

## Families

- `lifecycle/`: l1 to l7, the writer's start, commits, close, SIGKILL with and without uncommitted frames, and restart.
- `checkpoint/`: c1 to c4, one checkpoint mode each against three reader states; c5, a read transaction pinning the WAL.
- `replace/`: r1 to r6, rename swaps (quiescent, and adversarial with stale sidecars), delete and recreate, delete only, garbage and truncated swaps.
- `sidecars/`: s1 to s7, missing, read-only, stale and foreign sidecars, and the `readonly_shm=1` variant.
- `schema/`: k1 to k3, an added column, a dropped selected column, a missing table.
- `busy/`: b1, an exclusive-locking writer.
- `immutable/`: i1 and i2, DR-IMMUTABLE on copied snapshots.
