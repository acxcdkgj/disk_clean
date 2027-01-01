//! Every well-known folder the scanner and the guard need, in one place.
//! Tests build their own instance pointing at a sandbox folder instead of the real profile.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct SystemPaths {
    pub user_profile: PathBuf,
    pub local_app_data: PathBuf,
    pub roaming_app_data: PathBuf,
    pub program_data: PathBuf,
    pub windows: PathBuf,
    pub program_files: PathBuf,
    pub program_files_x86: PathBuf,
    pub temp: PathBuf,
    pub downloads: PathBuf,
    pub personal_folders: Vec<PathBuf>,
}

impl SystemPaths {
    /// Resolves a location base name ("Local", "Roaming", "ProgramData", "Windows", "UserProfile", "Temp").
    pub fn base(&self, name: &str) -> Option<&Path> {
        match name {
            "Local" => Some(&self.local_app_data),
            "Roaming" => Some(&self.roaming_app_data),
            "ProgramData" => Some(&self.program_data),
            "Windows" => Some(&self.windows),
            "UserProfile" => Some(&self.user_profile),
            "Temp" => Some(&self.temp),
            _ => None,
        }
    }

    /// The folders of the machine DiskClean is running on.
    pub fn current() -> Self {
        let profile = env_path("USERPROFILE").unwrap_or_else(|| PathBuf::from("C:\\Users\\Default"));
        let local = env_path("LOCALAPPDATA").unwrap_or_else(|| profile.join("AppData").join("Local"));
        let roaming = env_path("APPDATA").unwrap_or_else(|| profile.join("AppData").join("Roaming"));
        let program_data = env_path("ProgramData").unwrap_or_else(|| PathBuf::from("C:\\ProgramData"));
        let windows = env_path("WINDIR").or_else(|| env_path("SystemRoot")).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        let program_files = env_path("ProgramFiles").unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
        let program_files_x86 = env_path("ProgramFiles(x86)").unwrap_or_else(|| PathBuf::from("C:\\Program Files (x86)"));
        let temp = env_path("TEMP").or_else(|| env_path("TMP")).unwrap_or_else(|| local.join("Temp"));

        let shell = |value: &str, fallback: &str| shell_folder(value).unwrap_or_else(|| profile.join(fallback));
        let mut personal = vec![
            shell("Personal", "Documents"),
            shell("Desktop", "Desktop"),
            shell("My Pictures", "Pictures"),
            shell("My Video", "Videos"),
            shell("My Music", "Music"),
            shell("Favorites", "Favorites"),
            profile.join("OneDrive"),
        ];
        for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Ok(v) = std::env::var(var) {
                if !v.trim().is_empty() {
                    personal.push(PathBuf::from(v));
                }
            }
        }
        personal.retain(|p| !p.as_os_str().is_empty());

        Self {
            downloads: find_downloads(&profile),
            user_profile: profile,
            local_app_data: local,
            roaming_app_data: roaming,
            program_data,
            windows,
            program_files,
            program_files_x86,
            temp: trim_trailing_sep(temp),
            personal_folders: personal,
        }
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    let v = std::env::var(name).ok()?;
    let v = v.trim();
    (!v.is_empty()).then(|| PathBuf::from(v))
}

fn trim_trailing_sep(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    let trimmed = s.trim_end_matches(['\\', '/']);
    if trimmed.len() == 2 && trimmed.ends_with(':') {
        p // keep "C:\\"
    } else {
        PathBuf::from(trimmed)
    }
}

/// The Downloads folder can be moved (e.g. to D:\\Downloads), so read it from the shell folders first.
fn find_downloads(profile: &Path) -> PathBuf {
    shell_folder("{374DE290-123F-4565-9164-39C4925E467B}").unwrap_or_else(|| profile.join("Downloads"))
}

/// Reads a value from HKCU\\...\\User Shell Folders and expands %VARIABLES% in it.
#[cfg(windows)]
fn shell_folder(value: &str) -> Option<PathBuf> {
    let raw = crate::native::registry_string(
        windows_sys::Win32::System::Registry::HKEY_CURRENT_USER,
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders",
        value,
    )?;
    let expanded = expand_env(&raw);
    (!expanded.trim().is_empty()).then(|| PathBuf::from(expanded))
}

#[cfg(not(windows))]
fn shell_folder(_value: &str) -> Option<PathBuf> {
    None
}

/// Expands %NAME% references using the current environment; unknown names stay as written.
pub fn expand_env(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(v) => out.push_str(&v),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_env_replaces_known_variables() {
        unsafe { std::env::set_var("DISKC_TEST_VAR", "abc"); }
        assert_eq!(expand_env("%DISKC_TEST_VAR%\\x"), "abc\\x");
        assert_eq!(expand_env("%NOT_SET_ANYWHERE%\\x"), "%NOT_SET_ANYWHERE%\\x");
    }
}
