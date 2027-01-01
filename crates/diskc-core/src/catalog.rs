//! Fixed copy for every category, shared by the real scanner and demo mode.

use crate::model::{CleanAction, CleanupCategory, Safety};

/// Segoe Fluent Icons / Segoe MDL2 Assets code points used by the UI.
pub mod glyphs {
    pub const DELETE: char = '\u{E74D}';
    pub const CLOCK: char = '\u{E823}';
    pub const GLOBE: char = '\u{E774}';
    pub const APPS: char = '\u{E71D}';
    pub const COLOR: char = '\u{E790}';
    pub const BUG: char = '\u{EBE8}';
    pub const UPDATE: char = '\u{E895}';
    pub const PACKAGE: char = '\u{E7B8}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const FOLDER_OPEN: char = '\u{E838}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const DOCUMENT: char = '\u{E7C3}';
    pub const SHIELD: char = '\u{E83D}';
    pub const CHECK: char = '\u{E73E}';
    pub const SETTINGS: char = '\u{E713}';
    pub const CHEVRON_RIGHT: char = '\u{E76C}';
    pub const CHEVRON_LEFT: char = '\u{E76B}';
    pub const CHEVRON_DOWN: char = '\u{E70D}';
    pub const CHEVRON_UP: char = '\u{E70E}';
    pub const REFRESH: char = '\u{E72C}';
    pub const INFO: char = '\u{E946}';
    pub const CLOSE: char = '\u{E711}';
    pub const UP: char = '\u{E74A}';
    pub const SEARCH: char = '\u{E721}';
    pub const LOCK: char = '\u{E72E}';
}

pub const IDS: [&str; 10] = [
    "recycle", "temp", "crash", "browser", "apps", "shaders", "windows", "installers", "downloads", "windowsold",
];

fn base(id: &'static str, title: &'static str, description: &'static str, glyph: char) -> CleanupCategory {
    CleanupCategory {
        id,
        title,
        description,
        glyph,
        safety: Safety::Safe,
        action: CleanAction::Delete,
        selected_by_default: false,
        needs_admin: false,
        hint: None,
        items: Vec::new(),
    }
}

/// Builds an empty category with its fixed title, description and safety settings.
/// Panics for an unknown id; use [`find`] when the id comes from the user.
pub fn create(id: &str) -> CleanupCategory {
    // ids are matched case-insensitively ("TEMP" is the same category as "temp").
    let id = IDS.iter().find(|known| known.eq_ignore_ascii_case(id)).copied().unwrap_or(id);
    match id {
        "recycle" => CleanupCategory {
            action: CleanAction::EmptyRecycleBin,
            selected_by_default: true,
            ..base("recycle", "回收站", "清空回收站里已经删掉、还占着磁盘的文件。清空后无法还原。", glyphs::DELETE)
        },
        "temp" => CleanupCategory {
            selected_by_default: true,
            ..base("temp", "临时文件", "用户临时目录和 Windows 临时目录里超过一天的残留文件。正在被程序使用的文件会自动跳过。", glyphs::CLOCK)
        },
        "crash" => CleanupCategory {
            selected_by_default: true,
            ..base("crash", "崩溃转储与错误报告", "程序崩溃后留下的转储文件和 Windows 错误报告。删掉不影响任何已安装的程序。", glyphs::BUG)
        },
        "browser" => CleanupCategory {
            selected_by_default: true,
            ..base("browser", "浏览器缓存", "Chrome、Edge、Brave、Vivaldi、Opera 和 Firefox 的网页与代码缓存。不会动书签、密码、历史记录和登录状态。", glyphs::GLOBE)
        },
        "apps" => CleanupCategory {
            selected_by_default: true,
            ..base("apps", "应用与游戏启动器缓存", "Discord、Spotify、VS Code、Slack、Teams、npm、pip、Yarn、NuGet，以及 Steam、Epic、战网、EA、Ubisoft、Riot、GOG 启动器的缓存。", glyphs::APPS)
        },
        "shaders" => base("shaders", "显卡着色器缓存", "NVIDIA、AMD、Intel、DirectX 和 Steam 的着色器缓存。删掉是安全的，但游戏和视频第一次加载时会稍微慢一点，因为要重新生成。", glyphs::COLOR),
        "windows" => CleanupCategory {
            selected_by_default: true,
            needs_admin: true,
            ..base("windows", "Windows 更新残留", "已经安装完的更新下载包和传递优化缓存。需要管理员权限；没有权限时会跳过无法访问的部分。", glyphs::UPDATE)
        },
        "installers" => CleanupCategory {
            safety: Safety::Review,
            ..base("installers", "旧安装包", "下载文件夹里超过 14 天的安装程序（exe、msi、msix、appx 和系统镜像）。默认放进回收站，后悔了还能还原。", glyphs::PACKAGE)
        },
        "downloads" => CleanupCategory {
            safety: Safety::Review,
            ..base("downloads", "久未改动的大文件（下载）", "下载文件夹里 100 MB 以上、超过 60 天没有改动过的文件。默认放进回收站，由你决定。", glyphs::DOWNLOAD)
        },
        "windowsold" => CleanupCategory {
            safety: Safety::Review,
            action: CleanAction::OpenSettings,
            ..base("windowsold", "Windows.old", "系统升级后留下的旧版 Windows。只有 Windows 自带的清理工具能安全删除它：勾选后点击清理，会打开 Windows 存储设置。", glyphs::FOLDER_OPEN)
        },
        other => panic!("未知的清理分类：{other}"),
    }
}

pub fn find(id: &str) -> Option<CleanupCategory> {
    IDS.iter().any(|known| known.eq_ignore_ascii_case(id)).then(|| create(id))
}
