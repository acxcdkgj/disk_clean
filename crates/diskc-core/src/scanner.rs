//! Read-only scan. It never deletes, moves or locks anything: it measures what is inside known
//! cache locations, drops anything the guard refuses, and puts the results into fixed categories.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::catalog;
use crate::format;
use crate::guard::Guard;
use crate::localtime::LocalTime;
use crate::locations::{CacheTarget, targets as default_targets};
use crate::model::{CleanAction, CleanupCategory, CleanupItem, ScanResult, Safety};
use crate::native::{self, RecycleBinInfo};
use crate::safe_fs::{self, Cancel, Cancelled};
use crate::steam;
use crate::system_paths::SystemPaths;

#[derive(Clone, Debug)]
pub struct ScannerOptions {
    pub is_elevated: bool,
    /// Old installer files in Downloads must be at least this old to be offered.
    pub installer_min_age: Duration,
    /// Big files in Downloads must be untouched for at least this long to be offered.
    pub big_download_min_age: Duration,
    pub big_download_min_bytes: u64,
    /// When set, only these category ids are scanned.
    pub only_categories: Option<Vec<String>>,
}

impl Default for ScannerOptions {
    fn default() -> Self {
        Self {
            is_elevated: native::is_elevated(),
            installer_min_age: Duration::from_secs(14 * 24 * 60 * 60),
            big_download_min_age: Duration::from_secs(60 * 24 * 60 * 60),
            big_download_min_bytes: 100 * 1024 * 1024,
            only_categories: None,
        }
    }
}

const INSTALLER_EXTENSIONS: [&str; 8] = [".exe", ".msi", ".msix", ".msixbundle", ".appx", ".appxbundle", ".iso", ".img"];

pub struct Scanner {
    paths: SystemPaths,
    guard: Guard,
    options: ScannerOptions,
    targets: Vec<CacheTarget>,
    steam_shader_folders: Box<dyn Fn() -> Vec<PathBuf> + Send + Sync>,
    recycle_probe: Box<dyn Fn() -> RecycleBinInfo + Send + Sync>,
    windows_old_dir: Option<PathBuf>,
}

impl Scanner {
    pub fn new(paths: SystemPaths, mut guard: Guard, options: ScannerOptions) -> Self {
        let steam_shader_folders: Box<dyn Fn() -> Vec<PathBuf> + Send + Sync> = Box::new(steam::shader_cache_folders);
        // Steam libraries can live under Program Files, which the guard closes by default.
        // Their shadercache folder is registered as an allowed cache folder before scanning.
        for dir in steam_shader_folders() {
            guard.allow_cache_folder(&dir);
        }
        Self {
            paths,
            guard,
            options,
            targets: default_targets(),
            steam_shader_folders,
            recycle_probe: Box::new(native::query_recycle_bin),
            windows_old_dir: None,
        }
    }

    pub fn with_targets(mut self, targets: Vec<CacheTarget>) -> Self {
        self.targets = targets;
        self
    }

    pub fn with_steam_shader_folders(mut self, probe: impl Fn() -> Vec<PathBuf> + Send + Sync + 'static) -> Self {
        let dirs = probe();
        for dir in &dirs {
            self.guard.allow_cache_folder(dir);
        }
        self.steam_shader_folders = Box::new(probe);
        self
    }

    pub fn with_recycle_probe(mut self, probe: impl Fn() -> RecycleBinInfo + Send + Sync + 'static) -> Self {
        self.recycle_probe = Box::new(probe);
        self
    }

    pub fn with_windows_old_dir(mut self, dir: PathBuf) -> Self {
        self.windows_old_dir = Some(dir);
        self
    }

    /// The guard with every Steam shader folder registered, ready to hand to a [`Cleaner`](crate::cleaner::Cleaner).
    pub fn guard(&self) -> &Guard {
        &self.guard
    }

    pub fn options(&self) -> &ScannerOptions {
        &self.options
    }

    /// Performs the read-only scan. `progress` receives a short line before each category is checked.
    pub fn scan(&self, progress: &dyn Fn(&str), cancel: Cancel) -> Result<ScanResult, Cancelled> {
        let wanted: Option<Vec<String>> = self.options.only_categories.as_ref().map(|v| v.iter().map(|s| s.to_lowercase()).collect());

        let mut categories = Vec::new();
        for id in catalog::IDS {
            if cancel() {
                return Err(Cancelled);
            }
            if let Some(w) = &wanted {
                if !w.iter().any(|x| x.eq_ignore_ascii_case(id)) {
                    continue;
                }
            }
            let mut category = catalog::create(id);
            progress(&format!("正在检查：{}", category.title));
            match id {
                "recycle" => self.scan_recycle_bin(&mut category),
                "shaders" => {
                    self.scan_cache_targets(&mut category, cancel)?;
                    self.scan_steam_shaders(&mut category, cancel)?;
                }
                "installers" => self.scan_downloads(&mut category, true, cancel)?,
                "downloads" => self.scan_downloads(&mut category, false, cancel)?,
                "windowsold" => self.scan_windows_old(&mut category, cancel)?,
                _ => self.scan_cache_targets(&mut category, cancel)?,
            }
            finish(&mut category, self.options.is_elevated);
            categories.push(category);
        }
        Ok(ScanResult { categories, scanned_at: SystemTime::now(), is_elevated: self.options.is_elevated, is_demo: false })
    }

    fn scan_cache_targets(&self, category: &mut CleanupCategory, cancel: Cancel) -> Result<(), Cancelled> {
        for target in &self.targets {
            if !target.category_id.eq_ignore_ascii_case(category.id) {
                continue;
            }
            if cancel() {
                return Err(Cancelled);
            }
            let Some(base_dir) = self.paths.base(target.base) else { continue };
            let paths: Vec<PathBuf> = expand(base_dir, &target.pattern)
                .into_iter()
                .filter(|p| self.guard.can_delete(p) && safe_fs::trusted_path(p).is_some())
                .collect();
            if paths.is_empty() {
                continue;
            }

            let mut size = 0u64;
            let mut files = 0u64;
            for path in &paths {
                let (bytes, count) = safe_fs::measure(path, target.min_age, cancel)?;
                size += bytes;
                files += count;
            }
            if files == 0 || size == 0 {
                continue; // nothing worth listing (e.g. a single empty file)
            }

            let mut item = CleanupItem::new(target.name, paths);
            item.size = size;
            item.file_count = files;
            item.min_age = target.min_age;
            item.detail = Some(target.app.to_string());
            category.items.push(item);
        }
        Ok(())
    }

    fn scan_steam_shaders(&self, category: &mut CleanupCategory, cancel: Cancel) -> Result<(), Cancelled> {
        let allowed: Vec<PathBuf> = (self.steam_shader_folders)()
            .into_iter()
            .filter(|d| self.guard.can_delete(d) && safe_fs::trusted_path(d).is_some())
            .collect();
        if allowed.is_empty() {
            return Ok(());
        }
        let mut size = 0u64;
        let mut files = 0u64;
        for dir in &allowed {
            let (bytes, count) = safe_fs::measure(dir, None, cancel)?;
            size += bytes;
            files += count;
        }
        if files == 0 {
            return Ok(());
        }
        let mut item = CleanupItem::new("Steam 着色器缓存", allowed);
        item.size = size;
        item.file_count = files;
        item.detail = Some("Steam".to_string());
        category.items.push(item);
        Ok(())
    }

    fn scan_downloads(&self, category: &mut CleanupCategory, installers: bool, cancel: Cancel) -> Result<(), Cancelled> {
        let dir = &self.paths.downloads;
        if !dir.is_dir() {
            return Ok(());
        }
        let now = SystemTime::now();
        let min_age = if installers { self.options.installer_min_age } else { self.options.big_download_min_age };
        let options = &self.options;

        let Ok(entries) = std::fs::read_dir(dir) else { return Ok(()) };
        for entry in entries.flatten() {
            if cancel() {
                return Err(Cancelled);
            }
            let path = entry.path();
            // Top-level regular files only; folders and links are not followed.
            let Ok(md) = std::fs::symlink_metadata(&path) else { continue };
            if !md.is_file() || safe_fs::is_reparse(&md) || !self.guard.can_delete(&path) {
                continue;
            }
            let modified = md.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let old_enough = now.checked_sub(min_age).is_some_and(|cut| modified <= cut);

            let kind = if installers {
                let ext = path.extension().and_then(|e| e.to_str()).map(|e| format!(".{}", e.to_lowercase())).unwrap_or_default();
                if !INSTALLER_EXTENSIONS.contains(&ext.as_str()) || !old_enough {
                    continue;
                }
                "安装包"
            } else {
                if md.len() < options.big_download_min_bytes || !old_enough {
                    continue;
                }
                "大文件"
            };

            let name = entry.file_name().to_string_lossy().into_owned();
            let mut item = CleanupItem::new(name.clone(), vec![path]);
            item.size = md.len();
            item.file_count = 1;
            item.is_file = true;
            item.min_age = Some(min_age);
            item.detail = Some(format!("{kind} · 修改于 {}", format::when(LocalTime::from_system_time(modified))));
            category.items.push(item);
        }
        category.items.sort_by(|a, b| b.size.cmp(&a.size));
        Ok(())
    }

    fn scan_windows_old(&self, category: &mut CleanupCategory, cancel: Cancel) -> Result<(), Cancelled> {
        // Windows.old sits next to the Windows folder, on the same drive.
        let dir = match &self.windows_old_dir {
            Some(d) => d.clone(),
            None => {
                let Some(root) = self.paths.windows.parent() else { return Ok(()) };
                root.join("Windows.old")
            }
        };
        if !dir.is_dir() {
            return Ok(());
        }
        let (bytes, files) = safe_fs::measure(&dir, None, cancel)?;
        if bytes == 0 {
            return Ok(());
        }
        let mut item = CleanupItem::new("Windows.old", vec![dir]);
        item.size = bytes;
        item.file_count = files;
        item.detail = Some("交给 Windows 存储设置清理".to_string());
        category.items.push(item);
        Ok(())
    }

    fn scan_recycle_bin(&self, category: &mut CleanupCategory) {
        let info = (self.recycle_probe)();
        if info.bytes == 0 && info.items == 0 {
            return;
        }
        let mut item = CleanupItem::new("回收站", Vec::new());
        item.size = info.bytes;
        item.file_count = info.items;
        item.detail = Some(format!("{} 个项目", format::count(info.items)));
        category.items.push(item);
    }
}

fn finish(category: &mut CleanupCategory, is_elevated: bool) {
    if !category.has_content() {
        category.hint = Some("没有找到可以清理的内容。".to_string());
    } else if category.needs_admin && !is_elevated {
        category.hint = Some(
            "当前没有管理员权限：再点“清理”时，无法访问的系统文件会被自动跳过。右键以管理员身份运行可以清理得更彻底。".to_string(),
        );
    }
}

/// Expands a path pattern where "*" matches every subfolder at that position.
pub fn expand(dir: &Path, pattern: &str) -> Vec<PathBuf> {
    let mut result: Vec<PathBuf> = Vec::new();
    if pattern.is_empty() {
        if dir.is_dir() {
            result.push(dir.to_path_buf());
        }
        return result;
    }

    let mut current: Vec<PathBuf> = vec![dir.to_path_buf()];
    for part in pattern.split('\\').filter(|s| !s.is_empty()) {
        let mut next = Vec::new();
        for candidate in &current {
            if part == "*" {
                if let Ok(entries) = std::fs::read_dir(candidate) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if std::fs::symlink_metadata(&path).map(|m| m.is_dir()).unwrap_or(false) {
                            next.push(path);
                        }
                    }
                }
            } else {
                let child = candidate.join(part);
                if child.is_dir() {
                    next.push(child);
                }
            }
        }
        current = next;
        if current.is_empty() {
            break;
        }
    }

    for p in current {
        if !result.iter().any(|r| r.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
            result.push(p);
        }
    }
    result
}

/// True when a category's safety badge should read "由你决定".
pub fn is_review(category: &CleanupCategory) -> bool {
    category.safety == Safety::Review && category.action != CleanAction::OpenSettings
}
