pub mod dialogs;
pub mod editor;
pub mod explorer;
pub mod find_panel;
pub mod menus;
pub mod minimap;
pub mod settings;
pub mod terminal;
pub mod theme;
pub mod toolbar;

use egui::{Align, Layout, Ui, Vec2};
use egui::{RichText, Stroke};

pub struct UiState {
    pub editor: editor::EditorState,
    pub explorer: explorer::ExplorerState,
    pub terminal: terminal::TerminalState,
    pub show_explorer: bool,
    pub show_terminal: bool,
    pub about_open: bool,
    pub quit_prompt: bool,
    pub allow_quit: bool,
    pub settings_open: bool,
    pub settings: settings::SettingsState,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            editor: editor::EditorState::default(),
            explorer: explorer::ExplorerState::default(),
            terminal: terminal::TerminalState::default(),
            show_explorer: true,
            show_terminal: false,
            about_open: false,
            quit_prompt: false,
            allow_quit: false,
            settings_open: false,
            settings: settings::SettingsState::default(),
        }
    }
}

pub fn render_ui(ui: &mut Ui, state: &mut UiState, mut on_event: impl FnMut(&str)) {
    theme::apply_theme(ui.ctx(), state.settings.theme_preference());
    render(ui, state, &mut on_event);
}

pub fn render(ui: &mut Ui, state: &mut UiState, on_event: &mut impl FnMut(&str)) {
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
    let ctx = ui.ctx().clone();
    handle_shortcuts(&ctx, on_event);

    ui.vertical(|ui| {
        toolbar::render(ui, on_event);
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            render_status_bar(ui, state, on_event);

            let terminal_height = if state.show_terminal {
                185.0_f32.min(ui.available_height() * 0.35)
            } else {
                0.0
            };
            if state.show_terminal {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), terminal_height),
                    Layout::top_down(Align::Min),
                    |ui| terminal::render(ui, &mut state.terminal, &state.explorer.root),
                );
            }

            let content_height = ui.available_height().max(0.0);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), content_height),
                Layout::left_to_right(Align::Min),
                |ui| {
                    ui.set_min_height(content_height);
                    if state.show_explorer {
                        explorer::render(ui, &mut state.explorer, &mut state.editor);
                    }

                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), content_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            editor::render(
                                ui,
                                &mut state.editor,
                                content_height,
                                &state.explorer.root,
                            );
                        },
                    );
                },
            );
        });
    });
    menus::show_about(&ctx, &mut state.about_open);
    settings::SettingsState::show_settings(&mut state.settings, &ctx, &mut state.settings_open);
    state.settings.apply_to_editor(&mut state.editor);
    if state.settings.auto_save_enabled() {
        let _ = state.editor.auto_save_dirty();
    }
    dialogs::show(&ctx, state);
}

fn handle_shortcuts(ctx: &egui::Context, on_event: &mut impl FnMut(&str)) {
    use egui::{Key, Modifiers};
    let cmd = Modifiers::COMMAND;
    let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;

    let consumed: [(Modifiers, Key, &str); 14] = [
        (cmd_shift, Key::Z, "redo"),
        (cmd, Key::Y, "redo"),
        (cmd, Key::Z, "undo"),
        (cmd_shift, Key::L, "select_all_occurrences"),
        (cmd_shift, Key::F, "toggle_fold"),
        (cmd, Key::D, "select_next_occurrence"),
        (cmd, Key::F, "find"),
        (cmd, Key::H, "replace"),
        (cmd, Key::G, "go_to_line"),
        (Modifiers::SHIFT, Key::F3, "find_previous"),
        (Modifiers::NONE, Key::F3, "find_next"),
        (Modifiers::SHIFT | Modifiers::ALT, Key::F, "format_document"),
        (cmd_shift, Key::M, "toggle_minimap"),
        (cmd_shift, Key::R, "toggle_read_only"),
    ];
    let mut actions: Vec<&str> = Vec::new();
    ctx.input_mut(|input| {
        for (modifiers, key, action) in consumed {
            if input.consume_key(modifiers, key) {
                actions.push(action);
            }
        }
    });
    for action in actions {
        on_event(action);
    }

    let shortcuts = ctx.input(|input| {
        let command = input.modifiers.command;
        [
            (command && input.key_pressed(egui::Key::N), "new_file"),
            (command && input.key_pressed(egui::Key::O), "open_file"),
            (command && input.key_pressed(egui::Key::S), "save"),
            (command && input.key_pressed(egui::Key::W), "close_tab"),
            (command && input.key_pressed(egui::Key::A), "select_all"),
            (
                command && input.key_pressed(egui::Key::Comma),
                "open_settings",
            ),
            (
                command && input.key_pressed(egui::Key::Backtick),
                "toggle_terminal",
            ),
        ]
    });
    for (pressed, action) in shortcuts {
        if pressed {
            on_event(action);
        }
    }
}

fn render_status_bar(ui: &mut Ui, state: &UiState, on_event: &mut impl FnMut(&str)) {
    let document = state.editor.documents.get(state.editor.active);
    let cursor = state.editor.cursor_info();
    egui::Frame::new()
        .fill(theme::accent_soft())
        .inner_margin(egui::Margin::symmetric(8, 3))
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .show(ui, |ui| {
            ui.set_height(22.0);
            ui.horizontal(|ui| {
                if state.settings.notifications_enabled()
                    && let Some(notice) = state.editor.notice()
                {
                    ui.label(RichText::new(notice).small().color(theme::text()));
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(500));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("UTF-8").small().color(theme::text_muted()));
                    let Some(doc) = document else {
                        return;
                    };

                    let position = if cursor.selected_chars > 0 {
                        format!(
                            "Ln {}, Col {} ({} selected)",
                            cursor.line, cursor.column, cursor.selected_chars
                        )
                    } else {
                        format!("Ln {}, Col {}", cursor.line, cursor.column)
                    };
                    ui.label(RichText::new(position).small().color(theme::text_muted()));
                    ui.label(
                        RichText::new(format!(
                            "{} lines · {} chars",
                            doc.buffer.line_count(),
                            doc.buffer.char_count()
                        ))
                        .small()
                        .color(theme::text_muted()),
                    );

                    let (label, color) = if doc.read_only {
                        ("READ ONLY", theme::text())
                    } else {
                        ("Read-only: off", theme::text_muted())
                    };
                    if ui
                        .add(
                            egui::Label::new(RichText::new(label).small().color(color))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text("Toggle read-only mode (Ctrl+Shift+R)")
                        .clicked()
                    {
                        on_event("toggle_read_only");
                    }
                    ui.label(
                        RichText::new(doc.title.as_str())
                            .small()
                            .strong()
                            .color(theme::text()),
                    );
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::UiState;

    #[test]
    fn terminal_is_hidden_by_default() {
        assert!(!UiState::default().show_terminal);
    }
}
