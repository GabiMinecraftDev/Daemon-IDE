use crate::theme;
use egui::{Align, Context, Layout, RichText, Window};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(PartialEq)]
enum SettingsTab {
    General,
    Editor,
    Appearance,
    Performance,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ThemePreference {
    Dark,
    Light,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuPreference {
    Automatic,
    PowerSaving,
    HighPerformance,
}

impl GpuPreference {
    fn as_config_value(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::PowerSaving => "power_saving",
            Self::HighPerformance => "high_performance",
        }
    }

    fn from_config_value(value: &str) -> io::Result<Self> {
        match value {
            "automatic" => Ok(Self::Automatic),
            "power_saving" => Ok(Self::PowerSaving),
            "high_performance" => Ok(Self::HighPerformance),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid GPU preference: {value}"),
            )),
        }
    }
}

fn gpu_preference_config_path() -> io::Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let mut config_dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;

    #[cfg(target_os = "macos")]
    let mut config_dir = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?
        .join("Library")
        .join("Application Support");

    #[cfg(target_os = "linux")]
    let mut config_dir = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?
            .join(".config"),
    };

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    return Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "GPU preference configuration is not supported on this platform",
    ));

    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    config_dir.push("daemonide");
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    config_dir.push("gpu-preference");
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    Ok(config_dir)
}

pub fn load_gpu_preference() -> io::Result<GpuPreference> {
    let path = gpu_preference_config_path()?;
    match fs::read_to_string(path) {
        Ok(value) => GpuPreference::from_config_value(value.trim()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(GpuPreference::Automatic),
        Err(error) => Err(error),
    }
}

fn save_gpu_preference(preference: GpuPreference) -> io::Result<()> {
    let path = gpu_preference_config_path()?;
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "GPU preference configuration path has no parent",
        )
    })?;
    fs::create_dir_all(parent)?;
    fs::write(path, preference.as_config_value())
}

pub struct SettingsState {
    selected_tab: SettingsTab,
    notifications_enabled: bool,
    restore_session: bool,
    auto_save_enabled: bool,
    editor_font_size: f32,
    word_wrap_enabled: bool,
    line_numbers_enabled: bool,
    minimap_enabled: bool,
    theme_preference: ThemePreference,
    gpu_preference: GpuPreference,
    gpu_preference_error: Option<String>,
    actual_gpu: Option<String>,
    persisted: PersistedSettings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct PersistedSettings {
    notifications_enabled: bool,
    restore_session: bool,
    auto_save_enabled: bool,
    editor_font_size: f32,
    word_wrap_enabled: bool,
    line_numbers_enabled: bool,
    minimap_enabled: bool,
    theme_preference: String,
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            notifications_enabled: true,
            restore_session: true,
            auto_save_enabled: false,
            editor_font_size: 14.0,
            word_wrap_enabled: true,
            line_numbers_enabled: true,
            minimap_enabled: false,
            theme_preference: "dark".to_owned(),
        }
    }
}

fn settings_config_path() -> io::Result<PathBuf> {
    let mut config_dir = gpu_config_dir()?;
    config_dir.push("settings.json");
    Ok(config_dir)
}

fn gpu_config_dir() -> io::Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let mut config_dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;

    #[cfg(target_os = "macos")]
    let mut config_dir = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?
        .join("Library")
        .join("Application Support");

    #[cfg(target_os = "linux")]
    let mut config_dir = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?
            .join(".config"),
    };

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    return Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Configuration is not supported on this platform",
    ));

    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    config_dir.push("daemonide");
    Ok(config_dir)
}

fn load_persisted_settings() -> (PersistedSettings, Option<String>) {
    let path = match settings_config_path() {
        Ok(path) => path,
        Err(error) => return (PersistedSettings::default(), Some(error.to_string())),
    };
    match fs::read_to_string(path) {
        Ok(value) => match serde_json::from_str::<PersistedSettings>(&value) {
            Ok(settings) => (settings, None),
            Err(error) => (
                PersistedSettings::default(),
                Some(format!("invalid settings file: {error}")),
            ),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            (PersistedSettings::default(), None)
        }
        Err(error) => (PersistedSettings::default(), Some(error.to_string())),
    }
}

fn save_persisted_settings(settings: &PersistedSettings) -> io::Result<()> {
    let path = settings_config_path()?;
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Settings configuration path has no parent",
        )
    })?;
    fs::create_dir_all(parent)?;
    fs::write(path, serde_json::to_string_pretty(settings).map_err(io::Error::other)?)
}

impl Default for SettingsState {
    fn default() -> Self {
        let (gpu_preference, gpu_preference_error) = match load_gpu_preference() {
            Ok(preference) => (preference, None),
            Err(error) => {
                eprintln!("[Settings] Failed to load GPU preference: {error}");
                (GpuPreference::Automatic, Some(error.to_string()))
            }
        };
        let (persisted, settings_error) = load_persisted_settings();
        let theme_preference = match persisted.theme_preference.as_str() {
            "light" => ThemePreference::Light,
            "system" => ThemePreference::System,
            _ => ThemePreference::Dark,
        };
        Self {
            selected_tab: SettingsTab::General,
            notifications_enabled: persisted.notifications_enabled,
            restore_session: persisted.restore_session,
            auto_save_enabled: persisted.auto_save_enabled,
            editor_font_size: persisted.editor_font_size.clamp(10.0, 24.0),
            word_wrap_enabled: persisted.word_wrap_enabled,
            line_numbers_enabled: persisted.line_numbers_enabled,
            minimap_enabled: persisted.minimap_enabled,
            theme_preference,
            gpu_preference,
            gpu_preference_error: gpu_preference_error.or(settings_error),
            actual_gpu: None,
            persisted,
        }
    }
}

impl SettingsState {
    pub fn set_actual_gpu(&mut self, actual_gpu: Option<String>) {
        self.actual_gpu = actual_gpu;
    }

    pub fn theme_preference(&self) -> ThemePreference {
        self.theme_preference
    }

    pub fn notifications_enabled(&self) -> bool {
        self.notifications_enabled
    }

    pub fn auto_save_enabled(&self) -> bool {
        self.auto_save_enabled
    }

    pub fn toggle_minimap(&mut self) {
        self.minimap_enabled = !self.minimap_enabled;
    }

    pub fn apply_to_editor(&self, editor: &mut crate::editor::EditorState) {
        editor.set_font_size(self.editor_font_size);
        editor.set_word_wrap(self.word_wrap_enabled);
        editor.set_line_numbers(self.line_numbers_enabled);
        editor.set_minimap(self.minimap_enabled);
    }

    fn persist(&mut self) {
        let theme = match self.theme_preference {
            ThemePreference::Dark => "dark",
            ThemePreference::Light => "light",
            ThemePreference::System => "system",
        };
        let settings = PersistedSettings {
            notifications_enabled: self.notifications_enabled,
            restore_session: self.restore_session,
            auto_save_enabled: self.auto_save_enabled,
            editor_font_size: self.editor_font_size,
            word_wrap_enabled: self.word_wrap_enabled,
            line_numbers_enabled: self.line_numbers_enabled,
            minimap_enabled: self.minimap_enabled,
            theme_preference: theme.to_owned(),
        };
        if settings == self.persisted {
            return;
        }
        match save_persisted_settings(&settings) {
            Ok(()) => self.persisted = settings,
            Err(error) => {
                eprintln!("[Settings] Failed to save settings: {error}");
                if self.gpu_preference_error.is_none() {
                    self.gpu_preference_error = Some(error.to_string());
                }
            }
        }
    }

    pub fn show_settings(&mut self, ctx: &Context, open: &mut bool) {
        let mut close_requested = false;
        let mut requested_gpu_preference = self.gpu_preference;

        Window::new("Settings")
            .open(open)
            .title_bar(false)
            .resizable(false)
            .fixed_size([1100.0, 500.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("Settings").color(theme::accent()));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("x").on_hover_text("Close (Esc)").clicked() {
                            close_requested = true;
                        }
                    });
                });

                ui.add_space(15.0);
                let available_height = ui.available_height();

                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(180.0, available_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            if ui
                                .selectable_label(
                                    self.selected_tab == SettingsTab::General,
                                    "General",
                                )
                                .clicked()
                            {
                                self.selected_tab = SettingsTab::General;
                            }

                            if ui
                                .selectable_label(
                                    self.selected_tab == SettingsTab::Editor,
                                    "Editor",
                                )
                                .clicked()
                            {
                                self.selected_tab = SettingsTab::Editor;
                            }

                            if ui
                                .selectable_label(
                                    self.selected_tab == SettingsTab::Appearance,
                                    "Appearance",
                                )
                                .clicked()
                            {
                                self.selected_tab = SettingsTab::Appearance;
                            }

                            if ui
                                .selectable_label(
                                    self.selected_tab == SettingsTab::Performance,
                                    "Performance",
                                )
                                .clicked()
                            {
                                self.selected_tab = SettingsTab::Performance;
                            }
                        },
                    );

                    ui.allocate_ui_with_layout(
                        egui::vec2(1.0, available_height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.separator();
                        },
                    );

                    ui.allocate_ui_with_layout(
                        ui.available_size(),
                        Layout::top_down(Align::Min),
                        |ui| match self.selected_tab {
                            SettingsTab::General => {
                                ui.heading("General");
                                ui.label("Configure startup and application behavior.");
                                ui.add_space(12.0);
                                ui.checkbox(
                                    &mut self.restore_session,
                                    "Restore previous session on startup",
                                );
                                ui.checkbox(
                                    &mut self.auto_save_enabled,
                                    "Enable automatic saving",
                                );
                                ui.checkbox(
                                    &mut self.notifications_enabled,
                                    "Show notifications",
                                );
                                ui.add_space(16.0);
                            }

                            SettingsTab::Editor => {
                                ui.heading("Editor");
                                ui.label("Customize the code editor.");
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    ui.label("Font size");
                                    ui.add(
                                        egui::Slider::new(&mut self.editor_font_size, 10.0..=24.0)
                                            .suffix(" px"),
                                    );
                                });
                                ui.checkbox(&mut self.word_wrap_enabled, "Word wrap");
                                ui.checkbox(&mut self.line_numbers_enabled, "Show line numbers");
                                ui.checkbox(&mut self.minimap_enabled, "Show minimap");
                                ui.add_space(16.0);
                            }

                            SettingsTab::Appearance => {
                                ui.heading("Appearance");
                                ui.label("Choose the interface theme.");
                                ui.add_space(12.0);
                                ui.radio_value(
                                    &mut self.theme_preference,
                                    ThemePreference::Dark,
                                    "Dark",
                                );
                                ui.radio_value(
                                    &mut self.theme_preference,
                                    ThemePreference::Light,
                                    "Light",
                                );
                                ui.radio_value(
                                    &mut self.theme_preference,
                                    ThemePreference::System,
                                    "Use system preference",
                                );
                                ui.add_space(16.0);
                            }

                            SettingsTab::Performance => {
                                ui.heading("Performance");
                                ui.label(format!(
                                    "Actual: {}",
                                    self.actual_gpu.as_deref().unwrap_or("Not detected")
                                ));
                                #[cfg(target_os = "macos")]
                                ui.label("GPU selection is managed by macOS.");
                                #[cfg(not(target_os = "macos"))]
                                ui.label("Choose which GPU Daemon IDE should prefer.");
                                #[cfg(not(target_os = "macos"))]
                                ui.radio_value(
                                    &mut requested_gpu_preference,
                                    GpuPreference::Automatic,
                                    "Automatic (based on power source)",
                                );
                                #[cfg(not(target_os = "macos"))]
                                ui.radio_value(
                                    &mut requested_gpu_preference,
                                    GpuPreference::PowerSaving,
                                    "Power-saving GPU",
                                );
                                #[cfg(not(target_os = "macos"))]
                                ui.radio_value(
                                    &mut requested_gpu_preference,
                                    GpuPreference::HighPerformance,
                                    "High-performance GPU",
                                );
                                #[cfg(target_os = "linux")]
                                ui.label("Changes take effect after restarting Daemon IDE.");
                                #[cfg(target_os = "windows")]
                                ui.label(
                                    "Windows may need an additional restart to apply GPU selection.",
                                );
                                if let Some(error) = &self.gpu_preference_error {
                                    ui.colored_label(
                                        egui::Color32::RED,
                                        format!("Could not save GPU preference: {error}"),
                                    );
                                }
                            }
                        },
                    );
                });
                ui.add_space(ui.available_height());
            });

        if requested_gpu_preference != self.gpu_preference {
            match save_gpu_preference(requested_gpu_preference) {
                Ok(()) => {
                    self.gpu_preference = requested_gpu_preference;
                    self.gpu_preference_error = None;
                }
                Err(error) => self.gpu_preference_error = Some(error.to_string()),
            }
        }

        theme::apply_theme(ctx, self.theme_preference);
        self.persist();

        if close_requested {
            *open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GpuPreference, SettingsState};

    #[test]
    fn gpu_preferences_round_trip_through_config_values() {
        for preference in [
            GpuPreference::Automatic,
            GpuPreference::PowerSaving,
            GpuPreference::HighPerformance,
        ] {
            assert_eq!(
                GpuPreference::from_config_value(preference.as_config_value())
                    .expect("known GPU preference should parse"),
                preference
            );
        }
    }

    #[test]
    fn unknown_gpu_preference_is_rejected() {
        assert!(GpuPreference::from_config_value("turbo").is_err());
    }

    #[test]
    fn minimap_toggle_updates_the_preference_applied_to_the_editor() {
        let mut settings = SettingsState::default();
        let expected = !settings.minimap_enabled;

        settings.toggle_minimap();
        let mut editor = crate::editor::EditorState::default();
        settings.apply_to_editor(&mut editor);

        assert_eq!(settings.minimap_enabled, expected);
        assert_eq!(editor.show_minimap, expected);
    }
}
