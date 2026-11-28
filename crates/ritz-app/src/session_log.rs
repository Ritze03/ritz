//! The per-session game log: header, the child's output (stdout + stderr on one
//! pipe), ritz's own event lines, footer. File naming, the `current*.log`
//! symlink, pruning and live-session discovery live in `ritz_core::logs`.
//! See `superdoc/features/session-logs.md`.
//!
//! Logging must never prevent or abort a launch: every failure here is reported
//! with `eprintln!` and the game runs on without (or with a partial) log.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Local;
use ritz_core::config::{LogRetention, Paths};
use ritz_core::logs;

/// Per-session cap on game output written to the file.
const MAX_LOG_BYTES: u64 = 50 * 1024 * 1024;
/// How long `finish` waits for the reader after the child exited. A grandchild
/// that inherited the pipe can keep it open forever, so EOF may never come.
const READER_GRACE: Duration = Duration::from_secs(2);

/// The file plus the bookkeeping shared by the reader thread and the
/// supervisor (which writes event lines).
struct Sink {
    file: Option<File>,
    cap: u64,
    written: u64,
    truncated: bool,
    /// Last byte written was not `\n`: a ritz line must start on a fresh line.
    mid_line: bool,
}

impl Sink {
    fn new(file: File, cap: u64) -> Self {
        Self { file: Some(file), cap, written: 0, truncated: false, mid_line: false }
    }

    /// Raw write; the first error drops the file so logging just stops.
    fn raw(&mut self, bytes: &[u8]) {
        if let Some(f) = &mut self.file {
            if let Err(e) = f.write_all(bytes) {
                eprintln!("ritz: session log write failed, logging stopped: {e}");
                self.file = None;
            }
        }
        if let Some(&b) = bytes.last() {
            self.mid_line = b != b'\n';
        }
    }

    /// One ritz-authored line, set apart from game output by its prefix.
    fn ritz_line(&mut self, msg: &str) {
        let lead = if self.mid_line { "\n" } else { "" };
        self.raw(format!("{lead}[ritz {}] {msg}\n", Local::now().format("%H:%M:%S")).as_bytes());
    }

    /// A chunk of game output, subject to the size cap.
    fn game_output(&mut self, chunk: &[u8]) {
        if self.file.is_none() || self.truncated {
            return;
        }
        let room = self.cap.saturating_sub(self.written) as usize;
        if chunk.len() <= room {
            self.written += chunk.len() as u64;
            self.raw(chunk);
        } else {
            self.raw(&chunk[..room]);
            self.truncated = true;
            self.ritz_line(&format!(
                "log truncated at {} MB; further game output is not written to this file",
                self.cap / (1024 * 1024)
            ));
        }
    }
}

fn lock(sink: &Mutex<Sink>) -> std::sync::MutexGuard<'_, Sink> {
    sink.lock().unwrap_or_else(|e| e.into_inner())
}

/// An open session log. Dropping it removes the `current*.log` symlink.
pub struct SessionLog {
    sink: Arc<Mutex<Sink>>,
    pub path: PathBuf,
    link: Option<PathBuf>,
    started: Instant,
    reader_done: Option<Receiver<()>>,
}

impl SessionLog {
    /// Open the log for a launch of `cmd` (not yet spawned): create the file,
    /// write the header, claim `current*.log`, prune old logs. `None` (after an
    /// `eprintln`) if the file cannot be created.
    pub fn start(
        paths: &Paths,
        appid: &str,
        game_name: &str,
        retention: LogRetention,
        cmd: &Command,
    ) -> Option<Self> {
        Self::start_in(&paths.logs_dir(appid), retention.limit(), appid, game_name, cmd)
    }

    fn start_in(
        dir: &Path,
        keep: Option<usize>,
        appid: &str,
        game_name: &str,
        cmd: &Command,
    ) -> Option<Self> {
        let started = Instant::now();
        let stem = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let (file, path) = match logs::create_session_file(dir, &stem) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("ritz: session log disabled (cannot create {}): {e}", dir.display());
                return None;
            }
        };
        let mut sink = Sink::new(file, MAX_LOG_BYTES);
        sink.raw(header(appid, game_name, cmd).as_bytes());
        // Claim the symlink only after the header is on disk: a reader that
        // finds `current.log` must be able to read `ritz_pid` from it.
        let link = match logs::claim_current(dir, &path) {
            Ok(l) => Some(l),
            Err(e) => {
                eprintln!("ritz: cannot create current.log symlink: {e}");
                None
            }
        };
        logs::prune(dir, keep);
        Some(Self {
            sink: Arc::new(Mutex::new(sink)),
            path,
            link,
            started,
            reader_done: None,
        })
    }

    /// Spawn `cmd` with stdout and stderr on ONE pipe, drained by a reader
    /// thread that appends to the log and forwards to ritz's own stderr.
    /// Consumes `cmd` so ritz keeps no write end open. If the pipe or the
    /// thread cannot be set up, falls back to a plain inherited-stdio spawn.
    pub fn spawn(&mut self, mut cmd: Command) -> io::Result<Child> {
        let Ok((reader, w1)) = io::pipe() else {
            eprintln!("ritz: cannot create log pipe; game output is not logged");
            return cmd.spawn();
        };
        let Ok(w2) = w1.try_clone() else {
            eprintln!("ritz: cannot create log pipe; game output is not logged");
            return cmd.spawn();
        };
        let sink = self.sink.clone();
        let (tx, rx) = mpsc::channel();
        // Start the reader before the child exists, so the child can never
        // block on a pipe nobody drains.
        let reader_thread = std::thread::Builder::new().name("ritz-log-reader".into()).spawn(
            move || {
                pump(reader, &sink);
                let _ = tx.send(());
            },
        );
        if reader_thread.is_err() {
            eprintln!("ritz: cannot start log reader; game output is not logged");
            return cmd.spawn();
        }
        // ponytail: stderr and stdout share one pipe, so the game's stderr is
        // forwarded to ritz's *stderr* only (stdout and stderr are no longer
        // separate for whatever reads ritz's output; Steam's console shows both
        // as one stream). Ceiling: a consumer that splits ritz's stdout from its
        // stderr sees everything on stderr.
        cmd.stdout(w1).stderr(w2);
        let spawned = cmd.spawn();
        drop(cmd); // releases the Command's copies of the write ends: no EOF otherwise
        let child = spawned?;
        self.reader_done = Some(rx);
        self.event(&format!("child started, pid {}", child.id()));
        Ok(child)
    }

    /// One timestamped ritz line (supervisor event).
    pub fn event(&self, msg: &str) {
        lock(&self.sink).ritz_line(msg);
    }

    /// Close the session: give the reader a moment to drain, write the footer,
    /// stop writing, remove the `current*.log` symlink. `status` is `None` if
    /// the supervisor failed before the child's exit was known.
    pub fn finish(mut self, status: Option<ExitStatus>) {
        if let Some(rx) = self.reader_done.take() {
            // Timeout = a grandchild still holds the pipe; move on regardless.
            let _ = rx.recv_timeout(READER_GRACE);
        }
        let exit = match status {
            Some(s) => match (s.code(), s.signal()) {
                (Some(c), _) => format!("exit_code: {c}"),
                (None, Some(sig)) => format!("exit_signal: {sig}"),
                _ => "exit: unknown".to_string(),
            },
            None => "exit: unknown (supervisor error)".to_string(),
        };
        let mut sink = lock(&self.sink);
        let lead = if sink.mid_line { "\n" } else { "" };
        let footer = format!(
            "{lead}\n== session end ==\nended: {}\n{exit}\nduration: {:.1}s\n",
            Local::now().format("%Y-%m-%d %H:%M:%S %:z"),
            self.started.elapsed().as_secs_f64(),
        );
        sink.raw(footer.as_bytes());
        sink.file = None; // a straggler holding the pipe must not write past the footer
    }
}

impl Drop for SessionLog {
    fn drop(&mut self) {
        if let Some(l) = self.link.take() {
            let _ = std::fs::remove_file(l);
        }
    }
}

/// Reader thread body: drain the pipe until EOF, always, whatever happens to
/// the file; append each chunk to the log and forward it to ritz's stderr.
fn pump(mut reader: io::PipeReader, sink: &Mutex<Sink>) {
    let mut buf = [0u8; 16 * 1024];
    let mut err = io::stderr();
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                lock(sink).game_output(&buf[..n]);
                let _ = err.write_all(&buf[..n]); // forwarding errors are ignored
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

/// The log header: greppable `key: value` lines, then the env sections.
fn header(appid: &str, game_name: &str, cmd: &Command) -> String {
    let mut argv = vec![cmd.get_program().to_string_lossy().into_owned()];
    argv.extend(cmd.get_args().map(|a| a.to_string_lossy().into_owned()));
    let command = shlex::try_join(argv.iter().map(String::as_str)).unwrap_or_else(|_| argv.join(" "));

    let mut changes = String::new();
    let mut env: BTreeMap<OsString, OsString> = std::env::vars_os().collect();
    for (k, v) in cmd.get_envs() {
        match v {
            Some(v) => {
                changes.push_str(&format!("set {}={}\n", k.to_string_lossy(), one_line(v)));
                env.insert(k.to_owned(), v.to_owned());
            }
            None => {
                changes.push_str(&format!("unset {}\n", k.to_string_lossy()));
                env.remove(k);
            }
        }
    }
    let effective: String = env
        .iter()
        .map(|(k, v)| format!("{}={}\n", k.to_string_lossy(), one_line(v)))
        .collect();

    format!(
        "ritz_version: {}\nlaunched: {}\napp_id: {appid}\ngame: {game_name}\nritz_pid: {}\ncommand: {command}\n\
         \n== environment changes by ritz ==\n{changes}\
         \n== effective environment of the game ==\n{effective}\
         \n== output ==\n",
        env!("CARGO_PKG_VERSION"),
        Local::now().format("%Y-%m-%d %H:%M:%S %:z"),
        std::process::id(),
    )
}

/// Env values may contain newlines; keep one variable per line.
fn one_line(v: &std::ffi::OsStr) -> String {
    v.to_string_lossy().replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ritz-sesslog-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn sh(script: &str) -> Command {
        let mut c = Command::new("sh");
        c.args(["-c", script]);
        c
    }

    #[test]
    fn captures_both_streams_with_header_and_footer() {
        let dir = tmp("e2e");
        let mut cmd = sh("echo out; echo err 1>&2; exit 3");
        cmd.env("RITZ_TEST_VAR", "hello").env_remove("RITZ_TEST_GONE");
        let mut log = SessionLog::start_in(&dir, Some(10), "42", "Test Game", &cmd).unwrap();
        let path = log.path.clone();
        let link = dir.join("current.log");
        assert_eq!(std::fs::read_link(&link).unwrap(), path, "current.log while running");

        let mut child = log.spawn(cmd).unwrap();
        let status = child.wait().unwrap();
        log.finish(Some(status));

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(&format!("ritz_pid: {}\n", std::process::id())), "{text}");
        assert!(text.contains("app_id: 42\n") && text.contains("game: Test Game\n"), "{text}");
        assert!(text.contains("command: sh -c 'echo out; echo err 1>&2; exit 3'\n"), "{text}");
        assert!(text.contains("set RITZ_TEST_VAR=hello\n"), "{text}");
        assert!(text.contains("unset RITZ_TEST_GONE\n"), "{text}");
        assert!(text.contains("\nRITZ_TEST_VAR=hello\n"), "effective env: {text}");
        // Both streams, in order, in the output section.
        let out = text.split("== output ==\n").nth(1).unwrap();
        assert!(out.contains("child started, pid"), "{out}");
        assert!(out.contains("out\nerr\n"), "{out}");
        assert!(out.contains("== session end ==\n"), "{out}");
        assert!(out.contains("exit_code: 3\n"), "{out}");
        assert!(out.contains("duration: "), "{out}");
        assert!(!link.exists() && link.symlink_metadata().is_err(), "symlink removed at end");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grandchild_holding_the_pipe_does_not_stall_finish() {
        let dir = tmp("grandchild");
        // The shell exits at once; the backgrounded sleep keeps the pipe open.
        let cmd = sh("echo hi; sleep 6 &");
        let mut log = SessionLog::start_in(&dir, None, "7", "G", &cmd).unwrap();
        let path = log.path.clone();
        let mut child = log.spawn(cmd).unwrap();
        let status = child.wait().unwrap();
        let t = Instant::now();
        log.finish(Some(status));
        let waited = t.elapsed();
        assert!(waited >= READER_GRACE && waited < READER_GRACE + Duration::from_secs(2), "{waited:?}");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("hi\n") && text.contains("exit_code: 0\n"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn size_cap_stops_file_writes_but_keeps_the_footer() {
        let dir = tmp("cap");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.log");
        let mut sink = Sink::new(File::create(&path).unwrap(), 10);
        sink.game_output(b"0123456");
        sink.game_output(b"789ABCDEF"); // crosses the cap
        sink.game_output(b"more");
        sink.ritz_line("event after cap");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("0123456789\n[ritz "), "{text}");
        assert!(text.contains("log truncated at 0 MB;"), "{text}");
        assert!(text.contains("] event after cap\n"), "{text}");
        assert!(!text.contains("ABC") && !text.contains("more"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
