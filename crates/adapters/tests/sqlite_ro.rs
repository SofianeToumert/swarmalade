//! Spike S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)):
//! a `mode=ro` SQLite reader across the writer lifecycle, replacement,
//! sidecars, checkpoints and schema changes. Every database lives in a
//! tempdir and is written by a child writer process in lockstep; no real
//! agent database is ever opened. Fixtures: `tests/fixtures/sqlite/`
//! (behaviour table, DR rules, typed step schema). Privacy.md RO-1, RO-2,
//! RO-7 and states.md SRC-5, D55.
//!
//! `SWARMALADE_S8_RECORD=<dir>` writes the observed steps under `<dir>`
//! instead of comparing them, and enables `s8_poll_cost`.
#![cfg(unix)]

mod common;
#[path = "sqlite_ro/engine.rs"]
mod engine;
#[path = "sqlite_ro/rules.rs"]
mod rules;
#[path = "sqlite_ro/schema.rs"]
mod schema;
#[path = "sqlite_ro/writer.rs"]
mod writer;

use engine::Outcome;
use schema::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

/// The required-case inventory: every case path with its instances.
const CASES: &[(&str, &[&str])] = &[
    ("lifecycle/l1-reader-first", &["kept", "fresh"]),
    (
        "lifecycle/l2-steady-writes",
        &["kept-off", "kept-auto", "fresh-off", "fresh-auto"],
    ),
    ("lifecycle/l3-close-reader-open", &["kept"]),
    ("lifecycle/l4-close-no-reader", &["fresh", "ro_shm"]),
    ("lifecycle/l5-kill-committed", &["kept", "fresh"]),
    ("lifecycle/l6-kill-uncommitted", &["kept", "fresh"]),
    ("lifecycle/l7-restart-after-kill", &["kept", "fresh"]),
    ("checkpoint/c1-passive", &["txn", "idle", "none"]),
    ("checkpoint/c2-full", &["txn", "idle", "none"]),
    ("checkpoint/c3-restart", &["txn", "idle", "none"]),
    ("checkpoint/c4-truncate", &["txn", "idle", "none"]),
    ("checkpoint/c5-read-txn-pins-wal", &["kept"]),
    ("replace/r1-rename-swap-quiescent", &["kept", "fresh"]),
    ("replace/r2-rename-swap-stale-sidecars", &["kept", "fresh"]),
    ("replace/r3-delete-recreate", &["kept", "fresh"]),
    ("replace/r4-delete-only", &["kept", "fresh"]),
    ("replace/r5-garbage-swap", &["fresh"]),
    ("replace/r6-truncated-swap", &["fresh"]),
    ("sidecars/s1-missing-sidecars-writable-dir", &["fresh"]),
    ("sidecars/s2-missing-sidecars-readonly-dir", &["fresh"]),
    ("sidecars/s3-readonly-shm-readonly-dir", &["fresh"]),
    ("sidecars/s4-stale-shm-writable-dir", &["fresh"]),
    ("sidecars/s4b-stale-shm-readonly-dir", &["fresh"]),
    ("sidecars/s5-foreign-wal", &["fresh"]),
    ("sidecars/s6-wal-without-shm", &["writable", "readonly_dir"]),
    ("sidecars/s7-readonly-shm-uri", &["l4", "s1"]),
    ("schema/k1-add-column", &["kept"]),
    ("schema/k2-drop-selected-column", &["kept"]),
    ("schema/k3-table-missing", &["fresh"]),
    ("busy/b1-exclusive-writer", &["fresh"]),
    ("immutable/i1-copy-with-wal", &["copy-immutable", "copy-ro"]),
    (
        "immutable/i2-copy-truncated",
        &["copy-immutable", "copy-ro"],
    ),
];

/// The adversarial cases: recorded only, never a correctness reference.
const ADVERSARIAL: &[&str] = &[
    "replace/r2-rename-swap-stale-sidecars",
    "sidecars/s5-foreign-wal",
];

const SQLITE: &str = "sqlite";

fn case_path(case: &str) -> String {
    format!("{SQLITE}/{case}")
}

fn record_dir() -> Option<PathBuf> {
    std::env::var_os("SWARMALADE_S8_RECORD").map(PathBuf::from)
}

fn instances(case: &str) -> &'static [&'static str] {
    CASES
        .iter()
        .find(|(c, _)| *c == case)
        .unwrap_or_else(|| panic!("{case}: not in CASES"))
        .1
}

/// Runs an instance and compares each step's observations with the fixture
/// (or, in record mode, writes them out). `None` when skipped as root.
fn run_checked(case: &str, inst: &str) -> Option<(Vec<Step>, usize)> {
    let path = case_path(case);
    let (observed, checks) = match engine::run(&path, inst) {
        Outcome::Ran(s, n) => (s, n),
        Outcome::Skipped => return None,
    };
    if let Some(dir) = record_dir() {
        let out = dir.join(&path);
        fs::create_dir_all(&out).unwrap();
        let text: String = observed.iter().map(|s| s.to_line() + "\n").collect();
        // Several live tests may record the same instance: write, then rename.
        let tmp = tempfile::NamedTempFile::new_in(&out).unwrap();
        fs::write(tmp.path(), text).unwrap();
        tmp.persist(out.join(format!("steps.{inst}.jsonl")))
            .unwrap();
    } else {
        let fixture = load(&path, inst);
        for (f, o) in fixture.iter().zip(&observed) {
            assert_eq!(f.obs, o.obs, "{case} {inst} seq {}", f.seq);
        }
    }
    check_verdicts(case, inst, &observed);
    Some((observed, checks))
}

/// DR-READ's allowlist for a gated run: every read is `current`, `pinned`
/// or `err`, except in an adversarial case (recorded only) and on the read
/// the design flags `unchecked_stale`, which must read `stale`.
fn check_verdicts(case: &str, inst: &str, steps: &[Step]) {
    let adversarial = ADVERSARIAL.contains(&case);
    for s in reads(steps) {
        let v = obs(s).verdict;
        let at = format!("{case} {inst} seq {}", s.seq);
        if s.expect.as_ref().is_some_and(|e| e.unchecked_stale) {
            assert!(!adversarial, "{at}: a flagged read in an adversarial case");
            assert_eq!(v, Some(Verdict::Stale), "{at}: the flagged unchecked read");
        } else if !adversarial {
            assert!(
                matches!(v, Some(Verdict::Current | Verdict::Pinned | Verdict::Err)),
                "{at}: verdict {v:?} outside the allowlist"
            );
        }
    }
}

/// The README's dedicated `<key>: <why>` line, outside any fenced block
/// (so never a `facts` value).
fn explanation(readme: &str, key: &str) -> Option<String> {
    let mut fenced = false;
    for line in readme.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced
            && let Some(why) = line.strip_prefix(&format!("{key}: "))
            && !why.trim().is_empty()
        {
            return Some(why.trim().to_owned());
        }
    }
    None
}

fn reads(steps: &[Step]) -> Vec<&Step> {
    steps
        .iter()
        .filter(|s| matches!(s.op, Op::Reader(ReaderOp::Read)))
        .collect()
}

fn obs(s: &Step) -> &Obs {
    s.obs
        .as_ref()
        .unwrap_or_else(|| panic!("seq {}: no obs", s.seq))
}

// ---- the writer child and the benchmark (ignored; env-gated) ----

#[test]
#[ignore]
fn s8_writer_child() {
    if std::env::var_os(writer::CHILD_ENV).is_none() {
        return;
    }
    writer::serve();
}

/// DR-LIFETIME (U5): the elapsed cost of a kept poll (identity check, then
/// one read transaction) against a fresh poll (open, zero busy timeout, the
/// same read, close), 1000 each on a ~500-row db with a live idle writer.
/// The only code that reads `Instant`; it asserts nothing about timing.
#[test]
#[ignore]
fn s8_poll_cost() {
    use std::os::unix::fs::MetadataExt;
    use std::rc::Rc;
    use std::time::Instant;
    let Some(dir) = record_dir() else { return };
    let root = engine::instance_root();
    let db = root.path().join("s8.db");
    let mut w = writer::WriterGuard::spawn(root.path());
    for cmd in [
        format!("open autockpt=off path={}", db.display()),
        "schema gen=1 table=1".to_owned(),
        "insert from=1 to=500 blob=32".to_owned(),
    ] {
        assert!(matches!(w.send(&cmd), writer::Reply::Ok(_)), "{cmd}");
    }
    let u = engine::uri(&db, UriKind::Ro);
    let want: (i64, Vec<i64>) = (1, (1..=500).collect());
    let n = 1000;
    let ident = |p: &std::path::Path| {
        let m = fs::metadata(p).unwrap();
        (m.dev(), m.ino())
    };
    // Code-only panics (ERR-2): a rusqlite error's message is never printed.
    let open = |u: &str| {
        engine::open_reader(u).unwrap_or_else(|e| panic!("open: {:?}", engine::codes(&e)))
    };
    let kept = Rc::new(open(&u));
    let kept_probe = Rc::downgrade(&kept);
    let id0 = ident(&db);
    let mut kept_t = Vec::with_capacity(n);
    let mut kept_r = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        let same = ident(&db) == id0;
        let r = engine::read(&kept, false).ok();
        kept_t.push(t.elapsed().as_nanos());
        kept_r.push((same, r));
    }
    // DR-LIFETIME: fresh polls must be the only reader in this process.
    drop(kept);
    assert!(kept_probe.upgrade().is_none(), "kept reader still open");
    let mut fresh_t = Vec::with_capacity(n);
    let mut fresh_r = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        let c = open(&u);
        let r = engine::read(&c, false).ok();
        drop(c);
        fresh_t.push(t.elapsed().as_nanos());
        fresh_r.push(r);
    }
    w.exit();
    assert!(kept_r.iter().all(|(s, r)| *s && r.as_ref() == Some(&want)));
    assert!(fresh_r.iter().all(|r| r.as_ref() == Some(&want)));
    let stats = |v: &mut Vec<u128>| {
        v.sort_unstable();
        (v[v.len() / 2], v[v.len() * 95 / 100])
    };
    let (km, kp) = stats(&mut kept_t);
    let (fm, fp) = stats(&mut fresh_t);
    let text = format!(
        "polls={n} rows=500\nkept median_us={:.1} p95_us={:.1}\nfresh median_us={:.1} p95_us={:.1}\nratio_median={:.2}\n",
        km as f64 / 1e3,
        kp as f64 / 1e3,
        fm as f64 / 1e3,
        fp as f64 / 1e3,
        fm as f64 / km as f64
    );
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("poll_cost.txt"), text).unwrap();
}

// ---- live tests ----

/// RO-2 (DR-FOOTPRINT, measured effects only): every instance, s7 included,
/// reproduces its recorded observations step by step.
#[test]
fn ro_2_reader_footprint_matches_fixture() {
    for (case, insts) in CASES {
        for inst in *insts {
            run_checked(case, inst);
        }
    }
}

/// RO-7 (DR-REOPEN): with a quiescent precondition, a kept connection left
/// without the identity check reads `stale`, and the policy (check, discard,
/// reopen) reads `current`; a missing path is `Unavailable(db_missing)`, a
/// recreated one opens the new generation. r2 runs but is adversarial.
#[test]
fn ro_7_reopen_policy_matches_generations() {
    for case in [
        "replace/r1-rename-swap-quiescent",
        "replace/r3-delete-recreate",
        "replace/r4-delete-only",
        "replace/r2-rename-swap-stale-sidecars",
    ] {
        for inst in instances(case) {
            let Some((steps, _)) = run_checked(case, inst) else {
                continue;
            };
            if ADVERSARIAL.contains(&case) {
                continue;
            }
            let mut reopened = false;
            for (i, s) in steps.iter().enumerate() {
                let o = obs_or_default(s);
                match &s.op {
                    Op::Reader(ReaderOp::IdentityCheck) => match o.identity.unwrap() {
                        Identity::Replaced => {
                            // The unchecked read just before the check is stale.
                            let prev = steps[..i]
                                .iter()
                                .rev()
                                .find(|p| matches!(p.op, Op::Reader(ReaderOp::Read)))
                                .unwrap();
                            assert_eq!(obs(prev).verdict, Some(Verdict::Stale), "{case} {inst}");
                            assert!(
                                prev.expect.as_ref().is_some_and(|e| e.unchecked_stale),
                                "{case} {inst}: the unchecked read is flagged"
                            );
                        }
                        Identity::Missing => {
                            assert_eq!(o.unavailable.as_deref(), Some("db_missing"))
                        }
                        Identity::Same => {}
                    },
                    Op::Reader(ReaderOp::Reopen) => reopened = true,
                    Op::Reader(ReaderOp::Read) if reopened || *inst == "fresh" => {
                        if o.verdict != Some(Verdict::Err) {
                            assert_eq!(
                                o.verdict,
                                Some(Verdict::Current),
                                "{case} {inst} {}",
                                s.seq
                            );
                        }
                    }
                    Op::Reader(ReaderOp::Open { .. }) if o.rc.is_some() => {
                        assert_eq!(
                            o.unavailable.as_deref(),
                            Some("db_missing"),
                            "{case} {inst}"
                        );
                    }
                    _ => {}
                }
            }
            if *inst == "kept" {
                let last = *reads(&steps).last().unwrap();
                if case != "replace/r4-delete-only" {
                    assert!(reopened, "{case}: reopened");
                    assert_eq!(obs(last).verdict, Some(Verdict::Current), "{case}");
                }
            }
        }
    }
    // Outside the replace family the check always reports `same`.
    for (case, insts) in CASES {
        if case.starts_with("replace/") {
            continue;
        }
        for inst in *insts {
            for s in load(&case_path(case), inst) {
                if let Some(id) = s.obs.as_ref().and_then(|o| o.identity) {
                    assert_eq!(id, Identity::Same, "{case} {inst} seq {}", s.seq);
                }
            }
        }
    }
}

fn obs_or_default(s: &Step) -> Obs {
    s.obs.clone().unwrap_or_default()
}

/// RO-7 (c5): reads inside an open read transaction stay `pinned` after new
/// commits; TRUNCATE is busy while the transaction holds the WAL, free once
/// it ends (WAL `zero`), and the next transaction reads `current`.
#[test]
fn ro_7_read_txn_pins_wal() {
    let Some((steps, _)) = run_checked("checkpoint/c5-read-txn-pins-wal", "kept") else {
        return;
    };
    let mut ended = false;
    let mut ckpts = Vec::new();
    for s in &steps {
        let o = obs_or_default(s);
        match &s.op {
            Op::Reader(ReaderOp::EndRead) => ended = true,
            Op::Reader(ReaderOp::Read) => {
                let want = if s.expect.as_ref().unwrap().snapshot == Some(Snapshot::Pinned) {
                    Verdict::Pinned
                } else {
                    Verdict::Current
                };
                assert_eq!(o.verdict, Some(want), "seq {}", s.seq);
            }
            Op::Writer(WriterOp::Checkpoint { .. }) => {
                let busy = o.ckpt.unwrap()[0];
                ckpts.push((ended, busy));
                if ended {
                    let wal = &o.files.as_ref().unwrap()[&Role::new("wal")];
                    assert_eq!(wal.len, Some(LenClass::Zero), "seq {}", s.seq);
                }
            }
            _ => {}
        }
    }
    assert_eq!(ckpts, vec![(false, 1), (true, 0)]);
}

/// RO-7 (DR-CKPT): each checkpoint mode's busy flag matches the design for
/// a reader in a read transaction, an idle reader and no reader, and the
/// next read is `pinned` inside the transaction, `current` outside.
#[test]
fn ro_7_checkpoint_modes_match_fixture() {
    for case in [
        "checkpoint/c1-passive",
        "checkpoint/c2-full",
        "checkpoint/c3-restart",
        "checkpoint/c4-truncate",
    ] {
        for inst in instances(case) {
            let Some((steps, _)) = run_checked(case, inst) else {
                continue;
            };
            let mut seen = false;
            for s in &steps {
                let o = obs_or_default(s);
                if let Op::Writer(WriterOp::Checkpoint { .. }) = s.op {
                    let want = s.expect.as_ref().and_then(|e| e.ckpt_busy).unwrap();
                    assert_eq!(o.ckpt.unwrap()[0], want, "{case} {inst}");
                    seen = true;
                }
                if matches!(s.op, Op::Reader(ReaderOp::Read)) {
                    assert!(
                        matches!(o.verdict, Some(Verdict::Current | Verdict::Pinned)),
                        "{case} {inst} seq {}",
                        s.seq
                    );
                }
            }
            assert!(seen, "{case} {inst}");
        }
    }
}

/// RO-1 (DR-IMMUTABLE): `immutable=1` on a copy ignores its WAL and reads
/// only the checkpointed ids 1–3 (i1); `mode=ro` on the same copy reads
/// 1–6; after a final TRUNCATE both read 1–6 (i2).
#[test]
fn ro_1_immutable_copy_ignores_wal() {
    for (case, imm) in [
        ("immutable/i1-copy-with-wal", vec![1, 2, 3]),
        ("immutable/i2-copy-truncated", vec![1, 2, 3, 4, 5, 6]),
    ] {
        for inst in instances(case) {
            let (steps, _) = run_checked(case, inst).unwrap();
            let r = reads(&steps);
            assert_eq!(r.len(), 1);
            let o = obs(r[0]);
            let want = if *inst == "copy-immutable" {
                imm.clone()
            } else {
                vec![1, 2, 3, 4, 5, 6]
            };
            assert_eq!(o.ids.as_ref(), Some(&want), "{case} {inst}");
            assert_eq!(o.verdict, Some(Verdict::Current), "{case} {inst}");
        }
    }
}

/// RO-7: every instance asserts at least one positive precondition, and all
/// of them hold (they also run inline in every live test).
#[test]
fn ro_7_preconditions_hold() {
    for (case, insts) in CASES {
        for inst in *insts {
            if let Some((_, checks)) = run_checked(case, inst) {
                assert!(checks > 0, "{case} {inst}: no precondition checked");
            }
        }
    }
}

/// U1: the bundled SQLite is the version the fixtures record.
#[test]
fn ro_7_bundled_sqlite_version_matches_fixture() {
    assert_eq!(rusqlite::version(), "3.55.0");
    let readme = fs::read_to_string("tests/fixtures/sqlite/README.md").unwrap();
    assert!(readme.contains("SQLite 3.55.0"));
}

/// RO-2 (PD44, s7): each s7 instance is its `mode=ro` sequence (the
/// `fresh` instance of l4 or s1) with only the reader URI changed to
/// `readonly_shm=1`. The recorded difference: with `-shm` absent, `mode=ro`
/// creates `-shm` and an empty `-wal` and reads `current`; `readonly_shm=1`
/// creates no `-shm`, still creates the empty `-wal`, and fails
/// `db_cantopen`.
#[test]
fn ro_2_readonly_shm_footprint_against_mode_ro() {
    let created = |steps: &[Step]| -> BTreeMap<String, Option<LenClass>> {
        steps
            .iter()
            .filter(|s| matches!(s.op, Op::Reader(_)))
            .filter_map(|s| s.obs.as_ref()?.files.as_ref())
            .flatten()
            .filter(|(_, f)| f.id == IdClass::Created)
            .map(|(r, f)| (r.as_str().to_owned(), f.len))
            .collect()
    };
    for (s7, base) in [
        ("l4", "lifecycle/l4-close-no-reader"),
        ("s1", "sidecars/s1-missing-sidecars-writable-dir"),
    ] {
        let Some((ro_shm, _)) = run_checked("sidecars/s7-readonly-shm-uri", s7) else {
            continue;
        };
        let Some((ro, _)) = run_checked(base, "fresh") else {
            continue;
        };
        assert_eq!(ro_shm.len(), ro.len(), "{s7}: step count");
        let mut opened = false;
        for (a, b) in ro_shm.iter().zip(&ro) {
            let mut op = a.op.clone();
            if let Op::Reader(ReaderOp::Open { uri, .. }) = &mut op {
                assert_eq!(*uri, UriKind::RoReadonlyShm, "{s7} seq {}", a.seq);
                *uri = UriKind::Ro;
                opened = true;
            }
            assert_eq!(
                (a.seq, &op, &a.pre, &a.expect),
                (b.seq, &b.op, &b.pre, &b.expect)
            );
            if !opened {
                assert_eq!(a.obs, b.obs, "{s7} seq {}: before the open", a.seq);
            }
        }
        assert!(opened, "{s7}: a reader open");
        let zero = Some(LenClass::Zero);
        assert_eq!(
            created(&ro),
            BTreeMap::from([
                ("shm".to_owned(), Some(LenClass::Nonzero)),
                ("wal".to_owned(), zero)
            ]),
            "{base} fresh"
        );
        assert_eq!(
            created(&ro_shm),
            BTreeMap::from([("wal".to_owned(), zero)]),
            "s7 {s7}: no -shm, -wal still created"
        );
        let (r, rs) = (reads(&ro), reads(&ro_shm));
        assert_eq!(r.len(), 1);
        assert_eq!(rs.len(), 1);
        assert_eq!(obs(r[0]).verdict, Some(Verdict::Current), "{base} fresh");
        assert_eq!(obs(rs[0]).verdict, Some(Verdict::Err), "s7 {s7}");
        assert_eq!(
            obs(rs[0]).unavailable.as_deref(),
            Some("db_cantopen"),
            "s7 {s7}"
        );
    }
}

/// RO-2 (DR-FOOTPRINT): the recorded file modes do not depend on the
/// umask. The footprint test re-runs in a child under umask 077 and 002.
#[test]
fn ro_2_recorded_modes_independent_of_umask() {
    if record_dir().is_some() {
        return;
    }
    let exe = std::env::current_exe().unwrap();
    for mask in ["077", "002"] {
        let out = std::process::Command::new("sh")
            .args([
                "-c",
                "umask \"$1\" && exec \"$2\" --exact ro_2_reader_footprint_matches_fixture --test-threads=1",
                "sh",
                mask,
            ])
            .arg(&exe)
            .env_remove("SWARMALADE_S8_RECORD")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "umask {mask}: {text}");
        assert!(text.contains("1 passed"), "umask {mask}: {text}");
    }
}

/// DR-READ (RO-7): a gated run rejects a `stale` or `foreign` read outside
/// the adversarial cases unless the design flags it `unchecked_stale`.
#[test]
#[should_panic(expected = "outside the allowlist")]
fn ro_7_unflagged_stale_read_fails() {
    let line = r#"{"seq":1,"actor":"reader","op":"read","expect":{"gen":2,"ids":[1]},"obs":{"gen":1,"ids":[1],"verdict":"stale"}}"#;
    check_verdicts(
        "replace/r1-rename-swap-quiescent",
        "kept",
        &[Step::parse(line).unwrap()],
    );
}

/// DR-READ (RO-7): a flagged read must observe `stale`.
#[test]
#[should_panic(expected = "the flagged unchecked read")]
fn ro_7_flagged_read_must_be_stale() {
    let line = r#"{"seq":1,"actor":"reader","op":"read","expect":{"gen":2,"ids":[1],"unchecked_stale":true},"obs":{"gen":2,"ids":[1],"verdict":"current"}}"#;
    check_verdicts(
        "replace/r1-rename-swap-quiescent",
        "kept",
        &[Step::parse(line).unwrap()],
    );
}

fn script(lines: &[&str]) -> Vec<Step> {
    lines.iter().map(|l| Step::parse(l).unwrap()).collect()
}

const W_OPEN: &str = r#"{"seq":1,"actor":"writer","op":{"open":{"autockpt":"off"}}}"#;
const W_SCHEMA: &str = r#"{"seq":2,"actor":"writer","op":{"schema":{"gen":1,"table":true}}}"#;

/// DR-CKPT (RO-7): a writer step's `expect.ckpt_busy` is compared with the
/// checkpoint triple in every case, not only in c1 to c4.
#[test]
#[should_panic(expected = "expect.ckpt_busy")]
fn ro_7_writer_ckpt_busy_mismatch_fails() {
    engine::run_steps(
        "synthetic",
        &script(&[
            W_OPEN,
            W_SCHEMA,
            r#"{"seq":3,"actor":"writer","op":{"checkpoint":{"mode":"TRUNCATE"}},"expect":{"ckpt_busy":1}}"#,
        ]),
    );
}

/// RO-7: a writer step's `expect.cols` is compared with the writer's reply.
#[test]
#[should_panic(expected = "expect.cols")]
fn ro_7_writer_cols_mismatch_fails() {
    engine::run_steps(
        "synthetic",
        &script(&[
            W_OPEN,
            W_SCHEMA,
            r#"{"seq":3,"actor":"writer","op":{"alter":{"variant":"add_column"}},"expect":{"cols":5}}"#,
        ]),
    );
}

/// RO-7: a writer step's `expect.locking` is compared with the writer's
/// reply.
#[test]
#[should_panic(expected = "expect.locking")]
fn ro_7_writer_locking_mismatch_fails() {
    engine::run_steps(
        "synthetic",
        &script(&[
            W_OPEN,
            r#"{"seq":2,"actor":"writer","op":{"locking":{"mode":"exclusive"}},"expect":{"locking":"normal"}}"#,
        ]),
    );
}

/// RO-7: every writer step is designed to succeed, so a writer SQLite
/// failure (here an insert before the table exists) fails the step.
#[test]
#[should_panic(expected = "writer failed with rc ERROR")]
fn ro_7_writer_rc_fails_step() {
    engine::run_steps(
        "synthetic",
        &script(&[
            W_OPEN,
            r#"{"seq":2,"actor":"writer","op":{"insert":{"from":1,"to":1,"blob":1}}}"#,
        ]),
    );
}

/// RO-1: the read-write child writer opens only paths inside its own
/// instance root, itself under the temp directory: an outside path, a path
/// in another tempdir, or a `.` or `..` component is refused before SQLite
/// sees it.
#[test]
fn ro_1_writer_child_refuses_paths_outside_tempdir() {
    use std::path::Path;
    let root = engine::instance_root();
    let other = engine::instance_root();
    let sub = root.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let ok = root.path().join("s8.db");
    let dotdot = sub.join("..").join("s8-dotdot.db");
    let dot = PathBuf::from(format!("{}/./s8-dot.db", sub.display()));
    let trailing_dot = PathBuf::from(format!("{}/.", sub.display()));
    let foreign = other.path().join("s8.db");
    let outside = Path::new("/nonexistent-s8-root/s8.db");
    let allowed = |p: &Path| writer::path_allowed(p, root.path());
    assert!(allowed(&ok));
    assert!(allowed(&sub.join("s8.db")));
    assert!(!allowed(&dotdot));
    assert!(!allowed(&dot));
    assert!(!allowed(&trailing_dot));
    assert!(!allowed(&foreign));
    assert!(writer::path_allowed(&foreign, other.path()));
    assert!(!allowed(outside));
    assert!(!allowed(Path::new("s8.db")));
    let mut w = writer::WriterGuard::spawn(root.path());
    for p in [outside, dotdot.as_path(), dot.as_path(), foreign.as_path()] {
        let cmd = format!("open autockpt=off path={}", p.display());
        assert!(matches!(w.send(&cmd), writer::Reply::Refused), "{cmd}");
    }
    assert!(matches!(
        w.send("open autockpt=off"),
        writer::Reply::Refused
    ));
    assert!(!root.path().join("s8-dotdot.db").exists());
    assert!(!sub.join("s8-dot.db").exists());
    assert!(!foreign.exists());
    let cmd = format!("open autockpt=off path={}", ok.display());
    assert!(matches!(w.send(&cmd), writer::Reply::Ok(_)));
    w.exit();
}

/// RO-1: a writer child started without `ROOT_ENV` has no instance root
/// and refuses every `open`, even a path `path_allowed` accepts under a
/// real instance root; no database file is created.
#[test]
fn ro_1_writer_child_refuses_without_root() {
    let root = engine::instance_root();
    let db = root.path().join("s8.db");
    assert!(writer::path_allowed(&db, root.path()));
    let mut w = writer::WriterGuard::spawn_without_root();
    let cmd = format!("open autockpt=off path={}", db.display());
    assert!(matches!(w.send(&cmd), writer::Reply::Refused), "{cmd}");
    assert!(!db.exists());
    // SIGKILL and reap, as the guard's drop would.
    w.kill();
    assert!(!db.exists());
}

/// RO-1: a symlink at the database path is refused even when its target
/// is a file inside the instance root; the target is left untouched and no
/// sidecar appears.
#[test]
fn ro_1_writer_child_refuses_symlinked_db() {
    let root = engine::instance_root();
    let target = root.path().join("s8-target.db");
    fs::write(&target, b"").unwrap();
    let link = root.path().join("s8.db");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert!(writer::path_allowed(&target, root.path()));
    assert!(!writer::path_allowed(&link, root.path()));
    let mut w = writer::WriterGuard::spawn(root.path());
    let cmd = format!("open autockpt=off path={}", link.display());
    assert!(matches!(w.send(&cmd), writer::Reply::Refused), "{cmd}");
    w.exit();
    assert_eq!(fs::metadata(&target).unwrap().len(), 0);
    for side in [
        "s8.db-wal",
        "s8.db-shm",
        "s8-target.db-wal",
        "s8-target.db-shm",
    ] {
        assert!(!root.path().join(side).exists(), "{side}");
    }
}

/// RO-1: the instance root is canonical, so a temp directory spelled with
/// `/./` or a trailing `/.` (a raw `TMPDIR`) cannot make every writer path
/// fail the raw-dot check. Pure: the dotted spelling is built from an
/// existing root, the process environment is not changed.
#[test]
fn ro_1_instance_root_is_canonical() {
    let root = engine::instance_root();
    assert_eq!(root.path(), root.path().canonicalize().unwrap());
    let parent = root.path().parent().unwrap();
    let name = root.path().file_name().unwrap().to_str().unwrap();
    for raw in [
        PathBuf::from(format!("{}/./{name}", parent.display())),
        PathBuf::from(format!("{}/{name}/.", parent.display())),
    ] {
        assert!(!writer::path_allowed(&raw.join("s8.db"), &raw), "{raw:?}");
        let canon = engine::canonical_root(&raw);
        assert_eq!(canon, root.path());
        assert!(writer::path_allowed(&canon.join("s8.db"), &canon));
    }
}

/// RO-1: every instance root is created `0700`, so no umask (002
/// included) leaves it group- or world-writable.
#[test]
fn ro_1_instance_root_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let root = engine::instance_root();
    let mode = fs::metadata(root.path()).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode, 0o700, "instance root mode {mode:o}");
}

/// RO-2: the instance path guard rejects a `..` component, which the
/// lexical `starts_with` alone lets through.
#[test]
fn ro_2_path_guard_rejects_parent_components() {
    let root = std::path::Path::new("/home/dev/s8-root");
    assert!(engine::inside(root, &root.join("live/s8.db")));
    assert!(!engine::inside(root, &root.join("live/../../escape")));
    assert!(!engine::inside(
        root,
        std::path::Path::new("/home/dev/other")
    ));
}

// ---- offline tests ----

/// SRC-5 / D55 (DR-MAP): every row of the plan's ordered table, through
/// the extended code, the rusqlite error shape and `engine::codes`,
/// unelicited codes included. The first matching row wins.
#[test]
fn src_5_d55_dr_map_rows_match_plan_table() {
    use Phase::*;
    use rusqlite::ffi;
    const ALL: [Phase; 3] = [Open, Prepare, Step];
    // (extended code, phases, path_exists, reason)
    let rows: &[(i32, &[Phase], bool, &str)] = &[
        // 1: CANTOPEN, path absent (any extended code, any phase).
        (14, &ALL, false, "db_missing"),
        (526, &ALL, false, "db_missing"), // CANTOPEN_ISDIR
        // 2: CANTOPEN.
        (14, &ALL, true, "db_cantopen"),
        (1038, &ALL, true, "db_cantopen"), // CANTOPEN_CONVPATH
        // 3: BUSY or LOCKED, any extended code.
        (5, &ALL, true, "db_busy"),
        (261, &ALL, true, "db_busy"), // BUSY_RECOVERY
        (517, &ALL, true, "db_busy"), // BUSY_SNAPSHOT
        (773, &ALL, true, "db_busy"), // BUSY_TIMEOUT
        (6, &ALL, true, "db_busy"),   // LOCKED
        (262, &ALL, true, "db_busy"), // LOCKED_SHAREDCACHE
        (518, &ALL, true, "db_busy"), // LOCKED_VTAB
        (5, &ALL, false, "db_busy"),
        // 4: READONLY, any extended code.
        (8, &ALL, true, "db_readonly"),
        (264, &ALL, true, "db_readonly"),  // READONLY_RECOVERY
        (520, &ALL, true, "db_readonly"),  // READONLY_CANTLOCK
        (776, &ALL, true, "db_readonly"),  // READONLY_ROLLBACK
        (1032, &ALL, true, "db_readonly"), // READONLY_DBMOVED
        (1288, &ALL, true, "db_readonly"), // READONLY_CANTINIT
        (1544, &ALL, true, "db_readonly"), // READONLY_DIRECTORY
        // 5: CORRUPT.
        (11, &ALL, true, "db_corrupt"),
        (523, &ALL, true, "db_corrupt"), // CORRUPT_SEQUENCE
        (779, &ALL, true, "db_corrupt"), // CORRUPT_INDEX
        // 6: NOTADB.
        (26, &ALL, true, "db_notadb"),
        // 7: SCHEMA at any phase, or ERROR at prepare.
        (17, &ALL, true, "schema_mismatch"),
        (1, &[Prepare], true, "schema_mismatch"),
        (513, &[Prepare], true, "schema_mismatch"), // ERROR_RETRY
        // 8: IOERR (any extended code), PROTOCOL, NOMEM.
        (10, &ALL, true, "db_io"),
        (266, &ALL, true, "db_io"),  // IOERR_READ
        (522, &ALL, true, "db_io"),  // IOERR_SHORT_READ
        (4618, &ALL, true, "db_io"), // IOERR_SHMOPEN
        (5386, &ALL, true, "db_io"), // IOERR_SHMMAP
        (15, &ALL, true, "db_io"),   // PROTOCOL
        (7, &ALL, true, "db_io"),    // NOMEM
        // 9: anything else, ERROR at step (and open) included.
        (1, &[Open, Step], true, "db_other"),
        (257, &[Step], true, "db_other"), // ERROR_MISSING_COLLSEQ
        (3, &ALL, true, "db_other"),      // PERM
        (4, &ALL, true, "db_other"),      // ABORT
        (9, &ALL, true, "db_other"),      // INTERRUPT
        (13, &ALL, true, "db_other"),     // FULL
        (18, &ALL, true, "db_other"),     // TOOBIG
        (21, &ALL, true, "db_other"),     // MISUSE
    ];
    let mut hit = BTreeSet::new();
    for &(x, phases, exists, want) in rows {
        for &phase in phases {
            for e in [
                rusqlite::Error::SqliteFailure(ffi::Error::new(x), None),
                rusqlite::Error::SqlInputError {
                    error: ffi::Error::new(x),
                    msg: "demo: synthetic".to_owned(),
                    sql: "demo: synthetic".to_owned(),
                    offset: 0,
                },
            ] {
                let (rc, xrc) = engine::codes(&e);
                assert_eq!(xrc, x);
                assert_eq!(rc, rules::rc_name(x & 0xff));
                let got = rules::unavailable(&rc, phase, exists);
                assert_eq!(got, want, "xrc {x} {phase:?} path_exists={exists}");
            }
            hit.insert(want);
        }
    }
    // The non-SQLite rusqlite error.
    let (rc, xrc) = engine::codes(&rusqlite::Error::InvalidQuery);
    assert_eq!((rc.as_str(), xrc), ("NON_SQLITE", 0));
    for phase in ALL {
        for exists in [true, false] {
            assert_eq!(rules::unavailable(&rc, phase, exists), "db_other");
        }
    }
    let all: BTreeSet<&str> = rules::REASONS.iter().copied().collect();
    assert_eq!(hit, all, "every reason has a row");
}

/// SRC-5 (DR-MAP): every recorded reader failure maps to exactly one reason,
/// recomputed from (code, phase, `pre.path_exists`); its extended code
/// belongs to its primary code; a `db_other` is explained by a dedicated
/// `db_other: <why>` line of the case README, outside its `facts` block.
#[test]
fn src_5_sqlite_reader_failures_map_to_one_reason() {
    let mut n = 0;
    for (case, insts) in CASES {
        let path = case_path(case);
        let readme = fs::read_to_string(format!("tests/fixtures/{path}/README.md")).unwrap();
        for inst in *insts {
            for s in load(&path, inst) {
                let Some(o) = &s.obs else { continue };
                let Some(rc) = &o.rc else { continue };
                if !matches!(s.op, Op::Reader(_)) {
                    continue;
                }
                let at = format!("{case} {inst} seq {}", s.seq);
                let xrc = o.xrc.unwrap();
                if rc != "NON_SQLITE" {
                    assert_eq!(rules::rc_name(xrc & 0xff), rc, "{at}");
                }
                let exists = s
                    .pre
                    .as_ref()
                    .and_then(|p| p.path_exists)
                    .unwrap_or_else(|| panic!("{at}: a failing step states pre.path_exists"));
                let want = rules::unavailable(rc, o.phase.unwrap(), exists);
                assert!(rules::REASONS.contains(&want));
                assert_eq!(o.unavailable.as_deref(), Some(want), "{at}");
                if want == "db_other" {
                    assert!(
                        explanation(&readme, "db_other").is_some(),
                        "{at}: db_other unexplained"
                    );
                }
                n += 1;
            }
        }
    }
    assert!(n > 0);
}

fn behaviour_table() -> Vec<Vec<String>> {
    let text = fs::read_to_string("tests/fixtures/sqlite/README.md").unwrap();
    let mut inside = false;
    let mut rows = Vec::new();
    for line in text.lines() {
        if line.starts_with("## ") {
            inside = line == "## Behaviour table";
            continue;
        }
        if inside && line.starts_with("| `") {
            rows.push(
                line.trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().trim_matches('`').to_owned())
                    .collect(),
            );
        }
    }
    rows
}

/// HYG-3: the inventory equals `CASES` both ways; every line deserializes
/// into the typed schema, `seq` increases, no step holds a path; the README
/// facts match the steps, and the family behaviour table matches the facts
/// row by row.
#[test]
fn hyg_3_sqlite_fixtures_consistent() {
    let found: BTreeSet<String> = common::sqlite_cases().into_iter().collect();
    let listed: BTreeSet<String> = CASES.iter().map(|(c, _)| case_path(c)).collect();
    assert_eq!(found, listed);
    let table = behaviour_table();
    let mut row = 0;
    for (case, insts) in CASES {
        let path = case_path(case);
        let facts = common::facts(&path);
        let mut want = Vec::new();
        let on_disk: BTreeSet<String> = common::sqlite_instances(&path).into_iter().collect();
        let listed: BTreeSet<String> = insts.iter().map(|i| i.to_string()).collect();
        assert_eq!(on_disk, listed, "{path}: steps.*.jsonl against CASES");
        for inst in *insts {
            let text =
                fs::read_to_string(format!("tests/fixtures/{path}/steps.{inst}.jsonl")).unwrap();
            for line in text.lines() {
                for bad in ["/tmp", "/var/", "/private", "/Users/", "/home/", "s8.db"] {
                    assert!(!line.contains(bad), "{path} {inst}: a path in {line}");
                }
            }
            let steps = load(&path, inst);
            let mut last = 0;
            for s in &steps {
                assert!(s.seq > last, "{path} {inst}: seq");
                last = s.seq;
                assert_eq!(Step::parse(&s.to_line()).unwrap(), *s);
            }
            let f = rules::facts(inst, &steps);
            let r = &table[row];
            row += 1;
            let val = |k: &str| {
                let v = &f.iter().find(|(x, _)| x == k).unwrap().1;
                v.strip_prefix(&format!("{inst} ")).unwrap().to_owned()
            };
            assert_eq!(
                r,
                &vec![
                    case.to_string(),
                    inst.to_string(),
                    val("read"),
                    val("footprint"),
                    val("reopen"),
                    val("unavailable"),
                ],
                "behaviour table row {row}"
            );
            want.extend(f);
        }
        let got: Vec<(String, String)> = facts
            .into_iter()
            .filter(|(k, _)| ["read", "footprint", "reopen", "unavailable"].contains(&k.as_str()))
            .collect();
        assert_eq!(got, want, "{path}: facts");
    }
    assert_eq!(row, table.len(), "behaviour table rows");
}
