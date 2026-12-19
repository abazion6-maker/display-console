use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/hkm_app.rc");
    println!("cargo:rerun-if-changed=assets/hkm_icon.ico");
    println!("cargo:rerun-if-changed=assets/hkm_icon_64.rgba");
    println!("cargo:rerun-if-changed=assets/hkm_icon_128.rgba");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let rc_file = manifest_dir.join("assets").join("hkm_app.rc");
    if !rc_file.exists() {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res_file = out_dir.join("hkm_app.res");

    let rc_exe = find_rc_exe().unwrap_or_else(|| PathBuf::from("rc.exe"));
    let status = Command::new(rc_exe)
        .args([
            "/nologo",
            "/fo",
            &res_file.to_string_lossy(),
            &rc_file.to_string_lossy(),
        ])
        .status();

    match status {
        Ok(s) if s.success() && res_file.exists() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(s) => {
            println!("cargo:warning=rc.exe exited with {s}; EXE icon not embedded");
        }
        Err(e) => {
            println!("cargo:warning=rc.exe unavailable ({e}); EXE icon not embedded");
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(win_sdk) = std::env::var("WindowsSdkDir") {
        let ver = std::env::var("WindowsSDKVersion").unwrap_or_default();
        let trimmed = ver.trim_end_matches(['\\', '/']);
        if !trimmed.is_empty() {
            let p = PathBuf::from(&win_sdk)
                .join("bin")
                .join(trimmed)
                .join("x64")
                .join("rc.exe");
            if p.exists() {
                return Some(p);
            }
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        versions.sort();
        return versions.pop();
    }
    None
}
