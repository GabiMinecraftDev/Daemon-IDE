//! Modal dialogs: unsaved changes confirmations and "Go to line".

use crate::{UiState, editor};
use egui::{Align, Context, Id, Key, Layout, Modal, RichText};

enum Choice {
    Save,
    Discard,
    Cancel,
}

fn choice_buttons(ui: &mut egui::Ui, save: &str, discard: &str) -> Option<Choice> {
    let mut choice = None;
    ui.add_space(10.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if ui.button("Cancel").clicked() {
            choice = Some(Choice::Cancel);
        }
        if ui.button(discard).clicked() {
            choice = Some(Choice::Discard);
        }
        if ui.button(RichText::new(save).strong()).clicked() {
            choice = Some(Choice::Save);
        }
    });
    choice
}

pub fn show(ctx: &Context, state: &mut UiState) {
    show_close_tab(ctx, &mut state.editor);
    show_quit(ctx, state);
    show_go_to_line(ctx, &mut state.editor);
}

fn show_close_tab(ctx: &Context, editor: &mut editor::EditorState) {
    let Some(document_id) = editor.pending_close else {
        return;
    };
    let Some(index) = editor
        .documents
        .iter()
        .position(|document| document.id == document_id)
    else {
        editor.pending_close = None;
        return;
    };
    let title = editor.documents[index].title.clone();

    let mut choice = None;
    Modal::new(Id::new("confirm-close-tab")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.heading("Unsaved changes");
        ui.add_space(6.0);
        ui.label(format!("Do you want to save the changes you made to “{title}”?"));
        ui.label(
            RichText::new("Your changes will be lost if you don't save them.")
                .small()
                .weak(),
        );
        choice = choice_buttons(ui, "Save", "Don't Save");
    });
    if ctx.input(|input| input.key_pressed(Key::Escape)) {
        choice = Some(Choice::Cancel);
    }

    match choice {
        Some(Choice::Save) => {
            editor.pending_close = None;
            if editor.save_document(index) {
                editor.close_document(index);
            }
        }
        Some(Choice::Discard) => {
            editor.pending_close = None;
            editor.close_document(index);
        }
        Some(Choice::Cancel) => editor.pending_close = None,
        None => {}
    }
}

fn show_quit(ctx: &Context, state: &mut UiState) {
    if !state.quit_prompt {
        return;
    }
    let titles: Vec<String> = state
        .editor
        .unsaved_document_indices()
        .into_iter()
        .map(|index| state.editor.documents[index].title.clone())
        .collect();
    if titles.is_empty() {
        state.quit_prompt = false;
        state.allow_quit = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return;
    }

    let mut choice = None;
    Modal::new(Id::new("confirm-quit")).show(ctx, |ui| {
        ui.set_width(400.0);
        ui.heading("Quit Daemon IDE?");
        ui.add_space(6.0);
        ui.label(if titles.len() == 1 {
            "1 file has unsaved changes:".to_owned()
        } else {
            format!("{} files have unsaved changes:", titles.len())
        });
        for title in titles.iter().take(8) {
            ui.label(RichText::new(format!("   • {title}")).monospace());
        }
        if titles.len() > 8 {
            ui.label(format!("   … and {} more", titles.len() - 8));
        }
        choice = choice_buttons(ui, "Save All", "Quit Without Saving");
    });
    if ctx.input(|input| input.key_pressed(Key::Escape)) {
        choice = Some(Choice::Cancel);
    }

    match choice {
        Some(Choice::Save) => {
            if state.editor.save_all() {
                state.quit_prompt = false;
                state.allow_quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        Some(Choice::Discard) => {
            state.quit_prompt = false;
            state.allow_quit = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        Some(Choice::Cancel) => state.quit_prompt = false,
        None => {}
    }
}

fn show_go_to_line(ctx: &Context, editor: &mut editor::EditorState) {
    if !editor.go_to_line.open {
        return;
    }
    let total_lines = editor
        .documents
        .get(editor.active)
        .map_or(1, |document| document.buffer.line_count());

    let mut submit = false;
    let mut cancel = false;
    Modal::new(Id::new("go-to-line")).show(ctx, |ui| {
        ui.set_width(320.0);
        ui.heading("Go to line");
        ui.label(
            RichText::new(format!("Line number (1–{total_lines}), optionally line:column"))
                .small()
                .weak(),
        );
        ui.add_space(6.0);
        let response = ui.add(
            egui::TextEdit::singleline(&mut editor.go_to_line.input)
                .id(Id::new("go-to-line-input"))
                .desired_width(f32::INFINITY),
        );
        if editor.go_to_line.focus {
            response.request_focus();
            editor.go_to_line.focus = false;
        }
        if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
            submit = true;
        }
        if let Some(error) = &editor.go_to_line.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        ui.add_space(6.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
            if ui.button(RichText::new("Go").strong()).clicked() {
                submit = true;
            }
        });
    });
    if ctx.input(|input| input.key_pressed(Key::Escape)) {
        cancel = true;
    }

    if submit {
        editor.submit_go_to_line();
    } else if cancel {
        editor.go_to_line.open = false;
        editor.go_to_line.error = None;
        ctx.memory_mut(|memory| {
            if let Some(id) = editor.text_edit_id() {
                memory.request_focus(id);
            }
        });
    }
}
