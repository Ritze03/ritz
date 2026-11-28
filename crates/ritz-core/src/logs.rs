//! Per-session game log files: naming, the `current*.log` symlink slots,
//! retention pruning and live-session discovery. Pure file-system logic; the
//! content of a log (header, tee, footer) is written by `ritz-app`'s
//! `session_log`. See `superdoc/features/session-logs.md`.
//!
//! Every function takes the game's log directory explicitly (derive it with
//! [`crate::config::Paths::logs_dir`]) so tests can run in a temp dir.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// How many `current*.log` slots one game may occupy (concurrent sessions).
const MAX_SLOTS: usize = 64;

/// Create the session file `<stem>.log` with `O_EXCL`; when the name is taken
/// use `<stem>_2.log`, `<stem>_3.log`, ... Creates `dir` if missing.
pub fn create_session_file(dir: &Path, stem: &str) -> io::Result<(File, PathBuf)> {
    fs::create_dir_all(dir)?;
    for n in 1u32.. {
        let name = if n == 1 { format!("{stem}.log") } else { format!("{stem}_{n}.log") };
        let path = dir.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((f, path)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

/// The pid from a session file's `ritz_pid: <n>` header line, if that process
/// is still alive (`/proc/<pid>` exists). `None` for a dead pid, a missing
/// file or a file without the line.
pub fn live_pid(session: &Path) -> Option<u32> {
    let mut buf = [0u8; 4096];
    let n = File::open(session).ok()?.read(&mut buf).ok()?;
    // The line is near the top of the header, well inside the first 4 KiB.
    let pid: u32 = String::from_utf8_lossy(&buf[..n])
        .lines()
        .find_map(|l| l.strip_prefix("ritz_pid: ")?.trim().parse().ok())?;
    Path::new("/proc").join(pid.to_string()).exists().then_some(pid)
}

fn is_current_name(name: &str) -> bool {
    match name.strip_prefix("current").and_then(|r| r.strip_suffix(".log")) {
        Some("") => true,
        Some(r) => r.strip_prefix('_').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// The session file a `current*.log` symlink points to, resolved against `dir`.
fn link_target(dir: &Path, link: &Path) -> Option<PathBuf> {
    Some(dir.join(fs::read_link(link).ok()?))
}

/// Point a `current*.log` symlink in `dir` at `session`: `current.log`, else
/// `current_2.log`, ... (lowest free slot). A slot whose session is dead
/// (or whose target vanished) is stale and gets replaced. `symlink()` failing
/// with EEXIST is what marks a slot taken, so simultaneous launches cannot
/// claim the same one. Returns the link's path.
pub fn claim_current(dir: &Path, session: &Path) -> io::Result<PathBuf> {
    for n in 1..=MAX_SLOTS {
        let name = if n == 1 { "current.log".to_string() } else { format!("current_{n}.log") };
        let link = dir.join(name);
        for _ in 0..2 {
            match symlink(session, &link) {
                Ok(()) => return Ok(link),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    if link_target(dir, &link).and_then(|t| live_pid(&t)).is_some() {
                        break; // live session: next slot
                    }
                    // ponytail: remove-then-retry is not atomic; two launches of
                    // one game racing over the *same stale* slot in the same
                    // instant can drop each other's fresh link. Ceiling: a
                    // missing `current.log`, never a lost log file.
                    let _ = fs::remove_file(&link);
                }
                Err(e) => return Err(e),
            }
        }
    }
    Err(io::Error::other("no free current*.log slot"))
}

/// `YYYY-MM-DD_HH-MM-SS`: 19 bytes, digits where the mask has `9`.
fn is_stamp(s: &str) -> bool {
    const MASK: &[u8; 19] = b"9999-99-99_99-99-99";
    s.len() == 19
        && s.bytes().zip(MASK).all(|(b, m)| if *m == b'9' { b.is_ascii_digit() } else { b == *m })
}

/// `(stamp, collision counter)` of a dated log file name, else `None`.
fn parse_dated(name: &str) -> Option<(String, u32)> {
    let stem = name.strip_suffix(".log")?;
    let stamp = stem.get(..19)?;
    if !is_stamp(stamp) {
        return None;
    }
    match &stem[19..] {
        "" => Some((stamp.to_string(), 1)),
        r => Some((stamp.to_string(), r.strip_prefix('_')?.parse().ok()?)),
    }
}

/// A dated log's sort key `(stamp, counter)` and file name.
type Dated = ((String, u32), OsString);

/// One pass over a game's log dir: its dated logs as `((stamp, counter), name)`,
/// newest first, and the file names a *live* `current*.log` points to.
fn scan_dir(dir: &Path) -> (Vec<Dated>, HashSet<OsString>) {
    let mut dated = vec![];
    let mut live = HashSet::new();
    let Ok(rd) = fs::read_dir(dir) else { return (dated, live) };
    for entry in rd.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if let Some(key) = parse_dated(s) {
            dated.push((key, name));
        } else if is_current_name(s) {
            if let Some(t) = link_target(dir, &entry.path()).filter(|t| live_pid(t).is_some()) {
                live.extend(t.file_name().map(|n| n.to_os_string()));
            }
        }
    }
    dated.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
    (dated, live)
}

/// Keep the newest `keep` dated logs in `dir` and delete the rest, except a
/// file a *live* `current*.log` points to. `None` ("No limit") deletes nothing.
/// Call it after creating the new session file so the count includes it.
/// Ordering is by file name (launch time), not mtime.
pub fn prune(dir: &Path, keep: Option<usize>) {
    let Some(keep) = keep else { return };
    let (dated, live) = scan_dir(dir);
    for (_, name) in dated.into_iter().skip(keep) {
        if !live.contains(&name) {
            let _ = fs::remove_file(dir.join(name));
        }
    }
}

/// A saved (not running) session log found by [`list_past`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastLog {
    pub appid: String,
    pub session: PathBuf,
}

/// Every dated session log under `root/<appid>/` that no live `current*.log`
/// points to, newest first across all games (by file name, i.e. launch time;
/// ties by appid). `current*` links and files not named like a session are
/// ignored.
pub fn list_past(root: &Path) -> Vec<PastLog> {
    let mut all: Vec<((String, u32), String, PathBuf)> = vec![];
    let Ok(games) = fs::read_dir(root) else { return vec![] };
    for game in games.flatten() {
        let dir = game.path();
        let appid = game.file_name().to_string_lossy().into_owned();
        let (dated, live) = scan_dir(&dir);
        for (key, name) in dated {
            if !live.contains(&name) {
                all.push((key, appid.clone(), dir.join(name)));
            }
        }
    }
    all.sort_by(|a, b| (&b.0, &a.1).cmp(&(&a.0, &b.1)));
    all.into_iter().map(|(_, appid, session)| PastLog { appid, session }).collect()
}

/// A running game session found by [`scan_live`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSession {
    pub appid: String,
    /// The session file the `current*.log` link points to.
    pub session: PathBuf,
    pub pid: u32,
}

/// Find live sessions: every `current*.log` symlink under `root/<appid>/`
/// whose target's `ritz_pid` is alive. Sorted by appid, then file.
pub fn scan_live(root: &Path) -> Vec<LiveSession> {
    let mut out = vec![];
    let Ok(games) = fs::read_dir(root) else { return out };
    for game in games.flatten() {
        let dir = game.path();
        let Ok(files) = fs::read_dir(&dir) else { continue };
        for f in files.flatten() {
            if !f.file_name().to_str().is_some_and(is_current_name) {
                continue;
            }
            let Some(session) = link_target(&dir, &f.path()) else { continue };
            if let Some(pid) = live_pid(&session) {
                out.push(LiveSession {
                    appid: game.file_name().to_string_lossy().into_owned(),
                    session,
                    pid,
                });
            }
        }
    }
    out.sort_by(|a, b| (&a.appid, &a.session).cmp(&(&b.appid, &b.session)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEAD_PID: u32 = u32::MAX;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ritz-logs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn session(dir: &Path, name: &str, pid: u32) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, format!("ritz_version: x\nritz_pid: {pid}\n")).unwrap();
        p
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> =
            fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn session_file_name_collisions_get_a_counter() {
        let d = tmp("collide");
        let stem = "2026-11-28_10-00-00";
        let paths: Vec<PathBuf> =
            (0..3).map(|_| create_session_file(&d, stem).unwrap().1).collect();
        let got: Vec<String> =
            paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(
            got,
            ["2026-11-28_10-00-00.log", "2026-11-28_10-00-00_2.log", "2026-11-28_10-00-00_3.log"]
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn claim_current_picks_lowest_free_slot_and_replaces_stale() {
        let d = tmp("claim");
        let live_a = session(&d, "a.log", std::process::id());
        let live_b = session(&d, "b.log", std::process::id());
        let dead = session(&d, "dead.log", DEAD_PID);
        let new = session(&d, "new.log", std::process::id());

        // Free dir: slot 1. Live slot 1: slot 2. Live 1+2: slot 3.
        assert_eq!(claim_current(&d, &live_a).unwrap(), d.join("current.log"));
        assert_eq!(claim_current(&d, &live_b).unwrap(), d.join("current_2.log"));
        assert_eq!(claim_current(&d, &new).unwrap(), d.join("current_3.log"));
        assert_eq!(fs::read_link(d.join("current_2.log")).unwrap(), live_b);

        // A stale slot 1 (dead session) is replaced, not skipped.
        fs::remove_file(d.join("current.log")).unwrap();
        symlink(&dead, d.join("current.log")).unwrap();
        assert_eq!(claim_current(&d, &new).unwrap(), d.join("current.log"));
        assert_eq!(fs::read_link(d.join("current.log")).unwrap(), new);

        // A dangling slot counts as stale too.
        fs::remove_file(d.join("current_2.log")).unwrap();
        symlink(d.join("gone.log"), d.join("current_2.log")).unwrap();
        fs::remove_file(d.join("current.log")).unwrap();
        symlink(&live_a, d.join("current.log")).unwrap();
        assert_eq!(claim_current(&d, &new).unwrap(), d.join("current_2.log"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn prune_keeps_newest_n_and_spares_live_current_target() {
        let d = tmp("prune");
        let mk = |n: &str| session(&d, n, DEAD_PID);
        let oldest = d.join("2026-01-01_00-00-01.log");
        for n in [
            "2026-01-01_00-00-01.log",
            "2026-01-02_00-00-00.log",
            "2026-01-03_00-00-00.log",
            "2026-01-03_00-00-00_2.log",
            "2026-01-03_00-00-00_10.log",
        ] {
            mk(n);
        }
        fs::write(d.join("notes.txt"), "keep me").unwrap();

        // No limit prunes nothing.
        prune(&d, None);
        assert_eq!(names(&d).len(), 6);

        // Keep newest 3: _10 > _2 > base of 01-03 (counter compared numerically).
        prune(&d, Some(3));
        assert_eq!(
            names(&d),
            [
                "2026-01-03_00-00-00.log",
                "2026-01-03_00-00-00_10.log",
                "2026-01-03_00-00-00_2.log",
                "notes.txt"
            ]
        );

        // A live current* target survives even when it is the oldest.
        let live = session(&d, "2026-01-01_00-00-01.log", std::process::id());
        assert_eq!(live, oldest);
        symlink(&live, d.join("current.log")).unwrap();
        prune(&d, Some(1));
        assert_eq!(
            names(&d),
            [
                "2026-01-01_00-00-01.log",
                "2026-01-03_00-00-00_10.log",
                "current.log",
                "notes.txt"
            ]
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn scan_live_finds_only_live_current_links() {
        let root = tmp("scan");
        let g1 = root.join("111");
        let g2 = root.join("222");
        fs::create_dir_all(&g1).unwrap();
        fs::create_dir_all(&g2).unwrap();
        let live = session(&g1, "2026-01-01_00-00-00.log", std::process::id());
        let dead = session(&g2, "2026-01-01_00-00-00.log", DEAD_PID);
        symlink(&live, g1.join("current.log")).unwrap();
        symlink(&live, g1.join("current_2.log")).unwrap();
        symlink(&dead, g2.join("current.log")).unwrap();
        // A plain file named like a slot, with no link, is not a session.
        fs::write(g2.join("current_3.log"), "ritz_pid: 1\n").unwrap();
        let found = scan_live(&root);
        let want = |appid: &str| LiveSession {
            appid: appid.into(),
            session: live.clone(),
            pid: std::process::id(),
        };
        assert_eq!(found, [want("111"), want("111")]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn list_past_is_newest_first_and_skips_live_links_and_foreign_files() {
        let root = tmp("past");
        let (g1, g2) = (root.join("111"), root.join("222"));
        fs::create_dir_all(&g1).unwrap();
        fs::create_dir_all(&g2).unwrap();
        let old = session(&g1, "2026-01-01_00-00-00.log", DEAD_PID);
        let live = session(&g1, "2026-01-03_00-00-00.log", std::process::id());
        let mid = session(&g2, "2026-01-02_00-00-00.log", DEAD_PID);
        let mid2 = session(&g2, "2026-01-02_00-00-00_2.log", DEAD_PID);
        symlink(&live, g1.join("current.log")).unwrap();
        // A dead session's link, a stray file and a loose file in the root: not listed.
        let gone = session(&g2, "2026-01-04_00-00-00.log", DEAD_PID);
        symlink(&gone, g2.join("current.log")).unwrap();
        fs::write(g2.join("notes.txt"), "x").unwrap();
        fs::write(root.join("2026-01-09_00-00-00.log"), "x").unwrap();

        let got: Vec<(String, PathBuf)> =
            list_past(&root).into_iter().map(|p| (p.appid, p.session)).collect();
        assert_eq!(
            got,
            [
                ("222".to_string(), gone),
                ("222".to_string(), mid2),
                ("222".to_string(), mid),
                ("111".to_string(), old),
            ]
        );
        let _ = fs::remove_dir_all(&root);
    }
}
