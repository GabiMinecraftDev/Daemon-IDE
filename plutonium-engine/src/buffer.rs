use ropey::Rope;
use std::ops::Range;

use crate::errors::EditorError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditOperation {
    pub start: usize,
    pub deleted: String,
    pub inserted: String,
}

#[derive(Debug, Clone)]
pub struct EditorBuffer {
    rope: Rope,
    cached_text: String,
    revision: u64,
    undo_stack: Vec<Vec<EditOperation>>,
    redo_stack: Vec<Vec<EditOperation>>,
    transaction: Option<Vec<EditOperation>>,
    history_cursor: Option<usize>,
    merge_barrier: bool,
}

impl Default for EditorBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorBuffer {
    pub fn new() -> Self {
        Self {
            rope: Rope::new(),
            cached_text: String::new(),
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            transaction: None,
            history_cursor: None,
            merge_barrier: false,
        }
    }

    pub fn from_text(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            cached_text: text.to_owned(),
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            transaction: None,
            history_cursor: None,
            merge_barrier: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.cached_text
    }

    pub fn char_count(&self) -> usize {
        self.rope.len_chars()
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn line_range(&self, start_line: usize, max_lines: usize) -> (usize, String) {
        let start_line = start_line.min(self.rope.len_lines());
        let end_line = start_line
            .saturating_add(max_lines)
            .min(self.rope.len_lines());
        let start_char = self.rope.line_to_char(start_line);
        let end_char = self.rope.line_to_char(end_line);

        (
            start_char,
            self.rope.slice(start_char..end_char).to_string(),
        )
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_empty(&self) -> bool {
        self.rope.len_chars() == 0
    }

    pub fn can_undo(&self) -> bool {
        self.transaction.is_none() && !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        self.transaction.is_none() && !self.redo_stack.is_empty()
    }

    /// Cursor position (in chars) suggested by the last `undo` or `redo`.
    pub fn history_cursor(&self) -> Option<usize> {
        self.history_cursor
    }

    /// Prevents the next edit from being merged into the previous undo step.
    pub fn break_undo_group(&mut self) {
        self.merge_barrier = true;
    }

    /// Converts a char index into a zero-based `(line, column)` pair.
    pub fn line_col(&self, char_index: usize) -> (usize, usize) {
        let index = char_index.min(self.rope.len_chars());
        let line = self.rope.char_to_line(index);
        (line, index - self.rope.line_to_char(line))
    }

    /// Char index of the first character of `line` (clamped to the last line).
    pub fn line_start(&self, line: usize) -> usize {
        self.rope
            .line_to_char(line.min(self.rope.len_lines().saturating_sub(1)))
    }

    /// Number of chars on `line`, excluding the line break.
    pub fn line_len(&self, line: usize) -> usize {
        if line >= self.rope.len_lines() {
            return 0;
        }
        let slice = self.rope.line(line);
        let mut len = slice.len_chars();
        if len > 0 && slice.char(len - 1) == '\n' {
            len -= 1;
            if len > 0 && slice.char(len - 1) == '\r' {
                len -= 1;
            }
        }
        len
    }

    /// Text between two char indices.
    pub fn slice_chars(&self, range: Range<usize>) -> String {
        let len = self.rope.len_chars();
        let start = range.start.min(len);
        let end = range.end.min(len).max(start);
        self.rope.slice(start..end).to_string()
    }

    pub fn line(&self, index: usize) -> Option<String> {
        if index >= self.rope.len_lines() {
            return None;
        }

        Some(self.rope.line(index).to_string())
    }

    pub fn apply_edit(
        &mut self,
        range: Range<usize>,
        replacement: &str,
    ) -> Result<(), EditorError> {
        let len = self.rope.len_chars();

        if range.start > range.end || range.end > len {
            return Err(EditorError::InvalidRange {
                start: range.start,
                end: range.end,
                len,
            });
        }

        let deleted = self.rope.slice(range.clone()).to_string();

        if deleted == replacement {
            return Ok(());
        }

        let byte_range = self.rope.char_to_byte(range.start)..self.rope.char_to_byte(range.end);
        self.rope.remove(range.clone());
        self.rope.insert(range.start, replacement);
        self.cached_text.replace_range(byte_range, replacement);

        let operation = EditOperation {
            start: range.start,
            deleted,
            inserted: replacement.to_owned(),
        };

        if let Some(transaction) = self.transaction.as_mut() {
            transaction.push(operation);
        } else {
            let barrier = std::mem::take(&mut self.merge_barrier);
            let merged = !barrier
                && self
                    .undo_stack
                    .last_mut()
                    .filter(|operations| operations.len() == 1)
                    .is_some_and(|operations| try_merge(&mut operations[0], &operation));
            if !merged {
                self.undo_stack.push(vec![operation]);
            }
        }

        self.redo_stack.clear();
        self.revision = self.revision.wrapping_add(1);

        Ok(())
    }

    pub fn insert_text(&mut self, index: usize, text: &str) {
        self.apply_edit(index..index, text)
            .expect("Invalid insertion index");
    }

    pub fn delete_char_range(&mut self, range: Range<usize>) {
        self.apply_edit(range, "").expect("Invalid deletion range");
    }

    pub fn replace_text(&mut self, text: &str) {
        let len = self.rope.len_chars();

        self.apply_edit(0..len, text)
            .expect("Invalid replacement range");
    }

    pub fn clear(&mut self) {
        self.replace_text("");
    }

    pub fn take_text(&mut self) -> String {
        let text = self.text().to_owned();
        self.clear();
        text
    }

    pub fn begin_transaction(&mut self) -> Result<(), EditorError> {
        if self.transaction.is_some() {
            return Err(EditorError::TransactionAlreadyActive);
        }

        self.transaction = Some(Vec::new());

        Ok(())
    }

    pub fn end_transaction(&mut self) -> Result<(), EditorError> {
        let operations = self
            .transaction
            .take()
            .ok_or(EditorError::NoActiveTransaction)?;

        if !operations.is_empty() {
            self.undo_stack.push(operations);
        }
        self.merge_barrier = true;

        Ok(())
    }

    pub fn cancel_transaction(&mut self) -> Result<(), EditorError> {
        let operations = self
            .transaction
            .take()
            .ok_or(EditorError::NoActiveTransaction)?;

        for operation in operations.iter().rev() {
            self.apply_inverse(operation);
        }

        if !operations.is_empty() {
            self.revision = self.revision.wrapping_add(1);
        }

        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        if self.transaction.is_some() {
            return false;
        }

        let Some(operations) = self.undo_stack.pop() else {
            return false;
        };

        for operation in operations.iter().rev() {
            self.apply_inverse(operation);
        }

        self.history_cursor = operations
            .first()
            .map(|operation| operation.start + operation.deleted.chars().count());
        self.redo_stack.push(operations);
        self.revision = self.revision.wrapping_add(1);
        self.merge_barrier = true;

        true
    }

    pub fn redo(&mut self) -> bool {
        if self.transaction.is_some() {
            return false;
        }

        let Some(operations) = self.redo_stack.pop() else {
            return false;
        };

        for operation in &operations {
            self.apply_forward(operation);
        }

        self.history_cursor = operations
            .last()
            .map(|operation| operation.start + operation.inserted.chars().count());
        self.undo_stack.push(operations);
        self.revision = self.revision.wrapping_add(1);
        self.merge_barrier = true;

        true
    }

    fn apply_inverse(&mut self, operation: &EditOperation) {
        let end = operation.start + operation.inserted.chars().count();
        let byte_range = self.rope.char_to_byte(operation.start)..self.rope.char_to_byte(end);

        self.rope.remove(operation.start..end);
        self.rope.insert(operation.start, &operation.deleted);
        self.cached_text
            .replace_range(byte_range, &operation.deleted);
    }

    fn apply_forward(&mut self, operation: &EditOperation) {
        let end = operation.start + operation.deleted.chars().count();
        let byte_range = self.rope.char_to_byte(operation.start)..self.rope.char_to_byte(end);

        self.rope.remove(operation.start..end);
        self.rope.insert(operation.start, &operation.inserted);
        self.cached_text
            .replace_range(byte_range, &operation.inserted);
    }
}

#[derive(PartialEq, Eq)]
enum CharClass {
    Word,
    Space,
    Other,
}

fn char_class(character: char) -> CharClass {
    if character.is_alphanumeric() || character == '_' {
        CharClass::Word
    } else if character.is_whitespace() {
        CharClass::Space
    } else {
        CharClass::Other
    }
}

/// Merges consecutive single-character typing or deletions into one undo step.
fn try_merge(last: &mut EditOperation, next: &EditOperation) -> bool {
    let is_single = |text: &str| {
        let mut chars = text.chars();
        matches!((chars.next(), chars.next()), (Some(c), None) if c != '\n')
    };

    // Typing: `a` then `b` right after it.
    if last.deleted.is_empty()
        && next.deleted.is_empty()
        && is_single(&next.inserted)
        && !last.inserted.contains('\n')
        && last.start + last.inserted.chars().count() == next.start
    {
        let previous = last.inserted.chars().last().map(char_class);
        let current = next.inserted.chars().next().map(char_class);
        if previous == current {
            last.inserted.push_str(&next.inserted);
            return true;
        }
        return false;
    }

    // Backspace / Delete sequences.
    if last.inserted.is_empty()
        && next.inserted.is_empty()
        && is_single(&next.deleted)
        && !last.deleted.contains('\n')
    {
        if next.start + 1 == last.start {
            last.start = next.start;
            last.deleted.insert_str(0, &next.deleted);
            return true;
        }
        if next.start == last.start {
            last.deleted.push_str(&next.deleted);
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_is_grouped_by_word_in_the_undo_history() {
        let mut buffer = EditorBuffer::new();
        for (index, character) in "hello world".chars().enumerate() {
            buffer.insert_text(index, &character.to_string());
        }

        assert!(buffer.undo());
        assert_eq!(buffer.text(), "hello ");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "hello");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "");
        assert!(!buffer.can_undo());
        assert!(buffer.redo());
        assert_eq!(buffer.text(), "hello");
        assert_eq!(buffer.history_cursor(), Some(5));
    }

    #[test]
    fn backspace_sequences_are_grouped() {
        let mut buffer = EditorBuffer::from_text("abc");
        buffer.delete_char_range(2..3);
        buffer.delete_char_range(1..2);
        assert_eq!(buffer.text(), "a");

        assert!(buffer.undo());
        assert_eq!(buffer.text(), "abc");
        assert_eq!(buffer.history_cursor(), Some(3));
    }

    #[test]
    fn edits_after_undo_do_not_merge_into_old_history() {
        let mut buffer = EditorBuffer::new();
        buffer.insert_text(0, "a");
        assert!(buffer.undo());
        buffer.insert_text(0, "b");
        buffer.insert_text(1, "c");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "");
    }

    #[test]
    fn line_helpers_report_positions() {
        let buffer = EditorBuffer::from_text("ab\ncde\n\nf");
        assert_eq!(buffer.line_col(0), (0, 0));
        assert_eq!(buffer.line_col(4), (1, 1));
        assert_eq!(buffer.line_col(100), (3, 1));
        assert_eq!(buffer.line_start(2), 7);
        assert_eq!(buffer.line_len(0), 2);
        assert_eq!(buffer.line_len(1), 3);
        assert_eq!(buffer.line_len(2), 0);
        assert_eq!(buffer.slice_chars(3..6), "cde");
    }

    #[test]
    fn line_range_returns_only_requested_lines_and_absolute_start() {
        let buffer = EditorBuffer::from_text("alpha\nβeta\ngamma\ndelta");

        assert_eq!(buffer.line_range(1, 2), (6, "βeta\ngamma\n".to_owned()));
        assert_eq!(buffer.line_range(3, 10), (17, "delta".to_owned()));
    }

    #[test]
    fn edits_and_history_keep_cached_text_in_sync_with_unicode() {
        let mut buffer = EditorBuffer::from_text("aβc");
        buffer.apply_edit(1..2, "λ🙂").unwrap();

        assert_eq!(buffer.text(), "aλ🙂c");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "aβc");
        assert!(buffer.redo());
        assert_eq!(buffer.text(), "aλ🙂c");
    }
}
