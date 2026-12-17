use std::path::{Path, PathBuf};
use std::process::Command;

fn find_windres_recursive(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 || !dir.exists() {
        return None;
    }
    if dir.join("windres.exe").exists() {
        return Some(dir.to_path_buf());
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir()
                && let Some(found) = find_windres_recursive(&p, depth - 1)
            {
                return Some(found);
            }
        }
    }
    None
}

fn locate_windres_dir() -> Option<PathBuf> {
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let links = Path::new(&local_app).join(r"Microsoft\WinGet\Links");
        if links.join("windres.exe").exists() {
            return Some(links);
        }
        let pkgs = Path::new(&local_app).join(r"Microsoft\WinGet\Packages");
        if let Some(found) = find_windres_recursive(&pkgs, 6) {
            return Some(found);
        }
    }
    for fixed in [
        r"C:\msys64\ucrt64\bin",
        r"C:\msys64\mingw64\bin",
        r"C:\mingw64\bin",
        r"C:\ProgramData\chocolatey\bin",
    ] {
        let p = Path::new(fixed);
        if p.join("windres.exe").exists() {
            return Some(p.to_path_buf());
        }
    }
    None
}

fn rc_candidates(target_arch: &str) -> Vec<PathBuf> {
    let arch_dir = match target_arch {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x64",
    };
    let mut out = vec![PathBuf::from("rc.exe")];
    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        let bin_root = Path::new(root);
        let Ok(entries) = std::fs::read_dir(bin_root) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort_by(|a, b| b.cmp(a));
        for ver in versions {
            let candidate = ver.join(arch_dir).join("rc.exe");
            if candidate.exists() {
                out.push(candidate);
            }
        }
    }
    out
}

fn compile_with_rc(rc_file: &Path, out_dir: &Path, target_arch: &str) -> Option<PathBuf> {
    let res_file = out_dir.join("app_icon.res");
    let (Some(rc_s), Some(res_s)) = (rc_file.to_str(), res_file.to_str()) else {
        return None;
    };
    for rc_exe in rc_candidates(target_arch) {
        if let Ok(out) = Command::new(&rc_exe)
            .args(["/nologo", "/fo", res_s, rc_s])
            .output()
            && out.status.success()
            && res_file.exists()
        {
            return Some(res_file);
        }
    }
    None
}

fn compile_with_windres(rc_file: &Path, out_dir: &Path) -> Option<PathBuf> {
    let obj_file = out_dir.join("app_icon.o");
    let (Some(rc_s), Some(obj_s)) = (rc_file.to_str(), obj_file.to_str()) else {
        return None;
    };
    let mut cmd = if let Some(bin_dir) = locate_windres_dir() {
        let current_path = std::env::var("PATH").unwrap_or_default();
        let full_path = format!("{};{}", bin_dir.display(), current_path);
        let mut c = Command::new(bin_dir.join("windres.exe"));
        c.env("PATH", full_path);
        c
    } else {
        Command::new("windres.exe")
    };

    if let Ok(out) = cmd.args(["-O", "coff", rc_s, "-o", obj_s]).output()
        && out.status.success()
        && obj_file.exists()
    {
        return Some(obj_file);
    }
    None
}

fn embed_windows_icon() {
    let (Ok(manifest_dir), Ok(out_dir)) = (
        std::env::var("CARGO_MANIFEST_DIR"),
        std::env::var("OUT_DIR"),
    ) else {
        return;
    };
    let icon_path = PathBuf::from(manifest_dir).join("assets").join("favicon.ico");
    if !icon_path.exists() {
        return;
    }

    let out_dir = PathBuf::from(out_dir);
    let rc_file = out_dir.join("app_icon.rc");
    let icon_fwd = icon_path.to_string_lossy().replace('\\', "/");
    if std::fs::write(&rc_file, format!("1 ICON \"{icon_fwd}\"\n")).is_err() {
        return;
    }

    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();

    let linked = if target_env == "msvc" {
        compile_with_rc(&rc_file, &out_dir, &target_arch)
            .or_else(|| compile_with_windres(&rc_file, &out_dir))
    } else {
        compile_with_windres(&rc_file, &out_dir)
            .or_else(|| compile_with_rc(&rc_file, &out_dir, &target_arch))
    };

    if let Some(artifact) = linked {
        println!("cargo:rustc-link-arg-bin=ai-control-center={}", artifact.display());
    } else {
        println!("cargo:warning=No Windows resource compiler (rc.exe or windres.exe) found; exe icon skipped.");
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/favicon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    embed_windows_icon();
}