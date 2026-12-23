//! Build script for `vedionotes-desktop`:
//! - Records the active `rustc --version` for the About page.
//! - On Windows targets (both `msvc` and `gnu`), compiles `icons/icon.ico` into
//!   a native Win32 `ICON` resource without requiring external build crates.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../icons/icon.ico");

    if let Ok(output) = Command::new(env::var("RUSTC").unwrap_or_else(|_| "rustc".into()))
        .arg("--version")
        .output()
    {
        if output.status.success() {
            let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !ver.is_empty() {
                println!("cargo:rustc-env=VIDEO_DISTILLER_RUST_VERSION={ver}");
            }
        }
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let icon_path = manifest_dir
        .join("..")
        .join("..")
        .join("icons")
        .join("icon.ico");
    let icon_path = icon_path
        .canonicalize()
        .unwrap_or(icon_path);
    if !icon_path.is_file() {
        panic!("Missing Windows icon asset at {}", icon_path.display());
    }

    // Use forward slashes and escape quotes for both llvm-rc and windres compatibility.
    let icon_rc = icon_path.to_string_lossy().replace('\\', "/").replace('"', "\\\"");
    let rc_file = out_dir.join("vedionotes.rc");
    let rc_content = format!("1 ICON \"{icon_rc}\"\n");
    fs::write(&rc_file, rc_content).expect("write vedionotes.rc");

    match target_env.as_str() {
        "msvc" => {
            let res_file = out_dir.join("vedionotes.res");
            let rc_bin = env::var("RC_x86_64_pc_windows_msvc")
                .or_else(|_| env::var("RC"))
                .unwrap_or_else(|_| "llvm-rc".into());
            let status = Command::new(&rc_bin)
                .arg(format!("/fo{}", res_file.display()))
                .arg(&rc_file)
                .status()
                .unwrap_or_else(|e| panic!("failed to invoke resource compiler `{rc_bin}`: {e}"));
            if !status.success() {
                panic!("resource compiler `{rc_bin}` failed with status {status}");
            }
            println!("cargo:rustc-link-arg-bin=VedioNotes={}", res_file.display());
        }
        "gnu" => {
            let obj_file = out_dir.join("vedionotes_res.o");
            let windres = env::var("WINDRES")
                .or_else(|_| env::var("RC_x86_64_pc_windows_gnu"))
                .unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
            let status = Command::new(&windres)
                .args(["-O", "coff", "-i"])
                .arg(&rc_file)
                .arg("-o")
                .arg(&obj_file)
                .status()
                .unwrap_or_else(|e| panic!("failed to invoke `{windres}`: {e}"));
            if !status.success() {
                panic!("windres `{windres}` failed with status {status}");
            }
            println!("cargo:rustc-link-arg-bin=VedioNotes={}", obj_file.display());
        }
        other => {
            println!("cargo:warning=Skipping icon embedding for unsupported Windows env: {other}");
        }
    }
}
