mod common;

use common::{Sandbox, age_file, days, hours, junction, never_cancel, remove_link, write};
use diskc_core::safe_fs::{self, DeleteOutcome};

#[test]
fn measure_counts_only_files_older_than_min_age() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let old = write(&cache.join("old.bin"), &vec![1u8; 100]);
    age_file(&old, days(2));
    write(&cache.join("fresh.bin"), &vec![2u8; 50]);
    write(&cache.join("nested").join("deep.bin"), &[3u8; 25]);

    assert_eq!(safe_fs::measure(&cache, Some(days(1)), &never_cancel).unwrap(), (100, 1));
    assert_eq!(safe_fs::measure(&cache, None, &never_cancel).unwrap(), (175, 3));
    assert_eq!(safe_fs::measure(&cache.join("missing"), None, &never_cancel).unwrap(), (0, 0));
    assert_eq!(safe_fs::measure(&old, Some(days(1)), &never_cancel).unwrap(), (100, 1));
    assert_eq!(safe_fs::measure(&old, Some(days(5)), &never_cancel).unwrap(), (0, 0));
}

#[test]
fn delete_keeps_folder_and_fresh_files_and_removes_empty_subfolders() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let old1 = write(&cache.join("old.txt"), &[1u8; 30]);
    age_file(&old1, days(2));
    let old2 = write(&cache.join("sub1").join("old.txt"), &[2u8; 20]);
    age_file(&old2, days(2));
    write(&cache.join("fresh.txt"), &[3u8; 10]);
    write(&cache.join("sub2").join("fresh.txt"), &[4u8; 10]);

    let out = safe_fs::delete(&cache, Some(days(1)), false, &never_cancel).unwrap();
    assert_eq!(out, DeleteOutcome { freed: 50, deleted: 2, failed: 0 });
    assert!(cache.is_dir(), "the folder itself stays");
    assert!(!old1.exists() && !old2.exists());
    assert!(cache.join("fresh.txt").exists());
    assert!(!cache.join("sub1").exists(), "empty subfolder is removed");
    assert!(cache.join("sub2").join("fresh.txt").exists());
}

#[test]
fn delete_single_file_works_but_respects_min_age() {
    let s = Sandbox::new();
    let old = write(&s.local.join("Cache").join("old.bin"), &[1u8; 40]);
    age_file(&old, days(2));
    let fresh = write(&s.local.join("Cache").join("fresh.bin"), &[1u8; 40]);

    assert_eq!(safe_fs::delete(&old, Some(days(1)), false, &never_cancel).unwrap(), DeleteOutcome { freed: 40, deleted: 1, failed: 0 });
    assert!(!old.exists());
    assert_eq!(safe_fs::delete(&fresh, Some(days(1)), false, &never_cancel).unwrap(), DeleteOutcome::default());
    assert!(fresh.exists());
}

#[test]
fn delete_never_goes_inside_dotnet_runtime_cache_folders() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let keep = write(&cache.join(".net").join("SomeApp").join("runtime.dll"), &[1u8; 60]);
    let old = write(&cache.join("old.bin"), &[2u8; 15]);
    age_file(&old, days(2));

    let out = safe_fs::delete(&cache, None, false, &never_cancel).unwrap();
    assert_eq!(out, DeleteOutcome { freed: 15, deleted: 1, failed: 0 });
    assert!(keep.exists(), ".net runtime folders are never touched");
    assert_eq!(safe_fs::measure(&cache, None, &never_cancel).unwrap(), (0, 0), "measuring skips .net runtime folders too");
}

#[test]
fn delete_refuses_paths_that_go_through_a_junction() {
    let s = Sandbox::new();
    let target = s.root.join("important");
    let victim = write(&target.join("old.bin"), &[1u8; 120]);
    age_file(&victim, days(2));
    let link = s.local.join("Cache").join("escape");
    if !junction(&link, &target) {
        return; // mklink not available in this environment
    }

    assert!(safe_fs::trusted_path(&link.join("old.bin")).is_none());
    let out = safe_fs::delete(&link, None, false, &never_cancel).unwrap();
    assert_eq!(out.failed, 1);
    assert_eq!(out.deleted, 0);
    assert!(victim.exists(), "files behind a junction stay untouched");

    // A junction inside a cache folder is skipped, its target keeps its files.
    let cache = s.local.join("Cache2");
    let old = write(&cache.join("old.txt"), &[2u8; 10]);
    age_file(&old, days(2));
    let inner = cache.join("inner-link");
    if junction(&inner, &target) {
        let out = safe_fs::delete(&cache, None, false, &never_cancel).unwrap();
        assert_eq!(out.freed, 10);
        assert!(victim.exists());
    }
    remove_link(&link);
    remove_link(&inner);
}

#[test]
fn in_use_files_are_skipped_not_forced() {
    use std::os::windows::fs::OpenOptionsExt;
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let locked = write(&cache.join("locked.bin"), &[1u8; 77]);
    age_file(&locked, days(2));
    let free = write(&cache.join("free.bin"), &[2u8; 23]);
    age_file(&free, days(2));

    // Share mode 0: nobody else may delete the file while this handle is open.
    let handle = std::fs::OpenOptions::new().read(true).share_mode(0).open(&locked).unwrap();
    let out = safe_fs::delete(&cache, None, false, &never_cancel).unwrap();
    assert_eq!(out, DeleteOutcome { freed: 23, deleted: 1, failed: 1 });
    assert!(locked.exists());
    drop(handle);
    assert!(safe_fs::delete(&locked, None, false, &never_cancel).unwrap().deleted == 1);
}

#[test]
fn read_only_files_are_removed() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let f = write(&cache.join("ro.bin"), &[1u8; 12]);
    let mut perms = std::fs::metadata(&f).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&f, perms).unwrap();

    let out = safe_fs::delete(&cache, None, false, &never_cancel).unwrap();
    assert_eq!(out, DeleteOutcome { freed: 12, deleted: 1, failed: 0 });
    assert!(!f.exists());
}

#[test]
fn remove_root_if_empty_can_remove_the_folder_itself() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    let old = write(&cache.join("old.bin"), &[1u8; 5]);
    age_file(&old, days(1));
    let out = safe_fs::delete(&cache, None, true, &never_cancel).unwrap();
    assert_eq!(out.deleted, 1);
    assert!(!cache.exists());

    let cache2 = s.local.join("Cache2");
    write(&cache2.join("fresh.bin"), &[1u8; 5]);
    safe_fs::delete(&cache2, Some(hours(1)), true, &never_cancel).unwrap();
    assert!(cache2.is_dir(), "not empty, so the folder stays");
}

#[test]
fn cancellation_stops_measure_and_delete() {
    let s = Sandbox::new();
    let cache = s.local.join("Cache");
    for i in 0..5 {
        write(&cache.join(format!("f{i}.bin")), &[1u8; 10]);
    }
    let cancel = || true;
    assert!(safe_fs::measure(&cache, None, &cancel).is_err());
    assert!(safe_fs::delete(&cache, None, false, &cancel).is_err());
    assert!(cache.join("f0.bin").exists(), "nothing deleted after cancel");
}
