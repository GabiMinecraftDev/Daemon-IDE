#!cfg_attr(not(target_arch = "wasm32"), windows_subsystem = "windows")
mod gpu_renderer;

use gpu_renderer::GpuPowerManager;

fn main() -> eframe::Result<()> {
    let gpu_manager = GpuPowerManager::new();
    gpu_manager.configure();

    eframe_app::app::create()?;
    println!("[IDE] Daemon IDE started successfully");
    Ok(())
}
