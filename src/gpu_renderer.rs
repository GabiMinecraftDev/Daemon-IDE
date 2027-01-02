#[cfg(target_os = "linux")]
use std::{fs, path::Path};

#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerSource {
    Battery,
    AC,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuVendor {
    Nvidia,
    AMD,
    Intel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuPreference {
    PowerSaving,
    HighPerformance,
}

#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub vendor: GpuVendor,
    pub pci_id: String,
    pub driver: String,
}

#[derive(Debug)]
pub struct GpuPowerManager {
    pub power: PowerSource,
    pub preference: GpuPreference,
    pub dedicated_gpu: Option<GpuInfo>,
}

impl GpuPowerManager {
    pub fn new(user_preference: egui_ui::settings::GpuPreference) -> Self {
        let power = detect_power_source();

        let dedicated_gpu = detect_dedicated_gpu();

        let preference = select_gpu_preference(user_preference, power, dedicated_gpu.is_some());

        Self {
            power,
            preference,
            dedicated_gpu,
        }
    }

    pub fn configure(&self) {
        println!("[GPU] Power source: {:?}", self.power);
        println!("[GPU] Preference: {:?}", self.preference);

        if let Some(gpu) = &self.dedicated_gpu {
            println!("[GPU] Dedicated GPU: {:?}", gpu.vendor);
            println!("[GPU] PCI ID: {}", gpu.pci_id);
            println!("[GPU] Driver: {}", gpu.driver);
        } else {
            println!("[GPU] No dedicated GPU detected");
        }

        self.apply_platform_preference();
    }

    fn apply_platform_preference(&self) {
        #[cfg(target_os = "linux")]
        self.configure_linux();

        #[cfg(target_os = "windows")]
        self.configure_windows();

        #[cfg(target_os = "macos")]
        self.configure_macos();
    }

    #[cfg(target_os = "linux")]
    fn configure_linux(&self) {
        match self.preference {
            GpuPreference::PowerSaving => {
                println!("[GPU] Requesting default GPU (iGPU)");

                std::env::remove_var("DRI_PRIME");
                std::env::remove_var("__NV_PRIME_RENDER_OFFLOAD");
                std::env::remove_var("__GLX_VENDOR_LIBRARY_NAME");
            }

            GpuPreference::HighPerformance => {
                let Some(gpu) = &self.dedicated_gpu else {
                    return;
                };

                match gpu.vendor {
                    GpuVendor::Nvidia => {
                        if gpu.driver == "nvidia" {
                            println!("[GPU] Requesting NVIDIA PRIME render offload");

                            std::env::remove_var("DRI_PRIME");

                            std::env::set_var("__NV_PRIME_RENDER_OFFLOAD", "1");
                            std::env::set_var("__GLX_VENDOR_LIBRARY_NAME", "nvidia");
                        } else {
                            println!("[GPU] Requesting Mesa PRIME");

                            std::env::set_var("DRI_PRIME", "1");
                        }
                    }

                    GpuVendor::AMD | GpuVendor::Intel => {
                        println!("[GPU] Requesting Mesa PRIME");

                        std::env::set_var("DRI_PRIME", "1");
                    }
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn configure_windows(&self) {
        let preference = match self.preference {
            GpuPreference::PowerSaving => 1,
            GpuPreference::HighPerformance => 2,
        };
        let executable = match std::env::current_exe() {
            Ok(executable) => executable,
            Err(error) => {
                eprintln!("[GPU] Windows: failed to locate the application executable: {error}");
                return;
            }
        };

        let result = Command::new("reg.exe")
            .args([
                "add",
                r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences",
                "/v",
            ])
            .arg(executable.as_os_str())
            .args(["/t", "REG_SZ", "/d"])
            .arg(format!("GpuPreference={preference};"))
            .arg("/f")
            .output();

        match result {
            Ok(output) if output.status.success() => {
                println!("[GPU] Windows: saved GPU preference {preference} for the next launch");
            }
            Ok(output) => {
                eprintln!(
                    "[GPU] Windows: failed to save GPU preference: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
            Err(error) => {
                eprintln!("[GPU] Windows: failed to run reg.exe: {error}");
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn configure_macos(&self) {
        println!("[GPU] macOS: GPU selection managed by the operating system");
    }
}

fn select_gpu_preference(
    user_preference: egui_ui::settings::GpuPreference,
    power: PowerSource,
    has_dedicated_gpu: bool,
) -> GpuPreference {
    match user_preference {
        egui_ui::settings::GpuPreference::Automatic => match power {
            PowerSource::Battery => GpuPreference::PowerSaving,
            PowerSource::AC | PowerSource::Unknown if has_dedicated_gpu => {
                GpuPreference::HighPerformance
            }
            PowerSource::AC | PowerSource::Unknown => GpuPreference::PowerSaving,
        },
        egui_ui::settings::GpuPreference::PowerSaving => GpuPreference::PowerSaving,
        egui_ui::settings::GpuPreference::HighPerformance => GpuPreference::HighPerformance,
    }
}

pub fn detect_power_source() -> PowerSource {
    #[cfg(target_os = "linux")]
    {
        return detect_linux_power();
    }

    #[cfg(target_os = "windows")]
    {
        return detect_windows_power();
    }

    #[cfg(target_os = "macos")]
    {
        return detect_macos_power();
    }

    #[allow(unreachable_code)]
    PowerSource::Unknown
}

#[cfg(target_os = "linux")]
fn detect_linux_power() -> PowerSource {
    let root = Path::new("/sys/class/power_supply");

    let Ok(entries) = fs::read_dir(root) else {
        return PowerSource::Unknown;
    };

    let mut has_battery = false;
    let mut has_ac = false;

    for entry in entries.flatten() {
        let path = entry.path();

        let supply_type = fs::read_to_string(path.join("type")).unwrap_or_default();

        let supply_type = supply_type.trim();

        if supply_type == "Battery" {
            has_battery = true;
        }

        if supply_type == "Mains" || supply_type == "USB" || supply_type == "USB_C" {
            let online = fs::read_to_string(path.join("online")).unwrap_or_default();

            if online.trim() == "1" {
                has_ac = true;
            }
        }
    }

    if has_ac {
        PowerSource::AC
    } else if has_battery {
        PowerSource::Battery
    } else {
        PowerSource::Unknown
    }
}

#[cfg(target_os = "windows")]
fn detect_windows_power() -> PowerSource {
    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }

    let mut status = SystemPowerStatus {
        ac_line_status: 255,
        battery_flag: 0,
        battery_life_percent: 255,
        system_status_flag: 0,
        battery_life_time: 0,
        battery_full_life_time: 0,
    };

    let result = unsafe { GetSystemPowerStatus(&mut status) };

    if result == 0 {
        return PowerSource::Unknown;
    }

    match status.ac_line_status {
        0 => PowerSource::Battery,
        1 => PowerSource::AC,
        _ => PowerSource::Unknown,
    }
}

#[cfg(target_os = "macos")]
fn detect_macos_power() -> PowerSource {
    let output = Command::new("pmset").args(["-g", "batt"]).output();

    let Ok(output) = output else {
        return PowerSource::Unknown;
    };

    let text = String::from_utf8_lossy(&output.stdout);

    if text.contains("AC Power") {
        PowerSource::AC
    } else if text.contains("Battery Power") {
        PowerSource::Battery
    } else {
        PowerSource::Unknown
    }
}

pub fn detect_dedicated_gpu() -> Option<GpuInfo> {
    #[cfg(target_os = "linux")]
    {
        return detect_linux_gpu();
    }
    #[cfg(target_os = "windows")]
    {
        return detect_windows_gpu();
    }
    #[cfg(target_os = "macos")]
    {
        None
    }
}

#[cfg(target_os = "windows")]
fn detect_windows_gpu() -> Option<GpuInfo> {
    let output = match Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance -ClassName Win32_VideoController | ForEach-Object { Write-Output ($_.Name + [char]9 + $_.PNPDeviceID + [char]9 + $_.DriverVersion) }",
        ])
        .output()
    {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            eprintln!(
                "[GPU] Windows: adapter detection failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
            return None;
        }
        Err(error) => {
            eprintln!("[GPU] Windows: failed to run PowerShell for adapter detection: {error}");
            return None;
        }
    };

    parse_windows_gpu_inventory(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(any(target_os = "windows", test))]
fn parse_windows_gpu_inventory(inventory: &str) -> Option<GpuInfo> {
    let mut gpus: Vec<_> = inventory
        .lines()
        .filter_map(|line| {
            let mut fields = line.trim_end_matches('\r').split('\t');
            let name = fields.next()?.trim();
            let pci_id = fields.next()?.trim();
            let driver = fields.next().unwrap_or_default().trim();
            let device = pci_id.to_ascii_uppercase();

            let vendor = if device.contains("VEN_10DE") {
                GpuVendor::Nvidia
            } else if device.contains("VEN_1002") {
                GpuVendor::AMD
            } else if device.contains("VEN_8086") && name.to_ascii_lowercase().contains("arc") {
                GpuVendor::Intel
            } else {
                return None;
            };

            Some(GpuInfo {
                vendor,
                pci_id: pci_id.to_string(),
                driver: if driver.is_empty() {
                    "unknown".to_string()
                } else {
                    driver.to_string()
                },
            })
        })
        .collect();
    gpus.sort_by_key(|gpu| match gpu.vendor {
        GpuVendor::Nvidia => 0,
        GpuVendor::AMD => 1,
        GpuVendor::Intel => 2,
    });
    gpus.into_iter().next()
}

#[cfg(target_os = "linux")]
fn detect_linux_gpu() -> Option<GpuInfo> {
    let root = Path::new("/sys/bus/pci/devices");
    let entries = fs::read_dir(root).ok()?;

    let mut devices = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();

        let class = fs::read_to_string(path.join("class")).unwrap_or_default();

        if !class.trim().starts_with("0x03") {
            continue;
        }

        let vendor_id = fs::read_to_string(path.join("vendor"))
            .unwrap_or_default()
            .trim()
            .to_string();

        let device_id = fs::read_to_string(path.join("device"))
            .unwrap_or_default()
            .trim()
            .to_string();

        let vendor = match vendor_id.as_str() {
            "0x10de" => GpuVendor::Nvidia,
            "0x1002" => GpuVendor::AMD,
            "0x8086" => GpuVendor::Intel,
            _ => continue,
        };

        let boot_vga = fs::read_to_string(path.join("boot_vga"))
            .ok()
            .map(|value| value.trim() == "1");

        let driver = fs::read_link(path.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string()))
            .unwrap_or_else(|| "unknown".to_string());

        devices.push((vendor, device_id, driver, boot_vga));
    }

    let has_primary_gpu = devices.iter().any(|(_, _, _, boot)| *boot == Some(true));

    let mut candidates: Vec<_> = devices
        .into_iter()
        .filter(|(vendor, _, _, boot)| match boot {
            Some(true) => false,
            Some(false) => true,
            None => has_primary_gpu && matches!(vendor, GpuVendor::Nvidia | GpuVendor::AMD),
        })
        .collect();

    candidates.sort_by_key(|(vendor, _, _, _)| match vendor {
        GpuVendor::Nvidia => 0,
        GpuVendor::AMD => 1,
        GpuVendor::Intel => 2,
    });

    let (vendor, device_id, driver, _) = candidates.into_iter().next()?;

    Some(GpuInfo {
        vendor,
        pci_id: device_id,
        driver,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        parse_windows_gpu_inventory, select_gpu_preference, GpuPreference, GpuVendor, PowerSource,
    };
    use egui_ui::settings::GpuPreference as UserGpuPreference;

    #[test]
    fn automatic_preference_uses_dedicated_gpu_when_power_source_is_unknown() {
        assert_eq!(
            select_gpu_preference(UserGpuPreference::Automatic, PowerSource::Unknown, true),
            GpuPreference::HighPerformance
        );
    }

    #[test]
    fn automatic_preference_keeps_power_saving_without_dedicated_gpu_when_power_is_unknown() {
        assert_eq!(
            select_gpu_preference(UserGpuPreference::Automatic, PowerSource::Unknown, false),
            GpuPreference::PowerSaving
        );
    }

    #[test]
    fn explicit_gpu_preference_overrides_power_source_and_detection() {
        assert_eq!(
            select_gpu_preference(UserGpuPreference::PowerSaving, PowerSource::Unknown, true),
            GpuPreference::PowerSaving
        );
        assert_eq!(
            select_gpu_preference(
                UserGpuPreference::HighPerformance,
                PowerSource::Battery,
                false
            ),
            GpuPreference::HighPerformance
        );
    }
    #[test]
    fn windows_gpu_inventory_prefers_nvidia_over_other_adapters() {
        let inventory = concat!(
            "Intel(R) UHD Graphics\tPCI\\VEN_8086&DEV_9A49\t31.0.101.5590\n",
            "AMD Radeon RX 7800 XT\tPCI\\VEN_1002&DEV_747E\t32.0.12033.1030\n",
            "NVIDIA GeForce RTX 4070\tPCI\\VEN_10DE&DEV_2786\t32.0.15.7216\n",
        );

        let gpu = parse_windows_gpu_inventory(inventory).expect("dedicated GPU should be found");

        assert_eq!(gpu.vendor, GpuVendor::Nvidia);
        assert!(gpu.pci_id.contains("DEV_2786"));
        assert_eq!(gpu.driver, "32.0.15.7216");
    }

    #[test]
    fn windows_gpu_inventory_ignores_integrated_and_non_pci_adapters() {
        let inventory = concat!(
            "Intel(R) UHD Graphics\tPCI\\VEN_8086&DEV_9A49\t31.0.101.5590\n",
            "Microsoft Basic Display Adapter\tROOT\\BasicDisplay\t10.0.1.0\n",
        );

        assert!(parse_windows_gpu_inventory(inventory).is_none());
    }
}
