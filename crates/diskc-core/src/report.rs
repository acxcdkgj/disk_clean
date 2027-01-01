//! Plain-text reports for --scan-report and --clean --report.

use std::path::Path;

use crate::format;
use crate::localtime::LocalTime;
use crate::model::{ScanResult, Safety};

/// What was found, how big it is, and whether it is safe.
pub fn build(result: &ScanResult) -> String {
    let mut out = String::new();
    out.push_str("DiskClean 扫描报告（只读，没有删除任何东西）\r\n");
    out.push_str(&format!("扫描时间：{}\r\n", format::datetime(LocalTime::from_system_time(result.scanned_at))));
    out.push_str(&format!("管理员权限：{}\r\n", if result.is_elevated { "是" } else { "否" }));
    if result.is_demo {
        out.push_str("数据来源：演示数据（--demo，未读取真实磁盘）\r\n");
    }
    out.push_str("\r\n");
    out.push_str(&format!(
        "共发现 {} 可以清理，其中 {} 是默认勾选的安全项。\r\n",
        format::bytes(result.total_size()),
        format::bytes(result.default_selected_size())
    ));
    out.push_str("\r\n");

    for c in &result.categories {
        if !c.has_content() {
            out.push_str(&format!("[空] {}：没有找到可以清理的内容。\r\n", c.title));
            continue;
        }
        let mark = if c.safety == Safety::Safe { "安全" } else { "由你决定" };
        let selected = if c.selected_by_default { "默认勾选" } else { "默认不勾选" };
        out.push_str(&format!(
            "[{mark} · {selected}] {}  {}  ({} 项，{} 个文件)\r\n",
            c.title,
            format::bytes(c.size()),
            c.items.len(),
            format::count(c.file_count())
        ));
        for item in c.items.iter().take(8) {
            let detail = item.detail.as_deref().unwrap_or("");
            let app = if detail.is_empty() || detail == item.name { String::new() } else { format!("{detail} · ") };
            let path = item.path().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            out.push_str(&format!(
                "    - {app}{}  {}  ({} 个文件)  {path}\r\n",
                item.name,
                format::bytes(item.size),
                format::count(item.file_count)
            ));
        }
        if c.items.len() > 8 {
            out.push_str(&format!("    …… 还有 {} 项\r\n", c.items.len() - 8));
        }
        if let Some(hint) = &c.hint {
            if !hint.is_empty() {
                out.push_str(&format!("    提示：{hint}\r\n"));
            }
        }
        out.push_str("\r\n");
    }
    out.push_str("说明：以上只是扫描结果。只有点击“清理”或运行 --clean 并确认后，勾选的内容才会被删除。\r\n");
    out
}

pub fn write(result: &ScanResult, file: &Path) -> std::io::Result<()> {
    write_text(file, &build(result))
}

/// Writes UTF-8 text with a BOM (so Notepad shows Chinese correctly), creating folders as needed.
pub fn write_text(file: &Path, text: &str) -> std::io::Result<()> {
    let full = crate::paths::full_path(&file.to_string_lossy()).map(std::path::PathBuf::from).unwrap_or_else(|| file.to_path_buf());
    if let Some(dir) = full.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(text.as_bytes());
    std::fs::write(full, bytes)
}
