use std::path::PathBuf;

use crate::EditorBuffer;

#[derive(Clone)]
pub struct Document {
    pub path: Option<PathBuf>,
    pub title: String,
    pub buffer: EditorBuffer,
    pub dirty: bool,
}
