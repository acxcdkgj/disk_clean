//! Small user preferences stored in %LOCALAPPDATA%\\DiskClean\\settings.json.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Preferences {
    /// Send "your call" files to the Recycle Bin instead of deleting them for good.
    pub recycle_review: bool,
    /// Unix seconds of the last real scan.
    pub last_scan_utc: Option<u64>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { recycle_review: true, last_scan_utc: None }
    }
}

impl Preferences {
    pub fn default_path() -> PathBuf {
        let local = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        local.join("DiskClean").join("settings.json")
    }

    /// Loads the preferences; a missing, unreadable or corrupt file yields the defaults.
    pub fn load(path: Option<&Path>) -> Self {
        let file = path.map(Path::to_path_buf).unwrap_or_else(Self::default_path);
        std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Saves the preferences. Failures are ignored: settings are a convenience, never block cleanup.
    pub fn save(&self, path: Option<&Path>) {
        let file = path.map(Path::to_path_buf).unwrap_or_else(Self::default_path);
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(file, text);
        }
    }
}
