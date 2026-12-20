//! The lockstep writer: a child process (the same test binary, re-executed
//! on `s8_writer_child`) that owns one read-write connection and runs one
//! command per stdin line. POSIX locks and WAL recovery need a separate
//! process. Every wait is a blocking read of the next reply line; nothing
//! sleeps.

use rusqlite::{Connection, params};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

/// The environment variable that makes `s8_writer_child` serve.
pub const CHILD_ENV: &str = "SWARMALADE_S8_WRITER";
/// The environment variable that passes the instance root to the child.
pub const ROOT_ENV: &str = "SWARMALADE_S8_ROOT";
const PREFIX: &str = "s8> ";

/// The mode the writer gives a database file it opens. SQLite creates a
/// main database with `0644 & !umask` (`findCreateFileMode` passes it no
/// mode); its sidecars then copy the database file's mode.
const DB_MODE: u32 = 0o644;

/// A reply: `Ok` with `key=value` fields, a SQLite failure's extended code
/// (the reply's primary code is checked against it), or a refused `open`.
#[derive(Debug)]
pub enum Reply {
    Ok(Vec<(String, String)>),
    Rc(i32),
    Refused,
}

/// Whether the child writer may open `p`: an absolute path without `.` or
/// `..` components, not a symlink, whose parent directory resolves under
/// both the canonical instance `root` (passed by the parent in
/// `ROOT_ENV`) and the canonical `std::env::temp_dir()`. Anything else (a
/// real agent database or another instance's file included) is refused
/// before SQLite sees it.
pub fn path_allowed(p: &Path, root: &Path) -> bool {
    // `components()` drops a non-leading `.`, so check the raw bytes too.
    let raw = p.as_os_str().as_bytes();
    if !p.is_absolute()
        || raw.windows(3).any(|w| w == b"/./")
        || raw.ends_with(b"/.")
        || p.components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return false;
    }
    if fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
        return false;
    }
    let (Some(parent), Some(_)) = (p.parent(), p.file_name()) else {
        return false;
    };
    match (
        parent.canonicalize(),
        root.canonicalize(),
        std::env::temp_dir().canonicalize(),
    ) {
        (Ok(dir), Ok(root), Ok(tmp)) => dir.starts_with(&root) && dir.starts_with(tmp),
        _ => false,
    }
}

/// The parent's handle on a writer process. Dropping it kills and reaps the
/// child, so a panic never leaks a process.
pub struct WriterGuard {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl WriterGuard {
    /// Spawns a writer that opens only paths under `root`, the instance's
    /// own tempdir.
    pub fn spawn(root: &Path) -> WriterGuard {
        Self::launch(Some(root))
    }

    /// Spawns a writer with no `ROOT_ENV`, which must refuse every `open`.
    pub fn spawn_without_root() -> WriterGuard {
        Self::launch(None)
    }

    fn launch(root: Option<&Path>) -> WriterGuard {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "s8_writer_child",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, "1")
        .env_remove(ROOT_ENV)
        .env_remove("SWARMALADE_S8_RECORD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        if let Some(root) = root {
            cmd.env(ROOT_ENV, root);
        }
        let mut child = cmd.spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut g = WriterGuard {
            child,
            stdin,
            stdout,
        };
        // libtest prints `test s8_writer_child ... ` without a newline before
        // the child's own output: skip lines until the handshake.
        loop {
            let mut line = String::new();
            let n = g.stdout.read_line(&mut line).unwrap();
            assert!(n > 0, "writer: EOF before the handshake");
            if line.trim_end() == "s8> ready" {
                break;
            }
        }
        g
    }

    pub fn send(&mut self, cmd: &str) -> Reply {
        writeln!(self.stdin, "{cmd}").unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        let n = self.stdout.read_line(&mut line).unwrap();
        assert!(n > 0, "writer: EOF before the reply to {cmd:?}");
        let body = line
            .trim_end()
            .strip_prefix(PREFIX)
            .unwrap_or_else(|| panic!("writer: unexpected line {line:?}"));
        let mut words = body.split(' ');
        match words.next() {
            Some("ok") => Reply::Ok(
                words
                    .map(|w| {
                        let (k, v) = w.split_once('=').unwrap();
                        (k.to_owned(), v.to_owned())
                    })
                    .collect(),
            ),
            Some("refused") => Reply::Refused,
            Some("rc") => {
                let p: i32 = words.next().unwrap().parse().unwrap();
                let x: i32 = words.next().unwrap().parse().unwrap();
                assert!(p == -1 || p == x & 0xff, "writer: rc {p} {x}");
                Reply::Rc(x)
            }
            _ => panic!("writer: bad reply {body:?}"),
        }
    }

    /// `exit`: the child closes its connection and returns; reaped here.
    pub fn exit(mut self) {
        match self.send("exit") {
            Reply::Ok(_) => {}
            r => panic!("writer exit: {r:?}"),
        }
        let status = self.child.wait().unwrap();
        assert!(status.success(), "writer exit status {status}");
    }

    /// SIGKILL (`Child::kill` on Unix), then reap.
    pub fn kill(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

impl Drop for WriterGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---- child side ----

fn kv<'a>(words: &[&'a str], key: &str) -> &'a str {
    words
        .iter()
        .find_map(|w| w.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
        .unwrap_or_else(|| panic!("writer: missing {key}"))
}

fn num(words: &[&str], key: &str) -> i64 {
    kv(words, key).parse().unwrap()
}

fn rc_of(e: &rusqlite::Error) -> (i32, i32) {
    match e {
        rusqlite::Error::SqliteFailure(f, _) | rusqlite::Error::SqlInputError { error: f, .. } => {
            let x: i32 = f.extended_code.into();
            (x & 0xff, x)
        }
        _ => (-1, -1),
    }
}

fn insert(c: &Connection, from: i64, to: i64, blob: i64) -> rusqlite::Result<()> {
    let mut s = c.prepare("INSERT INTO t(id, v) VALUES (?1, zeroblob(?2))")?;
    for id in from..=to {
        s.execute(params![id, blob])?;
    }
    Ok(())
}

fn run(conn: &mut Option<Connection>, line: &str) -> rusqlite::Result<String> {
    let words: Vec<&str> = line.split(' ').collect();
    let c = || conn.as_ref().expect("writer: no connection");
    Ok(match words[0] {
        "open" => {
            let path = Path::new(line.split_once(" path=").unwrap().1);
            let new = Connection::open(path)?;
            // Before any sidecar exists: they copy this mode.
            fs::set_permissions(path, fs::Permissions::from_mode(DB_MODE))
                .expect("writer: chmod the database file");
            new.busy_timeout(Duration::ZERO)?;
            new.execute_batch("PRAGMA page_size=4096")?;
            let mode: String = new.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
            assert_eq!(mode, "wal");
            if kv(&words, "autockpt") == "off" {
                new.execute_batch("PRAGMA wal_autocheckpoint=0")?;
            }
            *conn = Some(new);
            String::new()
        }
        "schema" => {
            let g = num(&words, "gen");
            let mut sql = format!(
                "BEGIN; CREATE TABLE IF NOT EXISTS meta(gen INTEGER); DELETE FROM meta; \
                 INSERT INTO meta VALUES ({g});"
            );
            if kv(&words, "table") == "1" {
                sql.push_str(" CREATE TABLE IF NOT EXISTS t(id INTEGER PRIMARY KEY, v BLOB);");
            }
            sql.push_str(" COMMIT;");
            c().execute_batch(&sql)?;
            String::new()
        }
        "insert" => {
            let c = c();
            c.execute_batch("BEGIN")?;
            insert(
                c,
                num(&words, "from"),
                num(&words, "to"),
                num(&words, "blob"),
            )?;
            c.execute_batch("COMMIT")?;
            String::new()
        }
        "begin" => {
            c().execute_batch("BEGIN IMMEDIATE")?;
            String::new()
        }
        "spill" => {
            let c = c();
            c.execute_batch("PRAGMA cache_size=1")?;
            insert(
                c,
                num(&words, "from"),
                num(&words, "to"),
                num(&words, "blob"),
            )?;
            String::new()
        }
        "commit" => {
            c().execute_batch("COMMIT")?;
            String::new()
        }
        "rollback" => {
            c().execute_batch("ROLLBACK")?;
            String::new()
        }
        "checkpoint" => {
            let mode = kv(&words, "mode");
            let (b, l, k): (i64, i64, i64) =
                c().query_row(&format!("PRAGMA wal_checkpoint({mode})"), [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?;
            format!(" ckpt={b},{l},{k}")
        }
        "alter" => {
            let c = c();
            match kv(&words, "variant") {
                "add_column" => c.execute_batch("ALTER TABLE t ADD COLUMN w INTEGER")?,
                "drop_v" => c.execute_batch("ALTER TABLE t DROP COLUMN v")?,
                v => panic!("writer: alter {v}"),
            }
            let n: i64 = c.query_row("SELECT count(*) FROM pragma_table_info('t')", [], |r| {
                r.get(0)
            })?;
            format!(" cols={n}")
        }
        "locking" => {
            let m: String = c().query_row("PRAGMA locking_mode=EXCLUSIVE", [], |r| r.get(0))?;
            format!(" locking={m}")
        }
        "close" => {
            *conn = None;
            String::new()
        }
        w => panic!("writer: unknown command {w}"),
    })
}

/// The child's loop. Exits on `exit` or on stdin EOF.
pub fn serve() {
    let mut out = std::io::stdout();
    out.write_all(b"\ns8> ready\n").unwrap();
    out.flush().unwrap();
    let root = std::env::var_os(ROOT_ENV).map(PathBuf::from);
    let mut conn: Option<Connection> = None;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        if line == "exit" {
            drop(conn.take());
            out.write_all(b"s8> ok\n").unwrap();
            out.flush().unwrap();
            return;
        }
        let refused = line.starts_with("open ")
            && !line
                .split_once(" path=")
                .zip(root.as_deref())
                .is_some_and(|((_, p), root)| path_allowed(Path::new(p), root));
        let reply = if refused {
            format!("{PREFIX}refused\n")
        } else {
            match run(&mut conn, &line) {
                Ok(fields) => format!("{PREFIX}ok{fields}\n"),
                Err(e) => {
                    let (p, x) = rc_of(&e);
                    format!("{PREFIX}rc {p} {x}\n")
                }
            }
        };
        out.write_all(reply.as_bytes()).unwrap();
        out.flush().unwrap();
    }
}
