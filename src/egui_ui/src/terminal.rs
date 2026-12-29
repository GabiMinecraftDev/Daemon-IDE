use crate::theme;
use crossbeam_channel::{Receiver, Sender, unbounded};
use egui::{Color32, Margin, RichText, Stroke, TextEdit, Ui};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

const CURSOR_POSITION_QUERY: &[u8] = b"\x1b[6n";
const CURSOR_POSITION_REPLY: &[u8] = b"\x1b[1;1R";

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct TerminalState {
    output: String,
    output_filter: AnsiFilter,
    command: String,
    tx: Sender<String>,
    rx: Receiver<String>,
    writer: Option<SharedWriter>,
    _master: Option<Box<dyn MasterPty + Send>>,
    _child: Option<Box<dyn Child + Send + Sync>>,
    error: Option<String>,
    started: bool,
}
impl Default for TerminalState {
    fn default() -> Self {
        let (tx, rx) = unbounded();
        Self {
            output: String::new(),
            output_filter: AnsiFilter::default(),
            command: String::new(),
            tx,
            rx,
            writer: None,
            _master: None,
            _child: None,
            error: None,
            started: false,
        }
    }
}
impl TerminalState {
    pub fn clear(&mut self) {
        self.output.clear();
    }

    fn start_shell(&mut self, workspace_root: &Path) {
        if self.started {
            return;
        }
        self.started = true;

        let pair = match native_pty_system().openpty(PtySize {
            rows: 24,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        }) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        #[cfg(windows)]
        let mut cmd = CommandBuilder::new_default_prog();
        #[cfg(not(windows))]
        let mut cmd =
            CommandBuilder::new(std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()));
        cmd.cwd(workspace_root);
        let child = match pair.slave.spawn_command(cmd) {
            Ok(c) => c,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        drop(pair.slave);
        let mut reader = match pair.master.try_clone_reader() {
            Ok(r) => r,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        let writer = match pair.master.take_writer() {
            Ok(w) => w,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        let tx = self.tx.clone();
        let writer: SharedWriter = Arc::new(Mutex::new(writer));
        let reply_writer = Arc::clone(&writer);
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let mut pending = Vec::new();
            let mut query_tail = Vec::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => {
                        let remaining = String::from_utf8_lossy(&pending).into_owned();
                        if !remaining.is_empty() {
                            let _ = tx.send(remaining);
                        }
                        break;
                    }
                    Ok(n) => {
                        let queries = count_cursor_queries(&mut query_tail, &buf[..n]);
                        if queries > 0 {
                            if let Ok(mut w) = reply_writer.lock() {
                                for _ in 0..queries {
                                    let _ = w.write_all(CURSOR_POSITION_REPLY);
                                }
                                let _ = w.flush();
                            }
                        }
                        let decoded = decode_utf8_chunk(&mut pending, &buf[..n]);
                        if !decoded.is_empty() && tx.send(decoded).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        self.writer = Some(writer);
        self._master = Some(pair.master);
        self._child = Some(child);
    }
    fn send_command(&mut self) {
        let Some(writer) = self.writer.as_ref() else {
            self.error = Some("The shell is not running.".into());
            return;
        };
        let result = match writer.lock() {
            Ok(mut w) => w
                .write_all(self.command.as_bytes())
                .and_then(|()| w.write_all(b"\r"))
                .and_then(|()| w.flush()),
            Err(_) => Err(std::io::Error::other("terminal writer is unavailable")),
        };
        if let Err(error) = result {
            self.error = Some(format!("Failed to send command: {error}"));
            return;
        }
        self.error = None;
        self.command.clear();
    }
}

pub fn render(ui: &mut Ui, state: &mut TerminalState, workspace_root: &Path) {
    state.start_shell(workspace_root);
    while let Ok(s) = state.rx.try_recv() {
        state.output.push_str(&state.output_filter.push(&s));
        if state.output.len() > 70_000 {
            let mut cut = 10_000;
            while !state.output.is_char_boundary(cut) {
                cut += 1;
            }
            state.output.drain(..cut);
        }
    }
    egui::Frame::new()
        .fill(theme::editor())
        .inner_margin(Margin::symmetric(10, 7))
        .stroke(Stroke::new(1.0, theme::border()))
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("TERMINAL")
                            .strong()
                            .size(10.5)
                            .color(theme::text_muted()),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        RichText::new("SYSTEM SHELL")
                            .small()
                            .color(theme::text_muted()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Clear").clicked() {
                            state.output.clear();
                        }
                    });
                });
                ui.add_space(5.0);
                if let Some(err) = &state.error {
                    ui.colored_label(Color32::LIGHT_RED, err);
                }
                let output_height = (ui.available_height() - 34.0).max(20.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), output_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .wheel_scroll_multiplier(egui::Vec2::new(1.5, 1.5))
                            .animated(false)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&state.output)
                                        .monospace()
                                        .size(12.0)
                                        .color(theme::text()),
                                );
                            });
                    },
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("›").color(theme::accent()).strong());
                    let response = ui.add(
                        TextEdit::singleline(&mut state.command)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("Enter command…")
                            .desired_width(f32::INFINITY),
                    );
                    let enter =
                        response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("Run").clicked() || enter {
                        state.send_command();
                        response.request_focus();
                    }
                });
            });
        });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(80));
}

#[derive(Default)]
struct AnsiFilter {
    state: AnsiState,
}

#[derive(Default)]
enum AnsiState {
    #[default]
    Text,
    Escape,
    Csi,
    String,
    StringEscape,
}

impl AnsiFilter {
    fn push(&mut self, input: &str) -> String {
        let mut output = String::with_capacity(input.len());
        for ch in input.chars() {
            self.state = match self.state {
                AnsiState::Text => {
                    if ch == '\x1b' {
                        AnsiState::Escape
                    } else {
                        if ch == '\n' || ch == '\t' || !ch.is_control() {
                            output.push(ch);
                        }
                        AnsiState::Text
                    }
                }
                AnsiState::Escape => match ch {
                    '[' => AnsiState::Csi,
                    ']' | 'P' | 'X' | '^' | '_' => AnsiState::String,
                    _ => AnsiState::Text,
                },
                AnsiState::Csi => {
                    if ('\x40'..='\x7e').contains(&ch) {
                        AnsiState::Text
                    } else {
                        AnsiState::Csi
                    }
                }
                AnsiState::String => match ch {
                    '\x07' => AnsiState::Text,
                    '\x1b' => AnsiState::StringEscape,
                    _ => AnsiState::String,
                },
                AnsiState::StringEscape => {
                    if ch == '\\' {
                        AnsiState::Text
                    } else if ch == '\x1b' {
                        AnsiState::StringEscape
                    } else {
                        AnsiState::String
                    }
                }
            };
        }
        output
    }
}

fn count_cursor_queries(tail: &mut Vec<u8>, bytes: &[u8]) -> usize {
    let mut data = Vec::with_capacity(tail.len() + bytes.len());
    data.extend_from_slice(tail);
    data.extend_from_slice(bytes);
    let count = data
        .windows(CURSOR_POSITION_QUERY.len())
        .filter(|w| *w == CURSOR_POSITION_QUERY)
        .count();
    let keep = data.len().min(CURSOR_POSITION_QUERY.len() - 1);
    tail.clear();
    tail.extend_from_slice(&data[data.len() - keep..]);
    count
}

fn decode_utf8_chunk(pending: &mut Vec<u8>, bytes: &[u8]) -> String {
    pending.extend_from_slice(bytes);
    let mut decoded = String::new();

    loop {
        match std::str::from_utf8(pending) {
            Ok(text) => {
                decoded.push_str(text);
                pending.clear();
                break;
            }
            Err(error) => {
                let valid_up_to = error.valid_up_to();
                decoded.push_str(
                    std::str::from_utf8(&pending[..valid_up_to])
                        .expect("valid_up_to identifies a valid UTF-8 prefix"),
                );
                pending.drain(..valid_up_to);

                match error.error_len() {
                    Some(invalid_len) => {
                        decoded.push(char::REPLACEMENT_CHARACTER);
                        pending.drain(..invalid_len);
                    }
                    None => break,
                }
            }
        }
    }

    decoded
}

#[cfg(test)]
mod tests {
    use super::{AnsiFilter, TerminalState, count_cursor_queries, decode_utf8_chunk};

    #[test]
    fn shell_is_not_started_until_the_terminal_is_rendered() {
        assert!(!TerminalState::default().started);
    }

    #[test]
    fn command_is_preserved_when_the_shell_is_unavailable() {
        let mut state = TerminalState::default();
        state.command = "echo test".into();

        state.send_command();

        assert_eq!(state.command, "echo test");
        assert_eq!(state.error.as_deref(), Some("The shell is not running."));
    }

    #[test]
    fn utf8_characters_split_between_reads_are_preserved() {
        let mut pending = Vec::new();
        let bytes = "café".as_bytes();
        let split = bytes.len() - 1;

        assert_eq!(decode_utf8_chunk(&mut pending, &bytes[..split]), "caf");
        assert_eq!(decode_utf8_chunk(&mut pending, &bytes[split..]), "é");
        assert!(pending.is_empty());
    }

    #[test]
    fn cursor_position_queries_are_detected_across_chunks() {
        let mut tail = Vec::new();

        assert_eq!(count_cursor_queries(&mut tail, b"abc\x1b["), 0);
        assert_eq!(count_cursor_queries(&mut tail, b"6nxx\x1b[6n"), 2);
        assert_eq!(count_cursor_queries(&mut tail, b"plain text"), 0);
    }

    #[test]
    fn ansi_control_sequences_are_filtered_across_chunks() {
        let mut filter = AnsiFilter::default();

        assert_eq!(filter.push("\x1b[31"), "");
        assert_eq!(filter.push("mCafé\x1b[0m "), "Café ");
        assert_eq!(filter.push("\x1b]8;;https://example.com"), "");
        assert_eq!(filter.push("\x1b\\linked\x1b]8;;\x1b\\"), "linked");
    }
}
