mod common;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{Sandbox, age_file, days, never_cancel, write};
use diskc_core::catalog;
use diskc_core::demo;
use diskc_core::locations::CacheTarget;
use diskc_core::model::{CleanAction, Safety};
use diskc_core::native::RecycleBinInfo;
use diskc_core::scanner::{self, Scanner, ScannerOptions};

fn options(only: &[&str]) -> ScannerOptions {
    ScannerOptions {
        is_elevated: true,
        only_categories: Some(only.iter().map(|s| s.to_string()).collect()),
        ..ScannerOptions::default()
    }
}

fn scanner(s: &Sandbox, opts: ScannerOptions) -> Scanner {
    Scanner::new(s.paths.clone(), s.guard.clone(), opts)
        .with_steam_shader_folders(Vec::<PathBuf>::new)
        .with_recycle_probe(RecycleBinInfo::default)
}

#[test]
fn scan_finds_old_temp_files_and_ignores_fresh_ones() {
    let s = Sandbox::new();
    let old = write(&s.temp.join("old.tmp"), &vec![1u8; 100]);
    age_file(&old, days(2));
    write(&s.temp.join("fresh.tmp"), &vec![2u8; 10]);

    let result = scanner(&s, options(&["temp"])).scan(&|_| {}, &never_cancel).unwrap();
    assert_eq!(result.categories.len(), 1);
    let temp = &result.categories[0];
    assert_eq!(temp.id, "temp");
    assert_eq!(temp.items.len(), 1);
    assert_eq!(temp.items[0].size, 100);
    assert_eq!(temp.items[0].file_count, 1);
    assert_eq!(temp.items[0].paths, vec![s.temp.clone()]);
    assert!(!result.is_demo);
}

#[test]
fn scan_rejects_candidate_paths_the_guard_refuses() {
    let s = Sandbox::new();
    let secret = write(&s.documents.join("secret.txt"), &[1u8; 64]);
    age_file(&secret, days(30));
    let target = CacheTarget { category_id: "temp", app: "Test", name: "不该出现", base: "Local", pattern: "..\\..\\Documents".to_string(), min_age: None };

    let sc = scanner(&s, options(&["temp"])).with_targets(vec![target]);
    let result = sc.scan(&|_| {}, &never_cancel).unwrap();
    assert!(result.categories[0].items.is_empty(), "paths inside Documents are never offered");
}

#[test]
fn scan_works_for_browser_cache_patterns_with_profiles() {
    let s = Sandbox::new();
    let cache = s.local.join("Google").join("Chrome").join("User Data").join("Default").join("Cache");
    let old = write(&cache.join("data_0"), &[1u8; 300]);
    age_file(&old, days(3));

    let result = scanner(&s, options(&["browser"])).scan(&|_| {}, &never_cancel).unwrap();
    let items = &result.categories[0].items;
    assert_eq!(items.len(), 1, "only the existing cache folder is listed");
    assert_eq!(items[0].detail.as_deref(), Some("Chrome"));
    assert_eq!(items[0].name, "网页缓存");
    assert_eq!(items[0].size, 300);
    assert_eq!(items[0].paths, vec![cache]);
}

#[test]
fn scan_finds_installers_and_big_old_downloads_only_as_review_items() {
    let s = Sandbox::new();
    let setup_old = write(&s.downloads.join("setup.exe"), &vec![1u8; 500]);
    age_file(&setup_old, days(30));
    write(&s.downloads.join("new.exe"), &vec![1u8; 500]);
    let notes = write(&s.downloads.join("notes.txt"), &vec![1u8; 500]);
    age_file(&notes, days(30));
    let big = write(&s.downloads.join("old.zip"), &vec![1u8; 2000]);
    age_file(&big, days(70));
    let small_old = write(&s.downloads.join("small.zip"), &vec![1u8; 100]);
    age_file(&small_old, days(70));

    let opts = ScannerOptions { big_download_min_bytes: 1000, ..options(&["installers", "downloads"]) };
    let result = scanner(&s, opts).scan(&|_| {}, &never_cancel).unwrap();

    let installers = &result.categories[0];
    assert_eq!(installers.safety, Safety::Review);
    assert!(!installers.selected_by_default);
    assert_eq!(installers.items.len(), 1);
    assert_eq!(installers.items[0].name, "setup.exe");
    assert!(installers.items[0].is_file);
    assert_eq!(installers.items[0].file_count, 1);
    assert!(installers.items[0].detail.as_deref().unwrap().starts_with("安装包 · 修改于 "));

    let downloads = &result.categories[1];
    assert_eq!(downloads.items.len(), 1);
    assert_eq!(downloads.items[0].name, "old.zip");
    assert_eq!(downloads.items[0].size, 2000);
    assert!(downloads.items[0].detail.as_deref().unwrap().starts_with("大文件 · 修改于 "));
}

#[test]
fn scan_finds_windows_old_and_marks_it_as_open_settings() {
    let s = Sandbox::new();
    let old_dir = s.root.join("Windows.old");
    let f = write(&old_dir.join("User").join("old.dat"), &vec![1u8; 4096]);
    age_file(&f, days(90));

    let sc = scanner(&s, options(&["windowsold"])).with_windows_old_dir(old_dir.clone());
    let result = sc.scan(&|_| {}, &never_cancel).unwrap();
    let c = &result.categories[0];
    assert_eq!(c.action, CleanAction::OpenSettings);
    assert_eq!(c.safety, Safety::Review);
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.items[0].size, 4096);
    assert_eq!(c.items[0].paths[0], old_dir);
}

#[test]
fn scanner_checks_recycle_bin_only_when_not_empty() {
    let s = Sandbox::new();
    let sc = scanner(&s, options(&["recycle"])).with_recycle_probe(|| RecycleBinInfo { bytes: 2048, items: 3 });
    let result = sc.scan(&|_| {}, &never_cancel).unwrap();
    let c = &result.categories[0];
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.items[0].size, 2048);
    assert_eq!(c.items[0].file_count, 3);
    assert_eq!(c.items[0].detail.as_deref(), Some("3 个项目"));

    let sc = scanner(&s, options(&["recycle"])).with_recycle_probe(|| RecycleBinInfo::default());
    let result = sc.scan(&|_| {}, &never_cancel).unwrap();
    assert!(result.categories[0].items.is_empty());
    assert_eq!(result.categories[0].hint.as_deref(), Some("没有找到可以清理的内容。"));
}

#[test]
fn scanner_adds_steam_shader_caches_including_ones_under_program_files() {
    let s = Sandbox::new();
    let shader = s.program_files.join("SteamLibrary").join("steamapps").join("shadercache");
    let f = write(&shader.join("app1").join("shader.bin"), &vec![1u8; 600]);
    age_file(&f, days(5));

    let shader_for_probe = shader.clone();
    let sc = Scanner::new(s.paths.clone(), s.guard.clone(), options(&["shaders"]))
        .with_steam_shader_folders(move || vec![shader_for_probe.clone()])
        .with_recycle_probe(RecycleBinInfo::default);
    let result = sc.scan(&|_| {}, &never_cancel).unwrap();
    let items = &result.categories[0].items;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "Steam 着色器缓存");
    assert_eq!(items[0].size, 600);
    assert_eq!(items[0].detail.as_deref(), Some("Steam"));
    assert!(sc.guard().can_delete(&shader.join("app1")), "the scanner's guard knows the folder");
}

#[test]
fn admin_hint_shows_when_not_elevated_and_content_exists() {
    let s = Sandbox::new();
    let f = write(&s.windows.join("SoftwareDistribution").join("Download").join("old.cab"), &vec![1u8; 256]);
    age_file(&f, days(3));

    let opts = ScannerOptions { is_elevated: false, ..options(&["windows"]) };
    let result = scanner(&s, opts).scan(&|_| {}, &never_cancel).unwrap();
    let c = &result.categories[0];
    assert!(c.has_content());
    assert!(c.hint.as_deref().unwrap().contains("管理员权限"));
    assert!(!result.is_elevated);

    let result = scanner(&s, options(&["windows"])).scan(&|_| {}, &never_cancel).unwrap();
    assert_eq!(result.categories[0].hint, None);
}

#[test]
fn scan_is_read_only_and_reports_progress() {
    let s = Sandbox::new();
    let old = write(&s.temp.join("keep.tmp"), &vec![1u8; 64]);
    age_file(&old, days(3));

    let progress: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let result = scanner(&s, ScannerOptions { only_categories: None, ..ScannerOptions::default() })
        .scan(&|line| progress.lock().unwrap().push(line.to_string()), &never_cancel)
        .unwrap();
    assert_eq!(result.categories.len(), catalog::IDS.len());
    assert!(old.exists(), "scanning never deletes");
    assert_eq!(std::fs::read(&old).unwrap().len(), 64);
    assert!(progress.lock().unwrap().iter().any(|l| l.contains("临时文件")));
}

#[test]
fn scan_can_be_cancelled() {
    let s = Sandbox::new();
    write(&s.temp.join("old.tmp"), &[1u8; 10]);
    let cancel = AtomicBool::new(true);
    let result = scanner(&s, ScannerOptions::default()).scan(&|_| {}, &|| cancel.load(Ordering::SeqCst));
    assert!(result.is_err());
}

#[test]
fn expand_matches_every_subfolder_for_star_segments() {
    let s = Sandbox::new();
    let base = s.local.join("Google").join("Chrome").join("User Data");
    let a = base.join("Default").join("Cache");
    let b = base.join("Profile 1").join("Cache");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::create_dir_all(base.join("NoCache")).unwrap();

    let mut found = scanner::expand(&base, "*\\Cache");
    found.sort();
    let mut expected = vec![a, b];
    expected.sort();
    assert_eq!(found, expected);
    assert!(scanner::expand(&base, "nope\\cache").is_empty());
    assert_eq!(scanner::expand(&base, ""), vec![base]);
}

#[test]
fn demo_data_covers_every_category_without_touching_disk() {
    let result = demo::create();
    assert!(result.is_demo);
    assert!(result.is_elevated);
    let ids: Vec<&str> = result.categories.iter().map(|c| c.id).collect();
    assert_eq!(ids, catalog::IDS.to_vec());
    for c in &result.categories {
        assert!(c.has_content(), "demo category {} should have content", c.id);
    }
    assert_eq!(demo::simulate_clean(&[], true).files, 0);
    assert!(demo::space("C:\\").folders.len() >= 3);
    assert!(demo::space("C:/Users/Demo/AppData/Local").folders.iter().any(|f| f.name == "Steam"));
    assert_eq!(demo::space("C:\\nowhere").folders.len(), 0);
}
