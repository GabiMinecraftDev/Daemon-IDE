use eframe::egui::Context;
use egui_ui::UiState;

use crate::app::WindowEvents;

#[derive(Debug, Clone, Copy)]
pub enum UiEvent {
    NewFile,
    OpenFile,
    SaveFile,
    SaveFileAs,
    CloseTab,
    SelectAll,
    ToggleExplorer,
    ToggleTerminal,
    ClearTerminal,
    ShowAbout,

    OpenSearch,
    OpenGit,
    OpenExtensions,
    OpenSettings,
    OpenAccounts,

    MinimizeWindow,
    FullScreenWindow,
    RestoreWindow,
    CloseWindow,
}

pub struct UiEventHandler;

impl UiEventHandler {
    pub fn handle_action(action: &str, ctx: &Context, state: &mut UiState) {
        let event = match action {
            "new_file" => UiEvent::NewFile,
            "open_file" => UiEvent::OpenFile,
            "save" => UiEvent::SaveFile,
            "save_as" => UiEvent::SaveFileAs,
            "close_tab" => UiEvent::CloseTab,
            "select_all" => UiEvent::SelectAll,
            "toggle_explorer" | "explorer" => UiEvent::ToggleExplorer,
            "toggle_terminal" => UiEvent::ToggleTerminal,
            "clear_terminal" => UiEvent::ClearTerminal,
            "about" => UiEvent::ShowAbout,

            "search" => UiEvent::OpenSearch,
            "git" => UiEvent::OpenGit,
            "extensions" => UiEvent::OpenExtensions,
            "settings" => UiEvent::OpenSettings,
            "accounts" => UiEvent::OpenAccounts,

            "minimize" => UiEvent::MinimizeWindow,
            "fullscreen" => UiEvent::FullScreenWindow,
            "restore" => UiEvent::RestoreWindow,
            "close" => UiEvent::CloseWindow,
            _ => return,
        };

        Self::handle_event(event, ctx, state);
        ctx.request_repaint();
    }

    fn handle_event(event: UiEvent, ctx: &Context, state: &mut UiState) {
        match event {
            UiEvent::NewFile => state.editor.request_new_file(),
            UiEvent::OpenFile => state.editor.open_file_dialog(),
            UiEvent::SaveFile => {
                if let Err(error) = state.editor.save_active() {
                    eprintln!("[EDITOR] Could not save file: {error}");
                }
            }
            UiEvent::SaveFileAs => {
                if let Err(error) = state.editor.save_active_as() {
                    eprintln!("[EDITOR] Could not save file: {error}");
                }
            }
            UiEvent::CloseTab => state.editor.close_active(),
            UiEvent::SelectAll => state.editor.select_all(ctx),
            UiEvent::ToggleExplorer => state.show_explorer = !state.show_explorer,
            UiEvent::ToggleTerminal => state.show_terminal = !state.show_terminal,
            UiEvent::ClearTerminal => state.terminal.clear(),
            UiEvent::ShowAbout => state.about_open = true,

            UiEvent::OpenSearch => println!("[ACTIVITY] Search"),
            UiEvent::OpenGit => println!("[ACTIVITY] Source Control"),
            UiEvent::OpenExtensions => println!("[ACTIVITY] Extensions"),
            UiEvent::OpenSettings => println!("[ACTIVITY] Settings"),
            UiEvent::OpenAccounts => println!("[ACTIVITY] Accounts"),

            UiEvent::MinimizeWindow => WindowEvents::minimize_window(ctx),
            UiEvent::FullScreenWindow => WindowEvents::maximize_screen(ctx),
            UiEvent::RestoreWindow => WindowEvents::restore_screen(ctx),
            UiEvent::CloseWindow => WindowEvents::close_window(ctx),
        }
    }
}
