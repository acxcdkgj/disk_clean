//! Read-only "what is taking up space here" view. Sizes are measured with the same rules as cleanup:
//! junctions and symlinks are never followed, so a link cannot double count or escape the folder.

use std::path::{Path, PathBuf};

use crate::paths::{self, full_path};
use crate::safe_fs::{self, Cancel, Cancelled};

#[derive(Clone, Debug)]
pub struct SpaceNode {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub file_count: u64,
    pub note: Option<String>,
}

/// One folder level for the space map: its subfolders and biggest files, each with its size.
#[derive(Clone, Debug)]
pub struct SpaceListing {
    pub path: PathBuf,
    pub total_size: u64,
    pub direct_files_size: u64,
    pub free_bytes: Option<u64>,
    pub capacity_bytes: Option<u64>,
    pub folders: Vec<SpaceNode>,
    pub files: Vec<SpaceNode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpaceError {
    NotFound(String),
    Cancelled,
}

impl std::fmt::Display for SpaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SpaceError::NotFound(p) => write!(f, "找不到文件夹：{p}"),
            SpaceError::Cancelled => write!(f, "已取消"),
        }
    }
}

impl From<Cancelled> for SpaceError {
    fn from(_: Cancelled) -> Self {
        SpaceError::Cancelled
    }
}

pub fn scan(path: &Path, max_files: usize, cancel: Cancel) -> Result<SpaceListing, SpaceError> {
    let text = path.to_string_lossy();
    let full = full_path(&text).ok_or_else(|| SpaceError::NotFound(text.to_string()))?;
    let full_path_buf = PathBuf::from(&full);
    if !full_path_buf.is_dir() {
        return Err(SpaceError::NotFound(full));
    }

    let mut folders: Vec<SpaceNode> = Vec::new();
    let mut files: Vec<SpaceNode> = Vec::new();
    let mut direct_files = 0u64;

    // Junctions and directory symlinks show up as links in symlink_metadata, so check the target's
    // type as well; they stay in the listing (marked as skipped) but are never measured.
    let dirs: Vec<PathBuf> = std::fs::read_dir(&full_path_buf)
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    std::fs::symlink_metadata(p)
                        .map(|m| m.is_dir() || (m.file_type().is_symlink() && std::fs::metadata(p).map(|t| t.is_dir()).unwrap_or(false)))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();

    for dir in dirs {
        if cancel() {
            return Err(SpaceError::Cancelled);
        }
        let mut note = None;
        let (bytes, count) = if safe_fs::trusted_path(&dir).is_none() {
            note = Some("链接，已跳过".to_string());
            (0, 0)
        } else {
            safe_fs::measure(&dir, None, cancel)?
        };
        if note.is_none() && count == 0 {
            note = Some("空或无法访问".to_string());
        }
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        folders.push(SpaceNode { path: dir, name, size: bytes, is_dir: true, file_count: count, note });
    }

    if let Ok(entries) = std::fs::read_dir(&full_path_buf) {
        for entry in entries.flatten() {
            if cancel() {
                return Err(SpaceError::Cancelled);
            }
            let path = entry.path();
            let Ok(md) = std::fs::symlink_metadata(&path) else { continue };
            if md.is_file() && !safe_fs::is_reparse(&md) {
                direct_files += md.len();
                files.push(SpaceNode {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    path,
                    size: md.len(),
                    is_dir: false,
                    file_count: 1,
                    note: None,
                });
            }
        }
    }

    folders.sort_by(|a, b| b.size.cmp(&a.size));
    files.sort_by(|a, b| b.size.cmp(&a.size));
    files.truncate(max_files);

    let (free, capacity) = drive_space(&full);
    let total = folders.iter().map(|f| f.size).sum::<u64>() + direct_files;
    Ok(SpaceListing {
        path: full_path_buf,
        total_size: total,
        direct_files_size: direct_files,
        free_bytes: free,
        capacity_bytes: capacity,
        folders,
        files,
    })
}

/// Free and total bytes of the drive that holds `path`, when it is a ready drive.
fn drive_space(path: &str) -> (Option<u64>, Option<u64>) {
    let root = match paths::split_root(&paths::norm_str(path)) {
        Some((root, _)) => {
            if root.len() == 2 {
                format!("{root}\\")
            } else {
                root.to_string()
            }
        }
        None => return (None, None),
    };
    match drive_info(&root) {
        Some((_, free, total)) => (Some(free), Some(total)),
        None => (None, None),
    }
}

/// (root, free bytes, total bytes) for a drive root such as "C:\\", or None when it is not ready.
pub fn drive_info(root: &str) -> Option<(String, u64, u64)> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let wide: Vec<u16> = std::ffi::OsStr::new(root).encode_wide().chain(std::iter::once(0)).collect();
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut total_free) };
        if ok == 0 || total == 0 {
            return None;
        }
        Some((root.to_string(), free, total))
    }
    #[cfg(not(windows))]
    {
        let _ = root;
        None
    }
}

/// Ready fixed drives, for the drive picker: (root like "C:\\", label like "C:").
pub fn drives() -> Vec<String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
        let mut out = Vec::new();
        let mask = unsafe { GetLogicalDrives() };
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let letter = (b'A' + i as u8) as char;
            let root = format!("{letter}:\\");
            let wide: Vec<u16> = std::ffi::OsStr::new(&root).encode_wide().chain(std::iter::once(0)).collect();
            let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
            const DRIVE_FIXED: u32 = 3;
            if kind == DRIVE_FIXED && drive_info(&root).is_some() {
                out.push(root);
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}
