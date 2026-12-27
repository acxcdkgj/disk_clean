namespace DiskClean.Core;

/// <summary>
/// A cache folder definition. <see cref="Base"/> is one of Local, Roaming, ProgramData, Windows,
/// UserProfile or Temp; <see cref="Pattern"/> is relative to it and may contain "*" segments, each
/// matching every subfolder at that position (e.g. Chrome profiles).
/// </summary>
public sealed record CacheTarget(string CategoryId, string App, string Name, string Base, string Pattern, TimeSpan? MinAge = null);

/// <summary>The cache locations DiskClean knows about. Missing folders are simply ignored by the scanner.</summary>
public static class Locations
{
    static readonly TimeSpan OneDay = TimeSpan.FromDays(1);

    static readonly CacheTarget[] BrowserTargets = BuildBrowser();
    static readonly CacheTarget[] AppTargets = BuildApps();
    static readonly CacheTarget[] ShaderTargets = BuildShaders();

    public static IReadOnlyList<CacheTarget> Targets { get; } =
    [
        // temp
        new("temp", "Windows", "用户临时文件", "Temp", "", OneDay),
        new("temp", "Windows", "Windows 临时文件", "Windows", "Temp", OneDay),
        new("temp", "Windows", "Windows 系统临时文件", "Windows", "SystemTemp", OneDay),

        // crash dumps and error reports
        new("crash", "Windows", "应用崩溃转储", "Local", "CrashDumps"),
        new("crash", "Windows", "错误报告（当前用户）", "Local", @"Microsoft\Windows\WER"),
        new("crash", "Windows", "错误报告（系统）", "ProgramData", @"Microsoft\Windows\WER"),
        new("crash", "Windows", "内核内存转储", "Windows", "Minidump"),
        new("crash", "Windows", "内核实时转储", "Windows", "LiveKernelReports"),

        // Windows Update leftovers
        new("windows", "Windows", "Windows 更新下载缓存", "Windows", @"SoftwareDistribution\Download"),
        new("windows", "Windows", "传递优化缓存", "ProgramData", @"Microsoft\Windows\DeliveryOptimization\Cache"),

        .. BrowserTargets,
        .. AppTargets,
        .. ShaderTargets,
    ];

    static CacheTarget[] BuildBrowser()
    {
        var list = new List<CacheTarget>();
        void Chromium(string app, string root)
        {
            foreach (var (name, pattern) in new[]
            {
                ("网页缓存", @"*\Cache"), ("代码缓存", @"*\Code Cache"), ("GPU 缓存", @"*\GPUCache"),
                ("Service Worker 缓存", @"*\Service Worker\CacheStorage"),
            })
                list.Add(new CacheTarget("browser", app, name, "Local", root + @"\" + pattern));

            foreach (var (name, sub) in new[] { ("着色器缓存", "GrShaderCache"), ("着色器缓存", "ShaderCache"), ("Dawn 着色器缓存", "GraphiteDawnCache") })
                list.Add(new CacheTarget("browser", app, name, "Local", root + @"\" + sub));
        }

        Chromium("Chrome", @"Google\Chrome\User Data");
        Chromium("Edge", @"Microsoft\Edge\User Data");
        Chromium("Brave", @"BraveSoftware\Brave-Browser\User Data");
        Chromium("Vivaldi", @"Vivaldi\User Data");

        foreach (var root in new[] { @"Opera Software\Opera Stable", @"Opera Software\Opera GX Stable" })
        {
            var app = root.Contains("GX") ? "Opera GX" : "Opera";
            foreach (var (name, pattern) in new[]
            {
                ("网页缓存", "Cache"), ("代码缓存", "Code Cache"), ("GPU 缓存", "GPUCache"),
                ("Service Worker 缓存", @"Service Worker\CacheStorage"),
            })
                list.Add(new CacheTarget("browser", app, name, "Local", root + @"\" + pattern));
        }

        foreach (var (name, pattern) in new[]
        {
            ("网页缓存", @"*\cache2"), ("启动缓存", @"*\startupCache"), ("着色器缓存", @"*\shader-cache"),
        })
            list.Add(new CacheTarget("browser", "Firefox", name, "Local", @"Mozilla\Firefox\Profiles\" + pattern));

        return [.. list];
    }

    static CacheTarget[] BuildApps()
    {
        var list = new List<CacheTarget>();
        void Add(string app, string name, string @base, string path)
            => list.Add(new CacheTarget("apps", app, name, @base, path));

        // Discord (stable and PTB store their CEF caches in slightly different places)
        foreach (var b in new[] { "Local", "Roaming" })
            foreach (var (name, sub) in new[] { ("网页缓存", "Cache"), ("代码缓存", "Code Cache"), ("GPU 缓存", "GPUCache") })
            {
                Add("Discord", name, b, @"Discord\" + sub);
                Add("Discord", name, b, @"discord\" + sub);
            }

        // Spotify keeps downloaded songs here; it re-downloads on demand.
        Add("Spotify", "离线歌曲缓存", "Local", @"Spotify\Storage");
        Add("Spotify", "网页缓存", "Local", @"Spotify\Browser\Cache");

        // VS Code
        foreach (var (name, sub) in new[]
        {
            ("缓存", "Cache"), ("已编译数据", "CachedData"), ("扩展安装包缓存", "CachedExtensionVSIXs"),
            ("代码缓存", "Code Cache"), ("GPU 缓存", "GPUCache"), ("Service Worker 缓存", @"Service Worker\CacheStorage"),
            ("日志", "logs"),
        })
            Add("VS Code", name, "Roaming", @"Code\" + sub);

        // Slack
        foreach (var (name, sub) in new[]
        {
            ("缓存", "Cache"), ("代码缓存", "Code Cache"), ("GPU 缓存", "GPUCache"),
            ("Service Worker 缓存", @"Service Worker\CacheStorage"), ("日志", "logs"),
        })
            Add("Slack", name, "Roaming", @"Slack\" + sub);

        // Microsoft Teams: classic and the new Teams (WebView2 based)
        foreach (var (name, sub) in new[]
        {
            ("缓存", "Cache"), ("代码缓存", "Code Cache"), ("GPU 缓存", "GPUCache"),
            ("Service Worker 缓存", @"Service Worker\CacheStorage"),
        })
            Add("Teams（经典版）", name, "Roaming", @"Microsoft\Teams\" + sub);
        foreach (var (name, sub) in new[] { ("网页缓存", @"*\Cache"), ("代码缓存", @"*\Code Cache"), ("GPU 缓存", @"*\GPUCache") })
            Add("Teams", name, "Local", @"Packages\MSTeams_8wekyb3d8bbwe\LocalCache\Microsoft\MSTeams\EBWebView\" + sub);

        // Developer package managers
        Add("npm", "缓存", "Local", @"npm-cache\_cacache");
        Add("npm", "缓存（旧版）", "Roaming", @"npm-cache\_cacache");
        Add("pip", "缓存", "Local", @"pip\cache");
        Add("Yarn", "缓存", "Local", @"Yarn\Cache");
        Add("Yarn", "缓存（Berry）", "Local", @"Yarn\Berry\cache");
        Add("NuGet", "HTTP 缓存", "Local", @"NuGet\v3-cache");
        Add("NuGet", "插件缓存", "Local", @"NuGet\plugins-cache");

        // Game launchers
        Add("Steam", "内置浏览器缓存", "Local", @"Steam\htmlcache");
        Add("Epic Games", "启动器网页缓存", "Local", @"EpicGamesLauncher\Saved\webcache");
        Add("Epic Games", "启动器日志", "Local", @"EpicGamesLauncher\Saved\Logs");
        Add("Battle.net", "缓存", "Local", @"Battle.net\Cache");
        Add("Battle.net", "缓存", "Roaming", @"Battle.net\Cache");
        Add("EA app", "缓存", "Local", @"Electronic Arts\EA Desktop\Cache");
        Add("Ubisoft Connect", "缓存", "Local", @"Ubisoft Game Launcher\cache");
        Add("Riot Client", "缓存", "Local", @"Riot Games\Riot Client\Cache");
        Add("GOG Galaxy", "网页缓存", "Local", @"GOG.com\Galaxy\webcache");
        return [.. list];
    }

    static CacheTarget[] BuildShaders() =>
    [
        new("shaders", "NVIDIA", "DX 着色器缓存", "Local", @"NVIDIA\DXCache"),
        new("shaders", "NVIDIA", "OpenGL 着色器缓存", "Local", @"NVIDIA\GLCache"),
        new("shaders", "NVIDIA", "NV 缓存", "Local", @"NVIDIA Corporation\NV_Cache"),
        new("shaders", "AMD", "DX 着色器缓存", "Local", @"AMD\DxCache"),
        new("shaders", "AMD", "OpenGL 着色器缓存", "Local", @"AMD\GLCache"),
        new("shaders", "AMD", "Vulkan 着色器缓存", "Local", @"AMD\VkCache"),
        new("shaders", "Intel", "着色器缓存", "Local", @"Intel\ShaderCache"),
        new("shaders", "DirectX", "着色器缓存", "Local", "D3DSCache"),
        new("shaders", "DirectX", "DirectX 着色器缓存", "Local", @"Microsoft\DirectX Shader Cache"),
    ];
}
