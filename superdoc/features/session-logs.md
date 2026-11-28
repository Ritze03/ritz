# Session Logs — one log file per game launch

Every launch ritz supervises writes a **session log**: a header describing exactly what
ritz did, the game's combined stdout/stderr, ritz's own event lines, and a footer. The
settings GUI can open the log folder and, when started on its own, monitor running
sessions in a live, auto-scrolling full-window view. Part of the [process supervisor](process-supervisor.md) flow.

*Why it exists:* before this, the game ran with inherited stdio and nothing was kept, so
a crash or a hard lock left no trace of what ritz launched or what the game said.

## Where the files are

`$XDG_STATE_HOME/ritz/logs/<APP_ID>/`, falling back to `$HOME/.local/state/ritz/logs/<APP_ID>/`
(`crates/ritz-core/src/config.rs:Paths::logs_root` / `Paths::logs_dir`). `<APP_ID>` is the
id games are keyed by (`ResolvedGame.appid`). `Paths::logs_dir` ignores `Paths.base`
(the config dir): logs are state, not config. File logic lives in
`crates/ritz-core/src/logs.rs` (every function takes the directory, so tests use a temp
dir); the content (header, tee, footer) in `crates/ritz-app/src/session_log.rs`.

- **Session file** `YYYY-MM-DD_HH-MM-SS.log`, named after the *launch* time in local
  time, created with `create_new` (`O_EXCL`) by `logs::create_session_file`. If the name is
  taken: `..._2.log`, `..._3.log`, ...
- **`current.log`** — while the session runs, a symlink to the session file
  (`logs::claim_current`). If another *live* session of the same game holds it:
  `current_2.log`, `current_3.log`, ... (lowest free). The symlink is created with
  `symlink()` and `EEXIST` means taken, so simultaneous launches cannot claim the same
  slot. A slot whose session is dead (or whose target vanished) is stale and replaced.
  Removed when the session ends (`SessionLog::finish`, or `Drop`).
- **Liveness** = the `ritz_pid: <n>` header line names a pid with a `/proc/<n>` entry
  (`logs::live_pid`). The header is written *before* the symlink is created so a reader
  that finds `current.log` can always read the pid.

*Why direct-to-disk from launch:* the first idea was a RAM file or unix socket with a 10 MB
spill to disk. Rejected: a RAM log is lost on SIGKILL or a hard lock, which is exactly when
a log is wanted; a socket cannot be read by `tail` or an editor; and the page cache already
buffers file writes, so the disk file costs little.

## Retention

General setting **Log Retention** (`crates/ritz-core/src/config.rs:LogRetention`,
`general.json` key `LogRetention`, default 10; a missing key loads as the default): 10, 20,
50, 100 or No limit. `logs::prune` runs at session start, per game, *after* the new file
exists, so the count includes the session being started. It keeps the newest N dated logs
(ordered by file name, i.e. launch time) and never deletes a file a *live* `current*.log`
points to. No limit prunes nothing. See [settings-window.md](settings-window.md).

## What is in a log

```
ritz_version: ...      launched: <local time, UTC offset>
app_id: ...            game: <name>
ritz_pid: <n>          command: <program + args, shell-quoted>

== environment changes by ritz ==     (set NAME=value / unset NAME)
== effective environment of the game ==   (NAME=value, sorted: ritz's env + the changes)
== output ==
[ritz HH:MM:SS] child started, pid <n>
<game output, stdout and stderr interleaved exactly>
[ritz HH:MM:SS] <supervisor event>
== session end ==
ended: ...   exit_code: <n> | exit_signal: <n>   duration: <s>
```

- Header values are greppable `key: value` lines; `ritz_pid:` is parsed by the GUI.
- **Both environment sections are deliberate** (user's choice). The effective environment
  can contain secrets (tokens in env vars); the log is a plain file in the user's own
  state dir and is not redacted.
- ritz's own lines carry the `[ritz HH:MM:SS] ` prefix so they stand apart from game
  output. Events logged from `crates/ritz-app/src/supervisor.rs:supervise_loop`: game-ready
  fired or timed out, live config reload, termination signal forwarded to the game. A ritz
  line starts on a fresh line even if the game's output stopped mid-line.

## How capture works

`SessionLog::spawn` gives the child **one pipe for both stdout and stderr** (a cloned
writer for the second stream), so the interleaving is exact. A reader thread drains the
pipe in chunks and (a) appends them to the file, (b) forwards them to ritz's own stderr so
Steam's console keeps working.

- **The reader always drains**, whatever happens to the file (write error, size cap),
  otherwise the game would block on a full pipe. A write error drops the file and logging
  just stops. Forwarding errors are ignored.
- **ritz keeps no write end**: `spawn` consumes the `Command`, so its copies of the writers
  are closed after spawn; otherwise the reader would never see EOF.
- **Grandchildren** can inherit the pipe and outlive the game, so EOF may never come:
  `SessionLog::finish` waits for the reader at most 2 s after the child exits, writes the
  footer anyway, and from then on nothing more is written to the file.
- **Size cap**: 50 MB of game output per file (`session_log.rs:MAX_LOG_BYTES`). Past it one
  `[ritz ...] log truncated at 50 MB` line is written and game output stops going to the
  file (still drained and forwarded). The footer is still written.
- **Logging never blocks a launch**: if the directory/file cannot be created, or the pipe or
  thread cannot be set up, ritz prints one `eprintln` line and starts the game with inherited
  stdio as before. Exit-code forwarding, signal forwarding and hook/backend ordering are
  unchanged; the log is opened right before spawn (after `PreLaunch` hooks) and closed right
  after the game exits (before `PostExit` hooks).
- ponytail: stdout and stderr both reach ritz's *stderr* now (one pipe). A consumer that
  splits ritz's stdout from stderr sees everything on stderr.
- **Side effect worth knowing:** the game's stdout is now a pipe, not a terminal, so C-stdio
  programs switch to block buffering and their output can appear in chunks.

## GUI

- **Open Logs** — a button in the Game bottom band of the nav
  (`crates/ritz-app/src/gui.rs:GuiApp::render_nav_settings`, `NavSel::Game` arm), directly
  above Delete Game, i.e. below the AppID/Name/Profile rows. It creates the game's log dir
  if missing and opens it with `xdg-open`, like the module-folder button.
- **Live-session scan** — `GuiApp::refresh_live_sessions` rescans `logs/*/current*.log` about
  once a second (`logs::scan_live`; not every frame) and requests a repaint at that rate. The
  result feeds the title-bar count and the monitor's session list.
  *Why no nav rows:* "Running" rows in the nav tree were removed at the user's request, so the
  title-bar button is the single entry point to the monitor.
- **Monitor Running Sessions** — a button at the right of the title bar
  (`GuiApp::render_title_bar`, `standalone` branch), labelled with the live count, e.g.
  "Monitor Running Sessions (2)". It toggles the monitor. It is shown only while a session is live or the monitor is open
  (`standalone && (!live_sessions.is_empty() || monitor.is_some())`); the second part keeps
  the toggle when the last session just ended. *Why:* the user asked for it hidden when nothing
  runs. It is always
  a `theme::primary_button` (accent blue), open or closed. *Why:* the user asked for a blue button. It shares the title bar's right side with
  Launch/Cancel, but the two never coexist (launch mode is never standalone).
- **Session monitor** — `crates/ritz-app/src/log_view.rs:Monitor`, held in `GuiApp::monitor`
  and drawn by `GuiApp::render_monitor`. It replaces everything below the title bar (no nav,
  no settings panels): an early branch in `GuiApp::ui` renders only the monitor, the confirm
  dialog and the pending-close send, then returns. Not an OS-level fullscreen. Back (button
  at the top of the session list, or Escape unless a confirm dialog is up) closes it.
  Nothing of the normal view is touched while it is open, so closing it restores exactly the
  previous selection, mode and unsaved edits; it goes through no navigation path.
  - **Session list** — a left column (`Monitor::show`, width `NAV_W`) with one selectable
    row per session: game name, then `<app id> · <session file stem>`. The file stem is the
    launch time, so two sessions of one game are told apart. Chosen over top tabs because
    the rows carry two lines and the count is unbounded. It starts with
    the first live session selected. Switching replaces
    the tailed file (`LogView`, new scroll id so it starts at the bottom).
  - **Reconcile** — `log_view.rs:monitor_rows` merges each ~1 s scan into the list. A selected
    session that has ended stays listed (dimmed, marked "ended") at its place and stays
    selected, showing its content and "Session ended", until the user picks another or
    leaves; the view never jumps to another session on its own. With nothing live it shows
    "No running sessions".
  - **Log pane** — `log_view.rs:LogView`: read-only, monospace, scrollable, re-reads the file
    from the last offset every 500 ms (`request_repaint_after`), sticks to the bottom until
    the user scrolls up, and keeps the last ~1 MiB in memory (lossy UTF-8; ritz's own lines
    in the accent colour). It shows the file path and an Open Folder button. When the session
    ends it does one last read, keeps the content and shows "Session ended".
- **Standalone only** — `GuiApp::standalone` is set only by `gui.rs:run_manager` (ritz started
  on its own, via the `standalone` argument of `gui::run`). When false (the editor opened from
  the splash during a game launch, or `--edit`), `refresh_live_sessions` returns without
  scanning, so the title-bar button and the monitor never appear.
  *Why:* the user asked that live logs show only when ritz is launched on its own, not in the
  editor opened during a game launch. `launch_mode` was not reused because `--edit` without
  `--launch` also has it false, yet is not the manager.
- *Why full-window rather than a floating window:* the user asked for the log to open in the
  full window and to pick which session to watch there; a floating window over the settings
  was the first version and was replaced entirely.
- No IPC: attach is a file tail plus a pid check. Config edits already reach a running game
  through the supervisor's mtime reload ([process-supervisor.md](process-supervisor.md)),
  so there is nothing else to send.

## Options

| Setting | Default | Meaning |
| --- | --- | --- |
| `LogRetention` (`general.json`, GUI "Log Retention") | 10 | Dated logs kept per game: 10 / 20 / 50 / 100 / No limit. |
| `MAX_LOG_BYTES` (const) | 50 MB | Game output written per session file. |
| `READER_GRACE` (const) | 2 s | Wait for the reader after the child exits. |
| `log_view.rs:MAX_BYTES` (const) | 1 MiB | Memory kept by the monitor's log pane. |

## Related links

- [Process Supervisor](process-supervisor.md) — where capture hooks into spawn and the loop.
- [Navigation panel](settings-navigation.md) — the Open Logs button.
- [Settings window](settings-window.md) — the Log Retention row.
