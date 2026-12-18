use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EditorError {
    #[error("Invalid character range: {start}..{end}, buffer length: {len}")]
    InvalidRange {
        start: usize,
        end: usize,
        len: usize,
    },

    #[error("A transaction is already active")]
    TransactionAlreadyActive,

    #[error("No transaction is active")]
    NoActiveTransaction,

    #[error("Unknown syntax language: {0}")]
    UnknownLanguage(String),
}
