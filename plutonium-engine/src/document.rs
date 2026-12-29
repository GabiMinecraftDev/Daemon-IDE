use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use crate::EditorBuffer;

static NEXT_DOCUMENT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub buffer: EditorBuffer,
    pub dirty: bool,
    pub read_only: bool,
    pub folded_lines: BTreeSet<usize>,
    pub modified_at: Option<SystemTime>,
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
            modified_at: None,
        }
    }
}
