use crate::theme;
use egui::{Align, Context, Layout, RichText, Ui, Window};

pub fn render(ui: &mut Ui, on_action: &mut impl FnMut(&str)) {
    menu(
        ui,
        "File",
        on_action,
        &[
            ("New File", "Ctrl+N", "new_file", true),
            ("Open File…", "Ctrl+O", "open_file", true),
            ("Save", "Ctrl+S", "save", true),
            ("Save As…", "", "save_as", true),
            ("Close Tab", "Ctrl+W", "close_tab", true),
        ],
    );
    menu(
        ui,
        "Edit",
        on_action,
        &[
            ("Undo", "Ctrl+Z", "", false),
            ("Redo", "Ctrl+Y", "", false),
            ("Select All", "Ctrl+A", "select_all", true),
        ],
    );
    menu(
        ui,
        "Selection",
        on_action,
        &[("Select All", "Ctrl+A", "select_all", true)],
    );
    menu(
        ui,
        "View",
        on_action,
        &[
            ("Toggle Explorer", "", "toggle_explorer", true),
            ("Toggle Terminal", "Ctrl+`", "toggle_terminal", true),
        ],
    );
    menu(
        ui,
        "Terminal",
        on_action,
        &[("Clear Terminal", "", "clear_terminal", true)],
    );
    menu(
        ui,
        "Help",
        on_action,
        &[("About Daemon IDE", "", "about", true)],
    );
}

fn menu(
    ui: &mut Ui,
    title: &str,
    on_action: &mut impl FnMut(&str),
    items: &[(&str, &str, &str, bool)],
) {
    ui.menu_button(RichText::new(title).color(theme::TEXT_MUTED), |ui| {
        ui.set_min_width(210.0);
        for (label, shortcut, action, enabled) in items {
            let clicked = ui.horizontal(|ui| {
                let response = ui.add_enabled(*enabled, egui::Button::new(*label).frame(false));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !shortcut.is_empty() {
                        ui.label(RichText::new(*shortcut).small().color(theme::TEXT_MUTED));
                    }
                });
                response.clicked()
            });
            if clicked.inner {
                ui.close();
                on_action(action);
            }
        }
    });
}

pub fn show_about(ctx: &Context, open: &mut bool) {
    Window::new("About Daemon IDE")
        .open(open)
        .resizable(false)
        .show(ctx, |ui| {
            ui.heading(RichText::new("◈ Daemon IDE").color(theme::ACCENT));
            ui.label("A native Rust editor powered by egui.");
            ui.add_space(6.0);
            ui.label(
                RichText::new("Lightweight • Native • Open source")
                    .small()
                    .weak(),
            );
        });
}
