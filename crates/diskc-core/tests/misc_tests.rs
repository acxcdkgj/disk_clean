mod common;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{Sandbox, age_file, days, write};
use diskc_core::catalog;
use diskc_core::crash;
use diskc_core::demo;
use diskc_core::locations;
use diskc_core::model::{CleanAction, CleanJob, Safety};
use diskc_core::prefs::Preferences;
use diskc_core::report;
use diskc_core::steam;

#[test]
fn preferences_round_trip_and_tolerate_corrupt_files() {
    let s = Sandbox::new();
    let file = s.root.join("settings.json");
    let mut prefs = Preferences::load(Some(&file));
    assert!(prefs.recycle_review, "recycle review is on by default");
    assert_eq!(prefs.last_scan_utc, None);

    prefs.recycle_review = false;
    prefs.last_scan_utc = Some(1_700_000_000);
    prefs.save(Some(&file));
    assert_eq!(Preferences::load(Some(&file)), prefs);

    std::fs::write(&file, "{ not json").unwrap();
    assert_eq!(Preferences::load(Some(&file)), Preferences::default());
    assert_eq!(Preferences::load(Some(&s.root.join("missing.json"))), Preferences::default());
}

#[test]
fn scan_report_lists_every_category_and_says_nothing_was_deleted() {
    let result = demo::create();
    let text = report::build(&result);
    assert!(text.contains("DiskClean 扫描报告（只读，没有删除任何东西）"));
    assert!(text.contains("数据来源：演示数据"));
    for id in catalog::IDS {
        let title = catalog::create(id).title;
        assert!(text.contains(title), "report should mention {title}");
    }
    assert!(text.contains("共发现 "));
    assert!(text.contains("只有点击“清理”或运行 --clean 并确认后"));
    assert!(text.contains("演示数据"));
}

#[test]
fn scan_report_writes_utf8_file_and_creates_folders() {
    let s = Sandbox::new();
    let file = s.root.join("nested").join("dir").join("report.txt");
    report::write(&demo::create(), &file).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF], "UTF-8 BOM so Notepad shows Chinese correctly");
    let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
    assert!(text.contains("回收站"));
}

#[test]
fn every_location_belongs_to_a_known_category_and_a_safe_pattern() {
    let known_bases = ["Local", "Roaming", "ProgramData", "Windows", "UserProfile", "Temp"];
    let all = locations::targets();
    assert!(all.len() > 60);
    for t in &all {
        assert!(catalog::IDS.contains(&t.category_id), "unknown category {}", t.category_id);
        assert!(known_bases.contains(&t.base), "unknown base {}", t.base);
        assert!(!t.pattern.starts_with('\\') && !t.pattern.contains(".."), "unsafe pattern {}", t.pattern);
        assert!(!t.pattern.contains(':'), "patterns are relative: {}", t.pattern);
        assert!(!t.name.is_empty() && !t.app.is_empty());
    }
    let temp = all.iter().find(|t| t.name == "用户临时文件").unwrap();
    assert_eq!(temp.min_age, Some(days(1)));
    assert!(all.iter().any(|t| t.category_id == "browser" && t.app == "Firefox"));
    assert!(all.iter().any(|t| t.category_id == "apps" && t.app == "npm"));
    assert!(all.iter().any(|t| t.category_id == "shaders" && t.app == "NVIDIA"));
}

#[test]
fn steam_libraries_reads_library_folders_from_vdf() {
    let s = Sandbox::new();
    let lib1 = s.root.join("SteamLib1");
    let lib2 = s.root.join("SteamLib2");
    let lib3 = s.root.join("Steam Lib 3");
    for d in [&lib1, &lib2, &lib3] {
        std::fs::create_dir_all(d).unwrap();
    }
    let vdf = s.root.join("libraryfolders.vdf");
    let text = format!(
        "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"label\"\t\t\"\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"2\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"3\"\n\t{{\n\t\t\"path\" \"{}\"\n\t}}\n\t\"4\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
        lib1.to_string_lossy().replace('\\', "\\\\"),
        lib2.to_string_lossy().replace('\\', "/"),
        s.root.join("missing").to_string_lossy().replace('\\', "\\\\"),
        lib1.to_string_lossy().replace('\\', "\\\\"),
        lib3.to_string_lossy().replace('\\', "\\\\"),
    );
    std::fs::write(&vdf, text).unwrap();

    let found = steam::read_library_folders(&vdf);
    let names: Vec<String> = found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, vec!["SteamLib1", "SteamLib2", "Steam Lib 3"], "escaped and forward-slash paths both work; missing and duplicate entries are dropped");
    assert!(steam::read_library_folders(&s.root.join("nope.vdf")).is_empty());
}

#[test]
fn catalog_has_copy_for_every_id_and_unknown_ids_are_rejected() {
    for id in catalog::IDS {
        let c = catalog::create(id);
        assert_eq!(c.id, id);
        assert!(!c.title.is_empty() && !c.description.is_empty());
        assert!(catalog::find(id).is_some());
    }
    assert!(catalog::find("nope").is_none());
    assert!(catalog::find("TEMP").is_some(), "ids are matched case-insensitively");

    let safe_defaults: Vec<&str> = catalog::IDS.iter().copied().filter(|id| catalog::create(id).selected_by_default).collect();
    assert_eq!(safe_defaults, vec!["recycle", "temp", "crash", "browser", "apps", "windows"]);
    assert_eq!(catalog::create("recycle").action, CleanAction::EmptyRecycleBin);
    assert_eq!(catalog::create("installers").safety, Safety::Review);
    assert!(catalog::create("windows").needs_admin);
}

#[test]
fn demo_cleaning_touches_nothing_and_reports_bin_for_review_items() {
    let result = demo::create();
    let chosen: Vec<CleanJob> = result
        .categories
        .iter()
        .filter(|c| c.action == CleanAction::Delete && c.has_content())
        .map(|c| CleanJob { category: c.clone(), items: c.items.clone() })
        .collect();
    let cleaned = demo::simulate_clean(&chosen, true);
    assert!(cleaned.freed > 0 && cleaned.recycled > 0);
    assert_eq!(cleaned.skipped, 0);

    let installers = chosen.iter().find(|j| j.category.id == "installers").unwrap();
    assert!(!installers.category.items[0].paths[0].exists() || installers.category.items[0].paths[0].starts_with("C:\\Users\\demo"), "demo paths are made up");
}

#[test]
fn crash_log_appends_entries() {
    let s = Sandbox::new();
    let file = s.root.join("logs").join("crash.log");
    crash::write("first failure", Some(&file));
    crash::write("second failure", Some(&file));
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches("---- ").count(), 2);
    assert!(text.contains("first failure") && text.contains("second failure"));
}

#[test]
fn format_helpers_and_localtime_agree() {
    use diskc_core::format;
    assert_eq!(format::bytes(1536), "1.5 KB");
    let now = SystemTime::now();
    let local = diskc_core::localtime::LocalTime::from_system_time(now);
    assert!(local.year >= 2026);
    let older = SystemTime::now() - days(3);
    let old_local = diskc_core::localtime::LocalTime::from_system_time(older);
    assert_eq!(local.days_since(old_local), 3);
    let unix = SystemTime::UNIX_EPOCH + Duration::from_secs(0);
    let _ = diskc_core::localtime::LocalTime::from_system_time(unix);
}

#[test]
fn optional_big_file_helper_is_not_needed() {
    let s = Sandbox::new();
    let f = write(&s.local.join("x.bin"), &[1u8; 4]);
    age_file(&f, days(1));
    let _ = UNIX_EPOCH;
    assert!(f.exists());
}
