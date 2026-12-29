use crate::editor::EditorState;
use crate::theme;
use egui::{Align, Layout, RichText, Sense, Stroke, Ui};
use std::borrow::Cow;
use std::io;
use std::path::{Component, Path, PathBuf};

pub struct ExplorerState {
    pub root: PathBuf,
    pub show_hidden: bool,
    selected_directory: Option<PathBuf>,
    dialog: Option<ExplorerDialog>,
    clipboard: Option<ClipboardEntry>,
    error: Option<String>,
}

impl Default for ExplorerState {
    fn default() -> Self {
        Self {
            root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            show_hidden: false,
            selected_directory: None,
            dialog: None,
            clipboard: None,
            error: None,
        }
    }
}

#[derive(Clone)]
enum DialogKind {
    CreateFile,
    CreateDirectory,
    Rename(PathBuf),
    Delete(PathBuf),
}

#[derive(Clone)]
struct ExplorerDialog {
    kind: DialogKind,
    parent: PathBuf,
    name: String,
}

#[derive(Clone)]
struct ClipboardEntry {
    path: PathBuf,
    cut: bool,
}

enum ExplorerAction {
    Open(PathBuf),
    CreateFile(PathBuf),
    CreateDirectory(PathBuf),
    MoveEntry(PathBuf, PathBuf),
    Rename(PathBuf),
    Delete(PathBuf),
    Copy(PathBuf),
    Cut(PathBuf),
    Paste(PathBuf),
    OpenWorkspace,
}

enum DialogAction {
    Submit,
    Cancel,
}

pub fn render(ui: &mut Ui, state: &mut ExplorerState, editor: &mut EditorState) {
    egui::Panel::left("project_explorer")
        .resizable(true)
        .default_size(220.0)
        .min_size(150.0)
        .show(ui, |ui| {
            let panel_height = ui.available_height();
            egui::Frame::new()
                .fill(theme::panel())
                .inner_margin(egui::Margin::symmetric(8, 7))
                .stroke(Stroke::new(1.0, theme::border_soft()))
                .show(ui, |ui| {
                    ui.set_min_height(panel_height);
                    ui.vertical(|ui| {
                        let mut actions = Vec::new();
                        let selected_directory = state
                            .selected_directory
                            .as_ref()
                            .filter(|path| path.is_dir())
                            .unwrap_or(&state.root)
                            .clone();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("EXPLORER")
                                    .strong()
                                    .size(10.5)
                                    .color(theme::text_muted()),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("↻").on_hover_text("Refresh").clicked() {
                                    ui.ctx().request_repaint();
                                }
                                if ui
                                    .small_button("▣")
                                    .on_hover_text("Open workspace folder")
                                    .clicked()
                                {
                                    actions.push(ExplorerAction::OpenWorkspace);
                                }
                                if ui.small_button("＋").on_hover_text("New folder").clicked() {
                                    actions.push(ExplorerAction::CreateDirectory(
                                        selected_directory.clone(),
                                    ));
                                }
                                if ui.small_button("＋").on_hover_text("New file").clicked() {
                                    actions.push(ExplorerAction::CreateFile(
                                        selected_directory.clone(),
                                    ));
                                }
                            });
                        });
                        ui.add_space(7.0);
                        let root_name = state
                            .root
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("WORKSPACE");
                        let root_selected =
                            state.selected_directory.as_deref() == Some(state.root.as_path());
                        let root_frame = egui::Frame::new()
                            .fill(if root_selected {
                                theme::accent_soft()
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .inner_margin(egui::Margin::symmetric(4, 2))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let response = ui.add(
                                        egui::Label::new(
                                            RichText::new(root_name)
                                                .strong()
                                                .size(11.5)
                                                .color(theme::text()),
                                        )
                                        .selectable(false)
                                        .sense(Sense::click()),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.menu_button("⋯", |ui| {
                                            if ui.button("New file").clicked() {
                                                actions.push(ExplorerAction::CreateFile(
                                                    state.root.clone(),
                                                ));
                                                ui.close();
                                            }
                                            if ui.button("New folder").clicked() {
                                                actions.push(ExplorerAction::CreateDirectory(
                                                    state.root.clone(),
                                                ));
                                                ui.close();
                                            }
                                            if ui.button("Paste").clicked() {
                                                actions.push(ExplorerAction::Paste(
                                                    state.root.clone(),
                                                ));
                                                ui.close();
                                            }
                                            if ui.button("Open workspace folder…").clicked() {
                                                actions.push(ExplorerAction::OpenWorkspace);
                                                ui.close();
                                            }
                                        });
                                    });
                                    response
                                })
                            });
                        let root_response = root_frame.response;
                        if root_frame.inner.inner.clicked() {
                            state.selected_directory = Some(state.root.clone());
                        }
                        let root_drop_target = root_response
                            .dnd_hover_payload::<PathBuf>()
                            .is_some_and(|source| {
                                is_valid_drop_target(source.as_path(), &state.root)
                            });
                        animate_drop_target(ui, &root_response, root_drop_target);
                        if let Some(source) = root_response.dnd_release_payload::<PathBuf>() {
                            if is_valid_drop_target(source.as_path(), &state.root) {
                                actions.push(ExplorerAction::MoveEntry(
                                    (*source).clone(),
                                    state.root.clone(),
                                ));
                            }
                        }
                        if let Some(error) = state.error.clone() {
                            let dismiss = ui
                                .horizontal(|ui| {
                                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                                    ui.small_button("×").clicked()
                                })
                                .inner;
                            if dismiss {
                                state.error = None;
                            }
                        }
                        ui.add_space(4.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(
                                ui.available_width(),
                                (ui.available_height() - 28.0).max(0.0),
                            ),
                            Layout::top_down(Align::Min),
                            |ui| {
                                egui::ScrollArea::vertical()
                                    .wheel_scroll_multiplier(egui::Vec2::new(1.5, 1.5))
                                    .animated(false)
                                    .show(ui, |ui| {
                                        render_directory(
                                            ui,
                                            &state.root,
                                            state.show_hidden,
                                            &mut state.selected_directory,
                                            editor,
                                            &mut actions,
                                        );
                                        let blank_area = ui
                                            .allocate_response(ui.available_size(), Sense::click());
                                        if blank_area.clicked() {
                                            state.selected_directory = None;
                                        }
                                    });
                            },
                        );
                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            ui.add_space(4.0);
                            ui.checkbox(
                                &mut state.show_hidden,
                                RichText::new("Show hidden")
                                    .small()
                                    .color(theme::text_muted()),
                            );
                        });

                        for action in actions {
                            apply_action(action, state, editor);
                        }
                    });
                });
        });

    render_dialog(ui.ctx(), state, editor);
}

fn render_directory(
    ui: &mut Ui,
    path: &Path,
    show_hidden: bool,
    selected_directory: &mut Option<PathBuf>,
    editor: &mut EditorState,
    actions: &mut Vec<ExplorerAction>,
) {
    let Ok(read_dir) = std::fs::read_dir(path) else {
        ui.colored_label(egui::Color32::LIGHT_RED, "Cannot read folder");
        return;
    };
    let mut entries: Vec<_> = read_dir.flatten().collect();
    entries.sort_by_key(|entry| {
        let is_file = entry.file_type().map(|kind| kind.is_file()).unwrap_or(true);
        (is_file, entry.file_name().to_string_lossy().to_lowercase())
    });

    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }

        let entry_path = entry.path();
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if is_dir {
            let id = ui.make_persistent_id(&entry_path);
            let mut collapsing = egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                false,
            );
            let selected = selected_directory.as_deref() == Some(entry_path.as_path());
            let header = egui::Frame::new()
                .fill(if selected {
                    theme::accent_soft()
                } else {
                    egui::Color32::TRANSPARENT
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        collapsing
                            .show_toggle_button(ui, egui::collapsing_header::paint_default_icon);
                        ui.add_sized(
                            [ui.available_width(), ui.spacing().interact_size.y],
                            egui::Label::new(format!("📁  {name}"))
                                .halign(egui::Align::Min)
                                .selectable(false)
                                .sense(Sense::click_and_drag()),
                        )
                    })
                });
            let header_response = header.inner.response;
            let label_response = header.inner.inner;

            if label_response.clicked() {
                collapsing.toggle(ui);
                *selected_directory = Some(entry_path.clone());
            }
            if label_response.drag_started() {
                egui::DragAndDrop::set_payload(ui.ctx(), entry_path.clone());
            }

            let drop_target = header_response
                .dnd_hover_payload::<PathBuf>()
                .is_some_and(|source| is_valid_drop_target(source.as_path(), &entry_path));
            animate_drop_target(ui, &header_response, drop_target);
            if let Some(source) = header_response.dnd_release_payload::<PathBuf>() {
                if is_valid_drop_target(source.as_path(), &entry_path) {
                    actions.push(ExplorerAction::MoveEntry(
                        (*source).clone(),
                        entry_path.clone(),
                    ));
                }
            }

            collapsing.show_body_indented(&header_response, ui, |ui| {
                render_directory(
                    ui,
                    &entry_path,
                    show_hidden,
                    selected_directory,
                    editor,
                    actions,
                );
            });

            header_response.context_menu(|ui| {
                if ui.button("New file").clicked() {
                    actions.push(ExplorerAction::CreateFile(entry_path.clone()));
                    ui.close();
                }
                if ui.button("New folder").clicked() {
                    actions.push(ExplorerAction::CreateDirectory(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Paste").clicked() {
                    actions.push(ExplorerAction::Paste(entry_path.clone()));
                    ui.close();
                }
                ui.separator();
                if ui.button("Rename").clicked() {
                    actions.push(ExplorerAction::Rename(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Copy").clicked() {
                    actions.push(ExplorerAction::Copy(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Cut").clicked() {
                    actions.push(ExplorerAction::Cut(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Delete").clicked() {
                    actions.push(ExplorerAction::Delete(entry_path.clone()));
                    ui.close();
                }
            });
        } else {
            let (icon, color) = file_icon(&name);
            let response = ui.add_sized(
                [ui.available_width(), ui.spacing().interact_size.y],
                egui::Label::new(RichText::new(format!("{icon}  {name}")).color(color))
                    .halign(egui::Align::Min)
                    .selectable(false)
                    .sense(Sense::click_and_drag()),
            );
            if response.clicked() {
                actions.push(ExplorerAction::Open(entry_path.clone()));
            }
            if response.drag_started() {
                egui::DragAndDrop::set_payload(ui.ctx(), entry_path.clone());
            }
            response.context_menu(|ui| {
                if ui.button("Open").clicked() {
                    actions.push(ExplorerAction::Open(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Rename").clicked() {
                    actions.push(ExplorerAction::Rename(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Copy").clicked() {
                    actions.push(ExplorerAction::Copy(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Cut").clicked() {
                    actions.push(ExplorerAction::Cut(entry_path.clone()));
                    ui.close();
                }
                if ui.button("Delete").clicked() {
                    actions.push(ExplorerAction::Delete(entry_path.clone()));
                    ui.close();
                }
            });
        }
    }
}

fn is_valid_drop_target(source: &Path, destination: &Path) -> bool {
    source != destination
        && source.parent() != Some(destination)
        && !destination.starts_with(source)
}

fn animate_drop_target(ui: &Ui, response: &egui::Response, is_drop_target: bool) {
    let progress = ui
        .ctx()
        .animate_bool_responsive(response.id.with("drop_target"), is_drop_target);
    if progress > 0.0 {
        ui.painter().rect_stroke(
            response.rect,
            egui::CornerRadius::same(4),
            Stroke::new(1.0 + progress, theme::accent().gamma_multiply(progress)),
            egui::StrokeKind::Inside,
        );
    }
}

fn apply_action(action: ExplorerAction, state: &mut ExplorerState, editor: &mut EditorState) {
    state.error = None;
    match action {
        ExplorerAction::Open(path) => editor.open_path(path),
        ExplorerAction::CreateFile(parent) => {
            state.dialog = Some(new_dialog(DialogKind::CreateFile, parent, String::new()));
        }
        ExplorerAction::CreateDirectory(parent) => {
            state.dialog = Some(new_dialog(
                DialogKind::CreateDirectory,
                parent,
                String::new(),
            ));
        }
        ExplorerAction::MoveEntry(source, destination) => {
            match move_entry(&source, &destination, editor) {
                Ok(target) => {
                    if let Some(relative) = state
                        .selected_directory
                        .as_deref()
                        .and_then(|selected| selected.strip_prefix(&source).ok())
                    {
                        state.selected_directory = Some(target.join(relative));
                    }
                }
                Err(error) => state.error = Some(format!("Move failed: {error}")),
            }
        }
        ExplorerAction::Rename(path) => {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let parent = path.parent().unwrap_or(&state.root).to_path_buf();
            state.dialog = Some(new_dialog(DialogKind::Rename(path), parent, name));
        }
        ExplorerAction::Delete(path) => {
            let parent = path.parent().unwrap_or(&state.root).to_path_buf();
            state.dialog = Some(new_dialog(DialogKind::Delete(path), parent, String::new()));
        }
        ExplorerAction::Copy(path) => state.clipboard = Some(ClipboardEntry { path, cut: false }),
        ExplorerAction::Cut(path) => state.clipboard = Some(ClipboardEntry { path, cut: true }),
        ExplorerAction::Paste(destination) => {
            if let Some(entry) = state.clipboard.clone() {
                let target = entry.path.file_name().map(|name| destination.join(name));
                match paste_entry(&entry, &destination) {
                    Ok(()) => {
                        if entry.cut {
                            if let Some(target) = target {
                                update_open_paths(editor, &entry.path, &target);
                            }
                            state.clipboard = None;
                        }
                    }
                    Err(error) => state.error = Some(format!("Paste failed: {error}")),
                }
            }
        }
        ExplorerAction::OpenWorkspace => {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                state.root = folder;
                state.selected_directory = None;
            }
        }
    }
}

fn new_dialog(kind: DialogKind, parent: PathBuf, name: String) -> ExplorerDialog {
    ExplorerDialog { kind, parent, name }
}

fn render_dialog(ctx: &egui::Context, state: &mut ExplorerState, editor: &mut EditorState) {
    let Some(dialog) = state.dialog.as_mut() else {
        return;
    };

    let (title, is_delete) = match &dialog.kind {
        DialogKind::CreateFile => ("New file", false),
        DialogKind::CreateDirectory => ("New folder", false),
        DialogKind::Rename(_) => ("Rename", false),
        DialogKind::Delete(_) => ("Delete", true),
    };
    let mut dialog_action = None;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            if is_delete {
                let DialogKind::Delete(path) = &dialog.kind else {
                    return;
                };
                ui.label(format!(
                    "Delete \"{}\"? This cannot be undone.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
            } else {
                ui.label(format!("In: {}", dialog.parent.display()));
                let response = ui.add(
                    egui::TextEdit::singleline(&mut dialog.name)
                        .hint_text("Name")
                        .desired_width(280.0),
                );
                if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    dialog_action = Some(DialogAction::Submit);
                }
            }
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                dialog_action = Some(DialogAction::Cancel);
            }
            if let Some(error) = &state.error {
                ui.colored_label(egui::Color32::LIGHT_RED, error);
            }
            ui.horizontal(|ui| {
                let submit_label = if is_delete { "Delete" } else { "Save" };
                if ui.button(submit_label).clicked() {
                    dialog_action = Some(DialogAction::Submit);
                }
                if ui.button("Cancel").clicked() {
                    dialog_action = Some(DialogAction::Cancel);
                }
            });
        });

    match dialog_action {
        Some(DialogAction::Cancel) => {
            state.dialog = None;
            state.error = None;
        }
        Some(DialogAction::Submit) => {
            let dialog = dialog.clone();
            match complete_dialog(dialog, editor) {
                Ok(()) => {
                    state.dialog = None;
                    state.error = None;
                }
                Err(error) => state.error = Some(error.to_string()),
            }
        }
        None => {}
    }
}

fn complete_dialog(dialog: ExplorerDialog, editor: &mut EditorState) -> io::Result<()> {
    match dialog.kind {
        DialogKind::CreateFile => {
            validate_name(&dialog.name)?;
            let path = dialog.parent.join(dialog.name);
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            editor.open_path(path);
        }
        DialogKind::CreateDirectory => {
            validate_name(&dialog.name)?;
            std::fs::create_dir(dialog.parent.join(dialog.name))?;
        }
        DialogKind::Rename(source) => {
            validate_name(&dialog.name)?;
            let destination = dialog.parent.join(dialog.name);
            ensure_destination_absent(&destination)?;
            std::fs::rename(&source, &destination)?;
            update_open_paths(editor, &source, &destination);
        }
        DialogKind::Delete(path) => {
            let metadata = std::fs::symlink_metadata(&path)?;
            if metadata.file_type().is_dir() {
                std::fs::remove_dir_all(path)?;
            } else {
                std::fs::remove_file(path)?;
            }
        }
    }
    Ok(())
}

fn paste_entry(entry: &ClipboardEntry, destination: &Path) -> io::Result<()> {
    let file_name = entry
        .path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "source has no file name"))?;
    let target = destination.join(file_name);
    ensure_destination_absent(&target)?;

    if entry.cut {
        std::fs::rename(&entry.path, target)
    } else {
        copy_entry(&entry.path, &target)
    }
}

fn move_entry(source: &Path, destination: &Path, editor: &mut EditorState) -> io::Result<PathBuf> {
    let source_metadata = std::fs::symlink_metadata(source)?;
    let is_directory = source_metadata.is_dir();
    if !is_directory && !source_metadata.is_file() && !source_metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "only files and folders can be moved by dragging",
        ));
    }

    if is_directory {
        let source_root = source.canonicalize()?;
        let destination_root = destination.canonicalize()?;
        if destination_root.starts_with(&source_root) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot move a folder into itself",
            ));
        }
    }

    let file_name = source
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "source has no file name"))?;
    let target = destination.join(file_name);
    ensure_destination_absent(&target)?;
    std::fs::rename(source, &target)?;
    update_open_paths(editor, source, &target);
    Ok(target)
}

fn copy_entry(source: &Path, destination: &Path) -> io::Result<()> {
    let source_metadata = std::fs::symlink_metadata(source)?;
    if source_metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "copying symbolic links is not supported",
        ));
    }

    if source_metadata.is_dir() {
        let source_root = source.canonicalize()?;
        let destination_parent = destination.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "destination has no parent")
        })?;
        if destination_parent.canonicalize()?.starts_with(source_root) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot copy a folder into itself",
            ));
        }

        std::fs::create_dir(destination)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy_entry(&entry.path(), &destination.join(entry.file_name()))?;
        }
        std::fs::set_permissions(destination, source_metadata.permissions())?;
    } else {
        ensure_destination_absent(destination)?;
        std::fs::copy(source, destination)?;
    }
    Ok(())
}

fn ensure_destination_absent(destination: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(destination) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("\"{}\" already exists", destination.display()),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn validate_name(name: &str) -> io::Result<()> {
    let mut components = Path::new(name).components();
    if name.trim().is_empty()
        || name.contains('\\')
        || !matches!(components.next(), Some(Component::Normal(_)))
        || components.next().is_some()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "enter a single valid file or folder name",
        ));
    }
    Ok(())
}

fn update_open_paths(editor: &mut EditorState, source: &Path, destination: &Path) {
    for document in &mut editor.documents {
        let Some(path) = document.path.as_ref() else {
            continue;
        };
        let Ok(relative_path) = path.strip_prefix(source) else {
            continue;
        };
        let new_path = destination.join(relative_path);
        document.title = new_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file")
            .to_owned();
        document.path = Some(new_path);
    }
}

fn file_icon(name: &str) -> (&'static str, egui::Color32) {
    use egui::Color32;

    let normalized = lowercase_if_needed(name);
    let extension = Path::new(normalized.as_ref())
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("");

    let (icon, color) = match normalized.as_ref() {
        "dockerfile" | "containerfile" => ("🐳", (56, 189, 248)),
        "makefile" | "gnumakefile" => ("⚙", (148, 163, 184)),
        "license" | "licence" | "copying" => ("⚖", (148, 163, 184)),
        "readme" => ("📖", (74, 222, 128)),
        "changelog" | "changes" => ("📝", (74, 222, 128)),
        "cargo.lock"
        | "package-lock.json"
        | "npm-shrinkwrap.json"
        | "yarn.lock"
        | "pnpm-lock.yaml"
        | "bun.lockb"
        | "poetry.lock"
        | "pdm.lock"
        | "uv.lock"
        | "gemfile.lock"
        | "composer.lock"
        | "pipfile.lock"
        | "flake.lock" => ("🔒", (250, 204, 21)),
        _ if normalized.starts_with(".env") => ("🔑", (250, 204, 21)),
        ".gitignore" | ".gitattributes" | ".gitmodules" => ("⑂", (251, 146, 60)),
        ".dockerignore" | ".editorconfig" | ".npmrc" | ".nvmrc" | ".python-version" => {
            ("⚙", (148, 163, 184))
        }
        _ => match extension {
            "rs" => ("🦀", (251, 146, 60)),
            "py" | "pyi" | "pyw" => ("🐍", (96, 165, 250)),
            "js" | "mjs" | "cjs" | "jsx" => ("JS", (250, 204, 21)),
            "ts" | "mts" | "cts" | "tsx" => ("TS", (96, 165, 250)),
            "html" | "htm" | "xhtml" | "vue" | "svelte" | "astro" => ("◇", (251, 146, 60)),
            "css" | "scss" | "sass" | "less" | "styl" => ("#", (96, 165, 250)),
            "json" | "jsonc" | "json5" | "ndjson" => ("{}", (250, 204, 21)),
            "yaml" | "yml" | "toml" | "ini" | "cfg" | "conf" | "properties" | "config" => {
                ("⚙", (250, 204, 21))
            }
            "xml" | "xsd" | "xsl" | "svg" => ("◇", (251, 146, 60)),
            "md" | "markdown" | "mdx" | "rst" | "adoc" | "txt" => ("▤", (74, 222, 128)),
            "c" | "h" => ("C", (96, 165, 250)),
            "cc" | "cpp" | "cxx" | "hh" | "hpp" | "hxx" => ("C++", (96, 165, 250)),
            "go" => ("🐹", (56, 189, 248)),
            "java" | "class" | "jar" => ("☕", (251, 146, 60)),
            "kt" | "kts" => ("K", (192, 132, 252)),
            "swift" => ("Ｓ", (251, 146, 60)),
            "cs" | "csx" => ("C#", (192, 132, 252)),
            "fs" | "fsx" | "fsi" => ("F#", (96, 165, 250)),
            "vb" => ("VB", (96, 165, 250)),
            "php" => ("php", (129, 140, 248)),
            "rb" | "rake" | "gemspec" => ("💎", (248, 113, 113)),
            "ex" | "exs" | "heex" => ("λ", (192, 132, 252)),
            "erl" | "hrl" => ("λ", (248, 113, 113)),
            "hs" | "lhs" => ("λ", (192, 132, 252)),
            "scala" | "sc" => ("S", (248, 113, 113)),
            "clj" | "cljs" | "cljc" | "edn" => ("λ", (74, 222, 128)),
            "lua" => ("🌙", (96, 165, 250)),
            "pl" | "pm" => ("🐪", (96, 165, 250)),
            "r" | "rmd" => ("R", (96, 165, 250)),
            "dart" => ("◆", (56, 189, 248)),
            "sql" | "db" | "sqlite" | "sqlite3" => ("▤", (96, 165, 250)),
            "sh" | "bash" | "zsh" | "fish" | "ksh" => ("$>", (74, 222, 128)),
            "ps1" | "psm1" | "psd1" => ("PS", (96, 165, 250)),
            "bat" | "cmd" => ("▣", (74, 222, 128)),
            "diff" | "patch" => ("±", (74, 222, 128)),
            "ipynb" => ("▦", (251, 146, 60)),
            "wasm" | "wat" => ("◈", (129, 140, 248)),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "avif" | "heic" | "tif"
            | "tiff" => ("▧", (244, 114, 182)),
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "mpeg" | "mpg" => ("▶", (192, 132, 252)),
            "mp3" | "wav" | "ogg" | "flac" | "aac" | "m4a" | "opus" => ("♫", (192, 132, 252)),
            "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst" => ("▤", (251, 146, 60)),
            "pdf" => ("▣", (248, 113, 113)),
            "doc" | "docx" | "odt" => ("W", (96, 165, 250)),
            "xls" | "xlsx" | "ods" | "csv" | "tsv" => ("▦", (74, 222, 128)),
            "ppt" | "pptx" | "odp" => ("▧", (251, 146, 60)),
            "ttf" | "otf" | "woff" | "woff2" | "eot" => ("Aa", (192, 132, 252)),
            "lock" => ("🔒", (250, 204, 21)),
            _ => ("·", (148, 163, 184)),
        },
    };

    (icon, Color32::from_rgb(color.0, color.1, color.2))
}

fn lowercase_if_needed(value: &str) -> Cow<'_, str> {
    if value.bytes().any(|byte| byte.is_ascii_uppercase()) {
        Cow::Owned(value.to_ascii_lowercase())
    } else {
        Cow::Borrowed(value)
    }
}

#[cfg(test)]
mod tests {
    use super::{file_icon, is_valid_drop_target, lowercase_if_needed, validate_name};
    use std::borrow::Cow;
    use std::path::Path;

    #[test]
    fn validates_a_single_file_or_folder_name() {
        assert!(validate_name("src.rs").is_ok());
        assert!(validate_name("../outside").is_err());
        assert!(validate_name("nested/folder").is_err());
        assert!(validate_name("nested\\folder").is_err());
        assert!(validate_name(" ").is_err());
    }

    #[test]
    fn file_icons_cover_languages_config_and_special_files() {
        assert_eq!(file_icon("component.tsx").0, "TS");
        assert_eq!(file_icon("settings.yaml").0, "⚙");
        assert_eq!(file_icon(".gitignore").0, "⑂");
        assert_eq!(file_icon("unknown.extension").0, "·");
    }

    #[test]
    fn lowercase_names_do_not_allocate_for_icon_lookup() {
        assert!(matches!(
            lowercase_if_needed("src/main.rs"),
            Cow::Borrowed(_)
        ));
        assert_eq!(lowercase_if_needed("README.MD"), "readme.md");
    }

    #[test]
    fn drop_targets_allow_moving_to_root_but_reject_invalid_destinations() {
        let source = Path::new("/workspace/src/main.rs");
        assert!(is_valid_drop_target(source, Path::new("/workspace")));
        assert!(!is_valid_drop_target(source, Path::new("/workspace/src")));
        assert!(!is_valid_drop_target(source, source));
        assert!(!is_valid_drop_target(
            Path::new("/workspace/src"),
            Path::new("/workspace/src/nested")
        ));
    }
}
