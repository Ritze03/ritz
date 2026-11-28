//! The session monitor: a full-window view with a list of the running game
//! sessions on the left and a read-only, monospace, auto-scrolling tail of the
//! selected session's log file on the right. No IPC: the tail just re-reads the
//! file from the last offset. See `superdoc/features/session-logs.md`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ritz_core::logs::LiveSession;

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
    /// read when it ends, after which the content stays as it was.
    fn update(&mut self, ctx: &egui::Context, live: bool) {
        if self.ended {
            return;
        }
        if !live {
            self.read_new();
            self.ended = true;
            return;
        }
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
            if self.ended {
                ui.label(egui::RichText::new("Session ended").color(theme::DIM));
            } else {
                ui.label(egui::RichText::new("Running").color(theme::ACCENT));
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

/// The monitor's state: which session is selected and its tail.
pub struct Monitor {
    selected: Option<LiveSession>,
    view: Option<LogView>,
}

impl Monitor {
    /// `selected` = a session to preselect; `None` picks the first live one.
    pub fn new(selected: Option<LiveSession>) -> Self {
        Self { selected, view: None }
    }

    /// Draw the whole view (session list + log) below the title bar. `live` is
    /// the latest scan; `name_of` maps an app id to its display name. Returns
    /// true when the user pressed Back.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        live: &[LiveSession],
        name_of: impl Fn(&str) -> String,
    ) -> bool {
        let rows = monitor_rows(live, &mut self.selected);
        let sel_path = self.selected.as_ref().map(|s| s.session.clone());
        let (mut back, mut clicked) = (false, None);
        egui::SidePanel::left("monitor_sessions")
            .exact_width(NAV_W)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(theme::PANEL).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                if ui.add(theme::secondary_button("Back")).on_hover_text("Back to settings (Esc)").clicked() {
                    back = true;
                }
                ui.add_space(10.0);
                ui.label(theme::header_label("Running Sessions"));
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (s, is_live) in &rows {
                        // Two sessions of one game differ by their file name (= start time).
                        let file = s.session.file_stem().unwrap_or_default().to_string_lossy();
                        let text = format!(
                            "{}\n{} \u{b7} {}{}",
                            name_of(&s.appid),
                            s.appid,
                            file,
                            if *is_live { "" } else { " \u{b7} ended" }
                        );
                        let color = if *is_live { theme::ACCENT } else { theme::DIM };
                        let label = egui::RichText::new(text).color(color);
                        if full_selectable(ui, sel_path.as_ref() == Some(&s.session), label).clicked() {
                            clicked = Some(s.clone());
                        }
                    }
                });
            });
        if clicked.is_some() {
            self.selected = clicked;
        }
        // Follow the selection: a different session replaces the tailed file.
        match &self.selected {
            Some(s) if self.view.as_ref().is_none_or(|v| v.path() != s.session) => {
                self.view = Some(LogView::new(s.session.clone()));
            }
            Some(_) => {}
            None => self.view = None,
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::PANEL).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| match (&mut self.view, &self.selected) {
                (Some(view), Some(sel)) => {
                    let is_live = rows.iter().any(|(s, l)| *l && s.session == sel.session);
                    view.show(ui, is_live);
                }
                _ => {
                    ui.label(egui::RichText::new("No running sessions").color(theme::DIM));
                }
            });
        back
    }
}

/// The session list's rows as `(session, is_live)`: every live session, plus the
/// selected one if it has ended (kept in place, so the list does not jump). With
/// nothing selected yet, selects the first live session.
fn monitor_rows(live: &[LiveSession], selected: &mut Option<LiveSession>) -> Vec<(LiveSession, bool)> {
    if selected.is_none() {
        *selected = live.first().cloned();
    }
    let mut rows: Vec<_> = live.iter().map(|s| (s.clone(), true)).collect();
    if let Some(sel) = selected {
        if !live.iter().any(|s| s.session == sel.session) {
            rows.push((sel.clone(), false));
            rows.sort_by(|a, b| (&a.0.appid, &a.0.session).cmp(&(&b.0.appid, &b.0.session)));
        }
    }
    rows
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
    fn monitor_rows_default_selection_and_ended_session_stays() {
        let ls = |appid: &str, file: &str| LiveSession {
            appid: appid.into(),
            session: PathBuf::from(file),
            pid: 1,
        };
        let (a, b) = (ls("1", "a.log"), ls("2", "b.log"));

        // Nothing selected: the first live session is picked.
        let mut sel = None;
        let rows = monitor_rows(&[a.clone(), b.clone()], &mut sel);
        assert_eq!(sel, Some(a.clone()));
        assert_eq!(rows, [(a.clone(), true), (b.clone(), true)]);

        // The selected session ended: it stays selected, listed as ended, in place.
        let mut sel = Some(a.clone());
        let rows = monitor_rows(std::slice::from_ref(&b), &mut sel);
        assert_eq!(sel, Some(a.clone()));
        assert_eq!(rows, [(a, false), (b, true)]);

        // Nothing live, nothing selected: empty.
        let mut sel = None;
        assert!(monitor_rows(&[], &mut sel).is_empty() && sel.is_none());
    }
}
