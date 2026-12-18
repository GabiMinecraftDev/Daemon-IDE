use crate::theme;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, RichText, TextEdit, Ui};
use egui::{Margin, Stroke};
use plutonium_engine::{
    EditorBuffer, EditorConfig, EditorState as EngineEditorState, SyntaxEngine, apply_text_edit,
    completion_candidates,
};
use std::cmp;
use std::io;
use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::Arc;

pub struct EditorState {
    engine: EngineEditorState,
    text_edit_id: Option<egui::Id>,
    layout_cache: Option<LayoutCache>,
    line_numbers_cache: Option<LineNumbersCache>,
    large_file_path: Option<String>,
    large_file_start_line: usize,
}

struct LayoutCache {
    text: String,
    path: Option<String>,
    wrap_width: i32,
    galley: Arc<egui::Galley>,
}

struct LineNumbersCache {
    first_line: usize,
    line_count: usize,
    text: String,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            engine: EngineEditorState::default(),
            text_edit_id: None,
            layout_cache: None,
            line_numbers_cache: None,
            large_file_path: None,
            large_file_start_line: 0,
        }
    }
}

impl Deref for EditorState {
    type Target = EngineEditorState;

    fn deref(&self) -> &Self::Target {
        &self.engine
    }
}

impl DerefMut for EditorState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.engine
    }
}

impl EditorState {
    pub fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.open_path(path);
        }
    }

    pub fn save_active(&mut self) -> std::io::Result<()> {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return Ok(());
        };
        if doc.path.is_none() {
            let Some(path) = rfd::FileDialog::new().set_file_name(&doc.title).save_file() else {
                return Ok(());
            };
            doc.path = Some(path);
        }
        self.engine.save_active()
    }

    pub fn save_active_as(&mut self) -> std::io::Result<()> {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return Ok(());
        };
        let Some(path) = rfd::FileDialog::new().set_file_name(&doc.title).save_file() else {
            return Ok(());
        };
        self.engine.save_active_to(path)
    }

    pub fn select_all(&mut self, ctx: &egui::Context) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get(active) else {
            return;
        };
        let Some(id) = self.text_edit_id else {
            return;
        };
        let Some(mut text_edit_state) = TextEdit::load_state(ctx, id) else {
            return;
        };

        let text = if is_large_document(doc.buffer.text()) {
            doc.buffer
                .line_range(self.large_file_start_line, LARGE_FILE_PAGE_LINES)
                .1
        } else {
            doc.buffer.text().to_owned()
        };
        text_edit_state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::select_all_str(&text)));
        TextEdit::store_state(ctx, id, text_edit_state);
        ctx.memory_mut(|memory| memory.request_focus(id));
    }
}

pub fn render(ui: &mut Ui, state: &mut EditorState, height: f32, workspace_root: &Path) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(theme::PANEL)
                .inner_margin(Margin::symmetric(0, 0))
                .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
                .show(ui, |ui| {
                    ui.set_height(40.0);
                    ui.horizontal(|ui| {
                        let mut close = None;
                        let tabs: Vec<_> = state
                            .engine
                            .documents
                            .iter()
                            .enumerate()
                            .map(|(index, doc)| (index, doc.title.clone(), doc.dirty))
                            .collect();
                        let tabs_width = (ui.available_width() - 34.0).max(0.0);
                        egui::ScrollArea::horizontal()
                            .id_salt("editor-tabs")
                            .max_width(tabs_width)
                            .auto_shrink([false, true])
                            .wheel_scroll_multiplier(egui::Vec2::new(1.5, 1.5))
                            .animated(false)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    for (index, title, dirty) in tabs {
                                        let selected = state.engine.active == index;
                                        let tab = egui::Frame::new()
                                            .fill(if selected {
                                                theme::EDITOR
                                            } else {
                                                theme::PANEL
                                            })
                                            .inner_margin(Margin::symmetric(9, 7))
                                            .stroke(Stroke::new(
                                                1.0,
                                                if selected {
                                                    theme::ACCENT
                                                } else {
                                                    theme::BORDER_SOFT
                                                },
                                            ));
                                        tab.show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .selectable_label(
                                                        selected,
                                                        RichText::new(format!(
                                                            "{}{}",
                                                            title,
                                                            if dirty { " ●" } else { "" }
                                                        ))
                                                        .size(12.0),
                                                    )
                                                    .clicked()
                                                {
                                                    state.engine.active = index;
                                                }
                                                if ui.small_button("×").clicked() {
                                                    close = Some(index);
                                                }
                                            });
                                        });
                                    }
                                });
                            });
                        if let Some(i) = close {
                            state.engine.documents.remove(i);
                            state.engine.active = state
                                .engine
                                .active
                                .min(state.engine.documents.len().saturating_sub(1));
                        }
                        let add = egui::Button::new(
                            RichText::new("+").size(14.0).color(theme::TEXT_MUTED),
                        )
                        .fill(theme::PANEL)
                        .stroke(Stroke::NONE)
                        .min_size(egui::vec2(30.0, 30.0));
                        if ui.add(add).clicked() {
                            state.request_new_file();
                        }
                    });
                });
            if state.creating_new_file {
                render_new_file_prompt(ui, state, workspace_root);
            } else {
                let active = state.engine.active;
                let engine = &mut state.engine;
                let text_edit_id = &mut state.text_edit_id;
                let layout_cache = &mut state.layout_cache;
                let line_numbers_cache = &mut state.line_numbers_cache;
                let large_file_path = &mut state.large_file_path;
                let large_file_start_line = &mut state.large_file_start_line;
                if let Some(doc) = engine.documents.get_mut(active) {
                    egui::Frame::new()
                        .fill(theme::EDITOR)
                        .inner_margin(Margin::symmetric(8, 4))
                        .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
                        .show(ui, |ui| {
                            ui.set_min_height(ui.available_height());
                            let line_count = doc.buffer.line_count();
                            let path_key = doc
                                .path
                                .as_ref()
                                .map(|path| path.to_string_lossy().into_owned());
                            if *large_file_path != path_key {
                                *large_file_path = path_key;
                                *large_file_start_line = 0;
                            }
                            let large_document = is_large_document(doc.buffer.text());
                            let page_start_line = if large_document {
                                let last_page_start = line_count.saturating_sub(1)
                                    / LARGE_FILE_PAGE_LINES
                                    * LARGE_FILE_PAGE_LINES;
                                *large_file_start_line = (*large_file_start_line
                                    / LARGE_FILE_PAGE_LINES
                                    * LARGE_FILE_PAGE_LINES)
                                    .min(last_page_start);
                                *large_file_start_line
                            } else {
                                0
                            };
                            if large_document {
                                ui.horizontal(|ui| {
                                    if ui
                                        .add_enabled(
                                            page_start_line > 0,
                                            egui::Button::new("Previous chunk"),
                                        )
                                        .clicked()
                                    {
                                        *large_file_start_line =
                                            page_start_line.saturating_sub(LARGE_FILE_PAGE_LINES);
                                    }
                                    let page_end_line = cmp::min(
                                        page_start_line + LARGE_FILE_PAGE_LINES,
                                        line_count,
                                    );
                                    ui.label(format!(
                                        "Lines {}–{} of {}",
                                        page_start_line + 1,
                                        page_end_line,
                                        line_count
                                    ));
                                    if ui
                                        .add_enabled(
                                            page_end_line < line_count,
                                            egui::Button::new("Next chunk"),
                                        )
                                        .clicked()
                                    {
                                        *large_file_start_line =
                                            page_start_line + LARGE_FILE_PAGE_LINES;
                                    }
                                });
                            }
                            let (page_start_char, page_text) = if large_document {
                                let (start_char, text) = doc
                                    .buffer
                                    .line_range(page_start_line, LARGE_FILE_PAGE_LINES);
                                (start_char, text)
                            } else {
                                (0, doc.buffer.text().to_owned())
                            };
                            let page_line_count = if large_document {
                                cmp::min(
                                    line_count.saturating_sub(page_start_line),
                                    LARGE_FILE_PAGE_LINES,
                                )
                            } else {
                                line_count
                            };
                            let scroll_height = ui.available_height();
                            egui::ScrollArea::vertical()
                                .id_salt("editor-content")
                                .max_height(scroll_height)
                                .wheel_scroll_multiplier(egui::Vec2::new(1.5, 1.5))
                                .animated(false)
                                .show(ui, |ui| {
                                    ui.set_min_height(scroll_height);
                                    ui.horizontal(|ui| {
                                    let line_numbers =
                                        cached_line_numbers(
                                            line_numbers_cache,
                                            page_start_line,
                                            page_line_count,
                                        );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line_numbers)
                                                .font(FontId::monospace(13.0))
                                                .color(theme::TEXT_MUTED),
                                        )
                                        .selectable(false),
                                    );
                                    let path = doc.path.as_deref();
                                    let syntax = &engine.syntax;
                                    let mut layouter =
                                        |ui: &Ui, buffer: &dyn egui::TextBuffer, wrap_width| {
                                            cached_syntax_galley(
                                                ui,
                                                syntax,
                                                path,
                                                buffer.as_str(),
                                                wrap_width,
                                                layout_cache,
                                            )
                                        };
                                    let extension = doc
                                        .path
                                        .as_deref()
                                        .and_then(Path::extension)
                                        .and_then(|extension| extension.to_str());
                                    let output = if large_document {
                                        let original_page = page_text.to_string();
                                        let mut page_buffer = EditorBuffer::from_text(&page_text);
                                        let output = {
                                            let mut page_text_buffer = PlutoniumTextBuffer {
                                                buffer: &mut page_buffer,
                                                config: &engine.config,
                                                extension,
                                            };
                                            TextEdit::multiline(&mut page_text_buffer)
                                                .font(TextStyleOrMono::font())
                                                .code_editor()
                                                .desired_rows(page_line_count)
                                                .desired_width(f32::INFINITY)
                                                .lock_focus(true)
                                                .id_source(("main-editor", page_start_line))
                                                .layouter(&mut layouter)
                                                .show(ui)
                                        };
                                        if output.response.changed() {
                                            if let Err(error) = apply_page_edit(
                                                &mut doc.buffer,
                                                page_start_char,
                                                &original_page,
                                                page_buffer.text(),
                                            ) {
                                                eprintln!(
                                                    "[EDITOR] Could not apply paged edit: {error}"
                                                );
                                            }
                                        }
                                        output
                                    } else {
                                        let mut text_buffer = PlutoniumTextBuffer {
                                            buffer: &mut doc.buffer,
                                            config: &engine.config,
                                            extension,
                                        };
                                        TextEdit::multiline(&mut text_buffer)
                                            .font(TextStyleOrMono::font())
                                            .code_editor()
                                            .desired_rows(page_line_count)
                                            .desired_width(f32::INFINITY)
                                            .lock_focus(true)
                                            .id_source(("main-editor", page_start_line))
                                            .layouter(&mut layouter)
                                            .show(ui)
                                    };
                                    *text_edit_id = Some(output.response.id);
                                    if output.response.changed() {
                                        doc.dirty = true;
                                    }

                                    let cursor =
                                        output.cursor_range.and_then(|range| range.single());
                                    let completion = if output.response.has_focus()
                                        && line_count <= MAX_ASSIST_LINE_COUNT
                                        && doc.buffer.text().len() <= MAX_HIGHLIGHTED_FILE_BYTES
                                    {
                                        cursor.map(|cursor| {
                                            completion_candidates(
                                                doc.buffer.text(),
                                                cursor.index.0,
                                                extension,
                                            )
                                        })
                                    } else {
                                        None
                                    };
                                    let mut selected_completion = None;
                                    if output.response.has_focus()
                                        && let Some((_, suggestions)) = completion
                                            .as_ref()
                                            .filter(|(_, suggestions)| !suggestions.is_empty())
                                    {
                                        egui::Area::new(ui.make_persistent_id((
                                            "editor-completions",
                                            output.response.id,
                                        )))
                                        .order(egui::Order::Foreground)
                                        .fixed_pos(
                                            output.response.rect.left_top()
                                                + egui::vec2(18.0, 20.0),
                                        )
                                        .show(
                                            ui.ctx(),
                                            |ui| {
                                                egui::Frame::popup(ui.style()).show(ui, |ui| {
                                                    ui.set_min_width(150.0);
                                                    for suggestion in suggestions {
                                                        if ui
                                                            .selectable_label(false, suggestion)
                                                            .clicked()
                                                        {
                                                            selected_completion =
                                                                Some(suggestion.clone());
                                                        }
                                                    }
                                                    ui.small("Tab pour compléter");
                                                });
                                            },
                                        );
                                    }
                                    if let (Some((range, _)), Some(suggestion)) =
                                        (completion, selected_completion)
                                    {
                                        let cursor = range.start + suggestion.chars().count();
                                        match doc.buffer.apply_edit(range, &suggestion) {
                                            Ok(()) => {
                                                doc.dirty = true;
                                                if let Some(mut edit_state) = TextEdit::load_state(
                                                    ui.ctx(),
                                                    output.response.id,
                                                ) {
                                                    edit_state.cursor.set_char_range(Some(
                                                        egui::text::CCursorRange::one(
                                                            egui::text::CCursor::new(cursor),
                                                        ),
                                                    ));
                                                    TextEdit::store_state(
                                                        ui.ctx(),
                                                        output.response.id,
                                                        edit_state,
                                                    );
                                                    ui.ctx().memory_mut(|memory| {
                                                        memory.request_focus(output.response.id)
                                                    });
                                                }
                                            }
                                            Err(error) => {
                                                eprintln!(
                                                    "[EDITOR] Could not apply completion: {error}"
                                                );
                                            }
                                        }
                                    }
                                });
                                });
                        });
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Daemon IDE")
                                .size(30.0)
                                .strong()
                                .color(Color32::from_rgb(145, 171, 235)),
                        );
                    });
                }
            }
        },
    );
}

fn render_new_file_prompt(ui: &mut Ui, state: &mut EditorState, workspace_root: &Path) {
    let mut create = false;
    let mut cancel = false;

    ui.centered_and_justified(|ui| {
        egui::Frame::new()
            .fill(theme::PANEL)
            .inner_margin(Margin::same(20))
            .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
            .show(ui, |ui| {
                ui.set_min_width(360.0);
                ui.vertical(|ui| {
                    ui.heading("Create new file");
                    ui.label(
                        RichText::new(format!("Workspace: {}", workspace_root.display()))
                            .small()
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(8.0);
                    let response = ui.add(
                        TextEdit::singleline(&mut state.new_file_name)
                            .id_salt("new-file-name")
                            .hint_text("filename.rs")
                            .desired_width(f32::INFINITY),
                    );
                    if state.focus_new_file_name {
                        response.request_focus();
                        state.focus_new_file_name = false;
                    }
                    if response.changed() {
                        state.new_file_error = None;
                    }
                    if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter))
                    {
                        create = true;
                    }
                    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                        cancel = true;
                    }
                    if let Some(error) = &state.new_file_error {
                        ui.colored_label(Color32::LIGHT_RED, error);
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() {
                            create = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            });
    });

    if create {
        if let Err(error) = state.create_named_file(workspace_root) {
            state.new_file_error = Some(if error.kind() == io::ErrorKind::AlreadyExists {
                "A file with this name already exists.".to_owned()
            } else {
                format!("Could not create file: {error}")
            });
        }
    } else if cancel {
        state.creating_new_file = false;
        state.new_file_name.clear();
        state.new_file_error = None;
    }
}

struct TextStyleOrMono;
impl TextStyleOrMono {
    fn font() -> egui::TextStyle {
        egui::TextStyle::Monospace
    }
}

struct PlutoniumTextBuffer<'a> {
    buffer: &'a mut EditorBuffer,
    config: &'a EditorConfig,
    extension: Option<&'a str>,
}

impl egui::TextBuffer for PlutoniumTextBuffer<'_> {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        self.buffer.text()
    }

    fn insert_text(&mut self, text: &str, char_index: egui::text::CharIndex) -> usize {
        match apply_text_edit(self.buffer, self.config, text, char_index.0, self.extension) {
            Ok(advance) => advance,
            Err(error) => {
                eprintln!("[EDITOR] Could not apply text edit: {error}");
                0
            }
        }
    }

    fn delete_char_range(&mut self, char_range: std::ops::Range<egui::text::CharIndex>) {
        self.buffer
            .delete_char_range(char_range.start.0..char_range.end.0);
    }

    fn clear(&mut self) {
        self.buffer.replace_text("");
    }

    fn replace_with(&mut self, text: &str) {
        self.buffer.replace_text(text);
    }

    fn take(&mut self) -> String {
        self.buffer.take_text()
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<PlutoniumTextBuffer<'static>>()
    }
}

fn syntax_layout_job(
    syntax: &SyntaxEngine,
    path: Option<&Path>,
    text: &str,
    wrap_width: f32,
) -> LayoutJob {
    if is_large_document(text) {
        return plain_text_layout_job(text, wrap_width);
    }

    let Some(highlighted) = syntax.highlight_all_for_path(text, path) else {
        return plain_text_layout_job(text, wrap_width);
    };

    let mut job = LayoutJob {
        wrap: egui::text::TextWrapping {
            max_width: wrap_width,
            ..Default::default()
        },
        keep_trailing_whitespace: true,
        ..Default::default()
    };
    for segment in highlighted.into_iter().flatten() {
        job.append(
            &segment.text,
            0.0,
            TextFormat {
                font_id: FontId::monospace(13.0),
                color: Color32::from_rgb(
                    segment.foreground[0],
                    segment.foreground[1],
                    segment.foreground[2],
                ),
                ..Default::default()
            },
        );
    }
    job
}

const MAX_HIGHLIGHTED_FILE_BYTES: usize = 512 * 1024;
const MAX_HIGHLIGHTED_FILE_LINES: usize = 10_000;
const MAX_ASSIST_LINE_COUNT: usize = 10_000;

fn is_large_document(text: &str) -> bool {
    text.len() > MAX_HIGHLIGHTED_FILE_BYTES
        || text
            .bytes()
            .filter(|byte| *byte == b'\n')
            .take(MAX_HIGHLIGHTED_FILE_LINES)
            .count()
            >= MAX_HIGHLIGHTED_FILE_LINES
}

fn plain_text_layout_job(text: &str, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::simple(
        text.to_owned(),
        FontId::monospace(13.0),
        theme::TEXT,
        wrap_width,
    );
    job.keep_trailing_whitespace = true;
    job
}

fn cached_syntax_galley(
    ui: &Ui,
    syntax: &SyntaxEngine,
    path: Option<&Path>,
    text: &str,
    wrap_width: f32,
    cache: &mut Option<LayoutCache>,
) -> Arc<egui::Galley> {
    let path = path.map(|path| path.to_string_lossy().into_owned());
    let wrap_width = (wrap_width * 2.0).round() as i32;

    if let Some(cached) = cache
        && cached.text == text
        && cached.path == path
        && cached.wrap_width == wrap_width
    {
        return Arc::clone(&cached.galley);
    }

    let job = syntax_layout_job(
        syntax,
        path.as_deref().map(Path::new),
        text,
        wrap_width as f32 / 2.0,
    );
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    *cache = Some(LayoutCache {
        text: text.to_owned(),
        path,
        wrap_width,
        galley: Arc::clone(&galley),
    });
    galley
}

fn cached_line_numbers(
    cache: &mut Option<LineNumbersCache>,
    first_line: usize,
    line_count: usize,
) -> &str {
    if cache
        .as_ref()
        .is_none_or(|cached| cached.first_line != first_line || cached.line_count != line_count)
    {
        *cache = Some(LineNumbersCache {
            first_line,
            line_count,
            text: (first_line + 1..=first_line + line_count)
                .map(|line| format!("{line:>4}"))
                .collect::<Vec<_>>()
                .join("\n"),
        });
    }

    &cache
        .as_ref()
        .expect("line numbers cache was initialized")
        .text
}

const LARGE_FILE_PAGE_LINES: usize = 500;

fn apply_page_edit(
    buffer: &mut EditorBuffer,
    page_start_char: usize,
    original: &str,
    edited: &str,
) -> Result<(), plutonium_engine::EditorError> {
    let original_chars: Vec<_> = original.chars().collect();
    let edited_chars: Vec<_> = edited.chars().collect();
    let prefix_len = original_chars
        .iter()
        .zip(&edited_chars)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix_len = original_chars[prefix_len..]
        .iter()
        .rev()
        .zip(edited_chars[prefix_len..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    let replacement: String = edited_chars[prefix_len..edited_chars.len() - suffix_len]
        .iter()
        .collect();
    let range = page_start_char + prefix_len..page_start_char + original_chars.len() - suffix_len;

    buffer.apply_edit(range, &replacement)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::TextBuffer;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn file_name_validation_rejects_empty_and_path_components() {
        assert!(plutonium_engine::validate_file_name("  ").is_err());
        assert!(plutonium_engine::validate_file_name("../outside.rs").is_err());
        assert!(plutonium_engine::validate_file_name("nested/file.rs").is_err());
        assert_eq!(
            plutonium_engine::validate_file_name("main.rs").unwrap(),
            "main.rs"
        );
    }

    #[test]
    fn creating_named_file_adds_an_open_document_without_overwriting() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "daemon-ide-new-file-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir(&root).expect("temporary workspace should be created");

        let mut state = EditorState::default();
        state.request_new_file();
        state.new_file_name = "main.rs".to_owned();
        state
            .create_named_file(&root)
            .expect("new file should be created");

        let path = root.join("main.rs");
        assert!(path.is_file());
        assert_eq!(
            state.documents[state.active].path.as_deref(),
            Some(path.as_path())
        );
        assert_eq!(state.documents[state.active].title, "main.rs");
        assert_eq!(state.documents[state.active].buffer.text(), "");

        state.request_new_file();
        state.new_file_name = "main.rs".to_owned();
        assert_eq!(
            state
                .create_named_file(&root)
                .expect_err("existing file should not be overwritten")
                .kind(),
            io::ErrorKind::AlreadyExists
        );

        std::fs::remove_file(path).expect("test file should be removed");
        std::fs::remove_dir(root).expect("temporary workspace should be removed");
    }

    #[test]
    fn typed_opening_bracket_inserts_pair_and_skips_existing_closer() {
        let mut buffer = EditorBuffer::new();
        let config = EditorConfig::default();
        let mut adapter = PlutoniumTextBuffer {
            buffer: &mut buffer,
            config: &config,
            extension: None,
        };

        assert_eq!(adapter.insert_text("(", egui::text::CharIndex(0)), 1);
        assert_eq!(adapter.as_str(), "()");
        assert_eq!(adapter.insert_text(")", egui::text::CharIndex(1)), 1);
        assert_eq!(adapter.as_str(), "()");
    }

    #[test]
    fn newline_indents_inside_open_block() {
        let mut buffer = EditorBuffer::from_text("fn main() {");
        let config = EditorConfig::default();
        let mut adapter = PlutoniumTextBuffer {
            buffer: &mut buffer,
            config: &config,
            extension: Some("rs"),
        };

        adapter.insert_text("\n", egui::text::CharIndex(11));

        assert_eq!(adapter.as_str(), "fn main() {\n    ");
    }

    #[test]
    fn newline_inside_auto_pair_places_closer_at_outer_indent() {
        let mut buffer = EditorBuffer::from_text("{}");
        let config = EditorConfig::default();
        let mut adapter = PlutoniumTextBuffer {
            buffer: &mut buffer,
            config: &config,
            extension: Some("rs"),
        };

        assert_eq!(
            adapter.insert_text("\n", egui::text::CharIndex(1)),
            1 + config.tab_size
        );
        assert_eq!(adapter.as_str(), "{\n    \n}");
    }

    #[test]
    fn tab_completes_matching_language_keyword() {
        let mut buffer = EditorBuffer::from_text("ma");
        let config = EditorConfig::default();
        let mut adapter = PlutoniumTextBuffer {
            buffer: &mut buffer,
            config: &config,
            extension: Some("rs"),
        };

        assert_eq!(
            adapter.insert_text("\t", egui::text::CharIndex(2)),
            "match".chars().count() - 2
        );
        assert_eq!(adapter.as_str(), "match");
    }

    #[test]
    fn syntax_layout_retains_source_text_and_token_sections() {
        let syntax = SyntaxEngine::new();
        let job = syntax_layout_job(&syntax, Some(Path::new("sample.rs")), "fn main() {}", 400.0);

        assert_eq!(job.text, "fn main() {}");
        assert!(job.sections.len() > 1);
    }

    #[test]
    fn large_documents_skip_expensive_syntax_tokenization() {
        let syntax = SyntaxEngine::new();
        let text = "fn main() {}\n".repeat(MAX_HIGHLIGHTED_FILE_LINES + 1);
        let job = syntax_layout_job(&syntax, Some(Path::new("sample.rs")), &text, 400.0);

        assert_eq!(job.text, text);
        assert_eq!(job.sections.len(), 1);
    }

    #[test]
    fn paged_edits_update_only_the_selected_range_of_the_document() {
        let mut buffer = EditorBuffer::from_text("before\nfirst\nsecond\nafter");
        let (page_start_char, page) = buffer.line_range(1, 2);

        apply_page_edit(&mut buffer, page_start_char, &page, "first!\nsecond\n").unwrap();

        assert_eq!(buffer.text(), "before\nfirst!\nsecond\nafter");
    }

    #[test]
    fn paged_edits_can_change_the_number_of_lines() {
        let mut buffer = EditorBuffer::from_text("before\nfirst\nsecond\nafter");
        let (page_start_char, page) = buffer.line_range(1, 2);

        apply_page_edit(&mut buffer, page_start_char, &page, "first\ninserted\n").unwrap();

        assert_eq!(buffer.text(), "before\nfirst\ninserted\nafter");
    }
}
