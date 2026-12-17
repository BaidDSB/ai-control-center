//! MODULE: src/ui/kit/dialogs.rs
//! OWNS: Native `rfd` file/folder pickers and `image`-backed window icon decoding.
//! DEPENDS_ON: eframe::egui::IconData, image, rfd
//! INVARIANTS: Never panics on canceled dialogs or corrupt icon files; returns Option cleanly.
//! TESTS: tests/ui_kit_tests.rs

use eframe::egui::IconData;
use std::fs;
use std::path::{Path, PathBuf};

fn dialog_in(title: &str, start_dir: Option<&str>) -> rfd::FileDialog {
    let mut dlg = rfd::FileDialog::new().set_title(title);
    if let Some(dir) = start_dir.filter(|d| !d.trim().is_empty()) {
        let p = Path::new(dir.trim());
        let folder = if p.is_file() { p.parent() } else { Some(p) };
        if let Some(f) = folder.filter(|d| d.is_dir()) {
            dlg = dlg.set_directory(f);
        }
    }
    dlg
}

pub fn pick_folder(title: &str, start_dir: Option<&str>) -> Option<PathBuf> {
    dialog_in(title, start_dir).pick_folder()
}

pub fn pick_exe_file(title: &str, start_dir: Option<&str>) -> Option<PathBuf> {
    let mut dlg = dialog_in(title, start_dir);
    if cfg!(windows) {
        dlg = dlg.add_filter("Executables", &["exe", "bat", "cmd"]);
    }
    dlg.pick_file()
}

pub fn pick_model_file(title: &str, start_dir: Option<&str>) -> Option<PathBuf> {
    dialog_in(title, start_dir)
        .add_filter("Model Files", &["gguf", "GGUF", "basalt", "json"])
        .pick_file()
}

pub fn pick_script_file(title: &str, start_dir: Option<&str>) -> Option<PathBuf> {
    dialog_in(title, start_dir)
        .add_filter("Scripts", &["bat", "cmd", "ps1", "sh"])
        .pick_file()
}

pub fn pick_json_file(title: &str, start_dir: Option<&str>) -> Option<PathBuf> {
    dialog_in(title, start_dir)
        .add_filter("JSON", &["json"])
        .pick_file()
}

pub fn pick_toml_file(title: &str, start_dir: Option<&str>) -> Option<PathBuf> {
    dialog_in(title, start_dir)
        .add_filter("TOML", &["toml"])
        .pick_file()
}

pub fn save_toml_file(title: &str, default_name: &str, start_dir: Option<&str>) -> Option<PathBuf> {
    dialog_in(title, start_dir)
        .add_filter("TOML Profile", &["toml"])
        .set_file_name(default_name)
        .save_file()
}

/// Decodes raw PNG/ICO/WebP bytes into an `egui::IconData` RGBA buffer.
pub fn decode_icon_bytes(bytes: &[u8]) -> Option<IconData> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    Some(IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

/// Loads a window icon from an optional user path on disk, falling back to embedded Personal bytes.
pub fn load_window_icon(
    favicon_path: &str,
    config_dir: &Path,
    embedded_bytes: Option<&[u8]>,
) -> Option<IconData> {
    let trimmed = favicon_path.trim();
    if !trimmed.is_empty() {
        let path = if Path::new(trimmed).is_absolute() {
            PathBuf::from(trimmed)
        } else {
            config_dir.join(trimmed)
        };
        if let Ok(bytes) = fs::read(&path)
            && let Some(icon) = decode_icon_bytes(&bytes)
        {
            return Some(icon);
        }
    }
    embedded_bytes.and_then(decode_icon_bytes)
}