mod common;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::{Sandbox, age_file, days, never_cancel, write};
use diskc_core::catalog;
use diskc_core::cleaner::Cleaner;
use diskc_core::model::{CleanJob, CleanupItem};
use diskc_core::native::RecycleBinInfo;
use diskc_core::safe_fs::DeleteOutcome;

fn job(category_id: &str, items: Vec<CleanupItem>) -> CleanJob {
    CleanJob { category: catalog::create(category_id), items }
}

fn file_item(name: &str, path: &std::path::Path, size: u64, min_age: Option<std::time::Duration>) -> CleanupItem {
    let mut i = CleanupItem::new(name, vec![path.to_path_buf()]);
    i.size = size;
    i.file_count = 1;
    i.is_file = true;
    i.min_age = min_age;
    i
}

#[test]
fn cleaner_deletes_selected_cache_and_reports_freed_bytes() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let f = write(&cache.join("old.bin"), &[1u8; 200]);
    age_file(&f, days(2));
    let items = vec![file_item("cache", &cache, 200, None)];
    let cleaner = Cleaner::new(s.guard.clone());

    let result = cleaner.run(&[job("temp", items)], &|_| {}, false, &never_cancel).unwrap();
    assert_eq!(result.freed, 200);
    assert_eq!(result.files, 1);
    assert_eq!(result.skipped, 0);
    assert_eq!(result.recycled, 0);
    assert!(!f.exists());
    assert!(cache.is_dir(), "only the contents are removed");
}

#[test]
fn cleaner_rechecks_the_guard_before_deleting() {
    let s = Sandbox::new();
    let secret = write(&s.documents.join("secret.txt"), &[1u8; 64]);
    let items = vec![file_item("escape", &secret, 64, None)];
    let cleaner = Cleaner::new(s.guard.clone());

    let result = cleaner.run(&[job("temp", items)], &|_| {}, false, &never_cancel).unwrap();
    assert_eq!(result.freed, 0);
    assert_eq!(result.skipped, 64);
    assert!(secret.exists(), "a protected file is never deleted, even if a job names it");
}

#[test]
fn review_jobs_go_to_recycle_bin_when_enabled_and_are_deleted_otherwise() {
    let s = Sandbox::new();
    let installer = write(&s.downloads.join("old_setup.exe"), &vec![1u8; 500]);
    age_file(&installer, days(30));
    let items = vec![file_item("old_setup.exe", &installer, 500, Some(days(14)))];

    let recycled_paths: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
    let record = recycled_paths.clone();
    let cleaner = Cleaner::new(s.guard.clone()).with_recycle_file(move |path, _| {
        record.lock().unwrap().push(path.to_path_buf());
        DeleteOutcome { freed: 500, deleted: 1, failed: 0 }
    });

    let result = cleaner.run(&[job("installers", items.clone())], &|_| {}, true, &never_cancel).unwrap();
    assert_eq!(result.recycled, 500);
    assert_eq!(result.freed, 0);
    assert_eq!(result.skipped, 0);
    assert_eq!(*recycled_paths.lock().unwrap(), vec![installer.clone()]);
    assert!(installer.exists(), "the file went to the Recycle Bin, not away");

    let result = cleaner.run(&[job("installers", items)], &|_| {}, false, &never_cancel).unwrap();
    assert_eq!(result.freed, 500);
    assert_eq!(result.recycled, 0);
    assert!(!installer.exists(), "permanent mode really deletes");
    assert_eq!(recycled_paths.lock().unwrap().len(), 1, "recycle is not used when disabled");
}

#[test]
fn review_folders_are_never_recycled_and_fall_back_to_delete() {
    let s = Sandbox::new();
    let dir = s.local.join("Demo").join("Cache");
    let f = write(&dir.join("old.bin"), &[1u8; 30]);
    age_file(&f, days(10));
    let mut item = CleanupItem::new("old folder", vec![dir.clone()]);
    item.size = 30;
    item.file_count = 1;

    let called = Arc::new(AtomicBool::new(false));
    let flag = called.clone();
    let cleaner = Cleaner::new(s.guard.clone()).with_recycle_file(move |_, _| {
        flag.store(true, Ordering::SeqCst);
        DeleteOutcome { freed: 99, deleted: 1, failed: 0 }
    });

    let result = cleaner.run(&[job("installers", vec![item])], &|_| {}, true, &never_cancel).unwrap();
    assert_eq!(result.recycled, 0);
    assert_eq!(result.freed, 30);
    assert!(!called.load(Ordering::SeqCst), "folders never take the recycle path");
    assert!(!f.exists());
}

#[test]
fn recycle_bin_job_runs_first_and_counts_only_what_disappeared() {
    let s = Sandbox::new();
    let installer = write(&s.downloads.join("old_setup.exe"), &vec![1u8; 500]);
    age_file(&installer, days(30));
    let review_items = vec![file_item("old_setup.exe", &installer, 500, Some(days(14)))];

    let mut bin = CleanupItem::new("回收站", Vec::new());
    bin.size = 400;
    bin.file_count = 2;

    let state = Arc::new(Mutex::new(400u64));
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let (st1, ord1) = (state.clone(), order.clone());
    let (st2, ord2) = (state.clone(), order.clone());

    let cleaner = Cleaner::new(s.guard.clone())
        .with_recycle_probe(move || RecycleBinInfo { bytes: *st1.lock().unwrap(), items: 0 })
        .with_empty_recycle_bin(move || {
            ord1.lock().unwrap().push("empty");
            *st2.lock().unwrap() = 0;
            true
        })
        .with_recycle_file(move |_, _| {
            ord2.lock().unwrap().push("recycle");
            DeleteOutcome { freed: 500, deleted: 1, failed: 0 }
        });

    // The review job is listed first on purpose: the cleaner must still empty the bin first.
    let result = cleaner.run(&[job("installers", review_items), job("recycle", vec![bin])], &|_| {}, true, &never_cancel).unwrap();
    assert_eq!(*order.lock().unwrap(), vec!["empty", "recycle"]);
    assert_eq!(result.freed, 400);
    assert_eq!(result.skipped, 0);
    assert_eq!(result.recycled, 500);
}

#[test]
fn open_settings_jobs_are_skipped_by_the_cleaner() {
    let s = Sandbox::new();
    let dir = s.root.join("Windows.old");
    let f = write(&dir.join("old.dat"), &[1u8; 50]);
    let mut item = CleanupItem::new("Windows.old", vec![dir.clone()]);
    item.size = 50;
    item.file_count = 1;

    let cleaner = Cleaner::new(s.guard.clone());
    let result = cleaner.run(&[job("windowsold", vec![item])], &|_| {}, true, &never_cancel).unwrap();
    assert_eq!(result, (diskc_core::model::CleanResult::default()));
    assert!(f.exists(), "Windows.old is left for Windows Storage settings");
}

#[test]
fn in_use_files_are_counted_as_skipped_not_freed() {
    use std::os::windows::fs::OpenOptionsExt;
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let locked = write(&cache.join("locked.bin"), &[1u8; 90]);
    age_file(&locked, days(2));
    let handle = std::fs::OpenOptions::new().read(true).share_mode(0).open(&locked).unwrap();

    let items = vec![file_item("cache", &cache, 90, None)];
    let result = Cleaner::new(s.guard.clone()).run(&[job("temp", items)], &|_| {}, false, &never_cancel).unwrap();
    assert_eq!(result.freed, 0);
    assert_eq!(result.skipped, 90);
    assert_eq!(result.files, 0);
    drop(handle);
    assert!(locked.exists());
}

#[test]
fn cancellation_stops_the_cleanup() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    write(&cache.join("a.bin"), &[1u8; 10]);
    let items = vec![file_item("cache", &cache, 10, None)];
    let result = Cleaner::new(s.guard.clone()).run(&[job("temp", items)], &|_| {}, false, &|| true);
    assert!(result.is_err());
    assert!(cache.join("a.bin").exists());
}

#[test]
fn review_is_downloads_only_distinguishes_leftovers_from_downloads() {
    assert!(Cleaner::review_is_downloads_only(&[job("installers", vec![]), job("downloads", vec![])]));
    assert!(!Cleaner::review_is_downloads_only(&[job("installers", vec![]), job("windowsold", vec![])]));
    assert!(Cleaner::review_is_downloads_only(&[]));
}
