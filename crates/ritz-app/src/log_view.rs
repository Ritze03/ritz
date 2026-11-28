//! The live log window: a read-only, monospace, auto-scrolling tail of a
//! running session's log file. No IPC: it just re-reads the file from the last
//! offset. See `superdoc/features/session-logs.md`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::theme;

/// In-memory ceiling for the viewer: only the last ~1 MB of the file is kept.
// ponytail: the viewer holds the last 1 MiB, not the whole file (a log can be
// 50 MB); older lines scroll out of memory, the file on disk still has them.
const MAX_BYTES: usize = 1 << 20;
/// How often a live view re-reads the file.
const TAIL_EVERY: Duration = Duration::from_millis(500);

pub struct LogView {
    name: String,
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
    pub fn new(name: String, path: PathBuf) -> Self {
        Self { name, path, buf: vec![], offset: 0, lines: vec![], last_read: None, ended: false }
    }

    pub fn path(&self) -> &Path {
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

    /// Show the window. `live` = the session is still running. Returns false
    /// once the user closed it.
    pub fn show(&mut self, ctx: &egui::Context, live: bool) -> bool {
        self.update(ctx, live);
        let mut open = true;
        egui::Window::new(format!("Log \u{2014} {}", self.name))
            .id(egui::Id::new("session_log_view"))
            .open(&mut open)
            .default_size([820.0, 460.0])
            .show(ctx, |ui| {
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
            });
        open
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
        let mut v = LogView::new("g".into(), path.clone());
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
}
