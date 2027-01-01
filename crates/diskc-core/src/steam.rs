//! Finds Steam library folders so their shader caches can be offered for cleanup.

use std::path::{Path, PathBuf};

/// Steam root from the registry, or None when Steam is not installed.
pub fn find_steam_root() -> Option<PathBuf> {
    #[cfg(windows)]
    let raw = crate::native::registry_string(
        windows_sys::Win32::System::Registry::HKEY_CURRENT_USER,
        "Software\\Valve\\Steam",
        "SteamPath",
    )?;
    #[cfg(not(windows))]
    let raw: String = return None;

    let path = PathBuf::from(raw.trim());
    path.is_dir().then(|| PathBuf::from(crate::paths::full_path(&path.to_string_lossy()).unwrap_or_else(|| path.to_string_lossy().into_owned())))
}

/// Reads library folders from steamapps\\libraryfolders.vdf (new and old format).
pub fn read_library_folders(vdf_path: &Path) -> Vec<PathBuf> {
    let mut result: Vec<PathBuf> = Vec::new();
    let Ok(text) = std::fs::read_to_string(vdf_path) else { return result };
    for raw in path_values(&text) {
        let path = PathBuf::from(raw.replace("\\\\", "\\"));
        let text = path.to_string_lossy().to_string();
        if crate::paths::is_fully_qualified(&text)
            && path.is_dir()
            && !result.iter().any(|r| r.to_string_lossy().eq_ignore_ascii_case(&text))
        {
            result.push(path);
        }
    }
    result
}

/// Pulls every `"path"  "value"` pair out of the VDF text.
fn path_values(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let lower = text.to_ascii_lowercase();
    let lower_bytes = lower.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 6 <= lower_bytes.len() {
        if &lower_bytes[i..i + 6] == b"\"path\"" {
            let mut j = i + 6;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                let start = j + 1;
                if let Some(end) = text[start..].find('"') {
                    out.push(text[start..start + end].to_string());
                    i = start + end + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// All "steamapps\\shadercache" folders that exist, across every library.
pub fn shader_cache_folders() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let Some(root) = find_steam_root() else { return dirs };

    let mut libraries = vec![root.clone()];
    for lib in read_library_folders(&root.join("steamapps").join("libraryfolders.vdf")) {
        if !libraries.iter().any(|l| l.to_string_lossy().eq_ignore_ascii_case(&lib.to_string_lossy())) {
            libraries.push(lib);
        }
    }

    for lib in libraries {
        let dir = lib.join("steamapps").join("shadercache");
        if dir.is_dir() && !dirs.iter().any(|d| d.to_string_lossy().eq_ignore_ascii_case(&dir.to_string_lossy())) {
            dirs.push(dir);
        }
    }
    dirs
}
