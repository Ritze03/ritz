//! The log view: a full-window view with a list of the running game sessions
//! and the saved past logs (per game) on the left and a read-only, monospace,
//! auto-scrolling tail of the selected log file on the right. No IPC: the tail
//! just re-reads the file from the last offset. See
//! `superdoc/features/session-logs.md`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ritz_core::logs::{LiveSession, PastLog};

use crate::gui::{full_selectable, NAV_W};
use crate::theme;

/// In-memory ceiling for the viewer: only the last ~1 MB of the file is kept.
// ponytail: the viewer holds the last 1 MiB, not the whole file (a log can be
// 50 MB); older lines scroll out of memory, the file on disk still has them.
const MAX_BYTES: usize = 1 << 20;
/// How often a live view re-reads the file.
const TAIL_EVERY: Duration = Duration::from_millis(500);

struct LogView {
    path: PathBuf,
    /// The tail of the file (at most `MAX_BYTES`), raw so a multi-byte char
    /// split across two reads still decodes once its second half arrives.
    buf: Vec<u8>,
    /// File offset up to which bytes have been read.
    offset: u64,
    lines: Vec<String>,
    last_read: Option<Instant>,
    ended: bool,
}

impl LogView {
    fn new(path: PathBuf) -> Self {
        Self { path, buf: vec![], offset: 0, lines: vec![], last_read: None, ended: false }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    /// Read what was appended since the last call. Returns false if the file
    /// could not be read at all.
    fn read_new(&mut self) -> bool {
        let Ok(mut f) = File::open(&self.path) else { return false };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            // File was replaced or truncated: start over.
            self.offset = 0;
            self.buf.clear();
        }
        if self.offset == 0 && len > MAX_BYTES as u64 {
            self.offset = len - MAX_BYTES as u64; // first read of a big file: only its tail
        }
        if f.seek(SeekFrom::Start(self.offset)).is_err() {
            return false;
        }
        let before = self.buf.len();
        let Ok(n) = f.take(len - self.offset).read_to_end(&mut self.buf) else { return false };
        self.offset += n as u64;
        if self.buf.len() > MAX_BYTES {
            self.buf.drain(..self.buf.len() - MAX_BYTES);
        }
        if n > 0 || before != self.buf.len() || self.lines.is_empty() {
            self.lines = String::from_utf8_lossy(&self.buf).lines().map(str::to_owned).collect();
        }
        true
    }

    /// Drive the tail: re-read when due while the session `live`; one final
    /// read when it is not (ended or a saved log), after which the content stays
    /// as it was.
    fn update(&mut self, ctx: &egui::Context, live: bool) {
        if !live {
            if !self.ended {
                self.read_new();
                self.ended = true;
            }
            return;
        }
        self.ended = false; // a file listed as saved a moment before its session registered
        if self.last_read.is_none_or(|t| t.elapsed() >= TAIL_EVERY) {
            self.read_new();
            self.last_read = Some(Instant::now());
        }
        ctx.request_repaint_after(TAIL_EVERY);
    }

    /// Show the status row and the log. `live` = the session is still running.
    fn show(&mut self, ui: &mut egui::Ui, live: bool) {
        self.update(ui.ctx(), live);
        ui.horizontal(|ui| {
            if live {
                ui.label(egui::RichText::new("Running").color(theme::ACCENT));
            } else {
                ui.label(egui::RichText::new("Saved log").color(theme::DIM));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(theme::secondary_button("Open Folder")).clicked() {
                    if let Some(dir) = self.path.parent() {
                        let _ = Command::new("xdg-open").arg(dir).spawn();
                    }
                }
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(self.path.display().to_string())
                            .small()
                            .color(theme::FAINT),
                    )
                    .truncate(),
                );
            });
        });
        ui.separator();
        let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
        egui::ScrollArea::both()
            .id_salt(&self.path) // a new session starts at the bottom, not at the old offset
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show_rows(ui, row_h, self.lines.len(), |ui, range| {
                for line in &self.lines[range] {
                    let mut text = egui::RichText::new(line.as_str()).monospace();
                    if line.starts_with("[ritz ") {
                        text = text.color(theme::ACCENT); // ritz's own lines stand apart
                    }
                    ui.add(egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend));
                }
            });
    }
}

/// The log view's state: the saved logs, which file is selected and its tail.
#[derive(Default)]
pub struct Monitor {
    /// The selected log file, by path: it stays selected when its session ends
    /// and moves from the Running list to Past logs.
    selected: Option<PathBuf>,
    view: Option<LogView>,
    past: Vec<PastLog>,
}

impl Monitor {
    /// Replace the saved-log listing (`ritz_core::logs::list_past`).
    pub fn set_past(&mut self, past: Vec<PastLog>) {
        self.past = past;
    }

    /// Draw the whole view (log list + log) below the title bar. `live` is the
    /// latest scan; `name_of` maps an app id to its display name.
    pub fn show(&mut self, ctx: &egui::Context, live: &[LiveSession], name_of: impl Fn(&str) -> String) {
        reconcile_selection(live, &self.past, &mut self.selected);
        let mut clicked = None;
        egui::SidePanel::left("monitor_sessions")
            .exact_width(NAV_W)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(theme::PANEL).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.label(theme::header_label("Running"));
                    if live.is_empty() {
                        ui.label(egui::RichText::new("No running sessions").color(theme::FAINT));
                    }
                    for s in live {
                        // Two sessions of one game differ by their file name (= start time).
                        let file = s.session.file_stem().unwrap_or_default().to_string_lossy();
                        let text = format!("{}\n{} \u{b7} {}", name_of(&s.appid), s.appid, file);
                        let label = egui::RichText::new(text).color(theme::ACCENT);
                        if full_selectable(ui, self.selected.as_ref() == Some(&s.session), label).clicked() {
                            clicked = Some(s.session.clone());
                        }
                    }
                    ui.add_space(10.0);
                    ui.label(theme::header_label("Past logs"));
                    // One scan can still list a session that just ended as running.
                    let past: Vec<&PastLog> =
                        self.past.iter().filter(|p| !live.iter().any(|s| s.session == p.session)).collect();
                    for (n, (appid, logs)) in group_by_game(&past).into_iter().enumerate() {
                        let has_sel = logs.iter().any(|p| self.selected.as_ref() == Some(&p.session));
                        egui::CollapsingHeader::new(egui::RichText::new(name_of(appid)).color(theme::ACCENT).strong())
                            .id_salt(appid)
                            .default_open(n == 0 || has_sel)
                            .show(ui, |ui| {
                                for p in logs {
                                    let file = p.session.file_stem().unwrap_or_default().to_string_lossy();
                                    let label = egui::RichText::new(file.into_owned()).color(theme::DIM);
                                    if full_selectable(ui, self.selected.as_ref() == Some(&p.session), label).clicked() {
                                        clicked = Some(p.session.clone());
                                    }
                                }
                            });
                    }
                });
            });
        if clicked.is_some() {
            self.selected = clicked;
        }
        // Follow the selection: a different file replaces the tailed one.
        match &self.selected {
            Some(p) if self.view.as_ref().is_none_or(|v| v.path() != p) => {
                self.view = Some(LogView::new(p.clone()));
            }
            Some(_) => {}
            None => self.view = None,
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::PANEL).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| match (&mut self.view, &self.selected) {
                (Some(view), Some(sel)) => {
                    let is_live = live.iter().any(|s| s.session == *sel);
                    view.show(ui, is_live);
                }
                _ => {
                    ui.label(egui::RichText::new("No logs yet").color(theme::DIM));
                }
            });
    }
}

/// The past logs grouped per game, keeping the input order: with the newest log
/// first, the game with the most recent log comes first, newest first inside it.
fn group_by_game<'a>(past: &[&'a PastLog]) -> Vec<(&'a str, Vec<&'a PastLog>)> {
    let mut groups: Vec<(&str, Vec<&PastLog>)> = vec![];
    for p in past {
        match groups.iter_mut().find(|(a, _)| *a == p.appid) {
            Some((_, v)) => v.push(p),
            None => groups.push((&p.appid, vec![p])),
        }
    }
    groups
}

/// Keep the selection while its file is listed (running or saved: a session
/// that ends just changes lists). Otherwise (first open, or the file was pruned)
/// pick the first live session, else the newest past log, else nothing.
fn reconcile_selection(live: &[LiveSession], past: &[PastLog], selected: &mut Option<PathBuf>) {
    let listed = |p: &PathBuf| live.iter().any(|s| s.session == *p) || past.iter().any(|s| s.session == *p);
    if !selected.as_ref().is_some_and(listed) {
        *selected = live
            .first()
            .map(|s| s.session.clone())
            .or_else(|| past.first().map(|p| p.session.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn tail_reads_appended_bytes_and_keeps_split_utf8_intact() {
        let path = std::env::temp_dir().join(format!("ritz-logview-{}.log", std::process::id()));
        std::fs::write(&path, b"one\ntw").unwrap();
        let mut v = LogView::new(path.clone());
        assert!(v.read_new());
        assert_eq!(v.lines, ["one", "tw"]);

        // A 2-byte char split across two appends decodes once complete.
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"o\n\xC3").unwrap();
        assert!(v.read_new());
        f.write_all(b"\xA9\n").unwrap();
        assert!(v.read_new());
        assert_eq!(v.lines, ["one", "two", "\u{e9}"]);

        // Only the last MAX_BYTES stay in memory.
        f.write_all(&vec![b'x'; MAX_BYTES + 10]).unwrap();
        assert!(v.read_new());
        assert!(v.buf.len() <= MAX_BYTES);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn selection_defaults_stays_on_path_and_falls_back() {
        let ls = |file: &str| LiveSession { appid: "1".into(), session: PathBuf::from(file), pid: 1 };
        let pl = |appid: &str, file: &str| PastLog { appid: appid.into(), session: PathBuf::from(file) };
        let (a, b) = (ls("a.log"), ls("b.log"));
        let past = [pl("1", "p1.log"), pl("2", "p2.log"), pl("1", "p3.log")];
        let p = |f: &str| Some(PathBuf::from(f));

        // Nothing selected: first live session, else newest past log, else none.
        let mut sel = None;
        reconcile_selection(&[a.clone(), b.clone()], &past, &mut sel);
        assert_eq!(sel, p("a.log"));
        let mut sel = None;
        reconcile_selection(&[], &past, &mut sel);
        assert_eq!(sel, p("p1.log"));
        let mut sel = None;
        reconcile_selection(&[], &[], &mut sel);
        assert_eq!(sel, None);

        // Selected session ends: same path, now listed as a past log; nothing jumps.
        let mut sel = p("a.log");
        reconcile_selection(&[a.clone(), b.clone()], &[], &mut sel);
        reconcile_selection(std::slice::from_ref(&b), &[pl("1", "a.log")], &mut sel);
        assert_eq!(sel, p("a.log"));

        // A selected past log stays selected while live sessions exist.
        let mut sel = p("p2.log");
        reconcile_selection(&[a], &past, &mut sel);
        assert_eq!(sel, p("p2.log"));

        // The file vanished (pruned): fall back to the default.
        let mut sel = p("gone.log");
        reconcile_selection(&[b], &past, &mut sel);
        assert_eq!(sel, p("b.log"));
    }

    #[test]
    fn past_logs_group_per_game_by_first_appearance() {
        let pl = |appid: &str, file: &str| PastLog { appid: appid.into(), session: PathBuf::from(file) };
        let past = [pl("2", "n.log"), pl("1", "m.log"), pl("2", "o.log")];
        let refs: Vec<&PastLog> = past.iter().collect();
        let g = group_by_game(&refs);
        let files = |v: &[&PastLog]| v.iter().map(|p| p.session.display().to_string()).collect::<Vec<_>>();
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].0, files(&g[0].1)), ("2", vec!["n.log".to_string(), "o.log".to_string()]));
        assert_eq!((g[1].0, files(&g[1].1)), ("1", vec!["m.log".to_string()]));
    }
}
