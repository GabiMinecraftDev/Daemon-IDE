use egui::{Color32, Context, CornerRadius, FontId, Stroke, TextStyle, Theme, Visuals};

pub const BG: Color32 = Color32::from_rgb(24, 26, 31);
pub const PANEL: Color32 = Color32::from_rgb(30, 33, 40);
pub const SURFACE: Color32 = Color32::from_rgb(35, 38, 46);
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(43, 47, 57);
pub const EDITOR: Color32 = Color32::from_rgb(27, 29, 35);
pub const BORDER: Color32 = Color32::from_rgb(49, 53, 63);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(42, 45, 54);
pub const TEXT: Color32 = Color32::from_rgb(215, 219, 227);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(151, 158, 174);
pub const ACCENT: Color32 = Color32::from_rgb(94, 139, 234);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(49, 66, 98);

pub fn apply(ctx: &Context) {
    ctx.set_theme(Theme::Dark);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = EDITOR;
    visuals.faint_bg_color = SURFACE;
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
    visuals.widgets.hovered.bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(72, 78, 92));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);
    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);
    visuals.override_text_color = Some(TEXT);

    let mut style = (*ctx.style_of(Theme::Dark)).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 5.0);
    style.spacing.indent = 14.0;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(13.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(12.5));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(13.0));
    ctx.set_style_of(Theme::Dark, style);
}

#[cfg(test)]
mod tests {
    use super::{ACCENT_SOFT, EDITOR, Theme, apply};

    #[test]
    fn custom_dark_theme_is_active() {
        let ctx = egui::Context::default();

        apply(&ctx);

        assert_eq!(ctx.theme(), Theme::Dark);
        let visuals = &ctx.style_of(Theme::Dark).visuals;
        assert_eq!(visuals.extreme_bg_color, EDITOR);
        assert_eq!(visuals.selection.bg_fill, ACCENT_SOFT);
    }
}
