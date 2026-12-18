use crate::{menus, theme};
use egui::{Align, Color32, Layout, RichText, Stroke, Ui, Vec2};

pub fn render(ui: &mut Ui, on_event: &mut impl FnMut(&str)) {
    egui::Frame::new()
        .fill(theme::PANEL)
        .inner_margin(egui::Margin::symmetric(10, 0))
        .stroke(Stroke::new(1.0, theme::BORDER_SOFT))
        .show(ui, |ui| {
            ui.set_height(38.0);
            ui.horizontal(|ui| {
                menus::render(ui, on_event);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for (label, action) in [
                        ("×", "close"),
                        #[cfg(target_os = "windows")]
                        ("□", "fullscreen"),
                        ("—", "minimize"),
                    ] {
                        let fill = if label == "×" {
                            theme::PANEL
                        } else {
                            Color32::TRANSPARENT
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(label).size(13.0).color(theme::TEXT_MUTED),
                                )
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(38.0, 38.0)),
                            )
                            .clicked()
                        {
                            on_event(action);
                        }
                    }
                });
            });
        });
}
