//! Runs one instance's script in its own tempdir: the writer child, the
//! reader connection, the filesystem steps. Each step's preconditions are
//! asserted, its observations recorded, and its DR-READ verdict and DR-MAP
//! reason computed against the design.

use super::rules::{rc_name, unavailable};
use super::schema::*;
use super::writer::{Reply, WriterGuard};
use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// The database file name inside each instance directory.
const DB_FILE: &str = "s8.db";
pub const PAGE: u64 = 4096;
/// The mode of every instance directory, set explicitly so the recorded
/// modes do not depend on the umask.
const DIR_MODE: u32 = 0o755;

/// An instance root: the tempdir guard (removed on drop) and its canonical
/// path, from which every instance path is built.
pub struct InstanceRoot {
    _dir: tempfile::TempDir,
    path: PathBuf,
}

impl InstanceRoot {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A new instance root, created `0700 & !umask`, so never group- or
/// world-writable: `tempfile`'s default is `0777 & !umask`, group-writable
/// under umask 002.
pub fn instance_root() -> InstanceRoot {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let path = canonical_root(dir.path());
    InstanceRoot { _dir: dir, path }
}

/// The canonical form of a root. `tempfile` joins onto
/// `std::env::temp_dir()` as is, so a `TMPDIR` holding `/./` or ending in
/// `/.` would otherwise put a raw `.` in every instance path, which the
/// writer's `path_allowed` refuses.
pub fn canonical_root(raw: &Path) -> PathBuf {
    raw.canonicalize().unwrap()
}

/// The path guard: `p` lies under `root` and has no `..` component
/// (`starts_with` alone is lexical, so `<root>/../x` would pass it).
pub fn inside(root: &Path, p: &Path) -> bool {
    p.starts_with(root) && !p.components().any(|c| c == Component::ParentDir)
}

/// What a run produced.
pub enum Outcome {
    /// The observed steps (the script with `obs` filled in) and the number
    /// of precondition checks that ran.
    Ran(Vec<Step>, usize),
    /// A read-only directory case run as root: nothing asserted.
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileState {
    exists: bool,
    dev: u64,
    ino: u64,
    len: u64,
    mode: u32,
}

const ABSENT: FileState = FileState {
    exists: false,
    dev: 0,
    ino: 0,
    len: 0,
    mode: 0,
};

/// A committed (generation, ids) state, from the design model.
type State = (i64, Vec<i64>);

struct Reader {
    conn: Connection,
    ident: Option<(u64, u64)>,
    in_txn: bool,
    txn_ok: bool,
    cached: bool,
}

struct Instance {
    writer: Option<WriterGuard>,
    writer_label: Option<Member>,
    writer_connected: bool,
    spawned: u32,
    reader: Option<Reader>,
    last_open: Option<(Conn, UriKind, Role)>,
    last_stat: BTreeMap<Role, FileState>,
    /// Per db role: the states the design committed at that path, in order.
    history: BTreeMap<Role, Vec<State>>,
    current: BTreeMap<Role, State>,
    pending: Vec<i64>,
    writer_role: Role,
    checks: usize,
    root: InstanceRoot,
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.reader = None;
        self.writer = None;
        for d in Dir::ALL {
            let _ = fs::set_permissions(self.dir(d), fs::Permissions::from_mode(DIR_MODE));
        }
    }
}

/// Every role, diffed around each step.
fn tracked() -> Vec<Role> {
    ROLES.iter().map(|r| Role::new(r)).collect()
}

fn file_name(kind: &str) -> String {
    match kind {
        "db" => DB_FILE.to_owned(),
        k => format!("{DB_FILE}-{k}"),
    }
}

/// `%`-encodes every byte outside the unreserved set (and `/`).
pub fn percent_encode(path: &Path) -> String {
    let mut out = String::new();
    for &b in path.as_os_str().as_encoded_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn percent_decode(s: &str) -> PathBuf {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    PathBuf::from(String::from_utf8(out).unwrap())
}

/// The reader URI for `path`.
pub fn uri(path: &Path, kind: UriKind) -> String {
    let q = match kind {
        UriKind::Ro => "mode=ro",
        UriKind::RoReadonlyShm => "mode=ro&readonly_shm=1",
        UriKind::Immutable => "immutable=1",
    };
    format!("file:{}?{q}", percent_encode(path))
}

/// The read-only reader open: `mode=ro` (or `immutable=1`) URI, then a zero
/// busy timeout (`SQLITE_BUSY` at once).
pub fn open_reader(uri: &str) -> rusqlite::Result<Connection> {
    let c = Connection::open_with_flags(
        uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;
    c.busy_timeout(Duration::ZERO)?;
    Ok(c)
}

/// (code, extended code) of a rusqlite error, both shapes; never its strings.
pub fn codes(e: &rusqlite::Error) -> (String, i32) {
    match e {
        rusqlite::Error::SqliteFailure(f, _) | rusqlite::Error::SqlInputError { error: f, .. } => {
            let x: i32 = f.extended_code.into();
            (rc_name(x & 0xff).to_owned(), x)
        }
        _ => ("NON_SQLITE".to_owned(), 0),
    }
}

/// One poll's read: `SELECT gen FROM meta`, then `SELECT id, v FROM t ORDER
/// BY id`, in one read transaction unless one is already open.
pub fn read(conn: &Connection, in_txn: bool) -> Result<State, (Phase, rusqlite::Error)> {
    let step = |e| (Phase::Step, e);
    if !in_txn {
        conn.execute_batch("BEGIN").map_err(step)?;
    }
    let r = (|| {
        let mut s1 = conn
            .prepare_cached("SELECT gen FROM meta")
            .map_err(|e| (Phase::Prepare, e))?;
        let g: i64 = s1.query_row([], |r| r.get(0)).map_err(step)?;
        let mut s2 = conn
            .prepare_cached("SELECT id, v FROM t ORDER BY id")
            .map_err(|e| (Phase::Prepare, e))?;
        let mut rows = s2.query([]).map_err(step)?;
        let mut ids = Vec::new();
        while let Some(row) = rows.next().map_err(step)? {
            ids.push(row.get::<_, i64>(0).map_err(step)?);
            let _v: rusqlite::types::Value = row.get(1).map_err(step)?;
        }
        Ok((g, ids))
    })();
    if !in_txn {
        if r.is_ok() {
            conn.execute_batch("COMMIT").map_err(step)?;
        } else {
            let _ = conn.execute_batch("ROLLBACK");
        }
    }
    r
}

impl Instance {
    fn new() -> Instance {
        let root = instance_root();
        for d in Dir::ALL {
            let p = root.path().join(d.as_str());
            fs::create_dir(&p).unwrap();
            // `create_dir` leaves `0777 & !umask`: pin it.
            fs::set_permissions(&p, fs::Permissions::from_mode(DIR_MODE)).unwrap();
        }
        let mut history = BTreeMap::new();
        for d in Dir::ALL {
            history.insert(Role::of(d, "db"), Vec::new());
        }
        Instance {
            writer: None,
            writer_label: None,
            writer_connected: false,
            spawned: 0,
            reader: None,
            last_open: None,
            last_stat: BTreeMap::new(),
            history,
            current: BTreeMap::new(),
            pending: Vec::new(),
            writer_role: Role::new("db"),
            checks: 0,
            root,
        }
    }

    fn dir(&self, d: Dir) -> PathBuf {
        self.root.path().join(d.as_str())
    }

    /// The path of a role, guarded to stay inside the instance tempdir.
    fn path(&self, r: &Role) -> PathBuf {
        let (d, kind) = r.split();
        let p = if kind == "dir" {
            self.dir(d)
        } else {
            self.dir(d).join(file_name(kind))
        };
        assert!(inside(self.root.path(), &p), "path guard");
        p
    }

    fn state(&self, r: &Role) -> FileState {
        match fs::symlink_metadata(self.path(r)) {
            Ok(m) => FileState {
                exists: true,
                dev: m.dev(),
                ino: m.ino(),
                len: if m.is_dir() { 0 } else { m.len() },
                mode: m.mode() & 0o777,
            },
            Err(_) => ABSENT,
        }
    }

    fn snapshot(&self) -> BTreeMap<Role, FileState> {
        tracked()
            .into_iter()
            .map(|r| (r.clone(), self.state(&r)))
            .collect()
    }

    fn population(&self) -> Vec<Member> {
        let mut p = Vec::new();
        if self.writer_connected {
            p.push(self.writer_label.unwrap());
        }
        if self.reader.is_some() {
            p.push(Member::K);
        }
        p
    }

    fn check(&mut self, ok: bool, what: impl FnOnce() -> String) {
        self.checks += 1;
        assert!(ok, "precondition failed: {}", what());
    }

    fn commit_state(&mut self, s: State) {
        let r = self.writer_role.clone();
        self.history.get_mut(&r).unwrap().push(s.clone());
        self.current.insert(r, s);
    }

    /// Runs one writer command. Every writer step is designed to succeed, so
    /// a SQLite failure or a refusal fails the step.
    fn writer_cmd(&mut self, at: &str, cmd: &str, obs: &mut Obs) {
        let w = self.writer.as_mut().expect("no writer process");
        match w.send(cmd) {
            Reply::Ok(fields) => {
                for (k, v) in fields {
                    match k.as_str() {
                        "ckpt" => {
                            let n: Vec<i64> = v.split(',').map(|x| x.parse().unwrap()).collect();
                            obs.ckpt = Some([n[0], n[1], n[2]]);
                        }
                        "cols" => obs.cols = Some(v.parse().unwrap()),
                        "locking" => obs.locking = Some(v),
                        _ => panic!("writer field {k}"),
                    }
                }
            }
            Reply::Rc(x) => panic!("{at}: writer failed with rc {} ({x})", rc_name(x & 0xff)),
            Reply::Refused => panic!("{at}: writer refused the command"),
        }
    }

    fn writer_op(&mut self, at: &str, op: &WriterOp, obs: &mut Obs) {
        match op {
            WriterOp::Open { autockpt, role } => {
                if self.writer.is_none() {
                    self.writer = Some(WriterGuard::spawn(self.root.path()));
                    self.spawned += 1;
                    self.writer_label = Some(if self.spawned == 1 {
                        Member::W
                    } else {
                        Member::W2
                    });
                }
                self.writer_role = role.clone();
                let a = match autockpt {
                    Autockpt::Off => "off",
                    Autockpt::Default => "default",
                };
                let p = self.path(role);
                let cmd = format!("open autockpt={a} path={}", p.display());
                self.writer_cmd(at, &cmd, obs);
                self.writer_connected = true;
                self.current
                    .entry(role.clone())
                    .or_insert_with(|| (0, Vec::new()));
            }
            WriterOp::Schema { generation, table } => {
                let t = if *table { 1 } else { 0 };
                self.writer_cmd(at, &format!("schema gen={generation} table={t}"), obs);
                let ids = self.current[&self.writer_role].1.clone();
                self.commit_state((*generation, ids));
            }
            WriterOp::Insert { from, to, blob } => {
                self.writer_cmd(at, &format!("insert from={from} to={to} blob={blob}"), obs);
                let (g, mut ids) = self.current[&self.writer_role].clone();
                ids.extend(*from..=*to);
                self.commit_state((g, ids));
            }
            WriterOp::Begin => {
                self.writer_cmd(at, "begin", obs);
            }
            WriterOp::Spill { from, to, blob } => {
                self.writer_cmd(at, &format!("spill from={from} to={to} blob={blob}"), obs);
                self.pending.extend(*from..=*to);
            }
            WriterOp::Commit => {
                self.writer_cmd(at, "commit", obs);
                let (g, mut ids) = self.current[&self.writer_role].clone();
                ids.append(&mut self.pending);
                self.commit_state((g, ids));
            }
            WriterOp::Rollback => {
                self.writer_cmd(at, "rollback", obs);
                self.pending.clear();
            }
            WriterOp::Checkpoint { mode } => {
                let m = serde_json::to_value(mode).unwrap();
                self.writer_cmd(at, &format!("checkpoint mode={}", m.as_str().unwrap()), obs);
            }
            WriterOp::Alter { variant } => {
                let v = serde_json::to_value(variant).unwrap();
                self.writer_cmd(at, &format!("alter variant={}", v.as_str().unwrap()), obs);
            }
            WriterOp::Locking { .. } => {
                self.writer_cmd(at, "locking mode=exclusive", obs);
            }
            WriterOp::Close => {
                self.writer_cmd(at, "close", obs);
                self.writer_connected = false;
            }
            WriterOp::Kill => {
                self.writer.take().expect("no writer").kill();
                self.writer_connected = false;
                self.pending.clear();
            }
            WriterOp::Exit => {
                self.writer.take().expect("no writer").exit();
                self.writer_connected = false;
                self.pending.clear();
            }
        }
    }

    fn fail(obs: &mut Obs, phase: Phase, e: &rusqlite::Error, path_exists: bool) {
        let (rc, xrc) = codes(e);
        obs.unavailable = Some(unavailable(&rc, phase, path_exists).to_owned());
        obs.phase = Some(phase);
        obs.rc = Some(rc);
        obs.xrc = Some(xrc);
    }

    fn reader_open(&mut self, conn: Conn, kind: UriKind, role: &Role, obs: &mut Obs) {
        assert!(self.reader.is_none(), "reader already open");
        let p = self.path(role);
        let u = uri(&p, kind);
        let decoded = percent_decode(u.strip_prefix("file:").unwrap().split('?').next().unwrap());
        assert!(inside(self.root.path(), &decoded), "uri path guard");
        self.last_open = Some((conn, kind, role.clone()));
        let exists = self.state(role).exists;
        match open_reader(&u) {
            Ok(c) => {
                let s = self.state(role);
                self.reader = Some(Reader {
                    conn: c,
                    ident: s.exists.then_some((s.dev, s.ino)),
                    in_txn: false,
                    txn_ok: false,
                    cached: false,
                });
            }
            Err(e) => {
                Self::fail(obs, Phase::Open, &e, exists);
                obs.verdict = None;
            }
        }
    }

    fn reader_op(&mut self, op: &ReaderOp, expect: Option<&Expect>, obs: &mut Obs) {
        match op {
            ReaderOp::Open { conn, uri, role } => self.reader_open(*conn, *uri, role, obs),
            ReaderOp::Reopen => {
                self.reader = None;
                let (c, u, r) = self.last_open.clone().expect("reopen before open");
                self.reader_open(c, u, &r, obs);
            }
            ReaderOp::BeginRead => {
                let rd = self.reader.as_mut().expect("no reader");
                match rd.conn.execute_batch("BEGIN") {
                    Ok(()) => {
                        rd.in_txn = true;
                        rd.txn_ok = true;
                    }
                    Err(e) => Self::fail(obs, Phase::Step, &e, true),
                }
            }
            ReaderOp::EndRead => {
                let rd = self.reader.as_mut().expect("no reader");
                if let Err(e) = rd.conn.execute_batch("COMMIT") {
                    Self::fail(obs, Phase::Step, &e, true);
                }
                rd.in_txn = false;
                rd.txn_ok = false;
            }
            ReaderOp::Read => {
                let role = self.last_open.as_ref().unwrap().2.clone();
                let exists = self.state(&role).exists;
                let exp = expect.expect("a read needs an expect");
                let want: State = (
                    exp.generation.expect("expect.gen"),
                    exp.ids.clone().expect("expect.ids"),
                );
                let rd = self.reader.as_mut().expect("no reader");
                match read(&rd.conn, rd.in_txn) {
                    Ok(got) => {
                        let v = if got == want {
                            match exp.snapshot {
                                Some(Snapshot::Pinned) => Verdict::Pinned,
                                _ => Verdict::Current,
                            }
                        } else if self.history[&role].contains(&got) {
                            Verdict::Stale
                        } else {
                            Verdict::Foreign
                        };
                        if rd.in_txn && got != want {
                            rd.txn_ok = false;
                        }
                        rd.cached = true;
                        obs.generation = Some(got.0);
                        obs.ids = Some(got.1);
                        obs.verdict = Some(v);
                    }
                    Err((phase, e)) => {
                        if rd.in_txn {
                            rd.txn_ok = false;
                        }
                        Self::fail(obs, phase, &e, exists);
                        obs.verdict = Some(Verdict::Err);
                    }
                }
            }
            ReaderOp::Close => {
                assert!(self.reader.take().is_some(), "close without a reader");
            }
            ReaderOp::IdentityCheck => {
                let role = self.last_open.as_ref().unwrap().2.clone();
                let s = self.state(&role);
                let rd = self
                    .reader
                    .as_ref()
                    .expect("identity check without a reader");
                let id = if !s.exists {
                    Identity::Missing
                } else if rd.ident != Some((s.dev, s.ino)) {
                    Identity::Replaced
                } else {
                    Identity::Same
                };
                obs.identity = Some(id);
                match id {
                    Identity::Same => {}
                    Identity::Replaced => self.reader = None,
                    Identity::Missing => {
                        self.reader = None;
                        obs.unavailable = Some("db_missing".to_owned());
                    }
                }
            }
        }
    }

    /// Returns false when the root probe found a writable 0555 directory.
    fn fs_op(&mut self, op: &FsOp, pre: Option<&Pre>, obs: &mut Obs) -> bool {
        match op {
            FsOp::Rename { src, dst } => {
                fs::rename(self.path(src), self.path(dst)).unwrap();
                if let (Some(h), true) = (self.history.get(src).cloned(), dst.split().1 == "db") {
                    self.history.get_mut(dst).unwrap().extend(h);
                }
            }
            FsOp::Unlink { role } => {
                let p = self.path(role);
                if p.exists() {
                    fs::remove_file(p).unwrap();
                }
                // Keep history for stale reads, but a recreated database starts empty.
                self.current.remove(role);
            }
            FsOp::Chmod { role, mode } => {
                let m = u32::from_str_radix(mode, 8).unwrap();
                let p = self.path(role);
                fs::set_permissions(&p, fs::Permissions::from_mode(m)).unwrap();
                if role.split().1 == "dir" && m & 0o200 == 0 {
                    // Root probe: a 0555 directory that still takes a new
                    // file cannot express the read-only case.
                    let probe = p.join("probe");
                    if fs::write(&probe, b"").is_ok() {
                        let _ = fs::remove_file(&probe);
                        return false;
                    }
                }
            }
            FsOp::Copy { src, dst_dir } => {
                for r in src {
                    let (_, kind) = r.split();
                    let to = Role::of(*dst_dir, kind);
                    let from = self.path(r);
                    assert!(from.exists(), "copy: {r} is absent");
                    fs::copy(&from, self.path(&to)).unwrap();
                    if kind == "db"
                        && let Some(h) = self.history.get(r).cloned()
                    {
                        self.history.get_mut(&to).unwrap().extend(h);
                    }
                }
            }
            FsOp::Truncate { role, pages } => {
                // The cut keeps half the file's pages (rounded down).
                let have = self.state(role).len / PAGE;
                self.check(*pages == have / 2, || format!("truncate {pages} of {have}"));
                let f = fs::OpenOptions::new()
                    .write(true)
                    .open(self.path(role))
                    .unwrap();
                f.set_len(pages * PAGE).unwrap();
            }
            FsOp::Garbage { role } => {
                let p = self.path(role);
                let mut bytes = Vec::new();
                while bytes.len() < 2 * PAGE as usize {
                    bytes.extend_from_slice(b"demo: not a database file\n");
                }
                fs::write(&p, &bytes).unwrap();
                fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).unwrap();
            }
            FsOp::Stat { roles } => {
                let mut files = BTreeMap::new();
                for r in roles {
                    let before = self.last_stat.get(r).copied().unwrap_or(ABSENT);
                    let now = self.state(r);
                    files.insert(r.clone(), classify(r, before, now));
                    self.last_stat.insert(r.clone(), now);
                }
                if let Some(want) = pre.and_then(|p| p.files.as_ref()) {
                    for (r, fp) in want {
                        let got = files
                            .get(r)
                            .unwrap_or_else(|| panic!("pre.files names unstated role {r}"))
                            .clone();
                        let ok = fp.id.is_none_or(|i| i == got.id)
                            && fp.len.is_none_or(|l| l.holds(got.len))
                            && fp
                                .mode
                                .as_ref()
                                .is_none_or(|m| Some(m) == got.mode.as_ref());
                        self.check(ok, || format!("{r}: want {fp:?}, got {got:?}"));
                    }
                }
                obs.files = Some(files);
            }
        }
        true
    }
}

/// The class of a role's change from `before` to `now`.
fn classify(r: &Role, before: FileState, now: FileState) -> FileObs {
    let id = match (before.exists, now.exists) {
        (false, false) => IdClass::Absent,
        (false, true) => IdClass::Created,
        (true, false) => IdClass::Deleted,
        (true, true) if (before.dev, before.ino) != (now.dev, now.ino) => IdClass::Replaced,
        _ => IdClass::Same,
    };
    let is_dir = r.split().1 == "dir";
    let len = if is_dir {
        None
    } else if !now.exists {
        Some(LenClass::Absent)
    } else if !before.exists || id == IdClass::Replaced || now.len == before.len {
        Some(if now.len == 0 {
            LenClass::Zero
        } else {
            LenClass::Nonzero
        })
    } else if now.len > before.len {
        Some(LenClass::Grew)
    } else if now.len == 0 {
        Some(LenClass::Zero)
    } else {
        Some(LenClass::Shrank)
    };
    FileObs {
        id,
        len,
        mode: now.exists.then(|| format!("{:04o}", now.mode)),
    }
}

/// Each `expect` field the writer reports, against the writer's reply:
/// `ckpt_busy` (the checkpoint triple's busy flag), `cols`, `locking`. A
/// writer step carries no read expectation.
fn check_writer_expect(at: &str, e: &Expect, obs: &Obs) {
    assert!(
        e.generation.is_none() && e.ids.is_none() && e.snapshot.is_none() && !e.unchecked_stale,
        "{at}: a read expectation on a writer step"
    );
    if let Some(b) = e.ckpt_busy {
        assert_eq!(obs.ckpt.map(|c| c[0]), Some(b), "{at}: expect.ckpt_busy");
    }
    if let Some(c) = e.cols {
        assert_eq!(obs.cols, Some(c), "{at}: expect.cols");
    }
    if let Some(l) = &e.locking {
        assert_eq!(obs.locking.as_ref(), Some(l), "{at}: expect.locking");
    }
}

/// Runs `tests/fixtures/<case>/steps.<inst>.jsonl`.
pub fn run(case: &str, inst: &str) -> Outcome {
    run_steps(&format!("{case} {inst}"), &load(case, inst))
}

/// Runs a script in a new instance tempdir; `label` names it in failures.
pub fn run_steps(label: &str, script: &[Step]) -> Outcome {
    let mut it = Instance::new();
    let mut out = Vec::new();
    let mut last_seq = 0;
    for step in script {
        let at = format!("{label} seq {}", step.seq);
        assert!(step.seq > last_seq, "{at}: seq increases");
        last_seq = step.seq;
        let mut obs = Obs::default();
        let pre = step.pre.as_ref();
        if let Some(p) = pre {
            if let Some(want) = &p.population {
                let got = it.population();
                it.check(&got == want, || format!("{at}: population {got:?}"));
            }
            if let Some(want) = p.path_exists {
                let role = match &step.op {
                    Op::Reader(ReaderOp::Open { role, .. }) => role.clone(),
                    _ => it
                        .last_open
                        .as_ref()
                        .expect("path_exists before open")
                        .2
                        .clone(),
                };
                let got = it.state(&role).exists;
                it.check(got == want, || format!("{at}: path_exists {got}"));
            }
            if let Some(want) = p.txn {
                let got = match &it.reader {
                    Some(r) if r.in_txn && r.txn_ok => Txn::Open,
                    Some(r) if r.in_txn => panic!("{at}: txn open but snapshot not as expected"),
                    _ => Txn::None,
                };
                it.check(got == want, || format!("{at}: txn {got:?}"));
            }
            if let Some(want) = p.cached {
                let got = it.reader.as_ref().is_some_and(|r| r.cached);
                it.check(got == want, || format!("{at}: cached {got}"));
            }
            if p.files.is_some() {
                assert!(
                    matches!(step.op, Op::Fs(FsOp::Stat { .. })),
                    "{at}: pre.files only on stat steps"
                );
            }
        }
        let before = it.snapshot();
        match &step.op {
            Op::Writer(o) => {
                it.writer_op(&at, o, &mut obs);
                if let Some(e) = &step.expect {
                    check_writer_expect(&at, e, &obs);
                }
            }
            Op::Reader(o) => {
                if let Some(e) = &step.expect {
                    assert!(
                        e.ckpt_busy.is_none() && e.cols.is_none() && e.locking.is_none(),
                        "{at}: a writer expectation on a reader step"
                    );
                }
                it.reader_op(o, step.expect.as_ref(), &mut obs)
            }
            Op::Fs(o) => {
                assert!(step.expect.is_none(), "{at}: an expect on a fs step");
                if !it.fs_op(o, pre, &mut obs) {
                    println!("s8: {label}: skipped, a 0555 directory is writable (root)");
                    return Outcome::Skipped;
                }
            }
        }
        if !matches!(step.op, Op::Fs(FsOp::Stat { .. })) {
            let after = it.snapshot();
            let diff: BTreeMap<Role, FileObs> = before
                .iter()
                .filter(|(r, b)| after[*r] != **b)
                .map(|(r, b)| (r.clone(), classify(r, *b, after[r])))
                .collect();
            if !diff.is_empty() {
                obs.files = Some(diff);
            }
        }
        let mut s = step.clone();
        s.obs = (obs != Obs::default()).then_some(obs);
        out.push(s);
    }
    Outcome::Ran(out, it.checks)
}

#[test]
fn ro_7_r3_recreated_database_starts_empty_and_retains_history() {
    let mut it = Instance::new();
    for step in load("sqlite/replace/r3-delete-recreate", "fresh") {
        let mut obs = Obs::default();
        match &step.op {
            Op::Writer(op) => it.writer_op("r3", op, &mut obs),
            Op::Reader(op) => it.reader_op(op, step.expect.as_ref(), &mut obs),
            Op::Fs(op) => assert!(it.fs_op(op, step.pre.as_ref(), &mut obs)),
        }
    }
    let db = Role::new("db");
    assert_eq!(
        it.history[&db],
        [
            (1, vec![]),
            (1, vec![1, 2, 3]),
            (2, vec![]),
            (2, vec![1, 2, 3, 4, 5]),
        ]
    );
    let unlink = FsOp::Unlink {
        role: Role::new("wal"),
    };
    assert!(it.fs_op(&unlink, None, &mut Obs::default()));
    assert_eq!(it.current[&db], (2, vec![1, 2, 3, 4, 5]));
}
