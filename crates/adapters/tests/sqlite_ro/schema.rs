//! The typed S8 step schema (`tests/fixtures/sqlite/README.md`). Every line
//! of a `steps.<instance>.jsonl` file is one [`Step`]: `seq`, `actor`, `op`,
//! then the design parts `pre` and `expect` and the recorded part `obs`.
//! Unknown keys, ops, roles and enum values fail to deserialize.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

/// Every role a step may name. A role is a fixed file of an instance's
/// tempdir, never a path.
pub const ROLES: &[&str] = &[
    "db",
    "wal",
    "shm",
    "journal",
    "dir",
    "stage/db",
    "stage/wal",
    "stage/shm",
    "stage/journal",
    "copy_immutable/db",
    "copy_immutable/wal",
    "copy_immutable/shm",
    "copy_ro/db",
    "copy_ro/wal",
    "copy_ro/shm",
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Role(String);

impl TryFrom<String> for Role {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        if ROLES.contains(&s.as_str()) {
            Ok(Role(s))
        } else {
            Err(format!("unknown role {s:?}"))
        }
    }
}

impl From<Role> for String {
    fn from(r: Role) -> String {
        r.0
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Role {
    pub fn new(s: &str) -> Role {
        Role::try_from(s.to_owned()).unwrap()
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
    /// The directory part (`live` for the bare roles) and the file kind.
    pub fn split(&self) -> (Dir, &str) {
        match self.0.split_once('/') {
            Some(("stage", k)) => (Dir::Stage, k),
            Some(("copy_immutable", k)) => (Dir::CopyImmutable, k),
            Some(("copy_ro", k)) => (Dir::CopyRo, k),
            Some(_) => unreachable!(),
            None => (Dir::Live, &self.0),
        }
    }
    /// The role of file kind `kind` (`db`, `wal`, ...) in `dir`.
    pub fn of(dir: Dir, kind: &str) -> Role {
        match dir {
            Dir::Live => Role::new(kind),
            d => Role::new(&format!("{}/{kind}", d.as_str())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dir {
    Live,
    Stage,
    CopyImmutable,
    CopyRo,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::Live, Dir::Stage, Dir::CopyImmutable, Dir::CopyRo];
    pub fn as_str(self) -> &'static str {
        match self {
            Dir::Live => "live",
            Dir::Stage => "stage",
            Dir::CopyImmutable => "copy_immutable",
            Dir::CopyRo => "copy_ro",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Writer,
    Reader,
    Fs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Autockpt {
    Off,
    Default,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CkptMode {
    Passive,
    Full,
    Restart,
    Truncate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlterVariant {
    AddColumn,
    DropV,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockMode {
    Exclusive,
}

fn db_role() -> Role {
    Role::new("db")
}

fn is_db_role(r: &Role) -> bool {
    r.as_str() == "db"
}

/// Writer ops, run by the child writer process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum WriterOp {
    /// `role` is `db` unless a generation is staged (`stage/db`).
    Open {
        autockpt: Autockpt,
        #[serde(default = "db_role", skip_serializing_if = "is_db_role")]
        role: Role,
    },
    Schema {
        #[serde(rename = "gen")]
        generation: i64,
        table: bool,
    },
    Insert {
        from: i64,
        to: i64,
        blob: usize,
    },
    Begin,
    Spill {
        from: i64,
        to: i64,
        blob: usize,
    },
    Commit,
    Rollback,
    Checkpoint {
        mode: CkptMode,
    },
    Alter {
        variant: AlterVariant,
    },
    Locking {
        mode: LockMode,
    },
    Close,
    Kill,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Conn {
    Kept,
    Fresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UriKind {
    Ro,
    RoReadonlyShm,
    Immutable,
}

/// Reader ops, run in the test process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ReaderOp {
    Open {
        conn: Conn,
        uri: UriKind,
        role: Role,
    },
    BeginRead,
    Read,
    EndRead,
    Close,
    IdentityCheck,
    Reopen,
}

/// Filesystem ops, run in the test process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum FsOp {
    Rename { src: Role, dst: Role },
    Unlink { role: Role },
    Chmod { role: Role, mode: String },
    Copy { src: Vec<Role>, dst_dir: Dir },
    Truncate { role: Role, pages: u64 },
    Garbage { role: Role },
    Stat { roles: Vec<Role> },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Writer(WriterOp),
    Reader(ReaderOp),
    Fs(FsOp),
}

impl Op {
    pub fn actor(&self) -> Actor {
        match self {
            Op::Writer(_) => Actor::Writer,
            Op::Reader(_) => Actor::Reader,
            Op::Fs(_) => Actor::Fs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Txn {
    None,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Member {
    W,
    W2,
    K,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdClass {
    Absent,
    Created,
    Deleted,
    Same,
    Replaced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LenClass {
    Absent,
    Zero,
    Nonzero,
    Grew,
    Shrank,
}

/// A length precondition: a [`LenClass`], or `empty` (absent or zero).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LenPre {
    Absent,
    Zero,
    Nonzero,
    Grew,
    Shrank,
    Empty,
}

impl LenPre {
    pub fn holds(self, l: Option<LenClass>) -> bool {
        let l = l.unwrap_or(LenClass::Absent);
        match self {
            LenPre::Empty => matches!(l, LenClass::Absent | LenClass::Zero),
            LenPre::Absent => l == LenClass::Absent,
            LenPre::Zero => l == LenClass::Zero,
            LenPre::Nonzero => l == LenClass::Nonzero,
            LenPre::Grew => l == LenClass::Grew,
            LenPre::Shrank => l == LenClass::Shrank,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilePre {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<IdClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len: Option<LenPre>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

/// Preconditions: asserted when the step runs; a failure fails the test.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pre {
    /// `open`: the reader is inside a read transaction whose reads so far
    /// returned their expected snapshot; `none`: it is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub txn: Option<Txn>,
    /// Whether the reader's database role exists (a `stat` just before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_exists: Option<bool>,
    /// The connection population (writer connected, reader connected).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub population: Option<Vec<Member>>,
    /// Per-role file classes, on `stat` steps only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<BTreeMap<Role, FilePre>>,
    /// The reader connection has prepared and run both cached statements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Snapshot {
    Current,
    Pinned,
}

/// Design expectations, fixed before any run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    #[serde(default, rename = "gen", skip_serializing_if = "Option::is_none")]
    pub generation: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ckpt_busy: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cols: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locking: Option<String>,
    /// On a read: the design's one intended `stale` read, a kept connection
    /// read without the DR-REOPEN identity check after a quiescent swap (r1).
    /// Outside the adversarial cases every other read is `current`,
    /// `pinned` or `err`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unchecked_stale: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Open,
    Prepare,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Identity {
    Same,
    Replaced,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Current,
    Pinned,
    Stale,
    Foreign,
    Err,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Current => "current",
            Verdict::Pinned => "pinned",
            Verdict::Stale => "stale",
            Verdict::Foreign => "foreign",
            Verdict::Err => "err",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileObs {
    pub id: IdClass,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub len: Option<LenClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

/// Recorded output. Never a SQLite message, never a path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Obs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<Phase>,
    /// The primary result code name (`BUSY`, `CANTOPEN`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rc: Option<String>,
    /// The extended result code number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xrc: Option<i32>,
    #[serde(default, rename = "gen", skip_serializing_if = "Option::is_none")]
    pub generation: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ids: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ckpt: Option<[i64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cols: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locking: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<Identity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<BTreeMap<Role, FileObs>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub seq: u32,
    pub op: Op,
    pub pre: Option<Pre>,
    pub expect: Option<Expect>,
    pub obs: Option<Obs>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStep {
    seq: u32,
    actor: Actor,
    op: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pre: Option<Pre>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expect: Option<Expect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    obs: Option<Obs>,
}

impl Step {
    pub fn parse(line: &str) -> Result<Step, String> {
        let raw: RawStep = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let op = match raw.actor {
            Actor::Writer => Op::Writer(serde_json::from_value(raw.op).map_err(|e| e.to_string())?),
            Actor::Reader => Op::Reader(serde_json::from_value(raw.op).map_err(|e| e.to_string())?),
            Actor::Fs => Op::Fs(serde_json::from_value(raw.op).map_err(|e| e.to_string())?),
        };
        Ok(Step {
            seq: raw.seq,
            op,
            pre: raw.pre,
            expect: raw.expect,
            obs: raw.obs,
        })
    }

    pub fn to_line(&self) -> String {
        let op = match &self.op {
            Op::Writer(o) => serde_json::to_value(o),
            Op::Reader(o) => serde_json::to_value(o),
            Op::Fs(o) => serde_json::to_value(o),
        }
        .unwrap();
        let raw = RawStep {
            seq: self.seq,
            actor: self.op.actor(),
            op,
            pre: self.pre.clone(),
            expect: self.expect.clone(),
            obs: self.obs.clone(),
        };
        serde_json::to_string(&raw).unwrap()
    }
}

/// The steps of `tests/fixtures/<case>/steps.<instance>.jsonl`.
pub fn load(case: &str, inst: &str) -> Vec<Step> {
    let path = format!("tests/fixtures/{case}/steps.{inst}.jsonl");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.lines()
        .enumerate()
        .map(|(i, l)| Step::parse(l).unwrap_or_else(|e| panic!("{path}:{}: {e}", i + 1)))
        .collect()
}
