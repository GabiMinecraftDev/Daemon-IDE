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
            self.undo_stack.push(vec![operation]);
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

        self.redo_stack.push(operations);
        self.revision = self.revision.wrapping_add(1);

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

        self.undo_stack.push(operations);
        self.revision = self.revision.wrapping_add(1);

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

#[cfg(test)]
mod tests {
    use super::*;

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
