use std::io;
use std::path::{Component, Path, PathBuf};

use crate::{Document, EditorBuffer, EditorConfig, SyntaxEngine};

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

        self.documents.push(Document {
            title: name.to_owned(),
            path: Some(path),
            buffer: EditorBuffer::new(),
            dirty: false,
        });
        self.active = self.documents.len() - 1;
        self.creating_new_file = false;
        self.new_file_name.clear();
        self.new_file_error = None;
        Ok(())
    }

    pub fn open_path(&mut self, path: PathBuf) {
        if let Some(index) = self
            .documents
            .iter()
            .position(|document| document.path.as_ref() == Some(&path))
        {
            self.active = index;
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(content) => {
                let title = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("file")
                    .to_owned();
                self.documents.push(Document {
                    path: Some(path),
                    title,
                    buffer: EditorBuffer::from_text(&content),
                    dirty: false,
                });
                self.active = self.documents.len() - 1;
            }
            Err(error) => eprintln!("[EDITOR] Could not open file: {error}"),
        }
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
        if self.active < self.documents.len() {
            self.documents.remove(self.active);
            self.active = self.active.min(self.documents.len().saturating_sub(1));
        }
    }
}

fn write_document(document: &mut Document, path: PathBuf) -> io::Result<()> {
    std::fs::write(&path, document.buffer.text())?;
    document.title = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file")
        .to_owned();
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
