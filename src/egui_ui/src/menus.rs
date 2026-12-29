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
            ("Undo", "Ctrl+Z", "undo", true),
            ("Redo", "Ctrl+Y", "redo", true),
            ("-", "", "", false),
            ("Select All", "Ctrl+A", "select_all", true),
            ("-", "", "", false),
            ("Find…", "Ctrl+F", "find", true),
            ("Replace…", "Ctrl+H", "replace", true),
            ("Go to Line…", "Ctrl+G", "go_to_line", true),
            ("-", "", "", false),
            ("Format Document", "Shift+Alt+F", "format_document", true),
            (
                "Toggle Read-Only Mode",
                "Ctrl+Shift+R",
                "toggle_read_only",
                true,
            ),
        ],
    );
    menu(
        ui,
        "Selection",
        on_action,
        &[
            ("Select All", "Ctrl+A", "select_all", true),
            (
                "Select Next Occurrence",
                "Ctrl+D",
                "select_next_occurrence",
                true,
            ),
            (
                "Select All Occurrences",
                "Ctrl+Shift+L",
                "select_all_occurrences",
                true,
            ),
        ],
    );
    menu(
        ui,
        "View",
        on_action,
        &[
            ("Toggle Explorer", "", "toggle_explorer", true),
            ("Toggle Terminal", "Ctrl+`", "toggle_terminal", true),
            ("Toggle Minimap", "Ctrl+Shift+M", "toggle_minimap", true),
            ("-", "", "", false),
            ("Toggle Fold at Cursor", "Ctrl+Shift+F", "toggle_fold", true),
            ("Fold All", "", "fold_all", true),
            ("Unfold All", "", "unfold_all", true),
            ("Settings", "Ctrl+,", "open_settings", true),
        ],
    );
    menu(
        ui,
        "Terminal",
        on_action,
        &[
            ("Clear Terminal", "", "clear_terminal", true),
            ("Toggle Terminal", "Ctrl+`", "toggle_terminal", true),
        ],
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
    ui.menu_button(RichText::new(title).color(theme::text_muted()), |ui| {
        ui.set_min_width(210.0);
        for (label, shortcut, action, enabled) in items {
            if *label == "-" {
                ui.separator();
                continue;
            }
            let clicked = ui.horizontal(|ui| {
                let response = ui.add_enabled(*enabled, egui::Button::new(*label).frame(false));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !shortcut.is_empty() {
                        ui.label(RichText::new(*shortcut).small().color(theme::text_muted()));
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
            ui.heading(RichText::new("◈ Daemon IDE").color(theme::accent()));
            ui.label("A native Rust editor powered by egui.");
            ui.add_space(6.0);
            ui.label(
                RichText::new("Lightweight • Native • Open source")
                    .small()
                    .weak(),
            );
        });
}
