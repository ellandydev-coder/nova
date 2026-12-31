//! Saved VST plug-in folders.
use std::path::PathBuf;

pub fn load() -> Vec<PathBuf> {
    let Some(file) = file() else { return Vec::new() };
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

pub fn save(folders: &[PathBuf]) {
    let Some(file) = file() else { return };
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut text = String::new();
    for f in folders {
        text.push_str(&f.to_string_lossy());
        text.push('\n');
    }
    let _ = std::fs::write(file, text);
}

fn file() -> Option<PathBuf> {
    Some(crate::recent_files::config_dir()?.join("vst_folders.txt"))
}