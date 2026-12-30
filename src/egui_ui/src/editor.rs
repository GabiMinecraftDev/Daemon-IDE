use crate::find_panel::{self, FindAction, SearchKey, SearchState};
use crate::minimap::{self, MINIMAP_WIDTH, MinimapLine, MinimapView};
use crate::theme;
use egui::text::{CCursor, CCursorRange, CharIndex, LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, FontId, Id, Margin, Pos2, Rect, RichText, Sense, Shape, Stroke,
};
use egui::{CornerRadius, StrokeKind, TextEdit, Ui, pos2, vec2};
use plutonium_engine::search;
use plutonium_engine::{
    Document, EditorBuffer, EditorConfig, EditorState as EngineEditorState, FoldRegion,
    SyntaxEngine, apply_text_edit, completion_candidates, find_bracket_match, fold_regions,
    format_text, hidden_line_ranges, is_line_hidden, region_starting_at,
};
use std::cmp;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::ops::{Deref, DerefMut, Range};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorInfo {
    pub anchor: usize,
    pub head: usize,
    pub line: usize,
    pub column: usize,
    pub selected_chars: usize,
    pub selected_lines: usize,
}

impl Default for CursorInfo {
    fn default() -> Self {
        Self {
            anchor: 0,
            head: 0,
            line: 1,
            column: 1,
            selected_chars: 0,
            selected_lines: 0,
        }
    }
}

impl CursorInfo {
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
}

#[derive(Default)]
pub struct GoToLine {
    pub open: bool,
    pub input: String,
    pub focus: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy)]
struct PendingSelection {
    anchor: usize,
    head: usize,
    focus_editor: bool,
}

#[derive(Clone, Copy)]
struct FoldTrack {
    document: u64,
    revision: u64,
    line_count: usize,
    cursor_line: usize,
}

struct FoldCache {
    document: u64,
    revision: u64,
    extension: Option<String>,
    regions: Arc<Vec<FoldRegion>>,
}

struct BracketCache {
    document: u64,
    revision: u64,
    cursor: usize,
    pair: Option<(usize, usize)>,
}

pub struct EditorState {
    engine: EngineEditorState,
    text_edit_id: Option<egui::Id>,
    text_edit_ids: HashMap<u64, HashSet<egui::Id>>,
    layout_cache: Option<LayoutCache>,
    large_file_document: Option<u64>,
    large_file_start_line: usize,
    pub pending_close: Option<u64>,
    pub go_to_line: GoToLine,
    pub search: SearchState,
    pub show_minimap: bool,
    cursor: CursorInfo,
    pending_selection: Option<PendingSelection>,
    pending_scroll_y: Option<f32>,
    multi: Vec<(usize, usize)>,
    multi_revision: u64,
    fold_track: Option<FoldTrack>,
    fold_cache: Option<FoldCache>,
    bracket_cache: Option<BracketCache>,
    notice: Option<(String, Instant)>,
    font_size: f32,
    word_wrap: bool,
    line_numbers: bool,
}

struct LayoutCache {
    document: u64,
    path: Option<String>,
    wrap_width: i32,
    hidden_key: u64,
    font_size: i32,
    word_wrap: bool,
    galley: Arc<egui::Galley>,
    minimap: Option<Arc<Vec<MinimapLine>>>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            engine: EngineEditorState::default(),
            text_edit_id: None,
            text_edit_ids: HashMap::new(),
            layout_cache: None,
            large_file_document: None,
            large_file_start_line: 0,
            pending_close: None,
            go_to_line: GoToLine::default(),
            search: SearchState::default(),
            show_minimap: true,
            cursor: CursorInfo::default(),
            pending_selection: None,
            pending_scroll_y: None,
            multi: Vec::new(),
            multi_revision: 0,
            fold_track: None,
            fold_cache: None,
            bracket_cache: None,
            notice: None,
            font_size: 14.0,
            word_wrap: true,
            line_numbers: true,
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

fn extension_of(document: &Document) -> Option<String> {
    document
        .path
        .as_deref()
        .and_then(Path::extension)
        .and_then(|extension| extension.to_str())
        .map(str::to_owned)
}

fn replace_with_minimal_diff(
    buffer: &mut EditorBuffer,
    edited: &str,
) -> Result<(), plutonium_engine::EditorError> {
    let original = buffer.text().to_owned();
    apply_page_edit(buffer, 0, &original, edited)
}

impl EditorState {
    pub fn set_font_size(&mut self, font_size: f32) {
        let font_size = font_size.clamp(10.0, 24.0);
        if (self.font_size - font_size).abs() > f32::EPSILON {
            self.font_size = font_size;
            self.layout_cache = None;
        }
    }

    pub fn set_word_wrap(&mut self, enabled: bool) {
        if self.word_wrap != enabled {
            self.word_wrap = enabled;
            self.layout_cache = None;
        }
    }

    pub fn set_line_numbers(&mut self, enabled: bool) {
        self.line_numbers = enabled;
    }

    pub fn set_minimap(&mut self, enabled: bool) {
        self.show_minimap = enabled;
    }

    pub fn auto_save_dirty(&mut self) -> io::Result<()> {
        let mut first_error = None;
        for index in self.engine.unsaved_document_indices() {
            let path = self.engine.documents[index].path.clone();
            if let Some(path) = path {
                let content = self.engine.documents[index].buffer.text();
                if let Err(error) = fs::write(path, content) {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                } else {
                    self.engine.documents[index].dirty = false;
                }
            }
        }
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    pub fn text_edit_id(&self) -> Option<egui::Id> {
        self.text_edit_id
    }

    pub fn cursor_info(&self) -> CursorInfo {
        self.cursor
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice
            .as_ref()
            .filter(|(_, since)| since.elapsed() < Duration::from_secs(4))
            .map(|(message, _)| message.as_str())
    }

    pub fn set_notice(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), Instant::now()));
    }

    pub fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            self.open_path(path);
        }
    }

    pub fn open_path(&mut self, path: std::path::PathBuf) {
        if let Err(error) = self.engine.open_path(path) {
            self.set_notice(format!("Could not open file: {error}"));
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

    pub fn notify_save_error(&mut self, error: &io::Error) {
        self.set_notice(format!("Could not save: {error}"));
    }

    pub fn save_document(&mut self, index: usize) -> bool {
        if index >= self.engine.documents.len() {
            return true;
        }
        self.engine.active = index;
        if let Err(error) = self.save_active() {
            self.notify_save_error(&error);
        }
        !self.engine.documents[index].dirty
    }

    pub fn save_all(&mut self) -> bool {
        let previous = self.engine.active;
        let mut all_saved = true;
        for index in self.engine.unsaved_document_indices() {
            all_saved &= self.save_document(index);
        }
        self.engine.active = previous.min(self.engine.documents.len().saturating_sub(1));
        all_saved
    }

    pub fn request_close(&mut self, index: usize, ctx: &egui::Context) {
        let Some(document) = self.engine.documents.get(index) else {
            return;
        };
        if document.dirty {
            self.pending_close = Some(document.id);
        } else {
            self.close_document(index, ctx);
        }
    }

    pub fn close_active(&mut self, ctx: &egui::Context) {
        self.request_close(self.engine.active, ctx);
    }

    pub fn close_document(&mut self, index: usize, ctx: &egui::Context) {
        let Some(document) = self.engine.documents.get(index) else {
            return;
        };
        let document_id = document.id;
        let was_active = index == self.engine.active;
        self.engine.close_document(index);
        self.release_document_memory(document_id, was_active, ctx);
    }

    fn release_document_memory(
        &mut self,
        document_id: u64,
        was_active: bool,
        ctx: &egui::Context,
    ) {
        let text_edit_ids = self.text_edit_ids.remove(&document_id).unwrap_or_default();
        let active_text_edit_closed = self
            .text_edit_id
            .is_some_and(|id| text_edit_ids.contains(&id));
        if !text_edit_ids.is_empty() {
            ctx.data_mut(|data| {
                for id in &text_edit_ids {
                    data.remove::<egui::text_edit::TextEditState>(*id);
                }
            });
        }
        if active_text_edit_closed {
            self.text_edit_id = None;
            self.cursor = CursorInfo::default();
        }
        if self
            .layout_cache
            .as_ref()
            .is_some_and(|cache| cache.document == document_id)
        {
            self.layout_cache = None;
        }
        if self
            .fold_cache
            .as_ref()
            .is_some_and(|cache| cache.document == document_id)
        {
            self.fold_cache = None;
        }
        if self
            .bracket_cache
            .as_ref()
            .is_some_and(|cache| cache.document == document_id)
        {
            self.bracket_cache = None;
        }
        if self
            .fold_track
            .is_some_and(|track| track.document == document_id)
        {
            self.fold_track = None;
        }
        if self.large_file_document == Some(document_id) {
            self.large_file_document = None;
            self.large_file_start_line = 0;
        }
        if was_active
            || self
                .search
                .key
                .as_ref()
                .is_some_and(|key| key.document == document_id)
        {
            self.search.matches = Vec::new();
            self.search.current = None;
            self.search.key = None;
        }
        if was_active {
            self.multi = Vec::new();
            self.pending_selection = None;
        }
        if self.pending_close == Some(document_id) {
            self.pending_close = None;
        }
    }

    pub fn select_all(&mut self, ctx: &egui::Context) {
        self.multi.clear();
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

    pub fn undo(&mut self) {
        self.history_step(true);
    }

    pub fn redo(&mut self) {
        self.history_step(false);
    }

    fn history_step(&mut self, undo: bool) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return;
        };
        if doc.read_only {
            self.set_notice("Read-only mode: the document cannot be modified");
            return;
        }
        let changed = if undo {
            doc.buffer.undo()
        } else {
            doc.buffer.redo()
        };
        if !changed {
            return;
        }
        doc.dirty = true;
        doc.folded_lines.clear();
        let cursor = doc.buffer.history_cursor().unwrap_or(0);
        self.multi.clear();
        self.select_range(cursor, cursor, true);
    }

    pub fn select_range(&mut self, anchor: usize, head: usize, focus_editor: bool) {
        self.unfold_char(head);
        self.pending_selection = Some(PendingSelection {
            anchor,
            head,
            focus_editor,
        });
    }

    fn unfold_char(&mut self, char_index: usize) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return;
        };
        if doc.folded_lines.is_empty() {
            return;
        }
        let line = doc.buffer.line_col(char_index).0;
        let regions = fold_regions(doc.buffer.text(), extension_of(doc).as_deref());
        unfold_line(&mut doc.folded_lines, &regions, line);
    }

    pub fn open_go_to_line(&mut self) {
        self.go_to_line.open = true;
        self.go_to_line.focus = true;
        self.go_to_line.error = None;
        self.go_to_line.input = self.cursor.line.to_string();
    }

    pub fn submit_go_to_line(&mut self) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get(active) else {
            self.go_to_line.open = false;
            return;
        };
        let total = doc.buffer.line_count();
        let input = self.go_to_line.input.trim().to_owned();
        let mut parts = input.splitn(2, [':', ',']);
        let line = parts
            .next()
            .and_then(|part| part.trim().parse::<usize>().ok());
        let column = parts
            .next()
            .map(|part| part.trim().parse::<usize>().ok())
            .unwrap_or(Some(1));

        let (Some(line), Some(column)) = (line, column) else {
            self.go_to_line.error = Some("Enter a line number, e.g. 42 or 42:7".to_owned());
            self.go_to_line.focus = true;
            return;
        };
        if line == 0 || line > total {
            self.go_to_line.error = Some(format!("The line must be between 1 and {total}"));
            self.go_to_line.focus = true;
            return;
        }
        let line_index = line - 1;
        let target = doc.buffer.line_start(line_index)
            + column
                .saturating_sub(1)
                .min(doc.buffer.line_len(line_index));
        self.go_to_line.open = false;
        self.go_to_line.error = None;
        self.multi.clear();
        self.select_range(target, target, true);
    }

    pub fn open_find(&mut self, with_replace: bool) {
        self.search.open = true;
        self.search.replace_visible = with_replace || self.search.replace_visible;
        self.search.focus_query = true;

        let selection = self.cursor.range();
        let active = self.engine.active;
        if let Some(doc) = self.engine.documents.get(active)
            && !selection.is_empty()
            && selection.len() <= 200
        {
            let selected = doc.buffer.slice_chars(selection);
            if !selected.contains('\n') {
                self.search.query = selected;
            }
        }
        self.search.key = None;
    }

    pub fn close_find(&mut self, ctx: &egui::Context) {
        self.search.open = false;
        if let Some(id) = self.text_edit_id {
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
    }

    fn refresh_search(&mut self) {
        if !self.search.open {
            return;
        }
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get(active) else {
            return;
        };
        let key = SearchKey {
            document: doc.id,
            revision: doc.buffer.revision(),
            query: self.search.query.clone(),
            options: self.search.options,
        };
        if self.search.key.as_ref() == Some(&key) {
            return;
        }
        match search::find_all(doc.buffer.text(), &key.query, key.options) {
            Ok(matches) => {
                self.search.matches = matches;
                self.search.error = None;
            }
            Err(error) => {
                self.search.matches.clear();
                self.search.error = Some(error.to_string());
            }
        }
        self.search.key = Some(key);
        self.sync_current_match();
    }

    fn sync_current_match(&mut self) {
        let selection = self.cursor.range();
        self.search.current = self
            .search
            .matches
            .iter()
            .position(|found| found.start == selection.start && found.end == selection.end);
    }

    pub fn find_step(&mut self, forward: bool, from_start: bool) {
        self.refresh_search();
        if self.search.matches.is_empty() {
            return;
        }
        let selection = self.cursor.range();
        let matches = &self.search.matches;
        let index = if forward {
            let from = if from_start {
                selection.start
            } else {
                selection.end
            };
            matches
                .iter()
                .position(|found| found.start >= from)
                .unwrap_or(0)
        } else {
            matches
                .iter()
                .rposition(|found| found.end <= selection.start)
                .unwrap_or(matches.len() - 1)
        };
        let target = matches[index].clone();
        self.search.current = Some(index);
        self.select_range(target.start, target.end, false);
    }

    pub fn replace_current(&mut self) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return;
        };
        if doc.read_only {
            self.set_notice("Read-only mode: the document cannot be modified");
            return;
        }
        self.refresh_search();
        let selection = self.cursor.range();
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return;
        };
        let is_match = self
            .search
            .matches
            .iter()
            .any(|found| found.start == selection.start && found.end == selection.end);
        if !is_match {
            self.find_step(true, true);
            return;
        }

        let replacement = match search::replacement_for(
            doc.buffer.text(),
            selection.clone(),
            &self.search.query,
            &self.search.replacement,
            self.search.options,
        ) {
            Ok(replacement) => replacement,
            Err(error) => {
                self.search.error = Some(error.to_string());
                return;
            }
        };
        let caret = selection.start + replacement.chars().count();
        if doc.buffer.apply_edit(selection, &replacement).is_ok() {
            doc.dirty = true;
            doc.folded_lines.clear();
            self.multi.clear();
            self.search.key = None;
            self.select_range(caret, caret, false);
            self.cursor.anchor = caret;
            self.cursor.head = caret;
            self.find_step(true, true);
        }
    }

    pub fn replace_all(&mut self) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return;
        };
        if doc.read_only {
            self.set_notice("Read-only mode: the document cannot be modified");
            return;
        }
        let result = search::replace_all(
            doc.buffer.text(),
            &self.search.query,
            &self.search.replacement,
            self.search.options,
        );
        match result {
            Ok((_, 0)) => self.set_notice("No match to replace"),
            Ok((replaced, count)) => {
                if replace_with_minimal_diff(&mut doc.buffer, &replaced).is_ok() {
                    doc.dirty = true;
                    doc.folded_lines.clear();
                    self.multi.clear();
                    self.search.key = None;
                    self.set_notice(if count == 1 {
                        "1 occurrence replaced".to_owned()
                    } else {
                        format!("{count} occurrences replaced")
                    });
                }
            }
            Err(error) => self.search.error = Some(error.to_string()),
        }
    }

    fn handle_find_actions(&mut self, ctx: &egui::Context, actions: Vec<FindAction>) {
        for action in actions {
            match action {
                FindAction::Next => self.find_step(true, false),
                FindAction::Previous => self.find_step(false, false),
                FindAction::QueryChanged => {
                    self.search.key = None;
                    self.find_step(true, true);
                }
                FindAction::Replace => self.replace_current(),
                FindAction::ReplaceAll => self.replace_all(),
                FindAction::Close => self.close_find(ctx),
            }
        }
    }

    pub fn format_document(&mut self) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get_mut(active) else {
            return;
        };
        if doc.read_only {
            self.set_notice("Read-only mode: the document cannot be modified");
            return;
        }
        let extension = extension_of(doc);
        let formatted =
            match format_text(doc.buffer.text(), extension.as_deref(), &self.engine.config) {
                Ok(formatted) => formatted,
                Err(error) => {
                    self.set_notice(format!("Format failed: {error}"));
                    return;
                }
            };
        if formatted == doc.buffer.text() {
            self.set_notice("Document already formatted");
            return;
        }

        let (line, column) = doc.buffer.line_col(self.cursor.head);
        if replace_with_minimal_diff(&mut doc.buffer, &formatted).is_err() {
            return;
        }
        doc.dirty = true;
        doc.folded_lines.clear();
        let line = line.min(doc.buffer.line_count().saturating_sub(1));
        let caret = doc.buffer.line_start(line) + column.min(doc.buffer.line_len(line));
        self.multi.clear();
        self.select_range(caret, caret, true);
        self.set_notice("Document formatted");
    }

    pub fn toggle_read_only(&mut self) {
        let active = self.engine.active;
        if let Some(doc) = self.engine.documents.get_mut(active) {
            doc.read_only = !doc.read_only;
            let message = if doc.read_only {
                "Read-only mode enabled"
            } else {
                "Read-only mode disabled"
            };
            self.multi.clear();
            self.set_notice(message);
        }
    }

    pub fn toggle_minimap(&mut self) {
        self.show_minimap = !self.show_minimap;
    }
    pub fn select_next_occurrence(&mut self) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get(active) else {
            return;
        };
        let text = doc.buffer.text();
        let selection = self.cursor.range();

        if self.multi.len() < 2 && selection.is_empty() {
            if let Some(word) = search::word_range_at(text, selection.start) {
                self.multi.clear();
                self.select_range(word.start, word.end, true);
            }
            return;
        }

        let primary = self
            .multi
            .last()
            .copied()
            .unwrap_or((selection.start, selection.end));
        let needle = doc.buffer.slice_chars(primary.0..primary.1);
        let mut taken: Vec<Range<usize>> = self.multi.iter().map(|(s, e)| *s..*e).collect();
        if taken.is_empty() {
            taken.push(primary.0..primary.1);
        }
        if let Some(found) = search::next_occurrence(text, &needle, primary.1, &taken) {
            if self.multi.is_empty() {
                self.multi.push(primary);
            }
            self.multi.push((found.start, found.end));
            self.multi_revision = doc.buffer.revision();
            self.select_range(found.start, found.end, true);
        } else {
            self.set_notice("No more occurrences");
        }
    }

    pub fn select_all_occurrences(&mut self) {
        let active = self.engine.active;
        let Some(doc) = self.engine.documents.get(active) else {
            return;
        };
        let text = doc.buffer.text();
        let mut selection = self.cursor.range();
        if selection.is_empty() {
            match search::word_range_at(text, selection.start) {
                Some(word) => selection = word,
                None => return,
            }
        }
        let needle = doc.buffer.slice_chars(selection);
        let occurrences = search::all_occurrences(text, &needle);
        let Some(last) = occurrences.last().cloned() else {
            return;
        };
        self.multi = if occurrences.len() > 1 {
            occurrences
                .iter()
                .map(|range| (range.start, range.end))
                .collect()
        } else {
            Vec::new()
        };
        self.multi_revision = doc.buffer.revision();
        self.set_notice(format!("{} occurrences selected", occurrences.len()));
        self.select_range(last.start, last.end, true);
    }

    pub fn clear_multi_selection(&mut self) {
        self.multi.clear();
    }

    fn current_regions(&self) -> Option<(Vec<FoldRegion>, u64)> {
        let doc = self.engine.documents.get(self.engine.active)?;
        if is_large_document(doc.buffer.text()) {
            return None;
        }
        Some((
            fold_regions(doc.buffer.text(), extension_of(doc).as_deref()),
            doc.id,
        ))
    }

    pub fn toggle_fold_at_cursor(&mut self) {
        let Some((regions, _)) = self.current_regions() else {
            return;
        };
        let line = self.cursor.line.saturating_sub(1);
        let target = region_starting_at(&regions, line).or_else(|| {
            regions
                .iter()
                .filter(|region| region.start_line < line && line <= region.last_hidden_line)
                .max_by_key(|region| region.start_line)
                .copied()
        });
        let active = self.engine.active;
        if let (Some(region), Some(doc)) = (target, self.engine.documents.get_mut(active)) {
            if !doc.folded_lines.remove(&region.start_line) {
                doc.folded_lines.insert(region.start_line);
            }
        }
    }

    pub fn fold_all(&mut self) {
        let Some((regions, _)) = self.current_regions() else {
            return;
        };
        let active = self.engine.active;
        if let Some(doc) = self.engine.documents.get_mut(active) {
            doc.folded_lines = regions.iter().map(|region| region.start_line).collect();
        }
    }

    pub fn unfold_all(&mut self) {
        let active = self.engine.active;
        if let Some(doc) = self.engine.documents.get_mut(active) {
            doc.folded_lines.clear();
        }
    }
}

fn unfold_line(folded: &mut BTreeSet<usize>, regions: &[FoldRegion], line: usize) {
    folded.retain(|start| match region_starting_at(regions, *start) {
        Some(region) => !(line > region.start_line && line <= region.last_hidden_line),
        None => false,
    });
}

struct FrameContext {
    large: bool,
    regions: Arc<Vec<FoldRegion>>,
    hidden: Vec<Range<usize>>,
    hidden_key: u64,
    hidden_count: usize,
}

impl EditorState {
    fn prepare_frame(&mut self, ctx: &egui::Context) -> Option<FrameContext> {
        let active = self.engine.active;
        let doc = self.engine.documents.get(active)?;
        let large = is_large_document(doc.buffer.text());
        if (!self.multi.is_empty() && doc.buffer.revision() != self.multi_revision) || doc.read_only
        {
            self.multi.clear();
        }

        if self.multi.len() >= 2 {
            let EditorState {
                engine,
                multi,
                multi_revision,
                pending_selection,
                ..
            } = self;
            let EngineEditorState {
                documents, config, ..
            } = engine;
            if let Some(doc) = documents.get_mut(active) {
                let extension = extension_of(doc);
                let outcome =
                    apply_multi_cursor_input(ctx, doc, config, extension.as_deref(), multi);
                match outcome {
                    MultiOutcome::Edited(caret) => {
                        *multi_revision = doc.buffer.revision();
                        *pending_selection = Some(PendingSelection {
                            anchor: caret,
                            head: caret,
                            focus_editor: true,
                        });
                        ctx.request_repaint();
                    }
                    MultiOutcome::Cleared => multi.clear(),
                    MultiOutcome::Untouched => {}
                }
            }
        }

        self.refresh_search();

        let doc = self.engine.documents.get_mut(active)?;
        if large {
            return Some(FrameContext {
                large,
                regions: Arc::new(Vec::new()),
                hidden: Vec::new(),
                hidden_key: 0,
                hidden_count: 0,
            });
        }

        let revision = doc.buffer.revision();
        let line_count = doc.buffer.line_count();

        if !doc.folded_lines.is_empty()
            && let Some(track) = self
                .fold_track
                .filter(|track| track.document == doc.id && track.revision != revision)
        {
            let delta = line_count as isize - track.line_count as isize;
            if delta != 0 {
                doc.folded_lines = doc
                    .folded_lines
                    .iter()
                    .filter_map(|line| {
                        let shifted = if *line > track.cursor_line {
                            *line as isize + delta
                        } else {
                            *line as isize
                        };
                        (shifted >= 0).then_some(shifted as usize)
                    })
                    .collect();
            }
        }
        self.fold_track = Some(FoldTrack {
            document: doc.id,
            revision,
            line_count,
            cursor_line: self.cursor.line.saturating_sub(1),
        });

        let extension = extension_of(doc);
        let stale = self.fold_cache.as_ref().is_none_or(|cache| {
            cache.document != doc.id || cache.revision != revision || cache.extension != extension
        });
        if stale {
            self.fold_cache = Some(FoldCache {
                document: doc.id,
                revision,
                extension: extension.clone(),
                regions: Arc::new(fold_regions(doc.buffer.text(), extension.as_deref())),
            });
        }
        let regions = Arc::clone(&self.fold_cache.as_ref()?.regions);
        doc.folded_lines
            .retain(|line| region_starting_at(&regions, *line).is_some());

        let hidden = hidden_line_ranges(&regions, &doc.folded_lines);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        hidden.hash(&mut hasher);
        let hidden_count = hidden.iter().map(|range| range.len()).sum();
        Some(FrameContext {
            large,
            regions,
            hidden,
            hidden_key: hasher.finish(),
            hidden_count,
        })
    }
}

pub fn render(ui: &mut Ui, state: &mut EditorState, height: f32, workspace_root: &Path) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            render_tabs(ui, state);
            if state.creating_new_file {
                render_new_file_prompt(ui, state, workspace_root);
            } else if state.engine.documents.get(state.engine.active).is_some() {
                render_document(ui, state);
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
        },
    );
}

fn render_tabs(ui: &mut Ui, state: &mut EditorState) {
    egui::Frame::new()
        .fill(theme::panel())
        .inner_margin(Margin::symmetric(0, 0))
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .show(ui, |ui| {
            ui.set_height(40.0);
            ui.horizontal(|ui| {
                let mut close = None;
                let tabs: Vec<_> = state
                    .engine
                    .documents
                    .iter()
                    .enumerate()
                    .map(|(index, doc)| (index, doc.title.clone(), doc.dirty, doc.read_only))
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
                            for (index, title, dirty, read_only) in tabs {
                                let selected = state.engine.active == index;
                                let tab = egui::Frame::new()
                                    .fill(if selected {
                                        theme::editor()
                                    } else {
                                        theme::panel()
                                    })
                                    .inner_margin(Margin::symmetric(9, 7))
                                    .stroke(Stroke::new(
                                        1.0,
                                        if selected {
                                            theme::accent()
                                        } else {
                                            theme::border_soft()
                                        },
                                    ));
                                tab.show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let label = format!(
                                            "{}{}{}",
                                            title,
                                            if read_only { " [RO]" } else { "" },
                                            if dirty { " ●" } else { "" }
                                        );
                                        if ui
                                            .selectable_label(
                                                selected,
                                                RichText::new(label).size(12.0),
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
                if let Some(index) = close {
                        state.request_close(index, ui.ctx());
                }
                let add = egui::Button::new(RichText::new("+").size(14.0).color(theme::text_muted()))
                    .fill(theme::panel())
                    .stroke(Stroke::NONE)
                    .min_size(egui::vec2(30.0, 30.0));
                if ui.add(add).clicked() {
                    state.request_new_file();
                }
            });
        });
}

fn render_document(ui: &mut Ui, state: &mut EditorState) {
    let ctx = ui.ctx().clone();
    let Some(frame) = state.prepare_frame(&ctx) else {
        return;
    };

    if state.search.open {
        let read_only = state
            .engine
            .documents
            .get(state.engine.active)
            .is_some_and(|doc| doc.read_only);
        let actions = find_panel::show(ui, &mut state.search, read_only);
        state.handle_find_actions(&ctx, actions);
    }

    let EditorState {
        engine,
        text_edit_id,
        text_edit_ids,
        layout_cache,
        large_file_document,
        large_file_start_line,
        search,
        show_minimap,
        font_size,
        word_wrap,
        line_numbers,
        cursor,
        pending_selection,
        pending_scroll_y,
        multi,
        bracket_cache,
        ..
    } = state;
    let EngineEditorState {
        documents,
        active,
        config,
        syntax,
        ..
    } = engine;
    let Some(doc) = documents.get_mut(*active) else {
        return;
    };

    egui::Frame::new()
        .fill(theme::editor())
        .inner_margin(Margin::symmetric(8, 4))
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            let line_count = doc.buffer.line_count();
            if *large_file_document != Some(doc.id) {
                *large_file_document = Some(doc.id);
                *large_file_start_line = 0;
            }
            let large_document = frame.large;
            let page_start_line = if large_document {
                let last_page_start =
                    line_count.saturating_sub(1) / LARGE_FILE_PAGE_LINES * LARGE_FILE_PAGE_LINES;
                *large_file_start_line = (*large_file_start_line / LARGE_FILE_PAGE_LINES
                    * LARGE_FILE_PAGE_LINES)
                    .min(last_page_start);
                *large_file_start_line
            } else {
                0
            };
            if large_document {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(page_start_line > 0, egui::Button::new("Previous chunk"))
                        .clicked()
                    {
                        *large_file_start_line =
                            page_start_line.saturating_sub(LARGE_FILE_PAGE_LINES);
                    }
                    let page_end_line =
                        cmp::min(page_start_line + LARGE_FILE_PAGE_LINES, line_count);
                    ui.label(format!(
                        "Lines {}–{} of {}",
                        page_start_line + 1,
                        page_end_line,
                        line_count
                    ));
                    if ui
                        .add_enabled(page_end_line < line_count, egui::Button::new("Next chunk"))
                        .clicked()
                    {
                        *large_file_start_line = page_start_line + LARGE_FILE_PAGE_LINES;
                    }
                });
            }
            let (page_start_char, page_text) = if large_document {
                doc.buffer
                    .line_range(page_start_line, LARGE_FILE_PAGE_LINES)
            } else {
                (0, String::new())
            };
            let page_line_count = if large_document {
                cmp::min(
                    line_count.saturating_sub(page_start_line),
                    LARGE_FILE_PAGE_LINES,
                )
            } else {
                line_count
            };

            let minimap_visible = *show_minimap && !large_document;
            let minimap_width = if minimap_visible { MINIMAP_WIDTH } else { 0.0 };
            let total_width = ui.available_width();
            let scroll_height = ui.available_height();
            let mut requested_scroll = None;
            let mut area_result = AreaResult::default();

            ui.horizontal_top(|ui| {
                let editor_width = (total_width - minimap_width).max(100.0);
                let scroll_output = ui
                    .allocate_ui_with_layout(
                        vec2(editor_width, scroll_height),
                        egui::Layout::top_down(Align::Min),
                        |ui| {
                            let mut area = egui::ScrollArea::vertical()
                                .id_salt("editor-content")
                                .max_height(scroll_height)
                                .wheel_scroll_multiplier(egui::Vec2::new(1.5, 1.5))
                                .animated(false);
                            if let Some(offset) = pending_scroll_y.take() {
                                area = area.vertical_scroll_offset(offset);
                            }
                            area.show(ui, |ui| {
                                ui.set_min_height(scroll_height);
                                show_text_area(
                                    ui,
                                    AreaContext {
                                        doc: &mut *doc,
                                        syntax,
                                        config,
                                        layout_cache,
                                        text_edit_id,
                                        text_edit_ids,
                                        cursor_info: cursor,
                                        pending_selection,
                                        large_file_start_line,
                                        multi,
                                        bracket_cache,
                                        search,
                                        frame: &frame,
                                        large_document,
                                        page_start_line,
                                        page_line_count,
                                        page_start_char,
                                        page_text,
                                        font_size: *font_size,
                                        word_wrap: *word_wrap,
                                        line_numbers: *line_numbers,
                                    },
                                )
                            })
                        },
                    )
                    .inner;
                area_result = scroll_output.inner;

                if minimap_visible {
                    let lines = layout_cache
                        .as_ref()
                        .filter(|cache| cache.galley.job.text == doc.buffer.text())
                        .and_then(|cache| cache.minimap.clone());
                    let view = MinimapView {
                        scroll_offset: scroll_output.state.clamped_offset().y,
                        viewport_height: scroll_output.inner_rect.height(),
                        content_height: scroll_output.content_size.y,
                        active_line: Some(cursor.line.saturating_sub(1)),
                    };
                    requested_scroll = minimap::show(
                        ui,
                        vec2(minimap_width, scroll_height),
                        lines.as_ref().map(|lines| lines.as_slice()),
                        line_count,
                        &view,
                    );
                }
            });

            if let Some(offset) = requested_scroll {
                *pending_scroll_y = Some(offset);
                ctx.request_repaint();
            }
            if let Some(line) = area_result.toggle_fold {
                if !doc.folded_lines.remove(&line) {
                    doc.folded_lines.insert(line);
                }
                ctx.request_repaint();
            }
            if let Some(line) = area_result.reveal_line {
                unfold_line(&mut doc.folded_lines, &frame.regions, line);
                ctx.request_repaint();
            }
        });
}

#[derive(Default)]
struct AreaResult {
    toggle_fold: Option<usize>,
    reveal_line: Option<usize>,
}

struct AreaContext<'a> {
    doc: &'a mut Document,
    syntax: &'a SyntaxEngine,
    config: &'a EditorConfig,
    layout_cache: &'a mut Option<LayoutCache>,
    text_edit_id: &'a mut Option<Id>,
    text_edit_ids: &'a mut HashMap<u64, HashSet<Id>>,
    cursor_info: &'a mut CursorInfo,
    pending_selection: &'a mut Option<PendingSelection>,
    large_file_start_line: &'a mut usize,
    multi: &'a mut Vec<(usize, usize)>,
    bracket_cache: &'a mut Option<BracketCache>,
    search: &'a SearchState,
    frame: &'a FrameContext,
    large_document: bool,
    page_start_line: usize,
    page_line_count: usize,
    page_start_char: usize,
    page_text: String,
    font_size: f32,
    word_wrap: bool,
    line_numbers: bool,
}

fn show_text_area(ui: &mut Ui, cx: AreaContext<'_>) -> AreaResult {
    let AreaContext {
        doc,
        syntax,
        config,
        layout_cache,
        text_edit_id,
        text_edit_ids,
        cursor_info,
        pending_selection,
        large_file_start_line,
        multi,
        bracket_cache,
        search,
        frame,
        large_document,
        page_start_line,
        page_line_count,
        page_start_char,
        page_text,
        font_size,
        word_wrap,
        line_numbers,
    } = cx;
    let ctx = ui.ctx().clone();
    let mut result = AreaResult::default();
    let read_only = doc.read_only;
    let extension = doc
        .path
        .as_deref()
        .and_then(Path::extension)
        .and_then(|extension| extension.to_str());
    let path = doc.path.as_deref();
    let document_id = doc.id;
    let total_lines = doc.buffer.line_count();

    ui.horizontal(|ui| {
        let mono = FontId::monospace(font_size);
        let char_width = ui
            .painter()
            .layout_no_wrap("0".to_owned(), mono.clone(), Color32::WHITE)
            .size()
            .x;
        let digits = (page_start_line + page_line_count)
            .max(1)
            .to_string()
            .len()
            .max(3);
        let gutter_width = if line_numbers {
            digits as f32 * char_width + 30.0
        } else {
            0.0
        };
        let gutter_left = ui.cursor().left();
        ui.add_space(gutter_width);

        let hidden = &frame.hidden;
        let hidden_key = frame.hidden_key;
        let mut layouter = |ui: &Ui, buffer: &dyn egui::TextBuffer, wrap_width: f32| {
            cached_syntax_galley(
                ui,
                syntax,
                document_id,
                path,
                buffer.as_str(),
                wrap_width,
                hidden,
                hidden_key,
                layout_cache,
            font_size,
            word_wrap,
            )
        };
        let desired_rows = page_line_count.saturating_sub(frame.hidden_count).max(1);

        let mut output = if large_document {
            let mut page_buffer = EditorBuffer::from_text(&page_text);
            let output = {
                let mut page_text_buffer = PlutoniumTextBuffer {
                    buffer: &mut page_buffer,
                    config,
                    extension,
                    read_only,
                };
                TextEdit::multiline(&mut page_text_buffer)
                    .font(TextStyleOrMono::font())
                    .code_editor()
                    .desired_rows(desired_rows)
                    .desired_width(f32::INFINITY)
                    .lock_focus(true)
                    .id_source(("main-editor", document_id, page_start_line))
                    .layouter(&mut layouter)
                    .show(ui)
            };
            if output.response.changed() && !read_only {
                if let Err(error) = apply_page_edit(
                    &mut doc.buffer,
                    page_start_char,
                    &page_text,
                    page_buffer.text(),
                ) {
                    eprintln!("[EDITOR] Could not apply paged edit: {error}");
                }
            }
            output
        } else {
            let mut text_buffer = PlutoniumTextBuffer {
                buffer: &mut doc.buffer,
                config,
                extension,
                read_only,
            };
            TextEdit::multiline(&mut text_buffer)
                .font(TextStyleOrMono::font())
                .code_editor()
                .desired_rows(desired_rows)
                .desired_width(f32::INFINITY)
                .lock_focus(true)
                .id_source(("main-editor", document_id, page_start_line))
                .layouter(&mut layouter)
                .show(ui)
        };
        // egui keeps up to 100 full copies of the text for its own undo. Undo and
        // redo go through EditorBuffer (which stores diffs), so drop them.
        output.state.clear_undoer();
        let editor_id = output.response.id;
        *text_edit_id = Some(editor_id);
        text_edit_ids
            .entry(document_id)
            .or_default()
            .insert(editor_id);
        if output.response.changed() {
            doc.dirty = true;
        }
        if !multi.is_empty() && (output.response.clicked() || output.response.drag_started()) {
            multi.clear();
        }

        let to_abs = |relative: usize| relative + page_start_char;
        let range_rel = output
            .cursor_range
            .map(|range| (range.secondary.index.0, range.primary.index.0));
        if let Some((anchor_rel, head_rel)) = range_rel {
            let anchor = to_abs(anchor_rel);
            let head = to_abs(head_rel);
            let (line, column) = doc.buffer.line_col(head);
            let selection = anchor.min(head)..anchor.max(head);
            let selected_lines = if selection.is_empty() {
                0
            } else {
                doc.buffer.line_col(selection.end).0 - doc.buffer.line_col(selection.start).0 + 1
            };
            let info = CursorInfo {
                anchor,
                head,
                line: line + 1,
                column: column + 1,
                selected_chars: selection.len(),
                selected_lines,
            };
            if *cursor_info != info {
                *cursor_info = info;
                ctx.request_repaint();
            }
            if !frame.hidden.is_empty() && is_line_hidden(&frame.hidden, line) {
                result.reveal_line = Some(line);
            }
        }
        let head_abs = range_rel.map(|(_, head)| to_abs(head));
        let selection_is_empty = range_rel.is_none_or(|(a, h)| a == h);
        let galley = Arc::clone(&output.galley);
        let origin = output.galley_pos;
        let rows = collect_rows(&galley, origin, page_start_line);
        let visible = ui.clip_rect();
        let painter = ui.painter().clone();
        let text_right = output.response.rect.right();
        let gutter_right = gutter_left + gutter_width;
        let is_visible =
            |row: &RowGeom| row.bottom >= visible.top() - 2.0 && row.top <= visible.bottom() + 2.0;
        let head_rel = range_rel.map(|(_, head)| head);
        let cursor_row_line = head_rel
            .and_then(|head| row_for_char(&rows, head))
            .map(|row| row.line);
        if config.highlight_current_line
            && selection_is_empty
            && let Some(line) = cursor_row_line
        {
            let mut band: Option<(f32, f32)> = None;
            for row in rows.iter().filter(|row| row.line == line && !row.hidden()) {
                band = Some(match band {
                    Some((top, bottom)) => (top.min(row.top), bottom.max(row.bottom)),
                    None => (row.top, row.bottom),
                });
            }
            if let Some((top, bottom)) = band {
                painter.rect_filled(
                    Rect::from_min_max(pos2(gutter_left, top), pos2(text_right, bottom)),
                    CornerRadius::ZERO,
                    Color32::from_white_alpha(11),
                );
            }
        }

        if search.open && !search.matches.is_empty() {
            let lo = rows
                .iter()
                .find(|row| is_visible(row))
                .map(|row| row.char_start);
            let hi = rows
                .iter()
                .rev()
                .find(|row| is_visible(row))
                .map(|row| row.char_start + row.char_len);
            if let (Some(lo), Some(hi)) = (lo, hi) {
                let (lo, hi) = (to_abs(lo), to_abs(hi));
                let first = search.matches.partition_point(|found| found.end <= lo);
                for (offset, found) in search.matches[first..].iter().enumerate() {
                    if found.start > hi {
                        break;
                    }
                    let current = search.current == Some(first + offset);
                    let fill = if current {
                        Color32::from_rgba_unmultiplied(255, 170, 40, 90)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 210, 80, 40)
                    };
                    let relative = found.start.saturating_sub(page_start_char)
                        ..found.end.saturating_sub(page_start_char);
                    for rect in range_rects(&galley, origin, &rows, relative) {
                        painter.rect_filled(rect, CornerRadius::same(2), fill);
                        if current {
                            painter.rect_stroke(
                                rect,
                                CornerRadius::same(2),
                                Stroke::new(1.0, Color32::from_rgb(255, 170, 40)),
                                StrokeKind::Outside,
                            );
                        }
                    }
                }
            }
        }

        for (start, end) in multi.iter() {
            let (start, end) = (
                start.saturating_sub(page_start_char),
                end.saturating_sub(page_start_char),
            );
            if start == end {
                let caret = galley
                    .pos_from_cursor(CCursor::new(start))
                    .translate(origin.to_vec2());
                painter.rect_filled(
                    Rect::from_min_max(caret.min, pos2(caret.min.x + 1.5, caret.max.y)),
                    CornerRadius::ZERO,
                    theme::accent(),
                );
            } else {
                for rect in range_rects(&galley, origin, &rows, start..end) {
                    painter.rect_filled(
                        rect,
                        CornerRadius::same(2),
                        theme::accent().gamma_multiply(0.35),
                    );
                }
            }
        }

        if !large_document
            && selection_is_empty
            && let Some(head) = head_abs
        {
            let revision = doc.buffer.revision();
            let stale = bracket_cache.as_ref().is_none_or(|cache| {
                cache.document != doc.id || cache.revision != revision || cache.cursor != head
            });
            if stale {
                *bracket_cache = Some(BracketCache {
                    document: doc.id,
                    revision,
                    cursor: head,
                    pair: find_bracket_match(doc.buffer.text(), head),
                });
            }
            if let Some((first, second)) = bracket_cache.as_ref().and_then(|cache| cache.pair) {
                for index in [first, second] {
                    for rect in range_rects(&galley, origin, &rows, index..index + 1) {
                        painter.rect_filled(
                            rect,
                            CornerRadius::same(2),
                            theme::accent().gamma_multiply(0.35),
                        );
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(2),
                            Stroke::new(1.0, theme::accent()),
                            StrokeKind::Inside,
                        );
                    }
                }
            }
        }

        let marker_ids = ui.scope_id().with("fold-markers");
        for (position, row) in rows.iter().enumerate() {
            if !row.first_in_line || row.hidden() || !is_visible(row) {
                continue;
            }
            let line = page_start_line + row.line;
            let current = cursor_row_line == Some(row.line);
            if line_numbers {
                painter.text(
                    pos2(gutter_right - 20.0, row.top),
                    Align2::RIGHT_TOP,
                    (line + 1).to_string(),
                    mono.clone(),
                    if current {
                        theme::text()
                    } else {
                        theme::text_muted()
                    },
                );
            }

            if large_document {
                continue;
            }
            let Some(region) = region_starting_at(&frame.regions, line) else {
                continue;
            };
            let folded = doc.folded_lines.contains(&region.start_line);
            let marker = Rect::from_min_size(
                pos2(gutter_right - 17.0, row.top),
                vec2(15.0, row.bottom - row.top),
            );
            let response = ui.interact(marker, marker_ids.with(line), Sense::click());
            if response.clicked() {
                result.toggle_fold = Some(line);
            }
            let color = if folded || response.hovered() {
                theme::text()
            } else {
                theme::text_muted().gamma_multiply(0.55)
            };
            paint_fold_marker(&painter, marker, folded, color);

            if folded {
                let last_of_line = rows.get(position + 1).is_none_or(|next| next.first_in_line);
                let end_row = if last_of_line {
                    Some(row)
                } else {
                    rows[position..]
                        .iter()
                        .take_while(|r| r.line == row.line)
                        .last()
                };
                if let Some(end_row) = end_row {
                    let placed = &galley.rows[end_row.index];
                    let x = origin.x + placed.pos.x + placed.size.x + 8.0;
                    let badge = Rect::from_min_size(
                        pos2(x, end_row.top + 1.0),
                        vec2(26.0, (end_row.bottom - end_row.top - 2.0).max(10.0)),
                    );
                    let response =
                        ui.interact(badge, marker_ids.with(("badge", line)), Sense::click());
                    painter.rect_filled(
                        badge,
                        CornerRadius::same(3),
                        if response.hovered() {
                            theme::surface_hover()
                        } else {
                            theme::surface()
                        },
                    );
                    painter.text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        "…",
                        mono.clone(),
                        theme::text_muted(),
                    );
                    if response.clicked() {
                        result.toggle_fold = Some(line);
                    }
                }
            }
        }

        let cursor_single = output.cursor_range.and_then(|range| range.single());
        let completion_allowed = !large_document
            && !read_only
            && multi.is_empty()
            && total_lines <= MAX_ASSIST_LINE_COUNT
            && doc.buffer.text().len() <= MAX_HIGHLIGHTED_FILE_BYTES;
        let completion = if output.response.has_focus() && completion_allowed {
            cursor_single
                .map(|cursor| completion_candidates(doc.buffer.text(), cursor.index.0, extension))
        } else {
            None
        };
        let mut selected_completion = None;
        if output.response.has_focus()
            && let Some((_, suggestions)) = completion
                .as_ref()
                .filter(|(_, suggestions)| !suggestions.is_empty())
        {
            egui::Area::new(ui.make_persistent_id(("editor-completions", editor_id)))
                .order(egui::Order::Foreground)
                .fixed_pos(output.response.rect.left_top() + egui::vec2(18.0, 20.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(150.0);
                        for suggestion in suggestions {
                            if ui.selectable_label(false, suggestion).clicked() {
                                selected_completion = Some(suggestion.clone());
                            }
                        }
                        ui.small("Tab pour compléter");
                    });
                });
        }
        if let (Some((range, _)), Some(suggestion)) = (completion, selected_completion) {
            let cursor = range.start + suggestion.chars().count();
            if doc.buffer.apply_edit(range, &suggestion).is_ok() {
                doc.dirty = true;
                let mut edit_state = TextEdit::load_state(ui.ctx(), editor_id).unwrap_or_default();
                edit_state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
                TextEdit::store_state(ui.ctx(), editor_id, edit_state);
                ui.ctx()
                    .memory_mut(|memory| memory.request_focus(editor_id));
            }
        }

        if let Some(selection) = pending_selection.take() {
            let (line, _) = doc.buffer.line_col(selection.head);
            let outside_page = large_document
                && (line < page_start_line || line >= page_start_line + page_line_count);
            if outside_page {
                *large_file_start_line = line / LARGE_FILE_PAGE_LINES * LARGE_FILE_PAGE_LINES;
                *pending_selection = Some(selection);
                ctx.request_repaint();
            } else {
                let relative = |index: usize| index.saturating_sub(page_start_char);
                let mut edit_state = TextEdit::load_state(&ctx, editor_id).unwrap_or_default();
                edit_state.cursor.set_char_range(Some(CCursorRange {
                    primary: CCursor::new(relative(selection.head)),
                    secondary: CCursor::new(relative(selection.anchor)),
                    h_pos: None,
                }));
                TextEdit::store_state(&ctx, editor_id, edit_state);
                if selection.focus_editor {
                    ctx.memory_mut(|memory| memory.request_focus(editor_id));
                }
                let target = galley
                    .pos_from_cursor(CCursor::new(relative(selection.head)))
                    .translate(origin.to_vec2());
                ui.scroll_to_rect(target.expand2(vec2(0.0, 24.0)), Some(Align::Center));
                ctx.request_repaint();
            }
        }
    });

    result
}

fn paint_fold_marker(painter: &egui::Painter, rect: Rect, folded: bool, color: Color32) {
    let center = rect.center();
    let size = 3.5;
    let points = if folded {
        vec![
            pos2(center.x - size * 0.6, center.y - size),
            pos2(center.x - size * 0.6, center.y + size),
            pos2(center.x + size * 0.8, center.y),
        ]
    } else {
        vec![
            pos2(center.x - size, center.y - size * 0.6),
            pos2(center.x + size, center.y - size * 0.6),
            pos2(center.x, center.y + size * 0.8),
        ]
    };
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

#[derive(Clone, Copy)]
struct RowGeom {
    index: usize,
    char_start: usize,
    char_len: usize,
    has_newline: bool,
    line: usize,
    first_in_line: bool,
    top: f32,
    bottom: f32,
}

impl RowGeom {
    fn hidden(&self) -> bool {
        self.bottom - self.top < 0.5
    }

    fn char_end(&self) -> usize {
        self.char_start + self.char_len + usize::from(self.has_newline)
    }
}

fn collect_rows(galley: &egui::Galley, origin: Pos2, _first_line: usize) -> Vec<RowGeom> {
    let mut rows = Vec::with_capacity(galley.rows.len());
    let mut char_start = 0;
    let mut line = 0;
    let mut first_in_line = true;
    for (index, placed) in galley.rows.iter().enumerate() {
        let top = origin.y + placed.pos.y;
        rows.push(RowGeom {
            index,
            char_start,
            char_len: placed.char_count_excluding_newline().0,
            has_newline: placed.ends_with_newline,
            line,
            first_in_line,
            top,
            bottom: top + placed.size.y,
        });
        char_start += placed.char_count_including_newline().0;
        first_in_line = placed.ends_with_newline;
        if placed.ends_with_newline {
            line += 1;
        }
    }
    rows
}

fn row_for_char(rows: &[RowGeom], char_index: usize) -> Option<&RowGeom> {
    let position = rows.partition_point(|row| row.char_start <= char_index);
    position.checked_sub(1).map(|index| &rows[index])
}

fn range_rects(
    galley: &egui::Galley,
    origin: Pos2,
    rows: &[RowGeom],
    range: Range<usize>,
) -> Vec<Rect> {
    let mut rects = Vec::new();
    let first = rows.partition_point(|row| row.char_end() <= range.start);
    for row in &rows[first..] {
        if row.char_start >= range.end && !(range.is_empty()) {
            break;
        }
        if row.hidden() {
            continue;
        }
        let placed = &galley.rows[row.index];
        let start = range.start.max(row.char_start) - row.char_start;
        let end = range
            .end
            .min(row.char_start + row.char_len)
            .saturating_sub(row.char_start);
        let x0 = origin.x + placed.pos.x + placed.x_offset(CharIndex(start.min(row.char_len)));
        let mut x1 = origin.x + placed.pos.x + placed.x_offset(CharIndex(end.min(row.char_len)));
        if row.has_newline && range.end > row.char_start + row.char_len {
            x1 += 5.0;
        }
        if x1 > x0 {
            rects.push(Rect::from_min_max(pos2(x0, row.top), pos2(x1, row.bottom)));
        }
        if row.char_end() >= range.end {
            break;
        }
    }
    rects
}

enum MultiEdit {
    Insert(String),
    Backspace,
    Delete,
}

enum EventClass {
    Edit(MultiEdit),
    Navigation,
    Other,
}

fn classify_event(event: &egui::Event) -> EventClass {
    use egui::{Event, Key};
    match event {
        Event::Text(text) if !text.is_empty() && !text.chars().any(char::is_control) => {
            EventClass::Edit(MultiEdit::Insert(text.clone()))
        }
        Event::Paste(text) => EventClass::Edit(MultiEdit::Insert(text.clone())),
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => {
            let plain = !modifiers.command && !modifiers.alt && !modifiers.mac_cmd;
            match key {
                Key::Enter if plain => EventClass::Edit(MultiEdit::Insert("\n".to_owned())),
                Key::Tab if plain && !modifiers.shift => {
                    EventClass::Edit(MultiEdit::Insert("\t".to_owned()))
                }
                Key::Backspace if plain => EventClass::Edit(MultiEdit::Backspace),
                Key::Delete if plain => EventClass::Edit(MultiEdit::Delete),
                Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::Escape => EventClass::Navigation,
                _ => EventClass::Other,
            }
        }
        _ => EventClass::Other,
    }
}

enum MultiOutcome {
    Untouched,
    Cleared,
    Edited(usize),
}

fn apply_multi_cursor_input(
    ctx: &egui::Context,
    doc: &mut Document,
    config: &EditorConfig,
    extension: Option<&str>,
    ranges: &mut Vec<(usize, usize)>,
) -> MultiOutcome {
    let mut edits = Vec::new();
    let mut navigation = false;
    ctx.input_mut(|input| {
        input.events.retain(|event| match classify_event(event) {
            EventClass::Edit(edit) => {
                edits.push(edit);
                false
            }
            EventClass::Navigation => {
                navigation = true;
                true
            }
            EventClass::Other => true,
        });
    });
    if navigation {
        return MultiOutcome::Cleared;
    }
    if edits.is_empty() {
        return MultiOutcome::Untouched;
    }

    let buffer = &mut doc.buffer;
    if buffer.begin_transaction().is_err() {
        return MultiOutcome::Untouched;
    }
    for edit in &edits {
        apply_multi_edit(buffer, config, extension, ranges, edit);
    }
    let _ = buffer.end_transaction();
    doc.dirty = true;
    doc.folded_lines.clear();
    MultiOutcome::Edited(ranges.last().map_or(0, |range| range.1))
}

fn apply_multi_edit(
    buffer: &mut EditorBuffer,
    config: &EditorConfig,
    extension: Option<&str>,
    ranges: &mut Vec<(usize, usize)>,
    edit: &MultiEdit,
) {
    ranges.sort_unstable();
    ranges.dedup();
    let count = ranges.len();
    let mut carets = vec![0usize; count];
    let mut deltas = vec![0isize; count];

    for index in (0..count).rev() {
        let (start, end) = ranges[index];
        let before = buffer.char_count() as isize;
        let caret = match edit {
            MultiEdit::Insert(text) => {
                if start < end {
                    let _ = buffer.apply_edit(start..end, "");
                }
                start + apply_text_edit(buffer, config, text, start, extension).unwrap_or(0)
            }
            MultiEdit::Backspace => {
                if start < end {
                    let _ = buffer.apply_edit(start..end, "");
                    start
                } else if start > 0 {
                    let _ = buffer.apply_edit(start - 1..start, "");
                    start - 1
                } else {
                    start
                }
            }
            MultiEdit::Delete => {
                if start < end {
                    let _ = buffer.apply_edit(start..end, "");
                } else if start < buffer.char_count() {
                    let _ = buffer.apply_edit(start..start + 1, "");
                }
                start
            }
        };
        carets[index] = caret;
        deltas[index] = buffer.char_count() as isize - before;
    }

    let mut shift = 0isize;
    for index in 0..count {
        let position = (carets[index] as isize + shift).max(0) as usize;
        ranges[index] = (position, position);
        shift += deltas[index];
    }
    ranges.dedup();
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
    read_only: bool,
}

impl egui::TextBuffer for PlutoniumTextBuffer<'_> {
    fn is_mutable(&self) -> bool {
        !self.read_only
    }

    fn as_str(&self) -> &str {
        self.buffer.text()
    }

    fn insert_text(&mut self, text: &str, char_index: egui::text::CharIndex) -> usize {
        if self.read_only {
            return 0;
        }
        match apply_text_edit(self.buffer, self.config, text, char_index.0, self.extension) {
            Ok(advance) => advance,
            Err(error) => {
                eprintln!("[EDITOR] Could not apply text edit: {error}");
                0
            }
        }
    }

    fn delete_char_range(&mut self, char_range: std::ops::Range<egui::text::CharIndex>) {
        if self.read_only {
            return;
        }
        self.buffer
            .delete_char_range(char_range.start.0..char_range.end.0);
    }

    fn clear(&mut self) {
        if !self.read_only {
            self.buffer.replace_text("");
        }
    }

    fn replace_with(&mut self, text: &str) {
        if !self.read_only {
            self.buffer.replace_text(text);
        }
    }

    fn take(&mut self) -> String {
        if self.read_only {
            return String::new();
        }
        self.buffer.take_text()
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<PlutoniumTextBuffer<'static>>()
    }
}

fn hidden_format() -> TextFormat {
    TextFormat {
        font_id: FontId::monospace(1.0),
        color: Color32::TRANSPARENT,
        line_height: Some(0.0),
        ..Default::default()
    }
}

#[cfg(test)]
fn syntax_layout_job(
    syntax: &SyntaxEngine,
    path: Option<&Path>,
    text: &str,
    wrap_width: f32,
) -> LayoutJob {
    build_layout(syntax, path, text, wrap_width, &[], 13.0, true).0
}

fn build_layout(
    syntax: &SyntaxEngine,
    path: Option<&Path>,
    text: &str,
    wrap_width: f32,
    hidden: &[Range<usize>],
    font_size: f32,
    word_wrap: bool,
) -> (LayoutJob, Option<Vec<MinimapLine>>) {
    if is_large_document(text) {
        return (plain_text_layout_job(text, wrap_width, font_size, word_wrap), None);
    }

    let Some(highlighted) = syntax.highlight_spans_for_path(text, path) else {
        return (plain_text_layout_job(text, wrap_width, font_size, word_wrap), None);
    };

    let mut job = LayoutJob {
        wrap: egui::text::TextWrapping {
            max_width: if word_wrap { wrap_width } else { f32::INFINITY },
            ..Default::default()
        },
        keep_trailing_whitespace: true,
        ..Default::default()
    };
    for (line_index, (line, segments)) in text.split_inclusive('\n').zip(&highlighted).enumerate() {
        let hide = is_line_hidden(hidden, line_index);
        for segment in segments {
            let format = if hide {
                hidden_format()
            } else {
                TextFormat {
                    font_id: FontId::monospace(font_size),
                    color: Color32::from_rgb(
                        segment.foreground[0],
                        segment.foreground[1],
                        segment.foreground[2],
                    ),
                    ..Default::default()
                }
            };
            job.append(&line[segment.start..segment.end], 0.0, format);
        }
    }
    let minimap = minimap::lines_from_highlight_spans(text, &highlighted);
    (job, Some(minimap))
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

fn plain_text_layout_job(text: &str, wrap_width: f32, font_size: f32, word_wrap: bool) -> LayoutJob {
    let mut job = LayoutJob::simple(
        text.to_owned(),
        FontId::monospace(font_size),
        theme::text(),
        if word_wrap { wrap_width } else { f32::INFINITY },
    );
    job.keep_trailing_whitespace = true;
    job
}

#[allow(clippy::too_many_arguments)]
fn cached_syntax_galley(
    ui: &Ui,
    syntax: &SyntaxEngine,
    document: u64,
    path: Option<&Path>,
    text: &str,
    wrap_width: f32,
    hidden: &[Range<usize>],
    hidden_key: u64,
    cache: &mut Option<LayoutCache>,
    font_size: f32,
    word_wrap: bool,
) -> Arc<egui::Galley> {
    let path = path.map(|path| path.to_string_lossy().into_owned());
    let wrap_width = (wrap_width * 2.0).round() as i32;

    if let Some(cached) = cache
        && cached.document == document
        && cached.galley.job.text == text
        && cached.path == path
        && cached.wrap_width == wrap_width
        && cached.hidden_key == hidden_key
        && cached.font_size == (font_size * 100.0).round() as i32
        && cached.word_wrap == word_wrap
    {
        return Arc::clone(&cached.galley);
    }

    // Release the previous galley before building the next one, so that two
    // full layouts are not kept alive by this cache at the same time.
    *cache = None;

    let (job, minimap) = build_layout(
        syntax,
        path.as_deref().map(Path::new),
        text,
        wrap_width as f32 / 2.0,
        hidden,
        font_size,
        word_wrap,
    );
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    *cache = Some(LayoutCache {
        document,
        path,
        wrap_width,
        hidden_key,
        font_size: (font_size * 100.0).round() as i32,
        word_wrap,
        galley: Arc::clone(&galley),
        minimap: minimap.map(Arc::new),
    });
    galley
}

const LARGE_FILE_PAGE_LINES: usize = 500;

fn apply_page_edit(
    buffer: &mut EditorBuffer,
    page_start_char: usize,
    original: &str,
    edited: &str,
) -> Result<(), plutonium_engine::EditorError> {
    // Compare in place: collecting both texts into `Vec<char>` would cost
    // 4 bytes per character for each of them.
    let prefix_bytes: usize = original
        .chars()
        .zip(edited.chars())
        .take_while(|(left, right)| left == right)
        .map(|(character, _)| character.len_utf8())
        .sum();
    let suffix_bytes: usize = original[prefix_bytes..]
        .chars()
        .rev()
        .zip(edited[prefix_bytes..].chars().rev())
        .take_while(|(left, right)| left == right)
        .map(|(character, _)| character.len_utf8())
        .sum();
    let replacement = &edited[prefix_bytes..edited.len() - suffix_bytes];
    let start = page_start_char + original[..prefix_bytes].chars().count();
    let removed = original[prefix_bytes..original.len() - suffix_bytes]
        .chars()
        .count();

    buffer.apply_edit(start..start + removed, replacement)
}

fn render_new_file_prompt(ui: &mut Ui, state: &mut EditorState, workspace_root: &Path) {
    let mut create = false;
    let mut cancel = false;

    ui.centered_and_justified(|ui| {
        egui::Frame::new()
            .fill(theme::panel())
            .inner_margin(Margin::same(20))
            .stroke(Stroke::new(1.0, theme::border_soft()))
            .show(ui, |ui| {
                ui.set_min_width(360.0);
                ui.vertical(|ui| {
                    ui.heading("Create new file");
                    ui.label(
                        RichText::new(format!("Workspace: {}", workspace_root.display()))
                            .small()
                            .color(theme::text_muted()),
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
            read_only: false,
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
            read_only: false,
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
            read_only: false,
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
            read_only: false,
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

    #[test]
    fn folded_lines_get_zero_height_rows() {
        let syntax = SyntaxEngine::new();
        let text = "fn main() {\n    a();\n    b();\n}\n";
        let (job, minimap) =
            build_layout(&syntax, Some(Path::new("x.rs")), text, 400.0, &[1..3], 13.0, true);
        assert_eq!(job.text, text);
        assert_eq!(minimap.expect("minimap").len(), 4);

        let ctx = egui::Context::default();
        let mut heights = Vec::new();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job.clone()));
            heights = galley.rows.iter().map(|row| row.height()).collect();
        });
        output.textures_delta.clear();
        assert!(heights[0] > 8.0 && heights[1] < 0.5 && heights[2] < 0.5 && heights[3] > 8.0);
    }

    #[test]
    fn multi_cursor_edits_every_selection_in_one_undo_step() {
        let config = EditorConfig::default();
        let mut buffer = EditorBuffer::from_text("foo bar foo baz foo");
        let mut ranges = vec![(0, 3), (8, 11), (16, 19)];

        apply_multi_edit(
            &mut buffer,
            &config,
            None,
            &mut ranges,
            &MultiEdit::Insert("x".into()),
        );
        assert_eq!(buffer.text(), "x bar x baz x");
        assert_eq!(ranges, vec![(1, 1), (7, 7), (13, 13)]);

        apply_multi_edit(
            &mut buffer,
            &config,
            None,
            &mut ranges,
            &MultiEdit::Backspace,
        );
        assert_eq!(buffer.text(), " bar  baz ");
        apply_multi_edit(&mut buffer, &config, None, &mut ranges, &MultiEdit::Delete);
        assert_eq!(buffer.text(), "bar baz ");
    }

    #[test]
    fn read_only_buffers_refuse_edits() {
        use egui::TextBuffer;
        let mut buffer = EditorBuffer::from_text("abc");
        let config = EditorConfig::default();
        let mut adapter = PlutoniumTextBuffer {
            buffer: &mut buffer,
            config: &config,
            extension: None,
            read_only: true,
        };
        assert!(!adapter.is_mutable());
        assert_eq!(adapter.insert_text("x", egui::text::CharIndex(0)), 0);
        adapter.delete_char_range(egui::text::CharIndex(0)..egui::text::CharIndex(1));
        assert_eq!(adapter.as_str(), "abc");
    }

    #[test]
    fn closing_a_clean_tab_is_immediate_and_a_dirty_one_asks_first() {
        let mut state = EditorState::default();
        let ctx = egui::Context::default();
        for name in ["a.rs", "b.rs", "c.rs"] {
            state
                .documents
                .push(Document::new(None, name.to_owned(), EditorBuffer::new()));
        }
        state.active = 2;
        state.request_close(0, &ctx);
        assert_eq!(state.documents.len(), 2);
        assert_eq!(state.documents[state.active].title, "c.rs");

        state.documents[0].dirty = true;
        let id = state.documents[0].id;
        state.request_close(0, &ctx);
        assert_eq!(state.documents.len(), 2);
        assert_eq!(state.pending_close, Some(id));
        assert!(state.has_unsaved_changes());
    }

    #[test]
    fn closing_a_document_releases_its_editor_and_search_state() {
        let ctx = egui::Context::default();
        let mut state = EditorState::default();
        state.documents.push(Document::new(
            None,
            "large.rs".to_owned(),
            EditorBuffer::from_text("fn main() {}"),
        ));
        let document_id = state.documents[0].id;
        let text_edit_id = Id::unique("closed-document-editor");
        TextEdit::store_state(&ctx, text_edit_id, egui::text_edit::TextEditState::default());
        state.text_edit_id = Some(text_edit_id);
        state
            .text_edit_ids
            .entry(document_id)
            .or_default()
            .insert(text_edit_id);
        state.search.key = Some(SearchKey {
            document: document_id,
            revision: 0,
            query: "main".to_owned(),
            options: Default::default(),
        });
        state.search.matches = vec![0..4, 5..9];
        state.search.current = Some(0);

        let syntax = SyntaxEngine::new();
        let mut layout_cache = None;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            cached_syntax_galley(
                ui,
                &syntax,
                document_id,
                Some(Path::new("large.rs")),
                "fn main() {}",
                300.0,
                &[],
                0,
                &mut layout_cache,
                14.0,
                true,
            );
        });
        output.textures_delta.clear();
        state.layout_cache = layout_cache;
        assert!(state.layout_cache.is_some());

        state.close_document(0, &ctx);

        assert!(state.documents.is_empty());
        assert!(state.layout_cache.is_none());
        assert!(state.text_edit_ids.is_empty());
        assert!(TextEdit::load_state(&ctx, text_edit_id).is_none());
        assert!(state.search.matches.is_empty());
        assert!(state.search.key.is_none());
        assert_eq!(state.search.current, None);
    }

    #[test]
    fn undo_redo_update_dirty_flag_and_cursor_target() {
        let mut state = EditorState::default();
        state
            .documents
            .push(Document::new(None, "a".into(), EditorBuffer::new()));
        state.documents[0].buffer.insert_text(0, "hello");
        state.undo();
        assert_eq!(state.documents[0].buffer.text(), "");
        state.redo();
        assert_eq!(state.documents[0].buffer.text(), "hello");

        state.documents[0].read_only = true;
        state.undo();
        assert_eq!(state.documents[0].buffer.text(), "hello");
    }

    #[test]
    fn go_to_line_validates_input() {
        let mut state = EditorState::default();
        state.documents.push(Document::new(
            None,
            "a".into(),
            EditorBuffer::from_text("a\nbb\nccc"),
        ));
        state.open_go_to_line();
        state.go_to_line.input = "9".into();
        state.submit_go_to_line();
        assert!(state.go_to_line.error.is_some());
        state.go_to_line.input = "3:2".into();
        state.submit_go_to_line();
        assert!(!state.go_to_line.open);
        let selection = state.pending_selection.expect("selection requested");
        assert_eq!(selection.head, 6);
    }

    #[test]
    fn replace_all_and_find_use_regex_and_are_undoable() {
        let mut state = EditorState::default();
        state.documents.push(Document::new(
            None,
            "a".into(),
            EditorBuffer::from_text("a1 b22 c333"),
        ));
        state.search.open = true;
        state.search.query = r"([a-z])(\d+)".into();
        state.search.replacement = "$2$1".into();
        state.search.options.use_regex = true;
        state.search.options.case_sensitive = true;
        state.refresh_search();
        assert_eq!(state.search.matches.len(), 3);
        state.replace_all();
        assert_eq!(state.documents[0].buffer.text(), "1a 22b 333c");
        assert!(state.documents[0].buffer.undo());
        assert_eq!(state.documents[0].buffer.text(), "a1 b22 c333");
    }

    #[test]
    fn format_document_reports_changes() {
        let mut state = EditorState::default();
        let mut doc = Document::new(
            Some("x.js".into()),
            "x.js".into(),
            EditorBuffer::from_text("if (a) {\nb();   \n}"),
        );
        doc.read_only = false;
        state.documents.push(doc);
        state.format_document();
        assert_eq!(state.documents[0].buffer.text(), "if (a) {\n    b();\n}\n");
        assert!(state.documents[0].dirty);
    }

    #[test]
    fn next_occurrence_builds_a_multi_selection() {
        let mut state = EditorState::default();
        state.documents.push(Document::new(
            None,
            "a".into(),
            EditorBuffer::from_text("foo bar foo foo"),
        ));
        state.cursor = CursorInfo {
            anchor: 1,
            head: 1,
            ..CursorInfo::default()
        };
        state.select_next_occurrence();
        assert_eq!(
            state.pending_selection.map(|s| (s.anchor, s.head)),
            Some((0, 3))
        );
        state.cursor = CursorInfo {
            anchor: 0,
            head: 3,
            ..CursorInfo::default()
        };
        state.select_next_occurrence();
        assert_eq!(state.multi, vec![(0, 3), (8, 11)]);
        state.select_next_occurrence();
        assert_eq!(state.multi, vec![(0, 3), (8, 11), (12, 15)]);
    }
}
