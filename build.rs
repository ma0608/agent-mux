use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("assets").join("icon.ico");
    if !ico_path.exists() {
        return;
    }

    let Some(rc_exe) = find_windows_rc_exe() else {
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_file = out_dir.join("agent_mux_icon.rc");
    let res_file = out_dir.join("agent_mux_icon.res");

    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    let rc_body = format!("1 ICON \"{ico_escaped}\"\n");
    if fs::write(&rc_file, rc_body).is_err() {
        return;
    }

    let status = Command::new(rc_exe)
        .args([
            "/nologo",
            "/fo",
            &res_file.to_string_lossy(),
            &rc_file.to_string_lossy(),
        ])
        .status();

    if matches!(status, Ok(s) if s.success()) && res_file.exists() {
        println!("cargo:rustc-link-arg-bins={}", res_file.display());
    }
}

fn find_windows_rc_exe() -> Option<PathBuf> {
    if let Some(path_os) = env::var_os("PATH") {
        for dir in env::split_paths(&path_os) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = fs::read_dir(kits_bin).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    versions.sort();
    versions.pop()
}
