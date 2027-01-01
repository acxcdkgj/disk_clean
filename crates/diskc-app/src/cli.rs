//! Command line modes, so the tool also works from scripts and scheduled tasks.
//! Every mode except --clean is read-only; --clean refuses to do anything without --yes.

use std::io::Write;
use std::path::Path;

use diskc_core::catalog;
use diskc_core::cleaner::Cleaner;
use diskc_core::demo;
use diskc_core::format;
use diskc_core::guard::Guard;
use diskc_core::localtime::LocalTime;
use diskc_core::model::{CleanAction, CleanJob, CleanResult, Safety, ScanResult};
use diskc_core::paths;
use diskc_core::report;
use diskc_core::scanner::{Scanner, ScannerOptions};
use diskc_core::space;
use diskc_core::system_paths::SystemPaths;

/// Writes one line to stdout. Errors (for example no console attached at all) are ignored on
/// purpose: a windowed process may not have anywhere to print.
pub fn out(line: &str) {
    let mut handle = std::io::stdout().lock();
    let _ = handle.write_all(line.as_bytes());
    let _ = handle.write_all(b"\r\n");
    let _ = handle.flush();
}

/// Writes one line to stderr, ignoring the same kind of errors as [`out`].
pub fn err(line: &str) {
    let mut handle = std::io::stderr().lock();
    let _ = handle.write_all(line.as_bytes());
    let _ = handle.write_all(b"\r\n");
    let _ = handle.flush();
}

/// Like [`err`]; kept public for the panic fallback in main.
pub fn error(line: &str) {
    err(line);
}

const USAGE: &str = "DiskClean 磁盘清理（只读扫描，确认后才删除）

用法：
  diskc --help                        显示这段帮助
  diskc                               打开图形界面
  diskc --demo                        用演示数据打开图形界面
  diskc --scan-report <文件>          只读扫描并把结果写到文本文件（不会删除任何东西）
  diskc --clean <分类> --yes          清理指定内容。分类可以是 all、safe，或逗号分隔的 id：
                                      recycle,temp,crash,browser,apps,shaders,windows,installers,downloads
  diskc --space <目录>                以文本形式列出该目录下最占空间的内容（只读）

选项：
  --demo              配合 --scan-report / --clean 使用演示数据，不读写真实磁盘
  --categories <id>   配合 --scan-report：只扫描这些分类（逗号分隔）
  --recycle-review    配合 --clean：把“由你决定”的文件放进回收站（默认）
  --permanent         配合 --clean：直接永久删除“由你决定”的文件
  --report <文件>     配合 --clean：把清理结果写到文本文件
  -h, --help          显示这段帮助
  --version           显示版本

退出码：0 成功；1 出错；2 参数不对或没有加 --yes 确认。";

/// Prints the help text.
pub fn usage() {
    for line in USAGE.lines() {
        out(line);
    }
}

/// Returns the first argument that neither the text modes nor the window understand, so that
/// `diskc --bogus` prints the usage instead of silently opening the window.
pub fn unknown_arg(args: &[String]) -> Option<&str> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a.eq_ignore_ascii_case("--shots") {
            match args.get(i + 1) {
                // the folder after --shots belongs to it
                Some(dir) if !dir.starts_with("--") => i += 2,
                _ => return Some(a),
            }
            continue;
        }
        if a.eq_ignore_ascii_case("--demo") || a.eq_ignore_ascii_case("--live") {
            i += 1;
            continue;
        }
        return Some(a);
    }
    None
}

/// True for the text modes; plain start, --demo and --shots open the window.
pub fn is_command(args: &[String]) -> bool {
    args.iter().any(|a| {
        matches!(
            a.to_lowercase().as_str(),
            "--scan-report" | "--clean" | "--space" | "--help" | "-h" | "--version"
        )
    })
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a.eq_ignore_ascii_case(name))
}

/// The word after an option, unless it is missing or looks like another option.
fn value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a.eq_ignore_ascii_case(name))?;
    let next = args.get(i + 1)?;
    if next.starts_with("--") { None } else { Some(next) }
}

/// Runs one of the text modes and returns the process exit code (0 ok, 1 error, 2 bad arguments
/// or a cleanup that was not confirmed with --yes).
pub fn run(args: &[String]) -> i32 {
    if flag(args, "--help") || flag(args, "-h") {
        usage();
        return 0;
    }
    if flag(args, "--version") {
        out(&format!("DiskClean {}", diskc_core::VERSION));
        return 0;
    }

    let demo = flag(args, "--demo");
    if let Some(file) = value(args, "--scan-report") {
        return scan_report_command(file, demo, value(args, "--categories"));
    }
    if let Some(selected) = value(args, "--clean") {
        return clean_command(selected, demo, flag(args, "--yes"), flag(args, "--permanent"), value(args, "--report"));
    }
    if let Some(dir) = value(args, "--space") {
        return space_command(dir);
    }

    usage();
    2
}

/// A scanner for this PC, with the default options (elevation, age limits) and an optional list
/// of category ids. Its guard also knows Steam shader folders, so the same scanner's guard is
/// what the cleaner should use.
fn create_scanner(only: Option<Vec<String>>) -> Scanner {
    let paths = SystemPaths::current();
    let guard = Guard::create(&paths);
    let options = ScannerOptions { only_categories: only, ..ScannerOptions::default() };
    Scanner::new(paths, guard, options)
}

fn run_scan(scanner: &Scanner) -> Result<ScanResult, String> {
    scanner.scan(&|_| {}, &|| false).map_err(|_| "扫描被取消了".to_string())
}

fn split_ids(text: &str) -> Vec<String> {
    text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn scan_report_command(report_file: &str, demo: bool, categories: Option<&str>) -> i32 {
    let only = categories.map(split_ids).filter(|v| !v.is_empty());
    let result = if demo {
        demo::create()
    } else {
        let scanner = create_scanner(only);
        match run_scan(&scanner) {
            Ok(r) => r,
            Err(e) => {
                err(&format!("出错：{e}"));
                return 1;
            }
        }
    };

    if let Err(e) = report::write(&result, Path::new(report_file)) {
        err(&format!("出错：无法写入报告文件：{e}"));
        return 1;
    }
    let full = paths::full_path(report_file).unwrap_or_else(|| report_file.to_string());
    out(&format!(
        "扫描完成：发现 {} 可以清理（默认勾选 {}）。报告已写入 {full}",
        format::bytes(result.total_size()),
        format::bytes(result.default_selected_size())
    ));
    0
}

fn clean_command(selected: &str, demo: bool, confirmed: bool, permanent: bool, report_file: Option<&str>) -> i32 {
    let ids = split_ids(selected);
    let all = ids.iter().any(|i| i.eq_ignore_ascii_case("all"));
    let safe = ids.iter().any(|i| i.eq_ignore_ascii_case("safe"));

    let unknown: Vec<&String> = ids
        .iter()
        .filter(|i| !i.eq_ignore_ascii_case("all") && !i.eq_ignore_ascii_case("safe") && catalog::find(i).is_none())
        .collect();
    if !unknown.is_empty() {
        let list: Vec<&str> = unknown.iter().map(|s| s.as_str()).collect();
        err(&format!("未知的分类：{}", list.join(", ")));
        return 2;
    }

    let only = if all || safe || ids.is_empty() { None } else { Some(ids.clone()) };
    let (result, guard) = if demo {
        (demo::create(), None)
    } else {
        let scanner = create_scanner(only);
        match run_scan(&scanner) {
            Ok(r) => (r, Some(scanner.guard().clone())),
            Err(e) => {
                err(&format!("出错：{e}"));
                return 1;
            }
        }
    };

    let chosen: Vec<&diskc_core::model::CleanupCategory> = result
        .categories
        .iter()
        .filter(|c| {
            c.has_content()
                && (all || (safe && c.safety == Safety::Safe) || ids.iter().any(|i| i.eq_ignore_ascii_case(c.id)))
        })
        .collect();
    let jobs: Vec<CleanJob> = chosen
        .iter()
        .filter(|c| c.action == CleanAction::Delete)
        .map(|c| CleanJob { category: (*c).clone(), items: c.items.iter().filter(|i| i.allowed).cloned().collect() })
        .filter(|j| !j.items.is_empty())
        .collect();
    let open_settings: Vec<&diskc_core::model::CleanupCategory> =
        chosen.iter().copied().filter(|c| c.action == CleanAction::OpenSettings).collect();

    if chosen.is_empty() {
        out("没有找到可以清理的内容。");
        return 0;
    }

    out("将要清理：");
    for c in &chosen {
        let how = match c.action {
            CleanAction::EmptyRecycleBin => "清空回收站",
            CleanAction::OpenSettings => "打开 Windows 存储设置（需要你手动操作）",
            CleanAction::Delete if c.safety == Safety::Review && !permanent => "放入回收站",
            CleanAction::Delete => "永久删除",
        };
        out(&format!("  - {}：{}（{} 个文件，{how}）", c.title, format::bytes(c.size()), format::count(c.file_count())));
    }

    if !confirmed {
        out("没有加 --yes，所以什么都没有删除。确认无误后请在命令末尾加上 --yes。");
        return 2;
    }

    // OpenSettings categories are never run through the cleaner, so the bin is not emptied when
    // the user only asked for Windows.old.
    let cleaned = if demo {
        out("（演示模式：没有删除任何文件）");
        demo::simulate_clean(&jobs, !permanent)
    } else if jobs.is_empty() {
        CleanResult::default()
    } else {
        let cleaner = Cleaner::new(guard.unwrap_or_else(|| Guard::create(&SystemPaths::current())));
        match cleaner.run(&jobs, &|_| {}, !permanent, &|| false) {
            Ok(r) => r,
            Err(_) => {
                err("出错：清理被取消了");
                return 1;
            }
        }
    };

    for c in &open_settings {
        out(&format!(
            "  · {}（{}）需要你自己清理：打开 设置 → 系统 → 存储 → 临时文件。",
            c.title,
            format::bytes(c.size())
        ));
    }

    out(&format!(
        "完成：释放 {}，放入回收站 {}，删除 {} 个文件，跳过 {}。",
        format::bytes(cleaned.freed),
        format::bytes(cleaned.recycled),
        format::count(cleaned.files),
        format::bytes(cleaned.skipped)
    ));

    if let Some(file) = report_file {
        let mut text = String::new();
        text.push_str(&format!("DiskClean 清理结果{}\r\n", if demo { "（演示数据，未删除任何文件）" } else { "" }));
        text.push_str(&format!("时间：{}\r\n", format::datetime(LocalTime::now())));
        for c in &chosen {
            text.push_str(&format!("  - {}：{}\r\n", c.title, format::bytes(c.size())));
        }
        text.push_str(&format!(
            "释放：{}；放入回收站：{}；删除文件：{}；跳过：{}\r\n",
            format::bytes(cleaned.freed),
            format::bytes(cleaned.recycled),
            format::count(cleaned.files),
            format::bytes(cleaned.skipped)
        ));
        if let Err(e) = report::write_text(Path::new(file), &text) {
            err(&format!("出错：无法写入报告文件：{e}"));
            return 1;
        }
    }
    0
}

fn space_command(dir: &str) -> i32 {
    match space::scan(Path::new(dir), 30, &|| false) {
        Ok(listing) => {
            let mut head = format!("{}  共 {}", listing.path.display(), format::bytes(listing.total_size));
            if let Some(free) = listing.free_bytes {
                head.push_str(&format!(
                    "，可用 {} / 共 {}",
                    format::bytes(free),
                    format::bytes(listing.capacity_bytes.unwrap_or(0))
                ));
            }
            out(&head);
            out("");
            out("文件夹：");
            for f in listing.folders.iter().take(15) {
                let note = f.note.as_ref().map(|n| format!("  （{n}）")).unwrap_or_default();
                out(&format!("  {:>10}  {}{note}", format::bytes(f.size), f.name));
            }
            out("最大的文件：");
            for f in listing.files.iter().take(15) {
                out(&format!("  {:>10}  {}", format::bytes(f.size), f.name));
            }
            0
        }
        Err(e) => {
            err(&format!("无法读取该目录：{e}"));
            1
        }
    }
}
