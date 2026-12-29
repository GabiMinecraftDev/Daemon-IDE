use egui::{Color32, Context, CornerRadius, FontId, Stroke, TextStyle, Theme, Visuals};
use std::sync::atomic::{AtomicU8, Ordering};

const DARK_THEME: u8 = 1;
const LIGHT_THEME: u8 = 2;
static ACTIVE_THEME: AtomicU8 = AtomicU8::new(0);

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

pub fn bg() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(248, 249, 251) } else { BG }
}

pub fn panel() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(241, 243, 246) } else { PANEL }
}

pub fn surface() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(255, 255, 255) } else { SURFACE }
}

pub fn surface_hover() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(235, 239, 245) } else { SURFACE_HOVER }
}

pub fn editor() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(255, 255, 255) } else { EDITOR }
}

pub fn border() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(205, 211, 220) } else { BORDER }
}

pub fn border_soft() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(218, 223, 230) } else { BORDER_SOFT }
}

pub fn text() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(32, 36, 44) } else { TEXT }
}

pub fn text_muted() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(103, 112, 126) } else { TEXT_MUTED }
}

pub fn accent() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(37, 99, 235) } else { ACCENT }
}

pub fn accent_soft() -> Color32 {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME { Color32::from_rgb(219, 234, 254) } else { ACCENT_SOFT }
}

pub fn apply(ctx: &Context) {
    if ACTIVE_THEME.load(Ordering::Relaxed) == DARK_THEME {
        return;
    }
    ACTIVE_THEME.store(DARK_THEME, Ordering::Relaxed);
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

pub fn apply_theme(ctx: &Context, preference: crate::settings::ThemePreference) {
    match preference {
        crate::settings::ThemePreference::Dark => apply(ctx),
        crate::settings::ThemePreference::Light => apply_light(ctx),
        crate::settings::ThemePreference::System => {
            if ctx.system_theme() == Some(Theme::Light) {
                apply_light(ctx);
            } else {
                apply(ctx);
            }
        }
    }
}

fn apply_light(ctx: &Context) {
    if ACTIVE_THEME.load(Ordering::Relaxed) == LIGHT_THEME {
        return;
    }
    ACTIVE_THEME.store(LIGHT_THEME, Ordering::Relaxed);
    ctx.set_theme(Theme::Light);
    let mut visuals = Visuals::light();
    visuals.panel_fill = panel();
    visuals.window_fill = bg();
    visuals.extreme_bg_color = editor();
    visuals.faint_bg_color = panel();
    visuals.selection.bg_fill = accent_soft();
    visuals.selection.stroke = Stroke::new(1.0, accent());
    visuals.window_stroke = Stroke::new(1.0, border());
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.widgets.noninteractive.bg_fill = panel();
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border_soft());
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);
    visuals.widgets.inactive.bg_fill = surface();
    visuals.widgets.inactive.weak_bg_fill = surface();
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border_soft());
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
    visuals.widgets.hovered.bg_fill = surface_hover();
    visuals.widgets.hovered.weak_bg_fill = surface_hover();
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(186, 196, 209));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);
    visuals.widgets.active.bg_fill = accent_soft();
    visuals.widgets.active.weak_bg_fill = accent_soft();
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    visuals.widgets.active.corner_radius = CornerRadius::same(5);
    visuals.override_text_color = Some(text());

    let mut style = (*ctx.style_of(Theme::Light)).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 5.0);
    style.spacing.indent = 14.0;
    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(12.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
    ctx.set_style_of(Theme::Light, style);
}

#[cfg(test)]
mod tests {
    use super::{ACCENT_SOFT, EDITOR, Theme, accent, apply, apply_light, editor, panel, text};
    use std::sync::atomic::Ordering;

    fn reset_theme_cache() {
        super::ACTIVE_THEME.store(0, Ordering::Relaxed);
    }

    #[test]
    fn custom_dark_theme_is_active() {
        reset_theme_cache();
        let ctx = egui::Context::default();

        apply(&ctx);

        assert_eq!(ctx.theme(), Theme::Dark);
        let visuals = &ctx.style_of(Theme::Dark).visuals;
        assert_eq!(visuals.extreme_bg_color, EDITOR);
        assert_eq!(visuals.selection.bg_fill, ACCENT_SOFT);
    }

    #[test]
    fn custom_light_theme_has_light_surfaces_and_dark_text() {
        reset_theme_cache();
        let ctx = egui::Context::default();

        apply_light(&ctx);

        assert_eq!(ctx.theme(), Theme::Light);
        let visuals = &ctx.style_of(Theme::Light).visuals;
        assert_eq!(visuals.panel_fill, panel());
        assert_eq!(visuals.extreme_bg_color, editor());
        assert_eq!(visuals.selection.stroke.color, accent());
        assert_eq!(visuals.override_text_color, Some(text()));
    }
}
