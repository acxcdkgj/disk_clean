//! A fake user profile in a temp folder. Tests never point at the real profile, so nothing a user
//! cares about is ever inside the paths the scanner or cleaner touches.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use diskc_core::guard::Guard;
use diskc_core::system_paths::SystemPaths;

pub struct Sandbox {
    pub root: PathBuf,
    pub profile: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub temp: PathBuf,
    pub downloads: PathBuf,
    pub documents: PathBuf,
    pub desktop: PathBuf,
    pub program_data: PathBuf,
    pub windows: PathBuf,
    pub program_files: PathBuf,
    pub program_files_x86: PathBuf,
    pub paths: SystemPaths,
    pub guard: Guard,
}

impl Sandbox {
    pub fn new() -> Self {
        let root = std::env::temp_dir().join(format!("DiskCleanRsTests-{}", std::process::id())).join(unique());
        let profile = root.join("Alice");
        let local = profile.join("AppData").join("Local");
        let roaming = profile.join("AppData").join("Roaming");
        let temp = local.join("Temp");
        let downloads = profile.join("Downloads");
        let documents = profile.join("Documents");
        let desktop = profile.join("Desktop");
        let program_data = root.join("ProgramData");
        let windows = root.join("Windows");
        let program_files = root.join("Program Files");
        let program_files_x86 = root.join("Program Files (x86)");
        for d in [&local, &roaming, &temp, &downloads, &documents, &desktop, &program_data, &windows, &program_files, &program_files_x86] {
            std::fs::create_dir_all(d).unwrap();
        }
        let paths = SystemPaths {
            user_profile: profile.clone(),
            local_app_data: local.clone(),
            roaming_app_data: roaming.clone(),
            program_data: program_data.clone(),
            windows: windows.clone(),
            program_files: program_files.clone(),
            program_files_x86: program_files_x86.clone(),
            temp: temp.clone(),
            downloads: downloads.clone(),
            personal_folders: vec![documents.clone(), desktop.clone()],
        };
        let guard = Guard::create(&paths);
        Self {
            root,
            profile,
            local,
            roaming,
            temp,
            downloads,
            documents,
            desktop,
            program_data,
            windows,
            program_files,
            program_files_x86,
            paths,
            guard,
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn unique() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos();
    format!("{t:x}-{n}")
}

/// Writes a file (creating parent folders) and returns its path.
pub fn write(path: &Path, content: &[u8]) -> PathBuf {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
    path.to_path_buf()
}

/// Moves a file's last-write time into the past, so age-limited scans pick it up.
pub fn age_file(path: &Path, age: Duration) {
    let when = SystemTime::now() - age;
    let handle = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    handle
        .set_times(std::fs::FileTimes::new().set_modified(when).set_accessed(when))
        .unwrap();
}

pub fn days(n: u64) -> Duration {
    Duration::from_secs(n * 24 * 60 * 60)
}

pub fn hours(n: u64) -> Duration {
    Duration::from_secs(n * 60 * 60)
}

/// Creates an NTFS directory junction `link` -> `target` (no admin rights needed).
#[cfg(windows)]
pub fn junction(link: &Path, target: &Path) -> bool {
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    status.map(|s| s.success()).unwrap_or(false)
}

/// Removes a junction itself without touching the target.
pub fn remove_link(link: &Path) {
    let _ = std::fs::remove_dir(link);
}

pub fn never_cancel() -> bool {
    false
}
