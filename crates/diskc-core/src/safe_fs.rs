//! Measuring and deleting with guard rails: nothing is ever reached through a junction or symlink,
//! files that are in use are skipped (never forced), and folders are emptied rather than removed
//! unless the caller explicitly asks to remove the folder itself once it is empty.

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::paths::full_path;
use crate::paths::split_root;

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// The operation was cancelled by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

/// Polled between files so long operations can stop early. Pass `&|| false` to never cancel.
pub type Cancel<'a> = &'a dyn Fn() -> bool;

fn poll(cancel: Cancel) -> Result<(), Cancelled> {
    if cancel() { Err(Cancelled) } else { Ok(()) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeleteOutcome {
    pub freed: u64,
    pub deleted: u64,
    pub failed: u64,
}

/// True for junctions, symlinks, mount points and any other reparse point.
pub fn is_reparse(md: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        md.file_type().is_symlink()
    }
}

/// Returns the full path when neither it nor any folder between it and the drive root is a
/// junction or symlink. Returns None when a link is in the way, so callers can refuse to continue.
pub fn trusted_path(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    let full = full_path(text)?;
    let (root, rest) = split_root(&full)?;
    let mut current = PathBuf::from(root);
    for part in rest.split('\\').filter(|p| !p.is_empty()) {
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(md) => {
                if is_reparse(&md) {
                    return None;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(_) => return None, // cannot verify (e.g. access denied): treat as untrusted
        }
    }
    Some(PathBuf::from(full))
}

pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn cutoff(min_age: Option<Duration>) -> Option<SystemTime> {
    min_age.map(|age| SystemTime::now().checked_sub(age).unwrap_or(SystemTime::UNIX_EPOCH))
}

fn old_enough(modified: SystemTime, cutoff: Option<SystemTime>) -> bool {
    match cutoff {
        Some(c) => modified <= c,
        None => true,
    }
}

/// ".net" folders hold files that single-file .NET apps unpack while they run. Deleting them under a
/// running app breaks it, so cleanup never goes inside.
fn is_runtime_cache(name: &std::ffi::OsStr) -> bool {
    name.to_str().is_some_and(|n| n.eq_ignore_ascii_case(".net"))
}

struct FoundFile {
    path: PathBuf,
    len: u64,
    modified: SystemTime,
}

/// Walks `root` without following links and collects regular files (plus the folders it visited).
fn collect(root: &Path, cancel: Cancel) -> Result<(Vec<FoundFile>, Vec<PathBuf>), Cancelled> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            poll(cancel)?;
            let path = entry.path();
            let Ok(md) = fs::symlink_metadata(&path) else { continue };
            if is_reparse(&md) {
                continue; // links are neither counted nor entered
            }
            if md.is_dir() {
                if is_runtime_cache(&entry.file_name()) {
                    continue;
                }
                dirs.push(path.clone());
                stack.push(path);
            } else if md.is_file() {
                if let Ok(modified) = md.modified() {
                    files.push(FoundFile { path, len: md.len(), modified });
                }
            }
        }
    }
    Ok((files, dirs))
}

/// Counts the files in `path` (or the file itself) that are at least `min_age` old.
/// Returns (bytes, files); an unreadable or untrusted path measures as (0, 0).
pub fn measure(path: &Path, min_age: Option<Duration>, cancel: Cancel) -> Result<(u64, u64), Cancelled> {
    let Some(root) = trusted_path(path) else { return Ok((0, 0)) };
    let cut = cutoff(min_age);
    let Ok(md) = fs::symlink_metadata(&root) else { return Ok((0, 0)) };
    if md.is_file() {
        let modified = md.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        return Ok(if old_enough(modified, cut) { (md.len(), 1) } else { (0, 0) });
    }
    if !md.is_dir() {
        return Ok((0, 0));
    }
    let (files, _) = collect(&root, cancel)?;
    let mut bytes = 0u64;
    let mut count = 0u64;
    for f in files {
        poll(cancel)?;
        if old_enough(f.modified, cut) {
            bytes += f.len;
            count += 1;
        }
    }
    Ok((bytes, count))
}

/// Deletes a file, or the contents of a folder. Files newer than `min_age` are left alone. The
/// folder itself stays unless `remove_root_if_empty` is true and it ends up empty.
pub fn delete(path: &Path, min_age: Option<Duration>, remove_root_if_empty: bool, cancel: Cancel) -> Result<DeleteOutcome, Cancelled> {
    let Some(root) = trusted_path(path) else { return Ok(DeleteOutcome { freed: 0, deleted: 0, failed: 1 }) };
    let cut = cutoff(min_age);
    let Ok(md) = fs::symlink_metadata(&root) else { return Ok(DeleteOutcome::default()) };

    if md.is_file() {
        let modified = md.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        if !old_enough(modified, cut) {
            return Ok(DeleteOutcome::default());
        }
        return Ok(if delete_file(&root) { DeleteOutcome { freed: md.len(), deleted: 1, failed: 0 } } else { DeleteOutcome { freed: 0, deleted: 0, failed: 1 } });
    }
    if !md.is_dir() {
        return Ok(DeleteOutcome::default());
    }

    let (files, mut dirs) = collect(&root, cancel)?;
    let mut freed = 0u64;
    let mut deleted = 0u64;
    let mut failed = 0u64;
    for f in files {
        poll(cancel)?;
        if !old_enough(f.modified, cut) {
            continue;
        }
        if delete_file(&f.path) {
            freed += f.len;
            deleted += 1;
        } else {
            failed += 1;
        }
    }

    // Remove now-empty folders below the root, deepest first. The root itself stays.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.as_os_str().len()));
    for dir in dirs {
        poll(cancel)?;
        if is_empty_dir(&dir) {
            let _ = fs::remove_dir(&dir);
        }
    }

    if remove_root_if_empty && is_empty_dir(&root) {
        let _ = fs::remove_dir(&root);
    }
    Ok(DeleteOutcome { freed, deleted, failed })
}

fn is_empty_dir(dir: &Path) -> bool {
    match fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => false,
    }
}

/// Sends a single file to the Recycle Bin (no dialogs, no sound). Folders are refused.
pub fn recycle(path: &Path, min_age: Option<Duration>) -> DeleteOutcome {
    let Some(root) = trusted_path(path) else { return DeleteOutcome { freed: 0, deleted: 0, failed: 1 } };
    let Ok(md) = fs::symlink_metadata(&root) else { return DeleteOutcome { freed: 0, deleted: 0, failed: 1 } };
    if !md.is_file() {
        return DeleteOutcome { freed: 0, deleted: 0, failed: 1 };
    }
    let modified = md.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    if !old_enough(modified, cutoff(min_age)) {
        return DeleteOutcome::default();
    }
    let len = md.len();
    if crate::native::move_to_recycle_bin(&root.to_string_lossy()) {
        DeleteOutcome { freed: len, deleted: 1, failed: 0 }
    } else {
        DeleteOutcome { freed: 0, deleted: 0, failed: 1 }
    }
}

fn delete_file(file: &Path) -> bool {
    // Read-only files cannot be removed; clear the attribute first, like Explorer does.
    if let Ok(md) = fs::symlink_metadata(file) {
        if md.permissions().readonly() {
            let mut perms = md.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = fs::set_permissions(file, perms);
        }
        let _ = md; // metadata read is only needed for the permission check
    }
    fs::remove_file(file).is_ok()
}
