use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::EditorBuffer;

static NEXT_DOCUMENT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct Document {
    /// Identifier that stays stable while the document is open (tabs can move or close).
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub buffer: EditorBuffer,
    pub dirty: bool,
    /// When set, the editor refuses every modification of the buffer.
    pub read_only: bool,
    /// First lines of the code regions that are currently folded.
    pub folded_lines: BTreeSet<usize>,
}

impl Document {
    pub fn new(path: Option<PathBuf>, title: String, buffer: EditorBuffer) -> Self {
        Self {
            id: NEXT_DOCUMENT_ID.fetch_add(1, Ordering::Relaxed),
            path,
            title,
            buffer,
            dirty: false,
            read_only: false,
            folded_lines: BTreeSet::new(),
        }
    }
}
