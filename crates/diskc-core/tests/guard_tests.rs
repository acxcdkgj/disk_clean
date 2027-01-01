mod common;

use common::{Sandbox, write};
use diskc_core::guard::{Guard, GuardVerdict};
use diskc_core::system_paths::SystemPaths;

#[test]
fn personal_folders_are_never_allowed() {
    let s = Sandbox::new();
    for p in [s.documents.clone(), s.documents.join("secret.txt"), s.documents.join("sub").join("a.txt"), s.desktop.join("notes.txt")] {
        assert_eq!(s.guard.check(&p.to_string_lossy()).verdict, GuardVerdict::Block, "should block {}", p.display());
    }
}

#[test]
fn downloads_folder_and_its_subfolders_are_blocked_but_single_files_are_allowed() {
    let s = Sandbox::new();
    let file = write(&s.downloads.join("setup.exe"), b"x");
    let nested = write(&s.downloads.join("sub").join("setup.exe"), b"x");

    assert!(s.guard.can_delete(&file), "a single file directly in Downloads may go");
    assert!(!s.guard.can_delete(&s.downloads), "the Downloads folder itself is protected");
    assert!(!s.guard.can_delete(&s.downloads.join("sub")), "subfolders of Downloads are protected");
    assert!(!s.guard.can_delete(&nested), "files inside Downloads subfolders are protected");
    assert!(!s.guard.can_delete(&s.downloads.join("made-up.exe")), "only real single files are allowed");
}

#[test]
fn profile_anchor_folders_and_drive_roots_are_blocked() {
    let s = Sandbox::new();
    let root = s.root.ancestors().last().unwrap().to_path_buf();
    for p in [s.profile.clone(), s.local.clone(), s.roaming.clone(), s.root.clone(), root.clone(), s.root.join("Alice").join("AppData")] {
        assert!(!s.guard.can_delete(&p), "should block {}", p.display());
    }
    let check = s.guard.check("C:\\");
    assert_eq!(check.verdict, GuardVerdict::Block);
    assert!(check.reason.contains("根目录"));
    assert!(!s.guard.can_delete(std::path::Path::new("C:\\Users")), "top-level folders are protected");
    assert_eq!(s.guard.check("\\\\server\\share\\cache").reason, "不处理网络路径");
    assert_eq!(s.guard.check("relative\\cache").verdict, GuardVerdict::Block);
    assert_eq!(s.guard.check("").verdict, GuardVerdict::Block);
}

#[test]
fn system_folders_are_closed_except_known_cache_locations() {
    let s = Sandbox::new();
    assert!(!s.guard.can_delete(&s.windows.join("System32")));
    assert!(!s.guard.can_delete(&s.windows.join("System32").join("kernel32.dll")));
    assert!(!s.guard.can_delete(&s.program_files.join("SomeApp")));
    assert!(!s.guard.can_delete(&s.program_data.join("SomeVendor")));

    assert!(s.guard.can_delete(&s.windows.join("Temp").join("old.tmp")));
    assert!(s.guard.can_delete(&s.windows.join("SoftwareDistribution").join("Download").join("a.cab")));
    assert!(s.guard.can_delete(&s.windows.join("Minidump").join("x.dmp")));
    assert!(s.guard.can_delete(&s.program_data.join("Microsoft").join("Windows").join("WER").join("a")));
    assert!(s.guard.can_delete(&s.program_data.join("Microsoft").join("Windows").join("DeliveryOptimization").join("Cache").join("a")));
}

#[test]
fn allow_cache_folder_opens_only_that_folder() {
    let s = Sandbox::new();
    let shader = s.program_files.join("SteamLibrary").join("steamapps").join("shadercache");
    assert!(!s.guard.can_delete(&shader.join("app1")));

    let mut guard = s.guard.clone();
    guard.allow_cache_folder(&shader);
    assert!(guard.can_delete(&shader.join("app1")));
    assert!(!guard.can_delete(&s.program_files.join("SteamLibrary").join("steamapps").join("common").join("app1")));
    assert!(!s.guard.can_delete(&shader.join("app1")), "the original guard is unchanged");
}

#[test]
fn ordinary_cache_folders_in_appdata_are_allowed() {
    let s = Sandbox::new();
    assert!(s.guard.can_delete(&s.local.join("Google").join("Chrome").join("User Data").join("Default").join("Cache")));
    assert!(s.guard.can_delete(&s.roaming.join("Code").join("logs")));
    assert!(s.guard.can_delete(&s.temp.join("old.tmp")));
}

#[test]
fn real_system_paths_protect_real_personal_folders() {
    let p = SystemPaths::current();
    let guard = Guard::create(&p);
    assert!(p.user_profile.is_dir(), "real profile should resolve");
    assert!(!guard.can_delete(&p.downloads), "real Downloads folder is protected");
    assert!(p.personal_folders.iter().all(|f| !guard.can_delete(f)), "real personal folders are protected");
    assert!(!guard.can_delete(&p.windows.join("System32").join("notepad.exe")));
    assert!(guard.can_delete(&p.local_app_data.join("Temp").join("diskc-guard-probe.tmp")));

    // The static helper agrees with the method.
    assert!(Guard::is_same_or_inside(&p.windows.join("Temp").join("x").to_string_lossy(), &p.windows.to_string_lossy()));
    assert!(!Guard::is_same_or_inside(&p.windows.to_string_lossy(), &p.windows.join("Temp").to_string_lossy()));
}
