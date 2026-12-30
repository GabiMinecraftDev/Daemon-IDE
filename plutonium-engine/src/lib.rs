pub mod buffer;
pub mod completion;
pub mod config;
pub mod document;
pub mod editing;
pub mod errors;
pub mod fold;
pub mod format;
pub mod indentation;
pub mod pairs;
pub mod search;
pub mod state;
pub mod syntax;

pub use buffer::{EditOperation, EditorBuffer};
pub use completion::completion_candidates;
pub use config::EditorConfig;
pub use document::Document;
pub use editing::apply_text_edit;
pub use errors::EditorError;
pub use fold::{fold_regions, hidden_line_ranges, is_line_hidden, region_starting_at, FoldRegion};
pub use format::{format_text, FormatError};
pub use pairs::find_bracket_match;
pub use search::{SearchError, SearchOptions};
pub use state::{validate_file_name, EditorState};
pub use syntax::{HighlightSegment, HighlightSpan, SyntaxEngine};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_edit() {
        let mut buffer = EditorBuffer::from_text("café 🦀");

        buffer.insert_text(4, "!");

        assert_eq!(buffer.text(), "café! 🦀");
    }

    #[test]
    fn undo_redo() {
        let mut buffer = EditorBuffer::new();

        buffer.insert_text(0, "Hello");

        assert!(buffer.undo());
        assert_eq!(buffer.text(), "");

        assert!(buffer.redo());
        assert_eq!(buffer.text(), "Hello");
    }

    #[test]
    fn transaction() {
        let mut buffer = EditorBuffer::new();

        buffer.begin_transaction().unwrap();
        buffer.insert_text(0, "Hello");
        buffer.insert_text(5, " World");
        buffer.end_transaction().unwrap();

        assert_eq!(buffer.text(), "Hello World");

        assert!(buffer.undo());
        assert_eq!(buffer.text(), "");
    }

    #[test]
    fn editing_rules_are_available_in_the_engine() {
        let mut buffer = EditorBuffer::from_text("fn main() {");
        let config = EditorConfig::default();

        let advance = apply_text_edit(&mut buffer, &config, "\n", 11, Some("rs"))
            .expect("newline edit should succeed");

        assert_eq!(advance, 5);
        assert_eq!(buffer.text(), "fn main() {\n    ");
    }

    #[test]
    fn completion_and_file_name_validation_are_available_in_the_engine() {
        let (_, suggestions) = completion::completion_candidates("ma", 2, Some("rs"));
        assert!(suggestions.iter().any(|suggestion| suggestion == "match"));

        assert!(state::validate_file_name("  ").is_err());
        assert!(state::validate_file_name("../outside.rs").is_err());
        assert_eq!(state::validate_file_name("main.rs").unwrap(), "main.rs");
    }
}
