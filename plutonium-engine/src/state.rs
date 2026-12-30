use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Document, EditorBuffer, EditorConfig, SyntaxEngine};

static NEXT_TEMP_FILE_ID: AtomicU64 = AtomicU64::new(1);

pub struct EditorState {
    pub documents: Vec<Document>,
    pub active: usize,
    pub config: EditorConfig,
    pub syntax: SyntaxEngine,
    pub creating_new_file: bool,
    pub new_file_name: String,
    pub new_file_error: Option<String>,
    pub focus_new_file_name: bool,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            documents: Vec::new(),
            active: 0,
            config: EditorConfig::default(),
            syntax: SyntaxEngine::new(),
            creating_new_file: false,
            new_file_name: String::new(),
            new_file_error: None,
            focus_new_file_name: false,
        }
    }
}

impl EditorState {
    pub fn request_new_file(&mut self) {
        self.creating_new_file = true;
        self.new_file_name.clear();
        self.new_file_error = None;
        self.focus_new_file_name = true;
    }

    pub fn create_named_file(&mut self, workspace_root: &Path) -> io::Result<()> {
        let name = validate_file_name(&self.new_file_name)?;
        let path = workspace_root.join(name);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;

        self.documents.push(Document::new(
            Some(path),
            name.to_owned(),
            EditorBuffer::new(),
        ));
        if let Some(document) = self.documents.last_mut() {
            document.modified_at = document
                .path
                .as_deref()
                .and_then(|path| std::fs::metadata(path).ok())
                .and_then(|metadata| metadata.modified().ok());
        }
        self.active = self.documents.len() - 1;
        self.creating_new_file = false;
        self.new_file_name.clear();
        self.new_file_error = None;
        Ok(())
    }

    pub fn open_path(&mut self, path: PathBuf) -> io::Result<()> {
        if let Some(index) = self
            .documents
            .iter()
            .position(|document| document.path.as_ref() == Some(&path))
        {
            self.active = index;
            return Ok(());
        }
        let content = std::fs::read_to_string(&path)?;
        let metadata = std::fs::metadata(&path)?;
        let title = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file")
            .to_owned();
        let mut document = Document::new(Some(path), title, EditorBuffer::from_owned_text(content));
        document.read_only = metadata.permissions().readonly();
        document.modified_at = Some(metadata.modified()?);
        self.documents.push(document);
        self.active = self.documents.len() - 1;
        Ok(())
    }

    pub fn save_active(&mut self) -> io::Result<()> {
        let Some(document) = self.documents.get_mut(self.active) else {
            return Ok(());
        };
        let path = match document.path.clone() {
            Some(path) => path,
            None => return Ok(()),
        };
        write_document(document, path)
    }

    pub fn save_active_to(&mut self, path: PathBuf) -> io::Result<()> {
        let Some(document) = self.documents.get_mut(self.active) else {
            return Ok(());
        };
        write_document(document, path)
    }

    pub fn close_active(&mut self) {
        self.close_document(self.active);
    }

    pub fn close_document(&mut self, index: usize) {
        if index >= self.documents.len() {
            return;
        }
        self.documents.remove(index);
        if index < self.active {
            self.active -= 1;
        }
        self.active = self.active.min(self.documents.len().saturating_sub(1));
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.documents.iter().any(|document| document.dirty)
    }

    pub fn unsaved_document_indices(&self) -> Vec<usize> {
        self.documents
            .iter()
            .enumerate()
            .filter(|(_, document)| document.dirty)
            .map(|(index, _)| index)
            .collect()
    }
}

fn write_document(document: &mut Document, path: PathBuf) -> io::Result<()> {
    if document.path.as_ref() == Some(&path) {
        let current_modified = std::fs::metadata(&path)?.modified()?;
        if document.modified_at != Some(current_modified) {
            return Err(io::Error::other(
                "File changed on disk; reload it or use Save As to avoid overwriting external changes",
            ));
        }
    }

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Invalid file path"))?;
    let permissions = std::fs::metadata(&path)
        .ok()
        .map(|metadata| metadata.permissions());
    let mut temporary_path = None;
    let mut temporary_file = None;
    for _ in 0..100 {
        let id = NEXT_TEMP_FILE_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{}.{}.{}.tmp",
            file_name.to_string_lossy(),
            std::process::id(),
            id
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temporary_path = Some(candidate);
                temporary_file = Some(file);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    let temporary_path = temporary_path.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Could not create a temporary file for saving",
        )
    })?;
    let mut temporary_file = temporary_file.expect("temporary path and file are set together");
    let write_result = (|| {
        if let Some(permissions) = permissions {
            temporary_file.set_permissions(permissions)?;
        }
        use std::io::Write;
        temporary_file.write_all(document.buffer.text().as_bytes())?;
        temporary_file.sync_all()?;
        drop(temporary_file);
        std::fs::rename(&temporary_path, &path)
    })();
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temporary_path);
        return Err(error);
    }

    document.title = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file")
        .to_owned();
    document.modified_at = Some(std::fs::metadata(&path)?.modified()?);
    document.path = Some(path);
    document.dirty = false;
    Ok(())
}

pub fn validate_file_name(name: &str) -> io::Result<&str> {
    let name = name.trim();
    let mut components = Path::new(name).components();
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || !matches!(components.next(), Some(Component::Normal(_)))
        || components.next().is_some()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter a file name without a directory path",
        ));
    }
    Ok(name)
}
