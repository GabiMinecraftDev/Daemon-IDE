//! Find / replace bar shown above the editor (Ctrl+F, Ctrl+H).

use crate::theme;
use egui::{Color32, Key, Margin, RichText, Stroke, TextEdit, Ui};
use plutonium_engine::SearchOptions;
use plutonium_engine::search::MAX_MATCHES;
use std::ops::Range;

pub struct SearchState {
    pub open: bool,
    pub replace_visible: bool,
    pub query: String,
    pub replacement: String,
    pub options: SearchOptions,
    pub focus_query: bool,
    pub matches: Vec<Range<usize>>,
    pub error: Option<String>,
    /// Index into `matches` of the match that is currently selected.
    pub current: Option<usize>,
    pub(crate) key: Option<SearchKey>,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SearchKey {
    pub document: u64,
    pub revision: u64,
    pub query: String,
    pub options: SearchOptions,
}

impl Default for SearchState {
    fn default() -> Self {
        Self {
            open: false,
            replace_visible: false,
            query: String::new(),
            replacement: String::new(),
            options: SearchOptions::default(),
            focus_query: false,
            matches: Vec::new(),
            error: None,
            current: None,
            key: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindAction {
    Next,
    Previous,
    /// The query text changed: jump to the first match from the caret.
    QueryChanged,
    Replace,
    ReplaceAll,
    Close,
}

pub fn show(ui: &mut Ui, search: &mut SearchState, read_only: bool) -> Vec<FindAction> {
    let mut actions = Vec::new();

    egui::Frame::new()
        .fill(theme::PANEL)
        .inner_margin(Margin::symmetric(8, 6))
        .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            ui.horizontal(|ui| {
                let query_id = egui::Id::new("find-query");
                let response = ui.add(
                    TextEdit::singleline(&mut search.query)
                        .id(query_id)
                        .hint_text("Find")
                        .desired_width(240.0),
                );
                if search.focus_query {
                    response.request_focus();
                    search.focus_query = false;
                }
                if response.changed() {
                    actions.push(FindAction::QueryChanged);
                }
                if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    let backwards = ui.input(|input| input.modifiers.shift);
                    actions.push(if backwards {
                        FindAction::Previous
                    } else {
                        FindAction::Next
                    });
                    response.request_focus();
                }

                let before = search.options;
                ui.toggle_value(&mut search.options.case_sensitive, "Aa")
                    .on_hover_text("Match case");
                ui.toggle_value(&mut search.options.whole_word, "ab")
                    .on_hover_text("Whole word");
                ui.toggle_value(&mut search.options.use_regex, ".*")
                    .on_hover_text("Regular expression");
                if before != search.options {
                    actions.push(FindAction::QueryChanged);
                }

                let status = if let Some(error) = &search.error {
                    RichText::new(error.clone())
                        .small()
                        .color(Color32::LIGHT_RED)
                } else if search.query.is_empty() {
                    RichText::new("").small()
                } else if search.matches.is_empty() {
                    RichText::new("No results").small().color(theme::TEXT_MUTED)
                } else {
                    let total = if search.matches.len() >= MAX_MATCHES {
                        format!("{MAX_MATCHES}+")
                    } else {
                        search.matches.len().to_string()
                    };
                    let current = search.current.map_or(0, |index| index + 1);
                    RichText::new(format!("{current} of {total}"))
                        .small()
                        .color(theme::TEXT_MUTED)
                };
                ui.label(status);

                if ui.button("↑").on_hover_text("Previous match (Shift+F3)").clicked() {
                    actions.push(FindAction::Previous);
                }
                if ui.button("↓").on_hover_text("Next match (F3)").clicked() {
                    actions.push(FindAction::Next);
                }
                ui.toggle_value(&mut search.replace_visible, "Replace");
                if ui.button("×").on_hover_text("Close (Esc)").clicked() {
                    actions.push(FindAction::Close);
                }
            });

            if search.replace_visible {
                ui.horizontal(|ui| {
                    let response = ui.add(
                        TextEdit::singleline(&mut search.replacement)
                            .id(egui::Id::new("find-replacement"))
                            .hint_text("Replace with (use $1 for groups in regex mode)")
                            .desired_width(240.0),
                    );
                    if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                        actions.push(FindAction::Replace);
                        response.request_focus();
                    }
                    ui.add_enabled_ui(!read_only, |ui| {
                        if ui.button("Replace").clicked() {
                            actions.push(FindAction::Replace);
                        }
                        if ui.button("Replace All").clicked() {
                            actions.push(FindAction::ReplaceAll);
                        }
                    });
                    if read_only {
                        ui.label(
                            RichText::new("Read-only mode")
                                .small()
                                .color(theme::TEXT_MUTED),
                        );
                    }
                });
            }

            if ui.input(|input| input.key_pressed(Key::Escape))
                && ui.ctx().memory(|memory| {
                    memory.has_focus(egui::Id::new("find-query"))
                        || memory.has_focus(egui::Id::new("find-replacement"))
                })
            {
                actions.push(FindAction::Close);
            }
        });

    actions
}
