#!cfg_attr(not(target_arch = "wasm32"), windows_subsystem = "windows")
mod gpu_renderer;

use gpu_renderer::GpuPowerManager;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let workspace_root = args
        .next()
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?);

    if args.next().is_some() {
        return Err("Usage: daemonide [dossier]".into());
    }

    let workspace_root = workspace_root.canonicalize()?;
    if !workspace_root.is_dir() {
        return Err(format!(
            "Le chemin n'est pas un dossier : {}",
            workspace_root.display()
        )
        .into());
    }

    let gpu_preference = egui_ui::settings::load_gpu_preference().unwrap_or_else(|error| {
        eprintln!("[GPU] Failed to load preference: {error}; using automatic selection");
        egui_ui::settings::GpuPreference::Automatic
    });
    let gpu_manager = GpuPowerManager::new(gpu_preference);
    gpu_manager.configure();

    eframe_app::app::create(workspace_root)?;
    println!("[IDE] Daemon IDE started successfully");
    Ok(())
}
