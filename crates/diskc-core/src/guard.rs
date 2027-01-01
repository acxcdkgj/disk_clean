//! The last line of defence before anything is deleted. The scanner only produces candidates from
//! known cache locations, and every path is checked here again before it is measured or removed:
//! personal folders can never be touched, Downloads only loses single files, and system folders
//! (Windows, Program Files, ProgramData) are closed except for a short allowlist of cache folders.

use std::path::Path;

use crate::paths::{full_path, is_fully_qualified, norm, norm_str, parent};
use crate::system_paths::SystemPaths;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardVerdict {
    Allow,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardDecision {
    pub verdict: GuardVerdict,
    pub reason: String,
}

impl GuardDecision {
    pub fn allowed(&self) -> bool {
        self.verdict == GuardVerdict::Allow
    }
}

fn allow(reason: impl Into<String>) -> GuardDecision {
    GuardDecision { verdict: GuardVerdict::Allow, reason: reason.into() }
}

fn block(reason: impl Into<String>) -> GuardDecision {
    GuardDecision { verdict: GuardVerdict::Block, reason: reason.into() }
}

#[derive(Clone, Debug)]
pub struct Guard {
    // Anchors can never be deleted themselves, and neither can any folder above them.
    // Their contents are handled by the rules below: personal folders and the Downloads folder
    // are closed to subfolders, while AppData stays open so cache folders can be cleaned.
    anchors: Vec<String>,
    personal: Vec<String>,     // nothing inside these is ever deleted
    system_roots: Vec<String>,  // inside these: only allowlisted cache folders
    system_allowed: Vec<String>,
    downloads: Vec<String>,
}

impl Guard {
    pub fn create(p: &SystemPaths) -> Self {
        let mut personal: Vec<String> = Vec::new();
        for folder in &p.personal_folders {
            let n = norm(folder);
            if !n.is_empty() && !personal.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
                personal.push(n);
            }
        }
        let downloads = vec![norm(&p.downloads)];
        let system_roots = vec![norm(&p.windows), norm(&p.program_files), norm(&p.program_files_x86), norm(&p.program_data)];
        let system_allowed = vec![
            norm(&p.windows.join("Temp")),
            norm(&p.windows.join("SystemTemp")),
            norm(&p.windows.join("SoftwareDistribution").join("Download")),
            norm(&p.windows.join("Minidump")),
            norm(&p.windows.join("LiveKernelReports")),
            norm(&p.program_data.join("Microsoft").join("Windows").join("DeliveryOptimization").join("Cache")),
            norm(&p.program_data.join("Microsoft").join("Windows").join("WER")),
        ];
        let mut anchors = vec![norm(&p.user_profile), norm(&p.local_app_data), norm(&p.roaming_app_data)];
        anchors.extend(personal.iter().cloned());
        anchors.extend(downloads.iter().cloned());
        anchors.extend(system_roots.iter().cloned());
        anchors.retain(|a| !a.is_empty());
        Self { anchors, personal, system_roots, system_allowed, downloads }
    }

    pub fn can_delete(&self, path: &Path) -> bool {
        self.check(&path.to_string_lossy()).allowed()
    }

    /// Registers one extra folder inside a system root as a cache folder the guard may allow
    /// (used for Steam library shadercache folders, which usually live under Program Files).
    pub fn allow_cache_folder(&mut self, folder: &Path) {
        let n = norm(folder);
        if !n.is_empty() && !self.system_allowed.iter().any(|a| a.eq_ignore_ascii_case(&n)) {
            self.system_allowed.push(n);
        }
    }

    pub fn check(&self, target: &str) -> GuardDecision {
        if target.trim().is_empty() {
            return block("路径为空");
        }
        if !is_fully_qualified(target) {
            return block("不是绝对路径");
        }
        let Some(full) = full_path(target) else {
            return block("路径无效");
        };
        if full.starts_with("\\\\") {
            return block("不处理网络路径");
        }
        let Some((_, rest)) = crate::paths::split_root(&full) else {
            return block("驱动器根目录受保护");
        };
        if rest.is_empty() {
            return block("驱动器根目录受保护");
        }
        // A top-level folder such as C:\\Users or D:\\Games is never a cleanup target.
        if !rest.contains('\\') {
            return block("顶层目录受保护");
        }

        let full_n = norm_str(&full);

        // The target itself is a protected folder, or a folder that contains one.
        for anchor in &self.anchors {
            if is_same_or_inside(&anchor.to_lowercase(), &full_n.to_lowercase()) {
                return block(format!("受保护的文件夹：{anchor}"));
            }
        }

        for dir in &self.personal {
            if is_same_or_inside(&full_n.to_lowercase(), &dir.to_lowercase()) {
                return block(format!("个人文件夹受保护：{dir}"));
            }
        }

        for dir in &self.downloads {
            if is_same_or_inside(&full_n.to_lowercase(), &dir.to_lowercase()) {
                // The Downloads folder itself and its subfolders are off limits. A single file that sits
                // directly in Downloads may go, but only when the user explicitly picked it (the scanner
                // never selects "your call" items by default).
                let parent_n = parent(&full_n).unwrap_or_default();
                let is_direct_file = parent_n.eq_ignore_ascii_case(dir) && Path::new(&full_n).is_file();
                if is_direct_file {
                    return allow("下载文件夹中的单个文件");
                }
                return block("下载文件夹及其中的文件夹受保护");
            }
        }

        for sys in &self.system_roots {
            if is_same_or_inside(&full_n.to_lowercase(), &sys.to_lowercase()) {
                return if self.system_allowed.iter().any(|a| is_same_or_inside(&full_n.to_lowercase(), &a.to_lowercase())) {
                    allow("系统缓存目录")
                } else {
                    block(format!("系统目录受保护：{sys}"))
                };
            }
        }

        allow("用户缓存目录")
    }

    /// True when `path` is `parent` or lives somewhere below it.
    pub fn is_same_or_inside(path: &str, parent: &str) -> bool {
        is_same_or_inside(&norm_str(path).to_lowercase(), &norm_str(parent).to_lowercase())
    }
}

/// Expects both arguments already normalised and lower-cased.
fn is_same_or_inside(path: &str, parent: &str) -> bool {
    if path.is_empty() || parent.is_empty() {
        return false;
    }
    if path == parent {
        return true;
    }
    path.len() > parent.len()
        && path.starts_with(parent)
        && (path.as_bytes()[parent.len()] == b'\\' || parent.ends_with('\\'))
}
