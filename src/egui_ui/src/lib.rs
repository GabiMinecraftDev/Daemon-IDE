pub mod editor;
pub mod explorer;
pub mod menus;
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
        }
    }
}

pub fn render_ui(ui: &mut Ui, state: &mut UiState, mut on_event: impl FnMut(&str)) {
    theme::apply(ui.ctx());
    render(ui, state, &mut on_event);
}

pub fn render(ui: &mut Ui, state: &mut UiState, on_event: &mut impl FnMut(&str)) {
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
    let ctx = ui.ctx().clone();
    handle_shortcuts(&ctx, on_event);

    ui.vertical(|ui| {
        toolbar::render(ui, on_event);
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            render_status_bar(ui, state);

            let terminal_height = if state.show_terminal {
                185.0_f32.min(ui.available_height() * 0.35)
            } else {
                0.0
            };
            if state.show_terminal {
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), terminal_height),
                    Layout::top_down(Align::Min),
                    |ui| terminal::render(ui, &mut state.terminal),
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
}

fn handle_shortcuts(ctx: &egui::Context, on_event: &mut impl FnMut(&str)) {
    let shortcuts = ctx.input(|input| {
        let command = input.modifiers.command;
        [
            (command && input.key_pressed(egui::Key::N), "new_file"),
            (command && input.key_pressed(egui::Key::O), "open_file"),
            (command && input.key_pressed(egui::Key::S), "save"),
            (command && input.key_pressed(egui::Key::W), "close_tab"),
            (command && input.key_pressed(egui::Key::A), "select_all"),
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

fn render_status_bar(ui: &mut Ui, state: &UiState) {
    egui::Frame::new()
        .fill(theme::ACCENT_SOFT)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
        .show(ui, |ui| {
            ui.set_height(22.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("⑂ main").small().color(theme::TEXT));
                ui.label(RichText::new("0  0").small().color(theme::TEXT_MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("UTF-8").small().color(theme::TEXT_MUTED));
                    ui.label(
                        RichText::new("Ln 1, Col 1")
                            .small()
                            .color(theme::TEXT_MUTED),
                    );
                    if let Some(doc) = state.editor.documents.get(state.editor.active) {
                        ui.label(
                            RichText::new(doc.title.as_str())
                                .small()
                                .strong()
                                .color(theme::TEXT),
                        );
                    }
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
