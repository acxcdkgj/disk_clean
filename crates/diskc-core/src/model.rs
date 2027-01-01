//! Data shared by the scanner, the cleaner and the UI.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// How careful the app is with a category. Review items start unticked and ask before deleting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Safety {
    Safe,
    Review,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanAction {
    /// Delete files. For folders this means deleting the contents and keeping the folder itself.
    Delete,
    /// Empty the Windows Recycle Bin.
    EmptyRecycleBin,
    /// Only Windows can remove it safely, so the app opens Windows Storage settings instead.
    OpenSettings,
}

#[derive(Clone, Debug)]
pub struct CleanupItem {
    pub name: String,
    pub paths: Vec<PathBuf>,
    /// Only files older than this are measured and deleted. None means no age limit.
    pub min_age: Option<Duration>,
    pub size: u64,
    pub file_count: u64,
    pub is_file: bool,
    pub detail: Option<String>,
    /// False when the guard refused this item, e.g. a junction sits in its path.
    pub allowed: bool,
}

impl CleanupItem {
    pub fn new(name: impl Into<String>, paths: Vec<PathBuf>) -> Self {
        Self {
            name: name.into(),
            paths,
            min_age: None,
            size: 0,
            file_count: 0,
            is_file: false,
            detail: None,
            allowed: true,
        }
    }

    pub fn path(&self) -> Option<&PathBuf> {
        self.paths.first()
    }
}

#[derive(Clone, Debug)]
pub struct CleanupCategory {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Segoe Fluent Icons / Segoe MDL2 Assets code point.
    pub glyph: char,
    pub safety: Safety,
    pub action: CleanAction,
    pub selected_by_default: bool,
    pub needs_admin: bool,
    /// Set by the scanner when something needs explaining (no admin rights, nothing found...).
    pub hint: Option<String>,
    pub items: Vec<CleanupItem>,
}

impl CleanupCategory {
    pub fn size(&self) -> u64 {
        self.items.iter().map(|i| i.size).sum()
    }

    pub fn file_count(&self) -> u64 {
        self.items.iter().map(|i| i.file_count).sum()
    }

    pub fn has_content(&self) -> bool {
        !self.items.is_empty() && (self.size() > 0 || self.file_count() > 0)
    }
}

#[derive(Clone, Debug)]
pub struct ScanResult {
    pub categories: Vec<CleanupCategory>,
    pub scanned_at: SystemTime,
    pub is_elevated: bool,
    pub is_demo: bool,
}

impl ScanResult {
    pub fn total_size(&self) -> u64 {
        self.categories.iter().map(|c| c.size()).sum()
    }

    pub fn default_selected_size(&self) -> u64 {
        self.categories.iter().filter(|c| c.selected_by_default).map(|c| c.size()).sum()
    }
}

/// One category the user asked to clean, with the items that may be touched.
#[derive(Clone, Debug)]
pub struct CleanJob {
    pub category: CleanupCategory,
    pub items: Vec<CleanupItem>,
}

/// freed: bytes deleted from disk. skipped: bytes selected but not removed (in use, no permission,
/// protected). recycled: bytes moved to the Recycle Bin, not counted in freed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanResult {
    pub freed: u64,
    pub skipped: u64,
    pub files: u64,
    pub recycled: u64,
}

#[derive(Clone, Debug)]
pub struct CleanProgress {
    pub fraction: f32,
    pub step: String,
}
