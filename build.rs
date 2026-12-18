use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon();
    }
}

fn embed_windows_icon() {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory missing"));
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory missing"));
    let resource_file = out_dir.join("daemonide.rc");
    let resource_object = out_dir.join("daemonide-resources.o");
    let icon_path = manifest_dir.join("icons/icon.ico");
    let icon_path = icon_path.to_string_lossy().replace('\\', "/");

    fs::write(&resource_file, format!("1 ICON \"{icon_path}\"\n"))
        .expect("failed to write the Windows icon resource file");

    let configured_windres = env::var_os("WINDRES");
    let candidates = configured_windres
        .into_iter()
        .chain(["x86_64-w64-mingw32-windres".into(), "windres".into()]);

    for candidate in candidates {
        match Command::new(&candidate)
            .arg(&resource_file)
            .args(["-O", "coff", "-o"])
            .arg(&resource_object)
            .output()
        {
            Ok(output) if output.status.success() => {
                println!(
                    "cargo:rustc-link-arg-bin=daemonide={}",
                    resource_object.display()
                );
                return;
            }
            Ok(output) => {
                panic!(
                    "{} failed to compile the Windows icon resource: {}",
                    candidate.to_string_lossy(),
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!(
                "failed to run {} for the Windows icon resource: {error}",
                candidate.to_string_lossy()
            ),
        }
    }

    panic!("could not find windres to embed icons/icon.ico; install MinGW-w64 or set WINDRES");
}
