//! Made-up scan results for --demo and --shots. Nothing on the real PC is read or touched.

use std::path::PathBuf;
use std::time::SystemTime;

use crate::catalog;
use crate::format;
use crate::model::{CleanupCategory, CleanupItem, ScanResult};
use crate::space::{SpaceListing, SpaceNode};

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;
const GB: u64 = 1024 * MB;

/// Sample free space for the demo home screen, so demo numbers match the demo space map.
pub fn demo_free_bytes() -> u64 {
    (29.8 * GB as f64) as u64
}

pub fn demo_capacity_bytes() -> u64 {
    199 * GB
}

fn item(name: &str, detail: &str, size: u64, files: u64, path: &str) -> CleanupItem {
    let mut i = CleanupItem::new(name, vec![PathBuf::from(path)]);
    i.detail = Some(detail.to_string());
    i.size = size;
    i.file_count = files;
    i
}

// ---------------------------------------------------------------- demo space map

fn listing(path: &str, folders: &[(&str, u64)], files: &[(&str, u64)], free: u64, capacity: u64) -> SpaceListing {
    let folder_total: u64 = folders.iter().map(|f| f.1).sum();
    let file_total: u64 = files.iter().map(|f| f.1).sum();
    SpaceListing {
        path: PathBuf::from(path),
        total_size: folder_total + file_total,
        direct_files_size: file_total,
        free_bytes: Some(free),
        capacity_bytes: Some(capacity),
        folders: folders
            .iter()
            .map(|(name, size)| SpaceNode {
                path: PathBuf::from(path).join(name),
                name: name.to_string(),
                size: *size,
                is_dir: true,
                file_count: (*size / 65536).max(1),
                note: None,
            })
            .collect(),
        files: files
            .iter()
            .map(|(name, size)| SpaceNode {
                path: PathBuf::from(path).join(name),
                name: name.to_string(),
                size: *size,
                is_dir: false,
                file_count: 1,
                note: None,
            })
            .collect(),
    }
}

/// Sample space-map data for --demo, so demo mode never reads the real disk.
pub fn space(path: &str) -> SpaceListing {
    let free = demo_free_bytes();
    let capacity = demo_capacity_bytes();
    let trimmed = path.trim_end_matches(['\\', '/']);
    let p = if trimmed.eq_ignore_ascii_case("c:") || trimmed.is_empty() {
        "C:\\".to_string()
    } else {
        trimmed.replace('/', "\\")
    };

    match p.to_lowercase().as_str() {
        "c:\\" => listing(
            "C:\\",
            &[("Users", 70 * GB), ("Program Files", 30 * GB), ("Windows", 26 * GB), ("Games", 12 * GB), ("ProgramData", (2.3 * GB as f64) as u64)],
            &[("pagefile.sys", 16 * GB), ("hiberfil.sys", (12.6 * GB as f64) as u64), ("swapfile.sys", 256 * MB)],
            free,
            capacity,
        ),
        "c:\\users" => listing(&p, &[("demo", 68 * GB), ("Public", 2 * GB)], &[], free, capacity),
        "c:\\users\\demo" => listing(
            &p,
            &[
                ("AppData", 40 * GB),
                ("Downloads", (11.4 * GB as f64) as u64),
                ("Pictures", (6.8 * GB as f64) as u64),
                ("Documents", (3.2 * GB as f64) as u64),
                ("OneDrive", (2.4 * GB as f64) as u64),
                ("Videos", (2.1 * GB as f64) as u64),
                ("Desktop", (1.2 * GB as f64) as u64),
            ],
            &[("NTUSER.DAT", 48 * MB)],
            free,
            capacity,
        ),
        "c:\\users\\demo\\appdata" => listing(&p, &[("Local", 28 * GB), ("Roaming", 10 * GB), ("LocalLow", 2 * GB)], &[], free, capacity),
        "c:\\users\\demo\\appdata\\local" => listing(
            &p,
            &[
                ("Steam", (10.4 * GB as f64) as u64),
                ("Programs", (5.2 * GB as f64) as u64),
                ("Microsoft", (3.1 * GB as f64) as u64),
                ("Packages", (2.6 * GB as f64) as u64),
                ("Google", (1.4 * GB as f64) as u64),
                ("NVIDIA", (1.1 * GB as f64) as u64),
                ("Temp", (1.1 * GB as f64) as u64),
                ("Spotify", 1 * GB),
                ("npm-cache", 850 * MB),
                ("pip", 410 * MB),
            ],
            &[],
            free,
            capacity,
        ),
        "c:\\users\\demo\\appdata\\roaming" => listing(
            &p,
            &[("discord", (1.3 * GB as f64) as u64), ("Slack", 610 * MB), ("Code", 420 * MB), ("Spotify", 380 * MB), ("Microsoft", 240 * MB)],
            &[],
            free,
            capacity,
        ),
        "c:\\program files" => listing(
            &p,
            &[("Steam", 24 * GB), ("Common Files", 3 * GB), ("WindowsApps", (1.8 * GB as f64) as u64), ("dotnet", (1.2 * GB as f64) as u64)],
            &[],
            free,
            capacity,
        ),
        "c:\\windows" => listing(
            &p,
            &[
                ("WinSxS", 12 * GB),
                ("System32", (6.2 * GB as f64) as u64),
                ("SoftwareDistribution", (3.2 * GB as f64) as u64),
                ("Installer", (3.1 * GB as f64) as u64),
                ("Fonts", 900 * MB),
            ],
            &[("explorer.exe", (5.2 * MB as f64) as u64), ("notepad.exe", 360 * KB)],
            free,
            capacity,
        ),
        "c:\\games" => listing(&p, &[("SteamLibrary", 10 * GB), ("Epic", 2 * GB)], &[], free, capacity),
        _ => listing(&p, &[], &[], free, capacity),
    }
}

// ---------------------------------------------------------------- demo scan results

pub fn create() -> ScanResult {
    let mut categories: Vec<CleanupCategory> = Vec::new();
    for id in catalog::IDS {
        let mut c = catalog::create(id);
        match id {
            "recycle" => {
                let mut i = CleanupItem::new("回收站", Vec::new());
                i.size = (2.4 * GB as f64) as u64;
                i.file_count = 312;
                i.detail = Some("312 个项目".to_string());
                c.items.push(i);
            }
            "temp" => {
                c.items.push(item("用户临时文件", "Windows", (1.1 * GB as f64) as u64, 412, "C:\\Users\\demo\\AppData\\Local\\Temp"));
                c.items.push(item("Windows 临时文件", "Windows", 380 * MB, 86, "C:\\Windows\\Temp"));
                c.items.push(item("Windows 系统临时文件", "Windows", 120 * MB, 12, "C:\\Windows\\SystemTemp"));
            }
            "crash" => {
                c.items.push(item("应用崩溃转储", "Windows", 620 * MB, 7, "C:\\Users\\demo\\AppData\\Local\\CrashDumps"));
                c.items.push(item("错误报告（当前用户）", "Windows", 240 * MB, 58, "C:\\Users\\demo\\AppData\\Local\\Microsoft\\Windows\\WER"));
                c.items.push(item("内核内存转储", "Windows", 96 * MB, 1, "C:\\Windows\\Minidump"));
            }
            "browser" => {
                c.items.push(item("网页缓存", "Chrome", (1.2 * GB as f64) as u64, 1840, "C:\\Users\\demo\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache"));
                c.items.push(item("代码缓存", "Chrome", 380 * MB, 210, "C:\\Users\\demo\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Code Cache"));
                c.items.push(item("GPU 缓存", "Chrome", 120 * MB, 24, "C:\\Users\\demo\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\GPUCache"));
                c.items.push(item("网页缓存", "Edge", 520 * MB, 964, "C:\\Users\\demo\\AppData\\Local\\Microsoft\\Edge\\User Data\\Default\\Cache"));
                c.items.push(item("代码缓存", "Edge", 120 * MB, 88, "C:\\Users\\demo\\AppData\\Local\\Microsoft\\Edge\\User Data\\Default\\Code Cache"));
                c.items.push(item("网页缓存", "Firefox", 210 * MB, 402, "C:\\Users\\demo\\AppData\\Local\\Mozilla\\Firefox\\Profiles\\demo.default\\cache2"));
            }
            "apps" => {
                c.items.push(item("离线歌曲缓存", "Spotify", (1.4 * GB as f64) as u64, 36, "C:\\Users\\demo\\AppData\\Local\\Spotify\\Storage"));
                c.items.push(item("缓存", "npm", 850 * MB, 12480, "C:\\Users\\demo\\AppData\\Local\\npm-cache\\_cacache"));
                c.items.push(item("网页缓存", "Discord", 560 * MB, 820, "C:\\Users\\demo\\AppData\\Roaming\\discord\\Cache"));
                c.items.push(item("代码缓存", "Discord", 220 * MB, 140, "C:\\Users\\demo\\AppData\\Roaming\\discord\\Code Cache"));
                c.items.push(item("缓存", "pip", 410 * MB, 2104, "C:\\Users\\demo\\AppData\\Local\\pip\\cache"));
                c.items.push(item("已编译数据", "VS Code", 220 * MB, 96, "C:\\Users\\demo\\AppData\\Roaming\\Code\\CachedData"));
                c.items.push(item("扩展安装包缓存", "VS Code", 100 * MB, 9, "C:\\Users\\demo\\AppData\\Roaming\\Code\\CachedExtensionVSIXs"));
                c.items.push(item("内置浏览器缓存", "Steam", 260 * MB, 730, "C:\\Users\\demo\\AppData\\Local\\Steam\\htmlcache"));
                c.items.push(item("启动器网页缓存", "Epic Games", 140 * MB, 380, "C:\\Users\\demo\\AppData\\Local\\EpicGamesLauncher\\Saved\\webcache"));
            }
            "shaders" => {
                c.items.push(item("DX 着色器缓存", "NVIDIA", (1.9 * GB as f64) as u64, 1640, "C:\\Users\\demo\\AppData\\Local\\NVIDIA\\DXCache"));
                c.items.push(item("OpenGL 着色器缓存", "NVIDIA", 220 * MB, 180, "C:\\Users\\demo\\AppData\\Local\\NVIDIA\\GLCache"));
                c.items.push(item("着色器缓存", "DirectX", 96 * MB, 60, "C:\\Users\\demo\\AppData\\Local\\D3DSCache"));
                c.items.push(item("Steam 着色器缓存", "Steam", (1.2 * GB as f64) as u64, 3200, "D:\\SteamLibrary\\steamapps\\shadercache"));
            }
            "windows" => {
                c.items.push(item("Windows 更新下载缓存", "Windows", (3.2 * GB as f64) as u64, 148, "C:\\Windows\\SoftwareDistribution\\Download"));
                c.items.push(item("传递优化缓存", "Windows", (1.1 * GB as f64) as u64, 62, "C:\\ProgramData\\Microsoft\\Windows\\DeliveryOptimization\\Cache"));
            }
            "installers" => {
                for (name, detail, size) in [
                    ("Setup_PhotoEditor_v5.2.exe", "安装包 · 修改于 2026-09-14", 240 * MB),
                    ("printer_driver_3.8.msi", "安装包 · 修改于 2026-10-02", 86 * MB),
                    ("Win11_24H2.iso", "安装包 · 修改于 2026-08-21", (5.4 * GB as f64) as u64),
                ] {
                    let mut i = item(name, detail, size, 1, &format!("C:\\Users\\demo\\Downloads\\{name}"));
                    i.is_file = true;
                    c.items.push(i);
                }
            }
            "downloads" => {
                for (name, detail, size) in [
                    ("holiday_video_backup.zip", "大文件 · 修改于 2026-07-30", (4.2 * GB as f64) as u64),
                    ("old_project_archive.7z", "大文件 · 修改于 2026-06-11", (1.6 * GB as f64) as u64),
                ] {
                    let mut i = item(name, detail, size, 1, &format!("C:\\Users\\demo\\Downloads\\{name}"));
                    i.is_file = true;
                    c.items.push(i);
                }
            }
            "windowsold" => {
                let mut i = CleanupItem::new("Windows.old", vec![PathBuf::from("C:\\Windows.old")]);
                i.size = (18.6 * GB as f64) as u64;
                i.file_count = 48210;
                i.detail = Some("交给 Windows 存储设置清理".to_string());
                c.items.push(i);
            }
            _ => {}
        }
        categories.push(c);
    }
    ScanResult { categories, scanned_at: SystemTime::now(), is_elevated: true, is_demo: true }
}

/// Demo "cleaning": reports what would happen without touching the disk.
pub fn simulate_clean(jobs: &[crate::model::CleanJob], recycle_review: bool) -> crate::model::CleanResult {
    let mut result = crate::model::CleanResult::default();
    for job in jobs {
        if job.category.action != crate::model::CleanAction::Delete {
            continue;
        }
        for item in &job.items {
            result.files += item.file_count;
            if recycle_review && job.category.safety == crate::model::Safety::Review {
                result.recycled += item.size;
            } else {
                result.freed += item.size;
            }
        }
    }
    result
}

/// Shortcut used by the report for the demo total, kept public for the UI's home screen placeholder.
pub fn demo_used_text() -> String {
    format!(
        "已用 {} / 共 {}（{}%）",
        format::bytes(demo_capacity_bytes() - demo_free_bytes()),
        format::bytes(demo_capacity_bytes()),
        ((demo_capacity_bytes() - demo_free_bytes()) as f64 * 100.0 / demo_capacity_bytes() as f64).round() as u64
    )
}
