use eframe::glow::HasContext;
use eframe::{App, Frame, NativeOptions};
use egui::ViewportCommand;
use egui_ui;
use std::path::PathBuf;

pub struct WindowEvents;

impl WindowEvents {
    pub fn minimize_window(ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }

    pub fn maximize_screen(ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
    }

    pub fn restore_screen(ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
    }

    pub fn close_window(ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

pub struct DaemonIDEApp {
    ui_state: egui_ui::UiState,
}

impl DaemonIDEApp {
    pub fn new(cc: &eframe::CreationContext<'_>, workspace_root: PathBuf) -> Self {
        let actual_gpu = if let Some(gl) = &cc.gl {
            Some(Self::identify_gpu(gl))
        } else {
            println!("[GPU] OpenGL context unavailable");
            None
        };

        let mut ui_state = egui_ui::UiState::default();
        ui_state.explorer.root = workspace_root;
        ui_state.settings.set_actual_gpu(actual_gpu);

        Self { ui_state }
    }

    fn identify_gpu(gl: &eframe::glow::Context) -> String {
        unsafe {
            let vendor = gl.get_parameter_string(eframe::glow::VENDOR);
            let renderer = gl.get_parameter_string(eframe::glow::RENDERER);
            let version = gl.get_parameter_string(eframe::glow::VERSION);
            let shading = gl.get_parameter_string(eframe::glow::SHADING_LANGUAGE_VERSION);

            println!("\n========== DAEMON IDE GPU ==========");
            println!("Vendor   : {}", vendor);
            println!("Renderer : {}", renderer);
            println!("OpenGL   : {}", version);
            println!("GLSL     : {}", shading);
            println!("====================================\n");

            renderer
        }
    }
}

impl App for DaemonIDEApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        let mut actions = Vec::new();
        if ctx.input(|input| input.viewport().close_requested())
            && !self.ui_state.allow_quit
            && self.ui_state.editor.has_unsaved_changes()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.ui_state.quit_prompt = true;
        }

        egui_ui::render_ui(ui, &mut self.ui_state, |action| {
            actions.push(action.to_owned());
        });

        for action in actions {
            crate::events::UiEventHandler::handle_action(&action, &ctx, &mut self.ui_state);
        }
    }
}

pub fn create(workspace_root: PathBuf) -> eframe::Result<()> {
    let icon_image = image::load_from_memory(include_bytes!("../../../icons/icon.png"))
        .expect("failed to decode the embedded Daemon IDE icon")
        .into_rgba8();

    let (icon_width, icon_height) = icon_image.dimensions();

    let icon = egui::IconData {
        rgba: icon_image.into_raw(),
        width: icon_width,
        height: icon_height,
    };

    let options = NativeOptions {
        renderer: eframe::Renderer::Glow,

        viewport: egui::ViewportBuilder::default()
            .with_title("Daemon IDE")
            .with_app_id("daemonide")
            .with_icon(icon)
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([800.0, 600.0])
            .with_decorations(false),

        ..Default::default()
    };

    eframe::run_native(
        "Daemon IDE",
        options,
        Box::new(move |cc| Ok(Box::new(DaemonIDEApp::new(cc, workspace_root)))),
    )
}
