use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=screen/favicon.ico");
    println!("cargo:rerun-if-changed=screen/android-chrome-192x192.png");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("screen").join("favicon.ico");
    if !ico_path.is_file() {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("rakit_icon.rc");
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
    let rc_content = format!("1 ICON \"{}\"\n", ico_escaped);
    if fs::write(&rc_path, rc_content).is_err() {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        let res_obj = out_dir.join("rakit_icon.o");
        let status = Command::new("windres")
            .args([
                rc_path.to_string_lossy().as_ref(),
                "-O",
                "coff",
                "-o",
                res_obj.to_string_lossy().as_ref(),
            ])
            .status();
        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg={}", res_obj.display());
            }
        }
    } else if target_env == "msvc" {
        let res_file = out_dir.join("rakit_icon.res");
        let status = Command::new("rc")
            .args([
                "/nologo",
                &format!("/fo{}", res_file.display()),
                rc_path.to_string_lossy().as_ref(),
            ])
            .status();
        if let Ok(st) = status {
            if st.success() {
                println!("cargo:rustc-link-arg={}", res_file.display());
            }
        }
    }
}
