//! The cache locations DiskClean knows about. Missing folders are simply ignored by the scanner.

use std::time::Duration;

/// A cache folder definition. `base` is one of Local, Roaming, ProgramData, Windows, UserProfile or
/// Temp; `pattern` is relative to it and may contain "*" segments, each matching every subfolder at
/// that position (e.g. Chrome profiles).
#[derive(Clone, Debug)]
pub struct CacheTarget {
    pub category_id: &'static str,
    pub app: &'static str,
    pub name: &'static str,
    pub base: &'static str,
    pub pattern: String,
    pub min_age: Option<Duration>,
}

impl CacheTarget {
    fn new(category_id: &'static str, app: &'static str, name: &'static str, base: &'static str, pattern: impl Into<String>) -> Self {
        Self { category_id, app, name, base, pattern: pattern.into(), min_age: None }
    }

    fn aged(mut self, age: Duration) -> Self {
        self.min_age = Some(age);
        self
    }
}

const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Every known location, in the order the scanner reports them.
pub fn targets() -> Vec<CacheTarget> {
    let mut list = vec![
        // temp
        CacheTarget::new("temp", "Windows", "用户临时文件", "Temp", "").aged(ONE_DAY),
        CacheTarget::new("temp", "Windows", "Windows 临时文件", "Windows", "Temp").aged(ONE_DAY),
        CacheTarget::new("temp", "Windows", "Windows 系统临时文件", "Windows", "SystemTemp").aged(ONE_DAY),
        // crash dumps and error reports
        CacheTarget::new("crash", "Windows", "应用崩溃转储", "Local", "CrashDumps"),
        CacheTarget::new("crash", "Windows", "错误报告（当前用户）", "Local", "Microsoft\\Windows\\WER"),
        CacheTarget::new("crash", "Windows", "错误报告（系统）", "ProgramData", "Microsoft\\Windows\\WER"),
        CacheTarget::new("crash", "Windows", "内核内存转储", "Windows", "Minidump"),
        CacheTarget::new("crash", "Windows", "内核实时转储", "Windows", "LiveKernelReports"),
        // Windows Update leftovers
        CacheTarget::new("windows", "Windows", "Windows 更新下载缓存", "Windows", "SoftwareDistribution\\Download"),
        CacheTarget::new("windows", "Windows", "传递优化缓存", "ProgramData", "Microsoft\\Windows\\DeliveryOptimization\\Cache"),
    ];
    list.extend(browser());
    list.extend(apps());
    list.extend(shaders());
    list
}

fn browser() -> Vec<CacheTarget> {
    let mut list = Vec::new();
    let chromium_patterns: [(&'static str, &'static str); 4] = [
        ("网页缓存", "*\\Cache"),
        ("代码缓存", "*\\Code Cache"),
        ("GPU 缓存", "*\\GPUCache"),
        ("Service Worker 缓存", "*\\Service Worker\\CacheStorage"),
    ];
    let chromium_shaders: [(&'static str, &'static str); 3] =
        [("着色器缓存", "GrShaderCache"), ("着色器缓存", "ShaderCache"), ("Dawn 着色器缓存", "GraphiteDawnCache")];

    let mut chromium = |app: &'static str, root: &'static str| {
        for (name, sub) in chromium_patterns {
            list.push(CacheTarget::new("browser", app, name, "Local", format!("{root}\\{sub}")));
        }
        for (name, sub) in chromium_shaders {
            list.push(CacheTarget::new("browser", app, name, "Local", format!("{root}\\{sub}")));
        }
    };
    chromium("Chrome", "Google\\Chrome\\User Data");
    chromium("Edge", "Microsoft\\Edge\\User Data");
    chromium("Brave", "BraveSoftware\\Brave-Browser\\User Data");
    chromium("Vivaldi", "Vivaldi\\User Data");

    for (app, root) in [("Opera", "Opera Software\\Opera Stable"), ("Opera GX", "Opera Software\\Opera GX Stable")] {
        for (name, pattern) in [
            ("网页缓存", "Cache"),
            ("代码缓存", "Code Cache"),
            ("GPU 缓存", "GPUCache"),
            ("Service Worker 缓存", "Service Worker\\CacheStorage"),
        ] {
            list.push(CacheTarget::new("browser", app, name, "Local", format!("{root}\\{pattern}")));
        }
    }

    for (name, pattern) in [("网页缓存", "*\\cache2"), ("启动缓存", "*\\startupCache"), ("着色器缓存", "*\\shader-cache")] {
        list.push(CacheTarget::new("browser", "Firefox", name, "Local", format!("Mozilla\\Firefox\\Profiles\\{pattern}")));
    }
    list
}

fn apps() -> Vec<CacheTarget> {
    let mut list = Vec::new();
    let mut add = |app: &'static str, name: &'static str, base: &'static str, path: String| {
        list.push(CacheTarget::new("apps", app, name, base, path));
    };

    // Discord (stable and PTB store their CEF caches in slightly different places)
    for base in ["Local", "Roaming"] {
        for (name, sub) in [("网页缓存", "Cache"), ("代码缓存", "Code Cache"), ("GPU 缓存", "GPUCache")] {
            add("Discord", name, base, format!("Discord\\{sub}"));
            add("Discord", name, base, format!("discord\\{sub}"));
        }
    }

    // Spotify keeps downloaded songs here; it re-downloads on demand.
    add("Spotify", "离线歌曲缓存", "Local", "Spotify\\Storage".into());
    add("Spotify", "网页缓存", "Local", "Spotify\\Browser\\Cache".into());

    // VS Code
    for (name, sub) in [
        ("缓存", "Cache"),
        ("已编译数据", "CachedData"),
        ("扩展安装包缓存", "CachedExtensionVSIXs"),
        ("代码缓存", "Code Cache"),
        ("GPU 缓存", "GPUCache"),
        ("Service Worker 缓存", "Service Worker\\CacheStorage"),
        ("日志", "logs"),
    ] {
        add("VS Code", name, "Roaming", format!("Code\\{sub}"));
    }

    // Slack
    for (name, sub) in [
        ("缓存", "Cache"),
        ("代码缓存", "Code Cache"),
        ("GPU 缓存", "GPUCache"),
        ("Service Worker 缓存", "Service Worker\\CacheStorage"),
        ("日志", "logs"),
    ] {
        add("Slack", name, "Roaming", format!("Slack\\{sub}"));
    }

    // Microsoft Teams: classic and the new Teams (WebView2 based)
    for (name, sub) in [("缓存", "Cache"), ("代码缓存", "Code Cache"), ("GPU 缓存", "GPUCache"), ("Service Worker 缓存", "Service Worker\\CacheStorage")] {
        add("Teams（经典版）", name, "Roaming", format!("Microsoft\\Teams\\{sub}"));
    }
    for (name, sub) in [("网页缓存", "*\\Cache"), ("代码缓存", "*\\Code Cache"), ("GPU 缓存", "*\\GPUCache")] {
        add("Teams", name, "Local", format!("Packages\\MSTeams_8wekyb3d8bbwe\\LocalCache\\Microsoft\\MSTeams\\EBWebView\\{sub}"));
    }

    // Developer package managers
    add("npm", "缓存", "Local", "npm-cache\\_cacache".into());
    add("npm", "缓存（旧版）", "Roaming", "npm-cache\\_cacache".into());
    add("pip", "缓存", "Local", "pip\\cache".into());
    add("Yarn", "缓存", "Local", "Yarn\\Cache".into());
    add("Yarn", "缓存（Berry）", "Local", "Yarn\\Berry\\cache".into());
    add("NuGet", "HTTP 缓存", "Local", "NuGet\\v3-cache".into());
    add("NuGet", "插件缓存", "Local", "NuGet\\plugins-cache".into());

    // Game launchers
    add("Steam", "内置浏览器缓存", "Local", "Steam\\htmlcache".into());
    add("Epic Games", "启动器网页缓存", "Local", "EpicGamesLauncher\\Saved\\webcache".into());
    add("Epic Games", "启动器日志", "Local", "EpicGamesLauncher\\Saved\\Logs".into());
    add("Battle.net", "缓存", "Local", "Battle.net\\Cache".into());
    add("Battle.net", "缓存", "Roaming", "Battle.net\\Cache".into());
    add("EA app", "缓存", "Local", "Electronic Arts\\EA Desktop\\Cache".into());
    add("Ubisoft Connect", "缓存", "Local", "Ubisoft Game Launcher\\cache".into());
    add("Riot Client", "缓存", "Local", "Riot Games\\Riot Client\\Cache".into());
    add("GOG Galaxy", "网页缓存", "Local", "GOG.com\\Galaxy\\webcache".into());
    list
}

fn shaders() -> Vec<CacheTarget> {
    vec![
        CacheTarget::new("shaders", "NVIDIA", "DX 着色器缓存", "Local", "NVIDIA\\DXCache"),
        CacheTarget::new("shaders", "NVIDIA", "OpenGL 着色器缓存", "Local", "NVIDIA\\GLCache"),
        CacheTarget::new("shaders", "NVIDIA", "NV 缓存", "Local", "NVIDIA Corporation\\NV_Cache"),
        CacheTarget::new("shaders", "AMD", "DX 着色器缓存", "Local", "AMD\\DxCache"),
        CacheTarget::new("shaders", "AMD", "OpenGL 着色器缓存", "Local", "AMD\\GLCache"),
        CacheTarget::new("shaders", "AMD", "Vulkan 着色器缓存", "Local", "AMD\\VkCache"),
        CacheTarget::new("shaders", "Intel", "着色器缓存", "Local", "Intel\\ShaderCache"),
        CacheTarget::new("shaders", "DirectX", "着色器缓存", "Local", "D3DSCache"),
        CacheTarget::new("shaders", "DirectX", "DirectX 着色器缓存", "Local", "Microsoft\\DirectX Shader Cache"),
    ]
}

